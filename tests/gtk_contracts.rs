#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use gtk4 as gtk;
use native_gui_rs::backend::linux_gtk::GtkBackend;
use native_gui_rs::{GuiError, Ui, WidgetKind};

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

    ui.wait_event().expect("worker completion wakes GTK event loop");
    worker.join().expect("worker completes");
    assert_eq!(
        ui.widget(label).expect("label remains registered").text.as_deref(),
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
}
