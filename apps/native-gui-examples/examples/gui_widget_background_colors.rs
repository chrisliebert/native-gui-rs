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
        platform_backend::make_backend("NativeGuiRsBackgroundColors").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Widget background colors"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction");
    let label = ui
        .create(WidgetKind::Label, Some("Label"))
        .expect("label should be created");
    let button = ui
        .create(WidgetKind::Button, Some("Button"))
        .expect("button should be created");
    let text_area = ui
        .create(WidgetKind::TextArea, Some("Text area\nmultiline"))
        .expect("text area should be created");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Checkbox"))
        .expect("checkbox should be created");
    let combo_box = ui
        .create(WidgetKind::ComboBox, Some("Red|Green|Blue"))
        .expect("combo box should be created");
    let progress_bar = ui
        .create(WidgetKind::ProgressBar, Some("65"))
        .expect("progress bar should be created");

    ui.attach(window, container).expect("attach container");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_container_gap(container, 8).expect("container gap");
    ui.attach(container, label).expect("attach label");
    ui.attach(container, button).expect("attach button");
    ui.attach(container, text_area).expect("attach text area");
    ui.attach(container, checkbox).expect("attach checkbox");
    ui.attach(container, combo_box).expect("attach combo box");
    ui.attach(container, progress_bar)
        .expect("attach progress bar");
    ui.set_min_size(text_area, 360, 140)
        .expect("text area minimum size");
    ui.set_flex_grow(text_area, 1.0)
        .expect("text area should grow");

    ui.set_background_color(window, Color::rgb(28, 30, 36))
        .expect("set window background");
    ui.set_background_color(container, Color::rgb(40, 44, 52))
        .expect("set container background");
    ui.set_background_color(label, Color::rgb(54, 78, 111))
        .expect("set label background");
    ui.set_background_color(button, Color::rgb(60, 122, 91))
        .expect("set button background");
    ui.set_background_color(text_area, Color::rgb(92, 72, 145))
        .expect("set text area background");
    ui.set_background_color(checkbox, Color::rgb(140, 88, 58))
        .expect("set checkbox background");
    ui.set_background_color(combo_box, Color::rgb(99, 109, 125))
        .expect("set combo box background");
    ui.set_background_color(progress_bar, Color::rgb(152, 97, 126))
        .expect("set progress bar background");

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 420, 380).expect("set window size");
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
