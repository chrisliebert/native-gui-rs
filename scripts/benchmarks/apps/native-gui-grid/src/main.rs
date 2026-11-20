//! native-gui data-grid comparator (B-1650).
//!
//! One window, client area 1000x640, filled by a `WidgetKind::DataGrid`. The
//! grid's model holds every row of the shared dataset (row 0 is the frozen
//! header), uses the widget defaults the other apps copy (24 px rows, 120 px
//! columns, the system UI font), and offers a text editor on every data cell:
//! click selects a cell, F2 or double-click opens the in-place editor, Enter
//! commits and Escape cancels. The grid paints only the visible band, which is
//! how the widget always works; nothing is tuned for the benchmark.
//!
//! The title carries the row count and the dataset digest so the harness can
//! check every app shows the same data.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../grid_dataset.rs"]
mod grid_dataset;

#[cfg(target_os = "windows")]
fn main() {
    use native_gui::backend::windows_win32::Win32Backend;
    use native_gui::widgets::{DataGridModel, GridCellEditor};
    use native_gui::{Ui, UiEvent, WidgetKind};

    struct GridModel {
        rows: Vec<[String; 8]>,
    }

    impl DataGridModel for GridModel {
        fn row_count(&self) -> usize {
            self.rows.len() + 1
        }
        fn col_count(&self) -> usize {
            grid_dataset::COLUMNS.len()
        }
        fn value_at(&self, row: usize, col: usize) -> String {
            if row == 0 {
                return grid_dataset::COLUMNS[col].to_string();
            }
            self.rows[row - 1][col].clone()
        }
        fn set_value_at(&mut self, row: usize, col: usize, value: String) {
            if row > 0 {
                self.rows[row - 1][col] = value;
            }
        }
        fn get_editor(&self, row: usize, _col: usize) -> Option<GridCellEditor> {
            (row > 0).then_some(GridCellEditor::Text)
        }
    }

    let count = grid_dataset::row_count_from_args();
    let rows = grid_dataset::rows(count);
    let digest = grid_dataset::dataset_digest(&rows);

    let backend = Win32Backend::new("NativeGuiGridBenchmark").expect("create backend");
    let mut ui = Ui::new(backend);
    let window = ui
        .create(
            WidgetKind::Window,
            Some(&format!("{} {count} {digest}", grid_dataset::WINDOW_TITLE)),
        )
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, grid).expect("attach grid");
    ui.set_flex_grow(container, 1.0).expect("container grows");
    ui.set_flex_grow(grid, 1.0).expect("grid grows");
    ui.set_data_grid_model(grid, Box::new(GridModel { rows }))
        .expect("grid model");
    ui.set_data_grid_frozen_panes(grid, 1, 0).expect("header row");
    ui.set_size(
        window,
        grid_dataset::WINDOW_WIDTH as i32,
        grid_dataset::WINDOW_HEIGHT as i32,
    )
    .expect("window size");
    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show");

    loop {
        match ui.wait_event() {
            Ok(UiEvent::WindowClosed { .. }) | Err(_) => break,
            Ok(_) => {}
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("native-gui-grid measures the Win32 backend; build it on Windows");
}
