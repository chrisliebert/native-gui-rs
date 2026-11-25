#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use gtk4 as gtk;
use native_gui::backend::linux_gtk::GtkBackend;
use native_gui::declarative::{
    Button, Container, DeclarativeUi, Label, TextArea, Window as DeclarativeWindow,
};
use native_gui::{
    AccessibleNotification, Backend, Color, DragPayload, DragPayloadKind, DragSessionId,
    DragSourceOptions, DragTargetOptions, DropCancelReason, DropEffect, GuiError, TrayIconId, Ui,
    UiEvent, WidgetId, WidgetKind,
};

#[test]
fn gtk_native_contracts() {
    #[cfg(feature = "e2e")]
    {
        e2e_native_actions_use_signals_and_live_readback();
        println!("e2e_native_actions_use_signals_and_live_readback: passed");
    }
    gtk_capture_contracts();
    println!("gtk_capture_contracts: passed");
    gtk_native_inspection_primitives_b949();
    println!("gtk_native_inspection_primitives_b949: passed");
    gtk_css_provider_lifecycle_b962();
    println!("gtk_css_provider_lifecycle_b962: passed");
    gtk_clipboard_contracts_b963();
    println!("gtk_clipboard_contracts_b963: passed");
    gtk_progress_bar_allocation_is_not_degenerate_b969();
    println!("gtk_progress_bar_allocation_is_not_degenerate_b969: passed");
    gtk_layout_placed_flow_child_keeps_positioned_children_visible_b970();
    println!("gtk_layout_placed_flow_child_keeps_positioned_children_visible_b970: passed");
    gtk_system_tray_contracts();
    println!("gtk_system_tray_contracts: passed");
    gtk_composite_multi_select_dropdown_contracts();
    println!("gtk_composite_multi_select_dropdown_contracts: passed");
    gtk_color_and_font_dialog_contracts();
    println!("gtk_color_and_font_dialog_contracts: passed");
    gtk_text_editor_keeps_toolbar_pinned_b1381();
    println!("gtk_text_editor_keeps_toolbar_pinned_b1381: passed");
    gtk_file_drop_target_contracts_b1383();
    println!("gtk_file_drop_target_contracts_b1383: passed");
    gtk_drag_and_drop_session_contracts_b1516();
    println!("gtk_drag_and_drop_session_contracts_b1516: passed");
    gtk_shell_layout_needs_no_min_size();
    println!("gtk_shell_layout_needs_no_min_size: passed");
    gtk_native_contract_invariants();
}

#[path = "support/layout_shell.rs"]
mod layout_shell;

/// B-1381: TextArea in a vertical container with a toolbar and status bar encapsulates
/// its own scrolling inside a `GtkScrolledWindow`, keeping the toolbar pinned at the top.
fn gtk_text_editor_keeps_toolbar_pinned_b1381() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(&format!(
        "dev.native_gui.tests.gtk_text_editor.t{}",
        std::process::id()
    )));

    let mut window_id = WidgetId(0);
    let mut content_id = WidgetId(0);
    let mut toolbar_id = WidgetId(0);
    let mut text_area_id = WidgetId(0);
    let mut status_id = WidgetId(0);

    let long_text = (0..200)
        .map(|i| format!("Line {i}: The quick brown fox jumps over the lazy dog."))
        .collect::<Vec<_>>()
        .join("\n");

    let mut app = DeclarativeWindow::new("Text Editor Contract")
        .bind_id(&mut window_id)
        .size(600.0, 400.0)
        .child(
            Container::vertical()
                .bind_id(&mut content_id)
                .percent_size(1.0, 1.0)
                .child(
                    Container::horizontal()
                        .bind_id(&mut toolbar_id)
                        .min_height(36.0)
                        .child(Button::new("New").size(60.0, 32.0))
                        .child(Button::new("Open").size(60.0, 32.0)),
                )
                .child(
                    TextArea::new(&long_text)
                        .bind_id(&mut text_area_id)
                        .flex_grow(1.0),
                )
                .child(
                    Label::new("Ready")
                        .bind_id(&mut status_id)
                        .size(600.0, 24.0),
                ),
        );

    ui.render(&mut app).expect("render text editor contract");
    ui.set_size(window_id, 600, 400).expect("set window size");
    ui.compute_layout(window_id, 600.0, 400.0)
        .expect("compute layout");
    ui.set_layout_root(window_id).expect("register layout root");
    ui.show(window_id).expect("show window");

    for _ in 0..10 {
        ui.dispatch_events(|_| {}).expect("pump events");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let toolbar_rect = ui.layout_rect(toolbar_id).expect("toolbar rect");
    assert_eq!(
        toolbar_rect.y, 0.0,
        "toolbar must stay pinned at the top (y=0)"
    );

    let content_rect = ui.layout_rect(content_id).expect("content rect");
    assert!(
        content_rect.height <= 400.0,
        "content container height must be bounded by window, got {}",
        content_rect.height
    );

    let editor_rect = ui.layout_rect(text_area_id).expect("editor rect");
    assert!(
        editor_rect.height > 200.0 && editor_rect.height <= 360.0,
        "editor must flex-grow to fill viewport, got {}",
        editor_rect.height
    );
}

/// B-1383: Verifies that GTK file drop targets accept external file manager drags
/// (Thunar, Nautilus, Dolphin) via GdkFileList, GFile, and String formats with COPY|MOVE actions,
/// and support clean controller unregistration when disabled.
fn gtk_file_drop_target_contracts_b1383() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(&format!(
        "dev.native_gui.tests.gtk_drop_target.t{}",
        std::process::id()
    )));

    let mut window_id = WidgetId(0);
    let mut text_area_id = WidgetId(0);
    let mut container_id = WidgetId(0);

    let mut app = DeclarativeWindow::new("Drop Target Contract")
        .bind_id(&mut window_id)
        .size(400.0, 300.0)
        .child(
            Container::vertical()
                .bind_id(&mut container_id)
                .child(TextArea::new("drop destination").bind_id(&mut text_area_id)),
        );

    ui.render(&mut app).expect("render drop target contract");

    // Initially no drop targets are registered
    assert!(!ui.backend().has_file_drop_target(window_id));
    assert!(!ui.backend().has_file_drop_target(text_area_id));

    // Enable file drop on text_area
    ui.set_file_drop_target(text_area_id, true)
        .expect("enable file drop target on text_area");
    assert!(ui.backend().has_file_drop_target(text_area_id));

    // Verify registered actions include COPY and MOVE (B-1383: Thunar initiates MOVE or COPY|MOVE)
    let actions = ui
        .backend()
        .file_drop_target_actions(text_area_id)
        .expect("drop target actions");
    assert!(actions.contains(gtk::gdk::DragAction::COPY));
    assert!(actions.contains(gtk::gdk::DragAction::MOVE));

    // Verify registered GTypes include GdkFileList, GFile, and gchararray (String)
    let types = ui
        .backend()
        .file_drop_target_types(text_area_id)
        .expect("drop target types");
    let type_names: Vec<String> = types.iter().map(|t| t.name().to_string()).collect();
    assert!(
        type_names.contains(&"GdkFileList".to_string()),
        "DropTarget must accept GdkFileList for Thunar/Nautilus text/uri-list drops, got {:?}",
        type_names
    );
    assert!(
        type_names.contains(&"GFile".to_string()),
        "DropTarget must accept GFile, got {:?}",
        type_names
    );
    assert!(
        type_names.contains(&"gchararray".to_string()),
        "DropTarget must accept gchararray/String, got {:?}",
        type_names
    );

    // Enable file drop on window as well (file manager dual-pane / whole window target)
    ui.set_file_drop_target(window_id, true)
        .expect("enable file drop target on window");
    assert!(ui.backend().has_file_drop_target(window_id));

    // Disable file drop on text_area (controller removal check)
    ui.set_file_drop_target(text_area_id, false)
        .expect("disable file drop target on text_area");
    assert!(!ui.backend().has_file_drop_target(text_area_id));
    assert!(ui.backend().has_file_drop_target(window_id));

    // Re-enabling works cleanly and updates controller
    ui.set_file_drop_target(text_area_id, true)
        .expect("re-enable file drop target on text_area");
    assert!(ui.backend().has_file_drop_target(text_area_id));
}

/// B-1516: GTK4 native drag session lifecycle and event ordering contract.
fn gtk_drag_and_drop_session_contracts_b1516() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(&format!(
        "dev.native_gui.tests.gtk_drag_session.t{}",
        std::process::id()
    )));

    // 1. Verify capabilities reported by GtkBackend through Ui
    let caps = ui.drag_capabilities();
    assert!(caps.text, "GTK4 must report text drag capability");
    assert!(
        caps.custom_mime,
        "GTK4 must report custom MIME drag capability"
    );
    assert!(
        caps.drop_feedback,
        "GTK4 must report drop feedback capability"
    );
    assert!(
        !caps.preview,
        "GTK4 preview remains false until typed image resources"
    );

    // 2. Set up widgets for drag and drop
    let mut window_id = WidgetId(0);
    let mut button_id = WidgetId(0);
    let mut text_area_id = WidgetId(0);

    let mut app = DeclarativeWindow::new("Drag Session Contract")
        .bind_id(&mut window_id)
        .size(400.0, 300.0)
        .child(
            Container::vertical()
                .child(Button::new("Drag Me").bind_id(&mut button_id))
                .child(TextArea::new("Drop Zone").bind_id(&mut text_area_id)),
        );

    ui.render(&mut app).expect("render drag contract window");

    assert!(!ui.backend().has_native_drag_source(button_id));
    assert!(!ui.backend().has_native_drop_target(text_area_id));

    // Configure source options
    let source_opts = DragSourceOptions {
        kinds: vec![
            DragPayloadKind::Text,
            DragPayloadKind::Custom {
                mime: "application/x-native-gui-sample".to_string(),
            },
        ],
    };
    ui.set_drag_source(button_id, source_opts.clone())
        .expect("set drag source options");
    assert!(ui.backend().has_native_drag_source(button_id));

    // Configure target options
    let target_opts = DragTargetOptions {
        kinds: vec![DragPayloadKind::Custom {
            mime: "application/x-native-gui-sample".to_string(),
        }],
        effect: DropEffect::Move,
    };
    ui.set_drag_target_options(text_area_id, target_opts)
        .expect("set drag target options");
    assert!(ui.backend().has_native_drop_target(text_area_id));

    // Drain initial render events
    while ui.poll_event().unwrap().is_some() {}

    // 3. Drive drag session through GtkBackend programmatic bridge
    let session = ui
        .backend_mut()
        .gtk_start_drag_session(button_id)
        .expect("start GTK drag session");
    assert_eq!(session, DragSessionId(1));

    let entered = ui
        .backend_mut()
        .gtk_drag_enter(session, text_area_id, (10, 20))
        .expect("enter target");
    assert!(entered);

    let moved = ui
        .backend_mut()
        .gtk_drag_move(session, text_area_id, (15, 25));
    assert!(moved);

    let dropped = ui
        .backend_mut()
        .gtk_drag_drop(
            session,
            text_area_id,
            (20, 30),
            DragPayload::Custom {
                mime: "application/x-native-gui-sample".to_string(),
                bytes: vec![1, 2, 3, 4],
            },
        )
        .expect("drop custom payload");
    assert!(dropped);

    // 4. Verify ordered lifecycle event delivery
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragSessionStarted {
            widget_id: button_id,
            session,
            kinds: source_opts.kinds,
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragEntered {
            target: text_area_id,
            session,
            position: (10, 20),
            offered: vec!["application/x-native-gui-sample".to_string()],
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragMoved {
            target: text_area_id,
            session,
            position: (15, 25),
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragDropped {
            target: text_area_id,
            session,
            position: (20, 30),
            payload: DragPayload::Custom {
                mime: "application/x-native-gui-sample".to_string(),
                bytes: vec![1, 2, 3, 4],
            },
            effect: DropEffect::Move,
        })
    );
    assert_eq!(ui.poll_event().unwrap(), None);

    // 5. Test removal cancellation
    let session2 = ui
        .backend_mut()
        .gtk_start_drag_session(button_id)
        .expect("start second drag session");
    assert_eq!(session2, DragSessionId(2));

    ui.remove(button_id).expect("remove source widget");
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragSessionStarted {
            widget_id: button_id,
            session: session2,
            kinds: vec![
                DragPayloadKind::Text,
                DragPayloadKind::Custom {
                    mime: "application/x-native-gui-sample".to_string(),
                },
            ],
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragCancelled {
            session: session2,
            reason: DropCancelReason::SourceRemoved,
        })
    );
}

/// Dogfooding: the input-row + split-pane shell lays out on GTK with
/// real natural sizes and no `set_min_size` workarounds.
fn gtk_shell_layout_needs_no_min_size() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_shell_layout"));
    let shell = layout_shell::build_shell(&mut ui).expect("build shell");
    ui.set_size(shell.window, 900, 533).expect("size");
    ui.show(shell.window).expect("show");
    ui.compute_layout(shell.window, 900.0, 533.0)
        .expect("layout");
    layout_shell::assert_shell_layout(&ui, &shell);
    ui.remove(shell.window).expect("remove");
}

fn gtk_capture_contracts() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_capture"));

    let window = ui
        .create(WidgetKind::Window, Some("Capture Window"))
        .expect("create window");
    let button = ui
        .create(WidgetKind::Button, Some("Capture Target"))
        .expect("button");
    ui.attach(window, button).expect("attach");
    ui.set_size(window, 640, 480).expect("set window size");
    ui.compute_layout(window, 640.0, 480.0).expect("layout");
    ui.show(window).expect("show");
    flush_gtk_accessibility();

    // 1. Capture widget (button)
    let (btn_w, btn_h, btn_pixels) = ui
        .backend()
        .capture_widget_rgba(button)
        .expect("capture button widget");
    assert!(btn_w > 0, "button capture width must be > 0");
    assert!(btn_h > 0, "button capture height must be > 0");
    assert_eq!(btn_pixels.len(), (btn_w * btn_h * 4) as usize);
    assert!(
        btn_pixels.iter().any(|&b| b > 0),
        "button capture must contain rendered pixel data"
    );

    // 2. Capture window client area (matching 640x480 gui_widget_button capture spec)
    let (win_w, win_h, win_pixels) = ui
        .backend()
        .capture_window_rgba(window, false)
        .expect("capture window client");
    assert_eq!(
        win_w, 640,
        "window client capture width must match configured 640"
    );
    assert_eq!(
        win_h, 480,
        "window client capture height must match configured 480"
    );
    assert_eq!(win_pixels.len(), (win_w * win_h * 4) as usize);
    assert!(
        win_pixels.iter().any(|&b| b > 0),
        "window capture must contain rendered pixel data"
    );

    // 3. Capture window frame-inclusive
    let (frame_w, frame_h, frame_pixels) = ui
        .backend()
        .capture_window_rgba(window, true)
        .expect("capture window frame");
    assert!(frame_w >= win_w, "frame width must be >= client width");
    assert!(frame_h >= win_h, "frame height must be >= client height");
    assert_eq!(frame_pixels.len(), (frame_w * frame_h * 4) as usize);
    assert!(
        frame_pixels.iter().any(|&b| b > 0),
        "frame capture must contain rendered pixel data"
    );

    // 4. UnsupportedWidget check for non-window on capture_window_rgba
    let err = ui.backend().capture_window_rgba(button, false).unwrap_err();
    assert_eq!(err, GuiError::UnsupportedWidget("capture_window"));

    // 5. WidgetNotFound check
    let not_found_err = ui
        .backend()
        .capture_widget_rgba(WidgetId(999999))
        .unwrap_err();
    assert_eq!(not_found_err, GuiError::WidgetNotFound(999999));

    ui.remove(button).ok();
    ui.remove(window).ok();
}

fn flush_gtk_accessibility() {
    let main_loop = gtk::glib::MainLoop::new(None, false);
    let finish = main_loop.clone();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(25), move || {
        finish.quit();
    });
    main_loop.run();
}

#[cfg(feature = "e2e")]
fn e2e_native_actions_use_signals_and_live_readback() {
    use native_gui::e2e::{Capability, Driver, InputMode, Locator, Operation, WaitOptions};
    use native_gui::LoopFlow;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    gtk::init().expect("GTK display");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.e2e"));
    let window = ui
        .create(WidgetKind::Window, Some("E2E native fixture"))
        .unwrap();
    let column = ui.create(WidgetKind::Container, None).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Run")).unwrap();
    let entry = ui.create(WidgetKind::TextInput, Some("aéz")).unwrap();
    let area = ui.create(WidgetKind::TextArea, Some("one")).unwrap();
    let check = ui.create(WidgetKind::Checkbox, Some("Flag")).unwrap();
    ui.attach(window, column).unwrap();
    for id in [button, entry, area, check] {
        ui.attach(column, id).unwrap();
    }
    ui.set_size(area, 300, 100).unwrap();
    ui.set_size(window, 400, 400).unwrap();
    ui.compute_layout(window, 400.0, 400.0).unwrap();
    ui.show(window).unwrap();
    flush_gtk_accessibility();

    let events = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::clone(&events);
    let mut driver = Driver::new(
        ui,
        move |_ui: &mut Ui<GtkBackend>, event: native_gui::UiEvent| {
            observed.borrow_mut().push(event);
            Ok(LoopFlow::Continue)
        },
    );
    let button_element = driver.expect_one(&Locator::id(button)).unwrap();
    let entry_element = driver.expect_one(&Locator::id(entry)).unwrap();
    let area_element = driver.expect_one(&Locator::id(area)).unwrap();
    let checkbox = driver.expect_one(&Locator::id(check)).unwrap();
    assert_eq!(
        driver
            .capability(&button_element, Operation::Click)
            .unwrap(),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert!(matches!(
        driver.capability(&entry_element, Operation::Press).unwrap(),
        Capability::Unsupported { .. }
    ));
    assert_eq!(
        driver
            .ui()
            .backend()
            .e2e_capability(WidgetId(u64::MAX), Operation::Click),
        Err(GuiError::WidgetNotFound(u64::MAX))
    );
    button_element.click(&mut driver).unwrap();
    driver.ui_mut().set_text_selection(entry, 1, 2).unwrap();
    entry_element.type_text(&mut driver, "🙂").unwrap();
    driver.ui_mut().set_text_selection(area, 0, 3).unwrap();
    area_element.type_text(&mut driver, "two").unwrap();
    checkbox.check(&mut driver, true).unwrap();
    checkbox.check(&mut driver, true).unwrap();
    driver
        .wait_until(WaitOptions::new(Duration::from_secs(1)), |_| {
            Ok(events.borrow().iter().any(|event| {
                matches!(event,
                    native_gui::UiEvent::TextChanged { widget_id, text }
                    if *widget_id == entry && text == "a🙂z"
                )
            }))
        })
        .unwrap();
    assert_eq!(entry_element.text(&driver).unwrap(), "a🙂z");
    assert_eq!(area_element.text(&driver).unwrap(), "two");
    assert!(checkbox.is_checked(&driver).unwrap());
    assert_eq!(
        events
            .borrow()
            .iter()
            .filter(|event| matches!(event,
                native_gui::UiEvent::Clicked { widget_id } if *widget_id == button
            ))
            .count(),
        1
    );
    assert_eq!(
        events
            .borrow()
            .iter()
            .filter(|event| matches!(event,
                native_gui::UiEvent::Toggled { widget_id, checked: true } if *widget_id == check
            ))
            .count(),
        1
    );

    driver
        .ui_mut()
        .backend_mut()
        .set_text(entry, "native-only")
        .unwrap();
    assert_eq!(entry_element.text(&driver).unwrap(), "native-only");

    // E2E Driver screenshot integration on GTK4 (B-945)
    let shot = driver
        .screenshot(native_gui::e2e::CaptureTarget::Element(Locator::id(button)))
        .unwrap();
    assert!(shot.width() > 0, "driver widget screenshot width > 0");
    assert!(shot.height() > 0, "driver widget screenshot height > 0");
    assert_eq!(
        shot.data().len(),
        (shot.width() * shot.height() * 4) as usize
    );

    let win_shot = driver
        .screenshot(native_gui::e2e::CaptureTarget::Window(window))
        .unwrap();
    assert!(win_shot.width() > 0, "driver window screenshot width > 0");
    assert!(win_shot.height() > 0, "driver window screenshot height > 0");
    assert_eq!(
        win_shot.data().len(),
        (win_shot.width() * win_shot.height() * 4) as usize
    );
    driver.ui_mut().set_enabled(button, false).unwrap();
    assert!(button_element.click(&mut driver).is_err());
    driver.ui_mut().set_enabled(button, true).unwrap();
    driver = driver.with_input_mode(InputMode::HardwareNative);
    assert_eq!(
        button_element.click(&mut driver),
        Err(GuiError::UnsupportedWidget("e2e.click"))
    );
    driver.ui_mut().remove(window).unwrap();
}

fn gtk_color_and_font_dialog_contracts() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_dialogs"));

    let window = ui
        .create(WidgetKind::Window, Some("Color & Font Dialog Test"))
        .expect("create window");
    let color_dialog = ui
        .create(WidgetKind::ColorDialog, Some("Choose color"))
        .expect("create color dialog");
    let font_dialog = ui
        .create(WidgetKind::FontDialog, Some("Choose font"))
        .expect("create font dialog");

    ui.attach(window, color_dialog)
        .expect("attach color dialog");
    ui.attach(window, font_dialog).expect("attach font dialog");

    let color_data = native_gui::ColorDialogData::new(native_gui::Rgba::rgb(10, 20, 30));
    ui.set_color_dialog_data(color_dialog, color_data)
        .expect("set_color_dialog_data succeeds");

    let font_data = native_gui::FontDialogData::new(native_gui::FontDescriptor::new("Sans", 12.0));
    ui.set_font_dialog_data(font_dialog, font_data)
        .expect("set_font_dialog_data succeeds");

    ui.remove(window).expect("remove window cascades");
}

/// THEOREM-001b (B-529): GTK native contract verification.
///
/// Asserts that the GTK backend honors the refusal taxonomy and tree invariants
/// without crashing or corrupting the OS native record. Shared logic is exhaustively
/// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
/// native surface only.
fn gtk_native_contract_invariants() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_contracts"));

    let window = ui
        .create(WidgetKind::Window, Some("Native Contracts"))
        .expect("create window");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let button = ui
        .create(WidgetKind::Button, Some("Submit"))
        .expect("create button");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, button).expect("attach button");

    // 1. Refusal Taxonomy (transactional no-mutation on the native record)
    // A button rejects value ranges. The native handle and shared spec must remain untouched.
    let refusal = ui.set_range(button, 0, 100);
    assert!(
        matches!(refusal, Err(GuiError::UnsupportedWidget(_))),
        "GTK must reject invalid properties transactionally"
    );

    // Validated ranges: setting a bad range on a slider.
    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let range_err = ui.set_range(slider, 100, 0); // min > max
    assert!(
        matches!(range_err, Err(GuiError::Backend(_))),
        "GTK must reject inverted ranges"
    );

    // 2. Tree Invariants (attach/reparent, cycles)
    let cycle_err = ui.attach(button, window);
    assert!(cycle_err.is_err(), "GTK must reject cycle attachments");

    // 3. Remove Cascade
    // Dropping the root container should cascade through GTK handles.
    assert_eq!(ui.widget_count(), 4);
    ui.remove(window).expect("remove root window");
    assert_eq!(
        ui.widget_count(),
        1,
        "Remove cascade must leave only the slider in the native record"
    );

    let label = ui
        .create(WidgetKind::Label, Some("before"))
        .expect("create label");
    let proxy = ui.task_proxy();
    let token = proxy.start_task();

    let worker_proxy = proxy.clone();
    let worker = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(25));
        worker_proxy
            .set_text(label, "finished")
            .expect("post text update");
        worker_proxy.finish(&token).expect("post task completion");
    });

    ui.wait_event()
        .expect("worker completion wakes GTK event loop");
    worker.join().expect("worker completes");
    assert_eq!(
        ui.widget(label)
            .expect("label remains registered")
            .text
            .as_deref(),
        Some("finished"),
        "queued worker mutation is applied while wait_event is blocked"
    );

    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("create data grid");
    ui.set_data_grid_rows(
        grid,
        &[
            vec![
                "Ship native menu implementation".to_owned(),
                "Mina".to_owned(),
                "Kai".to_owned(),
                "In progress".to_owned(),
                "High".to_owned(),
            ],
            vec![
                "Review".to_owned(),
                "Kai".to_owned(),
                "Mina".to_owned(),
                "Ready".to_owned(),
                "Medium".to_owned(),
            ],
        ],
    )
    .expect("install data grid rows");
    ui.set_data_grid_selection(grid, &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)])
        .expect("install 5-column selection on data grid");
    // B-1594: GTK applies per-column width overrides (keeping 120 px fallback
    // for unset columns) while per-row height metrics remain unsupported.
    ui.set_data_grid_col_width(grid, 0, 180)
        .expect("apply data grid column width override on GTK");
    assert!(
        matches!(
            ui.set_data_grid_row_height(grid, 0, 32),
            Err(GuiError::UnsupportedCapability(capability))
                if capability == "data_grid_metrics"
        ),
        "GTK row height metrics still report UnsupportedCapability"
    );

    let accessibility_window = ui
        .create(WidgetKind::Window, Some("Accessibility updates"))
        .expect("create window");
    let text_input = ui
        .create(WidgetKind::TextInput, Some("before"))
        .expect("create text input");
    let text_area = ui
        .create(WidgetKind::TextArea, Some("before"))
        .expect("create text area");
    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let progress = ui
        .create(WidgetKind::ProgressBar, None)
        .expect("create progress bar");
    ui.set_accessible_name(text_input, "accessibility-test-input")
        .expect("name accessible input");
    ui.set_accessible_name(text_area, "accessibility-test-text-area")
        .expect("name accessible text area");
    ui.set_accessible_name(slider, "accessibility-test-slider")
        .expect("name accessible slider");
    ui.set_accessible_name(progress, "accessibility-test-progress")
        .expect("name accessible progress bar");

    for child in [text_input, text_area, slider, progress] {
        ui.attach(accessibility_window, child)
            .expect("attach accessible control");
    }
    ui.show(accessibility_window)
        .expect("show accessible controls");
    flush_gtk_accessibility();

    ui.set_text(text_input, "updated input")
        .expect("update accessible input text");
    flush_gtk_accessibility();
    ui.set_text(text_area, "updated text area")
        .expect("update accessible text area");
    flush_gtk_accessibility();
    ui.set_range(slider, 0, 100).expect("set slider range");
    ui.set_value(slider, 42)
        .expect("update accessible slider value");
    flush_gtk_accessibility();
    ui.set_value(progress, 75)
        .expect("update accessible progress value");
    flush_gtk_accessibility();
    ui.focus(text_input).expect("move native focus");
    flush_gtk_accessibility();
    ui.backend_mut()
        .post_accessible_notification(
            accessibility_window,
            AccessibleNotification::Announcement("Accessibility update test".to_owned()),
        )
        .expect("announce through GTK accessibility");
    flush_gtk_accessibility();

    assert_eq!(
        ui.widget(text_input)
            .expect("text input remains registered")
            .text
            .as_deref(),
        Some("updated input")
    );
    assert_eq!(
        ui.widget(text_area)
            .expect("text area remains registered")
            .text
            .as_deref(),
        Some("updated text area")
    );

    let mut notepad_window = WidgetId(0);
    let mut notepad_root = WidgetId(0);
    let mut editor = WidgetId(0);
    let mut notepad = DeclarativeWindow::new("Notepad layout contract")
        .bind_id(&mut notepad_window)
        .child(
            Container::vertical()
                .bind_id(&mut notepad_root)
                .percent_size(1.0, 1.0)
                .child(
                    Container::horizontal()
                        .padding(8.0)
                        .gap(8.0, 8.0)
                        .child(Button::new("Save").size(100.0, 32.0)),
                )
                .child(TextArea::new("").bind_id(&mut editor).flex_grow(1.0))
                .child(Label::new("").padding(6.0)),
        );
    ui.render(&mut notepad)
        .expect("render Notepad layout contract");
    ui.set_size(notepad_window, 740, 850)
        .expect("size Notepad window");
    ui.compute_layout(notepad_window, 600.0, 480.0)
        .expect("compute initial Notepad layout");
    ui.set_layout_root(notepad_window)
        .expect("register Notepad resize layout");
    ui.show(notepad_window).expect("show Notepad contract");

    let mut allocated_window_size = None;
    for _ in 0..20 {
        ui.dispatch_events(|event| {
            if let native_gui::UiEvent::WindowResized {
                widget_id,
                width,
                height,
            } = event
            {
                if widget_id == notepad_window {
                    allocated_window_size = Some((width, height));
                }
            }
        })
        .expect("dispatch Notepad resize events");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert_eq!(
        ui.widget(notepad_root).and_then(|spec| spec.size),
        allocated_window_size,
        "the root layout must track GTK's mapped client allocation"
    );
    assert!(
        ui.widget(editor)
            .and_then(|spec| spec.size)
            .is_some_and(|(width, height)| width > 600 && height > 420),
        "the editor must expand with the GTK client area"
    );

    gtk_window_size_caps_vertical_flex_natural_height();
    gtk_vertical_container_positions_do_not_accumulate_into_window_minimum();
    gtk_positioned_data_list_content_does_not_expand_window_minimum();
}

fn gtk_window_size_caps_vertical_flex_natural_height() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(&format!(
        "dev.native_gui.tests.gtk_sizing.t{}",
        std::process::id()
    )));
    let mut window_id = WidgetId(0);
    let mut root_id = WidgetId(0);
    let mut keypad_id = WidgetId(0);
    let mut app = DeclarativeWindow::new("GTK sizing contract")
        .size(318.0, 322.0)
        .bind_id(&mut window_id)
        .child(
            Container::vertical()
                .bind_id(&mut root_id)
                .size(286.0, 274.0)
                .percent_size(1.0, 1.0)
                .padding(8.0)
                .gap(8.0, 8.0)
                .child(Label::new("Display").size(286.0, 48.0).flex_grow(0.22))
                .child(
                    Container::vertical()
                        .bind_id(&mut keypad_id)
                        .size(286.0, 168.0)
                        .flex_grow(0.7)
                        .gap(8.0, 8.0)
                        .child(
                            Container::horizontal()
                                .size(286.0, 36.0)
                                .flex_grow(1.0)
                                .child(Button::new("First").size(80.0, 36.0)),
                        )
                        .child(
                            Container::horizontal()
                                .size(286.0, 36.0)
                                .flex_grow(1.0)
                                .child(Button::new("Second").size(80.0, 36.0)),
                        )
                        .child(
                            Container::horizontal()
                                .size(286.0, 36.0)
                                .flex_grow(1.0)
                                .child(Button::new("Third").size(80.0, 36.0)),
                        ),
                ),
        );
    ui.render(&mut app).expect("render GTK sizing contract");
    ui.set_size(window_id, 318, 322)
        .expect("set requested window size");
    ui.compute_layout(window_id, 318.0, 322.0)
        .expect("compute requested window layout");
    ui.set_layout_root(window_id)
        .expect("register sizing layout root");
    let menu = ui.create_menu().expect("create sizing menu");
    let section = ui.add_submenu(menu, "Window").expect("add sizing menu");
    ui.add_menu_item(section, "Action")
        .expect("add sizing menu item");
    ui.attach_menu_to_window(window_id, menu)
        .expect("attach sizing menu");
    ui.show(window_id).expect("show GTK sizing contract");

    let mut largest_height = 0;
    for _ in 0..20 {
        ui.dispatch_events(|event| {
            if let native_gui::UiEvent::WindowResized {
                widget_id, height, ..
            } = event
            {
                if widget_id == window_id {
                    largest_height = largest_height.max(height);
                }
            }
        })
        .expect("dispatch GTK window allocations");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(
        largest_height > 0,
        "the mapped GTK window must report its allocated height"
    );
    assert!(
        largest_height <= 360,
        "vertical flex must fit the 322px requested window, not expand it to {largest_height}px"
    );
    assert!(
        ui.widget(keypad_id)
            .and_then(|spec| spec.size)
            .is_some_and(|(_, height)| height > 0),
        "the flex keypad remains laid out"
    );
    assert!(ui.widget(root_id).is_some(), "the root remains registered");
}

fn gtk_vertical_container_positions_do_not_accumulate_into_window_minimum() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(&format!(
        "dev.native_gui.tests.gtk_position_sizing.t{}",
        std::process::id()
    )));
    let window = ui
        .create(WidgetKind::Window, Some("GTK position sizing"))
        .expect("create window");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("create root container");
    ui.attach(window, root).expect("attach root container");
    for index in 0..11 {
        let label = ui
            .create(WidgetKind::Label, Some("Positioned row"))
            .expect("create positioned row");
        ui.attach(root, label).expect("attach positioned row");
        ui.set_position(label, 20, 10 + index * 50)
            .expect("position row");
        ui.set_size(label, 300, 20).expect("size row");
    }

    ui.set_size(window, 900, 600)
        .expect("set requested window size");
    ui.show(window).expect("show GTK position sizing contract");

    let mut largest_height = 0;
    for _ in 0..20 {
        ui.dispatch_events(|event| {
            if let native_gui::UiEvent::WindowResized {
                widget_id, height, ..
            } = event
            {
                if widget_id == window {
                    largest_height = largest_height.max(height);
                }
            }
        })
        .expect("dispatch GTK window allocations");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(
        largest_height > 0,
        "the mapped window reports its allocation"
    );
    assert!(
        largest_height <= 620,
        "absolute child y positions should fit the 600px window, not sum to {largest_height}px"
    );
}

fn gtk_positioned_data_list_content_does_not_expand_window_minimum() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(&format!(
        "dev.native_gui.tests.gtk_list_sizing.t{}",
        std::process::id()
    )));
    let window = ui
        .create(WidgetKind::Window, Some("GTK list sizing"))
        .expect("create window");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("create root container");
    let list = ui
        .create(WidgetKind::DataList, None)
        .expect("create data list");
    ui.attach(window, root).expect("attach root container");
    ui.attach(root, list).expect("attach list");
    ui.set_data_list_items(
        list,
        &(0..32)
            .map(|index| format!("Scrollable row {index}"))
            .collect::<Vec<_>>(),
    )
    .expect("populate data list");
    ui.set_position(list, 20, 60).expect("position list");
    ui.set_size(list, 400, 180).expect("size list");
    ui.set_size(window, 900, 600)
        .expect("set requested window size");
    ui.show(window).expect("show GTK list sizing contract");

    let mut largest_height = 0;
    for _ in 0..20 {
        ui.dispatch_events(|event| {
            if let native_gui::UiEvent::WindowResized {
                widget_id, height, ..
            } = event
            {
                if widget_id == window {
                    largest_height = largest_height.max(height);
                }
            }
        })
        .expect("dispatch GTK window allocations");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(
        largest_height > 0,
        "the mapped window reports its allocation"
    );
    assert!(
        largest_height <= 620,
        "a scrollable list must not force its full natural row height into the window ({largest_height}px)"
    );
}

fn gtk_native_inspection_primitives_b949() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_inspection_b949"));

    let window = ui
        .create(WidgetKind::Window, Some("Inspection Window"))
        .expect("window");
    let dialog = ui
        .create(WidgetKind::AlertDialog, Some("Dialog Message"))
        .expect("dialog");
    let button = ui
        .create(WidgetKind::Button, Some("Native Click Me"))
        .expect("button");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Native Checkbox"))
        .expect("checkbox");
    let entry = ui
        .create(WidgetKind::TextInput, Some("Original Entry Text"))
        .expect("entry");

    ui.attach(window, button).expect("attach");
    ui.attach(window, checkbox).expect("attach");
    ui.attach(window, entry).expect("attach");
    ui.set_checked(checkbox, true).expect("check");
    ui.show(window).expect("show window");
    ui.show(dialog).expect("show dialog");
    flush_gtk_accessibility();

    // 1. Live text readbacks
    let btn_text = ui
        .backend()
        .native_read_text(button)
        .expect("read text")
        .expect("some text");
    assert_eq!(btn_text, "Native Click Me");
    let entry_text = ui
        .backend()
        .native_read_text(entry)
        .expect("read text")
        .expect("some text");
    assert_eq!(entry_text, "Original Entry Text");

    // 2. Live checked state readback
    let is_checked = ui
        .backend()
        .native_read_checked(checkbox)
        .expect("read checked")
        .expect("some checked");
    assert!(is_checked);

    // 3. Native click simulation
    let clicked = ui.backend().native_click(button).expect("click");
    assert!(clicked);

    // 4. Native text input simulation and live readback
    let typed = ui
        .backend()
        .native_type_text(entry, "GTK Injected Text")
        .expect("type text");
    assert!(typed);
    let updated_text = ui
        .backend()
        .native_read_text(entry)
        .expect("read text")
        .expect("some text");
    assert_eq!(updated_text, "GTK Injected Text");

    // 5. B-948: capture_window_rgba on dialog widget
    let (dw, dh, d_pixels) = ui
        .backend()
        .capture_window_rgba(dialog, false)
        .expect("dialog capture");
    assert!(dw > 0);
    assert!(dh > 0);
    assert_eq!(d_pixels.len(), (dw * dh * 4) as usize);
}

fn gtk_css_provider_lifecycle_b962() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_css_b962"));

    let window = ui
        .create(WidgetKind::Window, Some("CSS Test Window"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    let button = ui
        .create(WidgetKind::Button, Some("Color Button"))
        .expect("button");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, button).expect("attach button");
    ui.show(window).expect("show window");

    assert_eq!(ui.backend().active_css_provider_count(), 0);

    // 1. Repeated set_background_color on button reuses single provider
    for i in 0..20 {
        ui.set_background_color(button, Color::rgb(i * 10, 50, 100))
            .expect("set bg color");
    }
    assert_eq!(
        ui.backend().active_css_provider_count(),
        1,
        "Repeated set_background_color must reuse existing provider rather than stacking"
    );

    // 2. Repeated set_container_padding reuses single provider
    for pad in [4, 8, 12, 16, 20] {
        ui.set_container_padding(container, pad)
            .expect("set container padding");
    }
    assert_eq!(
        ui.backend().active_css_provider_count(),
        2,
        "Background color and padding have 1 provider each (total 2)"
    );

    // 3. Removing button unregisters its background provider
    ui.remove(button).expect("remove button");
    assert_eq!(
        ui.backend().active_css_provider_count(),
        1,
        "Removing button cleans up its CSS provider"
    );

    // 4. Removing container unregisters its padding provider
    ui.remove(container).expect("remove container");
    assert_eq!(
        ui.backend().active_css_provider_count(),
        0,
        "Removing container cleans up its CSS provider, leaving 0 providers"
    );
}

fn gtk_clipboard_contracts_b963() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_clipboard_b963"));

    // 1. Set clipboard text and read it back
    ui.backend_mut()
        .set_clipboard_text("test_payload_b963")
        .expect("set clipboard text");
    let text = ui
        .backend_mut()
        .clipboard_text()
        .expect("read clipboard text");
    assert_eq!(
        text.as_deref(),
        Some("test_payload_b963"),
        "clipboard_text must return text set by set_clipboard_text"
    );

    // 2. Overwrite and read back
    ui.backend_mut()
        .set_clipboard_text("updated_payload_b963")
        .expect("overwrite clipboard");
    let text2 = ui
        .backend_mut()
        .clipboard_text()
        .expect("read updated clipboard");
    assert_eq!(text2.as_deref(), Some("updated_payload_b963"));
}

/// B-969: a `ProgressBar` created without an authored size must occupy the
/// shared/Win32 control footprint. Win32 creates every progress bar at its
/// `default_widget_size` (240x24); GTK previously measured the bare
/// `GtkProgressBar` natural size (152x4 here) and laid out a degenerate strip
/// pinned to the window's top edge.
fn gtk_progress_bar_allocation_is_not_degenerate_b969() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_progress_b969"));

    let window = ui
        .create(WidgetKind::Window, Some("Progress Bar Contract"))
        .expect("create window");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let progress = ui
        .create(WidgetKind::ProgressBar, Some("80%"))
        .expect("create progress bar");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, progress).expect("attach progress bar");
    ui.show(window).expect("show window");

    for _ in 0..20 {
        ui.dispatch_events(|_| {})
            .expect("dispatch GTK allocations");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    // The unsized bar reports the Win32 default_widget_size floor, so the
    // shared layout reserves a 240x24 control box instead of the 152x4
    // natural size the bare GTK widget measured.
    let natural = ui
        .backend()
        .natural_size(progress)
        .expect("progress bar natural size");
    assert!(
        natural.0 >= 240 && natural.1 >= 24,
        "an unsized GTK ProgressBar must floor at the Win32 240x24 default, got {natural:?}"
    );

    // The rendered band follows the allocation: before the floor it
    // shrink-wrapped to the 152 px natural width, so the painted trough now
    // spans the 240 px control.
    let (width, height, pixels) = ui
        .backend()
        .capture_widget_rgba(progress)
        .expect("capture progress bar");
    assert!(
        width >= 200,
        "the ProgressBar band must span the floored control width, got {width}x{height}"
    );
    assert_eq!(
        pixels.len(),
        (width * height * 4) as usize,
        "RGBA buffer length"
    );
    assert!(
        pixels.iter().any(|&byte| byte > 0),
        "the allocated ProgressBar band must contain rendered pixels"
    );

    ui.remove(container).ok();
    ui.remove(window).ok();
}

/// B-970: a stretched flow child of a positioning container must stay at the
/// shared layout's computed position instead of filling the flow overlay over
/// the positioned layer. Before the fix the flow child painted its background
/// across the whole container, so `gui_keyboard` rendered only the top 57 px
/// of an 800x600 window and its controls could not be reached by pointer.
fn gtk_layout_placed_flow_child_keeps_positioned_children_visible_b970() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_b970"));

    let window = ui
        .create(WidgetKind::Window, Some("Flow child contract"))
        .expect("create window");
    ui.set_size(window, 800, 600).expect("size window");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    ui.attach(window, root).expect("attach container");
    ui.set_container_direction(root, native_gui::ContainerDirection::Vertical)
        .expect("container direction");
    ui.set_flex_grow(root, 1.0).expect("grow root");

    // A positioned marker with a distinctive fill: the flow panel must not
    // paint over it.
    let marker = ui
        .create(WidgetKind::Container, None)
        .expect("create marker");
    ui.attach(root, marker).expect("attach marker");
    ui.set_position(marker, 20, 16).expect("position marker");
    ui.set_size(marker, 200, 60).expect("size marker");
    ui.set_background_color(marker, Color::rgb(10, 200, 30))
        .expect("marker background");

    let list = ui.create(WidgetKind::DataList, None).expect("create list");
    ui.attach(root, list).expect("attach list");
    ui.set_position(list, 20, 198).expect("position list");
    ui.set_min_size(list, 480, 180).expect("list minimum");

    let panel = ui
        .create(WidgetKind::TextArea, Some("flow panel body"))
        .expect("create panel");
    ui.attach(root, panel).expect("attach panel");
    ui.set_min_size(panel, 480, 120).expect("panel minimum");
    ui.set_flex_grow(panel, 1.0).expect("grow panel");
    ui.set_background_color(panel, Color::rgb(245, 248, 252))
        .expect("panel background");
    ui.set_layout_root(window).expect("register layout root");
    ui.show(window).expect("show window");

    for _ in 0..20 {
        ui.dispatch_events(|_| {})
            .expect("dispatch GTK allocations");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let (width, height, pixels) = ui
        .backend()
        .capture_window_rgba(window, false)
        .expect("capture window");
    let pixel = |x: u32, y: u32| {
        let index = ((y * width + x) * 4) as usize;
        [
            pixels[index],
            pixels[index + 1],
            pixels[index + 2],
            pixels[index + 3],
        ]
    };
    let panel_fill = [245u8, 248u8, 252u8, 255u8];
    let marker_fill = [10u8, 200u8, 30u8, 255u8];
    let marker_pixels = (0..height)
        .map(|y| (0..width).filter(|&x| pixel(x, y) == marker_fill).count())
        .sum::<usize>();
    assert!(
        marker_pixels >= 1000,
        "the positioned marker is covered by the flow panel ({marker_pixels} px of its fill survive)"
    );
    assert_ne!(
        pixel(width / 2, 2),
        panel_fill,
        "the flow panel must not start at the top of the container"
    );
    let panel_pixels = (0..height)
        .map(|y| (0..width).filter(|&x| pixel(x, y) == panel_fill).count())
        .sum::<usize>();
    assert!(
        panel_pixels > 1000,
        "the flow panel keeps rendering its own background"
    );

    ui.remove(panel).ok();
    ui.remove(list).ok();
    ui.remove(marker).ok();
    ui.remove(root).ok();
    ui.remove(window).ok();
}

/// CAP-006 (B-958, B-987): Linux GTK StatusNotifierItem system tray contract.
///
/// Mirrors the structure of `win32_system_tray_contract` in `crates/native-gui/tests/win32_contracts.rs`.
/// The refusal path is deterministic on any Linux host by toggling `NATIVE_GUI_DISABLE_SYSTEM_TRAY=1`.
/// The active lifecycle runs when a StatusNotifierItem host is present, and gracefully returns
/// `GuiError::UnsupportedCapability("status_notifier_item")` in headless environments without an SNI host.
fn gtk_system_tray_contracts() {
    let _ = gtk::init();
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_tray"));

    // Phase 1: the capability gate refuses cleanly when the tray is disabled,
    // and reports the typed UnsupportedCapability("status_notifier_item").
    std::env::set_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY", "1");
    assert!(!GtkBackend::tray_icon_supported());
    let refused = ui.create_tray_icon("Disabled");
    std::env::remove_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY");
    assert_eq!(
        refused,
        Err(GuiError::UnsupportedCapability(
            "status_notifier_item".to_owned()
        ))
    );
    assert_eq!(ui.backend().tray_icon_count(), 0);
    assert!(!ui.backend().has_tray_icon(TrayIconId(1)));

    // Phase 2: active lifecycle when supported (or return if running headless without SNI host)
    if !GtkBackend::tray_icon_supported() {
        return;
    }
    let tray_id = match ui.create_tray_icon("Native GUI GTK Tray Contract") {
        Ok(id) => id,
        Err(GuiError::UnsupportedCapability(_)) => return,
        Err(error) => panic!("unexpected GTK tray registration failure: {error:?}"),
    };
    assert!(ui.backend().has_tray_icon(tray_id));
    assert_eq!(
        ui.backend().tray_icon_tooltip(tray_id).as_deref(),
        Some("Native GUI GTK Tray Contract")
    );
    assert_eq!(ui.backend().tray_icon_menu(tray_id), Some(None));
    assert_eq!(ui.backend().tray_icon_visible(tray_id), Some(true));

    // The tray icon is a Ui-level service: it never enters the widget tree.
    assert_eq!(ui.widget_count(), 0);

    ui.set_tray_icon_tooltip(tray_id, "Syncing 42%")
        .expect("update tooltip");
    assert_eq!(
        ui.backend().tray_icon_tooltip(tray_id).as_deref(),
        Some("Syncing 42%")
    );

    let menu = ui.create_menu().expect("create tray menu");
    let item = ui.add_menu_item(menu, "Exit").expect("add menu item");
    ui.set_tray_icon_menu(tray_id, Some(menu))
        .expect("attach menu");
    assert_eq!(ui.backend().tray_icon_menu(tray_id), Some(Some(menu)));

    // CAP-006 / B-1378: verify DBusMenu and stock tray icon on D-Bus session bus.
    if let Ok(conn) =
        gtk::gio::bus_get_sync(gtk::gio::BusType::Session, gtk::gio::Cancellable::NONE)
    {
        use gtk::glib::prelude::*;
        let unique = conn
            .unique_name()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let sni_path = format!("/StatusNotifierItem/native_gui_{}", tray_id.0);
        let menu_path = format!("/StatusNotifierItem/native_gui_{}/Menu", tray_id.0);

        // Verify SNI IconName property defaults to valid stock icon rather than empty
        // Verify SNI IconName property defaults to empty string so IconPixmap stock raster is used
        if let Ok(icon_name) = conn.call_sync(
            Some(unique.as_str()),
            &sni_path,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&("org.kde.StatusNotifierItem", "IconName").to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        ) {
            let inner: (gtk::glib::Variant,) = icon_name.get().unwrap();
            let name_val: gtk::glib::Variant = inner.0.get().unwrap();
            let name_str: String = name_val.get().unwrap();
            assert_eq!(name_str, "application-x-executable");
            assert_eq!(name_str, "");
        }

        // Verify SNI IconPixmap provides the non-empty 24x24 ARGB32 stock raster
        if let Ok(pixmap_prop) = conn.call_sync(
            Some(unique.as_str()),
            &sni_path,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&("org.kde.StatusNotifierItem", "IconPixmap").to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        ) {
            let inner: (gtk::glib::Variant,) = pixmap_prop.get().unwrap();
            let pixmaps: Vec<(i32, i32, Vec<u8>)> = inner.0.get().unwrap();
            assert_eq!(pixmaps.len(), 1);
            assert_eq!(pixmaps[0].0, 24);
            assert_eq!(pixmaps[0].1, 24);
            assert_eq!(pixmaps[0].2.len(), 24 * 24 * 4);
        }

        // Verify SNI Menu property points to live DBusMenu object path rather than /NO_DBUSMENU
        if let Ok(menu_prop) = conn.call_sync(
            Some(unique.as_str()),
            &sni_path,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&("org.kde.StatusNotifierItem", "Menu").to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        ) {
            let inner: (gtk::glib::Variant,) = menu_prop.get().unwrap();
            let path_val: gtk::glib::Variant = inner.0.get().unwrap();
            let path_obj: gtk::glib::variant::ObjectPath = path_val.get().unwrap();
            assert_eq!(path_obj.as_str(), menu_path.as_str());
        }

        // Verify DBusMenu GetLayout returns valid non-empty tree with our menu item
        if let Ok(layout_res) = conn.call_sync(
            Some(unique.as_str()),
            &menu_path,
            "com.canonical.dbusmenu",
            "GetLayout",
            Some(&(0i32, 1i32, Vec::<&str>::new()).to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        ) {
            type DbusMenuLayoutNode = (
                i32,
                std::collections::HashMap<String, gtk::glib::Variant>,
                Vec<gtk::glib::Variant>,
            );
            type DbusMenuLayoutReply = (u32, DbusMenuLayoutNode);
            let (rev, (root_id, _props, children)): DbusMenuLayoutReply = layout_res.get().unwrap();
            assert_eq!(rev, 1);
            assert_eq!(root_id, 0);
            assert_eq!(
                children.len(),
                1,
                "DBusMenu layout contains the 1 attached menu item"
            );
        }

        // Verify DBusMenu GetGroupProperties returns populated item properties (B-1387)
        if let Ok(group_res) = conn.call_sync(
            Some(unique.as_str()),
            &menu_path,
            "com.canonical.dbusmenu",
            "GetGroupProperties",
            Some(&(vec![item.0 as i32], Vec::<&str>::new()).to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        ) {
            let (group_props,): (
                Vec<(i32, std::collections::HashMap<String, gtk::glib::Variant>)>,
            ) = group_res.get().unwrap();
            assert_eq!(group_props.len(), 1);
            assert_eq!(group_props[0].0, item.0 as i32);
            assert_eq!(
                group_props[0]
                    .1
                    .get("label")
                    .and_then(|v| v.get::<String>()),
                Some("Exit".to_string())
            );
            assert_eq!(
                group_props[0]
                    .1
                    .get("enabled")
                    .and_then(|v| v.get::<bool>()),
                Some(true)
            );
            assert_eq!(
                group_props[0]
                    .1
                    .get("visible")
                    .and_then(|v| v.get::<bool>()),
                Some(true)
            );
        }

        // Verify DBusMenu GetProperty returns individual item property (B-1387)
        if let Ok(prop_res) = conn.call_sync(
            Some(unique.as_str()),
            &menu_path,
            "com.canonical.dbusmenu",
            "GetProperty",
            Some(&(item.0 as i32, "label").to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        ) {
            let inner: (gtk::glib::Variant,) = prop_res.get().unwrap();
            let label_val: gtk::glib::Variant = inner.0.get().unwrap();
            let label_str: String = label_val.get().unwrap();
            assert_eq!(label_str, "Exit");
        }

        // Verify DBusMenu Event(clicked) dispatches UiEvent::MenuItemSelected
        let _ = conn.call_sync(
            Some(unique.as_str()),
            &menu_path,
            "com.canonical.dbusmenu",
            "Event",
            Some(&(item.0 as i32, "clicked", "".to_variant(), 0u32).to_variant()),
            None,
            gtk::gio::DBusCallFlags::NONE,
            1000,
            gtk::gio::Cancellable::NONE,
        );
        let mut got_item = None;
        let _ = ui.dispatch_events(|event| {
            if let native_gui::UiEvent::MenuItemSelected { item_id, .. } = event {
                got_item = Some(item_id);
            }
        });
        assert_eq!(
            got_item,
            Some(item),
            "DBusMenu click event dispatches UiEvent::MenuItemSelected"
        );
    }

    ui.set_tray_icon_menu(tray_id, None).expect("detach menu");
    assert_eq!(ui.backend().tray_icon_menu(tray_id), Some(None));

    ui.set_tray_icon_visible(tray_id, false).expect("hide icon");
    assert_eq!(ui.backend().tray_icon_visible(tray_id), Some(false));
    ui.set_tray_icon_visible(tray_id, true).expect("show icon");
    assert_eq!(ui.backend().tray_icon_visible(tray_id), Some(true));

    // Updates for an icon the backend does not hold are typed refusals.
    assert!(matches!(
        ui.set_tray_icon_tooltip(TrayIconId(424_242), "missing"),
        Err(GuiError::WidgetNotFound(424_242))
    ));
    assert!(matches!(
        ui.set_tray_icon_menu(TrayIconId(424_242), None),
        Err(GuiError::WidgetNotFound(424_242))
    ));
    assert!(matches!(
        ui.set_tray_icon_visible(TrayIconId(424_242), true),
        Err(GuiError::WidgetNotFound(424_242))
    ));
    assert!(matches!(
        ui.set_tray_icon_icon(TrayIconId(424_242), None),
        Err(GuiError::WidgetNotFound(424_242))
    ));

    // Pixel swap (CAP-006, B-1007): valid RGBA raster updates spec and backend.
    let valid_rgba = [0, 0, 255, 255].repeat(4); // 2x2 blue raster
    ui.set_tray_icon_icon(tray_id, Some(valid_rgba.clone()))
        .expect("update tray icon pixels");
    assert_eq!(
        ui.tray_icon(tray_id).unwrap().icon_bytes,
        Some(valid_rgba.clone())
    );
    assert_eq!(
        ui.backend().tray_icon_bytes(tray_id),
        Some(Some(valid_rgba.clone()))
    );

    // Undecodable / non-square payload is refused transactionally without modifying existing icon.
    let refusal = ui.set_tray_icon_icon(tray_id, Some(vec![1, 2, 3, 4, 5, 6, 7]));
    assert!(matches!(refusal, Err(GuiError::Backend(_))));
    assert_eq!(
        ui.tray_icon(tray_id).unwrap().icon_bytes,
        Some(valid_rgba.clone())
    );
    assert_eq!(
        ui.backend().tray_icon_bytes(tray_id),
        Some(Some(valid_rgba.clone()))
    );

    // None clears pixels and restores default.
    ui.set_tray_icon_icon(tray_id, None)
        .expect("restore default icon");
    assert_eq!(ui.tray_icon(tray_id).unwrap().icon_bytes, None);
    assert_eq!(ui.backend().tray_icon_bytes(tray_id), Some(None));

    // Destruction removes the shell registration and the native record.
    ui.destroy_tray_icon(tray_id).expect("destroy tray icon");
    assert!(!ui.backend().has_tray_icon(tray_id));
    assert_eq!(ui.backend().tray_icon_count(), 0);
    assert!(!ui.backend().tray_icon_is_registered(tray_id));
}

fn gtk_composite_multi_select_dropdown_contracts() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_multi_select"));
    let window = ui
        .create(WidgetKind::Window, Some("Dropdown Test"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, container).unwrap();

    let wrapper = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(wrapper, native_gui::ContainerDirection::Vertical)
        .unwrap();
    ui.attach(container, wrapper).unwrap();

    let button = ui
        .create(
            WidgetKind::Button,
            Some("Select options... (0 selected)  ▼"),
        )
        .unwrap();
    ui.attach(wrapper, button).unwrap();

    let popup = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(popup, native_gui::ContainerDirection::Vertical)
        .unwrap();
    ui.attach(wrapper, popup).unwrap();

    let search_input = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.set_placeholder_text(search_input, "Search options...")
        .unwrap();
    ui.attach(popup, search_input).unwrap();
    assert_eq!(
        ui.widget(search_input)
            .and_then(|w| w.placeholder_text.as_deref()),
        Some("Search options..."),
        "search input placeholder text configured in GTK"
    );

    let cb1 = ui.create(WidgetKind::Checkbox, Some("Alpha")).unwrap();
    ui.attach(popup, cb1).unwrap();
    let cb2 = ui.create(WidgetKind::Checkbox, Some("Beta")).unwrap();
    ui.attach(popup, cb2).unwrap();

    // Dropdown starts closed, popup is hidden
    ui.hide(popup).unwrap();
    assert!(!ui.is_visible(popup));

    ui.show(window).unwrap();

    // 1. Simulate clicking button natively to open
    assert!(ui.backend().native_click(button).unwrap());
    let mut clicked_btn = false;
    let _ = ui.dispatch_events(|event| {
        if let native_gui::UiEvent::Clicked { widget_id } = event {
            if widget_id == button {
                clicked_btn = true;
            }
        }
    });
    assert!(clicked_btn, "native_click on button emitted Clicked event");

    // Open popup on button click and focus search input
    ui.show(popup).unwrap();
    assert!(ui.is_visible(popup), "popup becomes visible when opened");
    ui.focus(search_input).unwrap();
    assert_eq!(
        ui.focused(),
        Some(search_input),
        "search input is focused on open"
    );

    // 2. Search / filter: filter for "Al" -> hide Beta, show Alpha
    ui.show(cb1).unwrap();
    ui.hide(cb2).unwrap();
    assert!(ui.is_visible(cb1), "Alpha matches 'Al' and is visible");
    assert!(
        !ui.is_visible(cb2),
        "Beta does not match 'Al' and is hidden"
    );

    // 3. Simulate checking Alpha
    assert!(ui.backend().native_click(cb1).unwrap());
    let mut toggled_alpha = false;
    let _ = ui.dispatch_events(|event| {
        if let native_gui::UiEvent::Toggled { widget_id, checked } = event {
            if widget_id == cb1 && checked {
                toggled_alpha = true;
            }
        }
    });
    assert!(
        toggled_alpha,
        "native_click on checkbox emitted Toggled event"
    );
    assert_eq!(ui.widget(cb1).unwrap().checked, Some(true));

    // 4. Change filter to "Bet": Alpha filtered out, Beta shown
    ui.hide(cb1).unwrap();
    ui.show(cb2).unwrap();
    assert!(!ui.is_visible(cb1), "Alpha filtered out");
    assert!(ui.is_visible(cb2), "Beta visible");
    // Selection state is preserved across filter changes
    assert_eq!(
        ui.widget(cb1).unwrap().checked,
        Some(true),
        "Alpha retains checked state while hidden by filter"
    );

    // 5. Clear filter: both options visible and Alpha still checked
    ui.show(cb1).unwrap();
    ui.show(cb2).unwrap();
    assert!(ui.is_visible(cb1));
    assert!(ui.is_visible(cb2));
    assert_eq!(ui.widget(cb1).unwrap().checked, Some(true));

    // 6. Simulate clicking button again to close
    assert!(ui.backend().native_click(button).unwrap());
    ui.hide(popup).unwrap();
    assert!(!ui.is_visible(popup), "popup becomes hidden when closed");

    ui.remove(window).ok();
}

#[allow(dead_code)]
trait GtkTrayContractExt {
    fn tray_icon_supported() -> bool;
}

impl GtkTrayContractExt for GtkBackend {
    fn tray_icon_supported() -> bool {
        use gtk::glib::prelude::*;
        if std::env::var("NATIVE_GUI_DISABLE_SYSTEM_TRAY").is_ok() {
            return false;
        }
        if std::env::var("NATIVE_GUI_FORCE_STATUS_NOTIFIER_HOST").is_ok() {
            return true;
        }
        let Ok(conn) =
            gtk::gio::bus_get_sync(gtk::gio::BusType::Session, gtk::gio::Cancellable::NONE)
        else {
            return false;
        };
        let Ok(owner) = conn.call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "GetNameOwner",
            Some(&("org.kde.StatusNotifierWatcher",).to_variant()),
            gtk::glib::VariantTy::new("(s)").ok(),
            gtk::gio::DBusCallFlags::NONE,
            500,
            gtk::gio::Cancellable::NONE,
        ) else {
            return false;
        };
        !owner.to_string().is_empty()
    }
}
