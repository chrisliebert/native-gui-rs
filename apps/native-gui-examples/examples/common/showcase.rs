//! Action showcase tours (B-1037 / B-1038).
//!
//! A tour lists every user-facing action of one app example as a [`Step`].
//! A step is a short script of real inputs (menu picks, button clicks, typed
//! text, file choices, grid clicks), and the runner dispatches each one
//! through the app's own event handler. A tour therefore exercises the same
//! code path a user does, on every backend.
//!
//! The same tour drives three consumers:
//!
//! - **Native screenshots.** A `gui_*` binary started with
//!   `NATIVE_GUI_SHOWCASE_STEP=<id>` replays that step before its event loop, so the
//!   capture lane saves one PNG per action under
//!   `docs/screenshots/<platform>/showcase/<app>/<id>.png`.
//!   `NATIVE_GUI_SHOWCASE_LIST=1` prints the step ids and exits.
//! - **Headless e2e.** `apps/native-gui-examples/tests/showcase_tours.rs` replays every
//!   step on the Mock backend and checks its visible expectation. It also checks
//!   that every menu item and button is reached by some step or excluded with a
//!   stated reason.
//! - **Docs.** The same test keeps `docs/screenshots/showcase.json` in sync,
//!   and `scripts/update_screenshot_gallery.py` renders it into
//!   `docs/showcase/<app>.md`.

use native_gui::{App, AppFlow, Backend, GuiResult, MenuId, MenuItemId, Ui, UiEvent, WidgetId};

/// Environment variable that makes a showcase-aware binary print its catalog
/// (one step id per line) and exit without opening a window.
pub const LIST_VAR: &str = "NATIVE_GUI_SHOWCASE_LIST";
/// Environment variable naming the step a binary replays after startup.
pub const STEP_VAR: &str = "NATIVE_GUI_SHOWCASE_STEP";

/// One scripted input, dispatched exactly like the native event it models.
#[derive(Debug, Clone)]
pub enum Input {
    /// A menu-bar pick (`UiEvent::MenuItemSelected`).
    Menu(MenuId, MenuItemId),
    /// A button press (`UiEvent::Clicked`).
    Click(WidgetId),
    /// Typing into a text widget: the text is applied, then `TextChanged` fires.
    Type(WidgetId, String),
    /// A file-chooser answer or a by-text pick (`SelectionChanged`, no index).
    Choose(WidgetId, String),
    /// A list or combo pick by position (`SelectionChanged` with an index).
    Select(WidgetId, usize, Option<String>),
    /// A data-grid cell click (`GridCellClicked`).
    GridCell(WidgetId, usize, usize),
    /// A primary-button press on a canvas at logical coordinates
    /// (`PointerDown`).
    Pointer(WidgetId, f32, f32),
}

/// What a step must leave on screen: `widget` contains `contains`.
#[derive(Clone, Copy)]
pub struct Expect<A> {
    pub widget: fn(&A) -> Option<WidgetId>,
    pub contains: &'static str,
}

/// One documented action of an app.
pub struct Step<A> {
    /// Stable slug; also the screenshot file stem.
    pub id: &'static str,
    /// Short caption for the gallery.
    pub title: &'static str,
    /// Where the user triggers it, for example `View › ER Diagram`.
    pub trigger: &'static str,
    /// What the screenshot shows.
    pub description: &'static str,
    /// The inputs that reach the documented state, in order.
    pub script: fn(&A) -> Vec<Input>,
    /// Visible-state assertion checked by the headless suite.
    pub expect: Option<Expect<A>>,
}

/// An action that is intentionally not captured, with the reason.
pub struct Exclusion {
    /// The menu-item or button label as shown to the user.
    pub label: &'static str,
    pub reason: &'static str,
}

/// The full action catalog of one app example.
pub struct Tour<A> {
    /// Example name, for example `gui_sqlite_explorer`.
    pub app: &'static str,
    pub title: &'static str,
    /// One-paragraph description of the sample data the tour runs against.
    pub sample_data: &'static str,
    pub steps: Vec<Step<A>>,
    pub exclusions: Vec<Exclusion>,
    /// `(button label, step id)` pairs: toolbar buttons that duplicate the
    /// menu command a step ends with. The headless suite replays the step with
    /// the button click instead and requires identical visible state.
    pub twins: Vec<(&'static str, &'static str)>,
}

impl<A> Tour<A> {
    pub fn step(&self, id: &str) -> Option<&Step<A>> {
        self.steps.iter().find(|step| step.id == id)
    }
}

/// What the current process was asked to do.
pub enum Mode {
    /// Ordinary interactive launch.
    Normal,
    /// Print the step catalog and exit.
    List,
    /// Replay the named step after startup.
    Step(String),
}

/// Reads [`LIST_VAR`] / [`STEP_VAR`].
pub fn mode_from_env() -> Mode {
    if std::env::var(LIST_VAR).is_ok_and(|value| !value.is_empty() && value != "0") {
        return Mode::List;
    }
    match std::env::var(STEP_VAR) {
        Ok(id) if !id.trim().is_empty() => Mode::Step(id.trim().to_owned()),
        _ => Mode::Normal,
    }
}

/// Prints one step id per line (the capture lanes' enumeration contract).
pub fn print_step_ids<A>(tour: &Tour<A>) {
    for step in &tour.steps {
        println!("{}", step.id);
    }
}

/// Converts one input into the event a native backend would report, applying
/// any widget-side effect (typed text, list highlight) first.
fn to_event<B: Backend>(ui: &mut Ui<B>, input: Input) -> GuiResult<UiEvent> {
    Ok(match input {
        Input::Menu(menu_id, item_id) => UiEvent::MenuItemSelected { menu_id, item_id },
        Input::Click(widget_id) => UiEvent::Clicked { widget_id },
        Input::Type(widget_id, text) => {
            ui.set_text(widget_id, &text)?;
            UiEvent::TextChanged { widget_id, text }
        }
        Input::Choose(widget_id, value) => UiEvent::SelectionChanged {
            widget_id,
            selected: Some(value),
            index: None,
        },
        Input::Select(widget_id, index, selected) => {
            // Lanes without a native highlight still deliver the event.
            let _ = ui.set_selected_index(widget_id, index);
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index: Some(index),
            }
        }
        Input::GridCell(widget_id, row, col) => UiEvent::GridCellClicked {
            widget_id,
            row,
            col,
        },
        Input::Pointer(widget_id, x, y) => UiEvent::PointerDown {
            widget_id,
            x,
            y,
            button: 0,
        },
    })
}

/// Replays `step` against a built app, dispatching through `dispatch`.
/// Returns the events in dispatch order.
pub fn replay<A, B, F>(
    app: &mut A,
    ui: &mut Ui<B>,
    step: &Step<A>,
    dispatch: F,
) -> GuiResult<Vec<UiEvent>>
where
    B: Backend,
    F: FnMut(&mut A, &mut Ui<B>, UiEvent) -> GuiResult<()>,
{
    let inputs = (step.script)(app);
    replay_inputs(app, ui, inputs, dispatch)
}

/// Dispatches an explicit input list (used to swap a menu pick for its
/// toolbar twin).
pub fn replay_inputs<A, B, F>(
    app: &mut A,
    ui: &mut Ui<B>,
    inputs: Vec<Input>,
    mut dispatch: F,
) -> GuiResult<Vec<UiEvent>>
where
    B: Backend,
    F: FnMut(&mut A, &mut Ui<B>, UiEvent) -> GuiResult<()>,
{
    let mut events = Vec::with_capacity(inputs.len());
    for input in inputs {
        let event = to_event(ui, input)?;
        dispatch(app, ui, event.clone())?;
        events.push(event);
    }
    Ok(events)
}

/// Wraps an [`App`] so `app::run` replays one showcase step right after
/// `build`, before the first frame is presented.
pub struct Showcased<A: 'static> {
    inner: A,
    tour: Tour<A>,
    step: Option<String>,
}

impl<A: 'static> Showcased<A> {
    /// Wraps `inner`; the step comes from [`STEP_VAR`].
    pub fn from_env(inner: A, tour: Tour<A>) -> Self {
        let step = match mode_from_env() {
            Mode::Step(id) => Some(id),
            _ => None,
        };
        Self { inner, tour, step }
    }

    /// When no step was requested via environment, fall back to `default_step`.
    pub fn with_default_step(mut self, default_step: &str) -> Self {
        if self.step.is_none() {
            self.step = Some(default_step.to_owned());
        }
        self
    }
}

impl<B: Backend, A: App<B> + 'static> App<B> for Showcased<A> {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = self.inner.build(ui)?;
        if let Some(id) = self.step.take() {
            let step = self.tour.step(&id).ok_or_else(|| {
                native_gui::GuiError::Backend(format!(
                    "{}: unknown showcase step '{id}'",
                    self.tour.app
                ))
            })?;
            replay(&mut self.inner, ui, step, |app, ui, event| {
                app.update(ui, event).map(|_| ())
            })?;
            ui.compute_layout_if_dirty();
        }
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        self.inner.update(ui, event)
    }

    fn finish(&mut self) {
        self.inner.finish();
    }
}
