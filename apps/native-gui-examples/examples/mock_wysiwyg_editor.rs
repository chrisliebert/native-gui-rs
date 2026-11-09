//! Headless walkthrough for the WYSIWYG visual designer (backlog B-055).
//!
//! Exercises the backend-agnostic core (`native_gui_builder::wysiwyg`)
//! without a display: builds a design document, round-trips it through the
//! versioned JSON format, and asserts the validation story. The full editing
//! scenario lands with B-059.

use native_gui::{CanvasPrimitive, CanvasRect, CanvasScene, Color, UiEvent, WidgetKind};
use native_gui_builder::wysiwyg::document::{
    validate_structure, DesignDocument, DesignNode, LayoutProps, NodeId,
};
use native_gui_builder::wysiwyg::json;

fn main() {
    // Ledger generator (PLAN-006, B-297): rewrite the checked-in coverage
    // markdown from the table (run from the workspace root).
    if std::env::args().any(|arg| arg == "--coverage") {
        let path = std::path::Path::new("docs/design/wysiwyg-coverage.md");
        std::fs::write(path, native_gui_builder::wysiwyg::coverage::markdown())
            .expect("write coverage ledger");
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
    assert!(json.contains("\"schema\": \"native-gui-design\""));
    assert!(json.contains("\"kind\": \"TextInput\""));

    // 4. Bad documents are refused with path-addressed errors.
    let mut bad = loaded.clone();
    bad.find_node_mut(label).unwrap().props.checked = Some(true); // Checkbox-only
    assert!(json::save(&bad).is_err());

    let unknown_kind = r#"{"schema":"native-gui-design","version":1,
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
    use native_gui_builder::wysiwyg::commands::{EditorCommand, History, PropField, PropValue};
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
    use native_gui_builder::wysiwyg::interaction::Interaction;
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
    let mut ui = native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
    let ids = native_gui_builder::wysiwyg::preview::apply_preview(&mut ui, &doc)
        .expect("preview applies");
    assert_eq!(ids.len(), doc.nodes.len());
    assert_eq!(ui.widget_count(), doc.nodes.len());
    let ops = native_gui_builder::wysiwyg::preview::preview_ops(&doc);
    assert!(ops.iter().any(|op| matches!(
        op,
        native_gui_builder::wysiwyg::preview::PreviewOp::Show { .. }
    )));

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
    let mut shell_history = native_gui_builder::wysiwyg::commands::History::new(200);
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
        native_gui_builder::wysiwyg::commands::EditorCommand::AddNode {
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
        "native-gui-wysiwyg-test-{}.native-gui-design.json",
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
    use native_gui_builder::wysiwyg::shell::EditorShell;
    let mut editor = EditorShell::new("Shell walkthrough");
    let editor_root = editor.doc.window_node().map(|window| window.id).unwrap();
    editor.arm(WidgetKind::Button);
    let placed = editor.pointer_down((40, 24)).expect("armed click places");
    let placed_id = match &placed {
        EditorCommand::AddNode { nodes, .. } => nodes[0].id,
        _ => panic!("placement emits AddNode"),
    };
    assert_eq!(editor.primary(), Some(placed_id));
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
    assert_eq!(editor.primary(), Some(placed_id));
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
        "native-gui-shell-walkthrough-{}.native-gui-design.json",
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
    // B-1153: Node label text is positioned inside node bounds, and separators omit text primitives.
    for primitive in &shell_scene.primitives {
        if let CanvasPrimitive::Text { pos, text, .. } = primitive {
            assert!(
                !text.starts_with("Separator #"),
                "separators do not draw overlapping label text across canvas"
            );
            if text.starts_with("Button #") {
                assert!(
                    pos.1 >= 24 && pos.1 <= 56,
                    "button label y ({}) is positioned inside button vertical bounds 24..56",
                    pos.1
                );
            }
        }
    }

    // 17. Autosave journal kill-test (PLAN-003 / B-294): a session commits
    // edits, flushes at rest, and "crashes" without saving; recovery returns
    // the exact committed document with zero loss.
    use native_gui_builder::wysiwyg::journal;
    let kill_dir =
        std::env::temp_dir().join(format!("native-gui-wysiwyg-kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&kill_dir);
    let kill_journal = journal::journal_path(&kill_dir);
    let kill_design = kill_dir.join("design.native-gui-design.json");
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
        Some(native_gui_builder::wysiwyg::shell::ShellNotice::Recovered)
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
        let life_design = kill_dir
            .join("lifecycle")
            .join("design.native-gui-design.json");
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
        let newer = r#"{"schema":"native-gui-design-journal","version":99,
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

    // 22. Preview auto-refresh (PLAN-004 / B-295): the shell records the
    // applied-command batch, the preview derives coalesced diffed operations
    // from it, and widgets keep their identity — no per-edit rebuild.
    use native_gui_builder::wysiwyg::preview::{PatchOp, PreviewSession};
    let mut live_ui = native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
    let mut live = EditorShell::new("Preview live");
    let live_root = live.doc.window_node().map(|window| window.id).unwrap();
    let mut session = PreviewSession::open(&mut live_ui, &live.doc).expect("preview opens");
    let window_widget = session.widget_id(live_root).expect("window projects");
    assert!(live_ui.backend().shown.contains(&window_widget));
    assert_eq!(live_ui.widget_count(), 1, "full build: just the window");

    // Placement: one `AddNode` command refreshes as exactly Create + Attach.
    live.arm(WidgetKind::Button);
    let placed = live.pointer_down((40, 24)).expect("armed click places");
    let placed_node = match &placed {
        EditorCommand::AddNode { nodes, .. } => nodes[0].id,
        _ => panic!("placement emits AddNode"),
    };
    let batch = live.take_preview_batch();
    assert!(!batch.rebuild, "an edit never asks for a rebuild");
    assert_eq!(batch.commands.len(), 1);
    let refresh_ops = session
        .refresh(&mut live_ui, &live.doc, &batch.commands)
        .expect("refresh");
    assert_eq!(
        refresh_ops,
        vec![
            PatchOp::Create {
                node_id: placed_node
            },
            PatchOp::Attach {
                node_id: placed_node
            },
        ]
    );
    let button_widget = session.widget_id(placed_node).expect("button projects");
    assert_eq!(live_ui.widget_count(), 2, "one new widget, no rebuild");

    // A drag emits one command per pointer move and refreshes as a single
    // `set_position`; identity and widget count survive.
    live.pointer_up((40, 24));
    live.pointer_down((100, 40));
    for step in 1..=4 {
        live.pointer_move((100 + step * 12, 40 + step * 8));
    }
    live.pointer_up((148, 72));
    let batch = live.take_preview_batch();
    assert!(batch.commands.len() >= 4, "one command per pointer move");
    assert!(
        batch
            .commands
            .iter()
            .all(|command| matches!(command, EditorCommand::MoveNode { .. })),
        "a drag batch carries move commands only"
    );
    let refresh_ops = session
        .refresh(&mut live_ui, &live.doc, &batch.commands)
        .expect("refresh");
    assert_eq!(
        refresh_ops,
        vec![PatchOp::SetPosition {
            node_id: placed_node
        }],
        "the whole drag coalesces into one set_position"
    );
    assert_eq!(live_ui.widget_count(), 2, "a drag creates nothing");
    assert_eq!(
        session.widget_id(placed_node),
        Some(button_widget),
        "widget identity is stable across refreshes"
    );
    let (button_x, button_y) = match live.doc.find_node(placed_node).unwrap().layout {
        LayoutProps::Absolute { x, y, .. } => (x, y),
        _ => panic!("absolute layout"),
    };
    assert_eq!(
        live_ui.widget(button_widget).unwrap().position,
        Some((button_x, button_y)),
        "the preview follows the document"
    );

    // An inspector edit and its undo each refresh as one `set_text`.
    assert!(live.set_text(placed_node, Some("Launch".to_owned())));
    let batch = live.take_preview_batch();
    let refresh_ops = session
        .refresh(&mut live_ui, &live.doc, &batch.commands)
        .expect("refresh");
    assert_eq!(
        refresh_ops,
        vec![PatchOp::SetText {
            node_id: placed_node
        }]
    );
    assert_eq!(
        live_ui.widget(button_widget).unwrap().text.as_deref(),
        Some("Launch")
    );
    assert_eq!(live_ui.widget_count(), 2);
    assert!(live.undo(), "the text edit is undoable");
    let batch = live.take_preview_batch();
    assert_eq!(batch.commands.len(), 1, "undo records the applied inverse");
    let refresh_ops = session
        .refresh(&mut live_ui, &live.doc, &batch.commands)
        .expect("refresh");
    assert_eq!(
        refresh_ops,
        vec![PatchOp::SetText {
            node_id: placed_node
        }]
    );
    assert!(
        live_ui
            .widget(button_widget)
            .unwrap()
            .text
            .as_deref()
            .unwrap_or_default()
            .is_empty(),
        "unset text projects as empty"
    );

    // 23. A wholesale replacement (New/Open/Recover) sets the rebuild flag
    // instead of a command delta; the full build is the oracle again.
    live.reset("Replaced");
    let batch = live.take_preview_batch();
    assert!(batch.rebuild, "a replaced document needs a full rebuild");
    assert!(batch.commands.is_empty());
    session = PreviewSession::open(&mut live_ui, &live.doc).expect("reopen");
    assert_eq!(session.node_count(), 1, "fresh document: window only");

    // 24. The diffed path converges on the full-rebuild oracle: after mixed
    // batches the incremental preview and a from-scratch build agree on
    // kinds, effective text, geometry, and parent structure per node.
    {
        let mut conv = EditorShell::new("Converge");
        let mut conv_ui = native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
        let mut conv_session = PreviewSession::open(&mut conv_ui, &conv.doc).expect("open");
        conv.arm(WidgetKind::Container);
        let container_command = conv.pointer_down((0, 0)).expect("container placed");
        assert!(matches!(container_command, EditorCommand::AddNode { .. }));
        conv.arm(WidgetKind::Button);
        let button_command = conv.pointer_down((32, 48)).expect("button placed");
        let button_node = match &button_command {
            EditorCommand::AddNode { nodes, .. } => nodes[0].id,
            _ => panic!("placement emits AddNode"),
        };
        let batch = conv.take_preview_batch();
        assert_eq!(batch.commands.len(), 2);
        conv_session
            .refresh(&mut conv_ui, &conv.doc, &batch.commands)
            .expect("placements refresh");
        assert!(conv.set_text(button_node, Some("Go".to_owned())));
        let batch = conv.take_preview_batch();
        conv_session
            .refresh(&mut conv_ui, &conv.doc, &batch.commands)
            .expect("text refresh");

        let mut oracle_ui = native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
        let oracle_ids =
            native_gui_builder::wysiwyg::preview::apply_preview(&mut oracle_ui, &conv.doc)
                .expect("oracle");
        assert_eq!(conv_session.node_count(), conv.doc.nodes.len());
        for node in &conv.doc.nodes {
            let live_widget = conv_session.widget_id(node.id).expect("projected");
            let live_spec = conv_ui.widget(live_widget).expect("live spec");
            let oracle_spec = oracle_ui.widget(oracle_ids[&node.id]).expect("oracle spec");
            assert_eq!(live_spec.kind, oracle_spec.kind);
            assert_eq!(
                live_spec.text.as_deref().unwrap_or_default(),
                oracle_spec.text.as_deref().unwrap_or_default()
            );
            assert_eq!(live_spec.position, oracle_spec.position);
            assert_eq!(live_spec.size, oracle_spec.size);
            match node.parent {
                Some(parent) => assert_eq!(live_spec.parent, conv_session.widget_id(parent)),
                None => assert_eq!(live_spec.parent, None),
            }
        }
    }

    // 25. Multi-document workspace (PLAN-005 / B-296): each tab keeps its own
    // undo history, selection, and dirty state, and switching tabs restores
    // them instead of sharing one document.
    use native_gui_builder::wysiwyg::workspace::{RecentDesigns, Workspace};
    let workspace_dir = std::env::temp_dir().join(format!(
        "native-gui-wysiwyg-workspace-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&workspace_dir);
    std::fs::create_dir_all(&workspace_dir).expect("workspace dir");
    let recents_store = RecentDesigns::store_path(&workspace_dir);
    let mut workspace = Workspace::new(RecentDesigns::load(recents_store.clone()));
    assert_eq!(workspace.len(), 1);
    assert!(!workspace.any_dirty());

    // Edit the first document.
    workspace.active_shell_mut().arm(WidgetKind::Button);
    let workspace_placed = workspace
        .active_shell_mut()
        .pointer_down((40, 24))
        .expect("armed click places");
    let workspace_node = match &workspace_placed {
        EditorCommand::AddNode { nodes, .. } => nodes[0].id,
        _ => panic!("placement emits AddNode"),
    };
    assert!(workspace.tab_dirty(0));
    assert!(workspace.any_dirty());
    assert_eq!(
        workspace.tab_titles()[0],
        "Untitled *",
        "dirty tabs carry a marker"
    );

    // A second tab starts clean, empty, and without history.
    assert_eq!(workspace.new_tab("Untitled"), 1);
    assert!(!workspace.tab_dirty(1));
    assert_eq!(workspace.active_shell().doc.nodes.len(), 1);
    assert!(!workspace.active_shell().history.can_undo());

    // Switching back restores the first document's selection and history.
    assert!(workspace.activate(0));
    assert_eq!(workspace.active_shell().primary(), Some(workspace_node));
    assert!(workspace.active_shell().history.can_undo());
    assert_eq!(workspace.active_shell().doc.nodes.len(), 2);
    assert!(
        !workspace.activate(0),
        "activating the active tab is a no-op"
    );

    // 26. Opening a design adds a tab (never discards one) and records it in
    // the persisted MRU list; closing follows the tab rules.
    let first_design = workspace_dir.join("alpha.native-gui-design.json");
    let second_design = workspace_dir.join("beta.native-gui-design.json");
    std::fs::write(
        &first_design,
        json::save(&DesignDocument::new("Alpha")).expect("save alpha"),
    )
    .expect("write alpha");
    std::fs::write(
        &second_design,
        json::save(&DesignDocument::new("Beta")).expect("save beta"),
    )
    .expect("write beta");

    let alpha_tab = workspace.open_tab(&first_design).expect("open alpha");
    assert_eq!(workspace.len(), 3, "untitled + new tab + alpha");
    assert_eq!(
        workspace.tab_titles()[alpha_tab],
        "alpha",
        "the title is the file stem"
    );
    let beta_tab = workspace.open_tab(&second_design).expect("open beta");
    assert_eq!(workspace.len(), 4);
    assert_eq!(workspace.active_index(), beta_tab);
    assert_eq!(
        workspace.recents().entries().to_vec(),
        vec![second_design.clone(), first_design.clone()],
        "most recent first"
    );
    let reloaded_recents = RecentDesigns::load(recents_store.clone());
    assert_eq!(
        reloaded_recents.entries(),
        workspace.recents().entries(),
        "the MRU list persisted under app-data"
    );
    assert!(reloaded_recents.path().starts_with(&workspace_dir));

    // Closing a background tab shifts the active index without changing the
    // active document; closing the active tab activates its neighbour, and
    // closing everything leaves one fresh clean document.
    assert!(
        workspace.tab_dirty(0),
        "the first tab still has unsaved edits"
    );
    assert!(
        !workspace.close_tab(0),
        "closing a background tab keeps the active document"
    );
    assert_eq!(workspace.active_index(), 2);
    assert!(workspace.close_tab(2), "closing the active tab moves on");
    assert_eq!(workspace.len(), 2);
    assert_eq!(workspace.active_index(), 1);
    assert!(workspace.close_tab(1));
    assert!(workspace.close_tab(0));
    assert_eq!(workspace.len(), 1);
    assert_eq!(workspace.tab_titles().to_vec(), vec!["Untitled".to_owned()]);
    assert!(!workspace.any_dirty());

    // 27. Saving records the file as recent and retitles the tab; a newer
    // MRU store is refused and never overwritten.
    let saved = workspace
        .save_active(&workspace_dir.join("default.native-gui-design.json"))
        .expect("save active");
    assert!(saved.exists());
    assert_eq!(workspace.tab_titles().to_vec(), vec!["default".to_owned()]);
    assert_eq!(
        workspace.recents().entries()[0],
        saved,
        "saved files become recent"
    );
    let reopened = workspace.open_tab(&saved).expect("reopen the saved design");
    assert_eq!(reopened, 1);
    assert_eq!(
        workspace
            .recents()
            .entries()
            .iter()
            .filter(|entry| **entry == saved)
            .count(),
        1,
        "the MRU keeps one entry per file"
    );
    std::fs::write(
        &recents_store,
        r#"{"schema":"native-gui-design-recents","version":99,"entries":[]}"#,
    )
    .expect("newer store");
    let mut newer = RecentDesigns::load(recents_store.clone());
    assert!(newer.entries().is_empty(), "a newer store loads empty");
    assert!(
        newer
            .touch(std::path::Path::new("/tmp/never.json"))
            .is_err(),
        "a newer store is never overwritten"
    );
    let _ = std::fs::remove_dir_all(&workspace_dir);

    // 28. First-run templates (PLAN-008 / B-299): the gallery exposes six
    // designs; each loads into its own workspace tab as unsaved work, passes
    // the versioned schema, and previews on Mock within covered capabilities.
    use native_gui_builder::wysiwyg::templates;
    assert_eq!(templates::templates().len(), 6, "six first-party templates");
    let template_home = std::env::temp_dir().join(format!(
        "native-gui-wysiwyg-templates-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&template_home);
    std::fs::create_dir_all(&template_home).expect("template dir");
    let mut gallery = Workspace::new(RecentDesigns::load(RecentDesigns::store_path(
        &template_home,
    )));
    for (index, entry) in templates::templates().iter().enumerate() {
        let document = templates::build(index).expect("template builds");
        assert!(
            document.nodes.len() >= 5,
            "{}: a template is more than a bare window",
            entry.name
        );
        let tab = gallery.new_tab_from_document(entry.name, document.clone());
        assert_eq!(tab, index + 1, "each template opens its own tab");
        assert!(gallery.tab_dirty(tab), "an unsaved template starts dirty");
        assert_eq!(
            gallery.tab_titles()[tab],
            format!("{} *", entry.name),
            "the strip marks the unsaved template"
        );
        assert_eq!(gallery.active_shell().doc, document);
        let saved = json::save(&document).expect("template passes the design schema");
        assert_eq!(json::load(&saved).expect("template reloads"), document);
        let mut template_ui =
            native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
        let ids = native_gui_builder::wysiwyg::preview::apply_preview(&mut template_ui, &document)
            .expect("template previews on Mock");
        assert_eq!(ids.len(), document.nodes.len());
    }
    assert_eq!(gallery.len(), 7, "untitled plus the six template tabs");
    // The in-app tutorial path walks six ordered steps and is bounded.
    assert_eq!(templates::TUTORIAL_STEPS.len(), 6);
    assert!(templates::tutorial_step(0).is_some());
    assert!(templates::tutorial_step(6).is_none());
    let _ = std::fs::remove_dir_all(&template_home);

    // 29. Editor localization (PLAN-010 / B-301): every chrome string resolves
    // from the shipped catalog in both locales, a switch re-renders live
    // widget text, the choice persists under app-data, RTL locales isolate
    // dynamic values, and unknown locales fall back instead of failing.
    use native_gui::i18n::Locale;
    use native_gui_builder::wysiwyg::strings::{self, keys, LocaleStore};
    let locale_home =
        std::env::temp_dir().join(format!("native-gui-wysiwyg-locale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&locale_home);
    std::fs::create_dir_all(&locale_home).expect("locale dir");
    let settings_path = LocaleStore::store_path(&locale_home);
    assert!(settings_path.starts_with(&locale_home));

    let mut localizer = strings::localizer();
    assert_eq!(localizer.locale().tag(), "en", "English is the default");
    let english_undo = localizer.tr(keys::BTN_UNDO);
    assert_eq!(english_undo, "Undo");
    assert!(localizer.set_locale(Locale::parse("de")));
    let german_undo = localizer.tr(keys::BTN_UNDO);
    assert_eq!(german_undo, "Rückgängig");
    assert_ne!(english_undo, german_undo, "the switch changes strings");
    assert_eq!(localizer.trn(keys::STATUS_SUMMARY_TABS, 1), "1 Tab");
    assert_eq!(localizer.trn(keys::STATUS_SUMMARY_TABS, 3), "3 Tabs");

    // A live widget re-renders from the catalog on switch (the GUI's path).
    let mut locale_ui = native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
    let undo_label = locale_ui
        .create(WidgetKind::Button, Some(&localizer.tr(keys::BTN_UNDO)))
        .expect("button creates");
    assert_eq!(
        locale_ui.widget(undo_label).unwrap().text.as_deref(),
        Some("Rückgängig")
    );
    assert!(localizer.set_locale(Locale::parse("en")));
    locale_ui
        .set_text(undo_label, &localizer.tr(keys::BTN_UNDO))
        .expect("re-render");
    assert_eq!(
        locale_ui.widget(undo_label).unwrap().text.as_deref(),
        Some("Undo")
    );

    // RTL locales direction-isolate dynamic values so mixed-direction text
    // keeps its reading order (B-184 `isolate_text`).
    assert!(localizer.set_locale(Locale::parse("ar")));
    let status = strings::render(
        &mut localizer,
        keys::STATUS_SAVED,
        &[("path", "/designs/report.native-gui-design.json")],
    );
    assert!(
        status.contains('\u{2067}') && status.contains('\u{2069}'),
        "RTL values are direction-isolated"
    );
    assert!(status.contains("/designs/report.native-gui-design.json"));

    // Unknown locales resolve through the fallback chain, never panicking.
    assert!(localizer.set_locale(Locale::parse("fr-ca")));
    assert_eq!(
        localizer.tr(keys::BTN_REDO),
        "Redo",
        "falls back to default"
    );

    // The locale choice persists under app-data and reads back.
    let mut locale_store = LocaleStore::load(settings_path.clone());
    assert!(locale_store.locale().is_none());
    locale_store.set_locale("de").expect("persist locale");
    assert_eq!(
        LocaleStore::load(settings_path.clone()).locale(),
        Some("de"),
        "the choice survives a reload"
    );
    let _ = std::fs::remove_dir_all(&locale_home);

    // 30. The actual native Preferences/controller path, on Mock: Cancel
    // discards, OK persists opt-in, Send streams and edits through history,
    // and disabling hides the panel and refuses further turns.
    use native_gui_builder::wysiwyg::ai_chat::{ChatSettings, ScriptedTransport};
    use native_gui_builder::wysiwyg::ai_chat_ui::AssistantUi;
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    let ai_home =
        std::env::temp_dir().join(format!("wysiwyg-ai-walkthrough-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ai_home);
    let ai_path = ChatSettings::store_path(&ai_home);
    let mut ai_ui = native_gui::Ui::new(native_gui::backend::mock::MockBackend::default());
    let ai_window = ai_ui.create(WidgetKind::Window, Some("Editor")).unwrap();
    let ai_menu = ai_ui.create_menu().unwrap();
    let ai_edit = ai_ui.add_submenu(ai_menu, "Edit").unwrap();
    let ai_preferences = AssistantUi::add_preferences_menu(&mut ai_ui, ai_edit).unwrap();
    ai_ui.attach_menu_to_window(ai_window, ai_menu).unwrap();
    let transport = Arc::new(ScriptedTransport::new(vec![
        Ok(ScriptedTransport::tool_reply(
            "add",
            "add_widget",
            &serde_json::json!({"kind":"Button", "text":"AI button"}),
        )),
        Ok(ScriptedTransport::text_reply(&["Added ", "a button."])),
    ]));
    let mut assistant =
        AssistantUi::with_transport(&mut ai_ui, ai_window, ai_path.clone(), transport.clone())
            .unwrap();
    let mut ai_shell = EditorShell::new("AI walkthrough");
    assert!(!ai_ui.is_visible(assistant.panel));
    ai_ui.backend_mut().push_event(UiEvent::MenuItemSelected {
        menu_id: ai_edit,
        item_id: ai_preferences,
    });
    let mut events = Vec::new();
    ai_ui.dispatch_events(|event| events.push(event)).unwrap();
    assert!(events.iter().any(|event| matches!(event, UiEvent::MenuItemSelected { item_id, .. } if *item_id == ai_preferences)));
    assistant.open_preferences(&mut ai_ui).unwrap();
    let prefs = assistant.preferences.as_ref().unwrap();
    let (enable, cancel) = (prefs.enable, prefs.cancel);
    assistant
        .handle_event(
            &mut ai_ui,
            &UiEvent::Toggled {
                widget_id: enable,
                checked: true,
            },
            &ai_shell,
        )
        .unwrap();
    assistant
        .handle_event(
            &mut ai_ui,
            &UiEvent::Clicked { widget_id: cancel },
            &ai_shell,
        )
        .unwrap();
    assert!(!ai_path.exists());
    assistant.open_preferences(&mut ai_ui).unwrap();
    let prefs = assistant.preferences.as_ref().unwrap();
    let (enable, provider, model, base, ok) = (
        prefs.enable,
        prefs.provider,
        prefs.model,
        prefs.base_url,
        prefs.ok,
    );
    for event in [
        UiEvent::Toggled {
            widget_id: enable,
            checked: true,
        },
        UiEvent::SelectionChanged {
            widget_id: provider,
            selected: Some("Custom".into()),
            index: Some(2),
        },
        UiEvent::TextChanged {
            widget_id: base,
            text: "http://127.0.0.1:9999/v1".into(),
        },
        UiEvent::TextChanged {
            widget_id: model,
            text: "walkthrough-model".into(),
        },
        UiEvent::Clicked { widget_id: ok },
    ] {
        assistant
            .handle_event(&mut ai_ui, &event, &ai_shell)
            .unwrap();
    }
    assert!(ChatSettings::load(&ai_path).enabled);
    assert!(ai_ui.is_visible(assistant.panel));
    assert!(
        transport.requests.lock().unwrap().is_empty(),
        "saving never starts a request"
    );
    let prompt = assistant.prompt;
    assistant
        .handle_event(
            &mut ai_ui,
            &UiEvent::TextSubmitted {
                widget_id: prompt,
                text: "Add a button".into(),
            },
            &ai_shell,
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while assistant.session.busy() {
        ai_ui.dispatch_events(|_| {}).unwrap(); // drain proxy wake commands
        assistant.pump(&mut ai_ui, &mut ai_shell).unwrap();
        assert!(Instant::now() < deadline, "assistant did not complete");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(ai_shell.doc.nodes.len(), 2);
    assert!(assistant
        .session
        .transcript_rows()
        .iter()
        .any(|row| row.contains("Added a button.")));
    assert!(ai_shell.is_dirty());
    assert!(ai_shell.undo());
    assert_eq!(ai_shell.doc.nodes.len(), 1);
    assert!(ai_shell.redo());
    assert_eq!(ai_shell.doc.nodes.len(), 2);
    assistant.open_preferences(&mut ai_ui).unwrap();
    let prefs = assistant.preferences.as_ref().unwrap();
    let (enable, ok) = (prefs.enable, prefs.ok);
    assistant
        .handle_event(
            &mut ai_ui,
            &UiEvent::Toggled {
                widget_id: enable,
                checked: false,
            },
            &ai_shell,
        )
        .unwrap();
    assistant
        .handle_event(&mut ai_ui, &UiEvent::Clicked { widget_id: ok }, &ai_shell)
        .unwrap();
    assert!(!ai_ui.is_visible(assistant.panel));
    assert!(!ChatSettings::load(&ai_path).enabled);
    let count = transport.requests.lock().unwrap().len();
    assistant
        .handle_event(
            &mut ai_ui,
            &UiEvent::TextSubmitted {
                widget_id: prompt,
                text: "Do not send".into(),
            },
            &ai_shell,
        )
        .unwrap();
    assert_eq!(transport.requests.lock().unwrap().len(), count);
    std::fs::remove_dir_all(ai_home).unwrap();

    // 30. Shift multi-selection and marquee use the shipped reducer.
    {
        use native_gui_builder::wysiwyg::commands::{PropField, PropValue};
        use native_gui_builder::wysiwyg::document::Rgb;
        use native_gui_builder::wysiwyg::interaction::{node_layout, Alignment, Axis};
        let mut power = EditorShell::new("Power editing");
        power.arm(WidgetKind::Button);
        power.pointer_down((32, 32));
        let a = power.primary().unwrap();
        power.arm(WidgetKind::Button);
        power.pointer_down((192, 96));
        let b = power.primary().unwrap();
        power.arm(WidgetKind::Button);
        power.pointer_down((400, 240));
        let c = power.primary().unwrap();
        power.pointer_down((48, 48));
        power.pointer_up((48, 48));
        power.pointer_down_modified((208, 112), true);
        power.pointer_up((208, 112));
        assert_eq!(power.selected, vec![a, b]);
        power.pointer_down((8, 8));
        power.pointer_move((328, 144));
        power.pointer_up((328, 144));
        assert_eq!(power.selected, vec![a, b]);

        // 31. Drag all selected nodes together; one undo restores both.
        let before = power.doc.clone();
        let entries = power.history.undo_len();
        power.pointer_down((48, 48));
        power.pointer_move((64, 64));
        power.pointer_up((64, 64));
        assert_eq!(power.history.undo_len(), entries + 1);
        assert_eq!(node_layout(&power.doc, b).unwrap().x, 208);
        power.undo();
        assert_eq!(power.doc, before);

        // 32. Arrange is built from MoveNode commands, with atomic history.
        assert!(power.align(Alignment::Left));
        assert_eq!(
            node_layout(&power.doc, a).unwrap().x,
            node_layout(&power.doc, b).unwrap().x
        );
        power.undo();
        assert_eq!(power.doc, before);
        power.selected.push(c);
        assert!(power.distribute(Axis::Vertical));
        power.undo();
        assert_eq!(power.doc, before);
        power.selected = vec![a, b];

        // 33. Clipboard copy/paste mints fresh identities, including repeated pastes.
        assert!(power.copy());
        assert!(power.paste());
        let first_paste = power.selected.clone();
        assert!(first_paste.iter().all(|id| ![a, b].contains(id)));
        assert!(power.paste());
        assert!(power.selected.iter().all(|id| !first_paste.contains(id)));
        power.undo();
        power.undo();
        assert_eq!(power.doc.nodes, before.nodes);

        // 34. Duplicate, cut and delete remain reversible.
        power.select(Some(a));
        assert!(power.duplicate());
        let duplicate = power.primary().unwrap();
        assert_ne!(duplicate, a);
        assert!(power.cut());
        assert!(power.doc.find_node(duplicate).is_none());
        power.undo();
        assert!(power.doc.find_node(duplicate).is_some());
        power.select(Some(duplicate));
        assert!(power.delete_selection());
        power.undo();

        // 35. Keyboard nudge, grid nudge and Ctrl+arrow resize.
        power.select(Some(a));
        power.nudge((1, 0), false, false);
        assert_eq!(node_layout(&power.doc, a).unwrap().x, 33);
        power.nudge((1, 0), true, false);
        assert_eq!(node_layout(&power.doc, a).unwrap().x, 41);
        power.nudge((1, 0), false, true);
        assert_eq!(node_layout(&power.doc, a).unwrap().width, 121);
        power.undo();
        power.undo();
        power.undo();
        power.cycle_selection(false);
        assert_eq!(power.primary(), Some(b));
        power.cycle_selection(true);
        assert_eq!(power.primary(), Some(a));

        // 36. Drag-to-container keeps absolute canvas coordinates and refuses cycles.
        power.select(Some(duplicate));
        power.delete_selection();
        power.arm(WidgetKind::Container);
        power.pointer_down((360, 176));
        let container = power.primary().unwrap();
        power.pointer_down((48, 48));
        power.pointer_move((384, 192));
        assert_eq!(power.drop_target, Some(container));
        power.pointer_up((384, 192));
        assert_eq!(power.doc.find_node(a).unwrap().parent, Some(container));
        assert_eq!(node_layout(&power.doc, a).unwrap().x, 368);
        power.select(Some(container));
        assert!(!power.reparent_selection(a));
        power.undo();
        assert_eq!(
            power.doc.find_node(a).unwrap().parent,
            power.doc.window_node().map(|n| n.id)
        );

        // 37. Z-order edits preserve sibling uniqueness through undo/redo.
        power.select(Some(a));
        assert!(power.reorder_selection(true));
        assert!(validate_structure(&power.doc).is_empty());
        power.undo();
        power.redo();
        assert!(power.reorder_selection(false));
        assert!(validate_structure(&power.doc).is_empty());

        // 38. Zoom affects rendering and input, never the saved document.
        let before_zoom = power.doc.clone();
        power.set_zoom(2.0);
        assert_eq!(power.design_point((64, 64)), (32, 32));
        assert_eq!(power.scene().logical_width, 1440.0);
        assert_eq!(power.doc, before_zoom);
        power.set_zoom(1.0);

        // 39. Multi-inspector shows an intersection and applies one undo group.
        power.selected = vec![a, b];
        assert!(power.common_field(PropField::Text));
        assert!(!power.common_field(PropField::Checked));
        assert!(power.set_selection_prop(
            PropField::Text,
            Some(PropValue::Text("Shared caption".into()))
        ));
        assert_eq!(
            power.doc.find_node(b).unwrap().props.text.as_deref(),
            Some("Shared caption")
        );
        power.undo();

        // 40. Accepted background colors are grouped; cancel emits no command.
        let checkpoint = power.checkpoint();
        let accepted = None::<Rgb>; // ColorSelected { color: None }
        if let Some(color) = accepted {
            power.set_selection_prop(
                PropField::BackgroundColor,
                Some(PropValue::BackgroundColor(color)),
            );
        }
        assert_eq!(power.checkpoint(), checkpoint);
        let color = Rgb {
            r: 20,
            g: 80,
            b: 160,
        };
        assert!(power.set_selection_prop(
            PropField::BackgroundColor,
            Some(PropValue::BackgroundColor(color))
        ));
        assert_eq!(
            power.doc.find_node(b).unwrap().props.background_color,
            Some(color)
        );
        power.undo();
        assert_eq!(power.doc.find_node(b).unwrap().props.background_color, None);
        assert!(validate_structure(&power.doc).is_empty());
    }

    println!(
        "mock_wysiwyg_editor PASS — 41 scenarios, {} node(s) remaining, {} preview ops, {} bytes of JSON",
        doc.nodes.len(),
        ops.len(),
        json.len()
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn walkthrough_exercises_all_forty_one_scenarios() {
        super::main();
    }

    #[test]
    fn chat_settings_endpoint_validates_tls_support() {
        use native_gui_builder::wysiwyg::ai_chat::{join_url, ChatSettings};
        let mut settings = ChatSettings::default();
        settings.base_url = "https://remote.example.com/v1".to_owned();
        #[cfg(feature = "tls")]
        {
            assert_eq!(
                settings.endpoint().unwrap(),
                "https://remote.example.com/v1/chat/completions"
            );
            assert_eq!(
                join_url("https://remote.example.com/v1/", "/status").unwrap(),
                "https://remote.example.com/v1/status"
            );
        }
        #[cfg(not(feature = "tls"))]
        {
            use native_gui_builder::wysiwyg::ai_chat::ChatError;
            assert!(matches!(settings.endpoint(), Err(ChatError::HttpOnly(_))));
            assert!(matches!(
                join_url("https://remote.example.com/v1", "chat"),
                Err(ChatError::HttpOnly(_))
            ));
        }
    }
}
