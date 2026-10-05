//! Calendar Planner E2E test suite.
//!
//! Executes end-to-end user interaction scenarios for the Calendar Planner example
//! using the unified `nrg::e2e` framework. Tests date selection, appointment
//! creation, field validation (empty title refusal), appointment list updates,
//! selection, and deletion.

#![cfg(feature = "e2e")]

#[path = "../examples/common/calendar_planner_core.rs"]
mod calendar_planner_core;

use std::time::Duration;

use calendar_planner_core::CalendarPlanner;
use nrg::e2e::{
    BackendType, HarnessConfig, Locator, Scenario, ScenarioContext, ScenarioRegistry,
};
use nrg::{ContainerDirection, GuiError, GuiResult, UiEvent, WidgetId, WidgetKind};

struct PlannerAppState {
    _window: WidgetId,
    date_picker: WidgetId,
    title_input: WidgetId,
    notes_input: WidgetId,
    rows_list: WidgetId,
    add_btn: WidgetId,
    delete_btn: WidgetId,
    status_label: WidgetId,
    planner: CalendarPlanner,
    current_title: String,
    current_notes: String,
    last_event_idx: usize,
}

impl PlannerAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let planner = CalendarPlanner::default();

        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("Calendar Planner"))?;
        let root = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(root, ContainerDirection::Vertical)?;
        ctx.driver.ui_mut().attach(window, root)?;

        let date_picker = ctx.driver.ui_mut().create(WidgetKind::DatePicker, None)?;
        ctx.driver
            .ui_mut()
            .set_date_value(date_picker, planner.selected_date())?;
        ctx.driver.ui_mut().attach(root, date_picker)?;

        let title_input = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::TextInput, None)?;
        ctx.driver.ui_mut().attach(root, title_input)?;

        let notes_input = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::TextInput, None)?;
        ctx.driver.ui_mut().attach(root, notes_input)?;

        let rows_list = ctx.driver.ui_mut().create(WidgetKind::DataList, None)?;
        ctx.driver.ui_mut().attach(root, rows_list)?;

        let actions = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(actions, ContainerDirection::Horizontal)?;
        ctx.driver.ui_mut().attach(root, actions)?;

        let add_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Add"))?;
        let delete_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Delete"))?;
        ctx.driver.ui_mut().attach(actions, add_btn)?;
        ctx.driver.ui_mut().attach(actions, delete_btn)?;

        let status_label = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Label, Some(&planner.message))?;
        ctx.driver.ui_mut().attach(root, status_label)?;

        ctx.driver.ui_mut().show(window)?;
        ctx.driver.ui_mut().show(root)?;
        ctx.driver.ui_mut().show(date_picker)?;
        ctx.driver.ui_mut().show(title_input)?;
        ctx.driver.ui_mut().show(notes_input)?;
        ctx.driver.ui_mut().show(rows_list)?;
        ctx.driver.ui_mut().show(actions)?;
        ctx.driver.ui_mut().show(add_btn)?;
        ctx.driver.ui_mut().show(delete_btn)?;
        ctx.driver.ui_mut().show(status_label)?;

        let mut app = Self {
            _window: window,
            date_picker,
            title_input,
            notes_input,
            rows_list,
            add_btn,
            delete_btn,
            status_label,
            planner,
            current_title: String::new(),
            current_notes: String::new(),
            last_event_idx: 0,
        };

        app.refresh(ctx)?;
        Ok(app)
    }

    fn refresh(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let rows = self.planner.visible_rows();
        ctx.driver
            .ui_mut()
            .set_data_list_items(self.rows_list, &rows)?;
        let has_selection = self.planner.selected_id().is_some();
        ctx.driver
            .ui_mut()
            .set_enabled(self.delete_btn, has_selection)?;
        ctx.driver
            .ui_mut()
            .set_text(self.status_label, &self.planner.message)?;
        Ok(())
    }

    fn change_date(&mut self, ctx: &mut ScenarioContext, iso_date: &str) -> GuiResult<()> {
        ctx.driver.ui_mut().set_date_value(self.date_picker, iso_date)?;
        self.planner
            .set_selected_date(iso_date)
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        self.refresh(ctx)?;
        Ok(())
    }

    fn sync(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let events = ctx.events();
        for ev in &events[self.last_event_idx..] {
            match ev {
                UiEvent::TextChanged { widget_id, text } => {
                    if *widget_id == self.title_input {
                        self.current_title = text.clone();
                    } else if *widget_id == self.notes_input {
                        self.current_notes = text.clone();
                    }
                }
                UiEvent::DateChanged {
                    widget_id,
                    iso_date,
                } => {
                    if *widget_id == self.date_picker {
                        let _ = self.planner.set_selected_date(iso_date);
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    index,
                    ..
                } => {
                    if *widget_id == self.rows_list {
                        if let Some(idx) = index {
                            let _ = self.planner.select_visible(*idx);
                        }
                    }
                }
                UiEvent::Clicked { widget_id } => {
                    if *widget_id == self.add_btn {
                        match self.planner.add(&self.current_title, &self.current_notes) {
                            Ok(_) => {
                                self.current_title.clear();
                                self.current_notes.clear();
                                ctx.driver.ui_mut().set_text(self.title_input, "")?;
                                ctx.driver.ui_mut().set_text(self.notes_input, "")?;
                            }
                            Err(err) => {
                                self.planner.message = err.to_string();
                            }
                        }
                    } else if *widget_id == self.delete_btn {
                        let _ = self.planner.remove_selected();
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

fn run_calendar_planner_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch calendar planner with default date");
    let mut app = PlannerAppState::build(ctx)?;

    let status = ctx.driver.expect_one(&Locator::id(app.status_label))?;
    let title_elem = ctx.driver.expect_one(&Locator::id(app.title_input))?;
    let notes_elem = ctx.driver.expect_one(&Locator::id(app.notes_input))?;
    let add_btn = ctx.driver.expect_one(&Locator::id(app.add_btn))?;
    let delete_btn = ctx.driver.expect_one(&Locator::id(app.delete_btn))?;

    assert_eq!(app.planner.selected_date(), "2026-09-15");
    assert_eq!(delete_btn.is_enabled(ctx.driver)?, false);

    ctx.step("Attempt to add empty title and verify validation error");
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(status.text(ctx.driver)?, "appointment title is required");

    ctx.step("Add first appointment for 2026-09-15");
    title_elem.type_text(ctx.driver, "Architecture Review")?;
    notes_elem.type_text(ctx.driver, "Discuss E2E test harness")?;
    app.sync(ctx)?;
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.planner.visible().len(), 1);
    assert_eq!(app.planner.visible()[0].title, "Architecture Review");
    assert_eq!(app.planner.visible()[0].notes, "Discuss E2E test harness");
    assert_eq!(delete_btn.is_enabled(ctx.driver)?, true);

    ctx.step("Add second appointment for same date");
    title_elem.type_text(ctx.driver, "Sprint Planning")?;
    notes_elem.type_text(ctx.driver, "Wave 25 task breakdown")?;
    app.sync(ctx)?;
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.planner.visible().len(), 2);

    ctx.step("Switch date to 2026-09-16 (should be empty)");
    app.change_date(ctx, "2026-09-16")?;
    assert_eq!(app.planner.selected_date(), "2026-09-16");
    assert_eq!(app.planner.visible().len(), 0);
    assert_eq!(delete_btn.is_enabled(ctx.driver)?, false);

    ctx.step("Switch back to 2026-09-15 and verify appointments present");
    app.change_date(ctx, "2026-09-15")?;
    assert_eq!(app.planner.visible().len(), 2);

    ctx.step("Select and delete first appointment");
    let list_elem = ctx.driver.expect_one(&Locator::id(app.rows_list))?;
    list_elem.select(ctx.driver, 0)?;
    app.sync(ctx)?;
    assert_eq!(delete_btn.is_enabled(ctx.driver)?, true);

    delete_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert_eq!(app.planner.visible().len(), 1);
    assert_eq!(app.planner.visible()[0].title, "Sprint Planning");

    Ok(())
}

#[test]
fn test_calendar_planner_e2e_flow() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("nrg-e2e-planner"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("calendar_planner_flow", run_calendar_planner_scenario)
            .with_description("Calendar Planner: appointment creation, date switching, deletion"),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 1);
    assert_eq!(report.passed(), 1);
    assert_eq!(report.failed(), 0);
}
