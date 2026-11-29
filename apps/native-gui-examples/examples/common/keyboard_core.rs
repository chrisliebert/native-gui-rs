//! Backend-agnostic model for the keyboard example pair (CAP-002c/CAP-002d).
//!
//! Both `gui_keyboard` and `mock_keyboard` drive this module. It builds the
//! demo window on any backend, folds the shared keyboard events into the
//! ordering contract (`KeyDown` → `Char` → `KeyUp`, IME preedits through
//! `CompositionChanged`), guards that contract, and renders the counters and
//! log. It only uses the shared `Ui`/`UiEvent` API.
//!
//! The displayed stream is exactly what a backend produced — the native entry
//! shows real typing and the headless walkthrough pushes the same event
//! through the `MockBackend` queue — so the example never fabricates events.

#![allow(dead_code)]

use native_gui::{
    Backend, Color, ContainerDirection, GuiResult, Ui, UiEvent, WidgetId, WidgetKind,
};

/// Widgets created by [`KeyboardDemo::build`].
#[derive(Debug, Clone, Copy)]
pub struct KeyboardWidgets {
    pub window: WidgetId,
    pub input: WidgetId,
    pub clear_button: WidgetId,
    pub status: WidgetId,
    pub preedit: WidgetId,
    pub committed: WidgetId,
    pub counters: WidgetId,
    pub log_list: WidgetId,
}

/// Number of log lines kept visible in the list view.
pub const MAX_LOG_LINES: usize = 12;

/// Keyboard/IME walkthrough state shared by the native and headless entries.
pub struct KeyboardDemo {
    pub widgets: KeyboardWidgets,
    labels: Vec<(WidgetId, &'static str)>,
    /// Recent event lines, oldest first.
    pub log: Vec<String>,
    /// Widget that currently holds keyboard focus, when known.
    pub focused: Option<WidgetId>,
    /// Live IME preedit, `None` when no composition is active.
    pub preedit: Option<String>,
    /// Whether a composition is currently active.
    pub composition_active: bool,
    /// Everything committed through `Char`, concatenated.
    pub committed: String,
    /// Event counters shown in the header.
    pub key_downs: usize,
    pub key_ups: usize,
    pub chars: usize,
    pub strokes: usize,
    pub composition_updates: usize,
    /// Contract violations observed in the stream (should stay empty).
    pub violations: Vec<String>,
    /// Key of the stroke currently open between `KeyDown` and `KeyUp`.
    open_key: Option<String>,
    /// Whether a `Char` arrived since the stroke opened.
    stroke_committed_text: bool,
}

impl KeyboardDemo {
    /// Builds the demo window on `ui` and returns its state.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        let window = ui.create(
            WidgetKind::Window,
            Some("Keyboard & IME — key/char ordering"),
        )?;
        ui.set_layout_root(window)?;
        ui.set_size(window, 1180, 800)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 16)?;
        ui.set_container_gap(root, 6)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;

        let heading = ui.create(
            WidgetKind::Label,
            Some(
                "Type here: strokes arrive as KeyDown → Char → KeyUp; IME preedits as CompositionChanged.",
            ),
        )?;
        ui.attach(root, heading)?;
        ui.set_min_size(heading, 0, 32)?;

        let input_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(input_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(input_row, 8)?;
        ui.set_min_size(input_row, 0, 36)?;
        ui.attach(root, input_row)?;

        let message_label = ui.create(WidgetKind::Label, Some("Message"))?;
        ui.attach(input_row, message_label)?;
        ui.set_size(message_label, 120, 32)?;
        ui.set_min_size(message_label, 120, 32)?;

        let input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(input_row, input)?;
        ui.set_min_size(input, 140, 32)?;
        ui.set_flex_grow(input, 1.0)?;
        ui.set_placeholder_text(input, "Type message here...")?;
        ui.set_tooltip(
            input,
            "Keyboard events for this field land in the log below",
        )?;

        let clear_button = ui.create(WidgetKind::Button, Some("Clear log"))?;
        ui.attach(input_row, clear_button)?;
        ui.set_size(clear_button, 120, 32)?;

        let status = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, status)?;
        ui.set_min_size(status, 0, 30)?;

        let info_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(info_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(info_row, 16)?;
        ui.set_min_size(info_row, 0, 32)?;
        ui.attach(root, info_row)?;

        let preedit = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(info_row, preedit)?;
        ui.set_size(preedit, 480, 30)?;
        ui.set_min_size(preedit, 0, 30)?;
        ui.set_flex_grow(preedit, 1.0)?;

        let committed = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(info_row, committed)?;
        ui.set_size(committed, 480, 30)?;
        ui.set_min_size(committed, 0, 30)?;
        ui.set_flex_grow(committed, 1.0)?;

        let counters = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, counters)?;
        ui.set_min_size(counters, 0, 30)?;

        let log_heading = ui.create(WidgetKind::Label, Some("Event log (oldest first)"))?;
        ui.attach(root, log_heading)?;
        ui.set_min_size(log_heading, 0, 30)?;

        let log_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(log_list, "Event log")?;
        ui.attach(root, log_list)?;
        ui.set_min_size(log_list, 0, 120)?;
        ui.set_flex_grow(log_list, 1.0)?;
        ui.set_background_color(log_list, Color::rgb(245, 248, 252))?;

        let detail_panel = ui.create(
            WidgetKind::TextArea,
            Some(
                "Resizable event detail panel\n\
                 Type in the message field: the compact list above keeps the newest events, \
                 while this flexible pane proves the keyboard demo owns the extra window space.",
            ),
        )?;
        ui.attach(root, detail_panel)?;
        ui.set_min_size(detail_panel, 0, 80)?;
        ui.set_flex_grow(detail_panel, 0.3)?;
        ui.set_background_color(detail_panel, Color::rgb(245, 248, 252))?;

        // Contract notes: the rules the stream above demonstrates. These are
        // documentation, not fabricated events.
        let notes_box = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(notes_box, ContainerDirection::Vertical)?;
        ui.set_container_gap(notes_box, 4)?;
        ui.set_min_size(notes_box, 0, 140)?;
        ui.attach(root, notes_box)?;

        let notes_heading = ui.create(WidgetKind::Label, Some("Contract notes"))?;
        ui.attach(notes_box, notes_heading)?;
        ui.set_min_size(notes_heading, 0, 30)?;

        let note_stroke = ui.create(
            WidgetKind::Label,
            Some("Strokes: KeyDown → Char → KeyUp per text stroke; a Char may arrive without KeyDown (IME pick)."),
        )?;
        ui.attach(notes_box, note_stroke)?;
        ui.set_min_size(note_stroke, 0, 30)?;

        let note_accel = ui.create(
            WidgetKind::Label,
            Some("Accelerators: a claimed menu shortcut suppresses KeyDown/Char; the KeyUp still arrives."),
        )?;
        ui.attach(notes_box, note_accel)?;
        ui.set_min_size(note_accel, 0, 30)?;

        let note_ime = ui.create(
            WidgetKind::Label,
            Some("Composition: Some(preedit) while composing, one None at the end; commits emit Char."),
        )?;
        ui.attach(notes_box, note_ime)?;
        ui.set_min_size(note_ime, 0, 30)?;

        let widgets = KeyboardWidgets {
            window,
            input,
            clear_button,
            status,
            preedit,
            committed,
            counters,
            log_list,
        };

        let labels = vec![
            (window, "Window"),
            (root, "Root"),
            (heading, "Heading"),
            (message_label, "Message label"),
            (input, "Message"),
            (clear_button, "Clear log"),
            (status, "Status"),
            (preedit, "Preedit"),
            (committed, "Committed"),
            (counters, "Counters"),
            (log_heading, "Log heading"),
            (log_list, "Event log"),
            (detail_panel, "Event detail panel"),
        ];

        Ok(KeyboardDemo {
            widgets,
            labels,
            log: Vec::new(),
            focused: None,
            preedit: None,
            composition_active: false,
            committed: String::new(),
            key_downs: 0,
            key_ups: 0,
            chars: 0,
            strokes: 0,
            composition_updates: 0,
            violations: Vec::new(),
            open_key: None,
            stroke_committed_text: false,
        })
    }

    /// Friendly name for a widget, falling back to its id.
    pub fn label(&self, widget_id: WidgetId) -> String {
        self.labels
            .iter()
            .find(|(id, _)| *id == widget_id)
            .map(|(_, label)| (*label).to_owned())
            .unwrap_or_else(|| format!("widget #{}", widget_id.0))
    }

    /// Appends a log line, keeping only the most recent [`MAX_LOG_LINES`].
    pub fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > MAX_LOG_LINES {
            let overflow = self.log.len() - MAX_LOG_LINES;
            self.log.drain(0..overflow);
        }
    }

    /// Folds one keyboard/IME/focus event into the demo state.
    ///
    /// The guards encode the documented contract: a composition ends exactly
    /// once (no `None` without a start), and a `KeyUp` always closes a stroke
    /// opened by `KeyDown`. Both are reported into [`Self::violations`]
    /// instead of being silently ignored.
    pub fn on_event(&mut self, event: &UiEvent) {
        match event {
            UiEvent::KeyDown {
                key,
                ctrl,
                shift,
                alt,
                ..
            } => {
                self.key_downs += 1;
                self.open_key = Some(key.clone());
                self.stroke_committed_text = false;
                self.push_log(format!(
                    "KeyDown     key={key}{}",
                    modifier_suffix(*ctrl, *shift, *alt)
                ));
            }
            UiEvent::Char { text, .. } => {
                self.chars += 1;
                self.stroke_committed_text = true;
                self.committed.push_str(text);
                self.push_log(format!("Char        {text:?}"));
            }
            UiEvent::KeyUp {
                key,
                ctrl,
                shift,
                alt,
                ..
            } => {
                self.key_ups += 1;
                match self.open_key.take() {
                    Some(open) if open == *key => {
                        if self.stroke_committed_text {
                            self.strokes += 1;
                        }
                    }
                    Some(open) => {
                        self.violations
                            .push(format!("KeyUp {key} closed a KeyDown for {open}"));
                    }
                    None => {
                        self.violations
                            .push(format!("KeyUp {key} without a matching KeyDown"));
                    }
                }
                self.stroke_committed_text = false;
                self.push_log(format!(
                    "KeyUp       key={key}{}",
                    modifier_suffix(*ctrl, *shift, *alt)
                ));
            }
            UiEvent::CompositionChanged {
                text: Some(text), ..
            } => {
                self.composition_updates += 1;
                self.composition_active = true;
                self.preedit = Some(text.clone());
                self.push_log(format!("Composition {text:?} (preedit)"));
            }
            UiEvent::CompositionChanged { text: None, .. } => {
                self.composition_updates += 1;
                if !self.composition_active {
                    self.violations
                        .push("composition end marker without a start".to_owned());
                }
                self.composition_active = false;
                self.preedit = None;
                self.push_log("Composition None (end)".to_owned());
            }
            UiEvent::FocusChanged { widget_id, focused } => {
                if *focused {
                    self.focused = Some(*widget_id);
                } else if self.focused == Some(*widget_id) {
                    self.focused = None;
                }
                let line = if *focused {
                    format!("Focus       {} (focused)", self.label(*widget_id))
                } else {
                    format!("Focus       {} (blurred)", self.label(*widget_id))
                };
                self.push_log(line);
            }
            UiEvent::Clicked { widget_id } if *widget_id == self.widgets.clear_button => {
                self.push_log("Click       Clear log".to_owned());
            }
            _ => {}
        }
    }

    /// Resets the log, counters, and composition state.
    pub fn clear(&mut self) {
        self.log.clear();
        self.preedit = None;
        self.composition_active = false;
        self.committed.clear();
        self.key_downs = 0;
        self.key_ups = 0;
        self.chars = 0;
        self.strokes = 0;
        self.composition_updates = 0;
        self.violations.clear();
        self.open_key = None;
        self.stroke_committed_text = false;
        self.push_log("Log cleared · counters reset".to_owned());
    }

    /// Focus summary line.
    pub fn status_line(&self) -> String {
        match self.focused {
            Some(widget_id) => format!(
                "Focused: {} · type to see the stream",
                self.label(widget_id)
            ),
            None => "No widget focused · the message field takes keyboard input".to_owned(),
        }
    }

    /// Live preedit line.
    pub fn preedit_line(&self) -> String {
        match &self.preedit {
            Some(preedit) if preedit.is_empty() => "Preedit: (composing)".to_owned(),
            Some(preedit) => format!("Preedit: {preedit}"),
            None => "Preedit: (none)".to_owned(),
        }
    }

    /// Committed-text line.
    pub fn committed_line(&self) -> String {
        if self.committed.is_empty() {
            "Committed: (nothing yet)".to_owned()
        } else {
            format!("Committed: {}", self.committed)
        }
    }

    /// Counter line shown under the status.
    pub fn counters_line(&self) -> String {
        format!(
            "KeyDown {} · Char {} · KeyUp {} · Text strokes {} · Composition updates {} · Violations {}",
            self.key_downs,
            self.chars,
            self.key_ups,
            self.strokes,
            self.composition_updates,
            self.violations.len()
        )
    }

    /// Pushes the status, preedit, counters, and log into the widgets.
    pub fn render<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let status = self.status_line();
        ui.set_text(self.widgets.status, &status)?;
        let preedit = self.preedit_line();
        ui.set_text(self.widgets.preedit, &preedit)?;
        let committed = self.committed_line();
        ui.set_text(self.widgets.committed, &committed)?;
        let counters = self.counters_line();
        ui.set_text(self.widgets.counters, &counters)?;
        let log = self.log.clone();
        ui.set_data_list_items(self.widgets.log_list, &log)?;
        Ok(())
    }
}

/// Renders ` ctrl+shift+alt` style modifier suffixes for log lines.
fn modifier_suffix(ctrl: bool, shift: bool, alt: bool) -> String {
    let mut suffix = String::new();
    if ctrl {
        suffix.push_str(" ctrl");
    }
    if shift {
        suffix.push_str(" shift");
    }
    if alt {
        suffix.push_str(" alt");
    }
    suffix
}
