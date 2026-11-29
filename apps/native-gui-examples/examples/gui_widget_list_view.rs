#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsListViewWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("ListView widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let list_view = ui
        .create(WidgetKind::ListView, None)
        .expect("list view should be created");
    ui.set_accessible_name(list_view, "List view")
        .expect("name list_view");

    ui.attach(window, container).expect("attach container");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.attach(container, list_view).expect("attach list view");
    ui.set_min_size(list_view, 320, 180)
        .expect("list view minimum size");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_flex_grow(list_view, 1.0)
        .expect("list view should grow");
    ui.set_data_list_items(
        list_view,
        &["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
    )
    .expect("set list view items");
    ui.set_selected_index(list_view, 1)
        .expect("set list view selection");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 480, 280).expect("set window size");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
