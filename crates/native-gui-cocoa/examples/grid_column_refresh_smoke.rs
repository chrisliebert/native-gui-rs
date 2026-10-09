//! Main-thread regression for changing the column count of a live Cocoa grid.

#[cfg(target_os = "macos")]
fn main() {
    use native_gui_cocoa::MacosBackend;
    use native_gui_core::{Ui, WidgetKind};

    let mut ui = Ui::new(MacosBackend::new().expect("create Cocoa backend"));
    let grid = ui.create(WidgetKind::DataGrid, None).expect("create grid");
    let mut readbacks = Vec::new();

    for columns in [6, 4, 1, 6, 0, 4] {
        let rows: Vec<Vec<String>> = (0..3)
            .map(|row| (0..columns).map(|col| format!("{row}:{col}")).collect())
            .collect();
        ui.set_data_grid_rows(grid, &rows)
            .expect("replace grid rows");
        let native_columns = columns.max(1);
        let cell = ui
            .backend()
            .native_grid_cell_contract(grid, 0, native_columns - 1)
            .expect("native grid cell");
        assert!(
            cell.single_line,
            "fixed-height grid cells must stay on one line"
        );
        assert!(!cell.wraps, "wrapped text must not disappear below the row");
        assert!(cell.truncates_tail, "overflow must show a tail ellipsis");
        readbacks.push((
            columns,
            ui.backend().native_row_count(grid),
            ui.backend()
                .native_grid_cell_contract(grid, 0, native_columns - 1)
                .is_some(),
            ui.backend()
                .native_grid_cell_contract(grid, 0, native_columns)
                .is_none(),
        ));
    }

    for (columns, rows, last_exists, old_removed) in readbacks {
        assert_eq!(
            rows,
            Some(3),
            "row count after {columns}-column replacement"
        );
        assert!(last_exists, "last column must exist after replacement");
        assert!(old_removed, "old columns must not survive replacement");
        println!("PASS native grid refresh to {columns} columns");
    }

    ui.remove(grid).expect("remove grid");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("grid_column_refresh_smoke requires macOS");
}
