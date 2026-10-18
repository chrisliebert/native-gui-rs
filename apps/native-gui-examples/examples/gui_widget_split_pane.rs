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
use native_gui::{Color, ContainerDirection, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsSplitPaneWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("SplitPane widget example"))
        .expect("window should be created");
    let split = ui
        .create(WidgetKind::SplitPane, None)
        .expect("split pane should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container should be vertical");
    let left = ui
        .create(WidgetKind::Label, Some("Left pane"))
        .expect("left pane label should be created");
    let right = ui
        .create(WidgetKind::Label, Some("Right pane"))
        .expect("right pane label should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, split).expect("attach split pane");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_min_size(split, 480, 240)
        .expect("split pane minimum size");
    ui.set_flex_grow(split, 1.0)
        .expect("split pane should grow");
    ui.set_container_direction(split, ContainerDirection::Horizontal)
        .expect("set split direction");
    ui.attach(split, left).expect("attach left pane");
    ui.attach(split, right).expect("attach right pane");
    ui.set_flex_grow(left, 1.0).expect("left pane should grow");
    ui.set_flex_grow(right, 1.0)
        .expect("right pane should grow");
    ui.set_background_color(left, Color::rgb(232, 244, 255))
        .expect("left pane background");
    ui.set_background_color(right, Color::rgb(246, 239, 255))
        .expect("right pane background");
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
