//! Editable spreadsheet with cell/range selection, a live selection status
//! line and quoted TSV clipboard copy.

#[path = "common/spreadsheet_app.rs"]
mod spreadsheet_app;

use native_gui_rs::{app, GuiResult};

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend, windows-backend or cocoa-backend");
        return Ok(());
    }
    app::run("Spreadsheet", spreadsheet_app::SpreadsheetApp::new())
}
