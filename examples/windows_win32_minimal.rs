#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use native_gui_rs::backend::windows_win32::Win32Backend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use native_gui_rs::{Ui, WidgetKind};

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
fn main() {
    let backend = Win32Backend::new("NativeGuiRsMainWindow")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Win32 Example"))
        .expect("window should be created");
    let label = ui.create(WidgetKind::Label, Some("Hello from Win32"))
        .expect("label should be created");

    ui.attach(window, label).expect("attach label");
    ui.show(window).expect("show window");

    Win32Backend::run_message_loop().expect("message loop should run");
}

#[cfg(not(all(target_os = "windows", feature = "windows-backend")))]
fn main() {
    eprintln!("This example requires Windows with --features windows-backend");
}
