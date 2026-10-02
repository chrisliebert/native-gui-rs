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
    let refusal = ui.set_value_range(button, 0, 100);
    assert!(
        matches!(refusal, Err(GuiError::UnsupportedWidget(_))),
        "GTK must reject invalid properties transactionally"
    );

    // Validated ranges: setting a bad range on a slider.
    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let range_err = ui.set_value_range(slider, 100, 0); // min > max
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
}
