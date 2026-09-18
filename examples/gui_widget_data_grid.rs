#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/data_grid_demo.rs"]
mod data_grid_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{Backend, Ui, UiEvent, WidgetId, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    use data_grid_demo::{SortColumn, TaskTable};

    let backend =
        platform_backend::make_backend("NativeGuiRsDataGridWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DataGrid widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, native_gui_rs::ContainerDirection::Vertical)
        .expect("container should be vertical");
    let toolbar = ui
        .create(WidgetKind::Container, None)
        .expect("toolbar should be created");
    ui.set_container_direction(toolbar, native_gui_rs::ContainerDirection::Horizontal)
        .expect("toolbar should be horizontal");
    let filter = ui
        .create(WidgetKind::TextInput, None)
        .expect("filter should be created");
    let sort_title = ui
        .create(WidgetKind::Button, Some("Sort task"))
        .expect("title sort should be created");
    let sort_owner = ui
        .create(WidgetKind::Button, Some("Sort owner"))
        .expect("owner sort should be created");
    let sort_priority = ui
        .create(WidgetKind::Button, Some("Sort priority"))
        .expect("priority sort should be created");
    let sort_status = ui
        .create(WidgetKind::Button, Some("Sort status"))
        .expect("status sort should be created");
    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("grid should be created");
    let status = ui
        .create(
            WidgetKind::Label,
            Some("Select a row or double-click to advance its status"),
        )
        .expect("status should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, toolbar).expect("attach toolbar");
    ui.attach(toolbar, filter).expect("attach filter");
    ui.attach(toolbar, sort_title).expect("attach title sort");
    ui.attach(toolbar, sort_owner).expect("attach owner sort");
    ui.attach(toolbar, sort_priority)
        .expect("attach priority sort");
    ui.attach(toolbar, sort_status).expect("attach status sort");
    ui.attach(container, grid).expect("attach grid");
    ui.attach(container, status).expect("attach status");
    ui.set_layout_root(window).expect("set layout root");
    ui.set_size(window, 860, 520).expect("set window size");

    let mut table = TaskTable::sample();
    ui.set_data_grid_rows(grid, &table.rows())
        .expect("set task rows");
    ui.set_data_grid_frozen_panes(grid, 1, 0)
        .expect("freeze headers");
    // Fit each column to its content (GALLERY-012/B-362): the metric setters
    // feed both the painter and the scroll geometry, so long task titles no
    // longer clip at the default column width.
    ui.set_data_grid_col_width(grid, 0, 70)
        .expect("id column width");
    ui.set_data_grid_col_width(grid, 1, 260)
        .expect("task column width");
    ui.set_data_grid_col_width(grid, 2, 110)
        .expect("owner column width");
    ui.set_data_grid_col_width(grid, 3, 110)
        .expect("status column width");
    ui.set_text(status, table.message()).expect("set status");

    ui.show(window).expect("show window");

    fn refresh<B: Backend>(ui: &mut Ui<B>, grid: WidgetId, status: WidgetId, table: &TaskTable) {
        ui.set_data_grid_rows(grid, &table.rows())
            .expect("refresh task rows");
        ui.set_text(status, table.message())
            .expect("refresh status");
    }

    loop {
        match ui.wait_event().expect("event loop should run") {
            UiEvent::WindowClosed { widget_id } if widget_id == window => break,
            UiEvent::TextChanged { widget_id, text } if widget_id == filter => {
                table.set_filter(&text);
                refresh(&mut ui, grid, status, &table);
            }
            UiEvent::Clicked { widget_id } if widget_id == sort_title => {
                table.toggle_sort(SortColumn::Title);
                refresh(&mut ui, grid, status, &table);
            }
            UiEvent::Clicked { widget_id } if widget_id == sort_owner => {
                table.toggle_sort(SortColumn::Owner);
                refresh(&mut ui, grid, status, &table);
            }
            UiEvent::Clicked { widget_id } if widget_id == sort_priority => {
                table.toggle_sort(SortColumn::Priority);
                refresh(&mut ui, grid, status, &table);
            }
            UiEvent::Clicked { widget_id } if widget_id == sort_status => {
                table.toggle_sort(SortColumn::Status);
                refresh(&mut ui, grid, status, &table);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == grid => {
                table.select(index.saturating_sub(1));
                let _ = ui.set_text(status, table.message());

                // Highlight the selected row
                let mut selection = Vec::new();
                for c in 0..4 {
                    // 4 columns in TaskTable
                    selection.push((index, c));
                }
                let _ = ui.set_data_grid_selection(grid, &selection);
            }
            UiEvent::GridCellClicked {
                widget_id,
                row,
                col: _,
            } if widget_id == grid => {
                table.select(row.saturating_sub(1));
                let _ = ui.set_text(status, table.message());

                // Highlight the selected row
                let mut selection = Vec::new();
                for c in 0..4 {
                    selection.push((row, c));
                }
                let _ = ui.set_data_grid_selection(grid, &selection);
            }
            UiEvent::Activated {
                widget_id,
                index: Some(index),
            } if widget_id == grid => {
                table.activate(index.saturating_sub(1));
                refresh(&mut ui, grid, status, &table);
            }
            _ => {}
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
