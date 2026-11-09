//! Driver E2E coverage for SQLite Explorer and CSV Editor, including the
//! ER diagram view that is hidden until the user asks for it.

#![cfg(feature = "e2e")]

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/sqlite_explorer.rs"]
#[allow(dead_code)]
mod sqlite_explorer;

#[path = "../examples/common/showcase_sqlite.rs"]
#[allow(dead_code)]
mod showcase_sqlite;

#[path = "../examples/common/csv_editor/mod.rs"]
mod csv_editor;

#[path = "../examples/common/showcase_csv.rs"]
#[allow(dead_code)]
mod showcase_csv;

#[path = "suite_e2e_support.rs"]
mod suite_e2e_support;

use csv_editor::shell::CsvEditorApp;
use native_gui::e2e::{Scenario, ScenarioContext};
use native_gui::GuiResult;
use sqlite_explorer::SqliteExplorerApp;
use suite_e2e_support::{
    capture_interaction_surfaces, capture_main, drain_events, register_and_run, run_app,
    try_click_text,
};

fn sqlite_explorer(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build sqlite explorer");
    let mut app = SqliteExplorerApp::with_sample(showcase_sqlite::create_showcase_database);
    app.build(ctx.driver.ui_mut())?;
    capture_main(ctx, "sqlite_explorer")?;
    let mut cursor = ctx.events().len();
    if try_click_text(ctx, &["ER Diagram"]) {
        drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, event))?;
        ctx.capture_viewport("sqlite_explorer_er")?;
    }
    capture_interaction_surfaces(ctx, "sqlite_explorer")?;
    Ok(())
}

fn csv_editor(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, CsvEditorApp::new(), "csv_editor")
}

#[test]
fn browser_suite_apps_have_e2e_coverage_and_named_captures() {
    register_and_run(
        "native-gui-e2e-suite-browser",
        |registry| {
            registry.register(
                Scenario::new("sqlite_explorer", sqlite_explorer).with_description(
                    "SQLite Explorer captures the main browser and the ER diagram view",
                ),
            );
            registry
                .register(Scenario::new("csv_editor", csv_editor).with_description(
                    "CSV Editor builds and captures its main window and dialogs",
                ));
        },
        2,
    );
}
