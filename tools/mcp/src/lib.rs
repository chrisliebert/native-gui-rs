//! MCP (Model Context Protocol) stdio server core for Native GUI tooling.
//!
//! `native-gui-mcp` speaks newline-delimited JSON-RPC 2.0 over stdio — the MCP
//! stdio transport — and exposes a small tool registry that lets agent
//! tooling read repository knowledge and coordinate through the shared
//! backlog without shelling out:
//!
//! - `widget_catalog` — the portable widget kinds, read from the library's
//!   own metadata (`native_gui::abstractable_widget_types`).
//! - `example_parity` — `gui_*` versus `mock_*` example pairs and the gaps
//!   between them, read from `apps/native-gui-examples/examples/`.
//! - `backlog_query` — typed `docs/backlog.md` row queries by id, status,
//!   priority, and limit, with escaped-pipe-aware row parsing and a
//!   `malformed_rows` count for table hygiene.
//! - `backlog_validate` — CI-friendly structural checks over the table
//!   (cell count, id shape, duplicate ids, vocabulary, claimants).
//! - `backlog_claim` / `backlog_update` / `backlog_append` — serialized
//!   mutations (advisory lock, atomic write, re-read and verify) that keep
//!   markdown the source of truth; see `backlog`.
//! - `verification_plan` / `run_lane` / `gallery_verify` / `example_run` —
//!   lane routing and allowlisted execution; see `verify`.
//! - `widget_props` / `ui_snippet` / `new_example_pair` — authoring and
//!   scaffolding generators; see `authoring`.
//! - `e2e_run` / `e2e_screenshot` / `e2e_tree` / `e2e_artifacts` /
//!   `e2e_scenarios` — run the opt-in E2E suites, inspect failure artifact
//!   bundles, and discover registered scenario names; see `verify`.
//! - `design_validate` / `design_to_rust` — the `.native-gui-design.json` schema
//!   mirror and its Rust code generator; see `design`.
//!
//! Every tool answers from an explicit repository root ([`Server::new`]);
//! the binary defaults to the checkout that contains this crate and accepts
//! `--repo-root` for other layouts. stdout is reserved for protocol
//! messages — diagnostics go to stderr.
//!
//! # Design decision: hand-rolled JSON-RPC
//!
//! The official `rmcp` SDK (3.3.0 at the time of writing) requires Rust 1.88
//! while this repository's MSRV was 1.81 at decision time (it moved to 1.88
//! in September 2026), and its default feature set pulls in
//! an async/tokio stack a synchronous read-only dev tool does not need. The
//! hand-rolled core keeps the workspace dependency-free beyond the
//! already-pinned `serde_json`, so builds stay reproducible. Revisit the SDK
//! now that the MSRV meets its floor, or when the server grows transport
//! features the SDK provides; see `tools/mcp/README.md`.

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

mod authoring;
mod backlog;
mod design;
mod verify;

/// Repository-relative homes shared by discovery, scaffolding, and execution.
pub(crate) const EXAMPLES_DIR: &str = "apps/native-gui-examples/examples";
pub(crate) const E2E_REFERENCE_SOURCE: &str =
    "apps/native-gui-examples/tests/e2e_reference_suites.rs";

/// Pinned MCP protocol revision reported by `initialize` by default.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Supported MCP protocol revisions for version negotiation during `initialize`.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2024-11-05", "2025-06-18"];
/// Server name reported by `initialize`.
pub const SERVER_NAME: &str = "native-gui-mcp";
/// Default row cap for `backlog_query` (the schema allows 1..=200).
pub const DEFAULT_QUERY_LIMIT: usize = 50;
/// Maximum row cap the `backlog_query` schema accepts.
pub const MAX_QUERY_LIMIT: usize = 200;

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
            "initialize" => {
                let requested = request
                    .get("params")
                    .and_then(|p| p.get("protocolVersion"))
                    .and_then(Value::as_str);
                Some(success(id, self.initialize_result(requested)))
            }
            "ping" => Some(success(id, json!({}))),
            "tools/list" => Some(success(id, json!({ "tools": self.tool_descriptors() }))),
            "tools/call" => Some(self.handle_tool_call(id, request.get("params"))),
            other => Some(error_response(
                id,
                -32601,
                &format!("method not found: {other}"),
            )),
        }
    }

    fn initialize_result(&self, requested_version: Option<&str>) -> Value {
        let negotiated = match requested_version {
            Some(version) if SUPPORTED_PROTOCOL_VERSIONS.contains(&version) => version,
            _ => PROTOCOL_VERSION,
        };
        json!({
            "protocolVersion": negotiated,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
        })
    }

    /// Tool registry: names, descriptions, and JSON schemas.
    pub fn tool_descriptors(&self) -> Value {
        json!([
            {
                "name": "widget_catalog",
                "description": "Lists the portable widget kinds this build supports, read from the library's own metadata.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            },
            {
                "name": "example_parity",
                "description": "Reports gui_* versus mock_* example pairs and the gaps between them, read from apps/native-gui-examples/examples/.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            },
            {
                "name": "backlog_query",
                "description": "Queries backlog.md rows by id, status, priority, and linked GitHub issue. Read-only. If NATIVE_GUI_PLANNING_DIR is unset and backlog.md is missing, prompt the user for the planning directory path.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Exact row id, for example B-280." },
                        "status": { "type": "string", "enum": ["open", "claimed", "done"] },
                        "priority": { "type": "string", "enum": ["P0", "P1", "P2", "P3"] },
                        "github_issue": { "type": "integer", "minimum": 1, "description": "Filter to rows linked to this GitHub issue number." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 200 },
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "backlog_validate",
                "description": "Structural checks over backlog.md: cell count, id shape, duplicate ids, priority/status vocabulary, claimants on claimed rows, and GitHub issue link summary. Read-only.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            },
            {
                "name": "backlog_claim",
                "description": "Claims an open backlog row as its single winner: advisory lock, re-read, verify open, write, verify after write. The agent string should be name plus UTC timestamp.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "Row id to claim, for example B-282." },
                        "agent": { "type": "string", "description": "Claimant recorded in Claimed by, for example backlog-dev 2026-09-13 04:00 UTC." },
                        "plan": { "type": "string", "description": "Optional plan to record in the Plan column." },
                        "expected_status": { "type": "string", "enum": ["open", "claimed", "done"], "description": "Status the caller last observed; defaults to open." },
                    },
                    "required": ["id", "agent"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "backlog_update",
                "description": "Updates status, claimant, plan, notes, or linked GitHub issues on one row with the same lock and verify-after-write protocol. Returns github_issue_follow_up when marking a linked row done on a branch other than main.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "status": { "type": "string", "enum": ["open", "claimed", "done"] },
                        "claimed_by": { "type": "string" },
                        "plan": { "type": "string" },
                        "notes": { "type": "string", "description": "Replaces the Notes column." },
                        "append_notes": { "type": "string", "description": "Appends to the Notes column after a space." },
                        "github_issues": { "type": "array", "items": { "type": "integer", "minimum": 1 }, "description": "GitHub issue numbers to merge into Source as GH: #N." },
                    },
                    "required": ["id"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "backlog_append",
                "description": "Appends a new row with the next free B-nnn id, allocated under the same lock. Cell text must avoid raw pipes (escape as backslash-pipe) and line breaks.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "priority": { "type": "string", "enum": ["P0", "P1", "P2", "P3"] },
                        "item": { "type": "string" },
                        "source": { "type": "string" },
                        "plan": { "type": "string" },
                        "notes": { "type": "string" },
                        "status": { "type": "string", "enum": ["open", "claimed", "done"], "description": "Defaults to open." },
                        "claimed_by": { "type": "string", "description": "Required when status is claimed." },
                        "github_issues": { "type": "array", "items": { "type": "integer", "minimum": 1 }, "description": "GitHub issue numbers to record in Source as GH: #N." },
                    },
                    "required": ["priority", "item", "source"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "verification_plan",
                "description": "Maps changed paths to the screenshot-review matrix lanes that apply, with each lane's exact command, exit criteria, and whether this host can run it. Pure: no side effects.",
                "inputSchema": {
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
                },
            },
            {
                "name": "run_lane",
                "description": "Runs one allowlisted verification lane (see verification_plan) with a pinned repository-root cwd, timeout with kill, and capped output; returns status, failing tests, and the first error block. Exec class.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "lane": { "type": "string", "description": "Lane id from verification_plan, for example mock_tests or example_run:mock_notepad." },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800, "description": "Seconds; defaults to the lane's own timeout." },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400, "description": "Log lines returned in tail; defaults to 60." },
                    },
                    "required": ["lane"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "gallery_verify",
                "description": "Verifies the screenshot manifest and generated galleries (wraps python scripts/update_screenshot_gallery.py --verify). Exec class, read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800 },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400 },
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "example_run",
                "description": "Runs a mock_* walkthrough headlessly and returns its PASS/FAIL summary. Refuses gui_* names: this tier never opens interactive windows unattended. Exec class.",
                "inputSchema": {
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
                },
            },
            {
                "name": "widget_props",
                "description": "Reports the widget property applicability matrix (WidgetProperty rows: operation name plus supported kinds), optionally filtered by kind or property. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "description": "Filter to one WidgetKind by exact variant name, for example DataGrid." },
                        "property": { "type": "string", "description": "Filter to one WidgetProperty by exact variant name, for example Checked." },
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "ui_snippet",
                "description": "Generates compiling Rust for a widget tree: `ui!` (static), `Node` (dynamic declarative trees), and `Bindings` (change-only writers) code. Pure; attributes are validated against the WidgetProperty table. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "style": { "type": "string", "enum": ["ui", "node"], "description": "`ui` emits a `ui!` macro block; `node` emits `Node` builder code with post-render setters. Defaults to `ui`." },
                        "title": { "type": "string", "description": "Window title; the root node's text wins when both are given." },
                        "root": {
                            "type": "object",
                            "description": "The Window node: { id, kind: \"Window\", text?, attrs?, children? }.",
                        },
                        "bindings": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "writer": { "type": "string", "enum": ["text", "checked", "value", "enabled", "rows"], "description": "Bindings method to emit." },
                                    "id": { "type": "string", "description": "Target node id inside this snippet; must be one of the generated ids." },
                                    "value": { "description": "String for text, boolean for checked/enabled, integer for value, array of strings for rows." },
                                },
                                "required": ["writer", "id", "value"],
                            },
                            "description": "Optional Bindings writers: { writer: text|checked|value|enabled|rows, id, value }.",
                        },
                    },
                    "required": ["root"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "design_validate",
                "description": "Validates a .native-gui-design.json document (the WYSIWYG editor schema) and returns path-addressed errors plus a summary. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Repository-relative file path (absolute paths must stay inside the repository root)." },
                        "design": { "description": "Inline document (JSON object) or JSON string, instead of path." },
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "design_to_rust",
                "description": "Generates a compiling Rust statement block for a valid .native-gui-design.json document, mirroring the WYSIWYG preview pipeline (create, set_*, attach, show). Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Repository-relative file path (absolute paths must stay inside the repository root)." },
                        "design": { "description": "Inline document (JSON object) or JSON string, instead of path." },
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "new_example_pair",
                "description": "Scaffolds a gui_/mock_ example pair: file skeletons plus the runner and doc checklist that scripts/check_example_coverage.py enforces. Pure; returns text, never writes files. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "snake_case pair name, for example download_manager (becomes gui_download_manager / mock_download_manager)." },
                        "title": { "type": "string", "description": "Window title used in both skeletons; derived from the name by default." },
                    },
                    "required": ["name"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "e2e_run",
                "description": "Runs E2E test scenarios headlessly using cargo test with the e2e feature and returns status, failing tests, and artifacts. Exec class.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scenario": { "type": "string", "description": "Scenario name or filter string." },
                        "backend": { "type": "string", "enum": ["mock", "gtk", "win32", "cocoa"], "description": "Backend override passed via NATIVE_GUI_E2E_BACKEND." },
                        "suite": { "type": "string", "enum": ["lib", "reference"], "description": "Which suite to run: native-gui-mock library unit tests (default) or apps/native-gui-examples/tests/e2e_reference_suites.rs." },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800, "description": "Seconds; defaults to 300." },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400, "description": "Log lines returned in tail; defaults to 60." },
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "e2e_screenshot",
                "description": "Inspects or runs an E2E scenario screenshot failure artifact. Exec class.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scenario": { "type": "string", "description": "Scenario name whose screenshot to inspect or run." },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800 },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400 },
                    },
                    "required": ["scenario"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "e2e_tree",
                "description": "Inspects the UI widget tree hierarchy of an E2E scenario from its artifacts or execution. Exec class.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scenario": { "type": "string", "description": "Scenario name whose widget tree to inspect." },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800 },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400 },
                    },
                    "required": ["scenario"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "e2e_artifacts",
                "description": "Lists a scenario's artifact bundle (screenshot, widget tree, events log, error report) and previews the error and event tail. Runs the scenario first when no bundle exists. Exec class.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scenario": { "type": "string", "description": "Scenario name whose artifact bundle to inspect." },
                        "timeout": { "type": "integer", "minimum": 1, "maximum": 1800 },
                        "tail_lines": { "type": "integer", "minimum": 1, "maximum": 400 },
                    },
                    "required": ["scenario"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "e2e_scenarios",
                "description": "Lists the E2E scenario names registered in the library, harness, and reference suites (static scan). Read-only.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            },
        ])
    }

    /// Runs a tool by name. Used by `tools/call` and the `--tool` CLI.
    pub fn call_tool(&self, name: &str, arguments: &Value) -> ToolResult {
        match name {
            "widget_catalog" => self.tool_widget_catalog(),
            "example_parity" => self.tool_example_parity(),
            "backlog_query" => backlog::query(&self.repo_root, arguments),
            "backlog_validate" => backlog::validate(&self.repo_root),
            "backlog_claim" => backlog::claim(&self.repo_root, arguments),
            "backlog_update" => backlog::update(&self.repo_root, arguments),
            "backlog_append" => backlog::append(&self.repo_root, arguments),
            "verification_plan" => verify::verification_plan(&self.repo_root, arguments),
            "run_lane" => verify::run_lane(&self.repo_root, arguments),
            "gallery_verify" => verify::gallery_verify(&self.repo_root, arguments),
            "example_run" => verify::example_run(&self.repo_root, arguments),
            "e2e_run" => verify::e2e_run(&self.repo_root, arguments),
            "e2e_screenshot" => verify::e2e_screenshot(&self.repo_root, arguments),
            "e2e_tree" => verify::e2e_tree(&self.repo_root, arguments),
            "e2e_artifacts" => verify::e2e_artifacts(&self.repo_root, arguments),
            "e2e_scenarios" => verify::e2e_scenarios(&self.repo_root, arguments),
            "widget_props" => authoring::widget_props(arguments),
            "ui_snippet" => authoring::ui_snippet(arguments),
            "design_validate" => design::design_validate(&self.repo_root, arguments),
            "design_to_rust" => design::design_to_rust(&self.repo_root, arguments),
            "new_example_pair" => authoring::new_example_pair(&self.repo_root, arguments),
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
        let kinds = native_gui::abstractable_widget_types();
        let names: Vec<String> = kinds.iter().map(|kind| format!("{kind:?}")).collect();
        to_text(&json!({ "count": names.len(), "kinds": names }))
    }

    // -----------------------------------------------------------------------
    // Tool: example_parity
    // -----------------------------------------------------------------------

    fn tool_example_parity(&self) -> ToolResult {
        let dir = self.repo_root.join(EXAMPLES_DIR);
        let entries = std::fs::read_dir(&dir)
            .map_err(|err| ToolError::Io(format!("read {}: {err}", dir.display())))?;

        let mut gui = std::collections::BTreeSet::new();
        let mut mock = std::collections::BTreeSet::new();
        for entry in entries {
            let entry =
                entry.map_err(|err| ToolError::Io(format!("read {}: {err}", dir.display())))?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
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
        let root =
            std::env::temp_dir().join(format!("native-gui-mcp-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(EXAMPLES_DIR)).expect("examples dir");
        std::fs::create_dir_all(root.join("docs")).expect("docs dir");
        std::fs::write(root.join(EXAMPLES_DIR).join("gui_alpha.rs"), "").expect("gui fixture");
        std::fs::write(root.join(EXAMPLES_DIR).join("mock_alpha.rs"), "").expect("mock fixture");
        std::fs::write(root.join(EXAMPLES_DIR).join("gui_solo.rs"), "").expect("solo fixture");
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
        assert_eq!(response["result"]["serverInfo"]["name"], SERVER_NAME);
    }

    #[test]
    fn initialize_negotiates_supported_protocol_versions() {
        let legacy_response = request(
            &server(),
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05", "capabilities": {} },
            }),
        );
        assert_eq!(legacy_response["result"]["protocolVersion"], "2024-11-05");

        let unknown_response = request(
            &server(),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize",
                "params": { "protocolVersion": "1999-01-01", "capabilities": {} },
            }),
        );
        assert_eq!(
            unknown_response["result"]["protocolVersion"],
            PROTOCOL_VERSION
        );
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
                "backlog_claim",
                "backlog_update",
                "backlog_append",
                "verification_plan",
                "run_lane",
                "gallery_verify",
                "example_run",
                "widget_props",
                "ui_snippet",
                "design_validate",
                "design_to_rust",
                "new_example_pair",
                "e2e_run",
                "e2e_screenshot",
                "e2e_tree",
                "e2e_artifacts",
                "e2e_scenarios"
            ]
        );
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object", "schema for {tool}");
            assert!(
                tool["description"]
                    .as_str()
                    .is_some_and(|text| !text.is_empty()),
                "description for {tool}"
            );
            let name = tool["name"].as_str().unwrap_or("<unnamed>");
            assert_arrays_declare_items(&tool["inputSchema"], name);
        }
    }

    /// Regression guard for the editor-side tool-schema validator
    /// (2026-09-25): VS Code rejects a tool outright — `Failed to validate
    /// tool mcp_native-gui-mcp_ui_snippet: Error: tool parameters array type must
    /// have items` — when an array parameter carries no `items` schema, so
    /// the tool silently disappears from the registry. Every array node in
    /// every `inputSchema` must declare its item schema.
    fn assert_arrays_declare_items(schema: &Value, path: &str) {
        match schema {
            Value::Object(map) => {
                if map.get("type").and_then(Value::as_str) == Some("array") {
                    assert!(
                        map.contains_key("items"),
                        "{path}: array schema must declare `items` (tools without it fail editor validation)"
                    );
                }
                for (key, value) in map {
                    assert_arrays_declare_items(value, &format!("{path}.{key}"));
                }
            }
            Value::Array(values) => {
                for (index, value) in values.iter().enumerate() {
                    assert_arrays_declare_items(value, &format!("{path}[{index}]"));
                }
            }
            _ => {}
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
        let examples = Server::default_repo_root().join(EXAMPLES_DIR);
        let mut live_gui = std::collections::BTreeSet::new();
        let mut live_mock = std::collections::BTreeSet::new();
        for entry in std::fs::read_dir(examples).unwrap() {
            let path = entry.unwrap().path();
            if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let stem = path.file_stem().unwrap().to_str().unwrap();
            if let Some(name) = stem.strip_prefix("gui_") {
                live_gui.insert(name.to_owned());
            } else if let Some(name) = stem.strip_prefix("mock_") {
                live_mock.insert(name.to_owned());
            }
        }
        assert_eq!(gui as usize, live_gui.len());
        assert_eq!(mock as usize, live_mock.len());
        assert_eq!(
            parity["pairs"],
            json!(live_gui.intersection(&live_mock).collect::<Vec<_>>())
        );
        assert_eq!(
            parity["gui_only"],
            json!(live_gui.difference(&live_mock).collect::<Vec<_>>())
        );
        assert_eq!(
            parity["mock_only"],
            json!(live_mock.difference(&live_gui).collect::<Vec<_>>())
        );
    }

    #[test]
    fn example_parity_requires_workspace_examples_not_retired_root_fixtures() {
        let root = std::env::temp_dir().join(format!(
            "native-gui-mcp-missing-parity-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("examples")).unwrap();
        std::fs::write(root.join("examples/gui_old.rs"), "").unwrap();
        std::fs::write(root.join("examples/mock_old.rs"), "").unwrap();
        let err = Server::new(&root)
            .call_tool("example_parity", &json!({}))
            .unwrap_err();
        assert_eq!(err.kind(), "io");
        assert!(err.message().contains(EXAMPLES_DIR));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn backlog_query_filters_rows_without_asserting_volatile_state() {
        // Drive a fixture table so this does not depend on how many rows
        // currently sit in the live backlog (which may be empty
        // after a completed-item archive).
        let root = std::env::temp_dir().join(format!(
            "native-gui-mcp-query-filter-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs").join("backlog.md"),
            concat!(
                "# Backlog\n\n",
                "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes |\n",
                "| --- | --- | --- | --- | --- | --- | --- | --- |\n",
                "| B-001 | P1 | alpha | src | open | | | |\n",
                "| B-002 | P2 | beta | src | done | | | |\n",
                "| B-003 | P3 | gamma | src | claimed | agent | | |\n",
            ),
        )
        .unwrap();
        let server = Server::new(&root);

        let (is_error, limited) = tool_call(&server, "backlog_query", json!({ "limit": 3 }));
        assert!(!is_error, "query must succeed: {limited}");
        assert_eq!(limited["returned"], 3);
        assert!(limited["matched"].as_u64().unwrap() >= 3);

        // Row status and backlog ids are volatile; use one returned by this query.
        let known_id = limited["rows"][0]["id"].as_str().unwrap();
        let known_status = limited["rows"][0]["status"].as_str().unwrap();

        let (_, by_status) = tool_call(&server, "backlog_query", json!({ "status": known_status }));
        assert!(by_status["matched"].as_u64().unwrap() > 0);
        for row in by_status["rows"].as_array().unwrap() {
            assert_eq!(row["status"], known_status);
        }

        let (_, by_id) = tool_call(&server, "backlog_query", json!({ "id": known_id }));
        assert_eq!(by_id["matched"], 1);
        assert_eq!(by_id["rows"][0]["id"], known_id);
        let _ = std::fs::remove_dir_all(root);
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
        assert!(root.join("tools").join("mcp").is_dir());
    }
}
