// filepath: /Users/chris/Documents/native-gui-rs/examples/common/platform_backend.rs
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui_rs::GuiError;
use native_gui_rs::{GuiResult, Ui};

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use gtk4 as gtk;
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui_rs::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use native_gui_rs::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use native_gui_rs::backend::windows_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub type NativeBackend = GtkBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub type NativeBackend = MacosBackend;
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

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub fn make_backend(_app_id: &str) -> GuiResult<NativeBackend> {
    // AppKit has no per-app identifier to normalize; the shared
    // `NSApplication` is configured inside `MacosBackend::new`.
    MacosBackend::new()
}

/// Runs a single-window example until its window closes.
///
/// Every backend drives the shared `Ui` event pump rather than a raw native
/// loop, so layout roots re-run their layout on resize (B-819) and callbacks
/// registered through `Ui::on_*` fire. `run_until_closed` blocks in
/// `wait_event` until the backend has an event (no polling).
#[allow(dead_code)]
pub fn run_event_loop(mut ui: Ui<NativeBackend>) -> GuiResult<()> {
    ui.run_until_closed(|_event| {})
}
