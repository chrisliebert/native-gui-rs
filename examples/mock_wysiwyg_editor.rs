//! Headless walkthrough for the WYSIWYG visual designer (backlog B-055).
//!
//! Exercises the backend-agnostic core (`examples/common/wysiwyg_editor`)
//! without a display: builds a design document, round-trips it through the
//! versioned JSON format, and asserts the validation story. The full editing
//! scenario lands with B-059.

#[path = "common/wysiwyg_editor/mod.rs"]
mod wysiwyg_editor;

use wysiwyg_editor::document::{validate_structure, DesignDocument, DesignNode, LayoutProps, NodeId};
use wysiwyg_editor::json;
use native_gui_rs::WidgetKind;

fn main() {
    // 1. A fresh document has exactly one Window root and passes invariants.
    let mut doc = DesignDocument::new("Sign in");
    assert!(validate_structure(&doc).is_empty());

    // 2. Compose: a full-size container with a label and a text input.
    let root = doc.window_node().map(|window| window.id).unwrap();
    let container = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Container, Some(root)));
    doc.find_node_mut(container).unwrap().layout = LayoutProps::Absolute {
        x: 0,
        y: 0,
        width: 480,
        height: 360,
    };
    let label = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::Label, Some(container)));
    doc.find_node_mut(label).unwrap().props.text = Some("Username".to_owned());
    let input = doc.add_node(DesignNode::new(NodeId(0), WidgetKind::TextInput, Some(container)));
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
    let mut ui = native_gui_rs::Ui::new(
        native_gui_rs::backend::mock::MockBackend::default(),
    );
    let ids = wysiwyg_editor::preview::apply_preview(&mut ui, &doc)
        .expect("preview applies");
    assert_eq!(ids.len(), doc.nodes.len());
    assert_eq!(ui.widget_count(), doc.nodes.len());
    let ops = wysiwyg_editor::preview::preview_ops(&doc);
    assert!(
        ops.iter()
            .any(|op| matches!(op, wysiwyg_editor::preview::PreviewOp::Show { .. }))
    );

    println!(
        "mock_wysiwyg_editor PASS — 8 scenarios, {} node(s) remaining, {} preview ops, {} bytes of JSON",
        doc.nodes.len(),
        ops.len(),
        json.len()
    );
}
