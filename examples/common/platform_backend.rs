#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui_rs::GuiError;
use native_gui_rs::{GuiResult, Ui};

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use gtk4 as gtk;
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui_rs::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use native_gui_rs::backend::windows_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub type NativeBackend = GtkBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub type NativeBackend = Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub fn make_backend(app_id: &str) -> GuiResult<NativeBackend> {
    gtk::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    Ok(GtkBackend::new(&normalize_gtk_app_id(app_id)))
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn normalize_gtk_app_id(source: &str) -> String {
    let suffix: String = source
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    let cleaned = suffix.trim_matches('-');
    let fallback = "native-gui-rs-example";
    let segment = if cleaned.is_empty() {
        fallback
    } else {
        cleaned
    };

    format!("com.example.{segment}")
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub fn make_backend(class_name: &str) -> GuiResult<NativeBackend> {
    Win32Backend::new(class_name)
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
#[allow(dead_code)]
pub fn run_event_loop(ui: Ui<NativeBackend>) -> GuiResult<()> {
    ui.into_backend().run();
    Ok(())
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[allow(dead_code)]
pub fn run_event_loop(_ui: Ui<NativeBackend>) -> GuiResult<()> {
    Win32Backend::run_message_loop()
}
