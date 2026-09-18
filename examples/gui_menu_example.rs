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
use std::cell::Cell;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::rc::Rc;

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
use native_gui_rs::{Ui, UiEvent};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsMenuExample").expect("create backend");
    let mut ui = Ui::new(backend);

    // DX-006: the window tree and the menu bar both come from the declarative
    // macros; the ids they bind are ordinary `WidgetId` / `MenuItemId` values.
    native_gui_rs::ui! { ui =>
        window window: "Native menu example" => {
            container _content: {
                label _hint: "Use menu items to trigger events",
            },
        }
    }

    native_gui_rs::menu! { ui => window:
        _help "Help" {
            about "About" @ "Ctrl+A",
            topics "Help Topics" @ "Ctrl+Shift+H",
        },
        _file "File" {
            quit "Quit" @ "Ctrl+Q",
        },
    }

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_for_cb = Rc::clone(&should_exit);
    ui.on_menu_item_selected(about, || {
        println!("About selected");
    })
    .expect("register about callback");
    ui.on_menu_item_selected(topics, || {
        println!("Help Topics selected");
    })
    .expect("register topics callback");
    ui.on_menu_item_selected(quit, move || {
        println!("Quit selected");
        should_exit_for_cb.set(true);
    })
    .expect("register quit callback");

    let should_exit_for_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || {
        should_exit_for_close.set(true);
    })
    .expect("register close callback");

    ui.show(window).expect("show window");

    while !should_exit.get() {
        ui.dispatch_events(|event| {
            if let UiEvent::MenuItemSelected { menu_id, item_id } = event {
                println!("Menu event: menu={}, item={}", menu_id.0, item_id.0);
            }
        })
        .expect("dispatch should succeed");
        std::thread::sleep(Duration::from_millis(16));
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
