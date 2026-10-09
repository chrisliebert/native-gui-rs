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

use native_gui::app;
use native_gui::GuiResult;

fn main() -> GuiResult<()> {
    let tour = showcase_data_apps::log_viewer_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if !app::has_native_backend() {
        eprintln!("Log Viewer requires gtk-backend, windows-backend or cocoa-backend.");
        return Ok(());
    }
    let file = std::env::var_os("NATIVE_GUI_LOG_VIEWER_FILE").map(std::path::PathBuf::from);
    let app = showcase_data_apps::create_showcase_log_viewer(file);
    app::run(
        "Log Viewer",
        showcase::Showcased::from_env(app, tour),
    )
}
