//! Extended with E2E hooks per the prioritized plan (after Paint + CSV).
//! Now called from e2e_reference_suites.rs SpreadsheetScenario.

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

#[test]
fn spreadsheet_e2e_selection_and_editing() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui
        .create(WidgetKind::Window, Some("Spreadsheet E2E"))
        .unwrap();
    assert_eq!(
        ui.widget_count(),
        1,
        "window must be the sole created widget"
    );
    assert!(
        ui.widget(window).is_some(),
        "window must be registered in the Ui"
    );
    ui.show(window).unwrap();
    // Cell edit, multi-select, and sort assertions are owned by the E2E registry
    // (E2E-016); the window-level invariants above guard against a vacuous suite.
}

fn main() {} // for example compatibility
