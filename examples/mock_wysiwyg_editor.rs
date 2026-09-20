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

    // 12. Shell-level placement (B-411): the same `EditorShell` the native
    // editor runs places a palette kind at the snapped click point, selects
    // it, and records an undoable command.
    use wysiwyg_editor::shell::{EditorShell, ShellNotice, SCENE_HEIGHT, SCENE_WIDTH};
    let mut editor = EditorShell::new("Shell walkthrough");
    let editor_root = editor.doc.window_node().map(|window| window.id).unwrap();
    editor.arm(WidgetKind::Button);
    let placed = editor.pointer_down((40, 24)).expect("armed click places");
    let placed_id = match &placed {
        EditorCommand::AddNode { nodes, .. } => nodes[0].id,
        _ => panic!("placement emits AddNode"),
    };
    assert_eq!(editor.selected, Some(placed_id));
    match editor.doc.find_node(placed_id).unwrap().layout {
        LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } => assert_eq!((x, y, width, height), (40, 24, 120, 32)),
        _ => panic!("placement is absolute"),
    }
    assert!(editor.doc.find_node(placed_id).unwrap().parent == Some(editor_root));

    // 13. Shell-level drag and resize through the shared interaction machine:
    // one coalesced move command per gesture, then a handle resize.
    editor.pointer_down((100, 40)); // body click keeps the selection
    assert_eq!(editor.selected, Some(placed_id));
    assert!(
        editor.pointer_move((102, 40)).is_none(),
        "below the 3 px drag threshold nothing is emitted"
    );
    let dragged = editor.pointer_move((102 + 40, 40)).expect("drag moves");
    assert!(matches!(dragged, EditorCommand::MoveNode { .. }));
    let undo_after_drag = editor.history.undo_len();
    editor.pointer_move((102 + 80, 40));
    assert_eq!(
        editor.history.undo_len(),
        undo_after_drag,
        "moves coalesce into one command per gesture"
    );
    editor.pointer_up((182, 40));

    let rect = match editor.doc.find_node(placed_id).unwrap().layout {
        LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } => (x, y, width, height),
        _ => panic!("absolute layout"),
    };
    assert_eq!(
        editor.pointer_down((rect.0 + rect.2, rect.1 + rect.3)),
        None,
        "the south-east handle is a drag, not a placement"
    );
    let resized = editor
        .pointer_move((rect.0 + rect.2 + 16, rect.1 + rect.3 + 8))
        .expect("handle drag resizes");
    assert!(matches!(resized, EditorCommand::ResizeNode { .. }));
    editor.pointer_up((rect.0 + rect.2 + 16, rect.1 + rect.3 + 8));
    match editor.doc.find_node(placed_id).unwrap().layout {
        LayoutProps::Absolute { width, height, .. } => {
            assert!(width > rect.2 && height > rect.3, "the node grew")
        }
        _ => panic!("absolute layout"),
    }

    // 14. Shell-level undo/redo and inspector mutation.
    assert!(editor.undo(), "the resize is undoable");
    assert!(editor.redo(), "the resize is redoable");
    assert!(editor.set_text(placed_id, Some("Launch".to_owned())));
    assert_eq!(
        editor
            .doc
            .find_node(placed_id)
            .unwrap()
            .props
            .text
            .as_deref(),
        Some("Launch")
    );
    assert!(editor.undo(), "inspector edits are undoable");
    assert_eq!(editor.doc.find_node(placed_id).unwrap().props.text, None);

    // 15. Shell-level save/open (the File > Save / File > Open paths), with
    // history reset across loads.
    let shell_file = std::env::temp_dir().join(format!(
        "ngrs-shell-walkthrough-{}.ngrs-design.json",
        std::process::id()
    ));
    editor.save_to(&shell_file).expect("shell save");
    let saved_nodes = editor.doc.nodes.len();
    editor.reset("Scratch");
    assert_eq!(editor.doc.nodes.len(), 1, "reset leaves the window root");
    editor.load_from(&shell_file).expect("shell load");
    assert_eq!(editor.doc.nodes.len(), saved_nodes);
    assert!(!editor.undo(), "load resets the history");
    let _ = std::fs::remove_file(&shell_file);

    // 16. The shared shell scene paints the node frame, label, selection
    // highlight, and resize handles the native canvas shows.
    editor.select(Some(placed_id));
    let shell_scene = editor.scene();
    assert!(
        shell_scene.primitives.iter().any(|primitive| matches!(
            primitive,
            CanvasPrimitive::Text { text, .. } if text.starts_with("Button #")
        )),
        "the scene labels every placed node"
    );
    assert!(
        shell_scene
            .primitives
            .iter()
            .filter(|primitive| matches!(primitive, CanvasPrimitive::Rect { .. }))
            .count()
            >= 2,
        "node frame plus handle squares"
    );
    assert_eq!(
        shell_scene
            .primitives
            .iter()
            .filter(|primitive| matches!(primitive, CanvasPrimitive::Line { .. }))
            .count(),
        ((SCENE_WIDTH / 8 - 1) + (SCENE_HEIGHT / 8 - 1)) as usize,
        "the retained canvas paints the full 8 px grid"
    );

    // 17. Inspector checked toggle (the native "Toggle Checked" button): the
    // checked state flows through the same undoable `SetProp` command, and a
    // repeat toggle records no history entry.
    let mut check_shell = EditorShell::new("Checked");
    let check_root = check_shell
        .doc
        .window_node()
        .map(|window| window.id)
        .unwrap();
    let checkbox = check_shell.doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Checkbox,
        Some(check_root),
    ));
    assert!(check_shell.set_checked(checkbox, true), "checked flips on");
    assert_eq!(
        check_shell.doc.find_node(checkbox).unwrap().props.checked,
        Some(true)
    );
    assert!(
        matches!(check_shell.notice(), Some(ShellNotice::PropEdited(id)) if *id == checkbox),
        "the inspector notice names the edited node"
    );
    assert!(
        !check_shell.set_checked(checkbox, true),
        "a repeat toggle records nothing"
    );
    assert!(check_shell.undo(), "the toggle is undoable");
    assert_eq!(
        check_shell.doc.find_node(checkbox).unwrap().props.checked,
        None
    );
    assert!(check_shell.redo(), "the toggle is redoable");
    assert_eq!(
        check_shell.doc.find_node(checkbox).unwrap().props.checked,
        Some(true)
    );

    // 18. Widget-tree rows (the native tree list): a row index maps to the
    // node in document order, out-of-range rows are refused, and selecting a
    // missing id keeps the previous selection instead of clearing it.
    let mut tree_shell = EditorShell::new("Tree");
    let tree_root = tree_shell
        .doc
        .window_node()
        .map(|window| window.id)
        .unwrap();
    tree_shell.arm(WidgetKind::Label);
    let tree_label = match tree_shell.pointer_down((32, 32)).expect("placement") {
        EditorCommand::AddNode { nodes, .. } => nodes[0].id,
        _ => panic!("placement emits AddNode"),
    };
    assert_eq!(
        tree_shell.node_at_row(0),
        Some(tree_root),
        "row 0 is the window"
    );
    assert_eq!(
        tree_shell.node_at_row(1),
        Some(tree_label),
        "row 1 is the node"
    );
    assert_eq!(tree_shell.node_at_row(2), None, "there are no phantom rows");
    tree_shell.select(None);
    tree_shell.select(tree_shell.node_at_row(1));
    assert_eq!(tree_shell.selected, Some(tree_label));
    tree_shell.select(Some(NodeId(4096)));
    assert_eq!(
        tree_shell.selected,
        Some(tree_label),
        "selecting a missing node keeps the previous selection"
    );

    // 19. Diffed preview refresh (B-295): a property edit patches exactly the
    // affected widget — one coalesced `Apply`, no rebuild, no widget churn.
    let mut live_doc = DesignDocument::new("Refresh");
    let live_root = live_doc.window_node().map(|window| window.id).unwrap();
    let live_label = live_doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Label,
        Some(live_root),
    ));
    live_doc.find_node_mut(live_label).unwrap().props.text = Some("Before".to_owned());

    let mut live_ui = native_gui_rs::Ui::new(native_gui_rs::backend::mock::MockBackend::default());
    let mut live_ids =
        wysiwyg_editor::preview::apply_preview(&mut live_ui, &live_doc).expect("initial preview");
    let widgets_before = live_ui.widget_count();

    let snapshot = live_doc.clone();
    {
        let node = live_doc.find_node_mut(live_label).unwrap();
        node.props.text = Some("After".to_owned());
        node.props.background_color = Some(wysiwyg_editor::document::Rgb {
            r: 10,
            g: 20,
            b: 30,
        });
    }
    let ops = wysiwyg_editor::preview::apply_preview_diff(
        &mut live_ui,
        &snapshot,
        &live_doc,
        &mut live_ids,
    )
    .expect("diffed refresh");
    assert_eq!(
        ops.len(),
        1,
        "text + colour collapse into one apply: {ops:?}"
    );
    assert!(matches!(
        ops[0],
        wysiwyg_editor::preview::PreviewOp::Apply { node_id, .. } if node_id == live_label
    ));
    assert_eq!(
        live_ui
            .widget(live_ids[&live_label])
            .and_then(|spec| spec.text.clone()),
        Some("After".to_owned())
    );
    assert_eq!(
        live_ui
            .widget(live_ids[&live_label])
            .and_then(|spec| spec.background_color),
        Some(Color::rgb(10, 20, 30))
    );
    assert_eq!(live_ui.widget_count(), widgets_before, "no widget churn");

    // 20. An edit-free refresh is a free no-op: no ops and no widget touched.
    let ops = wysiwyg_editor::preview::apply_preview_diff(
        &mut live_ui,
        &live_doc,
        &live_doc,
        &mut live_ids,
    )
    .expect("no-op refresh");
    assert!(ops.is_empty(), "no-op refresh emitted: {ops:?}");

    // 21. A structural batch patches only the delta: the added node is created
    // and attached, the removed node leaves no widget behind, and the tracked
    // graph stays exactly the document's size.
    let base = live_doc.clone();
    let added = live_doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Container,
        Some(live_root),
    ));
    live_doc.remove_subtree(live_label);
    let ops =
        wysiwyg_editor::preview::apply_preview_diff(&mut live_ui, &base, &live_doc, &mut live_ids)
            .expect("structural refresh");
    assert!(
        ops.contains(&wysiwyg_editor::preview::PreviewOp::Create {
            node_id: added,
            kind: WidgetKind::Container,
            text: None,
        }),
        "the added node is created: {ops:?}"
    );
    assert!(
        ops.contains(&wysiwyg_editor::preview::PreviewOp::Remove {
            node_id: live_label
        }),
        "the removed node is dropped: {ops:?}"
    );
    assert!(
        !live_ids.contains_key(&live_label),
        "the removed node leaves the tracked map"
    );
    assert_eq!(
        live_ui.widget_count(),
        live_ids.len(),
        "the graph matches the tracked map after the batch"
    );

    println!(
        "mock_wysiwyg_editor PASS — 21 scenarios, {} node(s) remaining, {} preview ops, {} bytes of JSON",
        doc.nodes.len(),
        ops.len(),
        json.len()
    );
}
