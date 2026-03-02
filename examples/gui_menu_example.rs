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
use std::cell::Cell;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::rc::Rc;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, UiEvent, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsMenuExample")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Native menu example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let label = ui
        .create(WidgetKind::Label, Some("Use menu items to trigger events"))
        .expect("label should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, label).expect("attach label");

    let menu = ui.create_menu().expect("create menu");
    let about = ui
        .add_menu_item_with_shortcut(menu, "About", Some("Ctrl+A"))
        .expect("add about item");
    let help = ui
        .add_menu_item_with_shortcut(menu, "Help", Some("Ctrl+Shift+H"))
        .expect("add help item");
    let quit = ui
        .add_menu_item_with_shortcut(menu, "Quit", Some("Ctrl+Q"))
        .expect("add quit item");
    ui.attach_menu_to_window(window, menu)
        .expect("attach menu to window");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_for_cb = Rc::clone(&should_exit);
    ui.on_menu_item_selected(about, || {
        println!("About selected");
    })
    .expect("register about callback");
    ui.on_menu_item_selected(help, || {
        println!("Help selected");
    })
    .expect("register help callback");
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
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
