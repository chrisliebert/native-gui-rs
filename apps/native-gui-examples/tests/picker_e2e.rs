//! Picker dialog E2E reference suite (B-766, B-899, B-904, ADV-003 C1-F3).
//!
//! Tests ColorDialog and FontDialog using the unified `native_gui::e2e` framework
//! with ScenarioRegistry, HarnessConfig, and Locator-based DialogHandle interaction
//! for live preview, simulated responses, accept/cancel, and event verification.

#![cfg(feature = "e2e")]

use std::time::Duration;

use native_gui::e2e::{
    BackendType, HarnessConfig, Locator, Scenario, ScenarioContext, ScenarioRegistry,
};
use native_gui::{
    ColorDialogData, FontDescriptor, FontDialogData, GuiResult, Rgba, UiEvent, WidgetKind,
};

fn run_picker_dialogs_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Create and configure ColorDialog");
    let color_dlg = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::ColorDialog, Some("Select Color"))?;
    let expected_color = Rgba::new(0, 255, 0, 255);
    ctx.driver
        .ui_mut()
        .set_color_dialog_data(color_dlg, ColorDialogData::new(expected_color))?;
    ctx.driver.ui_mut().show(color_dlg)?;

    let mut color_handle = ctx
        .driver
        .expect_dialog(&Locator::kind(WidgetKind::ColorDialog))?;

    ctx.step("Accept ColorDialog and verify UiEvent::ColorSelected");
    color_handle.accept(ctx.driver)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::ColorSelected {
            widget_id: color_dlg,
            color: Some(expected_color)
        })
    );

    ctx.step("Cancel ColorDialog and verify UiEvent::ColorSelected with None");
    color_handle.cancel(ctx.driver)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::ColorSelected {
            widget_id: color_dlg,
            color: None
        })
    );

    ctx.step("Create and configure FontDialog");
    let font_dlg = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::FontDialog, Some("Select Font"))?;
    let expected_font = FontDescriptor::new("Helvetica", 14.0);
    ctx.driver
        .ui_mut()
        .set_font_dialog_data(font_dlg, FontDialogData::new(expected_font.clone()))?;
    ctx.driver.ui_mut().show(font_dlg)?;

    let mut font_handle = ctx
        .driver
        .expect_dialog(&Locator::kind(WidgetKind::FontDialog))?;

    ctx.step("Accept FontDialog and verify UiEvent::FontSelected");
    font_handle.accept(ctx.driver)?;
    assert!(matches!(
        ctx.events().last(),
        Some(UiEvent::FontSelected {
            widget_id,
            selection: Some((desc, _))
        }) if *widget_id == font_dlg && desc.family == "Helvetica"
    ));

    ctx.step("Cancel FontDialog and verify UiEvent::FontSelected with None");
    font_handle.cancel(ctx.driver)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::FontSelected {
            widget_id: font_dlg,
            selection: None
        })
    );

    Ok(())
}

#[test]
fn test_picker_dialogs_e2e() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-pickers"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("picker_dialogs_e2e", run_picker_dialogs_scenario).with_description(
            "Picker dialog flows: ColorDialog and FontDialog simulated responses",
        ),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 1);
    assert_eq!(report.passed(), 1);
    assert_eq!(report.failed(), 0);
}
