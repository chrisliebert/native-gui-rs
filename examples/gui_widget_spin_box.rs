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
use native_gui_rs::{Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsSpinBoxWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("SpinBox widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let spin_box = ui
        .create(WidgetKind::SpinBox, None)
        .expect("spin box should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, spin_box).expect("attach spin box");
    ui.set_range(spin_box, 1, 10).expect("set range");
    ui.set_step(spin_box, 1).expect("set step");
    ui.set_value(spin_box, 4).expect("set value");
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
