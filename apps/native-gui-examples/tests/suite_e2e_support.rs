//! Shared helpers for suite-app E2E scenarios that use named captures.

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::e2e::{HarnessConfig, Locator, ScenarioContext, ScenarioRegistry};
use native_gui::{GuiResult, UiEvent, WidgetKind};
use std::time::Duration;

pub fn artifacts_config(subdir: &str) -> HarnessConfig {
    HarnessConfig {
        backend: native_gui::e2e::BackendType::from_env(),
        default_timeout: Duration::from_secs(20),
        step_timeout: Duration::from_secs(8),
        artifacts_root: std::env::temp_dir().join(subdir),
    }
}

pub fn capture_main(ctx: &mut ScenarioContext<'_>, slug: &str) -> GuiResult<()> {
    ctx.step(format!("capture {slug} main window"));
    let name = format!("{slug}_main");
    match ctx.driver.find(&Locator::window()) {
        Ok(Some(window)) => {
            if ctx.capture_window(&name, window.id()).is_err() {
                ctx.capture_viewport(&name)?;
            }
        }
        _ => {
            ctx.capture_viewport(&name)?;
        }
    }
    Ok(())
}

pub fn capture_interaction_surfaces(ctx: &mut ScenarioContext<'_>, slug: &str) -> GuiResult<()> {
    ctx.step(format!("capture {slug} interaction surfaces"));
    show_and_capture_kind(ctx, slug, WidgetKind::FileChooserDialog, "file_dialog");
    show_and_capture_kind(ctx, slug, WidgetKind::ColorDialog, "color_dialog");
    show_and_capture_kind(ctx, slug, WidgetKind::FontDialog, "font_dialog");

    if let Ok(dialogs) = ctx.driver.dialogs() {
        for (index, dialog) in dialogs.iter().enumerate() {
            let name = if index == 0 {
                format!("{slug}_dialog")
            } else {
                format!("{slug}_dialog_{}", index + 1)
            };
            let _ = ctx.capture_dialog(&name, dialog);
        }
    }
    Ok(())
}

fn show_and_capture_kind(
    ctx: &mut ScenarioContext<'_>,
    slug: &str,
    kind: WidgetKind,
    suffix: &str,
) {
    let Ok(elements) = ctx.driver.find_all(&Locator::kind(kind)) else {
        return;
    };
    for (index, element) in elements.iter().enumerate() {
        let id = element.id();
        let _ = ctx.driver.ui_mut().show(id);
        let name = if index == 0 {
            format!("{slug}_{suffix}")
        } else {
            format!("{slug}_{suffix}_{}", index + 1)
        };
        let _ = ctx.capture_window(&name, id);
    }
}

pub fn try_click_text(ctx: &mut ScenarioContext<'_>, labels: &[&str]) -> bool {
    for label in labels {
        match ctx.driver.find(&Locator::text(*label)) {
            Ok(Some(element)) => {
                if element.click(ctx.driver).is_ok() {
                    return true;
                }
            }
            _ => continue,
        }
    }
    false
}

pub fn try_click_kind(ctx: &mut ScenarioContext<'_>, kind: WidgetKind) -> bool {
    let Ok(elements) = ctx.driver.find_all(&Locator::kind(kind)) else {
        return false;
    };
    if let Some(element) = elements.first() {
        return element.click(ctx.driver).is_ok();
    }
    false
}

pub fn drain_events<F>(
    ctx: &mut ScenarioContext<'_>,
    cursor: &mut usize,
    mut dispatch: F,
) -> GuiResult<()>
where
    F: FnMut(&mut native_gui::Ui<native_gui::backend::mock::MockBackend>, UiEvent) -> GuiResult<()>,
{
    let pending: Vec<UiEvent> = ctx.events()[*cursor..].to_vec();
    *cursor = ctx.events().len();
    for event in pending {
        dispatch(ctx.driver.ui_mut(), event)?;
    }
    Ok(())
}

pub fn drain_app<A: App<MockBackend>>(
    app: &mut A,
    ctx: &mut ScenarioContext<'_>,
    cursor: &mut usize,
) -> GuiResult<()> {
    drain_events(ctx, cursor, |ui, event| app.update(ui, event).map(|_| ()))
}

pub fn run_app<A: App<MockBackend>>(
    ctx: &mut ScenarioContext<'_>,
    mut app: A,
    slug: &str,
) -> GuiResult<()> {
    ctx.step(format!("build {slug}"));
    let _window = app.build(ctx.driver.ui_mut())?;
    capture_main(ctx, slug)?;

    let mut cursor = ctx.events().len();
    let _ = try_click_kind(ctx, WidgetKind::FileChooserDialog)
        || try_click_text(
            ctx,
            &[
                "Open...",
                "Open…",
                "Open",
                "Save As...",
                "Save As…",
                "Preferences...",
                "Preferences…",
                "Preferences",
                "Browse...",
                "Browse…",
            ],
        );
    drain_app(&mut app, ctx, &mut cursor)?;
    capture_interaction_surfaces(ctx, slug)?;
    Ok(())
}

pub fn assert_suite_report(report: &native_gui::e2e::HarnessReport, expected: usize) {
    assert_eq!(
        report.total(),
        expected,
        "expected {expected} scenarios, got {}",
        report.total()
    );
    if report.failed() > 0 {
        let failures: Vec<String> = report
            .results
            .iter()
            .filter(|result| result.is_failure())
            .map(|result| format!("{}: {:?}", result.name, result.status))
            .collect();
        panic!("suite e2e failures: {}", failures.join("; "));
    }
    assert_eq!(report.passed(), expected);
    for result in &report.results {
        assert!(
            result
                .captures
                .iter()
                .any(|capture| capture.name.ends_with("_main")),
            "{} did not capture a main window (captures: {:?})",
            result.name,
            result
                .captures
                .iter()
                .map(|capture| capture.name.as_str())
                .collect::<Vec<_>>()
        );
        assert!(
            result.captures.iter().all(|capture| capture.path.exists()),
            "{} named captures must persist after a passing run",
            result.name
        );
    }
}

pub fn register_and_run(
    config_name: &str,
    register: impl FnOnce(&mut ScenarioRegistry),
    expected: usize,
) {
    let mut registry = ScenarioRegistry::new().with_config(artifacts_config(config_name));
    register(&mut registry);
    let report = registry.run_all();
    assert_suite_report(&report, expected);
}
