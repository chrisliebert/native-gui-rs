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
use native_gui::{ContainerDirection, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsContainerScroll").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Container scroll example"))
        .expect("window should be created");
    ui.set_size(window, 700, 480)
        .expect("window size should be set");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("set root direction");

    let title = ui
        .create(
            WidgetKind::Label,
            Some("Scrollable container with large text entry"),
        )
        .expect("title label should be created");

    let scrollable = ui
        .create(WidgetKind::Container, None)
        .expect("scrollable container should be created");
    ui.set_container_direction(scrollable, ContainerDirection::Vertical)
        .expect("set scrollable direction");
    ui.set_size(scrollable, 640, 360)
        .expect("scrollable size should be set");
    ui.set_container_scroll(scrollable, true, true)
        .expect("enable both scroll directions");

    let large_entry = ui
        .create(
            WidgetKind::TextArea,
            Some("This oversized text area demonstrates vertical and horizontal scrolling inside the container.\n\nLine 2: more content\nLine 3: even more content\nLine 4: keep scrolling..."),
        )
        .expect("large text area should be created");
    ui.set_size(large_entry, 1200, 900)
        .expect("large text entry size should be set");

    ui.attach(window, root).expect("attach root to window");
    ui.attach(root, title).expect("attach title");
    ui.attach(root, scrollable)
        .expect("attach scrollable container");
    ui.attach(scrollable, large_entry)
        .expect("attach large entry");

    ui.set_container_padding(root, 16).expect("root padding");
    ui.set_container_gap(root, 12).expect("root gap");
    ui.set_flex_grow(root, 1.0).expect("root flex grow");
    ui.set_flex_grow(scrollable, 1.0)
        .expect("scrollable flex grow");

    ui.set_layout_root(window).expect("layout root");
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
