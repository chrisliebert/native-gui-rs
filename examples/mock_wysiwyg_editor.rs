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
    use wysiwyg_editor::shell::EditorShell;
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

    // 17. Autosave journal kill-test (PLAN-003 / B-294): a session commits
    // edits, flushes at rest, and "crashes" without saving; recovery returns
    // the exact committed document with zero loss.
    use wysiwyg_editor::journal;
    let kill_dir = std::env::temp_dir().join(format!("ngrs-wysiwyg-kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&kill_dir);
    let kill_journal = journal::journal_path(&kill_dir);
    let kill_design = kill_dir.join("design.ngrs-design.json");
    let committed_checkpoint;
    {
        let mut dying = EditorShell::new("Kill test");
        dying.enable_autosave(
            kill_journal.clone(),
            Some(kill_design.clone()),
            journal::DEFAULT_DEBOUNCE_MS,
        );
        dying.arm(WidgetKind::Button);
        let placed = dying.pointer_down((40, 24)).expect("armed click places");
        let placed_id = match &placed {
            EditorCommand::AddNode { nodes, .. } => nodes[0].id,
            _ => panic!("placement emits AddNode"),
        };
        assert!(dying.set_text(placed_id, Some("Journaled".to_owned())));
        dying.pointer_up((40, 24));
        assert!(dying.is_dirty(), "committed edits are unsaved");
        committed_checkpoint = dying.checkpoint();
        assert!(
            dying.autosave_flush(0).expect("flush at rest").is_ok(),
            "the at-rest flush writes the committed state"
        );
        assert_eq!(dying.autosave.as_ref().unwrap().writes(), 1);
        // Crash: the shell is dropped without `save_to`.
    }
    let recovered = journal::read(&kill_journal).expect("journal recovers after the crash");
    assert_eq!(
        recovered.snapshot.checkpoint, committed_checkpoint,
        "every committed edit is journaled"
    );
    let mut reborn = EditorShell::new("Kill test");
    reborn.enable_autosave(
        kill_journal.clone(),
        Some(kill_design.clone()),
        journal::DEFAULT_DEBOUNCE_MS,
    );
    reborn.adopt(recovered.snapshot.document);
    assert_eq!(reborn.doc.nodes.len(), 2, "window + placed button survive");
    assert!(reborn
        .doc
        .nodes
        .iter()
        .any(|node| node.props.text.as_deref() == Some("Journaled")));
    assert!(
        reborn.is_dirty(),
        "a recovered design differs from the file"
    );
    assert!(matches!(
        reborn.notice(),
        Some(wysiwyg_editor::shell::ShellNotice::Recovered)
    ));

    // 18. Debounced writes coalesce rapid commits; the window elapses before
    // the next automatic write, and the journal then holds the newest state.
    {
        let deb_journal = journal::journal_path(&kill_dir.join("debounce"));
        let mut editor = EditorShell::new("Debounce");
        editor.enable_autosave(deb_journal.clone(), None, 5_000);
        editor.arm(WidgetKind::Label);
        let placed = editor.pointer_down((16, 16)).expect("placement");
        let label_id = match &placed {
            EditorCommand::AddNode { nodes, .. } => nodes[0].id,
            _ => panic!("placement emits AddNode"),
        };
        editor
            .autosave_tick(0)
            .expect("first commit is due immediately")
            .expect("first write");
        let writes = editor.autosave.as_ref().unwrap().writes();
        assert!(editor.set_text(label_id, Some("A".to_owned())));
        assert!(editor.set_text(label_id, Some("B".to_owned())));
        assert!(
            editor.autosave_tick(1_000).is_none(),
            "within the debounce window nothing is written"
        );
        assert!(editor.autosave_tick(4_999).is_none());
        assert_eq!(editor.autosave.as_ref().unwrap().writes(), writes);
        editor
            .autosave_tick(5_000)
            .expect("window elapsed")
            .expect("second write");
        assert_eq!(editor.autosave.as_ref().unwrap().writes(), writes + 1);
        let latest = journal::read(&deb_journal).expect("latest journal");
        assert!(
            latest
                .snapshot
                .document
                .nodes
                .iter()
                .any(|node| node.props.text.as_deref() == Some("B")),
            "the debounced write carries the newest committed state"
        );
    }

    // 19. A corrupted current file falls back to the last-good backup.
    {
        let fallback_journal = journal::journal_path(&kill_dir.join("fallback"));
        let mut editor = EditorShell::new("Fallback");
        editor.enable_autosave(fallback_journal.clone(), None, 0);
        editor.arm(WidgetKind::Label);
        editor.pointer_down((16, 16));
        editor.autosave_flush(0).expect("first").expect("write");
        editor.arm(WidgetKind::Label);
        editor.pointer_down((48, 16));
        editor.autosave_flush(1).expect("second").expect("write");
        std::fs::write(&fallback_journal, "{ this is not a journal")
            .expect("corrupt the current file");
        let recovery = journal::read(&fallback_journal).expect("backup recovery");
        assert!(recovery.from_backup, "the fallback is flagged");
        assert_eq!(
            recovery.snapshot.checkpoint, 1,
            "the backup is one write old"
        );
        assert_eq!(recovery.snapshot.document.nodes.len(), 2);
    }

    // 20. Save and load clear the journal; reset journals the fresh document.
    {
        let life_journal = journal::journal_path(&kill_dir.join("lifecycle"));
        let life_design = kill_dir.join("lifecycle").join("design.ngrs-design.json");
        let mut editor = EditorShell::new("Lifecycle");
        editor.enable_autosave(life_journal.clone(), Some(life_design.clone()), 10);
        editor.arm(WidgetKind::Button);
        editor.pointer_down((32, 32));
        assert!(editor.is_dirty());
        editor.autosave_flush(0).expect("flush").expect("write");
        assert!(life_journal.exists());
        editor.save_to(&life_design).expect("save");
        assert!(!editor.is_dirty(), "save is the dirty baseline");
        assert!(!life_journal.exists(), "save clears the journal");

        let button_id = editor
            .doc
            .nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Button)
            .map(|node| node.id)
            .expect("the placed button");
        assert!(editor.set_text(button_id, Some("Again".to_owned())));
        editor.autosave_flush(1).expect("flush").expect("write");
        assert!(life_journal.exists());
        editor.load_from(&life_design).expect("load");
        assert!(!life_journal.exists(), "load clears the journal");
        assert!(!editor.is_dirty());

        editor.reset("Fresh");
        editor.autosave_flush(2).expect("flush").expect("write");
        let fresh = journal::read(&life_journal).expect("fresh journal");
        assert_eq!(fresh.snapshot.document.nodes.len(), 1, "empty root only");
        assert!(editor.is_dirty(), "a new document is unsaved work");
    }

    // 21. A newer-version journal is refused and never overwritten.
    {
        let newer_journal = journal::journal_path(&kill_dir.join("newer"));
        std::fs::create_dir_all(newer_journal.parent().unwrap()).expect("journal dir");
        let newer = r#"{"schema":"ngrs-design-journal","version":99,
            "checkpoint":1,"designPath":null,"document":{}}"#;
        std::fs::write(&newer_journal, newer).expect("write newer journal");
        assert!(matches!(
            journal::inspect(&newer_journal),
            journal::Inspect::RefusedNewer(99)
        ));
        assert!(journal::read(&newer_journal).is_none());
        let mut editor = EditorShell::new("Newer");
        editor.enable_autosave(newer_journal.clone(), None, 0);
        editor.arm(WidgetKind::Label);
        editor.pointer_down((16, 16));
        let err = editor
            .autosave_flush(0)
            .expect("flush attempted")
            .expect_err("the newer journal must be refused");
        assert!(err.contains("version 99"), "{err}");
        assert_eq!(
            std::fs::read_to_string(&newer_journal).expect("read back"),
            newer,
            "the newer journal is untouched"
        );
    }
    let _ = std::fs::remove_dir_all(&kill_dir);

    println!(
        "mock_wysiwyg_editor PASS — 21 scenarios, {} node(s) remaining, {} preview ops, {} bytes of JSON",
        doc.nodes.len(),
        ops.len(),
        json.len()
    );
}
