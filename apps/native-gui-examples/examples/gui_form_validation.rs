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
        platform_backend::make_backend("NativeGuiRsFormValidation").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Form Validation Errors"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("vertical direction");
    // Keep the form off the window edges, like the other form examples.
    ui.set_container_padding(container, 12)
        .expect("container padding");
    ui.set_container_gap(container, 4).expect("container gap");

    let banner = ui
        .create(
            WidgetKind::Label,
            Some("[!] Error: Please correct 2 highlighted issues before submitting."),
        )
        .expect("banner created");
    ui.attach(container, banner).expect("attach banner");

    let name_lbl = ui
        .create(WidgetKind::Label, Some("User Name: *"))
        .expect("name lbl");
    let name_input = ui
        .create(WidgetKind::TextInput, Some("usr"))
        .expect("name input");
    let name_err = ui
        .create(
            WidgetKind::Label,
            Some("x Name must be at least 4 characters long"),
        )
        .expect("name err");
    ui.attach(container, name_lbl).expect("attach name lbl");
    ui.attach(container, name_input).expect("attach name input");
    ui.attach(container, name_err).expect("attach name err");

    let email_lbl = ui
        .create(WidgetKind::Label, Some("Email Address: *"))
        .expect("email lbl");
    let email_input = ui
        .create(WidgetKind::TextInput, Some("developer@"))
        .expect("email input");
    let email_err = ui
        .create(
            WidgetKind::Label,
            Some("x Please enter a valid email address (e.g. dev@example.com)"),
        )
        .expect("email err");
    ui.attach(container, email_lbl).expect("attach email lbl");
    ui.attach(container, email_input)
        .expect("attach email input");
    ui.attach(container, email_err).expect("attach email err");

    let submit_btn = ui
        .create(WidgetKind::Button, Some("Submit Registration"))
        .expect("submit btn");
    ui.attach(container, submit_btn).expect("attach submit");

    ui.attach(window, container).expect("attach container");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 480, 380).expect("set window size");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("run event loop");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    println!("Run with --features windows-backend or gtk-backend to see the native UI.");
}
