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
        platform_backend::make_backend("NativeGuiRsContainerDirections").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Container directions example"))
        .expect("window should be created");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Horizontal)
        .expect("set root container direction");

    let vertical = ui
        .create(WidgetKind::Container, None)
        .expect("vertical container should be created");
    ui.set_container_direction(vertical, ContainerDirection::Vertical)
        .expect("set vertical direction");

    let horizontal = ui
        .create(WidgetKind::Container, None)
        .expect("horizontal container should be created");
    ui.set_container_direction(horizontal, ContainerDirection::Horizontal)
        .expect("set horizontal direction");

    let v_title = ui
        .create(WidgetKind::Label, Some("Vertical"))
        .expect("vertical title label should be created");
    let v_one = ui
        .create(WidgetKind::Button, Some("One"))
        .expect("vertical button one should be created");
    let v_two = ui
        .create(WidgetKind::Button, Some("Two"))
        .expect("vertical button two should be created");

    let h_title = ui
        .create(WidgetKind::Label, Some("Horizontal"))
        .expect("horizontal title label should be created");
    let h_one = ui
        .create(WidgetKind::Button, Some("One"))
        .expect("horizontal button one should be created");
    let h_two = ui
        .create(WidgetKind::Button, Some("Two"))
        .expect("horizontal button two should be created");

    ui.attach(window, root).expect("attach root container");
    ui.attach(root, vertical)
        .expect("attach vertical container");
    ui.attach(root, horizontal)
        .expect("attach horizontal container");
    ui.set_flex_grow(vertical, 1.0)
        .expect("vertical container should grow");
    ui.set_flex_grow(horizontal, 1.0)
        .expect("horizontal container should grow");

    ui.attach(vertical, v_title).expect("attach vertical title");
    ui.attach(vertical, v_one)
        .expect("attach vertical button one");
    ui.attach(vertical, v_two)
        .expect("attach vertical button two");
    ui.set_flex_grow(v_one, 1.0)
        .expect("vertical button one should grow");
    ui.set_flex_grow(v_two, 1.0)
        .expect("vertical button two should grow");

    ui.attach(horizontal, h_title)
        .expect("attach horizontal title");
    ui.attach(horizontal, h_one)
        .expect("attach horizontal button one");
    ui.attach(horizontal, h_two)
        .expect("attach horizontal button two");
    ui.set_flex_grow(h_one, 1.0)
        .expect("horizontal button one should grow");
    ui.set_flex_grow(h_two, 1.0)
        .expect("horizontal button two should grow");

    ui.set_container_padding(root, 16).expect("root padding");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 620, 360).expect("window size");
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
