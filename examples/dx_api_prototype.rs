//! DX research prototype (backlog B-246) — an app-facing layer built on top of
//! the current public API only, proving the ergonomics targeted by
//! `docs/spikes/app-authoring-dx-research.md`.
//!
//! It prototypes the remaining candidate library additions without touching
//! the core:
//!
//! 1. [`Routes`] — lifted into the library (DX-004, `native_gui_rs::Routes`);
//!    the prototype now imports it, and the route translation tests moved to
//!    `src/routes.rs`.
//! 2. [`Bindings`] — retained property writers that skip unchanged values, so
//!    idle event-loop passes perform zero widget writes (the pattern the todo
//!    board hand-rolls with per-column dirty flags, generalized).
//! 3. [`step`] — a message-driven update step where the app's `update` and
//!    `sync` get `&mut Ui` directly (`app.update(ui, msg)`), replacing the
//!    "collect actions, then apply, then render" dance forced by the current
//!    `FnMut(UiEvent)` handler contract.
//!
//! This is a spike artifact, not a supported example: it is intentionally not
//! wired into the example runner scripts. Run it with
//! `cargo test --example dx_api_prototype` or
//! `cargo run --example dx_api_prototype` (both headless, default features).

use std::collections::HashMap;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Backend, GuiResult, Routes, Ui, UiEvent, WidgetId, WidgetKind};

// ---------------------------------------------------------------------------
// Candidate 1: `Routes<M>` — typed event routes.
// ---------------------------------------------------------------------------

// `Routes<M>` lives in the library now (`native_gui_rs::Routes`, DX-004); the
// prototype consumes it directly and its translation tests moved to
// `src/routes.rs`. The rest of this file still exercises the table end to end
// through `step`/`drain`.

// ---------------------------------------------------------------------------
// Candidate 2: `Bindings` — retained, change-only property writers.
// ---------------------------------------------------------------------------

/// Last-written widget property values; `set_*` runs only when a value
/// actually changed. Idle passes therefore touch no native widgets.
#[derive(Default)]
pub struct Bindings {
    text: HashMap<WidgetId, String>,
    checked: HashMap<WidgetId, bool>,
    value: HashMap<WidgetId, i32>,
    enabled: HashMap<WidgetId, bool>,
    rows: HashMap<WidgetId, Vec<String>>,
    writes: usize,
    skipped: usize,
}

impl Bindings {
    /// Widget writes performed since construction (observable in tests).
    pub fn writes(&self) -> usize {
        self.writes
    }

    /// Values that were already up to date and skipped.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    pub fn text<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        id: WidgetId,
        value: &str,
    ) -> GuiResult<bool> {
        if self.text.get(&id).map(String::as_str) == Some(value) {
            self.skipped += 1;
            return Ok(false);
        }
        self.text.insert(id, value.to_owned());
        ui.set_text(id, value)?;
        self.writes += 1;
        Ok(true)
    }

    pub fn checked<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        id: WidgetId,
        value: bool,
    ) -> GuiResult<bool> {
        if self.checked.get(&id) == Some(&value) {
            self.skipped += 1;
            return Ok(false);
        }
        self.checked.insert(id, value);
        ui.set_checked(id, value)?;
        self.writes += 1;
        Ok(true)
    }

    pub fn value<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        id: WidgetId,
        value: i32,
    ) -> GuiResult<bool> {
        if self.value.get(&id) == Some(&value) {
            self.skipped += 1;
            return Ok(false);
        }
        self.value.insert(id, value);
        ui.set_value(id, value)?;
        self.writes += 1;
        Ok(true)
    }

    pub fn enabled<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        id: WidgetId,
        value: bool,
    ) -> GuiResult<bool> {
        if self.enabled.get(&id) == Some(&value) {
            self.skipped += 1;
            return Ok(false);
        }
        self.enabled.insert(id, value);
        ui.set_enabled(id, value)?;
        self.writes += 1;
        Ok(true)
    }

    /// Memoized `set_data_list_items`: a list is reloaded only when its rows
    /// actually changed.
    pub fn rows<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        id: WidgetId,
        value: &[String],
    ) -> GuiResult<bool> {
        if self.rows.get(&id).map(Vec::as_slice) == Some(value) {
            self.skipped += 1;
            return Ok(false);
        }
        self.rows.insert(id, value.to_vec());
        ui.set_data_list_items(id, value)?;
        self.writes += 1;
        Ok(true)
    }
}

// ---------------------------------------------------------------------------
// Candidate 3: a message-driven app step with direct `&mut Ui` access.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum DemoMsg {
    Inc,
    Dec,
    Toggle(bool),
    Submit(String),
    AddNote,
    Select(Option<usize>),
}

/// Widget ids owned by the demo window.
struct DemoIds {
    #[allow(dead_code)]
    window: WidgetId,
    status: WidgetId,
    inc: WidgetId,
    dec: WidgetId,
    toggle: WidgetId,
    progress: WidgetId,
    note_input: WidgetId,
    add_note: WidgetId,
    note_list: WidgetId,
}

struct DemoApp {
    count: i32,
    enabled: bool,
    notes: Vec<String>,
    selected: Option<usize>,
}

impl DemoApp {
    fn new() -> Self {
        Self {
            count: 0,
            enabled: true,
            notes: Vec::new(),
            selected: None,
        }
    }

    /// Builds the widget tree and registers routes in one pass.
    fn build<B: Backend>(ui: &mut Ui<B>, routes: &mut Routes<DemoMsg>) -> GuiResult<DemoIds> {
        let window = ui.create(WidgetKind::Window, Some("DX prototype"))?;
        let status = ui.create(WidgetKind::Label, Some("Count: 0"))?;
        let inc = ui.create(WidgetKind::Button, Some("+1"))?;
        let dec = ui.create(WidgetKind::Button, Some("-1"))?;
        let toggle = ui.create(WidgetKind::Checkbox, Some("Counting enabled"))?;
        let progress = ui.create(WidgetKind::ProgressBar, None)?;
        let note_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let add_note = ui.create(WidgetKind::Button, Some("Add note"))?;
        let note_list = ui.create(WidgetKind::DataList, None)?;

        for child in [status, inc, dec, toggle, progress, note_input, add_note, note_list] {
            ui.attach(window, child)?;
        }

        routes.on(inc, DemoMsg::Inc);
        routes.on(dec, DemoMsg::Dec);
        routes.on(add_note, DemoMsg::AddNote);
        routes.on_event(toggle, |event| match event {
            UiEvent::Toggled { checked, .. } => Some(DemoMsg::Toggle(*checked)),
            _ => None,
        });
        routes.on_event(note_input, |event| match event {
            UiEvent::TextSubmitted { text, .. } => Some(DemoMsg::Submit(text.clone())),
            _ => None,
        });
        routes.on_event(note_list, |event| match event {
            UiEvent::SelectionChanged { index, .. } => Some(DemoMsg::Select(*index)),
            _ => None,
        });

        Ok(DemoIds {
            window,
            status,
            inc,
            dec,
            toggle,
            progress,
            note_input,
            add_note,
            note_list,
        })
    }

    /// Applies one message. `ui` is available directly for the rare
    /// immediate action (clearing the input); everything else flows through
    /// [`Self::sync`] so unchanged properties stay untouched.
    fn update<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        ids: &DemoIds,
        msg: DemoMsg,
    ) -> GuiResult<()> {
        match msg {
            DemoMsg::Inc => {
                if self.enabled {
                    self.count += 1;
                }
            }
            DemoMsg::Dec => {
                if self.enabled {
                    self.count -= 1;
                }
            }
            DemoMsg::Toggle(on) => self.enabled = on,
            DemoMsg::Submit(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    self.notes.push(trimmed.to_owned());
                    ui.set_text(ids.note_input, "")?;
                }
            }
            DemoMsg::AddNote => self.notes.push(format!("Note {}", self.notes.len() + 1)),
            DemoMsg::Select(index) => self.selected = index,
        }
        Ok(())
    }

    /// Retained render pass: reads model state, writes only what changed.
    fn sync<B: Backend>(
        &self,
        ui: &mut Ui<B>,
        ids: &DemoIds,
        bindings: &mut Bindings,
    ) -> GuiResult<()> {
        let selected = self
            .selected
            .map(|index| (index + 1).to_string())
            .unwrap_or_else(|| "none".to_owned());
        bindings.text(
            ui,
            ids.status,
            &format!(
                "Count: {} | notes: {} | selected: {}",
                self.count,
                self.notes.len(),
                selected
            ),
        )?;
        bindings.checked(ui, ids.toggle, self.enabled)?;
        bindings.enabled(ui, ids.inc, self.enabled)?;
        bindings.enabled(ui, ids.dec, self.enabled)?;
        bindings.value(ui, ids.progress, self.count.clamp(0, 100))?;
        bindings.rows(ui, ids.note_list, &self.notes)?;
        Ok(())
    }
}

/// One event-loop step: translate → update → sync.
fn step<B: Backend>(
    ui: &mut Ui<B>,
    app: &mut DemoApp,
    ids: &DemoIds,
    routes: &Routes<DemoMsg>,
    bindings: &mut Bindings,
    event: UiEvent,
) -> GuiResult<bool> {
    let msg = routes.translate(&event);
    let handled = msg.is_some();
    if let Some(msg) = msg {
        app.update(ui, ids, msg)?;
    }
    app.sync(ui, ids, bindings)?;
    Ok(handled)
}

/// Drains queued backend events through [`step`]; returns how many events
/// were processed.
fn drain<B: Backend>(
    ui: &mut Ui<B>,
    app: &mut DemoApp,
    ids: &DemoIds,
    routes: &Routes<DemoMsg>,
    bindings: &mut Bindings,
) -> GuiResult<usize> {
    let mut processed = 0;
    while let Some(event) = ui.poll_event()? {
        step(ui, app, ids, routes, bindings, event)?;
        processed += 1;
    }
    Ok(processed)
}

// ---------------------------------------------------------------------------
// Headless walkthrough (`cargo run --example dx_api_prototype`).
// ---------------------------------------------------------------------------

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

fn fixture() -> (Ui<MockBackend>, DemoApp, DemoIds, Routes<DemoMsg>, Bindings) {
    let mut ui = Ui::new(MockBackend::default());
    let mut routes = Routes::new();
    let ids = DemoApp::build(&mut ui, &mut routes).expect("build demo");
    (ui, DemoApp::new(), ids, routes, Bindings::default())
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    let (mut ui, mut app, ids, routes, mut bindings) = fixture();
    app.sync(&mut ui, &ids, &mut bindings).expect("initial sync");
    let first_writes = bindings.writes();
    app.sync(&mut ui, &ids, &mut bindings).expect("idle sync");
    harness.check(
        first_writes > 0 && bindings.writes() == first_writes,
        "idle sync writes nothing (retained bindings)",
    );

    ui.backend_mut().push_event(UiEvent::Clicked { widget_id: ids.inc });
    ui.backend_mut().push_event(UiEvent::Clicked { widget_id: ids.inc });
    ui.backend_mut()
        .push_event(UiEvent::Toggled { widget_id: ids.toggle, checked: false });
    ui.backend_mut().push_event(UiEvent::Clicked { widget_id: ids.inc });
    let processed = drain(&mut ui, &mut app, &ids, &routes, &mut bindings).expect("drain");
    harness.check(processed == 4, "routes consumed all queued events");
    harness.check(app.count == 2, "clicks increment while enabled");
    harness.check(
        !app.enabled && ui.widget(ids.inc).and_then(|spec| spec.enabled) == Some(false),
        "toggle propagated to the checkbox and disabled the button",
    );
    harness.check(
        ui.widget(ids.status)
            .and_then(|spec| spec.text.as_deref())
            .is_some_and(|text| text.starts_with("Count: 2")),
        "label shows the updated model state",
    );

    ui.backend_mut().push_event(UiEvent::TextSubmitted {
        widget_id: ids.note_input,
        text: "first".into(),
    });
    ui.backend_mut().push_event(UiEvent::Clicked { widget_id: ids.add_note });
    let writes_before_notes = bindings.writes();
    drain(&mut ui, &mut app, &ids, &routes, &mut bindings).expect("drain notes");
    harness.check(
        app.notes == vec!["first".to_owned(), "Note 2".to_owned()],
        "text submission and menu-free button produce notes",
    );
    harness.check(
        ui.widget(ids.note_list)
            .map(|spec| spec.data_list_items.clone())
            == Some(app.notes.clone()),
        "memoized rows sync the list contents",
    );
    let writes_after_notes = bindings.writes();
    drain(&mut ui, &mut app, &ids, &routes, &mut bindings).expect("idle drain");
    harness.check(
        bindings.writes() == writes_after_notes && writes_after_notes > writes_before_notes,
        "list reload happens only when rows change",
    );

    let unknown = UiEvent::Clicked { widget_id: WidgetId(9999) };
    harness.check(
        routes.translate(&unknown).is_none(),
        "unrouted events are ignored without matching",
    );

    println!(
        "dx_api_prototype {} — {} scenarios, {} failures",
        if harness.failures == 0 { "PASS" } else { "FAIL" },
        harness.scenarios,
        harness.failures
    );
    if harness.failures > 0 {
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------------------
// Unit tests (`cargo test --example dx_api_prototype`).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_rs::GuiError;

    #[test]
    fn bindings_write_once_then_suppress_unchanged_values() {
        let (mut ui, app, ids, _routes, mut bindings) = fixture();
        app.sync(&mut ui, &ids, &mut bindings).expect("sync");
        let writes = bindings.writes();
        assert!(writes > 0, "first sync writes the initial values");

        let skipped = bindings.skipped();
        app.sync(&mut ui, &ids, &mut bindings).expect("sync");
        assert_eq!(bindings.writes(), writes, "idle sync performs no writes");
        assert!(bindings.skipped() > skipped, "idle values are skipped");
    }

    #[test]
    fn step_applies_messages_and_renders_updates() {
        let (mut ui, mut app, ids, routes, mut bindings) = fixture();
        step(
            &mut ui,
            &mut app,
            &ids,
            &routes,
            &mut bindings,
            UiEvent::Clicked { widget_id: ids.inc },
        )
        .expect("step");

        assert_eq!(app.count, 1);
        assert_eq!(
            ui.widget(ids.status).and_then(|spec| spec.text.as_deref()),
            Some("Count: 1 | notes: 0 | selected: none")
        );
        assert_eq!(ui.widget(ids.progress).and_then(|spec| spec.value), Some(1));
    }

    #[test]
    fn disabled_state_blocks_updates_and_round_trips_to_widgets() {
        let (mut ui, mut app, ids, routes, mut bindings) = fixture();
        step(
            &mut ui,
            &mut app,
            &ids,
            &routes,
            &mut bindings,
            UiEvent::Toggled {
                widget_id: ids.toggle,
                checked: false,
            },
        )
        .expect("toggle");
        step(
            &mut ui,
            &mut app,
            &ids,
            &routes,
            &mut bindings,
            UiEvent::Clicked { widget_id: ids.inc },
        )
        .expect("click");

        assert_eq!(app.count, 0, "disabled counting ignores clicks");
        assert_eq!(
            ui.widget(ids.toggle).and_then(|spec| spec.checked),
            Some(false)
        );
        assert_eq!(ui.widget(ids.inc).and_then(|spec| spec.enabled), Some(false));
    }

    #[test]
    fn unknown_events_are_ignored_without_touching_widgets() {
        let (mut ui, mut app, ids, routes, mut bindings) = fixture();
        app.sync(&mut ui, &ids, &mut bindings).expect("initial sync");
        let writes = bindings.writes();
        let handled = step(
            &mut ui,
            &mut app,
            &ids,
            &routes,
            &mut bindings,
            UiEvent::Clicked {
                widget_id: WidgetId(9999),
            },
        )
        .expect("step");
        assert!(!handled, "unrouted events report no message");
        assert_eq!(
            bindings.writes(),
            writes,
            "an unrouted event performs no widget writes"
        );
    }

    #[test]
    fn binding_writes_report_typed_errors_for_wrong_widgets() {
        let (mut ui, _app, ids, _routes, mut bindings) = fixture();
        let Err(err) = bindings.value(&mut ui, ids.note_list, 5) else {
            panic!("DataList does not support set_value");
        };
        assert!(matches!(err, GuiError::UnsupportedWidget("set_value")));
    }
}
