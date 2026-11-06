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
        platform_backend::make_backend("NativeGuiRsMultiSelectWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("MultiSelect widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let multi_select = ui
        .create(
            WidgetKind::MultiSelect,
            Some("Option A|Option B|Option C|Option D"),
        )
        .expect("multi select should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, multi_select)
        .expect("attach multi select");
    ui.set_selected_indices(multi_select, &[0, 2])
        .expect("set selected indices");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 360, 200).expect("set window size");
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
