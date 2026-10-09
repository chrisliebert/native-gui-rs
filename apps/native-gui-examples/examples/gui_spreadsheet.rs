//! Editable spreadsheet with cell/range selection, a live selection status
//! line and quoted TSV clipboard copy.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1039).

#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "common/showcase_data_apps.rs"]
mod showcase_data_apps;

use native_gui::{app, GuiResult};

fn main() -> GuiResult<()> {
    let tour = showcase_data_apps::spreadsheet_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend, windows-backend or cocoa-backend");
        return Ok(());
    }
    app::run(
        "Spreadsheet",
        showcase::Showcased::from_env(showcase_data_apps::ShowcaseSpreadsheetApp::new(), tour),
    )
}
