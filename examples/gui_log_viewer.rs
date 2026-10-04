//! Native Log Viewer Application (B-712).
//!
//! Provides a live-tailing, responsive native log viewer with file chooser,
//! pause/resume, severity/literal filtering, DataList keyed updates,
//! detail inspection, and clipboard copy.
#[path = "common/log_viewer/mod.rs"]
mod log_viewer;

use log_viewer::shell::LogViewerApp;
use nrg::app;
use nrg::GuiResult;

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Log Viewer requires gtk-backend, windows-backend or cocoa-backend.");
        return Ok(());
    }
    let file = std::env::var_os("NGRS_LOG_VIEWER_FILE").map(std::path::PathBuf::from);
    app::run(
        "Log Viewer",
        LogViewerApp::with_file(file),
    )
}
