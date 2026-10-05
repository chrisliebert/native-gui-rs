//! Picker dialog E2E reference suite (B-766, B-899, ADV-003 C1-F3).
//!
//! Tests ColorDialog and FontDialog using the e2e DialogHandle for selection events, Mock injection, accept/cancel flows. Integrated with the reference suites pattern. (Note: full Driver construction aligned with e2e_reference_suites.rs and harness.rs.)

#![cfg(feature = "e2e")]

use nrg::backend::mock::MockBackend;
use nrg::e2e::dialog::DialogHandle;
use nrg::{ColorDialogData, FontDescriptor, FontDialogData, Rgba, UiEvent, WidgetKind};
use nrg::e2e::{HarnessConfig, ScenarioRegistry};
use std::time::Duration;

fn picker_scenario(ctx: &mut nrg::e2e::ScenarioContext) -> nrg::GuiResult<()> {
    let color_id = ctx.driver.ui_mut().create(WidgetKind::ColorDialog, Some("Color"))?;
    let data = ColorDialogData::new(Rgba::new(255, 0, 0, 255));
    let _ = ctx.driver.ui_mut().set_color_dialog_data(color_id, data);
    let mut dlg = DialogHandle::new(color_id, WidgetKind::ColorDialog);
    let _ = ctx.driver.ui_mut().show(color_id);

    // Mock injection for test
    let green = Rgba::new(0, 255, 0, 255);
    let backend: &mut MockBackend = ctx.driver.ui_mut().backend_mut().as_any_mut().downcast_mut().expect("mock");
    backend.inject_color_dialog_result(color_id, Some(green));
    let _ = ctx.driver.pump();

    let _ = dlg.accept(ctx.driver);

    // Font
    let font_id = ctx.driver.ui_mut().create(WidgetKind::FontDialog, Some("Font"))?;
    let fdata = FontDialogData::new(FontDescriptor::new("Arial", 12.0));
    let _ = ctx.driver.ui_mut().set_font_dialog_data(font_id, fdata);
    let mut fdlg = DialogHandle::new(font_id, WidgetKind::FontDialog);
    let _ = ctx.driver.ui_mut().show(font_id);

    let helv = FontDescriptor::new("Helvetica", 14.0);
    let backend2: &mut MockBackend = ctx.driver.ui_mut().backend_mut().as_any_mut().downcast_mut().expect("mock");
    backend2.inject_font_dialog_result(font_id, Some((helv.clone(), Default::default())));
    let _ = ctx.driver.pump();

    let _ = fdlg.cancel(ctx.driver);

    Ok(())
}

#[test]
fn test_picker_dialogs_e2e() {
    let config = HarnessConfig::default();
    let mut registry = ScenarioRegistry::new();
    registry.register("picker_dialogs", picker_scenario);
    let results = registry.run_all(&config);
    for r in results {
        assert!(r.success, "Picker E2E failed: {:?}", r.error);
    }
}

#[test]
fn picker_e2e_requires_e2e_feature() {
    #[cfg(not(feature = "e2e"))]
    compile_error!("Run with --features e2e (see test-plan.md B-899)");
    println!("Picker E2E suite ready.");
}
