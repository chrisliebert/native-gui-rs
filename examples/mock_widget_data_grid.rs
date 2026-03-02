use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DataGrid widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let source_grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("source grid should be created");
    let target_grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("target grid should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, source_grid)
        .expect("source grid should be attached to container");
    ui.attach(container, target_grid)
        .expect("target grid should be attached to container");

    ui.set_data_grid_rows(
        source_grid,
        &[
            vec!["City".to_owned(), "Country".to_owned()],
            vec!["Paris".to_owned(), "France".to_owned()],
            vec!["Tokyo".to_owned(), "Japan".to_owned()],
        ],
    )
    .expect("source grid rows should be set");

    ui.copy_to_clipboard(source_grid)
        .expect("data grid copy should succeed");
    ui.paste_from_clipboard(target_grid)
        .expect("data grid paste should succeed");

    ui.show(window).expect("window should be shown");

    println!("DataGrid example created {} widgets", ui.widget_count());
}
