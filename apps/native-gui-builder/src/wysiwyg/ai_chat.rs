//! Built-in local AI chat for the WYSIWYG designer.
//!
//! One OpenAI-compatible connector (`POST {base}/chat/completions` with
//! `stream: true`) covers Ollama (`http://127.0.0.1:11434/v1`), vLLM
//! (`http://127.0.0.1:8000/v1`), and any other local server that speaks the
//! same API. The transport is plain-HTTP `ureq` without TLS: an `https://`
//! base URL is refused with an explicit "use a local http:// endpoint" error.
//!
//! The model edits the open design through a small JSON tool set that maps
//! onto [`EditorCommand`](crate::EditorCommand)s applied via
//! [`EditorShell::apply_command`](crate::EditorShell::apply_command), so
//! every AI edit previews and undoes exactly like a mouse edit. The tools can
//! only touch the in-memory design: there is no shell, file, or network tool.
//!
//! Threading: [`ChatSession`](crate::wysiwyg::ai_chat::ChatSession) lives on
//! the UI thread. Each model turn runs on a worker thread that only parses the
//! HTTP stream and sends
//! [`WorkerEvent`](crate::wysiwyg::ai_chat::WorkerEvent)s over a channel; it
//! never touches `Ui` or the document.
//! The native shell passes a wake hook (a `UiProxy` post) so the event loop
//! drains the channel promptly.

use std::collections::VecDeque;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::commands::{EditorCommand, PropField, PropValue, Rect};
use super::document::{validate_node, DesignDocument, DesignNode, Direction, LayoutProps, NodeId};
use super::json::{kind_from_str, kind_name};
use super::shell::EditorShell;

/// Ollama's OpenAI-compatible base URL.
pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434/v1";
/// vLLM's default OpenAI-compatible base URL.
pub const VLLM_BASE_URL: &str = "http://127.0.0.1:8000/v1";
/// Settings file name under the editor's app-data folder.
pub const SETTINGS_FILE_NAME: &str = "ai-chat.json";
/// Upper bound on tool rounds per user prompt (guards runaway loops).
pub const MAX_TOOL_ROUNDS: usize = 8;

/// Text shown before the first message.
pub const EMPTY_STATE: &str =
    "Local AI chat. Start Ollama (`ollama serve`, then `ollama pull <model>`) \
or vLLM (`vllm serve <model>`), pick the provider, set the model name, and send a prompt. \
The assistant can inspect and edit this design; every edit is undoable.";

// --- Settings ----------------------------------------------------------------

/// Provider preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Provider {
    #[default]
    Ollama,
    Vllm,
    Custom,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Ollama, Provider::Vllm, Provider::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Provider::Ollama => "Ollama",
            Provider::Vllm => "vLLM",
            Provider::Custom => "Custom",
        }
    }

    /// Preset base URL (`None` for Custom).
    pub fn default_base_url(self) -> Option<&'static str> {
        match self {
            Provider::Ollama => Some(OLLAMA_BASE_URL),
            Provider::Vllm => Some(VLLM_BASE_URL),
            Provider::Custom => None,
        }
    }

    pub fn from_index(index: usize) -> Provider {
        Provider::ALL.get(index).copied().unwrap_or_default()
    }

    pub fn index(self) -> usize {
        Provider::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// Connector settings persisted under the editor's app-data folder.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatSettings {
    /// Opt-in master switch; older settings files remain disabled.
    pub enabled: bool,
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    /// Optional bearer token (some vLLM deployments use `--api-key`).
    pub api_key: Option<String>,
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: Provider::Ollama,
            base_url: OLLAMA_BASE_URL.to_owned(),
            model: "llama3.1".to_owned(),
            api_key: None,
        }
    }
}

impl std::fmt::Debug for ChatSettings {
    // Never print the API key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatSettings")
            .field("enabled", &self.enabled)
            .field("provider", &self.provider)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl ChatSettings {
    /// `<app-data>/native-gui/wysiwyg-editor/ai-chat.json`.
    pub fn store_path(app_data_dir: &Path) -> PathBuf {
        app_data_dir
            .join("native-gui")
            .join("wysiwyg-editor")
            .join(SETTINGS_FILE_NAME)
    }

    /// Loads settings, falling back to defaults on a missing/corrupt file.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|source| serde_json::from_str(&source).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
        }
        std::io::Write::write_all(&mut file, text.as_bytes()).map_err(|e| e.to_string())
    }

    /// Switches preset; preset providers reset the base URL.
    pub fn set_provider(&mut self, provider: Provider) {
        self.provider = provider;
        if let Some(url) = provider.default_base_url() {
            self.base_url = url.to_owned();
        }
    }

    /// The chat completions endpoint for these settings.
    pub fn endpoint(&self) -> Result<String, ChatError> {
        join_url(&self.base_url, "chat/completions")
    }
}

// --- URL handling ---------------------------------------------------------------

/// Connector errors shown on the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatError {
    /// `https://` (or another non-http scheme) was configured.
    HttpOnly(String),
    InvalidUrl(String),
    Http(String),
    Protocol(String),
    Cancelled,
    Disabled,
}

impl std::fmt::Display for ChatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChatError::HttpOnly(url) => write!(
                f,
                "{url} uses TLS; the built-in chat only speaks plain http:// to a local endpoint \
                 (Ollama http://127.0.0.1:11434/v1 or vLLM http://127.0.0.1:8000/v1) unless compiled with `--features tls`"
            ),
            ChatError::InvalidUrl(message) => write!(f, "invalid base URL: {message}"),
            ChatError::Http(message) => write!(f, "request failed: {message}"),
            ChatError::Protocol(message) => write!(f, "unexpected response: {message}"),
            ChatError::Cancelled => write!(f, "stopped"),
            ChatError::Disabled => write!(f, "AI assistant is disabled in Preferences"),
        }
    }
}

/// Joins an `http://` (or `https://` when `tls` is enabled) base URL and a relative path with exactly one slash.
pub fn join_url(base: &str, path: &str) -> Result<String, ChatError> {
    let base = base.trim();
    let lower = base.to_ascii_lowercase();
    #[cfg(not(feature = "tls"))]
    if lower.starts_with("https://") {
        return Err(ChatError::HttpOnly(base.to_owned()));
    }
    #[cfg(feature = "tls")]
    let rest = if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else if let Some(rest) = lower.strip_prefix("https://") {
        rest
    } else {
        return Err(ChatError::InvalidUrl(format!(
            "{base:?} must start with http:// or https://"
        )));
    };
    #[cfg(not(feature = "tls"))]
    let rest = if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else {
        return Err(ChatError::InvalidUrl(format!(
            "{base:?} must start with http://"
        )));
    };
    if rest.trim_matches('/').is_empty() {
        return Err(ChatError::InvalidUrl("missing host".to_owned()));
    }
    Ok(format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    ))
}

// --- Messages and request body --------------------------------------------------

/// One accumulated tool call from the model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// One conversation message (OpenAI chat format).
#[derive(Debug, Clone, PartialEq)]
pub enum ChatMessage {
    System(String),
    User(String),
    Assistant {
        content: String,
        tool_calls: Vec<ToolCall>,
    },
    Tool {
        call_id: String,
        content: String,
    },
}

impl ChatMessage {
    pub fn to_json(&self) -> Value {
        match self {
            ChatMessage::System(text) => json!({"role": "system", "content": text}),
            ChatMessage::User(text) => json!({"role": "user", "content": text}),
            ChatMessage::Assistant {
                content,
                tool_calls,
            } => {
                let mut message = json!({"role": "assistant", "content": content});
                if !tool_calls.is_empty() {
                    message["tool_calls"] = tool_calls
                        .iter()
                        .map(|call| {
                            json!({
                                "id": call.id,
                                "type": "function",
                                "function": {"name": call.name, "arguments": call.arguments},
                            })
                        })
                        .collect();
                }
                message
            }
            ChatMessage::Tool { call_id, content } => {
                json!({"role": "tool", "tool_call_id": call_id, "content": content})
            }
        }
    }
}

/// The streaming request body.
pub fn request_body(model: &str, messages: &[ChatMessage]) -> String {
    json!({
        "model": model,
        "stream": true,
        "messages": messages.iter().map(ChatMessage::to_json).collect::<Vec<_>>(),
        "tools": tool_definitions(),
    })
    .to_string()
}

pub const SYSTEM_PROMPT: &str =
    "You are the design assistant inside a native GUI WYSIWYG designer. \
You can only change the open design by calling the provided tools (get_design_tree, add_widget, \
set_property, move_widget, resize_widget, delete_widget, reparent_widget). Coordinates are design \
units relative to the parent. Widget ids come from the design tree. You cannot run commands, read \
or write files, or access the network. Keep replies short.";

// --- SSE parsing -----------------------------------------------------------------

/// One parsed server-sent event line.
#[derive(Debug, Clone, PartialEq)]
pub enum SseEvent {
    Data(Value),
    Done,
}

/// Parses one SSE line; blank lines, comments, and non-data fields yield `None`.
pub fn parse_sse_line(line: &str) -> Result<Option<SseEvent>, ChatError> {
    let line = line.trim_end_matches(['\r', '\n']);
    let Some(payload) = line.strip_prefix("data:") else {
        return Ok(None);
    };
    let payload = payload.trim();
    if payload.is_empty() {
        return Ok(None);
    }
    if payload == "[DONE]" {
        return Ok(Some(SseEvent::Done));
    }
    serde_json::from_str(payload)
        .map(|value| Some(SseEvent::Data(value)))
        .map_err(|e| ChatError::Protocol(format!("bad SSE JSON: {e}")))
}

/// Accumulates streamed deltas into text and tool calls.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct StreamAccumulator {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub done: bool,
}

impl StreamAccumulator {
    /// Applies one chunk; returns the new text fragment (if any).
    pub fn push(&mut self, chunk: &Value) -> Result<Option<String>, ChatError> {
        if let Some(error) = chunk.get("error") {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| error.to_string());
            return Err(ChatError::Protocol(message));
        }
        let Some(delta) = chunk.pointer("/choices/0/delta") else {
            return Ok(None);
        };
        if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
            for (position, call) in calls.iter().enumerate() {
                let index = call
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|i| i as usize)
                    .unwrap_or(position);
                while self.tool_calls.len() <= index {
                    self.tool_calls.push(ToolCall::default());
                }
                let slot = &mut self.tool_calls[index];
                if let Some(id) = call.get("id").and_then(Value::as_str) {
                    slot.id = id.to_owned();
                }
                if let Some(name) = call.pointer("/function/name").and_then(Value::as_str) {
                    slot.name.push_str(name);
                }
                match call.pointer("/function/arguments") {
                    Some(Value::String(fragment)) => slot.arguments.push_str(fragment),
                    // Some servers send arguments as an object.
                    Some(other @ Value::Object(_)) => slot.arguments = other.to_string(),
                    _ => {}
                }
            }
        }
        match delta.get("content").and_then(Value::as_str) {
            Some(text) if !text.is_empty() => {
                self.content.push_str(text);
                Ok(Some(text.to_owned()))
            }
            _ => Ok(None),
        }
    }

    /// Feeds one SSE line.
    pub fn feed_line(&mut self, line: &str) -> Result<Option<String>, ChatError> {
        match parse_sse_line(line)? {
            None => Ok(None),
            Some(SseEvent::Done) => {
                self.done = true;
                Ok(None)
            }
            Some(SseEvent::Data(chunk)) => self.push(&chunk),
        }
    }

    /// Fills in missing tool-call ids so tool results can reference them.
    pub fn finish(mut self) -> Self {
        for (index, call) in self.tool_calls.iter_mut().enumerate() {
            if call.id.is_empty() {
                call.id = format!("call_{index}");
            }
        }
        self.tool_calls.retain(|call| !call.name.is_empty());
        self
    }
}

// --- Transport ---------------------------------------------------------------------

/// Streams one POST; `on_line` returns `false` to stop reading.
pub trait Transport: Send + Sync {
    fn post_stream(
        &self,
        url: &str,
        api_key: Option<&str>,
        body: &str,
        on_line: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), ChatError>;
}

/// Plain-HTTP transport over `ureq` (no TLS features).
#[derive(Debug, Default, Clone, Copy)]
pub struct HttpTransport;

impl Transport for HttpTransport {
    fn post_stream(
        &self,
        url: &str,
        api_key: Option<&str>,
        body: &str,
        on_line: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), ChatError> {
        join_url(url, "")?;
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(300))
            .build();
        let mut request = agent
            .post(url)
            .set("Content-Type", "application/json")
            .set("Accept", "text/event-stream");
        if let Some(key) = api_key.filter(|key| !key.is_empty()) {
            request = request.set("Authorization", &format!("Bearer {key}"));
        }
        let response = match request.send_string(body) {
            Ok(response) => response,
            Err(ureq::Error::Status(code, response)) => {
                let detail = response.into_string().unwrap_or_default();
                let detail: String = detail.chars().take(300).collect();
                return Err(ChatError::Http(format!("HTTP {code}: {detail}")));
            }
            Err(error) => return Err(ChatError::Http(error.to_string())),
        };
        let reader = std::io::BufReader::new(response.into_reader());
        for line in reader.lines() {
            let line = line.map_err(|e| ChatError::Http(e.to_string()))?;
            if !on_line(&line) {
                break;
            }
        }
        Ok(())
    }
}

/// Test double: each `post_stream` replays the next scripted line list.
#[derive(Debug, Default)]
pub struct ScriptedTransport {
    scripts: Mutex<VecDeque<Result<Vec<String>, ChatError>>>,
    /// Request bodies received (for assertions).
    pub requests: Mutex<Vec<String>>,
    /// Delay between lines (lets tests exercise Stop mid-stream).
    pub line_delay: Duration,
}

impl ScriptedTransport {
    pub fn new(scripts: Vec<Result<Vec<String>, ChatError>>) -> Self {
        Self {
            scripts: Mutex::new(scripts.into()),
            requests: Mutex::new(Vec::new()),
            line_delay: Duration::ZERO,
        }
    }

    /// SSE lines for a text reply split into `chunks`.
    pub fn text_reply(chunks: &[&str]) -> Vec<String> {
        let mut lines: Vec<String> = chunks
            .iter()
            .map(|chunk| {
                format!(
                    "data: {}",
                    json!({"choices": [{"index": 0, "delta": {"content": chunk}}]})
                )
            })
            .collect();
        lines.push("data: [DONE]".to_owned());
        lines
    }

    /// SSE lines for one tool call whose arguments arrive in two fragments.
    pub fn tool_reply(id: &str, name: &str, arguments: &Value) -> Vec<String> {
        let args = arguments.to_string();
        let (head, tail) = args.split_at(args.len() / 2);
        vec![
            format!(
                "data: {}",
                json!({"choices": [{"index": 0, "delta": {"tool_calls": [
                    {"index": 0, "id": id, "type": "function",
                     "function": {"name": name, "arguments": head}}]}}]})
            ),
            format!(
                "data: {}",
                json!({"choices": [{"index": 0, "delta": {"tool_calls": [
                    {"index": 0, "function": {"arguments": tail}}]}}]})
            ),
            "data: [DONE]".to_owned(),
        ]
    }
}

impl Transport for ScriptedTransport {
    fn post_stream(
        &self,
        url: &str,
        _api_key: Option<&str>,
        body: &str,
        on_line: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), ChatError> {
        if url.to_ascii_lowercase().starts_with("https://") {
            return Err(ChatError::HttpOnly(url.to_owned()));
        }
        self.requests.lock().unwrap().push(body.to_owned());
        let script = self
            .scripts
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(ChatError::Http("no scripted response".to_owned())))?;
        for line in script {
            if !self.line_delay.is_zero() {
                std::thread::sleep(self.line_delay);
            }
            if !on_line(&line) {
                break;
            }
        }
        Ok(())
    }
}

// --- Worker ---------------------------------------------------------------------------

/// What a worker thread reports back to the UI thread.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerEvent {
    Connected {
        turn: u64,
    },
    Delta {
        turn: u64,
        text: String,
    },
    Finished {
        turn: u64,
        content: String,
        tool_calls: Vec<ToolCall>,
    },
    Failed {
        turn: u64,
        error: ChatError,
    },
}

/// Wake hook invoked after each event (the native shell posts via `UiProxy`).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

struct TurnRequest {
    url: String,
    api_key: Option<String>,
    body: String,
}

fn spawn_turn(
    transport: Arc<dyn Transport>,
    request: TurnRequest,
    turn: u64,
    cancel: Arc<AtomicBool>,
    sender: Sender<WorkerEvent>,
    wake: Option<Wake>,
) {
    std::thread::spawn(move || {
        let TurnRequest { url, api_key, body } = request;
        let send = |event: WorkerEvent| {
            let _ = sender.send(event);
            if let Some(wake) = &wake {
                wake();
            }
        };
        let mut acc = StreamAccumulator::default();
        let mut parse_error = None;
        let mut connected = false;
        let result = transport.post_stream(&url, api_key.as_deref(), &body, &mut |line| {
            if cancel.load(Ordering::SeqCst) {
                return false;
            }
            if !connected {
                connected = true;
                send(WorkerEvent::Connected { turn });
            }
            match acc.feed_line(line) {
                Ok(Some(text)) => send(WorkerEvent::Delta { turn, text }),
                Ok(None) => {}
                Err(error) => {
                    parse_error = Some(error);
                    return false;
                }
            }
            !acc.done
        });
        if cancel.load(Ordering::SeqCst) {
            send(WorkerEvent::Failed {
                turn,
                error: ChatError::Cancelled,
            });
            return;
        }
        match result.err().or(parse_error) {
            Some(error) => send(WorkerEvent::Failed { turn, error }),
            None => {
                let acc = acc.finish();
                send(WorkerEvent::Finished {
                    turn,
                    content: acc.content,
                    tool_calls: acc.tool_calls,
                });
            }
        }
    });
}

// --- Session (UI thread) -----------------------------------------------------------

/// Status line state.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatStatus {
    Idle,
    Connecting,
    Streaming,
    Error(String),
    Applied(usize),
    Stopped,
}

impl ChatStatus {
    pub fn text(&self) -> String {
        match self {
            ChatStatus::Idle => "AI: idle".to_owned(),
            ChatStatus::Connecting => "AI: connecting…".to_owned(),
            ChatStatus::Streaming => "AI: streaming…".to_owned(),
            ChatStatus::Error(message) => format!("AI error: {message}"),
            ChatStatus::Applied(count) => format!("AI: applied {count} edit(s)"),
            ChatStatus::Stopped => "AI: stopped".to_owned(),
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self, ChatStatus::Connecting | ChatStatus::Streaming)
    }
}

/// One transcript row.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptEntry {
    pub speaker: &'static str,
    pub text: String,
}

/// What [`ChatSession::pump`] changed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PumpResult {
    pub transcript_changed: bool,
    pub document_changed: bool,
}

/// The UI-thread chat controller.
pub struct ChatSession {
    pub settings: ChatSettings,
    pub status: ChatStatus,
    pub transcript: Vec<TranscriptEntry>,
    messages: Vec<ChatMessage>,
    transport: Arc<dyn Transport>,
    wake: Option<Wake>,
    sender: Sender<WorkerEvent>,
    receiver: Receiver<WorkerEvent>,
    cancel: Arc<AtomicBool>,
    turn: u64,
    rounds: usize,
    applied_this_prompt: usize,
}

impl ChatSession {
    pub fn new(settings: ChatSettings, transport: Arc<dyn Transport>, wake: Option<Wake>) -> Self {
        let (sender, receiver) = channel();
        Self {
            settings,
            status: ChatStatus::Idle,
            transcript: Vec::new(),
            messages: vec![ChatMessage::System(SYSTEM_PROMPT.to_owned())],
            transport,
            wake,
            sender,
            receiver,
            cancel: Arc::new(AtomicBool::new(false)),
            turn: 0,
            rounds: 0,
            applied_this_prompt: 0,
        }
    }

    /// Changing settings cancels the old turn before replacing its connector.
    pub fn update_settings(&mut self, settings: ChatSettings) {
        self.stop();
        self.settings = settings;
    }

    pub fn busy(&self) -> bool {
        self.status.busy()
    }

    /// Transcript rows for a DataList (the empty state when no messages yet).
    pub fn transcript_rows(&self) -> Vec<String> {
        if self.transcript.is_empty() {
            return vec![EMPTY_STATE.to_owned()];
        }
        self.transcript
            .iter()
            .map(|entry| format!("{}: {}", entry.speaker, entry.text))
            .collect()
    }

    /// Sends a user prompt with the current tree summary.
    pub fn send(&mut self, prompt: &str, shell: &EditorShell) -> Result<(), ChatError> {
        if !self.settings.enabled {
            return Err(ChatError::Disabled);
        }
        let prompt = prompt.trim();
        if prompt.is_empty() || self.busy() {
            return Ok(());
        }
        self.transcript.push(TranscriptEntry {
            speaker: "You",
            text: prompt.to_owned(),
        });
        self.messages.push(ChatMessage::User(format!(
            "{prompt}\n\nCurrent design tree:\n{}",
            tree_summary(&shell.doc, &shell.selected)
        )));
        self.rounds = 0;
        self.applied_this_prompt = 0;
        self.start_turn()
    }

    fn start_turn(&mut self) -> Result<(), ChatError> {
        if !self.settings.enabled {
            return Err(ChatError::Disabled);
        }
        let url = match self.settings.endpoint() {
            Ok(url) => url,
            Err(error) => {
                self.status = ChatStatus::Error(error.to_string());
                return Err(error);
            }
        };
        if self.settings.model.trim().is_empty() {
            let error = ChatError::InvalidUrl("set a model name first".to_owned());
            self.status = ChatStatus::Error("set a model name first".to_owned());
            return Err(error);
        }
        self.turn += 1;
        self.cancel = Arc::new(AtomicBool::new(false));
        self.status = ChatStatus::Connecting;
        self.transcript.push(TranscriptEntry {
            speaker: "AI",
            text: String::new(),
        });
        spawn_turn(
            Arc::clone(&self.transport),
            TurnRequest {
                url,
                api_key: self.settings.api_key.clone(),
                body: request_body(self.settings.model.trim(), &self.messages),
            },
            self.turn,
            Arc::clone(&self.cancel),
            self.sender.clone(),
            self.wake.clone(),
        );
        Ok(())
    }

    /// Cancels the running turn; late worker events are ignored.
    pub fn stop(&mut self) {
        if !self.busy() {
            return;
        }
        self.cancel.store(true, Ordering::SeqCst);
        self.turn += 1; // orphan the running worker
        self.drop_empty_ai_row();
        self.status = ChatStatus::Stopped;
    }

    fn drop_empty_ai_row(&mut self) {
        if matches!(self.transcript.last(), Some(entry) if entry.speaker == "AI" && entry.text.is_empty())
        {
            self.transcript.pop();
        }
    }

    /// Drains worker events, applies tool calls to `shell`, and starts the
    /// follow-up turn. Call from the UI loop.
    pub fn pump(&mut self, shell: &mut EditorShell) -> PumpResult {
        let mut result = PumpResult::default();
        if !self.settings.enabled {
            self.stop();
            return result;
        }
        while let Ok(event) = self.receiver.try_recv() {
            let turn = match &event {
                WorkerEvent::Connected { turn }
                | WorkerEvent::Delta { turn, .. }
                | WorkerEvent::Finished { turn, .. }
                | WorkerEvent::Failed { turn, .. } => *turn,
            };
            if turn != self.turn {
                continue;
            }
            match event {
                WorkerEvent::Connected { .. } => self.status = ChatStatus::Streaming,
                WorkerEvent::Delta { text, .. } => {
                    self.status = ChatStatus::Streaming;
                    if let Some(entry) = self.transcript.last_mut() {
                        entry.text.push_str(&text);
                    }
                    result.transcript_changed = true;
                }
                WorkerEvent::Failed { error, .. } => {
                    self.drop_empty_ai_row();
                    self.status = if error == ChatError::Cancelled {
                        ChatStatus::Stopped
                    } else {
                        ChatStatus::Error(error.to_string())
                    };
                    result.transcript_changed = true;
                }
                WorkerEvent::Finished {
                    content,
                    tool_calls,
                    ..
                } => {
                    self.drop_empty_ai_row();
                    result.transcript_changed = true;
                    self.messages.push(ChatMessage::Assistant {
                        content,
                        tool_calls: tool_calls.clone(),
                    });
                    if tool_calls.is_empty() {
                        self.status = if self.applied_this_prompt > 0 {
                            ChatStatus::Applied(self.applied_this_prompt)
                        } else {
                            ChatStatus::Idle
                        };
                        continue;
                    }
                    for call in &tool_calls {
                        let outcome = execute_tool(shell, &call.name, &call.arguments);
                        if outcome.applied > 0 {
                            result.document_changed = true;
                            self.applied_this_prompt += outcome.applied;
                        }
                        self.transcript.push(TranscriptEntry {
                            speaker: "Tool",
                            text: format!("{} → {}", call.name, outcome.summary),
                        });
                        self.messages.push(ChatMessage::Tool {
                            call_id: call.id.clone(),
                            content: format!(
                                "{}\n\nUpdated design tree:\n{}",
                                outcome.summary,
                                tree_summary(&shell.doc, &shell.selected)
                            ),
                        });
                    }
                    self.rounds += 1;
                    if self.rounds >= MAX_TOOL_ROUNDS {
                        self.status = ChatStatus::Error(format!(
                            "stopped after {MAX_TOOL_ROUNDS} tool rounds ({} edit(s) applied)",
                            self.applied_this_prompt
                        ));
                    } else {
                        let _ = self.start_turn();
                    }
                }
            }
        }
        result
    }
}

// --- Tools ---------------------------------------------------------------------------

/// JSON schema for the design tools (OpenAI `tools` array).
pub fn tool_definitions() -> Value {
    let id = json!({"type": "integer", "description": "Widget id from the design tree"});
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({"type": "function", "function": {
            "name": name, "description": description,
            "parameters": {"type": "object", "properties": properties, "required": required}}})
    };
    json!([
        tool("get_design_tree", "Return the widget tree and current selection.", json!({}), &[]),
        tool(
            "add_widget",
            "Add a widget. kind is a WidgetKind name such as Button, Label, TextInput, Checkbox, Container.",
            json!({"kind": {"type": "string"}, "parent_id": id, "x": {"type": "integer"},
                   "y": {"type": "integer"}, "width": {"type": "integer"},
                   "height": {"type": "integer"}, "text": {"type": "string"}}),
            &["kind"],
        ),
        tool(
            "set_property",
            "Set a property: text, checked, value, step, range ([min,max]), group_name, link_url, \
             image_source, date_value, selected_index, split_ratio, tab_items (array), \
             data_list_items (array), container_direction (vertical|horizontal). null clears it.",
            json!({"id": id, "field": {"type": "string"}, "value": {}}),
            &["id", "field", "value"],
        ),
        tool("move_widget", "Move a widget to x,y within its parent.",
            json!({"id": id, "x": {"type": "integer"}, "y": {"type": "integer"}}), &["id", "x", "y"]),
        tool("resize_widget", "Resize a widget.",
            json!({"id": id, "width": {"type": "integer"}, "height": {"type": "integer"}}),
            &["id", "width", "height"]),
        tool("delete_widget", "Delete a widget and its children.", json!({"id": id}), &["id"]),
        tool("reparent_widget", "Move a widget under a new parent container.",
            json!({"id": id, "parent_id": id}), &["id", "parent_id"]),
    ])
}

/// Result of one tool call.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutcome {
    pub summary: String,
    /// Commands applied through the history (0 for reads and errors).
    pub applied: usize,
}

impl ToolOutcome {
    fn error(message: impl Into<String>) -> Self {
        Self {
            summary: format!("error: {}", message.into()),
            applied: 0,
        }
    }
}

/// Compact tree summary: one indented line per node.
pub fn tree_summary(doc: &DesignDocument, selected: &[NodeId]) -> String {
    fn walk(doc: &DesignDocument, parent: Option<NodeId>, depth: usize, out: &mut String) {
        let mut children: Vec<&DesignNode> =
            doc.nodes.iter().filter(|n| n.parent == parent).collect();
        children.sort_by_key(|n| n.z);
        for node in children {
            out.push_str(&"  ".repeat(depth));
            out.push_str(&format!("#{} {}", node.id.0, kind_name(node.kind)));
            if let Some(text) = &node.props.text {
                out.push_str(&format!(" {text:?}"));
            }
            if let LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } = node.layout
            {
                out.push_str(&format!(" @({x},{y} {width}x{height})"));
            }
            out.push('\n');
            walk(doc, Some(node.id), depth + 1, out);
        }
    }
    let mut out = String::new();
    walk(doc, None, 0, &mut out);
    out.push_str("selected: ");
    if selected.is_empty() {
        out.push_str("none");
    } else {
        out.push_str(
            &selected
                .iter()
                .map(|id| format!("#{}", id.0))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    out
}

fn arg_i64(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_f64().map(|f| f.round() as i64))
            .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    })
}

fn arg_i32(args: &Value, key: &str) -> Option<i32> {
    arg_i64(args, key).and_then(|v| i32::try_from(v).ok())
}

fn arg_id(args: &Value, key: &str, doc: &DesignDocument) -> Result<NodeId, String> {
    let raw = arg_i64(args, key).ok_or_else(|| format!("missing integer {key}"))?;
    let id = NodeId(u64::try_from(raw).map_err(|_| format!("bad {key}"))?);
    doc.find_node(id)
        .map(|_| id)
        .ok_or_else(|| format!("no widget #{raw}"))
}

fn absolute_rect(node: &DesignNode) -> Option<Rect> {
    match node.layout {
        LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } => Some(Rect {
            x,
            y,
            width,
            height,
        }),
        LayoutProps::Flow { .. } => None,
    }
}

fn string_list(value: &Value) -> Option<Vec<String>> {
    value.as_array().map(|items| {
        items
            .iter()
            .map(|item| match item {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect()
    })
}

/// Maps a field name + JSON value onto a typed property.
pub fn parse_prop(field: &str, value: &Value) -> Result<(PropField, Option<PropValue>), String> {
    let text = || value.as_str().map(str::to_owned);
    let int = || {
        value
            .as_i64()
            .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()))
    };
    let field_key = field.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    let (field, parsed) = match field_key.as_str() {
        "text" | "label" | "title" => (PropField::Text, text().map(PropValue::Text)),
        "checked" => (PropField::Checked, value.as_bool().map(PropValue::Checked)),
        "value" => (
            PropField::Value,
            int()
                .and_then(|v| i32::try_from(v).ok())
                .map(PropValue::Value),
        ),
        "step" => (
            PropField::Step,
            int()
                .and_then(|v| i32::try_from(v).ok())
                .map(PropValue::Step),
        ),
        "range" => (
            PropField::Range,
            value.as_array().and_then(|pair| match pair.as_slice() {
                [min, max] => Some(PropValue::Range(min.as_i64()? as i32, max.as_i64()? as i32)),
                _ => None,
            }),
        ),
        "group_name" => (PropField::GroupName, text().map(PropValue::GroupName)),
        "link_url" | "url" => (PropField::LinkUrl, text().map(PropValue::LinkUrl)),
        "image_source" => (PropField::ImageSource, text().map(PropValue::ImageSource)),
        "date_value" => (PropField::DateValue, text().map(PropValue::DateValue)),
        "selected_index" => (
            PropField::SelectedIndex,
            int()
                .and_then(|v| usize::try_from(v).ok())
                .map(PropValue::SelectedIndex),
        ),
        "split_ratio" => (
            PropField::SplitRatio,
            int()
                .and_then(|v| u8::try_from(v).ok())
                .map(PropValue::SplitRatio),
        ),
        "tab_items" => (
            PropField::TabItems,
            string_list(value).map(PropValue::TabItems),
        ),
        "data_list_items" | "items" => (
            PropField::DataListItems,
            string_list(value).map(PropValue::DataListItems),
        ),
        "container_direction" | "direction" => (
            PropField::ContainerDirection,
            match value.as_str().map(str::to_ascii_lowercase).as_deref() {
                Some("vertical") => Some(PropValue::ContainerDirection(Direction::Vertical)),
                Some("horizontal") => Some(PropValue::ContainerDirection(Direction::Horizontal)),
                _ => None,
            },
        ),
        other => return Err(format!("unsupported field {other:?}")),
    };
    if parsed.is_none() && !value.is_null() {
        return Err(format!("bad value {value} for {field_key}"));
    }
    Ok((field, parsed))
}

/// Builds the command for one tool call against the current document.
/// `Ok(None)` means a read-only tool.
pub fn tool_command(
    doc: &DesignDocument,
    name: &str,
    args: &Value,
) -> Result<Option<EditorCommand>, String> {
    match name {
        "get_design_tree" => Ok(None),
        "add_widget" => {
            let kind_text = args
                .get("kind")
                .and_then(Value::as_str)
                .ok_or("missing kind")?;
            let kind = kind_from_str(kind_text.trim())
                .ok_or_else(|| format!("unknown widget kind {kind_text:?}"))?;
            if kind == native_gui::WidgetKind::Window {
                return Err("cannot add another Window".to_owned());
            }
            let parent = match args.get("parent_id").filter(|v| !v.is_null()) {
                Some(_) => arg_id(args, "parent_id", doc)?,
                None => doc.window_node().map(|n| n.id).ok_or("no window root")?,
            };
            let mut node = DesignNode::new(NodeId(doc.next_node_id), kind, Some(parent));
            node.layout = LayoutProps::Absolute {
                x: arg_i32(args, "x").unwrap_or(16),
                y: arg_i32(args, "y").unwrap_or(16),
                width: arg_i32(args, "width").unwrap_or(120).max(1),
                height: arg_i32(args, "height").unwrap_or(32).max(1),
            };
            node.z = doc.next_z(Some(parent));
            if let Some(text) = args.get("text").and_then(Value::as_str) {
                node.props.text = Some(text.to_owned());
            }
            let errors = validate_node(&node);
            if !errors.is_empty() {
                return Err(errors
                    .iter()
                    .map(|e| e.message.clone())
                    .collect::<Vec<_>>()
                    .join("; "));
            }
            Ok(Some(EditorCommand::AddNode {
                nodes: vec![node],
                index: doc.nodes.len(),
            }))
        }
        "set_property" => {
            let id = arg_id(args, "id", doc)?;
            let field = args
                .get("field")
                .and_then(Value::as_str)
                .ok_or("missing field")?;
            let (field, new) = parse_prop(field, args.get("value").unwrap_or(&Value::Null))?;
            let old = super::shell::current_value(doc.find_node(id).expect("checked"), field);
            Ok(Some(EditorCommand::SetProp {
                id,
                field,
                old,
                new,
            }))
        }
        "move_widget" => {
            let id = arg_id(args, "id", doc)?;
            let rect = absolute_rect(doc.find_node(id).expect("checked"))
                .ok_or("widget uses flow layout; move is not available")?;
            let to = (
                arg_i32(args, "x").ok_or("missing x")?,
                arg_i32(args, "y").ok_or("missing y")?,
            );
            Ok(Some(EditorCommand::MoveNode {
                id,
                from: (rect.x, rect.y),
                to,
            }))
        }
        "resize_widget" => {
            let id = arg_id(args, "id", doc)?;
            let from = absolute_rect(doc.find_node(id).expect("checked"))
                .ok_or("widget uses flow layout; resize is not available")?;
            let to = Rect {
                width: arg_i32(args, "width").ok_or("missing width")?.max(1),
                height: arg_i32(args, "height").ok_or("missing height")?.max(1),
                ..from
            };
            Ok(Some(EditorCommand::ResizeNode { id, from, to }))
        }
        "delete_widget" => {
            let id = arg_id(args, "id", doc)?;
            if doc.find_node(id).and_then(|n| n.parent).is_none() {
                return Err("cannot delete the window root".to_owned());
            }
            let ids = doc.subtree_ids(id);
            let positions: Vec<usize> = doc
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| ids.contains(&n.id))
                .map(|(i, _)| i)
                .collect();
            let index = positions[0];
            if positions.iter().enumerate().any(|(k, p)| *p != index + k)
                || doc.nodes[index].id != id
            {
                return Err("subtree is not contiguous; delete its children first".to_owned());
            }
            Ok(Some(EditorCommand::RemoveNode {
                nodes: doc.nodes[index..index + positions.len()].to_vec(),
                index,
            }))
        }
        "reparent_widget" => {
            let id = arg_id(args, "id", doc)?;
            let new_parent = arg_id(args, "parent_id", doc)?;
            if doc.subtree_ids(id).contains(&new_parent) {
                return Err("cannot move a widget into itself".to_owned());
            }
            let node = doc.find_node(id).expect("checked");
            if node.parent.is_none() {
                return Err("cannot reparent the window root".to_owned());
            }
            Ok(Some(EditorCommand::ReparentNode {
                id,
                old_parent: node.parent,
                new_parent: Some(new_parent),
                old_z: node.z,
                new_z: doc.next_z(Some(new_parent)),
            }))
        }
        other => Err(format!(
            "tool {other:?} is not available; only design-editing tools are allowed"
        )),
    }
}

/// Runs one tool call against the shell (through the undo history).
pub fn execute_tool(shell: &mut EditorShell, name: &str, arguments: &str) -> ToolOutcome {
    let args: Value = if arguments.trim().is_empty() {
        json!({})
    } else {
        match serde_json::from_str(arguments) {
            Ok(value) => value,
            Err(error) => return ToolOutcome::error(format!("arguments are not JSON: {error}")),
        }
    };
    match tool_command(&shell.doc, name, &args) {
        Err(message) => ToolOutcome::error(message),
        Ok(None) => ToolOutcome {
            summary: tree_summary(&shell.doc, &shell.selected),
            applied: 0,
        },
        Ok(Some(command)) => {
            let added = match &command {
                EditorCommand::AddNode { nodes, .. } => nodes.first().map(|n| n.id),
                _ => None,
            };
            match shell.apply_command(command) {
                Ok(()) => {
                    if let Some(id) = added {
                        // Keep the minted-id counter ahead of the new node.
                        shell.doc.next_node_id = shell.doc.next_node_id.max(id.0 + 1);
                        shell.select(Some(id));
                    }
                    ToolOutcome {
                        summary: match added {
                            Some(id) => format!("ok: added #{}", id.0),
                            None => "ok".to_owned(),
                        },
                        applied: 1,
                    }
                }
                Err(message) => ToolOutcome::error(message),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn pump_until(
        session: &mut ChatSession,
        shell: &mut EditorShell,
        done: impl Fn(&ChatSession) -> bool,
    ) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            session.pump(shell);
            if done(session) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("timed out; status {:?}", session.status);
    }

    #[test]
    fn tree_summary_includes_every_selected_node() {
        let shell = EditorShell::new("Selection context");
        assert!(tree_summary(&shell.doc, &[]).ends_with("selected: none"));
        assert!(tree_summary(&shell.doc, &[NodeId(10), NodeId(20)]).ends_with("selected: #10, #20"));
    }

    #[test]
    fn http_transport_streams_from_local_openai_compatible_server() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = std::io::BufReader::new(socket.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            assert!(first.starts_with("POST /v1/chat/completions HTTP/1.1"));
            let mut content_length = 0;
            let mut has_auth = false;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                if header == "\r\n" {
                    break;
                }
                if let Some(length) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                    content_length = length.trim().parse::<usize>().unwrap();
                }
                if header.trim() == "Authorization: Bearer test-key" {
                    has_auth = true;
                }
            }
            assert!(has_auth, "optional bearer header is present");
            let mut body = vec![0; content_length];
            reader.read_exact(&mut body).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(body["model"], "test-model");
            assert_eq!(body["stream"], true);
            assert!(body["tools"].is_array());
            let stream =
                ScriptedTransport::text_reply(&["Hello ", "from localhost"]).join("\n\n") + "\n\n";
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", stream.len(), stream).unwrap();
        });
        let settings = ChatSettings {
            enabled: true,
            base_url: format!("http://{address}/v1"),
            model: "test-model".to_owned(),
            api_key: Some("test-key".to_owned()),
            ..ChatSettings::default()
        };
        let mut session = ChatSession::new(settings, Arc::new(HttpTransport), None);
        let mut shell = EditorShell::new("Local HTTP test");
        session.send("hello", &shell).unwrap();
        pump_until(&mut session, &mut shell, |session| !session.busy());
        assert_eq!(session.status, ChatStatus::Idle);
        assert!(session
            .transcript_rows()
            .iter()
            .any(|row| row.contains("Hello from localhost")));
        server.join().unwrap();
    }

    #[test]
    fn enabled_is_opt_in_and_missing_field_is_safe() {
        assert!(!ChatSettings::default().enabled);
        let old: ChatSettings = serde_json::from_str(r#"{"model":"old-model"}"#).unwrap();
        assert!(!old.enabled);
        let transport = Arc::new(ScriptedTransport::new(vec![]));
        let mut session = ChatSession::new(old, transport.clone(), None);
        assert_eq!(
            session.send("change the design", &EditorShell::new("Disabled")),
            Err(ChatError::Disabled)
        );
        assert!(session.transcript.is_empty());
        assert!(transport.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn settings_round_trip_all_fields_with_and_without_key() {
        let dir =
            std::env::temp_dir().join(format!("wysiwyg-chat-round-trip-{}", std::process::id()));
        let path = ChatSettings::store_path(&dir);
        for api_key in [None, Some("test-token".to_owned())] {
            let settings = ChatSettings {
                enabled: true,
                provider: Provider::Custom,
                base_url: "http://localhost:12345/v1".to_owned(),
                model: "local-model".to_owned(),
                api_key,
            };
            settings.save(&path).unwrap();
            assert_eq!(ChatSettings::load(&path), settings);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn disabling_cancels_queued_tool_edits() {
        let transport = Arc::new(ScriptedTransport::new(vec![Ok(
            ScriptedTransport::tool_reply("call", "add_widget", &json!({"kind":"Button"})),
        )]));
        let settings = ChatSettings {
            enabled: true,
            ..ChatSettings::default()
        };
        let mut session = ChatSession::new(settings.clone(), transport, None);
        let mut shell = EditorShell::new("Disabled while streaming");
        session.send("add a button", &shell).unwrap();
        session.update_settings(ChatSettings {
            enabled: false,
            ..settings
        });
        for _ in 0..10 {
            session.pump(&mut shell);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(shell.doc.nodes.len(), 1);
        assert!(!session.busy());
    }

    #[test]
    fn joins_urls_and_refuses_https() {
        assert_eq!(
            join_url(OLLAMA_BASE_URL, "chat/completions").unwrap(),
            "http://127.0.0.1:11434/v1/chat/completions"
        );
        assert_eq!(
            join_url("http://localhost:8000/v1/", "/chat/completions").unwrap(),
            "http://localhost:8000/v1/chat/completions"
        );
        #[cfg(not(feature = "tls"))]
        {
            let err = join_url("https://api.example.com/v1", "chat/completions").unwrap_err();
            assert!(matches!(err, ChatError::HttpOnly(_)));
            assert!(err.to_string().contains("http://"));
        }
        #[cfg(feature = "tls")]
        {
            assert_eq!(
                join_url("https://api.example.com/v1", "chat/completions").unwrap(),
                "https://api.example.com/v1/chat/completions"
            );
        }
        assert!(matches!(
            join_url("ftp://x", "a"),
            Err(ChatError::InvalidUrl(_))
        ));
        assert!(join_url("http://", "a").is_err());
    }

    #[test]
    fn presets_and_settings_round_trip_without_leaking_key() {
        let mut settings = ChatSettings::default();
        settings.set_provider(Provider::Vllm);
        assert_eq!(settings.base_url, VLLM_BASE_URL);
        settings.api_key = Some("secret-token".to_owned());
        assert!(!format!("{settings:?}").contains("secret-token"));
        settings.set_provider(Provider::Custom);
        assert_eq!(settings.base_url, VLLM_BASE_URL, "custom keeps the URL");
        let dir = std::env::temp_dir().join(format!("ngr-ai-chat-{}", std::process::id()));
        let path = ChatSettings::store_path(&dir);
        settings.save(&path).unwrap();
        assert_eq!(ChatSettings::load(&path), settings);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_sse_text_and_tool_deltas() {
        assert_eq!(parse_sse_line("").unwrap(), None);
        assert_eq!(parse_sse_line(": keepalive").unwrap(), None);
        assert_eq!(
            parse_sse_line("data: [DONE]").unwrap(),
            Some(SseEvent::Done)
        );
        assert!(parse_sse_line("data: {oops").is_err());
        let mut acc = StreamAccumulator::default();
        for line in ScriptedTransport::text_reply(&["Hel", "lo"]) {
            acc.feed_line(&line).unwrap();
        }
        assert_eq!(acc.content, "Hello");
        assert!(acc.done);
        let mut acc = StreamAccumulator::default();
        for line in
            ScriptedTransport::tool_reply("c1", "move_widget", &json!({"id": 2, "x": 5, "y": 6}))
        {
            acc.feed_line(&line).unwrap();
        }
        let acc = acc.finish();
        assert_eq!(acc.tool_calls.len(), 1);
        assert_eq!(acc.tool_calls[0].name, "move_widget");
        let args: Value = serde_json::from_str(&acc.tool_calls[0].arguments).unwrap();
        assert_eq!(args["x"], 5);
        let mut acc = StreamAccumulator::default();
        assert!(acc
            .feed_line(r#"data: {"error":{"message":"model not found"}}"#)
            .is_err());
    }

    #[test]
    fn tool_calls_apply_through_history_and_undo_exactly() {
        let mut shell = EditorShell::new("t");
        let original = shell.doc.clone();
        let out = execute_tool(
            &mut shell,
            "add_widget",
            r#"{"kind":"Button","x":10,"y":20,"text":"OK"}"#,
        );
        assert_eq!(out.applied, 1, "{out:?}");
        let id = shell.doc.nodes.last().unwrap().id;
        assert_eq!(
            shell.doc.nodes.last().unwrap().props.text.as_deref(),
            Some("OK")
        );
        for (name, args) in [
            (
                "set_property",
                json!({"id": id.0, "field": "text", "value": "Go"}),
            ),
            ("move_widget", json!({"id": id.0, "x": 40, "y": 50})),
            (
                "resize_widget",
                json!({"id": id.0, "width": 200, "height": 40}),
            ),
        ] {
            assert_eq!(
                execute_tool(&mut shell, name, &args.to_string()).applied,
                1,
                "{name}"
            );
        }
        let after_edits = shell.doc.clone();
        assert_eq!(
            absolute_rect(shell.doc.find_node(id).unwrap()),
            Some(Rect {
                x: 40,
                y: 50,
                width: 200,
                height: 40
            })
        );
        assert_eq!(
            execute_tool(
                &mut shell,
                "delete_widget",
                &json!({"id": id.0}).to_string()
            )
            .applied,
            1
        );
        assert!(shell.doc.find_node(id).is_none());
        assert!(shell.undo());
        assert_eq!(shell.doc, after_edits);
        while shell.undo() {}
        assert_eq!(shell.doc.nodes, original.nodes);
    }

    #[test]
    fn refuses_non_design_tools_and_bad_input() {
        let mut shell = EditorShell::new("t");
        let before = shell.doc.clone();
        for (name, args) in [
            ("run_shell", r#"{"cmd":"rm -rf /"}"#),
            ("delete_file", r#"{"path":"/etc"}"#),
            ("add_widget", r#"{"kind":"Nope"}"#),
            ("add_widget", r#"{"kind":"Window"}"#),
            ("move_widget", r#"{"id":999,"x":1,"y":1}"#),
            ("set_property", "not json"),
        ] {
            let out = execute_tool(&mut shell, name, args);
            assert_eq!(out.applied, 0, "{name}");
            assert!(out.summary.starts_with("error"), "{name}: {}", out.summary);
        }
        let root = shell.doc.window_node().unwrap().id;
        assert!(execute_tool(
            &mut shell,
            "delete_widget",
            &json!({"id": root.0}).to_string()
        )
        .summary
        .starts_with("error"));
        assert_eq!(shell.doc, before);
        assert!(!shell.history.can_undo());
    }

    #[test]
    fn scripted_session_streams_text_then_runs_tool_loop() {
        let transport = Arc::new(ScriptedTransport::new(vec![
            Ok(ScriptedTransport::text_reply(&["Hi", " there", "!"])),
            Ok(ScriptedTransport::tool_reply(
                "c1",
                "add_widget",
                &json!({"kind": "Label", "text": "Hello"}),
            )),
            Ok(ScriptedTransport::text_reply(&["Added a label."])),
        ]));
        let mut shell = EditorShell::new("t");
        let mut session = ChatSession::new(
            ChatSettings {
                enabled: true,
                ..ChatSettings::default()
            },
            transport.clone(),
            None,
        );
        assert_eq!(session.transcript_rows(), vec![EMPTY_STATE.to_owned()]);
        session.send("hello", &shell).unwrap();
        pump_until(&mut session, &mut shell, |s| !s.busy());
        assert_eq!(session.transcript.last().unwrap().text, "Hi there!");
        assert_eq!(session.status, ChatStatus::Idle);

        session.send("add a label", &shell).unwrap();
        pump_until(&mut session, &mut shell, |s| !s.busy());
        assert_eq!(session.status, ChatStatus::Applied(1));
        assert!(shell
            .doc
            .nodes
            .iter()
            .any(|n| n.props.text.as_deref() == Some("Hello")));
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        let follow_up: Value = serde_json::from_str(&requests[2]).unwrap();
        assert_eq!(follow_up["stream"], true);
        let messages = follow_up["messages"].as_array().unwrap();
        assert_eq!(messages.last().unwrap()["role"], "tool");
        assert!(messages.last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("Updated design tree"));
        drop(requests);
        assert!(shell.undo());
        assert!(!shell
            .doc
            .nodes
            .iter()
            .any(|n| n.props.text.as_deref() == Some("Hello")));
    }

    #[test]
    fn stop_cancels_and_https_reports_http_only() {
        let mut transport =
            ScriptedTransport::new(vec![Ok(ScriptedTransport::text_reply(&["a"; 50]))]);
        transport.line_delay = Duration::from_millis(20);
        let mut shell = EditorShell::new("t");
        let mut session = ChatSession::new(
            ChatSettings {
                enabled: true,
                ..ChatSettings::default()
            },
            Arc::new(transport),
            None,
        );
        session.send("go", &shell).unwrap();
        pump_until(&mut session, &mut shell, |s| {
            s.status == ChatStatus::Streaming
        });
        session.stop();
        assert_eq!(session.status, ChatStatus::Stopped);
        std::thread::sleep(Duration::from_millis(80));
        let len = session.transcript.last().unwrap().text.len();
        session.pump(&mut shell);
        assert_eq!(session.status, ChatStatus::Stopped);
        assert_eq!(
            session.transcript.last().unwrap().text.len(),
            len,
            "late deltas ignored"
        );

        let mut settings = ChatSettings::default();
        settings.set_provider(Provider::Custom);
        settings.enabled = true;
        settings.base_url = "https://example.com/v1".to_owned();
        let mut session = ChatSession::new(settings, Arc::new(ScriptedTransport::default()), None);
        #[cfg(not(feature = "tls"))]
        {
            assert!(matches!(
                session.send("hi", &shell),
                Err(ChatError::HttpOnly(_))
            ));
            assert!(session.status.text().contains("http://"));
        }
        #[cfg(feature = "tls")]
        {
            assert!(session.send("hi", &shell).is_ok());
        }
    }
}
