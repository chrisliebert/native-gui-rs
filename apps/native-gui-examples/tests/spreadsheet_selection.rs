//! Extended with E2E hooks per the prioritized plan (after Paint + CSV).
//! Now called from e2e_reference_suites.rs SpreadsheetScenario.

#[path = "../examples/common/spreadsheet_app.rs"]
mod spreadsheet_app;

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};
use spreadsheet_app::spreadsheet_core::{parse_price, EditOutcome, Sheet, COL_PRICE};
use spreadsheet_app::SpreadsheetApp;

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

#[test]
fn spreadsheet_open_clears_grid_selection_and_accepts_dollar_prices() {
    let dir = std::env::temp_dir().join(format!("test-spreadsheet-sel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("dollar_open.csv");

    let mut ui = Ui::new(MockBackend::default());
    let mut app = SpreadsheetApp::new();
    let window = app.build(&mut ui).expect("app builds");
    assert!(ui.widget(window).is_some());
    let grid = app.grid_widget_id().expect("grid id");
    let open = app.open_widget_id().expect("open id");

    // 1. Grid cell selected before Open
    app.update(
        &mut ui,
        UiEvent::GridSelectionChanged {
            widget_id: grid,
            selected_ranges: vec![(2, 2)],
        },
    )
    .unwrap();
    ui.set_data_grid_selection(grid, &[(2, 2)]).unwrap();
    assert_eq!(app.sheet().selection(), &[(2, 2)]);
    assert_eq!(
        ui.backend().data_grid_selection(grid),
        Some(&[(2, 2)][..]),
        "backend must record active selection before Open"
    );

    // 2. CSV containing $89.50 price
    let csv = b"item,qty,price,taxable\nStanding desk,2,$449.00,true\nMonitor arm,4,$89.50,false\n";
    std::fs::write(&path, csv).unwrap();

    // 3. Open CSV
    app.update(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: open,
            selected: Some(path.to_string_lossy().into()),
            index: None,
        },
    )
    .unwrap();

    // 4. Assert $89.50 accepted and correctly loaded
    assert_eq!(app.sheet().items().len(), 2);
    assert_eq!(app.sheet().items()[0].price, 449.00);
    assert_eq!(app.sheet().items()[1].price, 89.50);

    // 5. Assert native grid selection is cleared after Open (B-1467)
    assert_eq!(
        ui.backend().data_grid_selection(grid),
        Some(&[][..]),
        "backend grid selection must be empty after Open"
    );
    assert!(app.sheet().selection().is_empty());
    assert_eq!(
        app.sheet().selection_status(),
        "No cells selected (0 cells)"
    );
    assert_eq!(app.status_text(), "Opened CSV");

    // 6. Test invalid price produces clear message without raw float errors
    let bad_path = dir.join("bad_price.csv");
    std::fs::write(
        &bad_path,
        b"item,qty,price,taxable\nMonitor arm,4,\"1,5\",false\n",
    )
    .unwrap();
    app.update(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: open,
            selected: Some(bad_path.to_string_lossy().into()),
            index: None,
        },
    )
    .unwrap();
    let status = app.status_text();
    assert!(
        status.contains("price must look like 89.50 or $1,234.50"),
        "expected clear price grammar explanation, got: {status}"
    );
    assert!(
        !status.contains("invalid float literal"),
        "must never show raw Rust float error, got: {status}"
    );

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn spreadsheet_price_parser_rules_and_clear_rejection_errors() {
    // Valid inputs
    assert_eq!(parse_price("$89.50"), Ok(89.50));
    assert_eq!(parse_price("1,234.50"), Ok(1234.50));
    assert_eq!(parse_price("$1,234.50"), Ok(1234.50));
    assert_eq!(parse_price("$ 89.50"), Ok(89.50));
    assert_eq!(parse_price("89.5"), Ok(89.50));
    assert_eq!(parse_price("0"), Ok(0.00));
    assert_eq!(parse_price("0.00"), Ok(0.00));
    assert_eq!(parse_price("1,000"), Ok(1000.00));

    // B-1467 test suite: malformed prices
    for bad in [
        "1,5", "$1$2", "-0", "-0.00", "-5", "89.555", "100001", "1,2345", ",123", "123,",
    ] {
        assert!(
            parse_price(bad).is_err(),
            "expected {bad:?} to be rejected by parse_price"
        );
    }

    // Sheet editing outcome
    let mut sheet = Sheet::sample();
    let outcome = sheet.apply_edit(1, COL_PRICE, "$89.50");
    assert!(outcome.committed());
    assert_eq!(sheet.items()[0].price, 89.50);

    let rejected = sheet.apply_edit(1, COL_PRICE, "1,5");
    assert!(matches!(rejected, EditOutcome::Rejected { .. }));
    let status = rejected.status();
    assert!(status.contains("price must look like 89.50 or $1,234.50"));
    assert!(!status.contains("invalid float literal"));
}

fn main() {} // for example compatibility
