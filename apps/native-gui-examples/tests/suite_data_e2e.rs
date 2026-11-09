//! Driver E2E coverage for data suite apps, with named captures of dialogs
//! and other views reached through user interaction.

#![cfg(feature = "e2e")]

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_data_apps.rs"]
mod showcase_data_apps;

#[path = "suite_e2e_support.rs"]
mod suite_e2e_support;

use native_gui::e2e::{Scenario, ScenarioContext};
use native_gui::GuiResult;
#[allow(unused_imports)]
use showcase_data_apps::*;
use suite_e2e_support::{
    capture_interaction_surfaces, capture_main, drain_events, register_and_run, run_app,
};

fn log_viewer(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseLogViewerApp::new(), "log_viewer")
}

fn http_inspector(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build http inspector");
    let mut app = create_showcase_http_inspector();
    app.build(ctx.driver.ui_mut())?;
    seed_http_inspector(&mut app, ctx.driver.ui_mut())?;
    capture_main(ctx, "http_inspector")?;
    let mut cursor = ctx.events().len();
    let _ = suite_e2e_support::try_click_text(ctx, &["Open...", "Open…", "Open"]);
    drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, &event))?;
    capture_interaction_surfaces(ctx, "http_inspector")?;
    let _ = app;
    Ok(())
}

fn job_runner(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build job runner");
    let proxy = ctx.driver.ui_mut().task_proxy();
    let mut app = create_showcase_job_runner(Some(proxy));
    app.build(ctx.driver.ui_mut())?;
    capture_main(ctx, "job_runner")?;
    let mut cursor = ctx.events().len();
    let _ = suite_e2e_support::try_click_text(ctx, &["Open...", "Open…", "New Job", "Add Job"]);
    drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, &event))?;
    capture_interaction_surfaces(ctx, "job_runner")?;
    let _ = app;
    Ok(())
}

fn spreadsheet(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseSpreadsheetApp::new(), "spreadsheet")
}

fn process_monitor(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build process monitor");
    let proxy = ctx.driver.ui_mut().task_proxy();
    let mut app = create_showcase_process_monitor();
    app.set_proxy(proxy);
    app.build(ctx.driver.ui_mut())?;
    capture_main(ctx, "process_monitor")?;
    let mut cursor = ctx.events().len();
    let _ = suite_e2e_support::try_click_text(ctx, &["Kill", "Kill tree", "Kill Tree"]);
    drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, &event))?;
    capture_interaction_surfaces(ctx, "process_monitor")?;
    let _ = app;
    Ok(())
}

#[test]
fn data_suite_apps_have_e2e_coverage_and_named_captures() {
    register_and_run(
        "native-gui-e2e-suite-data",
        |registry| {
            registry
                .register(Scenario::new("log_viewer", log_viewer).with_description(
                    "Log Viewer builds and captures its main window and dialogs",
                ));
            registry.register(
                Scenario::new("http_inspector", http_inspector).with_description(
                    "HTTP Inspector builds and captures its main window and dialogs",
                ),
            );
            registry
                .register(Scenario::new("job_runner", job_runner).with_description(
                    "Job Runner builds and captures its main window and dialogs",
                ));
            registry.register(
                Scenario::new("spreadsheet", spreadsheet).with_description(
                    "Spreadsheet builds and captures its main window and dialogs",
                ),
            );
            registry.register(
                Scenario::new("process_monitor", process_monitor).with_description(
                    "Process Monitor builds and captures its main window and confirm dialogs",
                ),
            );
        },
        5,
    );
}
