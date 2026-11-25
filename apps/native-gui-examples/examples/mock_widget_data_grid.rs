#[path = "common/data_grid_demo.rs"]
mod data_grid_demo;

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DataGrid widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("grid should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, grid)
        .expect("grid should be attached to container");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_flex_grow(grid, 1.0).expect("grid should grow");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 640, 320).expect("set window size");

    let mut table = data_grid_demo::TaskTable::sample();
    ui.set_data_grid_rows(grid, &table.rows())
        .expect("task rows should be set");
    // Column metrics are part of the shared contract (GALLERY-012/B-362):
    // the widths the native example applies must record on Mock too.
    ui.set_data_grid_col_width(grid, 0, 70)
        .expect("id column width");
    ui.set_data_grid_col_width(grid, 1, 260)
        .expect("task column width");
    ui.set_data_grid_col_width(grid, 2, 110)
        .expect("owner column width");
    ui.set_data_grid_col_width(grid, 3, 110)
        .expect("status column width");
    ui.set_data_grid_col_width(grid, 4, 110)
        .expect("priority column width");
    assert_eq!(
        ui.backend().data_grid_col_widths.get(&(grid, 1)),
        Some(&260),
        "the task column width is recorded"
    );
    assert_eq!(
        ui.backend().data_grid_col_widths.get(&(grid, 4)),
        Some(&110),
        "the priority column width is recorded"
    );
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: grid,
        selected: Some("Ship native menus".to_owned()),
        index: Some(1),
    });
    ui.backend_mut().push_event(UiEvent::Activated {
        widget_id: grid,
        index: Some(1),
    });
    if let Some(UiEvent::SelectionChanged {
        index: Some(index), ..
    }) = ui.poll_event().unwrap()
    {
        table.select(index.saturating_sub(1));
        let col_count = table.rows().first().map(|r| r.len()).unwrap_or(5);
        assert_eq!(
            col_count, 5,
            "TaskTable has 5 columns: ID, Task, Owner, Status, Priority"
        );
        let selection: Vec<(usize, usize)> = (0..col_count).map(|c| (index, c)).collect();
        ui.set_data_grid_selection(grid, &selection)
            .expect("set row selection across all columns");
        assert_eq!(
            ui.backend().data_grid_selections.get(&grid),
            Some(&selection),
            "all 5 columns in the selected row are selected"
        );
    }
    if let Some(UiEvent::Activated {
        index: Some(index), ..
    }) = ui.poll_event().unwrap()
    {
        table.activate(index.saturating_sub(1));
    }
    assert_eq!(table.selected_id(), Some(101));
    assert!(table.message().contains("Advanced #101"));
    table.set_filter("mina");
    table.toggle_sort(data_grid_demo::SortColumn::Title);
    assert_eq!(table.visible_count(), 2);

    for (column, first_id) in [
        (data_grid_demo::SortColumn::Owner, "105"),
        (data_grid_demo::SortColumn::Status, "104"),
        (data_grid_demo::SortColumn::Priority, "101"),
    ] {
        let mut sorted = data_grid_demo::TaskTable::sample();
        sorted.toggle_sort(column);
        assert_eq!(sorted.rows()[1][0], first_id);
    }

    ui.show(window).expect("window should be shown");

    assert_eq!(ui.flex_grow(container), Ok(1.0));
    assert_eq!(ui.flex_grow(grid), Ok(1.0));
    assert_eq!(ui.widget(window).and_then(|w| w.size), Some((640, 320)));

    println!(
        "mock_widget_data_grid PASS — {} widgets, {} filtered tasks, {}",
        ui.widget_count(),
        table.visible_count(),
        table.message()
    );
}
