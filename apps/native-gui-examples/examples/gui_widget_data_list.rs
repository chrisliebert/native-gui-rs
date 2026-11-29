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
        platform_backend::make_backend("NativeGuiRsDataListWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DataList widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let data_list = ui
        .create(WidgetKind::DataList, None)
        .expect("data list should be created");
    ui.set_accessible_name(data_list, "Data list")
        .expect("name data_list");

    ui.attach(window, container).expect("attach container");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.attach(container, data_list).expect("attach data list");
    ui.set_min_size(data_list, 320, 180)
        .expect("data list minimum size");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_flex_grow(data_list, 1.0)
        .expect("data list should grow");

    ui.set_data_list_items(
        data_list,
        &[
            "Alpha".to_owned(),
            "Beta".to_owned(),
            "Gamma".to_owned(),
            "Delta".to_owned(),
        ],
    )
    .expect("set data list items");

    ui.copy_to_clipboard(data_list)
        .expect("copy list data to clipboard");
    ui.paste_from_clipboard(data_list)
        .expect("paste list data from clipboard");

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
