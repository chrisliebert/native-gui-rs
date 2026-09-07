//! Native entry point for the WYSIWYG visual designer (backlog B-029).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The full editor shell (palette, canvas, inspector, preview)
//! lands with B-059; this skeleton declares the backend-agnostic core and
//! opens the document window so the example compiles and runs early.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/wysiwyg_editor/mod.rs"]
mod wysiwyg_editor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, WidgetKind};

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
fn main() {
    use std::cell::Cell;
    use std::rc::Rc;

    let backend =
        platform_backend::make_backend("NativeGuiRsWysiwyg").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("WYSIWYG Editor (core ready)"))
        .expect("create window");
    let status = ui
        .create(WidgetKind::Label, Some("Design core ready — full shell lands with B-059"))
        .expect("create status");
    ui.attach(window, status).expect("attach status");
    ui.show(window).expect("show window");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    while !should_exit.get() {
        ui.dispatch_events(|_| {}).expect("dispatch");
        std::thread::sleep(std::time::Duration::from_millis(16));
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
