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
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{IconRole, Ui, UiEvent, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsFileChooserDialog").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("FileChooserDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let file_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Choose a file..."))
        .expect("file chooser should be created");
    ui.set_icon(file_chooser, Some(IconRole::Open))
        .expect("file chooser icon");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, file_chooser)
        .expect("attach file chooser");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 360, 140).expect("set window size");
    ui.show(window).expect("show window");

    println!("Click the button to open the system file chooser dialog.");

    let mut closed = false;
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_FILE_CHOOSER_DIALOG_AUTOCLOSE_MS (or
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !closed {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        ui.dispatch_events(|event| match event {
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index: _,
            } if widget_id == file_chooser => match selected {
                Some(path) => println!("Selected file: {path}"),
                None => println!("File chooser canceled"),
            },
            UiEvent::WindowClosed { widget_id } if widget_id == window => {
                closed = true;
            }
            _ => {}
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
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
