//! Bounded, loss-aware CSV workbench using the shared DataGrid and CSV core.

#[path = "common/csv_editor/mod.rs"]
mod csv_editor;

use nrg::app;
use nrg::GuiResult;

use csv_editor::shell::CsvEditorApp;

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run("CSV Workbench", CsvEditorApp::new())
}
