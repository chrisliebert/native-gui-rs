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
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{Ui, UiEvent, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsEventDispatch").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Event dispatch example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let input = ui
        .create(WidgetKind::TextArea, Some("type here\nsecond line"))
        .expect("input should be created");
    let button = ui
        .create(WidgetKind::Button, Some("Click me"))
        .expect("button should be created");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Enable"))
        .expect("checkbox should be created");
    let combo_box = ui
        .create(WidgetKind::ComboBox, Some("Alpha|Beta|Gamma"))
        .expect("combo box should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, input).expect("attach input");
    ui.attach(container, button).expect("attach button");
    ui.attach(container, checkbox).expect("attach checkbox");
    ui.attach(container, combo_box).expect("attach combo box");

    ui.on_window_resize(window, |width, height| {
        println!("[callback] resized to {width}x{height}");
    })
    .expect("register resize callback");
    ui.on_window_close(window, || {
        println!("[callback] window close requested");
    })
    .expect("register close callback");

    ui.show(window).expect("show window");
    // Library-managed resize: layout recomputes automatically for this root.
    ui.set_layout_root(window).expect("register layout root");

    println!("Interact with the window; events are printed below.");
    let mut closed = false;

    while !closed {
        ui.dispatch_events(|event| {
            println!("{event:?}");
            if matches!(event, UiEvent::WindowClosed { .. }) {
                closed = true;
            }
        })
        .expect("dispatch should succeed");

        if !closed {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
