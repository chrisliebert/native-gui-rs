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
use native_gui_rs::{ContainerDirection, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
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
    let left = ui
        .create(WidgetKind::Label, Some("Left pane"))
        .expect("left pane label should be created");
    let right = ui
        .create(WidgetKind::Label, Some("Right pane"))
        .expect("right pane label should be created");

    ui.attach(window, split).expect("attach split pane");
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
    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
