//! Bounded, loss-aware CSV workbench using the shared DataGrid and CSV core.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` (for example `validate`) starts in that action's
//! result state on the bundled sales-pipeline sample (B-1038).

#[path = "common/csv_editor/mod.rs"]
mod csv_editor;

#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "common/showcase_csv.rs"]
mod showcase_csv;

use native_gui::app;
use native_gui::GuiResult;

use csv_editor::shell::CsvEditorApp;

fn main() -> GuiResult<()> {
    let tour = showcase_csv::tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run(
        "CSV Workbench",
        showcase::Showcased::from_env(CsvEditorApp::new(), tour)
            .with_default_step("confirm-import"),
    )
}
