use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{
    AccessibleRole, FileChooserMode, GuiError, ImageFit, Theme, ThemeCapabilities, ThemeMode,
    ThemeOverride, Ui, UiEvent, WidgetId, WidgetKind,
};

#[test]
fn functional_builds_widget_tree() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("App")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let input = ui.create(WidgetKind::TextArea, Some("name\nmore")).unwrap();
    let checkbox = ui.create(WidgetKind::Checkbox, Some("I agree")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, input).unwrap();
    ui.attach(container, checkbox).unwrap();
    ui.set_checked(checkbox, true).unwrap();
    ui.show(window).unwrap();

    assert_eq!(ui.widget_count(), 4);
    assert_eq!(ui.widget(input).unwrap().parent, Some(container));
    assert_eq!(ui.widget(checkbox).unwrap().parent, Some(container));
    assert_eq!(ui.backend().shown, vec![window]);
}

#[test]
fn functional_invalid_widget_errors() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let err = ui.show(WidgetId(1234)).expect_err("show should fail");
    assert_eq!(err, GuiError::WidgetNotFound(1234));
}

#[test]
fn functional_accessible_metadata_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("A11y")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Save")).unwrap();
    ui.attach(window, button).unwrap();
    ui.show(window).unwrap();

    assert_eq!(
        ui.accessibility(button).map(|spec| spec.role),
        Some(AccessibleRole::Button)
    );

    ui.set_accessible_name(button, "Save document").unwrap();
    ui.set_accessible_description(button, "Writes changes to disk")
        .unwrap();

    let spec = ui.widget(button).unwrap();
    assert_eq!(spec.accessibility.name.as_deref(), Some("Save document"));
    assert_eq!(
        spec.accessibility.description.as_deref(),
        Some("Writes changes to disk")
    );

    let mock_spec = ui.backend().created.get(&button).unwrap();
    assert_eq!(
        mock_spec.accessibility.name.as_deref(),
        Some("Save document")
    );

    let err = ui
        .set_accessible_name(WidgetId(4242), "missing")
        .unwrap_err();
    assert_eq!(err, GuiError::WidgetNotFound(4242));
}

#[test]
fn functional_focus_traversal_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Form")).unwrap();
    let input = ui.create(WidgetKind::TextInput, None).unwrap();
    let check = ui.create(WidgetKind::Checkbox, Some("Agree")).unwrap();
    let submit = ui.create(WidgetKind::Button, Some("Submit")).unwrap();
    ui.attach(window, input).unwrap();
    ui.attach(window, check).unwrap();
    ui.attach(window, submit).unwrap();

    assert_eq!(ui.focus_next().unwrap(), Some(input));
    assert_eq!(ui.focus_next().unwrap(), Some(check));
    assert_eq!(ui.focus_next().unwrap(), Some(submit));
    assert_eq!(ui.focus_next().unwrap(), Some(input), "tab order wraps");

    // Disabling the checkbox removes it from the traversal.
    ui.set_enabled(check, false).unwrap();
    ui.focus(input).unwrap();
    assert_eq!(ui.focus_next().unwrap(), Some(submit));

    // Focus changes surface as events and keep the Ui record in sync.
    let mut focused = Vec::new();
    ui.dispatch_events(|event| {
        if let UiEvent::FocusChanged {
            widget_id,
            focused: f,
        } = event
        {
            focused.push((widget_id, f));
        }
    })
    .unwrap();
    assert!(
        focused.iter().any(|(id, f)| *id == submit && *f),
        "submit gained focus: {focused:?}"
    );
    assert_eq!(ui.focused(), Some(submit));
}

#[test]
fn functional_theme_tokens_round_trip_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Themed")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Go")).unwrap();
    ui.attach(window, button).unwrap();

    assert_eq!(ui.theme_mode(), ThemeMode::Light);
    ui.set_theme_mode(ThemeMode::Dark).unwrap();
    assert_eq!(ui.theme_mode(), ThemeMode::Dark);
    assert_eq!(
        ui.theme().colors.background,
        Theme::dark().colors.background
    );

    let error_color = ui.theme().colors.error;
    ui.set_theme_override(button, ThemeOverride::Foreground(error_color))
        .unwrap();
    assert_eq!(ui.theme_overrides(button).len(), 1);
    ui.clear_theme_overrides(button).unwrap();
    assert!(ui.theme_overrides(button).is_empty());
}

/// B-230 semantics: a theme switch replaces the resolved tokens but keeps the
/// per-widget overrides registered, so the native backends can re-apply them
/// on top of the new theme (the Win32 runtime test asserts the visual half).
#[test]
fn functional_theme_switch_keeps_widget_overrides() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Themed")).unwrap();
    let panel = ui.create(WidgetKind::Label, Some("Panel")).unwrap();
    ui.attach(window, panel).unwrap();

    ui.set_theme_mode(ThemeMode::Dark).unwrap();
    ui.set_theme_override(
        panel,
        ThemeOverride::Background(Theme::dark().colors.surface),
    )
    .unwrap();
    ui.set_theme_override(panel, ThemeOverride::FontSize(18.0))
        .unwrap();

    // Switch back to light: the resolved theme changes, overrides stay.
    ui.set_theme_mode(ThemeMode::Light).unwrap();
    assert_eq!(ui.theme_mode(), ThemeMode::Light);
    assert_eq!(
        ui.theme_overrides(panel).to_vec(),
        vec![
            ThemeOverride::Background(Theme::dark().colors.surface),
            ThemeOverride::FontSize(18.0)
        ]
    );
    assert_eq!(
        ui.backend().theme.as_ref().map(|theme| theme.mode),
        Some(ThemeMode::Light)
    );
    assert_eq!(
        ui.backend().theme_overrides.get(&panel).map(Vec::len),
        Some(2)
    );
}

/// B-231: the Mock never reads the operating system. A fresh instance
/// advertises no detection; injection models a system transition
/// deterministically and queues the matching `UiEvent::ThemeChanged`.
#[test]
fn functional_mock_system_theme_detection_is_injectable() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    assert_eq!(ui.theme_capabilities(), ThemeCapabilities::none());
    assert_eq!(ui.system_theme_mode(), None);

    ui.backend_mut().inject_system_theme_mode(ThemeMode::Dark);
    assert_eq!(ui.theme_capabilities(), ThemeCapabilities::all());
    assert_eq!(ui.system_theme_mode(), Some(ThemeMode::Dark));
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::ThemeChanged {
            mode: ThemeMode::Dark
        })
    );
    assert_eq!(ui.poll_event().unwrap(), None);
}

#[test]
fn functional_all_tier_widgets_create_and_update() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("All tiers")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();

    let radio = ui
        .create(WidgetKind::RadioButton, Some("Option A"))
        .unwrap();
    let slider = ui.create(WidgetKind::Slider, None).unwrap();
    let spin = ui.create(WidgetKind::SpinBox, None).unwrap();
    let separator = ui.create(WidgetKind::Separator, None).unwrap();
    let group_box = ui.create(WidgetKind::GroupBox, Some("Group")).unwrap();
    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    let image = ui.create(WidgetKind::Image, None).unwrap();
    let date_picker = ui.create(WidgetKind::DatePicker, None).unwrap();
    let link = ui.create(WidgetKind::LinkLabel, Some("Docs")).unwrap();
    let list_view = ui.create(WidgetKind::ListView, None).unwrap();
    let tree_view = ui.create(WidgetKind::TreeView, Some("Root")).unwrap();
    let split_pane = ui.create(WidgetKind::SplitPane, None).unwrap();

    for widget in [
        radio,
        slider,
        spin,
        separator,
        group_box,
        tabs,
        image,
        date_picker,
        link,
        list_view,
        tree_view,
        split_pane,
    ] {
        ui.attach(root, widget).unwrap();
    }

    ui.set_checked(radio, true).unwrap();
    ui.set_range(slider, 0, 100).unwrap();
    ui.set_step(slider, 5).unwrap();
    ui.set_value(slider, 25).unwrap();
    ui.set_range(spin, 1, 10).unwrap();
    ui.set_step(spin, 1).unwrap();
    ui.set_value(spin, 4).unwrap();
    ui.set_selected_index(tabs, 0).unwrap();
    ui.set_image_source(image, "./assets/icon.png").unwrap();
    ui.set_date_value(date_picker, "2026-03-06").unwrap();
    ui.set_link_url(link, "https://example.com").unwrap();
    ui.set_data_list_items(list_view, &["One".to_owned(), "Two".to_owned()])
        .unwrap();

    ui.show(window).unwrap();
    assert_eq!(ui.widget_count(), 14);
}

#[test]
fn functional_all_widget_kinds_create_attach_show() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Matrix")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();

    let all_kinds = [
        WidgetKind::Window,
        WidgetKind::Container,
        WidgetKind::Label,
        WidgetKind::Button,
        WidgetKind::RadioButton,
        WidgetKind::Slider,
        WidgetKind::SpinBox,
        WidgetKind::Separator,
        WidgetKind::GroupBox,
        WidgetKind::Tabs,
        WidgetKind::Image,
        WidgetKind::DatePicker,
        WidgetKind::LinkLabel,
        WidgetKind::ListView,
        WidgetKind::TreeView,
        WidgetKind::SplitPane,
        WidgetKind::FileChooserDialog,
        WidgetKind::AlertDialog,
        WidgetKind::TextInput,
        WidgetKind::TextArea,
        WidgetKind::VulkanCanvas,
        WidgetKind::Checkbox,
        WidgetKind::ComboBox,
        WidgetKind::ProgressBar,
        WidgetKind::DataList,
        WidgetKind::DataGrid,
    ];

    for kind in all_kinds {
        let id = ui.create(kind, Some("matrix")).unwrap();
        assert_eq!(ui.widget(id).map(|spec| spec.kind), Some(kind));
        if kind != WidgetKind::Window {
            ui.attach(root, id).unwrap();
            assert_eq!(ui.widget(id).and_then(|spec| spec.parent), Some(root));
        }
    }

    ui.show(window).unwrap();
    assert_eq!(ui.backend().shown, vec![window]);
    // One `window`, one `root` container, plus every kind created in the loop.
    assert_eq!(ui.widget_count(), all_kinds.len() + 2);
}

#[test]
fn functional_widget_lifecycle_remove_hide_enable() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Lifecycle")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Press")).unwrap();
    ui.attach(window, container).unwrap();
    ui.attach(container, button).unwrap();
    ui.show(window).unwrap();

    // Hiding removes the widget from the shown set without deleting it.
    ui.hide(window).unwrap();
    assert!(ui.backend().shown.is_empty());
    assert_eq!(
        ui.widget(window).map(|spec| spec.kind),
        Some(WidgetKind::Window)
    );

    ui.show(window).unwrap();
    assert_eq!(ui.backend().shown, vec![window]);

    // set_enabled stores metadata on the shared spec.
    ui.set_enabled(button, false).unwrap();
    assert_eq!(ui.widget(button).and_then(|spec| spec.enabled), Some(false));
    ui.set_enabled(button, true).unwrap();
    assert_eq!(ui.widget(button).and_then(|spec| spec.enabled), Some(true));

    // Removing a leaf detaches it from the tree.
    ui.remove(button).unwrap();
    assert!(ui.widget(button).is_none());
    assert_eq!(ui.widget_count(), 2);

    // Removing a container cascades to its descendants.
    let label = ui.create(WidgetKind::Label, Some("L")).unwrap();
    ui.attach(container, label).unwrap();
    ui.remove(container).unwrap();
    assert!(ui.widget(container).is_none());
    assert!(ui.widget(label).is_none());
    assert_eq!(ui.widget_count(), 1);

    // Removing an unknown widget fails.
    let err = ui.remove(WidgetId(9999)).expect_err("remove should fail");
    assert_eq!(err, GuiError::WidgetNotFound(9999));

    // Hiding an unknown widget fails.
    let err = ui.hide(WidgetId(9999)).expect_err("hide should fail");
    assert_eq!(err, GuiError::WidgetNotFound(9999));
}

#[test]
fn functional_app_data_dir_is_temp_dir_on_mock() {
    let backend = MockBackend::default();
    let ui = Ui::new(backend);

    assert_eq!(ui.app_data_dir().unwrap(), std::env::temp_dir());
}

#[test]
fn functional_canvas_input_events_preserve_order() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Canvas")).unwrap();
    let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.attach(window, canvas).unwrap();

    ui.backend_mut().push_event(UiEvent::PointerDown {
        widget_id: canvas,
        x: 4.0,
        y: 8.0,
        button: 1,
    });
    ui.backend_mut().push_event(UiEvent::PointerMove {
        widget_id: canvas,
        x: 12.0,
        y: 16.0,
    });
    ui.backend_mut().push_event(UiEvent::KeyDown {
        widget_id: canvas,
        key: "Enter".to_owned(),
        ctrl: false,
        shift: true,
        alt: false,
    });
    ui.backend_mut().push_event(UiEvent::PointerUp {
        widget_id: canvas,
        x: 12.0,
        y: 16.0,
        button: 1,
    });

    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::PointerDown { .. })
    ));
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::PointerMove { .. })
    ));
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::KeyDown { .. })
    ));
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::PointerUp { .. })
    ));
}

/// Mock oracle for the CAP-002c keyboard contract (B-225): a typed stroke is
/// `KeyDown` -> committed `Char` -> `KeyUp`, and an IME composition reports
/// its preedit updates followed by one commit `Char` and the closing `None`.
/// Native lanes must reproduce this stream (Win32 runtime evidence lives in
/// `windows_win32.rs`; GTK/macOS are CI-lane pending).
#[test]
fn functional_keyboard_text_and_ime_events_preserve_contract() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Keyboard")).unwrap();
    let input = ui.create(WidgetKind::TextArea, Some("")).unwrap();
    ui.attach(window, input).unwrap();

    ui.backend_mut().push_event(UiEvent::KeyDown {
        widget_id: input,
        key: "U+0041".to_owned(),
        ctrl: false,
        shift: false,
        alt: false,
    });
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: input,
        text: "a".to_owned(),
    });
    ui.backend_mut().push_event(UiEvent::KeyUp {
        widget_id: input,
        key: "U+0041".to_owned(),
        ctrl: false,
        shift: false,
        alt: false,
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: Some("に".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: Some("にほ".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: input,
        text: "日本".to_owned(),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: None,
    });

    let mut seen = Vec::new();
    while let Some(event) = ui.poll_event().unwrap() {
        if matches!(
            event,
            UiEvent::KeyDown { .. }
                | UiEvent::KeyUp { .. }
                | UiEvent::Char { .. }
                | UiEvent::CompositionChanged { .. }
        ) {
            seen.push(event);
        }
    }

    assert_eq!(
        seen.len(),
        7,
        "every keyboard event surfaces once: {seen:?}"
    );
    assert!(
        matches!(seen[0], UiEvent::KeyDown { .. }),
        "KeyDown opens the stroke: {seen:?}"
    );
    assert!(
        matches!(&seen[1], UiEvent::Char { text, .. } if text == "a"),
        "the committed Char follows KeyDown: {seen:?}"
    );
    assert!(
        matches!(seen[2], UiEvent::KeyUp { .. }),
        "KeyUp closes the stroke: {seen:?}"
    );
    assert!(
        matches!(&seen[3], UiEvent::CompositionChanged { text: Some(preedit), .. } if preedit == "に"),
        "the first preedit update: {seen:?}"
    );
    assert!(
        matches!(&seen[4], UiEvent::CompositionChanged { text: Some(preedit), .. } if preedit == "にほ"),
        "the second preedit update: {seen:?}"
    );
    assert!(
        matches!(&seen[5], UiEvent::Char { text, .. } if text == "日本"),
        "an IME commit is one Char with the full result: {seen:?}"
    );
    assert!(
        matches!(seen[6], UiEvent::CompositionChanged { text: None, .. }),
        "the composition end marker closes the lifecycle: {seen:?}"
    );
}

#[test]
fn functional_activate_emits_click_and_text_clipboard() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Activate")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Go")).unwrap();
    ui.attach(window, button).unwrap();
    ui.show(window).unwrap();

    // Activating a button behaves like a click.
    ui.activate(button).unwrap();
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::Clicked { widget_id: button })
    );
    assert_eq!(ui.poll_event().unwrap(), None);

    // Text widgets participate in the shared clipboard.
    let text_area = ui.create(WidgetKind::TextArea, Some("hello")).unwrap();
    ui.copy_to_clipboard(text_area).unwrap();
    ui.set_text(text_area, "changed").unwrap();
    ui.paste_from_clipboard(text_area).unwrap();
    assert_eq!(
        ui.widget(text_area).and_then(|spec| spec.text.clone()),
        Some("hello".to_owned())
    );

    // Unknown widgets fail cleanly.
    assert_eq!(
        ui.activate(WidgetId(9999)).unwrap_err(),
        GuiError::WidgetNotFound(9999)
    );
}

#[test]
fn functional_image_click_activate_and_focus_opt_in() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Gallery")).unwrap();
    let tile = ui.create(WidgetKind::Image, None).unwrap();
    ui.attach(window, tile).unwrap();
    ui.show(window).unwrap();

    // Images are static by default: they stay out of the tab order (PG-101).
    assert_eq!(ui.is_focusable(tile), Some(false));
    assert!(!ui.focus_order().contains(&tile));

    // The per-tile opt-in joins traversal (the gallery-grid pattern).
    ui.set_focusable(tile, true).unwrap();
    assert_eq!(ui.is_focusable(tile), Some(true));
    assert!(ui.focus_order().contains(&tile));

    // A pointer click reports `Clicked`; a double click reports `Activated`
    // with no row index; `Ui::activate` behaves like the click path.
    ui.activate(tile).unwrap();
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::Clicked { widget_id: tile })
    );
    ui.backend_mut().push_event(UiEvent::Activated {
        widget_id: tile,
        index: None,
    });
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::Activated {
            widget_id: tile,
            index: None
        })
    );

    // PG-102: the fit mode round-trips through the shared spec and backend.
    assert_eq!(
        ui.widget(tile).map(|spec| spec.image_fit),
        Some(ImageFit::Contain)
    );
    ui.set_image_fit(tile, ImageFit::Cover).unwrap();
    assert_eq!(
        ui.widget(tile).map(|spec| spec.image_fit),
        Some(ImageFit::Cover)
    );
    assert_eq!(
        ui.backend().created.get(&tile).map(|spec| spec.image_fit),
        Some(ImageFit::Cover),
        "the Mock backend stores the fit mode"
    );

    ui.remove(window).ok();
}

#[test]
fn functional_file_chooser_mode_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open Folder…"))
        .unwrap();
    assert_eq!(
        ui.widget(chooser).map(|spec| spec.file_chooser_mode),
        Some(FileChooserMode::OpenFile)
    );

    ui.set_file_chooser_mode(chooser, FileChooserMode::PickFolder)
        .unwrap();
    assert_eq!(
        ui.widget(chooser).map(|spec| spec.file_chooser_mode),
        Some(FileChooserMode::PickFolder)
    );
    assert_eq!(
        ui.backend()
            .created
            .get(&chooser)
            .map(|spec| spec.file_chooser_mode),
        Some(FileChooserMode::PickFolder),
        "the Mock backend records the requested mode"
    );

    assert_eq!(
        ui.set_file_chooser_mode(WidgetId(9999), FileChooserMode::PickFolder)
            .unwrap_err(),
        GuiError::WidgetNotFound(9999)
    );
}

#[test]
fn functional_reparent_moves_child_between_parents() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
    let left = ui.create(WidgetKind::Container, None).unwrap();
    let right = ui.create(WidgetKind::Container, None).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Move")).unwrap();
    ui.attach(window, left).unwrap();
    ui.attach(window, right).unwrap();
    ui.attach(left, button).unwrap();

    ui.reparent(button, right)
        .expect("reparent across containers");
    let spec = ui.widget(button).unwrap();
    assert_eq!(spec.parent, Some(right));
    assert_ne!(spec.parent, Some(left), "old parent released the child");

    // Parent-cycle and self-reparent attempts fail cleanly.
    assert!(ui.reparent(button, button).is_err());
    assert!(ui.reparent(right, button).is_err());
}

#[test]
fn functional_wait_event_and_run_until_closed() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Runner")).unwrap();
    ui.show(window).unwrap();

    // wait_event blocks until an event is pushed, then returns it.
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: window });
    assert_eq!(
        ui.wait_event().unwrap(),
        UiEvent::Clicked { widget_id: window }
    );

    // run_until_closed dispatches everything until WindowClosed.
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: window });
    ui.backend_mut()
        .push_event(UiEvent::WindowClosed { widget_id: window });
    let mut seen = Vec::new();
    ui.run_until_closed(|event| seen.push(event)).unwrap();
    assert_eq!(seen.len(), 2);
    assert!(matches!(seen[0], UiEvent::Clicked { .. }));
    assert!(matches!(seen[1], UiEvent::WindowClosed { .. }));
}

#[test]
fn functional_tree_items_populate_on_mock() {
    use native_gui_rs::TreeItem;

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Tree")).unwrap();
    let tree = ui.create(WidgetKind::TreeView, None).unwrap();
    ui.attach(window, tree).unwrap();

    let items = vec![
        TreeItem::new("Documents")
            .with_child(TreeItem::new("Archive").with_child(TreeItem::new("Old"))),
        TreeItem::new("Downloads"),
    ];
    ui.set_tree_items(tree, &items).unwrap();
    assert_eq!(ui.widget(tree).unwrap().tree_items, items);
    assert_eq!(
        items[0].indented_rows(),
        vec![
            "Documents".to_owned(),
            "  Archive".to_owned(),
            "    Old".to_owned()
        ]
    );

    let button = ui.create(WidgetKind::Button, Some("b")).unwrap();
    let err = ui
        .set_tree_items(button, &items)
        .expect_err("button should be rejected");
    assert_eq!(err, GuiError::UnsupportedWidget("set_tree_items"));
}

#[test]
fn functional_files_dropped_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("DropWindow")).unwrap();
    ui.set_file_drop_target(window, true).unwrap();
    assert!(ui.widget(window).unwrap().file_drop_target);

    let paths = vec![
        "/workspace/file1.txt".to_string(),
        "/workspace/file2.rs".to_string(),
    ];
    ui.backend_mut().push_event(UiEvent::FilesDropped {
        widget_id: window,
        paths: paths.clone(),
    });

    let mut seen = Vec::new();
    ui.dispatch_events(|ev| seen.push(ev)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::FilesDropped {
            widget_id: window,
            paths,
        }]
    );
}

// `app::run` resolves to the compiled-in backend, so this Mock-app test only
// compiles when no native backend feature is active (mirrors the `app` module
// cfg); the native lanes exercise the same loop through their own coverage.
#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
#[test]
fn functional_app_runner_drives_to_window_closed() {
    use native_gui_rs::app::{self, App, AppFlow};
    use native_gui_rs::GuiResult;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct RunnerApp {
        status: WidgetId,
        seen: Rc<RefCell<Vec<UiEvent>>>,
        finished: Rc<RefCell<bool>>,
    }

    impl App<MockBackend> for RunnerApp {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            let window = ui.create(WidgetKind::Window, Some("Runner app"))?;
            self.status = ui.create(WidgetKind::Label, Some("count: 0"))?;
            ui.attach(window, self.status)?;
            ui.backend_mut().push_event(UiEvent::Clicked {
                widget_id: self.status,
            });
            ui.backend_mut()
                .push_event(UiEvent::WindowClosed { widget_id: window });
            Ok(window)
        }

        fn update(&mut self, ui: &mut Ui<MockBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            self.seen.borrow_mut().push(event.clone());
            if matches!(event, UiEvent::Clicked { .. }) {
                ui.set_text(self.status, "count: 1")?;
                assert_eq!(
                    ui.widget(self.status).and_then(|spec| spec.text.as_deref()),
                    Some("count: 1"),
                    "update has live ui access"
                );
            }
            Ok(AppFlow::Continue)
        }

        fn finish(&mut self) {
            *self.finished.borrow_mut() = true;
        }
    }

    let seen = Rc::new(RefCell::new(Vec::new()));
    let finished = Rc::new(RefCell::new(false));
    let app = RunnerApp {
        status: WidgetId(0),
        seen: Rc::clone(&seen),
        finished: Rc::clone(&finished),
    };

    app::run("Runner functional", app).expect("runner should exit at WindowClosed");

    let events = seen.borrow();
    assert!(
        matches!(events.first(), Some(UiEvent::Clicked { .. })),
        "the click reaches update: {events:?}"
    );
    assert!(
        matches!(events.last(), Some(UiEvent::WindowClosed { .. })),
        "the close event reaches update: {events:?}"
    );
    assert!(*finished.borrow(), "finish ran after the loop");
}

// `app::run` resolves to the compiled-in backend, so this Mock-app test only
// compiles when no native backend feature is active (same gating as the
// runner test above); the Win32 close-guard runtime test lives in the
// backend module.
#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
#[test]
fn functional_close_guard_confirms_before_closing_on_mock() {
    use native_gui_rs::app::{self, App, AppFlow};
    use native_gui_rs::GuiResult;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct GuardApp {
        window: WidgetId,
        pending: Option<u64>,
        /// Answers fed to successive confirm dialogs: No aborts, Yes closes.
        answers: VecDeque<bool>,
        seen: Rc<RefCell<Vec<UiEvent>>>,
        aborted_with_window_open: Rc<RefCell<bool>>,
    }

    impl App<MockBackend> for GuardApp {
        fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
            self.window = ui.create(WidgetKind::Window, Some("Guard app"))?;
            ui.set_close_guard(self.window, true)?;
            ui.backend_mut().inject_close_request(self.window);
            Ok(self.window)
        }

        fn update(&mut self, ui: &mut Ui<MockBackend>, event: UiEvent) -> GuiResult<AppFlow> {
            self.seen.borrow_mut().push(event.clone());
            match event {
                UiEvent::CloseRequested { widget_id } if widget_id == self.window => {
                    let token = ui.show_confirm_dialog("Unsaved changes", "Discard?")?;
                    self.pending = Some(token);
                    // Feed the scripted answer; a real user answers the dialog.
                    let confirmed = self.answers.pop_front().expect("scripted answer");
                    ui.backend_mut()
                        .push_event(UiEvent::DialogResponse { token, confirmed });
                }
                UiEvent::DialogResponse { token, confirmed } if self.pending == Some(token) => {
                    self.pending = None;
                    if confirmed {
                        assert!(
                            ui.widget(self.window).is_some(),
                            "the window is still open when the close is approved"
                        );
                        ui.set_close_guard(self.window, false)?;
                        ui.remove(self.window)?;
                        assert!(ui.widget(self.window).is_none());
                        ui.backend_mut().push_event(UiEvent::WindowClosed {
                            widget_id: self.window,
                        });
                    } else {
                        *self.aborted_with_window_open.borrow_mut() =
                            ui.widget(self.window).is_some();
                        // Aborted: ask again to exercise the approve path.
                        ui.backend_mut().inject_close_request(self.window);
                    }
                }
                _ => {}
            }
            Ok(AppFlow::Continue)
        }
    }

    let seen = Rc::new(RefCell::new(Vec::new()));
    let aborted_ok = Rc::new(RefCell::new(false));
    let app = GuardApp {
        window: WidgetId(0),
        pending: None,
        answers: [false, true].into_iter().collect(),
        seen: Rc::clone(&seen),
        aborted_with_window_open: Rc::clone(&aborted_ok),
    };
    app::run("Close guard functional", app).expect("runner exits once the close is approved");

    let events = seen.borrow();
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| match event {
            UiEvent::CloseRequested { .. } => "requested",
            UiEvent::DialogResponse { .. } => "answered",
            UiEvent::WindowClosed { .. } => "closed",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["requested", "answered", "requested", "answered", "closed"],
        "the No answer retried, the Yes answer closed: {events:?}"
    );
    assert!(*aborted_ok.borrow(), "the No answer left the window open");
}
