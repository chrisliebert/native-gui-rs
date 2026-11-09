//! Driver E2E coverage for editor suite apps, with named captures of
//! file choosers, color/font dialogs, and other interaction-only views.

#![cfg(feature = "e2e")]

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_editors.rs"]
mod showcase_editors;

#[path = "suite_e2e_support.rs"]
mod suite_e2e_support;

use native_gui::e2e::{Scenario, ScenarioContext};
use native_gui::GuiResult;
use showcase_editors::markpad::MarkPad;
#[allow(unused_imports)]
use showcase_editors::*;
use suite_e2e_support::{
    capture_interaction_surfaces, capture_main, drain_events, register_and_run, run_app,
};

fn notepad(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build notepad");
    let mut app = NotepadApp::build(ctx.driver.ui_mut(), sample_notepad_text())?;
    capture_main(ctx, "notepad")?;
    let mut cursor = ctx.events().len();
    let _ = suite_e2e_support::try_click_kind(ctx, native_gui::WidgetKind::FileChooserDialog);
    drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, event))?;
    capture_interaction_surfaces(ctx, "notepad")?;
    Ok(())
}

fn markpad(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, MarkPad::from_text(sample_markdown()), "markpad")
}

fn wysiwyg(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build wysiwyg");
    let mut app = WysiwygApp::build(ctx.driver.ui_mut(), Some(sample_wysiwyg_document()))?;
    capture_main(ctx, "wysiwyg")?;
    let mut cursor = ctx.events().len();
    let _ = suite_e2e_support::try_click_text(
        ctx,
        &["Preferences...", "Preferences…", "Preferences", "Open"],
    );
    drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, event))?;
    capture_interaction_surfaces(ctx, "wysiwyg")?;
    Ok(())
}

fn paint(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    ctx.step("build paint");
    let mut app = PaintApp::build(ctx.driver.ui_mut(), sample_paint_document())?;
    capture_main(ctx, "paint")?;
    let mut cursor = ctx.events().len();
    let _ = suite_e2e_support::try_click_kind(ctx, native_gui::WidgetKind::ColorDialog)
        || suite_e2e_support::try_click_kind(ctx, native_gui::WidgetKind::FileChooserDialog)
        || suite_e2e_support::try_click_text(
            ctx,
            &["More colors…", "More colors...", "Open Image"],
        );
    drain_events(ctx, &mut cursor, |ui, event| app.handle_event(ui, event))?;
    capture_interaction_surfaces(ctx, "paint")?;
    Ok(())
}

fn todo_board(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, TodoBoardApp::new(), "todo_board")
}

#[test]
fn editor_suite_apps_have_e2e_coverage_and_named_captures() {
    register_and_run(
        "native-gui-e2e-suite-editor",
        |registry| {
            registry.register(
                Scenario::new("notepad", notepad).with_description(
                    "Notepad builds and captures its main window and file dialogs",
                ),
            );
            registry.register(
                Scenario::new("markpad", markpad).with_description(
                    "MarkPad builds and captures its main window and file dialogs",
                ),
            );
            registry.register(Scenario::new("wysiwyg", wysiwyg).with_description(
                "WYSIWYG designer builds and captures its main window and dialogs",
            ));
            registry.register(Scenario::new("paint", paint).with_description(
                "Drawing Board builds and captures its main window, color picker, and file dialogs",
            ));
            registry
                .register(Scenario::new("todo_board", todo_board).with_description(
                    "Todo Board builds and captures its main window and dialogs",
                ));
        },
        5,
    );
}
