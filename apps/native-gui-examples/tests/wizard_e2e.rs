//! Setup Wizard E2E test suite.
//!
//! Executes end-to-end user interaction scenarios for the Setup Wizard example
//! using the unified `native_gui::e2e` framework. Tests step-by-step navigation,
//! field validation (name/email/card), plan selection, conditional routing
//! (Free plan skips billing, Pro routes through billing), backward navigation
//! preserving input state, terms agreement gating, and final completion.

#![cfg(feature = "e2e")]

#[path = "../examples/common/wizard_core.rs"]
mod wizard_core;

use std::time::Duration;

use native_gui::e2e::{
    BackendType, HarnessConfig, Locator, Scenario, ScenarioContext, ScenarioRegistry,
};
use native_gui::{ContainerDirection, GuiResult, UiEvent, WidgetId, WidgetKind};
use wizard_core::{Page, Plan, WizardState};

struct WizardAppState {
    _window: WidgetId,
    title_label: WidgetId,
    name_input: WidgetId,
    email_input: WidgetId,
    details_error: WidgetId,
    plan_list: WidgetId,
    card_input: WidgetId,
    billing_error: WidgetId,
    agree_checkbox: WidgetId,
    pages: [WidgetId; 5],
    back_btn: WidgetId,
    next_btn: WidgetId,
    cancel_btn: WidgetId,
    status_label: WidgetId,
    state: WizardState,
    last_event_idx: usize,
}

impl WizardAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("Setup Wizard"))?;
        let root = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(root, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(window, root)?;

        let title_label = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Label, Some("Your details"))?;
        ctx.driver.ui_mut().attach(root, title_label)?;

        // Details page
        let details = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(details, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(root, details)?;

        let name_input = ctx.driver.ui_mut().create(WidgetKind::TextInput, None)?;
        let email_input = ctx.driver.ui_mut().create(WidgetKind::TextInput, None)?;
        let details_error = ctx.driver.ui_mut().create(WidgetKind::Label, Some(""))?;
        ctx.driver.ui_mut().attach(details, name_input)?;
        ctx.driver.ui_mut().attach(details, email_input)?;
        ctx.driver.ui_mut().attach(details, details_error)?;

        // Plan page
        let plan_page = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(plan_page, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(root, plan_page)?;

        let plan_list = ctx.driver.ui_mut().create(WidgetKind::DataList, None)?;
        let plan_labels = vec![
            "Free".to_string(),
            "Pro - $19/month".to_string(),
            "Team - $49/month".to_string(),
        ];
        ctx.driver
            .ui_mut()
            .set_data_list_items(plan_list, &plan_labels)?;
        ctx.driver.ui_mut().set_selected_index(plan_list, 0)?;
        ctx.driver.ui_mut().attach(plan_page, plan_list)?;

        // Billing page
        let billing = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(billing, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(root, billing)?;

        let card_input = ctx.driver.ui_mut().create(WidgetKind::TextInput, None)?;
        let billing_error = ctx.driver.ui_mut().create(WidgetKind::Label, Some(""))?;
        ctx.driver.ui_mut().attach(billing, card_input)?;
        ctx.driver.ui_mut().attach(billing, billing_error)?;

        // Review page
        let review = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(review, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(root, review)?;

        let agree_checkbox = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Checkbox, Some("I accept the terms of service"))?;
        ctx.driver.ui_mut().attach(review, agree_checkbox)?;

        // Done page
        let done = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(done, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(root, done)?;

        let done_label = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Label, Some("Setup complete."))?;
        ctx.driver.ui_mut().attach(done, done_label)?;

        // Navigation row
        let nav = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(nav, ContainerDirection::Horizontal)?;
        ctx.driver.ui_mut().attach(root, nav)?;

        let back_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Back"))?;
        let next_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Next"))?;
        let cancel_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Cancel"))?;
        let status_label = ctx.driver.ui_mut().create(WidgetKind::Label, Some(""))?;

        ctx.driver.ui_mut().attach(nav, back_btn)?;
        ctx.driver.ui_mut().attach(nav, next_btn)?;
        ctx.driver.ui_mut().attach(nav, cancel_btn)?;
        ctx.driver.ui_mut().attach(root, status_label)?;

        // Show window and root
        ctx.driver.ui_mut().show(window)?;
        ctx.driver.ui_mut().show(root)?;
        ctx.driver.ui_mut().show(title_label)?;
        ctx.driver.ui_mut().show(name_input)?;
        ctx.driver.ui_mut().show(email_input)?;
        ctx.driver.ui_mut().show(details_error)?;
        ctx.driver.ui_mut().show(plan_list)?;
        ctx.driver.ui_mut().show(card_input)?;
        ctx.driver.ui_mut().show(billing_error)?;
        ctx.driver.ui_mut().show(agree_checkbox)?;
        ctx.driver.ui_mut().show(done_label)?;
        ctx.driver.ui_mut().show(nav)?;
        ctx.driver.ui_mut().show(back_btn)?;
        ctx.driver.ui_mut().show(next_btn)?;
        ctx.driver.ui_mut().show(cancel_btn)?;
        ctx.driver.ui_mut().show(status_label)?;

        let pages = [details, plan_page, billing, review, done];

        let mut app = Self {
            _window: window,
            title_label,
            name_input,
            email_input,
            details_error,
            plan_list,
            card_input,
            billing_error,
            agree_checkbox,
            pages,
            back_btn,
            next_btn,
            cancel_btn,
            status_label,
            state: WizardState::new(),
            last_event_idx: 0,
        };

        app.refresh(ctx)?;
        Ok(app)
    }

    fn refresh(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let current_page = self.state.page();
        ctx.driver
            .ui_mut()
            .set_text(self.title_label, current_page.title())?;

        for (idx, page) in Page::ALL.iter().enumerate() {
            let widget = self.pages[idx];
            if *page == current_page {
                ctx.driver.ui_mut().show(widget)?;
            } else {
                ctx.driver.ui_mut().hide(widget)?;
            }
        }

        let finished = current_page == Page::Done || self.state.is_cancelled();
        let action_label = self.state.primary_action_label();
        ctx.driver.ui_mut().set_text(self.next_btn, action_label)?;
        let action_enabled = if finished {
            true
        } else {
            self.state.can_advance()
        };
        ctx.driver
            .ui_mut()
            .set_enabled(self.next_btn, action_enabled)?;
        ctx.driver
            .ui_mut()
            .set_enabled(self.back_btn, current_page != Page::Details && !finished)?;
        ctx.driver
            .ui_mut()
            .set_enabled(self.cancel_btn, !finished)?;

        let details_err = if current_page == Page::Details
            && !self.state.can_advance()
            && self.state.is_edited(Page::Details)
        {
            self.state.validation_for(Page::Details).unwrap_or_default()
        } else {
            String::new()
        };
        ctx.driver
            .ui_mut()
            .set_text(self.details_error, &details_err)?;

        let billing_err = if current_page == Page::Billing
            && !self.state.can_advance()
            && self.state.is_edited(Page::Billing)
        {
            self.state.validation_for(Page::Billing).unwrap_or_default()
        } else {
            String::new()
        };
        ctx.driver
            .ui_mut()
            .set_text(self.billing_error, &billing_err)?;

        let note = if !self.state.note().is_empty() {
            self.state.note().to_owned()
        } else if let Some(reason) = self.state.active_validation_reason() {
            reason
        } else if finished {
            "Setup complete.".to_owned()
        } else {
            format!("Page: {}", current_page.title())
        };
        ctx.driver.ui_mut().set_text(self.status_label, &note)?;

        Ok(())
    }

    fn sync(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let events = ctx.events();
        for ev in &events[self.last_event_idx..] {
            match ev {
                UiEvent::TextChanged { widget_id, text } => {
                    if *widget_id == self.name_input {
                        self.state.set_name(text);
                    } else if *widget_id == self.email_input {
                        self.state.set_email(text);
                    } else if *widget_id == self.card_input {
                        self.state.set_card(text);
                    }
                }
                UiEvent::Toggled { widget_id, checked } => {
                    if *widget_id == self.agree_checkbox {
                        self.state.set_agreed(*checked);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id, index, ..
                } => {
                    if *widget_id == self.plan_list {
                        if let Some(idx) = index {
                            if let Some(&plan) = Plan::ALL.get(*idx) {
                                self.state.set_plan(plan);
                            }
                        }
                    }
                }
                UiEvent::Clicked { widget_id } => {
                    if *widget_id == self.next_btn {
                        if self.state.page() == Page::Done || self.state.is_cancelled() {
                            let _ = self.state.close();
                        } else {
                            let _ = self.state.next();
                        }
                    } else if *widget_id == self.back_btn {
                        let _ = self.state.back();
                    } else if *widget_id == self.cancel_btn {
                        let _ = self.state.cancel();
                    }
                }
                _ => {}
            }
        }
        self.last_event_idx = events.len();
        self.refresh(ctx)?;
        Ok(())
    }
}

fn run_wizard_free_plan_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch setup wizard on Details page");
    let mut app = WizardAppState::build(ctx)?;

    let title = ctx.driver.expect_one(&Locator::id(app.title_label))?;
    assert_eq!(title.text(ctx.driver)?, "Your details");

    let next_btn = ctx.driver.expect_one(&Locator::id(app.next_btn))?;
    let back_btn = ctx.driver.expect_one(&Locator::id(app.back_btn))?;
    let cancel_btn = ctx.driver.expect_one(&Locator::id(app.cancel_btn))?;
    assert!(!next_btn.is_enabled(ctx.driver)?);
    assert!(!back_btn.is_enabled(ctx.driver)?);

    ctx.step("Enter name and verify Next is still disabled without valid email");
    let name_elem = ctx.driver.expect_one(&Locator::id(app.name_input))?;
    name_elem.type_text(ctx.driver, "Alice Smith")?;
    app.sync(ctx)?;
    assert!(!next_btn.is_enabled(ctx.driver)?);
    let details_err = ctx.driver.expect_one(&Locator::id(app.details_error))?;
    assert_eq!(
        details_err.text(ctx.driver)?,
        "Enter a valid email address"
    );
    let status_elem = ctx.driver.expect_one(&Locator::id(app.status_label))?;
    assert_eq!(
        status_elem.text(ctx.driver)?,
        "Enter a valid email address"
    );

    ctx.step("Enter email and verify Next becomes enabled and error clears");
    let email_elem = ctx.driver.expect_one(&Locator::id(app.email_input))?;
    email_elem.type_text(ctx.driver, "alice@example.com")?;
    app.sync(ctx)?;
    assert!(next_btn.is_enabled(ctx.driver)?);
    assert_eq!(details_err.text(ctx.driver)?, "");

    ctx.step("Advance to Plan page (Free plan by default)");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Choose a plan");
    assert!(next_btn.is_enabled(ctx.driver)?);
    assert!(back_btn.is_enabled(ctx.driver)?);

    ctx.step("Advance on Free plan (conditional routing skips Billing to Review)");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Review");
    assert_eq!(next_btn.text(ctx.driver)?, "Finish");
    assert!(!next_btn.is_enabled(ctx.driver)?);

    ctx.step("Test backward navigation to verify entered details are preserved");
    back_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Choose a plan");
    assert_eq!(next_btn.text(ctx.driver)?, "Next");
    back_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Your details");
    assert_eq!(next_btn.text(ctx.driver)?, "Next");
    assert_eq!(app.state.name(), "Alice Smith");
    assert_eq!(app.state.email(), "alice@example.com");

    ctx.step("Navigate forward again to Review page");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Review");
    assert_eq!(next_btn.text(ctx.driver)?, "Finish");

    ctx.step("Accept terms checkbox to unlock Finish");
    let agree_elem = ctx.driver.expect_one(&Locator::id(app.agree_checkbox))?;
    agree_elem.check(ctx.driver, true)?;
    app.sync(ctx)?;
    assert!(next_btn.is_enabled(ctx.driver)?);
    assert_eq!(next_btn.text(ctx.driver)?, "Finish");

    ctx.step("Finish wizard and verify Done page with enabled Close action");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Done");
    assert!(app.state.is_committed());
    assert_eq!(next_btn.text(ctx.driver)?, "Close");
    assert!(next_btn.is_enabled(ctx.driver)?);
    assert!(!back_btn.is_enabled(ctx.driver)?);
    assert!(!cancel_btn.is_enabled(ctx.driver)?);

    ctx.step("Close wizard from Done page");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert!(app.state.is_closed());

    Ok(())
}

fn run_wizard_paid_plan_billing_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch setup wizard");
    let mut app = WizardAppState::build(ctx)?;

    let title = ctx.driver.expect_one(&Locator::id(app.title_label))?;
    let next_btn = ctx.driver.expect_one(&Locator::id(app.next_btn))?;

    ctx.step("Enter user details");
    let name_elem = ctx.driver.expect_one(&Locator::id(app.name_input))?;
    let email_elem = ctx.driver.expect_one(&Locator::id(app.email_input))?;
    name_elem.type_text(ctx.driver, "Bob Builder")?;
    email_elem.type_text(ctx.driver, "bob@enterprise.corp")?;
    app.sync(ctx)?;
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Choose a plan");

    ctx.step("Select Pro paid plan");
    let plan_list_elem = ctx.driver.expect_one(&Locator::id(app.plan_list))?;
    plan_list_elem.select(ctx.driver, 1)?;
    app.sync(ctx)?;
    assert_eq!(app.state.plan(), Plan::Pro);

    ctx.step("Advance to Billing page (paid plan requires card)");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Billing");
    assert!(!next_btn.is_enabled(ctx.driver)?);

    ctx.step("Enter 16-digit card number to enable Next");
    let card_elem = ctx.driver.expect_one(&Locator::id(app.card_input))?;
    card_elem.type_text(ctx.driver, "4111222233334444")?;
    app.sync(ctx)?;
    assert!(next_btn.is_enabled(ctx.driver)?);

    ctx.step("Advance from Billing to Review page");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Review");
    assert_eq!(next_btn.text(ctx.driver)?, "Finish");

    ctx.step("Accept terms and complete wizard");
    let agree_elem = ctx.driver.expect_one(&Locator::id(app.agree_checkbox))?;
    agree_elem.check(ctx.driver, true)?;
    app.sync(ctx)?;
    assert!(next_btn.is_enabled(ctx.driver)?);
    assert_eq!(next_btn.text(ctx.driver)?, "Finish");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(title.text(ctx.driver)?, "Done");
    assert!(app.state.is_committed());
    assert_eq!(next_btn.text(ctx.driver)?, "Close");
    assert!(next_btn.is_enabled(ctx.driver)?);

    ctx.step("Close wizard from Done page");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert!(app.state.is_closed());

    Ok(())
}

fn run_wizard_cancellation_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch setup wizard");
    let mut app = WizardAppState::build(ctx)?;

    let cancel_btn = ctx.driver.expect_one(&Locator::id(app.cancel_btn))?;
    let next_btn = ctx.driver.expect_one(&Locator::id(app.next_btn))?;
    assert!(cancel_btn.is_enabled(ctx.driver)?);

    ctx.step("Cancel wizard from first page");
    cancel_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert!(app.state.is_cancelled());
    assert!(!cancel_btn.is_enabled(ctx.driver)?);
    assert_eq!(next_btn.text(ctx.driver)?, "Close");
    assert!(next_btn.is_enabled(ctx.driver)?);

    ctx.step("Close wizard after cancellation");
    next_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert!(app.state.is_closed());

    Ok(())
}

#[test]
fn test_wizard_e2e_flow() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-wizard"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("wizard_free_plan_flow", run_wizard_free_plan_scenario).with_description(
            "Wizard Free plan: details, plan selection, skip billing, review, commit",
        ),
    );
    registry.register(
        Scenario::new(
            "wizard_paid_plan_flow",
            run_wizard_paid_plan_billing_scenario,
        )
        .with_description("Wizard Paid plan: details, Pro plan, card entry, review, commit"),
    );
    registry.register(
        Scenario::new("wizard_cancellation_flow", run_wizard_cancellation_scenario)
            .with_description("Wizard cancellation from active step"),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 3);
    assert_eq!(report.passed(), 3);
    assert_eq!(report.failed(), 0);
}
