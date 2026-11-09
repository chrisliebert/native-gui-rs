//! Integration tests verifying the public library contract of `native_gui_builder`.

use native_gui::backend::mock::MockBackend;
use native_gui::Ui;
use native_gui_builder::*;

#[test]
fn test_editor_shell_lifecycle_and_placement() {
    let mut shell = EditorShell::new("Test App");

    assert!(!shell.is_dirty(), "Fresh shell must not be dirty");
    assert!(shell.primary().is_none(), "No selection initially");
    assert_eq!(
        shell.doc.nodes.len(),
        1,
        "Root document has one node (Window)"
    );

    let root_node = shell
        .doc
        .window_node()
        .expect("Root window node must exist");
    assert_eq!(root_node.kind, WidgetKind::Window);

    // Arm a button widget and place it on canvas
    shell.arm(WidgetKind::Button);
    assert_eq!(shell.armed, Some(WidgetKind::Button));

    let cmd = shell.pointer_down((100, 100));
    assert!(
        cmd.is_some(),
        "Pointer down while armed emits placement command"
    );
    assert_eq!(
        shell.doc.nodes.len(),
        2,
        "Document now contains window and placed button"
    );
    assert!(shell.is_dirty(), "Document is dirty after edit");
    assert!(shell.primary().is_some(), "Newly placed node is selected");

    let button_id = shell.primary().unwrap();
    let button_node = shell
        .doc
        .find_node(button_id)
        .expect("Placed node exists in doc");
    assert_eq!(button_node.kind, WidgetKind::Button);

    // Verify undo restores original state
    assert!(shell.undo(), "Undo must succeed");
    assert_eq!(
        shell.doc.nodes.len(),
        1,
        "Document reverts to 1 node on undo"
    );

    // Verify redo restores the button
    assert!(shell.redo(), "Redo must succeed");
    assert_eq!(
        shell.doc.nodes.len(),
        2,
        "Document restores 2 nodes on redo"
    );
}

#[test]
fn test_template_catalog_soundness() {
    let all_templates = templates::templates();
    assert!(
        !all_templates.is_empty(),
        "Template catalog must contain shipped templates"
    );

    for (index, tmpl) in all_templates.iter().enumerate() {
        assert!(
            !tmpl.name.is_empty(),
            "Template {index} must have a non-empty name"
        );
        assert!(
            !tmpl.description.is_empty(),
            "Template {index} must have a non-empty description"
        );

        let doc = templates::build(index).expect("Template must build a valid document");
        assert!(
            !doc.nodes.is_empty(),
            "Template {index} document must have nodes"
        );
        assert!(
            doc.window_node().is_some(),
            "Template {index} must have a window root"
        );

        let errors = validate_structure(&doc);
        assert!(
            errors.is_empty(),
            "Template '{}' must have 0 validation errors, got: {:?}",
            tmpl.name,
            errors
        );
    }
}

#[test]
fn test_mock_preview_projection_and_patching() {
    let mut ui = Ui::new(MockBackend::default());
    let mut shell = EditorShell::new("Preview Test");

    // Place a label into the document
    shell.arm(WidgetKind::Label);
    shell.pointer_down((50, 50));

    // Open live preview session on Mock backend
    let mut session = PreviewSession::open(&mut ui, &shell.doc)
        .expect("PreviewSession::open must succeed on Mock");

    assert_eq!(
        session.node_count(),
        2,
        "Preview session mirrors document node count"
    );

    let window_widget = session.window_widget(&shell.doc);
    assert!(
        window_widget.is_some(),
        "Window widget ID must be resolvable"
    );

    // Modify a property and refresh preview session
    let label_id = shell.primary().expect("Placed label is selected");
    shell.set_text(label_id, Some("Updated Text".to_owned()));

    let batch = shell.take_preview_batch();
    assert!(!batch.is_empty(), "Property edit creates batch commands");

    session
        .refresh(&mut ui, &shell.doc, &batch.commands)
        .expect("PreviewSession::refresh must succeed");
}

#[test]
fn test_localized_strings_resolution() {
    let mut localizer = strings::localizer();

    // Verify basic translation lookup
    let nodes_single = localizer.trn(keys::STATUS_SUMMARY_NODES, 1);
    assert_eq!(nodes_single, "1 node");

    let nodes_plural = localizer.trn(keys::STATUS_SUMMARY_NODES, 5);
    assert_eq!(nodes_plural, "5 nodes");

    // Verify placeholder substitution rendering
    let rendered = strings::render(
        &mut localizer,
        keys::STATUS_SAVED,
        &[("path", "/designs/report.native-gui-design.json")],
    );
    assert!(
        rendered.contains("report.native-gui-design.json"),
        "Rendered string must contain substituted path"
    );
}
