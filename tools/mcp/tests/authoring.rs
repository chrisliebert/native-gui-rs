//! MCP-004 acceptance proof for the authoring tools (B-284).
//!
//! The harness fixtures under `tests/fixtures/` embed the *exact* tool output
//! for the arguments pinned in this file between `>>>`/`<<<` markers: each
//! equality test fails the moment a generator changes, and every harness is
//! compiled (and run) by this crate, so the generated code is proven to
//! compile unmodified — not merely asserted as a string.

use ngrs_mcp::Server;
use serde_json::Value;

fn tool_call(name: &str, arguments: &str) -> Value {
    let server = Server::new(Server::default_repo_root());
    let args: Value = serde_json::from_str(arguments).expect("arguments JSON");
    let text = server
        .call_tool(name, &args)
        .unwrap_or_else(|err| panic!("tool {name} must succeed: {err}"));
    serde_json::from_str(&text).expect("payload JSON")
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Extracts the verbatim generated block from a compile harness.
fn embedded_code(fixture: &str) -> String {
    let mut inside = false;
    let mut block: Vec<&str> = Vec::new();
    for line in fixture.lines() {
        if line == "// >>> begin generated snippet" {
            inside = true;
            continue;
        }
        if line == "// <<< end generated snippet" {
            break;
        }
        if inside {
            block.push(line);
        }
    }
    assert!(inside, "fixture is missing the begin marker");
    let mut text = block.join("\n");
    text.push('\n');
    text
}

const UI_ARGS: &str = r#"{
    "style": "ui",
    "title": "Snippet demo",
    "root": {
        "id": "root",
        "kind": "Window",
        "children": [
            {
                "id": "greeting",
                "kind": "Label",
                "text": "Hello",
                "attrs": { "tooltip": "Tip", "size": [120, 24] }
            },
            {
                "id": "panel",
                "kind": "Container",
                "attrs": { "direction": "horizontal", "gap": 6, "padding": 8, "bg": [24, 28, 34] },
                "children": [
                    { "id": "zoom", "kind": "Slider", "attrs": { "value": 7 } },
                    { "id": "name", "kind": "TextInput", "text": "Ada" }
                ]
            },
            { "id": "format", "kind": "ComboBox", "attrs": { "size": [160, 28] } },
            { "id": "status", "kind": "Label", "attrs": { "enabled": false } }
        ]
    },
    "bindings": [
        { "writer": "text", "id": "greeting", "value": "Ready" },
        { "writer": "enabled", "id": "status", "value": true },
        { "writer": "value", "id": "zoom", "value": 3 }
    ]
}"#;

const NODE_ARGS: &str = r#"{
    "style": "node",
    "title": "Node demo",
    "root": {
        "id": "root",
        "kind": "Window",
        "children": [
            {
                "id": "panel",
                "kind": "Container",
                "attrs": { "direction": "vertical", "gap": 4, "padding": 8, "size": [320, 200] },
                "children": [
                    {
                        "id": "status",
                        "kind": "Label",
                        "text": "ready",
                        "attrs": { "tooltip": "State", "enabled": false }
                    },
                    {
                        "id": "remember",
                        "kind": "Checkbox",
                        "text": "Remember me",
                        "attrs": { "checked": true }
                    }
                ]
            },
            { "id": "zoom", "kind": "Slider", "attrs": { "value": 7 } }
        ]
    },
    "bindings": [ { "writer": "checked", "id": "remember", "value": false } ]
}"#;

const DESIGN_ARGS: &str =
    r#"{ "path": "tools/mcp/tests/fixtures/design_sign_in.ngrs-design.json" }"#;

const PAIR_ARGS: &str = r#"{ "name": "pair_demo" }"#;

/// The generated `design_to_rust` block, compiled by this crate.
#[path = "fixtures/design_sign_in_harness.rs"]
mod design_sign_in_harness;
/// The generated `gui_` skeleton, compiled by this crate.
#[path = "fixtures/pair_gui_skeleton.rs"]
#[allow(dead_code)] // compile-proof only: modules have no entry point, so `main` reads as dead
mod pair_gui_skeleton;
/// The generated `mock_` skeleton, compiled by this crate.
#[path = "fixtures/pair_mock_skeleton.rs"]
#[allow(dead_code)] // compile-proof only: modules have no entry point, so `main` reads as dead
mod pair_mock_skeleton;
/// The generated `Node` snippet, compiled by this crate.
#[path = "fixtures/snippet_node_harness.rs"]
mod snippet_node_harness;
/// The generated `ui!` snippet, compiled by this crate (`build` is called
/// below) and compared verbatim against fresh tool output.
#[path = "fixtures/snippet_ui_harness.rs"]
mod snippet_ui_harness;

#[test]
fn ui_snippet_matches_the_compiled_fixture() {
    let payload = tool_call("ui_snippet", UI_ARGS);
    let code = payload["code"].as_str().expect("code");
    assert_eq!(
        normalize(code),
        normalize(&embedded_code(include_str!(
            "fixtures/snippet_ui_harness.rs"
        ))),
        "ui_snippet output drifted from the compiled fixture"
    );
    assert_eq!(
        payload["ids"],
        serde_json::json!(["root", "greeting", "panel", "zoom", "name", "format", "status"])
    );
}

#[test]
fn generated_ui_snippet_runs_unmodified() {
    use native_gui_rs::backend::mock::MockBackend;
    use native_gui_rs::Ui;

    let mut ui = Ui::new(MockBackend::default());
    let (panel, zoom, status, writes) = snippet_ui_harness::build(&mut ui);

    assert_eq!(ui.widget_count(), 7);
    assert_eq!(
        ui.widget(panel).and_then(|spec| spec.container_gap),
        Some(6)
    );
    assert_eq!(ui.widget(zoom).and_then(|spec| spec.value), Some(3));
    assert_eq!(writes, 3, "one write per bindings call");
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.enabled),
        Some(true),
        "the enabled binding runs after the attribute"
    );
}

#[test]
fn node_snippet_matches_the_compiled_fixture() {
    let payload = tool_call("ui_snippet", NODE_ARGS);
    let code = payload["code"].as_str().expect("code");
    assert_eq!(
        normalize(code),
        normalize(&embedded_code(include_str!(
            "fixtures/snippet_node_harness.rs"
        ))),
        "ui_snippet node output drifted from the compiled fixture"
    );
}

#[test]
fn generated_node_snippet_runs_unmodified() {
    use native_gui_rs::backend::mock::MockBackend;
    use native_gui_rs::Ui;

    let mut ui = Ui::new(MockBackend::default());
    let (zoom, remember, status, writes) = snippet_node_harness::build(&mut ui);

    assert_eq!(ui.widget_count(), 5);
    assert_eq!(ui.widget(zoom).and_then(|spec| spec.value), Some(7));
    assert_eq!(
        ui.widget(remember).and_then(|spec| spec.checked),
        Some(false),
        "the checked binding runs after the attribute"
    );
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.tooltip.as_deref()),
        Some("State")
    );
    assert_eq!(writes, 1);
}

#[test]
fn design_to_rust_matches_the_compiled_fixture() {
    let payload = tool_call("design_to_rust", DESIGN_ARGS);
    assert_eq!(payload["generated"], true);
    assert_eq!(payload["node_count"], 3);
    let code = payload["code"].as_str().expect("code");
    assert_eq!(
        normalize(code),
        normalize(&embedded_code(include_str!(
            "fixtures/design_sign_in_harness.rs"
        ))),
        "design_to_rust output drifted from the compiled fixture"
    );
}

#[test]
fn generated_design_code_runs_unmodified() {
    use native_gui_rs::backend::mock::MockBackend;
    use native_gui_rs::Ui;

    let mut ui = Ui::new(MockBackend::default());
    let (window, label) = design_sign_in_harness::build(&mut ui);

    assert_eq!(ui.widget_count(), 3);
    assert_eq!(ui.backend().shown, vec![window]);
    assert_eq!(
        ui.widget(label).and_then(|spec| spec.text.as_deref()),
        Some("Username")
    );
}

#[test]
fn pair_skeletons_match_the_compiled_fixtures() {
    let payload = tool_call("new_example_pair", PAIR_ARGS);
    let files = payload["files"].as_array().expect("files");
    assert_eq!(files.len(), 2);
    assert_eq!(
        normalize(files[0]["content"].as_str().expect("gui content")),
        normalize(include_str!("fixtures/pair_gui_skeleton.rs")),
        "gui skeleton drifted from the compiled fixture"
    );
    assert_eq!(
        normalize(files[1]["content"].as_str().expect("mock content")),
        normalize(include_str!("fixtures/pair_mock_skeleton.rs")),
        "mock skeleton drifted from the compiled fixture"
    );
}

#[test]
fn pair_skeleton_modules_compile() {
    // Compilation is the assertion; keep the modules referenced.
    let _ = stringify!(pair_gui_skeleton);
    let _ = stringify!(pair_mock_skeleton);
}
