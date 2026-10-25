//! Dogfood report #6 and #7: typed ComboBox items and a DataGrid column API
//! that keeps the header out of the data indices.
#![cfg(feature = "mock")]

use native_gui::backend::mock::MockBackend;
use native_gui::prelude::*;
use native_gui::ColumnSpec;

#[test]
fn combo_box_items_are_a_slice() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let combo = ui.create_combo_box(&["Wishlist", "Applied", "Offer"])?;
    assert_eq!(ui.items(combo)?, vec!["Wishlist", "Applied", "Offer"]);
    // The legacy creation form still works and reads back the same way.
    let legacy = ui.create(WidgetKind::ComboBox, Some("A|B"))?;
    assert_eq!(ui.items(legacy)?, vec!["A", "B"]);

    ui.set_selected_index(combo, 2)?;
    ui.set_items(combo, &["Wishlist", "Applied", "Offer", "Rejected"])?;
    assert_eq!(ui.items(combo)?.len(), 4);
    assert_eq!(
        ui.selected_index(combo)?,
        Some(2),
        "index kept while in range"
    );
    ui.set_items(combo, &["Only"])?;
    assert_eq!(
        ui.selected_index(combo)?,
        Some(0),
        "falls back to the first option"
    );
    assert_eq!(ui.poll_event()?, None, "replacing items is silent");

    assert!(
        ui.create_combo_box(&["a|b"]).is_err(),
        "'|' is rejected, not split"
    );
    assert!(
        ui.set_items(combo, &[" "]).is_err(),
        "empty items are rejected"
    );
    Ok(())
}

#[test]
fn set_items_forwards_to_list_widgets() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let list = ui.create(WidgetKind::DataList, None)?;
    ui.set_items(list, &["one", "two"])?;
    assert_eq!(ui.items(list)?, vec!["one", "two"]);
    let label = ui.create(WidgetKind::Label, Some("x"))?;
    assert!(ui.set_items(label, &["nope"]).is_err());
    Ok(())
}

#[test]
fn data_grid_columns_keep_the_header_out_of_data_indices() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None)?;
    ui.set_data_grid_columns(
        grid,
        &[
            ColumnSpec::new("#").with_width(40),
            ColumnSpec::new("Position"),
        ],
    )?;
    ui.set_data_grid_data_rows(
        grid,
        &[
            vec!["1".into(), "Acme".into()],
            vec!["2".into(), "Globex".into()],
        ],
    )?;
    let native = &ui.widget(grid).expect("grid").data_grid_rows;
    assert_eq!(native[0], vec!["#".to_owned(), "Position".to_owned()]);
    assert_eq!(native[1][1], "Acme");
    assert_eq!(native.len(), 3);
    assert_eq!(ui.data_grid_columns(grid).len(), 2);

    // Event rows are raw (header = 0); map them back to data rows.
    assert_eq!(ui.data_grid_data_row(grid, 0), None);
    assert_eq!(ui.data_grid_data_row(grid, 2), Some(1));

    // Column changes re-render the stored data under the new header.
    ui.set_data_grid_columns(grid, &[ColumnSpec::new("No."), ColumnSpec::new("Job")])?;
    let native = &ui.widget(grid).expect("grid").data_grid_rows;
    assert_eq!(native[0][1], "Job");
    assert_eq!(native[2][1], "Globex");

    // Whole-row highlight in one call (header-aware).
    ui.select_data_grid_row(grid, Some(1))?;
    // Removing the columns drops the header row.
    ui.set_data_grid_columns(grid, &[])?;
    assert_eq!(ui.widget(grid).expect("grid").data_grid_rows.len(), 2);
    assert_eq!(ui.data_grid_data_row(grid, 0), Some(0));
    Ok(())
}
