#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use gtk4 as gtk;
use native_gui_rs::backend::linux_gtk::GtkBackend;
use native_gui_rs::declarative::{
    Button, Container, DeclarativeUi, Label, TextArea, Window as DeclarativeWindow,
};
use native_gui_rs::{AccessibleNotification, Backend, GuiError, Ui, WidgetId, WidgetKind};

fn flush_gtk_accessibility() {
    let main_loop = gtk::glib::MainLoop::new(None, false);
    let finish = main_loop.clone();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(25), move || {
        finish.quit();
    });
    main_loop.run();
}

/// THEOREM-001b (B-529): GTK native contract verification.
///
/// Asserts that the GTK backend honors the refusal taxonomy and tree invariants
/// without crashing or corrupting the OS native record. Shared logic is exhaustively
/// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
/// native surface only.
#[test]
fn gtk_native_contract_invariants() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui_rs.tests.gtk_contracts"));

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
            ],
            vec!["Review".to_owned(), "Kai".to_owned()],
        ],
    )
    .expect("install data grid rows");
    assert!(
        matches!(
            ui.set_data_grid_col_width(grid, 0, 180),
            Err(GuiError::UnsupportedCapability(capability))
                if capability == "data_grid_metrics"
        ),
        "GTK must retain its uniform 120px fallback column widths"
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
            if let native_gui_rs::UiEvent::WindowResized {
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
}
