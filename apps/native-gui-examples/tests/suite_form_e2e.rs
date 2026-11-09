//! Driver E2E coverage for form and utility suite apps, with named captures
//! of dialogs and wizard pages that are not the resting main window.

#![cfg(feature = "e2e")]

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_forms.rs"]
mod showcase_forms;

#[path = "suite_e2e_support.rs"]
mod suite_e2e_support;

use std::path::PathBuf;

use native_gui::e2e::{Scenario, ScenarioContext};
use native_gui::GuiResult;
#[allow(unused_imports)]
use showcase_forms::*;
use suite_e2e_support::{
    capture_interaction_surfaces, capture_main, drain_app, register_and_run, run_app,
    try_click_text,
};

fn calculator(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseCalculatorApp::new(), "calculator")
}

fn calendar_planner(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseCalendarPlannerApp::new(), "calendar_planner")
}

fn preferences(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcasePreferencesApp::new(), "preferences")
}

fn wizard(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build wizard");
    let mut app = ShowcaseWizardApp::new();
    let _window = native_gui::app::App::<native_gui::backend::mock::MockBackend>::build(
        &mut app,
        ctx.driver.ui_mut(),
    )?;
    capture_main(ctx, "wizard")?;
    let mut cursor = ctx.events().len();
    if try_click_text(ctx, &["Next", "Next >", "Continue"]) {
        drain_app(&mut app, ctx, &mut cursor)?;
        ctx.capture_viewport("wizard_next")?;
    }
    capture_interaction_surfaces(ctx, "wizard")?;
    Ok(())
}

fn controls_lab(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseControlsLabApp::new(), "controls_lab")
}

fn example_browser(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    run_app(ctx, ShowcaseExampleBrowserApp::new(root), "example_browser")
}

fn socket_chat(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseSocketChatApp::new(), "socket_chat")
}

#[test]
fn form_suite_apps_have_e2e_coverage_and_named_captures() {
    register_and_run(
        "native-gui-e2e-suite-form",
        |registry| {
            registry.register(
                Scenario::new("calculator", calculator)
                    .with_description("Calculator builds and captures its main window"),
            );
            registry.register(
                Scenario::new("calendar_planner", calendar_planner).with_description(
                    "Calendar Planner builds and captures its main window and dialogs",
                ),
            );
            registry.register(
                Scenario::new("preferences", preferences)
                    .with_description("Preferences builds and captures its settings window"),
            );
            registry.register(Scenario::new("wizard", wizard).with_description(
                "Setup Wizard builds, captures the first page, and the page after Next",
            ));
            registry.register(
                Scenario::new("controls_lab", controls_lab).with_description(
                    "Controls Lab builds and captures its main window and dialogs",
                ),
            );
            registry.register(
                Scenario::new("example_browser", example_browser)
                    .with_description("Example Browser builds and captures its main window"),
            );
            registry.register(
                Scenario::new("socket_chat", socket_chat)
                    .with_description("Socket Chat builds and captures its main window"),
            );
        },
        7,
    );
}
