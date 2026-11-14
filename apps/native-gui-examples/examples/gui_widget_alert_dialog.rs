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
use native_gui::{AlertLevel, ContainerDirection, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsAlertDialog").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("AlertDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("set container direction");

    let info_alert = ui
        .create(WidgetKind::AlertDialog, Some("This is an info message"))
        .expect("info alert should be created");
    let warning_alert = ui
        .create(WidgetKind::AlertDialog, Some("This is a warning message"))
        .expect("warning alert should be created");
    let error_alert = ui
        .create(WidgetKind::AlertDialog, Some("This is an error message"))
        .expect("error alert should be created");

    ui.set_alert_level(info_alert, AlertLevel::Info)
        .expect("set info alert level");
    ui.set_alert_level(warning_alert, AlertLevel::Warning)
        .expect("set warning alert level");
    ui.set_alert_level(error_alert, AlertLevel::Error)
        .expect("set error alert level");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, info_alert).expect("attach info alert");
    ui.attach(container, warning_alert)
        .expect("attach warning alert");
    ui.attach(container, error_alert)
        .expect("attach error alert");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_container_gap(container, 10).expect("container gap");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 480, 240).expect("set window size");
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
