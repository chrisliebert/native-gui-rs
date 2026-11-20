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
    let backend = platform_backend::make_backend("com.example.native-gui.multi_widget")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Multi-widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let label = ui
        .create(WidgetKind::Label, Some("All abstract widgets"))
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
        .create(WidgetKind::ComboBox, Some("Option A|Option B|Option C"))
        .expect("combo box should be created");
    let progress_bar = ui
        .create(WidgetKind::ProgressBar, None)
        .expect("progress bar should be created");

    ui.set_size(window, 640, 440)
        .expect("window size should be set");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");
    ui.set_container_padding(container, 16)
        .expect("container padding should be set");
    ui.set_container_gap(container, 8)
        .expect("container gap should be set");
    ui.set_min_size(text_area, 420, 180)
        .expect("text area minimum size should be set");
    ui.set_flex_grow(text_area, 1.0)
        .expect("text area should grow");
    ui.set_min_size(progress_bar, 0, 20)
        .expect("progress bar height should be set");
    ui.set_selected_index(combo_box, 0)
        .expect("combo box should have a selection");
    ui.set_value(progress_bar, 60)
        .expect("progress bar should show a value");

    ui.attach(window, container)
        .expect("attach window->container");
    ui.attach(container, label)
        .expect("attach container->label");
    ui.attach(container, button)
        .expect("attach container->button");
    ui.attach(container, text_area)
        .expect("attach container->text area");
    ui.attach(container, checkbox)
        .expect("attach container->checkbox");
    ui.attach(container, combo_box)
        .expect("attach container->combo box");
    ui.attach(container, progress_bar)
        .expect("attach container->progress bar");

    ui.set_checked(checkbox, true)
        .expect("checkbox should be checkable");
    ui.set_layout_root(window).expect("register layout root");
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
