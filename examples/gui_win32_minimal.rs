#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsMainWindow")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Win32 Widget Gallery"))
        .expect("window should be created");
    let container = ui.create(WidgetKind::Container, None)
        .expect("container should be created");
    let label = ui.create(WidgetKind::Label, Some("All abstract widgets"))
        .expect("label should be created");
    let button = ui.create(WidgetKind::Button, Some("Button"))
        .expect("button should be created");
    let text_input = ui.create(WidgetKind::TextInput, Some("Text input"))
        .expect("text input should be created");
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))
        .expect("checkbox should be created");
    let combo_box = ui.create(WidgetKind::ComboBox, None)
        .expect("combo box should be created");
    let progress_bar = ui.create(WidgetKind::ProgressBar, None)
        .expect("progress bar should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, label).expect("attach label");
    ui.attach(container, button).expect("attach button");
    ui.attach(container, text_input).expect("attach text input");
    ui.attach(container, checkbox).expect("attach checkbox");
    ui.attach(container, combo_box).expect("attach combo box");
    ui.attach(container, progress_bar).expect("attach progress bar");

    ui.set_checked(checkbox, true)
        .expect("checkbox should be checkable");
    ui.show(window).expect("show window");

    platform_backend::run_event_loop(ui)
        .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
