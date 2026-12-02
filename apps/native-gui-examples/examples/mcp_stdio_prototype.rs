//! MCP (Model Context Protocol) stdio prototype — backlog B-280 research spike.
//!
//! Proves the protocol core and the first three read-only tools proposed by
//! `docs/spikes/mcp-development-acceleration.md`, with **zero new dependencies**
//! (serde_json is already a crate dependency):
//!
//! - `initialize` / `ping` / `tools/list` / `tools/call` over newline-delimited
//!   JSON-RPC 2.0 on stdio (the MCP stdio transport).
//! - `widget_catalog` — the portable widget kinds, read from the library itself.
//! - `example_parity` — `gui_*` / `mock_*` example pairs and gaps, read from `examples/`.
//! - `backlog_query` — typed `docs/backlog.md` row queries by id, status, priority.
//!
//! This is a spike artifact, not a supported server: it is intentionally not
//! wired into the example runners, exposes no mutating tools, and pins a
//! protocol revision instead of negotiating through an SDK. The production
//! home for this protocol core is the `native-gui-mcp` crate (backlog B-281,
//! `tools/mcp/`); keep this example green as the historical spike record.
//!
//! Run the server (MCP stdio): `cargo run --example mcp_stdio_prototype`
//! Call one tool for a human-readable smoke: `cargo run --example mcp_stdio_prototype -- --tool backlog_query '{"status":"open","limit":5}'`
//! Run the protocol tests: `cargo test --example mcp_stdio_prototype`

use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use std::path::PathBuf;

#[cfg(test)]
thread_local! {
    static TEST_REPO_ROOT: std::cell::RefCell<Option<PathBuf>> = std::cell::RefCell::new(None);
}

use serde_json::{json, Value};

/// Pinned MCP revision for the prototype. The production server should
/// negotiate this through the SDK instead of hard-coding it.
const PROTOCOL_VERSION: &str = "2025-06-18";
const SERVER_NAME: &str = "native-gui-mcp-prototype";
const DEFAULT_QUERY_LIMIT: usize = 50;

fn repo_root() -> PathBuf {
    #[cfg(test)]
    if let Some(root) = TEST_REPO_ROOT.with(|slot| slot.borrow().clone()) {
        return root;
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .find(|p| p.join("docs").join("backlog.md").exists())
        .map(PathBuf::from)
        .unwrap_or(manifest)
}

// ---------------------------------------------------------------------------
// JSON-RPC / MCP message handling
// ---------------------------------------------------------------------------

/// Handles one incoming JSON-RPC message and returns the response line, or
/// `None` for notifications (which never receive a response in MCP).
fn handle_message(message: &str) -> Option<String> {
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

    let id = request.get("id").cloned();
    let Some(id) = id else {
        // Notification (`notifications/initialized`, `notifications/cancelled`, …).
        return None;
    };

    let method = request
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match method {
        "initialize" => Some(success(id, initialize_result())),
        "ping" => Some(success(id, json!({}))),
        "tools/list" => Some(success(id, json!({ "tools": tool_descriptors() }))),
        "tools/call" => Some(handle_tool_call(id, request.get("params"))),
        other => Some(error_response(
            id,
            -32601,
            &format!("method not found: {other}"),
        )),
    }
}

fn initialize_result() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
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

fn tool_descriptors() -> Value {
    json!([
        {
            "name": "widget_catalog",
            "description": "Lists the portable widget kinds this build supports, read from the library's own metadata.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
        },
        {
            "name": "example_parity",
            "description": "Reports gui_* versus mock_* example pairs and the gaps between them, read from examples/.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
        },
        {
            "name": "backlog_query",
            "description": "Queries docs/backlog.md rows by id, status, and priority. Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Exact row id, for example B-280." },
                    "status": { "type": "string", "enum": ["open", "claimed", "done"] },
                    "priority": { "type": "string", "enum": ["P0", "P1", "P2", "P3"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 },
                },
                "additionalProperties": false,
            },
        },
    ])
}

fn handle_tool_call(id: Value, params: Option<&Value>) -> String {
    let params = params.cloned().unwrap_or(Value::Null);
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let outcome = match name {
        "widget_catalog" => run_widget_catalog(),
        "example_parity" => run_example_parity(),
        "backlog_query" => run_backlog_query(&arguments),
        other => {
            return success(id, tool_error(&format!("unknown tool: {other}")));
        }
    };

    let result = match outcome {
        Ok(text) => tool_ok(&text),
        Err(message) => tool_error(&message),
    };
    success(id, result)
}

fn tool_ok(text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": false })
}

fn tool_error(message: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": message }], "isError": true })
}

// ---------------------------------------------------------------------------
// Tool: widget_catalog
// ---------------------------------------------------------------------------

fn run_widget_catalog() -> Result<String, String> {
    let kinds = native_gui::abstractable_widget_types();
    let names: Vec<String> = kinds.iter().map(|kind| format!("{kind:?}")).collect();
    let payload = json!({ "count": names.len(), "kinds": names });
    serde_json::to_string_pretty(&payload).map_err(|err| err.to_string())
}

// ---------------------------------------------------------------------------
// Tool: example_parity
// ---------------------------------------------------------------------------

fn run_example_parity() -> Result<String, String> {
    let manifest_examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
    let dir = if manifest_examples.exists() {
        manifest_examples
    } else {
        repo_root()
            .join("apps")
            .join("native-gui-examples")
            .join("examples")
    };
    let entries =
        std::fs::read_dir(&dir).map_err(|err| format!("read {}: {err}", dir.display()))?;

    let mut gui = BTreeSet::new();
    let mut mock = BTreeSet::new();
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

    let payload = json!({
        "gui_count": gui.len(),
        "mock_count": mock.len(),
        "pair_count": pairs.len(),
        "pairs": pairs,
        "gui_only": gui_only,
        "mock_only": mock_only,
    });
    serde_json::to_string_pretty(&payload).map_err(|err| err.to_string())
}

// ---------------------------------------------------------------------------
// Tool: backlog_query
// ---------------------------------------------------------------------------

fn run_backlog_query(arguments: &Value) -> Result<String, String> {
    let path = repo_root().join("docs").join("backlog.md");
    let text =
        std::fs::read_to_string(&path).map_err(|err| format!("read {}: {err}", path.display()))?;

    let id_filter = arguments.get("id").and_then(Value::as_str).map(str::trim);
    let status_filter = arguments
        .get("status")
        .and_then(Value::as_str)
        .map(str::trim);
    let priority_filter = arguments
        .get("priority")
        .and_then(Value::as_str)
        .map(str::trim);
    let limit = arguments
        .get("limit")
        .and_then(Value::as_u64)
        .map(|value| value.max(1) as usize)
        .unwrap_or(DEFAULT_QUERY_LIMIT);

    let mut rows = Vec::new();
    let mut malformed = 0usize;
    for line in text.lines() {
        if !line.trim_start().starts_with("| B-") {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        // A well-formed row is exactly `| id | pri | item | source | status | claimed | plan | notes |`
        // (10 split parts). Extra parts mean a raw pipe inside a cell shifted
        // every later column; count the row as malformed instead of reading it wrong.
        if fields.len() != 10 {
            malformed += 1;
            continue;
        }
        let row = json!({
            "id": fields[1].trim(),
            "priority": fields[2].trim(),
            "status": fields[5].trim(),
            "claimed_by": fields[6].trim(),
            "item": fields[3].trim(),
        });
        if id_filter.is_some_and(|want| want != row["id"].as_str().unwrap_or_default()) {
            continue;
        }
        if status_filter.is_some_and(|want| want != row["status"].as_str().unwrap_or_default()) {
            continue;
        }
        if priority_filter.is_some_and(|want| want != row["priority"].as_str().unwrap_or_default())
        {
            continue;
        }
        rows.push(row);
    }

    let matched = rows.len();
    rows.truncate(limit);
    let payload = json!({
        "matched": matched,
        "returned": rows.len(),
        "limit": limit,
        "malformed_rows": malformed,
        "rows": rows,
    });
    serde_json::to_string_pretty(&payload).map_err(|err| err.to_string())
}

// ---------------------------------------------------------------------------
// Transports: stdio server and a `--tool` CLI smoke
// ---------------------------------------------------------------------------

fn serve_stdio() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_message(&line) {
            let _ = writeln!(out, "{response}");
            let _ = out.flush();
        }
    }
}

fn run_tool_cli(name: &str, raw_arguments: &str) -> i32 {
    let arguments: Value = match serde_json::from_str(raw_arguments) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("invalid tool arguments JSON: {err}");
            return 2;
        }
    };
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    });
    let Some(response) = handle_message(&request.to_string()) else {
        eprintln!("no response for tool call");
        return 2;
    };
    let value: Value = match serde_json::from_str(&response) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("invalid response JSON: {err}");
            return 2;
        }
    };
    let result = &value["result"];
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    if result["isError"].as_bool() == Some(true) {
        eprintln!("{text}");
        return 2;
    }
    println!("{text}");
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--tool") {
        let name = args.get(1).map(String::as_str).unwrap_or("");
        let raw = args.get(2).map(String::as_str).unwrap_or("{}");
        std::process::exit(run_tool_cli(name, raw));
    }
    serve_stdio();
}

// ---------------------------------------------------------------------------
// Tests: drive the protocol handler directly.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn request(message: Value) -> Value {
        let line = message.to_string();
        let response = handle_message(&line).expect("request must produce a response");
        serde_json::from_str(&response).expect("response must be JSON")
    }

    fn tool_call(name: &str, arguments: Value) -> (bool, Value) {
        let response = request(json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments },
        }));
        let result = &response["result"];
        let is_error = result["isError"].as_bool().unwrap_or(false);
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let parsed = serde_json::from_str(text).unwrap_or(Value::Null);
        (is_error, parsed)
    }

    #[test]
    fn initialize_handshake_reports_tool_capability() {
        let response = request(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": PROTOCOL_VERSION, "capabilities": {} },
        }));
        assert_eq!(response["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(
            response["result"]["capabilities"]["tools"]["listChanged"],
            false
        );
        assert_eq!(response["result"]["serverInfo"]["name"], SERVER_NAME);
    }

    #[test]
    fn notifications_get_no_response() {
        let line = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
        assert!(handle_message(&line).is_none());
    }

    #[test]
    fn tools_list_exposes_schemas() {
        let response = request(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
        let tools = response["result"]["tools"].as_array().expect("tools array");
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(
            names,
            vec!["widget_catalog", "example_parity", "backlog_query"]
        );
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object", "schema for {tool}");
        }
    }

    #[test]
    fn widget_catalog_lists_the_portable_kinds() {
        let (is_error, catalog) = tool_call("widget_catalog", json!({}));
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
        let (is_error, parity) = tool_call("example_parity", json!({}));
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
    fn backlog_query_filters_by_status_id_and_limit() {
        // Drive a fixture table so this does not depend on how many rows
        // currently sit in the live docs/backlog.md (which may be empty
        // after a completed-item archive).
        let root =
            std::env::temp_dir().join(format!("native-gui-mcp-stdio-query-{}", std::process::id()));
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
        TEST_REPO_ROOT.with(|slot| *slot.borrow_mut() = Some(root.clone()));

        let (is_error, open) = tool_call("backlog_query", json!({ "status": "open" }));
        assert!(!is_error, "open query must succeed: {open}");
        assert!(
            open["malformed_rows"].as_u64().is_some(),
            "the tool always reports row hygiene"
        );
        for row in open["rows"].as_array().unwrap() {
            assert_eq!(row["status"], "open");
        }

        let (is_error, done) = tool_call("backlog_query", json!({ "status": "done" }));
        assert!(!is_error, "done query must succeed: {done}");
        assert!(done["matched"].as_u64().unwrap() > 0);
        for row in done["rows"].as_array().unwrap() {
            assert_eq!(row["status"], "done");
        }

        let known_id = done["rows"][0]["id"].as_str().unwrap();
        let (_, by_id) = tool_call("backlog_query", json!({ "id": known_id }));
        assert_eq!(by_id["matched"], 1);
        // Row status is volatile (items move through the backlog); assert
        // identity only so this spike's tests never rot with table state.
        assert_eq!(by_id["rows"][0]["id"], known_id);

        let (_, limited) = tool_call("backlog_query", json!({ "limit": 3 }));
        assert_eq!(limited["returned"], 3);
        TEST_REPO_ROOT.with(|slot| *slot.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unknown_methods_and_tools_are_typed_errors() {
        let response = request(json!({ "jsonrpc": "2.0", "id": 3, "method": "no/such" }));
        assert_eq!(response["error"]["code"], -32601);

        let (is_error, message) = tool_call("no_such_tool", json!({}));
        assert!(is_error);
        assert_eq!(message, Value::Null, "error text is not JSON payload");
    }

    #[test]
    fn malformed_input_reports_parse_error() {
        let response = handle_message("{not json").expect("parse error response");
        let value: Value = serde_json::from_str(&response).expect("JSON");
        assert_eq!(value["error"]["code"], -32700);
        assert_eq!(value["id"], Value::Null);
    }
}
