//! Headless walkthrough for the spreadsheet example pair (GRID-001).
//!
//! Drives the shared `Sheet` model through the same `UiEvent`s the native twin
//! consumes and asserts the commit / cancel / read-only / derived-cell rules.

#[path = "common/spreadsheet_core.rs"]
mod spreadsheet_core;

use native_gui::backend::mock::MockBackend;
use native_gui::widgets::{DataGridModel, GridCellEditor};
use native_gui::{Backend, Ui, UiEvent, WidgetKind};
use spreadsheet_core::{
    EditOutcome, Sheet, COL_COUNT, COL_ITEM, COL_PRICE, COL_QTY, COL_TAXABLE, COL_TOTAL,
};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Spreadsheet"))
        .expect("window should be created");
    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("grid should be created");
    let status = ui
        .create(WidgetKind::Label, Some("ready"))
        .expect("status label should be created");
    ui.attach(window, grid).expect("grid attaches");
    ui.attach(window, status).expect("status label attaches");

    let mut sheet = Sheet::sample();
    // The backend owns a rendering copy of the model for the inline editors;
    // `MockBackend` validates the call without retaining the model, so this
    // walkthrough drives the app-side copy directly (the native twin applies
    // the same edits from the finished events).
    ui.set_data_grid_model(grid, Box::new(sheet.clone()))
        .expect("grid model should be accepted");
    for (col, width) in [
        (COL_ITEM, 220),
        (COL_QTY, 60),
        (COL_PRICE, 90),
        (COL_TAXABLE, 80),
        (COL_TOTAL, 100),
    ] {
        ui.set_data_grid_col_width(grid, col, width)
            .expect("column width");
    }

    let mut scenarios = 0;

    // 1. Model contract: header row, data rows, computed totals row.
    scenarios += 1;
    assert_eq!(sheet.row_count(), 6, "header + 4 data rows + totals");
    assert_eq!(sheet.col_count(), COL_COUNT);
    assert_eq!(sheet.cell_text(0, COL_ITEM), "Item");
    assert_eq!(
        sheet.cell_text(sheet.row_count() - 1, COL_TOTAL),
        format!("{:.2}", sheet.grand_total())
    );

    // 2. Editors and formatting come from the model per column role.
    scenarios += 1;
    assert!(sheet.get_attr(0, COL_ITEM).expect("header attr").font_bold);
    assert!(matches!(
        sheet.get_editor(1, COL_QTY),
        Some(GridCellEditor::Number { .. })
    ));
    assert_eq!(sheet.get_editor(1, COL_TOTAL), None, "totals stay computed");

    // 3. Enter commits a quantity; the derived cells and status follow.
    scenarios += 1;
    ui.backend_mut()
        .push_event(UiEvent::GridCellEditingFinished {
            widget_id: grid,
            row: 1,
            col: COL_QTY,
            new_value: "5".to_owned(),
        });
    match ui.poll_event().expect("event should dispatch") {
        Some(UiEvent::GridCellEditingFinished {
            row,
            col,
            new_value,
            ..
        }) => {
            assert!(sheet.apply_edit(row, col, &new_value).committed());
        }
        other => panic!("expected GridCellEditingFinished, got {other:?}"),
    }
    assert_eq!(sheet.items()[0].qty, 5);
    ui.set_text(status, sheet.message()).expect("status update");
    assert!(ui
        .widget(status)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
        .contains("Committed 5 to B2"));

    // 4. An invalid commit is rejected and leaves the stored value alone.
    scenarios += 1;
    let outcome = sheet.apply_edit(1, COL_QTY, "0");
    assert!(
        matches!(outcome, EditOutcome::Rejected { .. }),
        "{outcome:?}"
    );
    assert_eq!(sheet.items()[0].qty, 5);
    assert!(outcome.status().contains("quantity must be"));

    // 5. Escape cancels: the editor tears down without a finished event, so
    //    starting an edit and never finishing it changes nothing.
    scenarios += 1;
    ui.backend_mut()
        .push_event(UiEvent::GridCellEditingStarted {
            widget_id: grid,
            row: 2,
            col: COL_PRICE,
        });
    match ui.poll_event().expect("event should dispatch") {
        Some(UiEvent::GridCellEditingStarted { row, col, .. }) => sheet.editing_hint(row, col),
        other => panic!("expected GridCellEditingStarted, got {other:?}"),
    }
    assert_eq!(sheet.items()[1].price, 89.50, "cancelled edit is a no-op");
    assert!(ui.poll_event().expect("queue drains").is_none());

    // 6. Totals cells and rows are read-only for commits.
    scenarios += 1;
    assert!(matches!(
        sheet.apply_edit(1, COL_TOTAL, "1"),
        EditOutcome::ReadOnly { .. }
    ));
    assert!(matches!(
        sheet.apply_edit(sheet.row_count() - 1, COL_QTY, "1"),
        EditOutcome::ReadOnly { .. }
    ));

    // 7. Prices accept currency formatting; totals keep cents exact (B-1467).
    scenarios += 1;
    assert!(sheet.apply_edit(2, COL_PRICE, "$1,234.50").committed());
    assert_eq!(sheet.items()[1].price, 1234.50);
    assert_eq!(
        sheet.cell_text(2, COL_TOTAL),
        format!("{:.2}", sheet.items()[1].total())
    );
    // B-1467: $89.50 is accepted without raw error
    assert!(sheet.apply_edit(2, COL_PRICE, "$89.50").committed());
    assert_eq!(sheet.items()[1].price, 89.50);
    // B-1467: Malformed prices are rejected with readable message, never raw float error
    for bad in ["1,5", "$1$2", "-0", "89.555"] {
        let rejected = sheet.apply_edit(2, COL_PRICE, bad);
        assert!(
            matches!(rejected, EditOutcome::Rejected { .. }),
            "expected {bad:?} to be rejected"
        );
        assert!(rejected
            .status()
            .contains("price must look like 89.50 or $1,234.50"));
        assert!(!rejected.status().contains("invalid float literal"));
    }
    // Restore $1,234.50 so subsequent scenario totals match
    assert!(sheet.apply_edit(2, COL_PRICE, "$1,234.50").committed());
    assert_eq!(sheet.items()[1].price, 1234.50);

    // 8. The boolean editor toggles the tax.
    scenarios += 1;
    let taxed = sheet.items()[0].total();
    assert!(sheet.apply_edit(1, COL_TAXABLE, "no").committed());
    assert!(!sheet.items()[0].taxable);
    assert!(sheet.items()[0].total() < taxed);

    // 9. Click and multi-selection report through the core.
    scenarios += 1;
    ui.backend_mut().push_event(UiEvent::GridCellClicked {
        widget_id: grid,
        row: 2,
        col: COL_QTY,
    });
    match ui.poll_event().expect("event should dispatch") {
        Some(UiEvent::GridCellClicked { row, col, .. }) => sheet.select_cell(row, col),
        other => panic!("expected GridCellClicked, got {other:?}"),
    }
    assert!(sheet.message().contains("B3 selected"));
    sheet.select_range(&[(2, 0), (2, 1), (2, 2)]);
    assert!(sheet.message().contains("3 cells selected"));
    assert!(sheet.message().contains("A3:C3"));
    let copied = sheet.selected_tsv().expect("selection has cells");
    ui.backend_mut()
        .set_clipboard_text(&copied)
        .expect("copy TSV");
    assert_eq!(
        ui.backend_mut().clipboard_text().expect("read clipboard"),
        Some(copied)
    );

    // 10. Activating the totals row explains that it is computed.
    scenarios += 1;
    sheet.activate_row(sheet.row_count() - 1);
    assert!(sheet.message().contains("Totals are computed"));

    ui.show(window).expect("window should be shown");
    assert_eq!(ui.backend().shown, vec![window]);
    assert_eq!(ui.widget_count(), 3);

    println!(
        "mock_spreadsheet PASS — {scenarios} scenarios, {} widgets, grand total ${:.2}",
        ui.widget_count(),
        sheet.grand_total()
    );
}
