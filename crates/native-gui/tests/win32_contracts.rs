#![cfg(all(target_os = "windows", feature = "windows-backend"))]

use native_gui::backend::windows_win32::Win32Backend;
use native_gui::{GuiError, Ui, WidgetKind};

#[cfg(feature = "e2e")]
#[test]
fn e2e_win32_button_uses_native_click_and_refuses_unmapped_actions() {
    use native_gui::e2e::{Capability, Driver, InputMode, Locator, Operation, WaitOptions};
    use native_gui::{Backend, LoopFlow, UiEvent};
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    let mut ui = Ui::new(Win32Backend::new("native_gui.e2e.win32").unwrap());
    let window = ui.create(WidgetKind::Window, Some("Native E2E")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Click")).unwrap();
    ui.attach(window, button).unwrap();
    ui.set_size(button, 100, 40).unwrap();
    ui.show(window).unwrap();
    let clicks = Rc::new(Cell::new(0));
    let seen = Rc::clone(&clicks);
    let mut driver = Driver::new(ui, move |_ui: &mut Ui<Win32Backend>, event| {
        if matches!(event, UiEvent::Clicked { widget_id } if widget_id == button) {
            seen.set(seen.get() + 1);
        }
        Ok(LoopFlow::Continue)
    });
    let element = driver.expect_one(&Locator::id(button)).unwrap();
    assert_eq!(
        driver.capability(&element, Operation::Click).unwrap(),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert_eq!(
        driver
            .ui_mut()
            .backend_mut()
            .e2e_type_text(button, "not inserted"),
        Err(GuiError::UnsupportedWidget("e2e.type_text"))
    );
    element.click(&mut driver).unwrap();
    driver
        .wait_until(WaitOptions::new(Duration::from_secs(1)), |_| {
            Ok(clicks.get() == 1)
        })
        .unwrap();
    driver = driver.with_input_mode(InputMode::HardwareNative);
    assert_eq!(
        element.click(&mut driver),
        Err(GuiError::UnsupportedWidget("e2e.click"))
    );
    assert_eq!(clicks.get(), 1);
    driver.ui_mut().remove(window).unwrap();
}

/// THEOREM-001b (B-529): Win32 native contract verification.
///
/// Asserts that the Win32 backend honors the refusal taxonomy and tree invariants
/// without crashing or corrupting the OS native record. Shared logic is exhaustively
/// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
/// native surface only.
#[test]
fn win32_native_contract_invariants() {
    let mut ui = Ui::new(
        Win32Backend::new("com.native_gui.tests.win32_contracts")
            .expect("initialize Win32 backend"),
    );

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
        "Win32 must reject invalid properties transactionally"
    );

    // Validated ranges: setting a bad range on a slider.
    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let range_err = ui.set_range(slider, 100, 0); // min > max
    assert!(
        matches!(range_err, Err(GuiError::Backend(_))),
        "Win32 must reject inverted ranges"
    );

    // 2. Tree Invariants (attach/reparent, cycles)
    let cycle_err = ui.attach(button, window);
    assert!(cycle_err.is_err(), "Win32 must reject cycle attachments");

    // 3. Remove Cascade
    // Dropping the root container should cascade through Win32 handles.
    assert_eq!(ui.widget_count(), 4);
    ui.remove(window).expect("remove root window");
    assert_eq!(
        ui.widget_count(),
        1,
        "Remove cascade must leave only the slider in the native record"
    );
}

/// CAP-006 (B-979): Win32 system tray contract.
///
/// The phases that touch the shell are host-gated (a Windows host without a
/// notification area must refuse, not panic); the capability gate and the
/// icon-byte validation are deterministic on any Windows host.
#[test]
fn win32_system_tray_contract() {
    use native_gui::{Backend, TrayIconId, TrayIconSpec};

    let mut ui = Ui::new(
        Win32Backend::new("com.native_gui.tests.win32_tray").expect("initialize Win32 backend"),
    );

    // Phase 1: the capability gate refuses cleanly when the tray is disabled,
    // and reports the same typed error name the GTK backend uses for its gate.
    std::env::set_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY", "1");
    assert!(!Win32Backend::tray_icon_supported());
    let refused = ui.create_tray_icon("Disabled");
    std::env::remove_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY");
    assert_eq!(
        refused,
        Err(GuiError::UnsupportedCapability(
            "shell_notify_icon".to_owned()
        ))
    );
    assert_eq!(ui.backend().tray_icon_count(), 0);
    assert!(!ui.backend().has_tray_icon(TrayIconId(1)));

    // Phase 2: raw icon bytes that are not a whole square of RGBA8 pixels are
    // rejected with the contract's typed dimension error, before any shell
    // call is made. The capability override keeps this phase independent of a
    // running notification area.
    std::env::set_var("NATIVE_GUI_FORCE_SYSTEM_TRAY", "1");
    let invalid_icon = TrayIconSpec::new(TrayIconId(7), "bytes").with_icon_bytes(vec![1, 2, 3]);
    assert_eq!(
        ui.backend_mut().create_tray_icon(&invalid_icon),
        Err(GuiError::Backend("Invalid tray icon dimensions".to_owned()))
    );
    assert_eq!(ui.backend().tray_icon_count(), 0);
    std::env::remove_var("NATIVE_GUI_FORCE_SYSTEM_TRAY");

    // Phase 3: on a host with a notification area, the full lifecycle mirrors
    // the shared Ui spec into the native record. A shell-less host is allowed
    // to refuse; the probe and the call never disagree about the error type.
    if !Win32Backend::tray_icon_supported() {
        return;
    }
    let tray_id = match ui.create_tray_icon("Native GUI Tray Contract") {
        Ok(id) => id,
        Err(GuiError::UnsupportedCapability(_)) => return,
        Err(error) => panic!("unexpected tray registration failure: {error:?}"),
    };
    assert!(ui.backend().has_tray_icon(tray_id));
    assert_eq!(
        ui.backend().tray_icon_tooltip(tray_id).as_deref(),
        Some("Native GUI Tray Contract")
    );
    assert_eq!(ui.backend().tray_icon_menu(tray_id), Some(None));
    assert_eq!(ui.backend().tray_icon_visible(tray_id), Some(true));
    assert!(ui.backend().tray_icon_is_registered(tray_id));

    // The tray icon is a Ui-level service: it never enters the widget tree.
    assert_eq!(ui.widget_count(), 0);

    ui.set_tray_icon_tooltip(tray_id, "Syncing 42%")
        .expect("update tooltip");
    assert_eq!(
        ui.backend().tray_icon_tooltip(tray_id).as_deref(),
        Some("Syncing 42%")
    );

    let menu = ui.create_menu().expect("create tray menu");
    let _item = ui.add_menu_item(menu, "Exit").expect("add menu item");
    ui.set_tray_icon_menu(tray_id, Some(menu))
        .expect("attach menu");
    assert_eq!(ui.backend().tray_icon_menu(tray_id), Some(Some(menu)));
    ui.set_tray_icon_menu(tray_id, None).expect("detach menu");
    assert_eq!(ui.backend().tray_icon_menu(tray_id), Some(None));

    ui.set_tray_icon_visible(tray_id, false).expect("hide icon");
    assert_eq!(ui.backend().tray_icon_visible(tray_id), Some(false));
    ui.set_tray_icon_visible(tray_id, true).expect("show icon");
    assert_eq!(ui.backend().tray_icon_visible(tray_id), Some(true));

    // Updates for an icon the backend does not hold are typed refusals, the
    // same shape the GTK backend reports.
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

    // None clears pixels and restores the platform default icon.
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

#[test]
fn win32_color_and_font_dialog_contracts() {
    use native_gui::pickers::{ColorDialogData, FontDescriptor, FontDialogData, Rgba};

    let mut ui = Ui::new(
        Win32Backend::new("com.native_gui.tests.win32_dialogs").expect("initialize Win32 backend"),
    );
    let window = ui.create(WidgetKind::Window, Some("Pickers")).unwrap();
    let color_dlg = ui
        .create(WidgetKind::ColorDialog, Some("Select Color..."))
        .unwrap();
    let font_dlg = ui
        .create(WidgetKind::FontDialog, Some("Select Font..."))
        .unwrap();
    let button = ui.create(WidgetKind::Button, Some("Button")).unwrap();

    ui.attach(window, color_dlg).unwrap();
    ui.attach(window, font_dlg).unwrap();
    ui.attach(window, button).unwrap();

    // Verify properties can be set on dialog widgets
    let color_data = ColorDialogData::new(Rgba::new(255, 0, 0, 255));
    assert!(ui.set_color_dialog_data(color_dlg, color_data).is_ok());

    let font_data = FontDialogData::new(FontDescriptor::new("Segoe UI", 11.0));
    assert!(ui.set_font_dialog_data(font_dlg, font_data).is_ok());

    // Verify non-matching widgets reject with UnsupportedWidget
    assert!(matches!(
        ui.set_color_dialog_data(button, ColorDialogData::default()),
        Err(GuiError::UnsupportedWidget(_))
    ));
    assert!(matches!(
        ui.set_font_dialog_data(
            button,
            FontDialogData::new(FontDescriptor::new("Segoe UI", 11.0))
        ),
        Err(GuiError::UnsupportedWidget(_))
    ));

    // Verify missing widget returns WidgetNotFound
    assert!(matches!(
        ui.set_color_dialog_data(native_gui::WidgetId(99999), ColorDialogData::default()),
        Err(GuiError::WidgetNotFound(99999))
    ));
}

/// B-1518: Win32 native drag session lifecycle and event ordering contract.
#[test]
fn win32_drag_and_drop_session_contracts_b1518() {
    use native_gui::declarative::{
        Button, Container, DeclarativeUi, TextArea, Window as DeclarativeWindow,
    };
    use native_gui::{
        DragPayload, DragPayloadKind, DragSessionId, DragSourceOptions, DragTargetOptions,
        DropCancelReason, DropEffect, UiEvent, WidgetId,
    };

    let mut ui = Ui::new(
        Win32Backend::new(&format!(
            "dev.native_gui.tests.win32_drag_session.t{}",
            std::process::id()
        ))
        .expect("initialize Win32 backend"),
    );

    // 1. Verify capabilities reported by Win32Backend through Ui
    let caps = ui.drag_capabilities();
    assert!(caps.text, "Win32 must report text drag capability");
    assert!(
        caps.custom_mime,
        "Win32 must report custom MIME drag capability"
    );
    assert!(
        caps.drop_feedback,
        "Win32 must report drop feedback capability"
    );
    assert!(
        !caps.preview,
        "Win32 preview remains false until typed image resources"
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

    // 3. Drive drag session through Win32Backend programmatic bridge
    let session = ui
        .backend_mut()
        .win32_drag_begin(button_id)
        .expect("start Win32 drag session");
    assert_eq!(session, DragSessionId(1));

    let entered = ui
        .backend_mut()
        .win32_drag_enter(session, text_area_id, (10, 20))
        .expect("enter target");
    assert!(entered);

    let moved = ui
        .backend_mut()
        .win32_drag_motion(session, text_area_id, (15, 25));
    assert!(moved);

    let dropped = ui
        .backend_mut()
        .win32_drag_drop(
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
    while let Ok(Some(ev)) = ui.poll_event() {
        assert!(
            !matches!(
                ev,
                UiEvent::DragSessionStarted { .. }
                    | UiEvent::DragEntered { .. }
                    | UiEvent::DragMoved { .. }
                    | UiEvent::DragExited { .. }
                    | UiEvent::DragDropped { .. }
                    | UiEvent::DragCancelled { .. }
            ),
            "unexpected drag event after drop: {ev:?}"
        );
    }

    // 5. Test removal cancellation
    let session2 = ui
        .backend_mut()
        .win32_drag_begin(button_id)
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

    ui.remove(text_area_id).ok();
    ui.remove(window_id).ok();
}
