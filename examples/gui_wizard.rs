//! Native setup wizard: the WXEX-003 example pair's native twin.
//!
//! The whole flow lives in `examples/common/wizard_core.rs`; this file is
//! composition only — one container per page switched with `Ui::show`/`Ui::hide`,
//! Back/Next/Cancel buttons, and a status line. There is deliberately no
//! `WidgetKind::Wizard`: the shared widget set is enough.
//!
//! The headless counterpart is `examples/mock_wizard.rs`.

#[path = "common/wizard_core.rs"]
mod wizard_core;

use native_gui_rs::app::{self, App, AppFlow};
use native_gui_rs::{
    Backend, GuiResult, ThemeMode, ThemeOverride, Ui, UiEvent, WidgetId, WidgetKind,
};
use wizard_core::{Page, Plan, WizardState};

/// Widget ids created by [`build_widgets`].
#[derive(Clone, Copy)]
struct Ids {
    window: WidgetId,
    title: WidgetId,
    name_input: WidgetId,
    email_input: WidgetId,
    plan_list: WidgetId,
    card_input: WidgetId,
    agree: WidgetId,
    pages: [WidgetId; 5],
    summary: [WidgetId; 4],
    back: WidgetId,
    next: WidgetId,
    cancel: WidgetId,
    status: WidgetId,
}

impl Ids {
    fn page_widget(&self, page: Page) -> WidgetId {
        self.pages[page_index(page)]
    }
}

fn page_index(page: Page) -> usize {
    Page::ALL
        .iter()
        .position(|candidate| *candidate == page)
        .unwrap_or(0)
}

/// App state driven by [`app::run`].
struct WizardApp {
    state: WizardState,
    ids: Option<Ids>,
}

impl WizardApp {
    fn new() -> Self {
        Self {
            state: WizardState::new(),
            ids: None,
        }
    }
}

/// Builds the widget tree; returns the ids the event loop works with.
fn build_widgets<B: Backend>(ui: &mut Ui<B>, state: &WizardState) -> GuiResult<Ids> {
    // DX-010 demo-styling contract: app-style examples adopt the built-in
    // theme at startup and take their shell insets and rhythm from the theme
    // spacing scale, so the layout reads natively on every backend.
    ui.set_theme_mode(ThemeMode::Dark)?;
    let theme = ui.theme().clone();
    let spacing = theme.spacing;
    let margin = spacing.xl; // window gutter
    let content_width = 720 - 2 * margin;
    let title_height = 34;
    let page_top = spacing.md + title_height + spacing.md;
    let nav_y = page_top + 360 + spacing.lg;
    let cancel_x = 720 - margin - 100;
    let next_x = cancel_x - spacing.md - 100;
    let back_x = next_x - spacing.md - 100;

    let window = ui
        .create(WidgetKind::Window, Some("Setup Wizard"))
        .expect("window should be created");
    ui.set_size(window, 720, 520).expect("size window");

    let title = ui
        .create(WidgetKind::Label, Some(state.page().title()))
        .expect("title should be created");
    ui.attach(window, title).expect("attach title");
    ui.set_position(title, margin, spacing.md)
        .expect("position title");
    ui.set_size(title, content_width, title_height)
        .expect("size title");
    ui.set_theme_override(
        title,
        ThemeOverride::FontSize(theme.typography.heading_size),
    )
    .expect("title typography");

    // --- Details page -------------------------------------------------------
    let details = ui
        .create(WidgetKind::Container, None)
        .expect("details page should be created");
    ui.attach(window, details).expect("attach details page");
    ui.set_position(details, margin, page_top)
        .expect("position details");
    ui.set_size(details, content_width, 360)
        .expect("size details");

    let name_label = ui
        .create(WidgetKind::Label, Some("Name"))
        .expect("name label should be created");
    ui.attach(details, name_label).expect("attach name label");
    ui.set_position(name_label, 20, 20)
        .expect("position name label");
    ui.set_size(name_label, 200, 20).expect("size name label");

    let name_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("name input should be created");
    ui.attach(details, name_input).expect("attach name input");
    ui.set_position(name_input, 20, 46)
        .expect("position name input");
    ui.set_size(name_input, 320, 28).expect("size name input");
    ui.set_text(name_input, state.name()).expect("seed name");

    let email_label = ui
        .create(WidgetKind::Label, Some("Email"))
        .expect("email label should be created");
    ui.attach(details, email_label).expect("attach email label");
    ui.set_position(email_label, 20, 96)
        .expect("position email label");
    ui.set_size(email_label, 200, 20).expect("size email label");

    let email_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("email input should be created");
    ui.attach(details, email_input).expect("attach email input");
    ui.set_position(email_input, 20, 122)
        .expect("position email input");
    ui.set_size(email_input, 320, 28).expect("size email input");
    ui.set_text(email_input, state.email()).expect("seed email");

    // --- Plan page ----------------------------------------------------------
    let plan_page = ui
        .create(WidgetKind::Container, None)
        .expect("plan page should be created");
    ui.attach(window, plan_page).expect("attach plan page");
    ui.set_position(plan_page, margin, page_top)
        .expect("position plan page");
    ui.set_size(plan_page, content_width, 360)
        .expect("size plan page");

    let plan_label = ui
        .create(WidgetKind::Label, Some("Plan"))
        .expect("plan label should be created");
    ui.attach(plan_page, plan_label).expect("attach plan label");
    ui.set_position(plan_label, 20, 20)
        .expect("position plan label");
    ui.set_size(plan_label, 200, 20).expect("size plan label");

    let plan_list = ui
        .create(WidgetKind::DataList, None)
        .expect("plan list should be created");
    ui.attach(plan_page, plan_list).expect("attach plan list");
    ui.set_position(plan_list, 20, 46)
        .expect("position plan list");
    ui.set_size(plan_list, 320, 120).expect("size plan list");
    let labels: Vec<String> = Plan::ALL
        .iter()
        .map(|plan| plan.label().to_owned())
        .collect();
    ui.set_data_list_items(plan_list, &labels)
        .expect("fill plan list");
    ui.set_selected_index(plan_list, 0)
        .expect("select the first plan");

    // --- Billing page -------------------------------------------------------
    let billing = ui
        .create(WidgetKind::Container, None)
        .expect("billing page should be created");
    ui.attach(window, billing).expect("attach billing page");
    ui.set_position(billing, margin, page_top)
        .expect("position billing");
    ui.set_size(billing, content_width, 360)
        .expect("size billing");

    let card_label = ui
        .create(WidgetKind::Label, Some("Card number"))
        .expect("card label should be created");
    ui.attach(billing, card_label).expect("attach card label");
    ui.set_position(card_label, 20, 20)
        .expect("position card label");
    ui.set_size(card_label, 200, 20).expect("size card label");

    let card_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("card input should be created");
    ui.attach(billing, card_input).expect("attach card input");
    ui.set_position(card_input, 20, 46)
        .expect("position card input");
    ui.set_size(card_input, 320, 28).expect("size card input");
    ui.set_text(card_input, state.card()).expect("seed card");

    // --- Review page --------------------------------------------------------
    let review = ui
        .create(WidgetKind::Container, None)
        .expect("review page should be created");
    ui.attach(window, review).expect("attach review page");
    ui.set_position(review, margin, page_top)
        .expect("position review");
    ui.set_size(review, content_width, 360)
        .expect("size review");

    let summary_rows = state.summary();
    let mut summary_ids = [WidgetId(0); 4];
    for (index, (key, value)) in summary_rows.iter().enumerate() {
        let label = ui
            .create(WidgetKind::Label, Some(&format!("{key}: {value}")))
            .expect("summary row should be created");
        ui.attach(review, label).expect("attach summary row");
        ui.set_position(label, 20, 20 + 28 * index as i32)
            .expect("position summary row");
        ui.set_size(label, 620, 24).expect("size summary row");
        summary_ids[index] = label;
    }

    let agree = ui
        .create(WidgetKind::Checkbox, Some("I accept the terms of service"))
        .expect("agreement checkbox should be created");
    ui.attach(review, agree).expect("attach agreement checkbox");
    ui.set_position(agree, 20, 150)
        .expect("position agreement checkbox");
    ui.set_size(agree, 320, 24)
        .expect("size agreement checkbox");

    // --- Done page ----------------------------------------------------------
    let done = ui
        .create(WidgetKind::Container, None)
        .expect("done page should be created");
    ui.attach(window, done).expect("attach done page");
    ui.set_position(done, margin, page_top)
        .expect("position done page");
    ui.set_size(done, content_width, 360)
        .expect("size done page");

    let done_label = ui
        .create(WidgetKind::Label, Some("Setup complete."))
        .expect("done label should be created");
    ui.attach(done, done_label).expect("attach done label");
    ui.set_position(done_label, 20, 20)
        .expect("position done label");
    ui.set_size(done_label, 620, 24).expect("size done label");

    let hint = ui
        .create(WidgetKind::Label, Some("Your choices were recorded."))
        .expect("hint should be created");
    ui.attach(done, hint).expect("attach hint");
    ui.set_position(hint, 20, 50).expect("position hint");
    ui.set_size(hint, 620, 24).expect("size hint");

    // --- Navigation ---------------------------------------------------------
    let back = ui
        .create(WidgetKind::Button, Some("Back"))
        .expect("back button should be created");
    ui.attach(window, back).expect("attach back button");
    ui.set_position(back, back_x, nav_y)
        .expect("position back button");
    ui.set_size(back, 100, 32).expect("size back button");

    let next = ui
        .create(WidgetKind::Button, Some("Next"))
        .expect("next button should be created");
    ui.attach(window, next).expect("attach next button");
    ui.set_position(next, next_x, nav_y)
        .expect("position next button");
    ui.set_size(next, 100, 32).expect("size next button");

    let cancel = ui
        .create(WidgetKind::Button, Some("Cancel"))
        .expect("cancel button should be created");
    ui.attach(window, cancel).expect("attach cancel button");
    ui.set_position(cancel, cancel_x, nav_y)
        .expect("position cancel button");
    ui.set_size(cancel, 100, 32).expect("size cancel button");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label should be created");
    ui.attach(window, status).expect("attach status label");
    ui.set_position(status, margin, nav_y + 32 + spacing.md)
        .expect("position status label");
    ui.set_size(status, content_width, 24)
        .expect("size status label");

    let ids = Ids {
        window,
        title,
        name_input,
        email_input,
        plan_list,
        card_input,
        agree,
        pages: [details, plan_page, billing, review, done],
        summary: summary_ids,
        back,
        next,
        cancel,
        status,
    };
    Ok(ids)
}

/// Applies the state to the widget tree: page visibility, chrome, and status.
fn refresh<B: Backend>(ui: &mut Ui<B>, ids: Ids, state: &WizardState) {
    let _ = ui.set_text(ids.title, state.page().title());
    for page in Page::ALL {
        let widget = ids.page_widget(page);
        if page == state.page() {
            let _ = ui.show(widget);
        } else {
            let _ = ui.hide(widget);
        }
    }

    let rows = state.summary();
    for (index, (key, value)) in rows.iter().enumerate() {
        if let Some(label) = ids.summary.get(index) {
            let _ = ui.set_text(*label, &format!("{key}: {value}"));
        }
    }

    let finished = state.page() == Page::Done || state.is_cancelled();
    let _ = ui.set_enabled(ids.next, state.can_advance() && !finished);
    let _ = ui.set_enabled(ids.back, state.page() != Page::Details && !finished);
    let _ = ui.set_enabled(ids.cancel, !finished);

    let status = if !state.note().is_empty() {
        state.note().to_owned()
    } else {
        match state.page() {
            Page::Details => "Enter your name and email, then choose Next.".to_owned(),
            Page::Plan => format!(
                "Pick a plan; the current choice is {}. Paid plans ask for billing details next.",
                state.plan().label()
            ),
            Page::Billing => "Enter the card number for the selected plan.".to_owned(),
            Page::Review => {
                if state.agreed() {
                    "Check the summary, then choose Next to finish.".to_owned()
                } else {
                    "Check the summary and accept the terms to finish.".to_owned()
                }
            }
            Page::Done => {
                if state.is_committed() {
                    "Setup complete.".to_owned()
                } else {
                    "Setup finished.".to_owned()
                }
            }
        }
    };
    let _ = ui.set_text(ids.status, &status);
}

impl<B: Backend> App<B> for WizardApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let ids = build_widgets(ui, &self.state)?;
        self.ids = Some(ids);
        refresh(ui, ids, &self.state);
        Ok(ids.window)
    }

    /// One event-loop step; `app::run` hands over `&mut Ui`, so the pages and
    /// chrome refresh inline.
    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let ids = self.ids.expect("build() runs first");

        let mut handled = true;
        match event {
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.name_input => {
                self.state.set_name(text);
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.email_input => {
                self.state.set_email(text);
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.card_input => {
                self.state.set_card(text);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.plan_list => {
                if let Some(plan) = Plan::ALL.get(index) {
                    self.state.set_plan(*plan);
                }
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.agree => {
                self.state.set_agreed(checked);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.back => {
                self.state.back();
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.next => {
                self.state.next();
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.cancel => {
                self.state.cancel();
            }
            _ => handled = false,
        }

        if handled {
            refresh(ui, ids, &self.state);
        }

        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!(
            "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
        );
        return Ok(());
    }

    app::run("Setup Wizard", WizardApp::new())
}
