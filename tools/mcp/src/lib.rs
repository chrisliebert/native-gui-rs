//! MCP (Model Context Protocol) stdio server core for native-gui-rs tooling.
//!
//! `ngrs-mcp` speaks newline-delimited JSON-RPC 2.0 over stdio — the MCP
//! stdio transport — and exposes a small tool registry that lets agent
//! tooling read repository knowledge and coordinate through the shared
//! backlog without shelling out:
//!
//! - `widget_catalog` — the portable widget kinds, read from the library's
//!   own metadata (`native_gui_rs::abstractable_widget_types`).
//! - `example_parity` — `gui_*` versus `mock_*` example pairs and the gaps
//!   between them, read from the repository's `examples/` directory.
//! - `backlog_query` — typed `docs/backlog.md` row queries by id, status,
//!   priority, and limit, with escaped-pipe-aware row parsing and a
//!   `malformed_rows` count for table hygiene.
//! - `backlog_validate` — CI-friendly structural checks over the table
//!   (cell count, id shape, duplicate ids, vocabulary, claimants).
//! - `backlog_claim` / `backlog_update` / `backlog_append` — serialized
//!   mutations (advisory lock, atomic write, re-read and verify) that keep
//!   markdown the source of truth; see [`backlog`].
//! - `widget_props` / `ui_snippet` / `new_example_pair` / `new_widget_scaffold`
//!   / `docs_lookup` — authoring knowledge and path-confined scaffolding; see
//!   [`authoring`].
//!
//! Beyond tools, the server publishes repository files as MCP **resources**
//! ([`resources`]) and the repository's skills and workflows as MCP
//! **prompts** ([`prompts`]), so a host can attach docs and expose the skills
//! as slash commands without an agent re-reading files by hand. `initialize`
//! negotiates the protocol revision (see [`SUPPORTED_PROTOCOL_VERSIONS`]) and
//! carries [`SERVER_INSTRUCTIONS`], the short "how to work here" guide hosts
//! inject into agent context.
//!
//! Every tool answers from an explicit repository root ([`Server::new`]);
//! the binary defaults to the checkout that contains this crate and accepts
//! `--repo-root` for other layouts. stdout is reserved for protocol
//! messages — diagnostics go to stderr.
//!
//! # Design decision: hand-rolled JSON-RPC (MCP-001)
//!
//! The official `rmcp` SDK (3.3.0 at the time of writing) requires Rust 1.88
//! while this repository's MSRV is 1.81, and its default feature set pulls in
//! an async/tokio stack a synchronous read-only dev tool does not need. The
//! hand-rolled core keeps the workspace dependency-free beyond the
//! already-pinned `serde_json`, so builds stay reproducible. Revisit the SDK
//! when the MSRV moves past 1.88 or the server grows transport features the
//! SDK provides; see `tools/mcp/README.md`.

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

mod authoring;
mod backlog;
mod prompts;
mod resources;
mod verify;

/// Pinned MCP protocol revision reported by `initialize`.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Server name reported by `initialize`.
pub const SERVER_NAME: &str = "ngrs-mcp";
/// Default row cap for `backlog_query` (the schema allows 1..=200).
pub const DEFAULT_QUERY_LIMIT: usize = 50;
/// Maximum row cap the `backlog_query` schema accepts.
pub const MAX_QUERY_LIMIT: usize = 200;

/// Protocol revisions this server understands, newest first. `initialize`
/// echoes the client's revision when it is one of these and otherwise answers
/// with [`PROTOCOL_VERSION`], per the MCP negotiation rules.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// Server-level guidance returned by `initialize`.
///
/// Hosts commonly inject this into agent context, so it names the workflows
/// and the exact tools instead of describing the protocol.
pub const SERVER_INSTRUCTIONS: &str = "\
This server serves the native-gui-rs repository (shared Rust GUI library; \
Mock, GTK4, and Win32 backends, Cocoa in development).

Verification: call `verification_plan` with your repository-relative changed paths before \
running anything, then run the lanes it returns with `run_lane` (`example_run` for mock_* \
walkthroughs, `gallery_verify` for screenshots). Lanes that need another host report \
`available_on_this_host: false` instead of failing at spawn time; a `timeout` status is not a pass.

Backlog: `docs/backlog.md` is the shared work table. `backlog_board` shows the current WIP with \
claim ages, stale/takeover-eligible claims, and the next ready rows — check it before claiming \
and search with `backlog_query` (`text=`, `claimed_by=`) before appending so concurrent agents do \
not file or do the same work twice. `backlog_claim` takes a row before you start (agent = name + \
UTC timestamp; exactly one claimant wins), and `backlog_update` keeps Plan/Notes truthful and \
closes rows with the evidence you ran.

Widgets and authoring: `widget_catalog` (kinds), `widget_props` (one kind's setters, defaults, \
and docs), `ui_snippet` (a JSON widget tree rendered as `ui!` code), `new_example_pair` and \
`new_widget_scaffold` (scaffolding plus the repository's runner and docs checklist).

Docs and workflows: `resources/list` exposes the curated docs and skills, `resources/read` \
(`ngrs://repo/{path}`) reads any text file in the checkout, and `docs_lookup` finds the \
canonical section for a term. Prompts mirror the repository skills: add-widget, test-matrix, \
gallery-review, book-update, macos-verify, cocoa-backend, plus verify-changes and \
claim-backlog-item.

Safety: exec tools run allowlisted commands only, never open interactive windows, pin the \
repository root as cwd, and log under `target/mcp-exec/`; mutate tools are lock-guarded and \
confined to the checkout.";

/// A structured tool failure.
///
/// [`ToolError::kind`] names the class; the JSON-RPC layer reports it as an
/// MCP tool error (`isError: true`) whose text carries
/// `{ "error": { "kind", "message" } }` so agent tooling can branch on the
/// class without parsing prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolError {
    /// No tool is registered under the requested name.
    UnknownTool(String),
    /// Arguments did not match the tool's JSON schema.
    InvalidArguments(String),
    /// The requested change is not possible against the row's current state
    /// (missing row, already claimed, changed underneath the caller).
    Conflict(String),
    /// Another writer holds the advisory lock on the backlog.
    Locked(String),
    /// The tool could not read or write its data source.
    Io(String),
}

impl ToolError {
    /// Stable machine-readable class name.
    pub fn kind(&self) -> &'static str {
        match self {
            ToolError::UnknownTool(_) => "unknown_tool",
            ToolError::InvalidArguments(_) => "invalid_arguments",
            ToolError::Conflict(_) => "conflict",
            ToolError::Locked(_) => "locked",
            ToolError::Io(_) => "io",
        }
    }

    /// Human-readable message.
    pub fn message(&self) -> &str {
        match self {
            ToolError::UnknownTool(message)
            | ToolError::InvalidArguments(message)
            | ToolError::Conflict(message)
            | ToolError::Locked(message)
            | ToolError::Io(message) => message,
        }
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind(), self.message())
    }
}

impl std::error::Error for ToolError {}

/// Result of a tool call: pretty-printed JSON text on success.
pub type ToolResult = Result<String, ToolError>;

/// MCP server core bound to one repository root.
pub struct Server {
    repo_root: PathBuf,
}

impl Server {
    /// Creates a server that reads its data from `repo_root`.
    pub fn new(repo_root: impl Into<PathBuf>) -> Self {
        Self {
            repo_root: repo_root.into(),
        }
    }

    /// The repository root discovered from this crate's location
    /// (`tools/mcp` -> repository root) when running inside the checkout.
    pub fn default_repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    /// The repository root this server reads from.
    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }

    /// Handles one incoming JSON-RPC message.
    ///
    /// Returns the response line, or `None` for notifications (which never
    /// receive a response in MCP).
    pub fn handle_message(&self, message: &str) -> Option<String> {
        let request: Value = match serde_json::from_str(message) {
            Ok(value) => value,
            Err(err) => {
                return Some(error_response(
                    Value::Null,
                    -32700,
                    &format!("parse error: {err}"),
                ))
            }
        };

        let Some(id) = request.get("id").cloned() else {
            // Notification (`notifications/initialized`, `notifications/cancelled`, …).
            return None;
        };

        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match method {
            "initialize" => Some(success(id, self.initialize_result(request.get("params")))),
            "ping" => Some(success(id, json!({}))),
            "tools/list" => Some(success(id, json!({ "tools": self.tool_descriptors() }))),
            "tools/call" => Some(self.handle_tool_call(id, request.get("params"))),
            "resources/list" => Some(success(id, resources::list(&self.repo_root))),
            "resources/read" => Some(self.handle_resource_read(id, request.get("params"))),
            "resources/templates/list" => Some(success(id, resources::templates())),
            "prompts/list" => Some(success(id, prompts::list(&self.repo_root))),
            "prompts/get" => Some(self.handle_prompt_get(id, request.get("params"))),
            other => Some(error_response(
                id,
                -32601,
                &format!("method not found: {other}"),
            )),
        }
    }

    /// Negotiates the protocol revision: echo the client's when it is one this
    /// server understands, else answer with the newest supported revision.
    fn initialize_result(&self, params: Option<&Value>) -> Value {
        let requested = params
            .and_then(|params| params.get("protocolVersion"))
            .and_then(Value::as_str);
        let negotiated = requested
            .filter(|version| SUPPORTED_PROTOCOL_VERSIONS.contains(version))
            .unwrap_or(PROTOCOL_VERSION);
        json!({
            "protocolVersion": negotiated,
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false },
            },
            "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
            "instructions": SERVER_INSTRUCTIONS,
        })
    }

    /// `resources/read`: protocol-level `-32002` for unknown or refused URIs.
    fn handle_resource_read(&self, id: Value, params: Option<&Value>) -> String {
        let params = params.cloned().unwrap_or(Value::Null);
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if uri.is_empty() {
            return error_response(id, -32602, "resources/read requires a uri");
        }
        match resources::read(&self.repo_root, uri) {
            Ok(payload) => success(id, payload),
            Err(err) => error_response(id, -32002, &format!("{}: {}", err.kind(), err.message())),
        }
    }

    /// `prompts/get`: protocol-level `-32602` for unknown prompts or arguments.
    fn handle_prompt_get(&self, id: Value, params: Option<&Value>) -> String {
        let params = params.cloned().unwrap_or(Value::Null);
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if name.is_empty() {
            return error_response(id, -32602, "prompts/get requires a name");
        }
        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        match prompts::get(&self.repo_root, name, &arguments) {
            Ok(payload) => success(id, payload),
            Err(err) => error_response(id, -32602, &format!("{}: {}", err.kind(), err.message())),
        }
    }

    /// Tool registry: names, descriptions, and JSON schemas.
    pub fn tool_descriptors(&self) -> Value {
        json!([
            tool(
                "widget_catalog",
                "Widget catalog",
                "Lists the portable widget kinds this build supports, read from the library's own metadata.",
                json!({ "type": "object", "properties": {}, "additionalProperties": false }),
                &READ_HINTS,
            ),
            tool(
                "example_parity",
                "Example parity",
                "Reports gui_* versus mock_* example pairs and the gaps between them, read from examples/.",
                json!({ "type": "object", "properties": {}, "additionalProperties": false }),
                &READ_HINTS,
            ),
            tool(
                "backlog_query",
                "Backlog query",
                "Queries docs/backlog.md rows by id, status, priority, claimant, or item text. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Exact row id, for example B-280." },
                        "status": { "type": "string", "enum": ["open", "claimed", "done"] },
                        "priority": { "type": "string", "enum": ["P0", "P1", "P2", "P3"] },
                        "claimed_by": { "type": "string", "description": "Case-insensitive substring of the Claimed by cell; use it to list your own claims." },
                        "text": { "type": "string", "description": "Case-insensitive substring of the Item cell; search before appending so concurrent agents do not file the same work twice." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 200 },
                    },
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "backlog_validate",
                "Backlog validation",
                "Structural checks over docs/backlog.md: cell count, id shape, duplicate ids, priority/status vocabulary, and claimants on claimed rows. Read-only.",
                json!({ "type": "object", "properties": {}, "additionalProperties": false }),
                &READ_HINTS,
            ),
            tool(
                "backlog_board",
                "Backlog board",
                "One-call coordination snapshot: status/priority counts, work in progress with claim ages, stale (takeover-eligible) claims, the next ready open rows, duplicate ids, and the next free id. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "stale_hours": { "type": "integer", "minimum": 1, "maximum": 720, "description": "Claim age that marks a row takeover-eligible; defaults to 24 (the hygiene checker's rule)." },
                        "ready_limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "How many ready open rows to return, oldest priority first; defaults to 10." },
                    },
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "backlog_claim",
                "Backlog claim",
                "Claims an open backlog row as its single winner: advisory lock, re-read, verify open, write, verify after write. The agent string should be name plus UTC timestamp.",
                json!({
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Row id to claim, for example B-282." },
                        "agent": { "type": "string", "description": "Claimant recorded in Claimed by, for example backlog-dev 2026-09-13 04:00 UTC." },
                        "plan": { "type": "string", "description": "Optional plan to record in the Plan column." },
                        "expected_status": { "type": "string", "enum": ["open", "claimed", "done"], "description": "Status the caller last observed; defaults to open." },
                    },
                    "required": ["id", "agent"],
                    "additionalProperties": false,
                }),
                &EFFECT_HINTS,
            ),
            tool(
                "backlog_update",
                "Backlog update",
                "Updates status, claimant, plan, or notes on one row with the same lock and verify-after-write protocol.",
                json!({
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "status": { "type": "string", "enum": ["open", "claimed", "done"] },
                        "claimed_by": { "type": "string" },
                        "plan": { "type": "string" },
                        "notes": { "type": "string", "description": "Replaces the Notes column." },
                        "append_notes": { "type": "string", "description": "Appends to the Notes column after a space." },
                    },
                    "required": ["id"],
                    "additionalProperties": false,
                }),
                &EFFECT_HINTS,
            ),
            tool(
                "backlog_append",
                "Backlog append",
                "Appends a new row with the next free B-nnn id, allocated under the same lock. Cell text must avoid raw pipes (escape as backslash-pipe) and line breaks.",
                json!({
                    "type": "object",
                    "properties": {
                        "priority": { "type": "string", "enum": ["P0", "P1", "P2", "P3"] },
                        "item": { "type": "string" },
                        "source": { "type": "string" },
                        "plan": { "type": "string" },
                        "notes": { "type": "string" },
                        "status": { "type": "string", "enum": ["open", "claimed", "done"], "description": "Defaults to open." },
                        "claimed_by": { "type": "string", "description": "Required when status is claimed." },
                    },
                    "required": ["priority", "item", "source"],
                    "additionalProperties": false,
                }),
                &EFFECT_HINTS,
            ),
            tool(
                "verification_plan",
                "Verification plan",
                "Maps changed paths to the test-matrix lanes that apply, with each lane's exact command, exit criteria, and whether this host can run it. Pure: no side effects.",
                json!({
                    "type": "object",
                    "properties": {
                        "changed_paths": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 1,
                            "maxItems": 200,
                            "description": "Repository-relative paths that changed.",
                        },
                    },
                    "required": ["changed_paths"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "run_lane",
                "Run verification lane",
                "Runs one allowlisted verification lane (see verification_plan) with a pinned repository-root cwd, timeout with kill, and capped output; returns status, failing tests, and the first error block. Exec class.",
                json!({
                    "type": "object",
                    "properties": {
                        "lane": { "type": "string", "description": "Lane id from verification_plan, for example mock_tests or example_run:mock_notepad." },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800, "description": "Seconds; defaults to the lane's own timeout." },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400, "description": "Log lines returned in tail; defaults to 60." },
                    },
                    "required": ["lane"],
                    "additionalProperties": false,
                }),
                &EFFECT_HINTS,
            ),
            tool(
                "gallery_verify",
                "Gallery verify",
                "Verifies the screenshot manifest and generated galleries (wraps python scripts/update_screenshot_gallery.py --verify). Exec class, read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800 },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400 },
                    },
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "example_run",
                "Run mock example",
                "Runs a mock_* walkthrough headlessly and returns its PASS/FAIL summary. Refuses gui_* names: this tier never opens interactive windows unattended. Exec class.",
                json!({
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Example name, for example mock_notepad." },
                        "args": {
                            "type": "array",
                            "items": { "type": "string" },
                            "maxItems": 16,
                            "description": "Example arguments passed after --.",
                        },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800 },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400 },
                    },
                    "required": ["name"],
                    "additionalProperties": false,
                }),
                &EFFECT_HINTS,
            ),
            tool(
                "widget_props",
                "Widget properties",
                "One widget kind's settable properties (from the library's WidgetProperty table), the universal setters, per-kind defaults, and doc pointers. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "description": "WidgetKind variant name, for example Checkbox (case-insensitive)." },
                    },
                    "required": ["kind"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "ui_snippet",
                "UI snippet generator",
                "Renders a JSON widget tree as a ui! macro block (with follow-up calls where the macro has no form for an attribute), validated against the library's property guards. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "spec": {
                            "type": "object",
                            "description": "Widget tree: { title, window_name?, window_size?, children: [{ kind, name?, text?, tooltip?, size?, enabled?, checked?, value?, direction?, bg?, children? }] }.",
                            "properties": {
                                "title": { "type": "string" },
                                "window_name": { "type": "string" },
                                "window_size": { "type": "array", "items": { "type": "integer" }, "minItems": 2, "maxItems": 2 },
                                "children": { "type": "array", "items": { "type": "object" } },
                            },
                            "required": ["title", "children"],
                            "additionalProperties": false,
                        },
                    },
                    "required": ["spec"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "new_widget_scaffold",
                "Widget scaffold",
                "The add-widget skill as data: the ordered file checklist with ready-to-paste stubs for a new WidgetKind, plus the validation commands. Writes nothing. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "description": "New CamelCase WidgetKind name, for example Timeline." },
                    },
                    "required": ["kind"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "new_example_pair",
                "Example pair scaffold",
                "Creates examples/common/<name>_core.rs plus gui_<name>.rs and mock_<name>.rs (refuses to overwrite) and returns the runner/doc checklist the coverage checker enforces.",
                json!({
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Bare lowercase name, for example inspector (the tool adds the gui_/mock_ prefixes)." },
                        "title": { "type": "string", "description": "Window title; defaults to the name with words capitalized." },
                    },
                    "required": ["name"],
                    "additionalProperties": false,
                }),
                &EFFECT_HINTS,
            ),
            tool(
                "docs_lookup",
                "Docs lookup",
                "Heading-first search over docs/, book/, and the skills: returns file, line, enclosing heading, and an excerpt, so answers cite a section instead of re-grepping. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "topic": { "type": "string", "description": "Case-insensitive substring matched against headings and body lines." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "Maximum matches returned; defaults to 20." },
                    },
                    "required": ["topic"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "design_validate",
                "Design document validation",
                "Validates one `.ngrs-design.json` document through the library design model: returns valid plus path-addressed errors, or a summary (schema, version, title, node count, kind histogram). Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "json": { "type": "string", "description": "The full `.ngrs-design.json` document text (at most 2 MB)." },
                    },
                    "required": ["json"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "design_scaffold",
                "Design document scaffold",
                "Seeds a valid, empty `.ngrs-design.json` document (title, window size, optional background) as text; the seed comes from the library's own serializer, so design_validate accepts it by construction. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "Window title; defaults to Untitled." },
                        "width": { "type": "integer", "minimum": 1, "maximum": 16384, "description": "Window width in logical pixels; defaults to 640." },
                        "height": { "type": "integer", "minimum": 1, "maximum": 16384, "description": "Window height in logical pixels; defaults to 480." },
                        "background": { "type": "string", "description": "Window background as #RRGGBB or #RGB; omitted by default." },
                    },
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "design_audit",
                "Design document audit",
                "Runs the deterministic WYSIWYG audit rules over one `.ngrs-design.json` (out-of-bounds, sibling overlap, 8 px snap drift, minimum sizes, duplicate sibling z, unusable background contrast, missing accessible labels, node budget) and returns path-addressed findings plus load errors; never refuses a document. Read-only.",
                json!({
                    "type": "object",
                    "properties": {
                        "json": { "type": "string", "description": "The full `.ngrs-design.json` document text (at most 2 MB)." },
                    },
                    "required": ["json"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
            tool(
                "design_to_rust",
                "Design to Rust skeleton",
                "Renders a compiling app skeleton (window, layout containers, widget calls, id variables, event-route stub) from a valid `.ngrs-design.json`; documents that fail validation are refused with the same path-addressed errors as design_validate, and props outside the covered subset are reported instead of dropped. Read-only (returns code as text).",
                json!({
                    "type": "object",
                    "properties": {
                        "json": { "type": "string", "description": "The full `.ngrs-design.json` document text (at most 2 MB)." },
                    },
                    "required": ["json"],
                    "additionalProperties": false,
                }),
                &READ_HINTS,
            ),
        ])
    }

    /// Runs a tool by name. Used by `tools/call` and the `--tool` CLI.
    pub fn call_tool(&self, name: &str, arguments: &Value) -> ToolResult {
        match name {
            "widget_catalog" => self.tool_widget_catalog(),
            "widget_props" => authoring::widget_props(&self.repo_root, arguments),
            "ui_snippet" => authoring::ui_snippet(&self.repo_root, arguments),
            "new_widget_scaffold" => authoring::new_widget_scaffold(&self.repo_root, arguments),
            "new_example_pair" => authoring::new_example_pair(&self.repo_root, arguments),
            "docs_lookup" => authoring::docs_lookup(&self.repo_root, arguments),
            "design_validate" => authoring::design_validate(&self.repo_root, arguments),
            "design_scaffold" => authoring::design_scaffold(&self.repo_root, arguments),
            "design_audit" => authoring::design_audit(&self.repo_root, arguments),
            "design_to_rust" => authoring::design_to_rust(&self.repo_root, arguments),
            "example_parity" => self.tool_example_parity(),
            "backlog_query" => backlog::query(&self.repo_root, arguments),
            "backlog_validate" => backlog::validate(&self.repo_root),
            "backlog_board" => backlog::board(&self.repo_root, arguments),
            "backlog_claim" => backlog::claim(&self.repo_root, arguments),
            "backlog_update" => backlog::update(&self.repo_root, arguments),
            "backlog_append" => backlog::append(&self.repo_root, arguments),
            "verification_plan" => verify::verification_plan(&self.repo_root, arguments),
            "run_lane" => verify::run_lane(&self.repo_root, arguments),
            "gallery_verify" => verify::gallery_verify(&self.repo_root, arguments),
            "example_run" => verify::example_run(&self.repo_root, arguments),
            other => Err(ToolError::UnknownTool(format!("unknown tool: {other}"))),
        }
    }

    fn handle_tool_call(&self, id: Value, params: Option<&Value>) -> String {
        let params = params.cloned().unwrap_or(Value::Null);
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let result = match self.call_tool(name, &arguments) {
            Ok(text) => tool_ok(&text),
            Err(err) => tool_error(&err),
        };
        success(id, result)
    }

    // -----------------------------------------------------------------------
    // Tool: widget_catalog
    // -----------------------------------------------------------------------

    fn tool_widget_catalog(&self) -> ToolResult {
        let kinds = native_gui_rs::abstractable_widget_types();
        let names: Vec<String> = kinds.iter().map(|kind| format!("{kind:?}")).collect();
        to_text(&json!({ "count": names.len(), "kinds": names }))
    }

    // -----------------------------------------------------------------------
    // Tool: example_parity
    // -----------------------------------------------------------------------

    fn tool_example_parity(&self) -> ToolResult {
        let dir = self.repo_root.join("examples");
        let entries = std::fs::read_dir(&dir)
            .map_err(|err| ToolError::Io(format!("read {}: {err}", dir.display())))?;

        let mut gui = std::collections::BTreeSet::new();
        let mut mock = std::collections::BTreeSet::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if let Some(name) = stem.strip_prefix("gui_") {
                gui.insert(name.to_owned());
            } else if let Some(name) = stem.strip_prefix("mock_") {
                mock.insert(name.to_owned());
            }
        }

        let pairs: Vec<&String> = gui.intersection(&mock).collect();
        let gui_only: Vec<&String> = gui.difference(&mock).collect();
        let mock_only: Vec<&String> = mock.difference(&gui).collect();

        to_text(&json!({
            "gui_count": gui.len(),
            "mock_count": mock.len(),
            "pair_count": pairs.len(),
            "pairs": pairs,
            "gui_only": gui_only,
            "mock_only": mock_only,
        }))
    }

    // -----------------------------------------------------------------------
    // Tool: backlog_query
    // -----------------------------------------------------------------------
}

/// Serves newline-delimited JSON-RPC on stdio until EOF.
///
/// stdout carries protocol responses only; every diagnostic belongs on
/// stderr so it cannot corrupt the session.
pub fn serve_stdio(server: &Server) -> std::io::Result<()> {
    use std::io::{BufRead, Write};

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut buffer = String::new();
    let mut input = stdin.lock();
    loop {
        buffer.clear();
        if input.read_line(&mut buffer)? == 0 {
            return Ok(());
        }
        let line = buffer.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.handle_message(line) {
            writeln!(out, "{response}")?;
            out.flush()?;
        }
    }
}

pub(crate) fn optional_str<'a>(
    arguments: &'a Value,
    key: &str,
) -> Result<Option<&'a str>, ToolError> {
    match arguments.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.as_str())),
        Some(_) => Err(ToolError::InvalidArguments(format!(
            "{key} must be a string"
        ))),
    }
}

pub(crate) fn to_text(payload: &Value) -> ToolResult {
    serde_json::to_string_pretty(payload).map_err(|err| ToolError::Io(err.to_string()))
}

/// Tool behavior hints (MCP tool annotations).
struct Hints {
    read_only: bool,
    destructive: bool,
    idempotent: bool,
}

/// Pure knowledge and query tools: no side effects, same answer every call.
const READ_HINTS: Hints = Hints {
    read_only: true,
    destructive: false,
    idempotent: true,
};

/// Exec and mutate tools: no side effects until called, never destructive, and
/// not idempotent (a second claim loses, a second append allocates a new id).
const EFFECT_HINTS: Hints = Hints {
    read_only: false,
    destructive: false,
    idempotent: false,
};

/// One tool descriptor: name, human title, description, schema, annotations.
fn tool(name: &str, title: &str, description: &str, schema: Value, hints: &Hints) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": schema,
        "annotations": {
            "title": title,
            "readOnlyHint": hints.read_only,
            "destructiveHint": hints.destructive,
            "idempotentHint": hints.idempotent,
            "openWorldHint": false,
        },
    })
}

fn success(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error_response(id: Value, code: i64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
    .to_string()
}

fn tool_ok(text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": false })
}

fn tool_error(err: &ToolError) -> Value {
    let text = json!({
        "error": { "kind": err.kind(), "message": err.message() },
    })
    .to_string();
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server::new(Server::default_repo_root())
    }

    fn request(server: &Server, message: Value) -> Value {
        let line = message.to_string();
        let response = server
            .handle_message(&line)
            .expect("request must produce a response");
        serde_json::from_str(&response).expect("response must be JSON")
    }

    /// Returns `(is_error, parsed_text_payload)`.
    fn tool_call(server: &Server, name: &str, arguments: Value) -> (bool, Value) {
        let response = request(
            server,
            json!({
                "jsonrpc": "2.0",
                "id": 7,
                "method": "tools/call",
                "params": { "name": name, "arguments": arguments },
            }),
        );
        let result = &response["result"];
        let is_error = result["isError"].as_bool().unwrap_or(false);
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let parsed = serde_json::from_str(text).unwrap_or(Value::Null);
        (is_error, parsed)
    }

    fn temp_repo(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ngrs-mcp-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("examples")).expect("examples dir");
        std::fs::create_dir_all(root.join("docs")).expect("docs dir");
        std::fs::write(root.join("examples").join("gui_alpha.rs"), "").expect("gui fixture");
        std::fs::write(root.join("examples").join("mock_alpha.rs"), "").expect("mock fixture");
        std::fs::write(root.join("examples").join("gui_solo.rs"), "").expect("solo fixture");
        root
    }

    #[test]
    fn initialize_handshake_reports_tool_capability() {
        let response = request(
            &server(),
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": PROTOCOL_VERSION, "capabilities": {} },
            }),
        );
        assert_eq!(response["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(
            response["result"]["capabilities"]["tools"]["listChanged"],
            false
        );
        assert_eq!(
            response["result"]["capabilities"]["resources"]["subscribe"],
            false
        );
        assert!(response["result"]["capabilities"]["prompts"].is_object());
        assert_eq!(response["result"]["serverInfo"]["name"], SERVER_NAME);
        assert!(response["result"]["instructions"]
            .as_str()
            .is_some_and(|text| text.contains("verification_plan")));
    }

    #[test]
    fn initialize_negotiates_the_protocol_revision() {
        let supported = request(
            &server(),
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05" },
            }),
        );
        assert_eq!(supported["result"]["protocolVersion"], "2024-11-05");

        let unknown = request(
            &server(),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize",
                "params": { "protocolVersion": "1999-01-01" },
            }),
        );
        assert_eq!(unknown["result"]["protocolVersion"], PROTOCOL_VERSION);
    }

    #[test]
    fn resources_list_read_and_templates() {
        let server = server();
        let listed = request(
            &server,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" }),
        );
        let resources = listed["result"]["resources"].as_array().expect("resources");
        assert!(resources
            .iter()
            .any(|entry| entry["uri"] == "ngrs://repo/docs/backlog.md"));

        let read = request(
            &server,
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "resources/read",
                "params": { "uri": "ngrs://repo/Cargo.toml" },
            }),
        );
        let text = read["result"]["contents"][0]["text"]
            .as_str()
            .expect("text");
        assert!(text.contains("native-gui-rs"));

        let templates = request(
            &server,
            json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/templates/list" }),
        );
        assert_eq!(
            templates["result"]["resourceTemplates"][0]["uriTemplate"],
            "ngrs://repo/{path}"
        );

        // Unknown URIs are protocol-level errors (-32002), not tool errors.
        let missing = request(
            &server,
            json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "resources/read",
                "params": { "uri": "ngrs://repo/../escape" },
            }),
        );
        assert_eq!(missing["error"]["code"], -32002);

        let nameless = request(
            &server,
            json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/read" }),
        );
        assert_eq!(nameless["error"]["code"], -32602);
    }

    #[test]
    fn prompts_list_and_get_round_trip() {
        let server = server();
        let listed = request(
            &server,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "prompts/list" }),
        );
        let prompts = listed["result"]["prompts"].as_array().expect("prompts");
        assert!(prompts.iter().any(|entry| entry["name"] == "add-widget"));

        let fetched = request(
            &server,
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "prompts/get",
                "params": { "name": "test-matrix", "arguments": { "task": "Cocoa lane" } },
            }),
        );
        let text = fetched["result"]["messages"][0]["content"]["text"]
            .as_str()
            .expect("prompt text");
        assert!(text.contains("Cocoa lane"));

        let unknown = request(
            &server,
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "prompts/get",
                "params": { "name": "nope" },
            }),
        );
        assert_eq!(unknown["error"]["code"], -32602);
    }

    #[test]
    fn notifications_get_no_response() {
        let line = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
        assert!(server().handle_message(&line).is_none());
    }

    #[test]
    fn tools_list_exposes_schemas() {
        let response = request(
            &server(),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        );
        let tools = response["result"]["tools"].as_array().expect("tools array");
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "widget_catalog",
                "example_parity",
                "backlog_query",
                "backlog_validate",
                "backlog_board",
                "backlog_claim",
                "backlog_update",
                "backlog_append",
                "verification_plan",
                "run_lane",
                "gallery_verify",
                "example_run",
                "widget_props",
                "ui_snippet",
                "new_widget_scaffold",
                "new_example_pair",
                "docs_lookup",
                "design_validate",
                "design_scaffold",
                "design_audit",
                "design_to_rust",
            ]
        );
        for entry in tools {
            assert_eq!(entry["inputSchema"]["type"], "object", "schema for {entry}");
            assert!(
                entry["description"]
                    .as_str()
                    .is_some_and(|text| !text.is_empty()),
                "description for {entry}"
            );
            // Every tool carries a human title and full behavior hints, so
            // hosts can auto-approve read-only calls and warn before writes.
            assert!(
                entry["title"].as_str().is_some_and(|text| !text.is_empty()),
                "title for {entry}"
            );
            let annotations = &entry["annotations"];
            assert!(annotations["readOnlyHint"].is_boolean(), "{entry}");
            assert!(annotations["destructiveHint"].is_boolean(), "{entry}");
            assert!(annotations["idempotentHint"].is_boolean(), "{entry}");
            assert_eq!(annotations["openWorldHint"], false, "{entry}");
        }
        // Read-only tools must never be advertised as destructive.
        for entry in tools {
            if entry["annotations"]["readOnlyHint"] == true {
                assert_eq!(entry["annotations"]["destructiveHint"], false, "{entry}");
            }
        }
    }

    #[test]
    fn registry_and_callable_tools_agree() {
        let server = server();
        let descriptors = server.tool_descriptors();
        let names: Vec<String> = descriptors
            .as_array()
            .expect("descriptors")
            .iter()
            .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
            .collect();

        // Every registered tool is callable (schema = tool parity canary).
        for name in &names {
            let result = server.call_tool(name, &json!({}));
            assert!(
                !matches!(result, Err(ToolError::UnknownTool(_))),
                "{name} is advertised but not dispatchable: {result:?}"
            );
        }
        // And nothing outside the registry is callable.
        assert!(matches!(
            server.call_tool("no_such_tool", &json!({})),
            Err(ToolError::UnknownTool(_))
        ));
    }

    #[test]
    fn widget_catalog_lists_the_portable_kinds() {
        let (is_error, catalog) = tool_call(&server(), "widget_catalog", json!({}));
        assert!(!is_error, "catalog must succeed: {catalog}");
        let kinds = catalog["kinds"].as_array().expect("kinds array");
        assert!(
            kinds.len() >= 20,
            "expected the full catalog, got {}",
            kinds.len()
        );
        assert!(kinds.iter().any(|kind| kind == "Label"));
        assert!(kinds.iter().any(|kind| kind == "DataGrid"));
    }

    #[test]
    fn example_parity_pairs_gui_and_mock_examples() {
        let (is_error, parity) = tool_call(&server(), "example_parity", json!({}));
        assert!(!is_error, "parity must succeed: {parity}");
        let gui = parity["gui_count"].as_u64().unwrap();
        let mock = parity["mock_count"].as_u64().unwrap();
        let pairs = parity["pair_count"].as_u64().unwrap();
        assert!(gui > 0 && mock > 0 && pairs > 0);
        assert!(pairs <= gui.min(mock));
        let pair_names: Vec<&str> = parity["pairs"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(
            pair_names.contains(&"widget_button"),
            "pairs: {pair_names:?}"
        );
        assert!(pair_names.contains(&"todo_board"), "pairs: {pair_names:?}");
    }

    #[test]
    fn backlog_query_filters_rows_without_asserting_volatile_state() {
        let server = server();

        let (is_error, open) = tool_call(&server, "backlog_query", json!({ "status": "open" }));
        assert!(!is_error, "query must succeed: {open}");
        assert!(open["matched"].as_u64().unwrap() > 0);
        for row in open["rows"].as_array().unwrap() {
            assert_eq!(row["status"], "open");
        }

        // Rows exist by id; their status is volatile and is not asserted.
        let (_, by_id) = tool_call(&server, "backlog_query", json!({ "id": "B-280" }));
        assert_eq!(by_id["matched"], 1);
        assert_eq!(by_id["rows"][0]["id"], "B-280");

        let (_, limited) = tool_call(&server, "backlog_query", json!({ "limit": 3 }));
        assert_eq!(limited["returned"], 3);
    }

    #[test]
    fn backlog_query_rejects_invalid_arguments() {
        let server = server();
        for arguments in [
            json!({ "status": "bogus" }),
            json!({ "priority": "P9" }),
            json!({ "limit": 0 }),
            json!({ "limit": 999 }),
            json!({ "id": 4 }),
        ] {
            let (is_error, payload) = tool_call(&server, "backlog_query", arguments.clone());
            assert!(is_error, "must reject {arguments}");
            assert_eq!(
                payload["error"]["kind"], "invalid_arguments",
                "structured error for {arguments}: {payload}"
            );
        }
    }

    #[test]
    fn unknown_methods_and_tools_are_typed_errors() {
        let response = request(
            &server(),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "no/such" }),
        );
        assert_eq!(response["error"]["code"], -32601);

        let (is_error, payload) = tool_call(&server(), "no_such_tool", json!({}));
        assert!(is_error);
        assert_eq!(payload["error"]["kind"], "unknown_tool");
        assert!(payload["error"]["message"]
            .as_str()
            .is_some_and(|text| text.contains("no_such_tool")));
    }

    #[test]
    fn malformed_input_reports_parse_error() {
        let response = server()
            .handle_message("{not json")
            .expect("parse error response");
        let value: Value = serde_json::from_str(&response).expect("JSON");
        assert_eq!(value["error"]["code"], -32700);
        assert_eq!(value["id"], Value::Null);
    }

    #[test]
    fn custom_repo_root_drives_both_repository_tools() {
        let root = temp_repo("custom");
        let server = Server::new(&root);

        let (is_error, parity) = tool_call(&server, "example_parity", json!({}));
        assert!(!is_error, "parity from custom root: {parity}");
        assert_eq!(parity["gui_count"], 2);
        assert_eq!(parity["mock_count"], 1);
        assert_eq!(parity["pairs"][0], "alpha");
        assert_eq!(parity["gui_only"][0], "solo");

        // A well-formed row, with an escaped pipe inside the item cell.
        std::fs::write(
            root.join("docs").join("backlog.md"),
            "| B-001 | P1 | fix a \\| b | src | open | | | |\n",
        )
        .expect("backlog fixture");
        let (is_error, backlog) = tool_call(&server, "backlog_query", json!({ "status": "open" }));
        assert!(!is_error, "backlog from custom root: {backlog}");
        assert_eq!(backlog["matched"], 1);
        assert_eq!(backlog["malformed_rows"], 0);
        assert_eq!(backlog["rows"][0]["item"], "fix a \\| b");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn malformed_rows_are_counted_not_guessed() {
        let root = temp_repo("malformed");
        std::fs::write(
            root.join("docs").join("backlog.md"),
            "| B-001 | P1 | shifted | src | open |\n| B-002 | P1 | fine | src | done | | | |\n",
        )
        .expect("backlog fixture");
        let server = Server::new(&root);

        let (is_error, backlog) = tool_call(&server, "backlog_query", json!({}));
        assert!(!is_error);
        assert_eq!(backlog["malformed_rows"], 1);
        assert_eq!(backlog["matched"], 1);
        assert_eq!(backlog["rows"][0]["id"], "B-002");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn default_repo_root_points_at_this_checkout() {
        let root = Server::default_repo_root();
        assert!(
            root.join("Cargo.toml").is_file(),
            "default root should be the checkout: {}",
            root.display()
        );
        assert!(root.join("docs").join("backlog.md").is_file());
    }
}
