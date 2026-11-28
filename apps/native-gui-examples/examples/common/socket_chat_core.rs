//! Backend-agnostic socket-chat model for the socket-chat example pair
//! (ASYNC-006).
//!
//! A worker thread owns one line-oriented chat connection (a real TCP socket
//! or the deterministic scripted double) and a shared transcript. Socket
//! reads and UI outbox sends are drained on the same loop and published to a
//! `DataList` plus a status label through a [`UiProxy`] — socket threads
//! never touch `Ui`. Reconnecting spawns a fresh worker against the same
//! transcript, so history survives a dropped session.
//!
//! Only the shared `Ui`/`UiProxy` API is used — never backend or platform
//! types; the transport stays out of the library. The native demo talks to
//! the in-process [`EchoServer`] (std-only), while `mock_socket_chat` drives
//! [`ScriptedLink`] with full control over delivery, closure, and failures.
//!
//! Lifecycle doctrine (B-506/B-530): transcript publishes are coalescent
//! lossy telemetry, while the final status, transcript, and completion token
//! are posted losslessly with a bounded deadline.

#![allow(dead_code)]

use native_gui::{TaskCommand, TaskToken, UiProxy, WidgetId};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// How long the worker waits between socket polls when no data is pending.
pub const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Socket read timeout for one poll.
pub const READ_TIMEOUT: Duration = Duration::from_millis(50);
/// Deadline for the lossless final commit (B-506 bounded-lossless contract).
pub const LOSSLESS_TIMEOUT: Duration = Duration::from_secs(5);
/// Greeting the echo server sends on every accepted connection.
pub const ECHO_GREETING: &str = "welcome to the local echo server — every line is echoed back";

/// Label used for locally sent transcript rows.
pub const SELF_LABEL: &str = "you";
/// Label used for lines received from the peer.
pub const PEER_LABEL: &str = "peer";

// ---------------------------------------------------------------------------
// Transcript
// ---------------------------------------------------------------------------

/// The shared conversation transcript (survives reconnects).
#[derive(Debug, Clone, Default)]
pub struct Transcript {
    rows: Vec<String>,
    next_index: u32,
}

impl Transcript {
    /// Appends one directed message and returns its row.
    pub fn push(&mut self, who: &str, text: &str) -> String {
        self.next_index += 1;
        let mut row = String::new();
        let _ = write!(row, "[{:02}] {who}: {text}", self.next_index);
        self.rows.push(row.clone());
        row
    }

    /// A snapshot of the rows (what the list widget shows).
    pub fn rows(&self) -> Vec<String> {
        self.rows.clone()
    }

    /// How many messages the transcript holds.
    pub fn messages(&self) -> u32 {
        self.next_index
    }

    /// Whether the transcript is still empty.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// The transcript handle all workers share.
pub type SharedTranscript = Arc<Mutex<Transcript>>;

/// Creates an empty shared transcript.
pub fn shared_transcript() -> SharedTranscript {
    Arc::new(Mutex::new(Transcript::default()))
}

fn transcript_messages(transcript: &SharedTranscript) -> u32 {
    transcript
        .lock()
        .map(|transcript| transcript.messages())
        .unwrap_or_default()
}

fn transcript_rows(transcript: &SharedTranscript) -> Vec<String> {
    transcript
        .lock()
        .map(|transcript| transcript.rows())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Link contract
// ---------------------------------------------------------------------------

/// One read attempt's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    /// A complete line arrived (without its terminator).
    Line(String),
    /// Nothing was available within this poll.
    Pending,
    /// The peer closed the connection.
    Closed,
}

/// A line-oriented chat transport. Implementations may block for at most
/// one poll interval per read.
pub trait ChatLink: Send {
    /// A short description for the status line (address, double name…).
    fn describe(&self) -> String;
    /// Sends one line (the transport appends the newline).
    fn send_line(&mut self, line: &str) -> Result<(), String>;
    /// Reads the next line.
    fn read_line(&mut self) -> Result<ReadOutcome, String>;
}

// ---------------------------------------------------------------------------
// Real link: TCP
// ---------------------------------------------------------------------------

/// The real transport: a TCP socket with poll-sized read timeouts.
pub struct TcpLink {
    stream: TcpStream,
    pending: Vec<u8>,
    peer: String,
}

impl TcpLink {
    /// Connects to `addr` (`host:port`).
    pub fn connect(addr: &str) -> io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_read_timeout(Some(READ_TIMEOUT))?;
        let _ = stream.set_nodelay(true);
        let peer = stream
            .peer_addr()
            .map(|addr| addr.to_string())
            .unwrap_or_else(|_| addr.to_owned());
        Ok(Self {
            stream,
            pending: Vec::new(),
            peer,
        })
    }

    /// Splits one complete line out of the pending byte buffer.
    fn take_line(&mut self) -> Option<String> {
        let index = self.pending.iter().position(|byte| *byte == b'\n')?;
        let mut line: Vec<u8> = self.pending.drain(..=index).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        Some(String::from_utf8_lossy(&line).into_owned())
    }
}

impl ChatLink for TcpLink {
    fn describe(&self) -> String {
        self.peer.clone()
    }

    fn send_line(&mut self, line: &str) -> Result<(), String> {
        let mut payload = line.as_bytes().to_vec();
        payload.push(b'\n');
        self.stream
            .write_all(&payload)
            .and_then(|()| self.stream.flush())
            .map_err(|error| error.to_string())
    }

    fn read_line(&mut self) -> Result<ReadOutcome, String> {
        if let Some(line) = self.take_line() {
            return Ok(ReadOutcome::Line(line));
        }
        let mut buffer = [0u8; 4096];
        match self.stream.read(&mut buffer) {
            Ok(0) => Ok(ReadOutcome::Closed),
            Ok(read) => {
                self.pending.extend_from_slice(&buffer[..read]);
                Ok(match self.take_line() {
                    Some(line) => ReadOutcome::Line(line),
                    None => ReadOutcome::Pending,
                })
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(ReadOutcome::Pending)
            }
            Err(error) => Err(error.to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// In-process echo server (native demo)
// ---------------------------------------------------------------------------

/// A std-only echo server: greets each connection and echoes every line back.
pub struct EchoServer {
    port: u16,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

/// The port screenshot mode asks for first, so the address in the window
/// reads the same on every capture; a busy port falls back to an ephemeral one.
pub const SCREENSHOT_ECHO_PORT: u16 = 47_812;

/// Binds `preferred` when it is free, otherwise an ephemeral localhost port.
fn bind_echo_listener(preferred: Option<u16>) -> io::Result<TcpListener> {
    if let Some(port) = preferred {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(listener);
        }
    }
    TcpListener::bind(("127.0.0.1", 0))
}

impl EchoServer {
    /// Starts the server on an ephemeral localhost port
    /// ([`SCREENSHOT_ECHO_PORT`] first under `NATIVE_GUI_SCREENSHOT_MODE`).
    pub fn start() -> io::Result<Self> {
        let screenshot_mode = std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some();
        let listener = bind_echo_listener(screenshot_mode.then_some(SCREENSHOT_ECHO_PORT))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let join = thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        thread::spawn(move || {
                            let _ = serve_echo(stream);
                        });
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(10)),
                }
            }
        });
        Ok(Self {
            port,
            stop,
            join: Some(join),
        })
    }

    /// The ephemeral port the server bound.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The `host:port` address clients connect to.
    pub fn addr(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Stops accepting and joins the accept thread.
    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn serve_echo(mut stream: TcpStream) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    stream.write_all(ECHO_GREETING.as_bytes())?;
    stream.write_all(b"\n")?;
    let _ = stream.flush();

    let mut pending: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => pending.extend_from_slice(&buffer[..read]),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        }
        // Echo every complete line straight back.
        while let Some(index) = pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=index).collect();
            if stream.write_all(&line).is_err() || stream.flush().is_err() {
                return Ok(());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic double
// ---------------------------------------------------------------------------

/// One scripted event for the client's inbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkStep {
    /// Deliver one inbound line.
    Deliver(String),
    /// Close the connection.
    Close,
    /// Fail the connection with a message.
    Fail(String),
}

/// Test-side control of a [`ScriptedLink`].
pub struct ScriptedLinkHandle {
    inbox: Arc<Mutex<VecDeque<LinkStep>>>,
    sent: Arc<Mutex<Vec<String>>>,
}

impl ScriptedLinkHandle {
    /// Queues one inbound line.
    pub fn deliver(&self, line: &str) {
        self.push(LinkStep::Deliver(line.to_owned()));
    }

    /// Queues a peer-side close.
    pub fn close(&self) {
        self.push(LinkStep::Close);
    }

    /// Queues a connection failure.
    pub fn fail(&self, message: &str) {
        self.push(LinkStep::Fail(message.to_owned()));
    }

    /// The lines the client has sent so far.
    pub fn sent_lines(&self) -> Vec<String> {
        self.sent
            .lock()
            .map(|sent| sent.clone())
            .unwrap_or_default()
    }

    fn push(&self, step: LinkStep) {
        if let Ok(mut inbox) = self.inbox.lock() {
            inbox.push_back(step);
        }
    }
}

/// The deterministic transport used by the headless walkthrough.
pub struct ScriptedLink {
    inbox: Arc<Mutex<VecDeque<LinkStep>>>,
    sent: Arc<Mutex<Vec<String>>>,
}

/// Creates a scripted link pair (handle for the test, link for the worker).
pub fn scripted_link() -> (ScriptedLinkHandle, ScriptedLink) {
    let inbox = Arc::new(Mutex::new(VecDeque::new()));
    let sent = Arc::new(Mutex::new(Vec::new()));
    (
        ScriptedLinkHandle {
            inbox: Arc::clone(&inbox),
            sent: Arc::clone(&sent),
        },
        ScriptedLink { inbox, sent },
    )
}

impl ChatLink for ScriptedLink {
    fn describe(&self) -> String {
        "scripted link".to_owned()
    }

    fn send_line(&mut self, line: &str) -> Result<(), String> {
        match self.sent.lock() {
            Ok(mut sent) => {
                sent.push(line.to_owned());
                Ok(())
            }
            Err(_) => Err("scripted link is poisoned".to_owned()),
        }
    }

    fn read_line(&mut self) -> Result<ReadOutcome, String> {
        let step = self
            .inbox
            .lock()
            .map_err(|_| "scripted link is poisoned".to_owned())?
            .pop_front();
        match step {
            Some(LinkStep::Deliver(line)) => Ok(ReadOutcome::Line(line)),
            Some(LinkStep::Close) => Ok(ReadOutcome::Closed),
            Some(LinkStep::Fail(message)) => Err(message),
            None => Ok(ReadOutcome::Pending),
        }
    }
}

// ---------------------------------------------------------------------------
// Worker run
// ---------------------------------------------------------------------------

/// Widgets one session keeps up to date through the proxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatTargets {
    /// Transcript list (`DataList`).
    pub list: WidgetId,
    /// Connection status label.
    pub status: WidgetId,
}

/// Everything one session needs besides the link, transcript, and proxy.
#[derive(Debug, Clone)]
pub struct ChatConfig {
    /// Widgets the worker updates through the proxy.
    pub targets: ChatTargets,
}

/// Terminal result of one session (also returned by [`ChatHandle::join`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatOutcome {
    /// The peer closed the connection.
    Closed {
        /// Messages in the transcript when the session ended.
        messages: u32,
    },
    /// The session was cancelled locally (Disconnect).
    Cancelled {
        /// Messages in the transcript when the session ended.
        messages: u32,
    },
    /// A transport failure ended the session.
    Failed {
        /// Failure detail.
        message: String,
        /// Messages in the transcript when the session ended.
        messages: u32,
    },
}

/// Outbox + token + join handle for one running session.
pub struct ChatHandle {
    /// Cancellation token (also the id carried by the task events).
    pub token: TaskToken,
    outbox: Sender<String>,
    join: Option<JoinHandle<ChatOutcome>>,
}

impl ChatHandle {
    /// Queues one line for the worker to send.
    ///
    /// Fails once the session has ended (the worker is gone).
    pub fn send(&self, line: &str) -> Result<(), SessionEnded> {
        self.outbox.send(line.to_owned()).map_err(|_| SessionEnded)
    }

    /// Requests cooperative cancellation (Disconnect).
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Waits for the worker and returns its outcome.
    ///
    /// Takes `&mut self` so the caller keeps the handle: sending after a
    /// joined session is exactly the "not connected" path the UI needs.
    pub fn join(&mut self) -> Option<ChatOutcome> {
        self.join.take().and_then(|join| join.join().ok())
    }

    /// Cancels and waits (window close / test teardown).
    pub fn stop(mut self) {
        self.cancel();
        let _ = self.join();
    }
}

/// The outbox send error (the session is over).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionEnded;

impl std::fmt::Display for SessionEnded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the chat session has ended")
    }
}

impl std::error::Error for SessionEnded {}

/// Status line while the session is up.
pub fn connected_line(describe: &str) -> String {
    format!("Connected — {describe}")
}

/// Status line when the peer closed the connection.
pub fn closed_line(messages: u32) -> String {
    format!("Disconnected by peer — {messages} message(s) this session — press Reconnect")
}

/// Status line for a transport failure.
pub fn failed_line(message: &str, messages: u32) -> String {
    format!("Disconnected — {message} — {messages} message(s) this session — press Reconnect")
}

/// Status line for a local Disconnect.
pub fn cancelled_line(messages: u32) -> String {
    format!("Disconnected — session ended locally — {messages} message(s)")
}

/// Spawns one chat session on a worker thread.
pub fn spawn_chat(
    link: Box<dyn ChatLink>,
    config: ChatConfig,
    transcript: SharedTranscript,
    proxy: UiProxy,
) -> ChatHandle {
    let token = proxy.start_task();
    let worker_token = token.clone();
    let (outbox, inbox) = mpsc::channel();
    let join = thread::spawn(move || {
        let mut link = link;
        run_chat(
            link.as_mut(),
            inbox,
            config,
            transcript,
            &proxy,
            &worker_token,
        )
    });
    ChatHandle {
        token,
        outbox,
        join: Some(join),
    }
}

/// Runs one chat session on the calling thread.
///
/// Reads and outbox sends share one loop: cancellation is checked first,
/// every queued outgoing line is sent, then one inbound line is polled. The
/// transcript publishes are lossy; the final status, transcript, and
/// `Finished`/`Failed` token are posted losslessly.
pub fn run_chat(
    link: &mut dyn ChatLink,
    inbox: Receiver<String>,
    config: ChatConfig,
    transcript: SharedTranscript,
    proxy: &UiProxy,
    token: &TaskToken,
) -> ChatOutcome {
    let targets = config.targets;
    let describe = link.describe();

    let _ = proxy.set_text(targets.status, connected_line(&describe));
    let _ = proxy.set_data_list_items(targets.list, transcript_rows(&transcript));

    let outcome = loop {
        if token.is_cancelled() {
            break ChatOutcome::Cancelled {
                messages: transcript_messages(&transcript),
            };
        }
        // Drain every queued outgoing line before polling the socket.
        let mut send_failure = None;
        while let Ok(line) = inbox.try_recv() {
            if let Err(error) = link.send_line(&line) {
                send_failure = Some(error);
                break;
            }
            if let Ok(mut transcript) = transcript.lock() {
                transcript.push(SELF_LABEL, &line);
            }
            publish_rows(proxy, targets, &transcript);
        }
        if let Some(error) = send_failure {
            break ChatOutcome::Failed {
                message: format!("send failed: {error}"),
                messages: transcript_messages(&transcript),
            };
        }

        match link.read_line() {
            Ok(ReadOutcome::Line(line)) => {
                if let Ok(mut transcript) = transcript.lock() {
                    transcript.push(PEER_LABEL, &line);
                }
                publish_rows(proxy, targets, &transcript);
            }
            Ok(ReadOutcome::Pending) => {
                thread::sleep(POLL_INTERVAL);
            }
            Ok(ReadOutcome::Closed) => {
                break ChatOutcome::Closed {
                    messages: transcript_messages(&transcript),
                };
            }
            Err(error) => {
                break ChatOutcome::Failed {
                    message: error,
                    messages: transcript_messages(&transcript),
                };
            }
        }
    };

    match &outcome {
        ChatOutcome::Closed { messages } => post_final(
            proxy,
            token,
            targets,
            closed_line(*messages),
            &transcript,
            None,
        ),
        ChatOutcome::Cancelled { messages } => post_final(
            proxy,
            token,
            targets,
            cancelled_line(*messages),
            &transcript,
            None,
        ),
        ChatOutcome::Failed { message, messages } => post_final(
            proxy,
            token,
            targets,
            failed_line(message, *messages),
            &transcript,
            Some(message.clone()),
        ),
    }
    outcome
}

fn publish_rows(proxy: &UiProxy, targets: ChatTargets, transcript: &SharedTranscript) {
    let _ = proxy.set_data_list_items(targets.list, transcript_rows(transcript));
}

/// Posts the lossless final commit: status, transcript, lifecycle token.
fn post_final(
    proxy: &UiProxy,
    token: &TaskToken,
    targets: ChatTargets,
    status: String,
    transcript: &SharedTranscript,
    failure: Option<String>,
) {
    let _ = proxy.send_lossless(
        TaskCommand::SetText {
            widget_id: targets.status,
            text: status,
        },
        LOSSLESS_TIMEOUT,
    );
    let _ = proxy.send_lossless(
        TaskCommand::SetDataListItems {
            widget_id: targets.list,
            items: transcript_rows(transcript),
        },
        LOSSLESS_TIMEOUT,
    );
    match failure {
        Some(message) => {
            let _ = proxy.fail_lossless(token, message, LOSSLESS_TIMEOUT);
        }
        None => {
            let _ = proxy.finish_lossless(token, LOSSLESS_TIMEOUT);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn preferred_port_is_used_when_free_and_replaced_when_busy() {
        let probe = TcpListener::bind(("127.0.0.1", 0)).expect("probe bind");
        let free = probe.local_addr().expect("probe addr").port();
        drop(probe);
        let first = bind_echo_listener(Some(free)).expect("free port binds");
        assert_eq!(first.local_addr().expect("addr").port(), free);
        let second = bind_echo_listener(Some(free)).expect("busy port falls back");
        assert_ne!(second.local_addr().expect("addr").port(), free);
        let ephemeral = bind_echo_listener(None).expect("ephemeral binds");
        assert_ne!(ephemeral.local_addr().expect("addr").port(), 0);
    }

    use super::*;

    #[test]
    fn transcript_rows_are_numbered_and_directed() {
        let mut transcript = Transcript::default();
        transcript.push(SELF_LABEL, "hello");
        transcript.push(PEER_LABEL, "hello");
        transcript.push(PEER_LABEL, "still here");
        assert_eq!(
            transcript.rows(),
            vec![
                "[01] you: hello".to_owned(),
                "[02] peer: hello".to_owned(),
                "[03] peer: still here".to_owned(),
            ]
        );
        assert_eq!(transcript.messages(), 3);
    }

    #[test]
    fn scripted_link_replays_inbox_deliveries() {
        let (handle, mut link) = scripted_link();
        assert_eq!(link.describe(), "scripted link");
        assert_eq!(link.read_line().expect("empty read"), ReadOutcome::Pending);
        handle.deliver("first");
        handle.deliver("second");
        handle.close();
        assert_eq!(
            link.read_line().expect("delivery"),
            ReadOutcome::Line("first".to_owned())
        );
        assert_eq!(
            link.read_line().expect("delivery"),
            ReadOutcome::Line("second".to_owned())
        );
        assert_eq!(link.read_line().expect("close"), ReadOutcome::Closed);
        link.send_line("out")
            .expect("scripted send always succeeds");
        assert_eq!(handle.sent_lines(), vec!["out".to_owned()]);
    }

    #[test]
    fn scripted_link_reports_scripted_failures() {
        let (handle, mut link) = scripted_link();
        handle.fail("connection reset");
        assert_eq!(
            link.read_line().expect_err("failure"),
            "connection reset".to_owned()
        );
    }

    #[test]
    fn tcp_link_splits_partial_lines_across_reads() {
        let server = EchoServer::start().expect("echo server binds");
        let mut link = TcpLink::connect(&server.addr()).expect("connect");

        // The greeting may arrive split across polls; collect until complete.
        let greeting = read_line_until(&mut link, Duration::from_secs(5)).expect("greeting");
        assert_eq!(greeting, ECHO_GREETING);

        link.send_line("ping").expect("send");
        let echoed = read_line_until(&mut link, Duration::from_secs(5)).expect("echo");
        assert_eq!(echoed, "ping");

        server.shutdown();
    }

    fn read_line_until(link: &mut TcpLink, timeout: Duration) -> Option<String> {
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            match link.read_line() {
                Ok(ReadOutcome::Line(line)) => return Some(line),
                Ok(ReadOutcome::Pending) => thread::sleep(Duration::from_millis(5)),
                Ok(ReadOutcome::Closed) | Err(_) => return None,
            }
        }
        None
    }
}
