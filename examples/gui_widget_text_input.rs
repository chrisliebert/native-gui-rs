//! `TextInput` completion demo (INPUT-001d): a command field over the shared
//! completion surface, with the event log showing the contract live.
//!
//! The shared model carries the static command list
//! ([`Ui::set_text_completion_items`]); each lane filters it for the current
//! text and owns its popup. This window demonstrates the interaction
//! contract from `docs/widget-expansion-roadmap.md` ("TextInput completion"):
//!
//! - Up/Down move the highlighted suggestion, Enter (or a click) commits
//!   exactly one [`UiEvent::SuggestionSelected`], Escape dismisses with
//!   [`UiEvent::SuggestionDismissed`] — never both for one popup session.
//! - A commit is a notification, not a model write: the app applies the
//!   accepted text through `Ui::set_text` (watch the event log).
//! - While an IME composition is active (`CompositionChanged`), the popup
//!   stays non-interactive: Enter/Escape belong to the composition session.
//!
//! The headless twin is `examples/mock_widget_text_input.rs`, which drives
//! the same contract through the Mock fixtures.

use native_gui_rs::app::{self, App, AppFlow};
use native_gui_rs::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};

/// The suggestion corpus (mirrored by the headless twin). Filtering is
/// lane-owned; the documented default is a case-insensitive prefix match on
/// the trimmed query, which [`matching_commands`] mirrors for the readout.
const COMMANDS: [&str; 30] = [
    "add",
    "attach",
    "build",
    "cancel",
    "close",
    "copy",
    "create",
    "cut",
    "delete",
    "download",
    "duplicate",
    "edit",
    "find",
    "format",
    "help",
    "merge",
    "move",
    "open",
    "paste",
    "print",
    "redo",
    "rename",
    "replace",
    "save",
    "search",
    "select",
    "settings",
    "sort",
    "undo",
    "zoom",
];

/// Idle guard text (no composition active).
const GUARD_IDLE: &str =
    "IME guard: idle — while a composition starts, Enter/Escape stay with the composition.";

/// Event-log tail cap.
const MAX_LOG_LINES: usize = 14;

/// Commands matching `query` under the documented default filter.
fn matching_commands(query: &str) -> Vec<&'static str> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    COMMANDS
        .iter()
        .copied()
        .filter(|command| command.to_ascii_lowercase().starts_with(&query))
        .collect()
}

/// The readout under the field: value + filter preview.
fn status_line(text: &str) -> String {
    let matches = matching_commands(text);
    if text.trim().is_empty() {
        format!(
            "Value \"{text}\" — {} commands configured; type a prefix to filter",
            COMMANDS.len()
        )
    } else {
        format!(
            "Value \"{text}\" — {} match(es); Up/Down + Enter commits, Escape dismisses",
            matches.len()
        )
    }
}

#[derive(Clone, Copy)]
struct Ids {
    input: WidgetId,
    status: WidgetId,
    log: WidgetId,
    guard: WidgetId,
    reset: WidgetId,
    focus: WidgetId,
}

struct CompletionDemo {
    ids: Option<Ids>,
    log: Vec<String>,
}

impl CompletionDemo {
    fn new() -> Self {
        Self {
            ids: None,
            log: Vec::new(),
        }
    }

    /// Appends one event-log line (tail-capped) and repaints the log.
    fn push_log<B: Backend>(&mut self, ui: &mut Ui<B>, line: &str) -> GuiResult<()> {
        self.log.push(line.to_owned());
        if self.log.len() > MAX_LOG_LINES {
            self.log.remove(0);
        }
        if let Some(ids) = self.ids {
            ui.set_text(ids.log, &self.log.join("\n"))?;
        }
        Ok(())
    }

    fn refresh_status<B: Backend>(&mut self, ui: &mut Ui<B>, text: &str) -> GuiResult<()> {
        if let Some(ids) = self.ids {
            ui.set_text(ids.status, &status_line(text))?;
        }
        Ok(())
    }

    fn set_guard<B: Backend>(&mut self, ui: &mut Ui<B>, text: &str) -> GuiResult<()> {
        if let Some(ids) = self.ids {
            ui.set_text(ids.guard, text)?;
        }
        Ok(())
    }
}

impl<B: Backend> App<B> for CompletionDemo {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("TextInput completion"))?;
        ui.set_size(window, 760, 600)?;

        let intro = ui.create(
            WidgetKind::Label,
            Some(
                "Type a command prefix — the field suggests matching commands. Up/Down moves the highlight, Enter commits, Escape dismisses.",
            ),
        )?;
        ui.attach(window, intro)?;
        ui.set_position(intro, 16, 12)?;
        ui.set_size(intro, 728, 22)?;

        let input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(window, input)?;
        ui.set_position(input, 16, 42)?;
        ui.set_size(input, 728, 28)?;
        let items: Vec<String> = COMMANDS.iter().map(|command| (*command).to_owned()).collect();
        ui.set_text_completion_items(input, &items)?;

        let status = ui.create(WidgetKind::Label, Some(&status_line("")))?;
        ui.attach(window, status)?;
        ui.set_position(status, 16, 78)?;
        ui.set_size(status, 728, 22)?;

        let contract = ui.create(
            WidgetKind::Label,
            Some(
                "A commit is a notification, not a model write: the accepted text is applied by the app through Ui::set_text.",
            ),
        )?;
        ui.attach(window, contract)?;
        ui.set_position(contract, 16, 106)?;
        ui.set_size(contract, 728, 22)?;

        let log_label = ui.create(WidgetKind::Label, Some("Event log:"))?;
        ui.attach(window, log_label)?;
        ui.set_position(log_label, 16, 136)?;
        ui.set_size(log_label, 728, 22)?;

        let log = ui.create(WidgetKind::TextArea, Some(""))?;
        ui.attach(window, log)?;
        ui.set_position(log, 16, 162)?;
        ui.set_size(log, 728, 320)?;

        let reset = ui.create(WidgetKind::Button, Some("Reset field"))?;
        ui.attach(window, reset)?;
        ui.set_position(reset, 16, 494)?;
        ui.set_size(reset, 110, 28)?;

        let focus = ui.create(WidgetKind::Button, Some("Focus input"))?;
        ui.attach(window, focus)?;
        ui.set_position(focus, 136, 494)?;
        ui.set_size(focus, 110, 28)?;

        let guard = ui.create(WidgetKind::Label, Some(GUARD_IDLE))?;
        ui.attach(window, guard)?;
        ui.set_position(guard, 16, 534)?;
        ui.set_size(guard, 728, 44)?;

        self.ids = Some(Ids {
            input,
            status,
            log,
            guard,
            reset,
            focus,
        });
        let attached = format!(
            "ready     completion attached with {} commands",
            COMMANDS.len()
        );
        self.push_log(ui, &attached)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.input => {
                let line = format!("text      \"{text}\"");
                self.push_log(ui, &line)?;
                self.refresh_status(ui, &text)?;
            }
            UiEvent::SuggestionSelected { widget_id, text } if widget_id == ids.input => {
                // The contract: the app applies the accepted text.
                ui.set_text(ids.input, &text)?;
                let line =
                    format!("selected  \"{text}\" — applied through Ui::set_text (no model write)");
                self.push_log(ui, &line)?;
                self.refresh_status(ui, &text)?;
            }
            UiEvent::SuggestionDismissed { widget_id } if widget_id == ids.input => {
                self.push_log(
                    ui,
                    "dismissed — popup closed without acceptance; the field is unchanged",
                )?;
            }
            UiEvent::CompositionChanged { widget_id, text } if widget_id == ids.input => {
                match text {
                    Some(preedit) => {
                        let line = format!(
                            "compose   preedit \"{preedit}\" — popup non-interactive (IME guard)"
                        );
                        self.push_log(ui, &line)?;
                        self.set_guard(
                            ui,
                            "IME guard: composition active — the completion popup is non-interactive until it commits or cancels.",
                        )?;
                    }
                    None => {
                        self.push_log(ui, "compose   ended — popup interactive again")?;
                        self.set_guard(ui, GUARD_IDLE)?;
                    }
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reset => {
                ui.set_text(ids.input, "")?;
                self.push_log(ui, "reset     field cleared")?;
                self.refresh_status(ui, "")?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.focus => {
                ui.focus(ids.input)?;
                self.push_log(ui, "focus     input focused — type to try the popup")?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run("TextInput completion", CompletionDemo::new())
}
