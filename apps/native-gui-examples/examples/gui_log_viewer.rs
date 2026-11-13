//! Native Log Viewer Application (B-712).
//!
//! Provides a live-tailing, responsive native log viewer with file chooser,
//! pause/resume, severity/literal filtering, DataList keyed updates,
//! detail inspection, and clipboard copy.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1039).

#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "common/showcase_data_apps.rs"]
mod showcase_data_apps;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

use native_gui::GuiResult;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_data_apps::log_viewer_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    let file = std::env::args_os()
        .nth(1)
        .filter(|arg| !arg.to_string_lossy().starts_with("--"))
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("NATIVE_GUI_LOG_VIEWER_FILE").map(std::path::PathBuf::from));
    let app = showcase_data_apps::create_showcase_log_viewer(file);
    platform_backend::run_app(
        "NativeGuiRsLogViewer",
        "Log Viewer",
        showcase::Showcased::from_env(app, tour),
    )
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!("Log Viewer requires gtk-backend, windows-backend, cocoa-backend or tui-backend.");
    Ok(())
}
