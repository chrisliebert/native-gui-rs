#![cfg(all(target_os = "macos", feature = "cocoa-backend"))]

use native_gui_rs::backend::macos_cocoa::CocoaBackend;
use native_gui_rs::{GuiError, Ui, WidgetKind};

/// THEOREM-001b (B-529): Cocoa native contract verification.
///
/// Asserts that the Cocoa backend honors the refusal taxonomy and tree invariants
/// without crashing or corrupting the OS native record. Shared logic is exhaustively
/// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
/// native surface only.
#[test]
fn cocoa_native_contract_invariants() {
    let mut ui = Ui::new(CocoaBackend::new("com.native_gui_rs.tests.cocoa_contracts"));

    let window = ui.create(WidgetKind::Window, Some("Native Contracts")).expect("create window");
    let container = ui.create(WidgetKind::Container, None).expect("create container");
    let button = ui.create(WidgetKind::Button, Some("Submit")).expect("create button");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, button).expect("attach button");

    // 1. Refusal Taxonomy (transactional no-mutation on the native record)
    let refusal = ui.set_value_range(button, 0, 100);
    assert!(
        matches!(refusal, Err(GuiError::UnsupportedWidget(_))),
        "Cocoa must reject invalid properties transactionally"
    );

    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let range_err = ui.set_value_range(slider, 100, 0); // min > max
    assert!(
        matches!(range_err, Err(GuiError::Backend(_))),
        "Cocoa must reject inverted ranges"
    );

    // 2. Tree Invariants (attach/reparent, cycles)
    let cycle_err = ui.attach(button, window);
    assert!(
        cycle_err.is_err(),
        "Cocoa must reject cycle attachments"
    );

    // 3. Remove Cascade
    assert_eq!(ui.widget_count(), 4);
    ui.remove(window).expect("remove root window");
    assert_eq!(
        ui.widget_count(),
        1,
        "Remove cascade must leave only the slider in the native record"
    );
}
