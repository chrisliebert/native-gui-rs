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
use std::cell::Cell;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::rc::Rc;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::time::Duration;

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
        platform_backend::make_backend("NativeGuiRsWindowWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Window widget example"))
        .expect("window should be created");

    ui.on_window_resize(window, |width, height| {
        println!("Window resized to {width}x{height}");
    })
    .expect("register resize callback");

    let closed = Rc::new(Cell::new(false));
    let closed_for_callback = Rc::clone(&closed);
    ui.on_window_close(window, move || {
        println!("Window closed");
        closed_for_callback.set(true);
    })
    .expect("register close callback");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.attach(window, container).expect("attach container");

    let label = ui
        .create(
            WidgetKind::Label,
            Some("Native Window widget host\nResizing and close guards enabled"),
        )
        .expect("label should be created");
    ui.attach(container, label).expect("attach label");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_size(window, 640, 480)
        .expect("window size should be set");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_WINDOW_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !closed.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        ui.dispatch_events(|_| {}).expect("dispatch should succeed");
        std::thread::sleep(Duration::from_millis(16));
    }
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
