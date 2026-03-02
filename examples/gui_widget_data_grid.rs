#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsDataGridWidget")
        .expect("create backend");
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
        .expect("attach container");
    ui.attach(container, source_grid)
        .expect("attach source grid");
    ui.attach(container, target_grid)
        .expect("attach target grid");

    ui.set_data_grid_rows(
        source_grid,
        &[
            vec!["ID".to_owned(), "Name".to_owned(), "Score".to_owned()],
            vec!["1".to_owned(), "Alice".to_owned(), "91".to_owned()],
            vec!["2".to_owned(), "Bob".to_owned(), "87".to_owned()],
            vec!["3".to_owned(), "Carol".to_owned(), "95".to_owned()],
        ],
    )
    .expect("set source grid rows");

    ui.copy_to_clipboard(source_grid)
        .expect("copy grid data to clipboard");
    ui.paste_from_clipboard(target_grid)
        .expect("paste grid data into target");

    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui)
        .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
