//! Headless walkthrough for the WYSIWYG visual designer (backlog B-055).
//!
//! Exercises the backend-agnostic core (`examples/common/wysiwyg_editor`)
//! without a display: builds a design document, round-trips it through the
//! versioned JSON format, and asserts the validation story. The full editing
//! scenario lands with B-059.

#[path = "common/wysiwyg_editor/mod.rs"]
mod wysiwyg_editor;

use native_gui_rs::{CanvasPrimitive, CanvasRect, CanvasScene, Color, UiEvent, WidgetKind};
use wysiwyg_editor::document::{
    validate_structure, DesignDocument, DesignNode, LayoutProps, NodeId,
};
use wysiwyg_editor::json;

fn main() {
    // Ledger generator (PLAN-006, B-297): rewrite the checked-in coverage
    // markdown from the table (run from the workspace root).
    if std::env::args().any(|arg| arg == "--coverage") {
        let path = std::path::Path::new("docs/wysiwyg-coverage.md");
        std::fs::write(path, wysiwyg_editor::coverage::markdown()).expect("write coverage ledger");
        println!("wrote {}", path.display());
        return;
    }

    // 1. A fresh document has exactly one Window root and passes invariants.
    let mut doc = DesignDocument::new("Sign in");
    assert!(validate_structure(&doc).is_empty());

    // 2. Compose: a full-size container with a label and a text input.
    let root = doc.window_node().map(|window| window.id).unwrap();
    let container = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Container,
        Some(root),
    ));
    doc.find_node_mut(container).unwrap().layout = LayoutProps::Absolute {
        x: 0,
        y: 0,
        width: 480,
        height: 360,
    };
    let label = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Label,
        Some(container),
    ));
    doc.find_node_mut(label).unwrap().props.text = Some("Username".to_owned());
    let input = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::TextInput,
        Some(container),
    ));
    doc.find_node_mut(input).unwrap().layout = LayoutProps::Absolute {
        x: 16,
        y: 40,
        width: 200,
        height: 32,
    };
    assert_eq!(doc.nodes.len(), 4);

    // 3. Save → load round-trips losslessly.
    let json = json::save(&doc).expect("save should succeed");
    let loaded = json::load(&json).expect("load should succeed");
    assert_eq!(loaded, doc);
    assert!(json.contains("\"schema\": \"ngrs-design\""));
    assert!(json.contains("\"kind\": \"TextInput\""));

    // 4. Bad documents are refused with path-addressed errors.
    let mut bad = loaded.clone();
    bad.find_node_mut(label).unwrap().props.checked = Some(true); // Checkbox-only
    assert!(json::save(&bad).is_err());

    let unknown_kind = r#"{"schema":"ngrs-design","version":1,
        "window":{"title":"t","width":10,"height":10},
        "nodes":[{"id":1,"kind":"Wat","parent":null,
                  "props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}]}"#;
    let err = json::load(unknown_kind).expect_err("unknown kind refused");
    assert!(err[0].path.ends_with("kind"));

    // 5. Node ids are document-local and stable; removing a subtree cascades.
    let removed = doc.remove_subtree(container);
    assert_eq!(removed.len(), 3); // container + label + input
    assert!(doc.find_node(label).is_none());
    assert_eq!(doc.nodes.len(), 1);

    // 6. Commands undo/redo exactly (move round-trips through the history).
    let root = doc.window_node().map(|window| window.id).unwrap();
    let button = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Button, Some(root)));
    use wysiwyg_editor::commands::{EditorCommand, History, PropField, PropValue};
    let mut history = History::new(200);
    history.push(
        EditorCommand::SetProp {
            id: button,
            field: PropField::Text,
            old: None,
            new: Some(PropValue::Text("Click me".to_owned())),
        },
        false,
    );
    history.undo(&mut doc).expect("undo set-prop");
    assert_eq!(doc.find_node(button).unwrap().props.text, None);
    history.redo(&mut doc).expect("redo set-prop");
    assert_eq!(
        doc.find_node(button).unwrap().props.text.as_deref(),
        Some("Click me")
    );

    // 7. Gesture coalescing + snap: a drag past the threshold emits one
    // merged, grid-snapped move command.
    use wysiwyg_editor::interaction::Interaction;
    let mut interaction = Interaction::new(3.0, 8);
    interaction.pointer_down(&doc, (60, 16), None, Some((button, None)));
    for step in 1..=4 {
        let command = interaction
            .pointer_move((60 + step * 8, 16))
            .expect("drag emits a move");
        history.push(command, true);
    }
    interaction.pointer_up((92, 16));
    assert_eq!(
        history.undo_len(),
        2,
        "set-prop + one merged move: one undoable command per gesture"
    );

    // 8. Preview pipeline: the document lowers to an ordered operation list
    // and builds the same widget graph on the Mock backend.
    let mut ui = native_gui_rs::Ui::new(native_gui_rs::backend::mock::MockBackend::default());
    let ids = wysiwyg_editor::preview::apply_preview(&mut ui, &doc).expect("preview applies");
    assert_eq!(ids.len(), doc.nodes.len());
    assert_eq!(ui.widget_count(), doc.nodes.len());
    let ops = wysiwyg_editor::preview::preview_ops(&doc);
    assert!(ops
        .iter()
        .any(|op| matches!(op, wysiwyg_editor::preview::PreviewOp::Show { .. })));

    // 9. The editor surface is a real shared Canvas on Mock: scenes and
    // pointer events use the same public API as the native shell.
    let canvas_window = ui
        .create(WidgetKind::Window, Some("Editor Mock"))
        .expect("canvas window creates");
    let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas creates");
    ui.attach(canvas_window, canvas).expect("canvas attaches");
    let mut scene = CanvasScene::new(320.0, 200.0);
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 16,
            y: 16,
            width: 120,
            height: 32,
        },
        fill: Some(Color::rgb(225, 239, 255)),
        stroke: Some(Color::rgb(28, 105, 190)),
        stroke_width: 2,
    });
    ui.set_canvas_scene(canvas, &scene)
        .expect("canvas scene sets");
    ui.backend_mut().push_event(UiEvent::PointerDown {
        widget_id: canvas,
        x: 16.0,
        y: 16.0,
        button: 1,
    });
    assert!(
        matches!(ui.poll_event().unwrap(), Some(UiEvent::PointerDown { widget_id, .. }) if widget_id == canvas)
    );
    assert_eq!(ui.backend().last_canvas_scene(), Some(&scene));

    // 10. Shell-level placement: the palette arms a kind, the shell pushes an
    // `AddNode` command, and undo removes it again — exactly like
    // `gui_wysiwyg_editor` does.
    let mut shell_doc = doc.clone();
    let mut shell_history = wysiwyg_editor::commands::History::new(200);
    let shell_root = shell_doc.window_node().map(|window| window.id).unwrap();
    let mut placed = DesignNode::new(NodeId(0), WidgetKind::Button, Some(shell_root));
    placed.layout = LayoutProps::Absolute {
        x: 16,
        y: 16,
        width: 120,
        height: 32,
    };
    let placed_id = shell_doc.add_node(placed.clone());
    shell_history.push(
        wysiwyg_editor::commands::EditorCommand::AddNode {
            nodes: vec![shell_doc.find_node(placed_id).unwrap().clone()],
            index: shell_doc.nodes.len() - 1,
        },
        false,
    );
    shell_history.undo(&mut shell_doc).expect("undo placement");
    assert!(shell_doc.find_node(placed_id).is_none());
    shell_history.redo(&mut shell_doc).expect("redo placement");
    assert!(shell_doc.find_node(placed_id).is_some());

    // 11. Save → load round-trip through a real temp file (the File > Save
    // path), then structural validation stays clean.
    let temp_file = std::env::temp_dir().join(format!(
        "ngrs-wysiwyg-test-{}.ngrs-design.json",
        std::process::id()
    ));
    let saved_json = json::save(&shell_doc).expect("shell doc saves");
    std::fs::write(&temp_file, &saved_json).expect("write design file");
    let reloaded = json::load(&std::fs::read_to_string(&temp_file).expect("read back"))
        .expect("reload design file");
    assert_eq!(reloaded, shell_doc);
    let _ = std::fs::remove_file(&temp_file);

    println!(
        "mock_wysiwyg_editor PASS — 11 scenarios, {} node(s) remaining, {} preview ops, {} bytes of JSON",
        doc.nodes.len(),
        ops.len(),
        json.len()
    );
}
