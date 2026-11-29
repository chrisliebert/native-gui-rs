//! Native setup wizard: the WXEX-003 example pair's native twin.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).
//!
//! The whole flow lives in `examples/common/wizard_core.rs`; this file is
//! composition only — one container per page switched with `Ui::show`/`Ui::hide`,
//! Back/Next/Cancel buttons, and a status line. There is deliberately no
//! `WidgetKind::Wizard`: the shared widget set is enough.
//!
//! The headless counterpart is `examples/mock_wizard.rs`.

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/wizard_core.rs"]
mod wizard_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_forms.rs"]
mod showcase_forms;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, ThemeMode, ThemeOverride, Ui, UiEvent,
    WidgetId, WidgetKind,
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
    details_error: WidgetId,
    billing_error: WidgetId,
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
        let mut state = WizardState::new();
        state.set_name("Jane Doe");
        state.set_email("jane.doe@example.com");
        Self { state, ids: None }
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
    let title_height = 34;

    let window = ui
        .create(WidgetKind::Window, Some("Setup Wizard"))
        .expect("window should be created");
    ui.set_size(window, 720, 520).expect("size window");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.set_container_padding(root, margin)
        .expect("root padding");
    ui.set_container_gap(root, spacing.md).expect("root gap");
    ui.attach(window, root).expect("attach root");

    let title = ui
        .create(WidgetKind::Label, Some(state.page().title()))
        .expect("title should be created");
    ui.attach(root, title).expect("attach title");
    ui.set_min_size(title, 0, title_height)
        .expect("title minimum");
    ui.set_theme_override(
        title,
        ThemeOverride::FontSize(theme.typography.heading_size),
    )
    .expect("title typography");

    // --- Details page -------------------------------------------------------
    let details = ui
        .create(WidgetKind::Container, None)
        .expect("details page should be created");
    ui.set_container_direction(details, ContainerDirection::Vertical)
        .expect("details direction");
    ui.set_container_padding(details, spacing.md)
        .expect("details padding");
    ui.set_container_gap(details, spacing.md)
        .expect("details gap");
    ui.attach(root, details).expect("attach details page");
    ui.set_min_size(details, 0, 300).expect("details minimum");
    ui.set_flex_grow(details, 1.0).expect("details grow");

    let name_label = ui
        .create(WidgetKind::Label, Some("Name"))
        .expect("name label should be created");
    ui.attach(details, name_label).expect("attach name label");
    ui.set_min_size(name_label, 0, 20)
        .expect("name label minimum");

    let name_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("name input should be created");
    ui.attach(details, name_input).expect("attach name input");
    ui.set_min_size(name_input, 320, 28)
        .expect("name input minimum");
    ui.set_text(name_input, state.name()).expect("seed name");

    let email_label = ui
        .create(WidgetKind::Label, Some("Email"))
        .expect("email label should be created");
    ui.attach(details, email_label).expect("attach email label");
    ui.set_min_size(email_label, 0, 20)
        .expect("email label minimum");

    let email_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("email input should be created");
    ui.attach(details, email_input).expect("attach email input");
    ui.set_min_size(email_input, 320, 28)
        .expect("email input minimum");
    ui.set_text(email_input, state.email()).expect("seed email");

    let details_error = ui
        .create(WidgetKind::Label, Some(""))
        .expect("details error label should be created");
    ui.attach(details, details_error)
        .expect("attach details error label");
    ui.set_min_size(details_error, 0, 20)
        .expect("details error minimum");
    let _ = ui.set_theme_override(details_error, ThemeOverride::Foreground(theme.colors.error));

    // --- Plan page ----------------------------------------------------------
    let plan_page = ui
        .create(WidgetKind::Container, None)
        .expect("plan page should be created");
    ui.set_container_direction(plan_page, ContainerDirection::Vertical)
        .expect("plan page direction");
    ui.set_container_padding(plan_page, spacing.md)
        .expect("plan page padding");
    ui.set_container_gap(plan_page, spacing.md)
        .expect("plan page gap");
    ui.attach(root, plan_page).expect("attach plan page");
    ui.set_min_size(plan_page, 0, 300)
        .expect("plan page minimum");
    ui.set_flex_grow(plan_page, 1.0).expect("plan page grow");

    let plan_label = ui
        .create(WidgetKind::Label, Some("Plan"))
        .expect("plan label should be created");
    ui.attach(plan_page, plan_label).expect("attach plan label");
    ui.set_min_size(plan_label, 0, 20)
        .expect("plan label minimum");

    let plan_list = ui
        .create(WidgetKind::DataList, None)
        .expect("plan list should be created");
    ui.set_accessible_name(plan_list, "Plan")
        .expect("name plan_list");
    ui.attach(plan_page, plan_list).expect("attach plan list");
    ui.set_min_size(plan_list, 320, 120)
        .expect("plan list minimum");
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
    ui.set_container_direction(billing, ContainerDirection::Vertical)
        .expect("billing direction");
    ui.set_container_padding(billing, spacing.md)
        .expect("billing padding");
    ui.set_container_gap(billing, spacing.md)
        .expect("billing gap");
    ui.attach(root, billing).expect("attach billing page");
    ui.set_min_size(billing, 0, 300).expect("billing minimum");
    ui.set_flex_grow(billing, 1.0).expect("billing grow");

    let card_label = ui
        .create(WidgetKind::Label, Some("Card number"))
        .expect("card label should be created");
    ui.attach(billing, card_label).expect("attach card label");
    ui.set_min_size(card_label, 0, 20)
        .expect("card label minimum");

    let card_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("card input should be created");
    ui.attach(billing, card_input).expect("attach card input");
    ui.set_min_size(card_input, 320, 28)
        .expect("card input minimum");
    ui.set_text(card_input, state.card()).expect("seed card");

    let billing_error = ui
        .create(WidgetKind::Label, Some(""))
        .expect("billing error label should be created");
    ui.attach(billing, billing_error)
        .expect("attach billing error label");
    ui.set_min_size(billing_error, 0, 20)
        .expect("billing error minimum");
    let _ = ui.set_theme_override(billing_error, ThemeOverride::Foreground(theme.colors.error));

    // --- Review page --------------------------------------------------------
    let review = ui
        .create(WidgetKind::Container, None)
        .expect("review page should be created");
    ui.set_container_direction(review, ContainerDirection::Vertical)
        .expect("review direction");
    ui.set_container_padding(review, spacing.md)
        .expect("review padding");
    ui.set_container_gap(review, spacing.md)
        .expect("review gap");
    ui.attach(root, review).expect("attach review page");
    ui.set_min_size(review, 0, 300).expect("review minimum");
    ui.set_flex_grow(review, 1.0).expect("review grow");

    let summary_rows = state.summary();
    let mut summary_ids = [WidgetId(0); 4];
    for (index, (key, value)) in summary_rows.iter().enumerate() {
        let label = ui
            .create(WidgetKind::Label, Some(&format!("{key}: {value}")))
            .expect("summary row should be created");
        ui.attach(review, label).expect("attach summary row");
        ui.set_min_size(label, 0, 24).expect("summary row minimum");
        summary_ids[index] = label;
    }

    let agree = ui
        .create(WidgetKind::Checkbox, Some("I accept the terms of service"))
        .expect("agreement checkbox should be created");
    ui.attach(review, agree).expect("attach agreement checkbox");
    ui.set_min_size(agree, 320, 24).expect("agreement minimum");

    // --- Done page ----------------------------------------------------------
    let done = ui
        .create(WidgetKind::Container, None)
        .expect("done page should be created");
    ui.set_container_direction(done, ContainerDirection::Vertical)
        .expect("done direction");
    ui.set_container_padding(done, spacing.md)
        .expect("done padding");
    ui.set_container_gap(done, spacing.md).expect("done gap");
    ui.attach(root, done).expect("attach done page");
    ui.set_min_size(done, 0, 300).expect("done minimum");
    ui.set_flex_grow(done, 1.0).expect("done grow");

    let done_label = ui
        .create(WidgetKind::Label, Some("Setup complete."))
        .expect("done label should be created");
    ui.attach(done, done_label).expect("attach done label");
    ui.set_min_size(done_label, 0, 24)
        .expect("done label minimum");

    let hint = ui
        .create(WidgetKind::Label, Some("Your choices were recorded."))
        .expect("hint should be created");
    ui.attach(done, hint).expect("attach hint");
    ui.set_min_size(hint, 0, 24).expect("hint minimum");

    // --- Navigation ---------------------------------------------------------
    let nav = ui
        .create(WidgetKind::Container, None)
        .expect("nav row should be created");
    ui.set_container_direction(nav, ContainerDirection::Horizontal)
        .expect("nav direction");
    ui.set_container_gap(nav, spacing.md).expect("nav gap");
    ui.attach(root, nav).expect("attach nav");

    let back = ui
        .create(WidgetKind::Button, Some("Back"))
        .expect("back button should be created");
    ui.attach(nav, back).expect("attach back button");
    ui.set_size(back, 100, 32).expect("size back button");
    ui.set_icon(back, Some(IconRole::NavigateBack))
        .expect("back icon");

    let next = ui
        .create(WidgetKind::Button, Some("Next"))
        .expect("next button should be created");
    ui.attach(nav, next).expect("attach next button");
    ui.set_size(next, 100, 32).expect("size next button");
    ui.set_icon(next, Some(IconRole::NavigateForward))
        .expect("next icon");

    let cancel = ui
        .create(WidgetKind::Button, Some("Cancel"))
        .expect("cancel button should be created");
    ui.attach(nav, cancel).expect("attach cancel button");
    ui.set_size(cancel, 100, 32).expect("size cancel button");
    ui.set_icon(cancel, Some(IconRole::Stop))
        .expect("cancel icon");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label should be created");
    ui.attach(root, status).expect("attach status label");
    ui.set_min_size(status, 0, 24).expect("status minimum");
    ui.set_layout_root(window).expect("layout root");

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
        details_error,
        billing_error,
        back,
        next,
        cancel,
        status,
    };
    Ok(ids)
}

/// Applies the state to the widget tree: page visibility, controls, and status.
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

    let details_err = if state.page() == Page::Details
        && !state.can_advance()
        && state.is_edited(Page::Details)
    {
        state.validation_for(Page::Details).unwrap_or_default()
    } else {
        String::new()
    };
    let _ = ui.set_text(ids.details_error, &details_err);

    let billing_err = if state.page() == Page::Billing
        && !state.can_advance()
        && state.is_edited(Page::Billing)
    {
        state.validation_for(Page::Billing).unwrap_or_default()
    } else {
        String::new()
    };
    let _ = ui.set_text(ids.billing_error, &billing_err);

    let finished = state.page() == Page::Done || state.is_cancelled();
    let action_label = state.primary_action_label();
    let _ = ui.set_text(ids.next, action_label);
    let action_enabled = if finished { true } else { state.can_advance() };
    let _ = ui.set_enabled(ids.next, action_enabled);
    let _ = ui.set_enabled(ids.back, state.page() != Page::Details && !finished);
    let _ = ui.set_enabled(ids.cancel, !finished);

    let next_icon = match state.page() {
        Page::Done => Some(IconRole::Close),
        _ if state.is_cancelled() => Some(IconRole::Close),
        _ => Some(IconRole::NavigateForward),
    };
    let _ = ui.set_icon(ids.next, next_icon);

    let status = if !state.note().is_empty() {
        state.note().to_owned()
    } else if let Some(reason) = state.active_validation_reason() {
        reason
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
                    "Check the summary, then choose Finish to complete.".to_owned()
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
    /// shell refresh inline.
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
                if self.state.page() == Page::Done || self.state.is_cancelled() {
                    self.state.close();
                    return Ok(AppFlow::Exit);
                } else {
                    self.state.next();
                }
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

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_forms::wizard_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsWizard",
            "Setup Wizard",
            showcase::Showcased::from_env(showcase_forms::ShowcaseWizardApp::new(), tour),
        );
    }
    platform_backend::run_app("NativeGuiRsWizard", "Setup Wizard", WizardApp::new())
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
    Ok(())
}
