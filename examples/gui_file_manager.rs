//! Native entry point for the cross-platform file manager example.
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The full UI shell lands in FS-003 (backlog B-012); this file
//! wires the window, menu bar, and a live status readout to the shared core
//! model (FS-001) so both compile together from day one.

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
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/file_manager_core.rs"]
mod file_manager_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    use file_manager_core::{FileManagerModel, RealFs};

    let backend =
        platform_backend::make_backend("NativeGuiRsFileManager").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("File Manager"))
        .expect("create window");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let status = ui
        .create(WidgetKind::Label, Some("Ready"))
        .expect("create status label");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, status).expect("attach status label");

    let menu = ui.create_menu().expect("create menu");
    let file = ui.add_submenu(menu, "File").expect("add File");
    let _ = ui.add_menu_item(file, "New Folder").expect("add New Folder");
    let _ = ui.add_menu_item(file, "Exit").expect("add Exit");
    let view = ui.add_submenu(menu, "View").expect("add View");
    let _ = ui.add_menu_item(view, "Refresh").expect("add Refresh");
    ui.attach_menu_to_window(window, menu).expect("attach menu");

    ui.set_size(window, 960, 600).expect("set size");
    ui.show(window).expect("show window");

    let mut model = FileManagerModel::new(Box::new(RealFs::new()));

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || {
        should_exit_close.set(true);
    })
    .expect("register close callback");

    while !should_exit.get() {
        ui.dispatch_events(|event| match event {
            UiEvent::WindowClosed { widget_id } => {
                if widget_id == window {
                    should_exit.set(true);
                }
            }
            _ => {}
        })
        .expect("dispatch should succeed");

        let _ = ui.set_text(status, &model.status_text());

        if !should_exit.get() {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires Linux with --features gtk-backend or Windows with --features windows-backend"
    );
}
