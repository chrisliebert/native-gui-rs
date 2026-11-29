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

#[cfg(not(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
)))]
use native_gui::app;
use native_gui::{
    App, AppFlow, Backend, ContainerDirection, GuiResult, LabelWrap, Ui, UiEvent, WidgetId,
    WidgetKind,
};

// B-1214: the TUI lane boots from the shared `platform_backend` helper (the
// examples' `tui-backend` feature forwards to `native-gui-tui` directly), so
// this example can no longer rely on the facade's `app::run` gate.
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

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

/// Attaches the suggestion corpus and reports whether this lane renders a
/// completion popup.
///
/// Desktop and Web lanes implement the completion mapping. The TUI backend has
/// no popup surface and inherits the core `UnsupportedCapability("text_completion")`
/// default; the example then degrades to the plain field (the event log records
/// the degrade) instead of failing the TUI capture (B-1214).
fn attach_completion_items<B: Backend>(
    ui: &mut Ui<B>,
    input: WidgetId,
    items: &[String],
) -> GuiResult<bool> {
    match ui.set_text_completion_items(input, items) {
        Ok(()) => Ok(true),
        #[cfg(all(
            not(target_arch = "wasm32"),
            feature = "tui-backend",
            not(any(
                all(target_os = "linux", feature = "gtk-backend"),
                all(target_os = "windows", feature = "windows-backend"),
                all(target_os = "macos", feature = "cocoa-backend"),
            )),
        ))]
        Err(native_gui::GuiError::UnsupportedCapability(capability))
            if capability == "text_completion" =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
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
    #[allow(dead_code)]
    intro: WidgetId,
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
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 16)?;
        ui.set_container_gap(root, 8)?;
        ui.attach(window, root)?;

        let intro = ui.create(
            WidgetKind::Label,
            Some(
                "Type a command prefix — the field suggests matching commands. Up/Down selects, Enter commits, Escape dismisses.",
            ),
        )?;
        ui.attach(root, intro)?;
        ui.set_label_wrap(intro, LabelWrap::Word)?;
        ui.set_min_size(intro, 0, 44)?;

        let input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(root, input)?;
        ui.set_min_size(input, 360, 28)?;
        let items: Vec<String> = COMMANDS
            .iter()
            .map(|command| (*command).to_owned())
            .collect();
        let completion_available = attach_completion_items(ui, input, &items)?;

        let status = ui.create(WidgetKind::Label, Some(&status_line("")))?;
        ui.attach(root, status)?;

        let contract = ui.create(
            WidgetKind::Label,
            Some(
                "A commit is a notification, not a model write: the accepted text is applied by the app through Ui::set_text.",
            ),
        )?;
        ui.attach(root, contract)?;
        ui.set_label_wrap(contract, LabelWrap::Word)?;

        let log_label = ui.create(WidgetKind::Label, Some("Event log:"))?;
        ui.attach(root, log_label)?;

        let log = ui.create(WidgetKind::TextArea, Some(""))?;
        ui.attach(root, log)?;
        ui.set_min_size(log, 480, 260)?;
        ui.set_flex_grow(log, 1.0)?;

        let row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(row, 10)?;
        ui.attach(root, row)?;

        let reset = ui.create(WidgetKind::Button, Some("Reset field"))?;
        ui.attach(row, reset)?;

        let focus = ui.create(WidgetKind::Button, Some("Focus input"))?;
        ui.attach(row, focus)?;

        let guard = ui.create(WidgetKind::Label, Some(GUARD_IDLE))?;
        ui.attach(root, guard)?;
        ui.set_label_wrap(guard, LabelWrap::Word)?;
        ui.set_min_size(guard, 0, 44)?;
        ui.set_layout_root(window)?;

        self.ids = Some(Ids {
            intro,
            input,
            status,
            log,
            guard,
            reset,
            focus,
        });
        let attached = if completion_available {
            format!(
                "ready     completion attached with {} commands",
                COMMANDS.len()
            )
        } else {
            "ready     completion popup unavailable on this backend; the field stays usable"
                .to_owned()
        };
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
            UiEvent::CompositionChanged { widget_id, text } if widget_id == ids.input => match text
            {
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
            },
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
    // TUI lane (B-1214): the examples package selects `native-gui-tui`
    // directly for `tui-backend` (B-1186), so drive the shared `Ui` pump
    // against the cell-grid backend and let [`platform_backend`] publish the
    // capture-ready line after two settled render passes.
    #[cfg(all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    ))]
    {
        let backend =
            platform_backend::make_backend("NativeGuiRsWidgetTextInput").expect("create backend");
        let mut ui = Ui::new(backend);
        let mut demo = CompletionDemo::new();
        let window = demo.build(&mut ui)?;
        ui.show(window)?;

        let autoclose = platform_backend::Autoclose::from_env();
        while let Some(event) = platform_backend::wait_event_bounded(&mut ui, &autoclose)? {
            if matches!(event, UiEvent::WindowClosed { widget_id } if widget_id == window) {
                break;
            }
            if matches!(demo.update(&mut ui, event)?, AppFlow::Exit) {
                break;
            }
        }
        Ok(())
    }

    // Desktop and Web lanes keep the facade bootstrap and its backend gate.
    #[cfg(not(all(
        not(target_arch = "wasm32"),
        feature = "tui-backend",
        not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
        )),
    )))]
    {
        if !app::has_native_backend() {
            eprintln!("Requires --features gtk-backend, windows-backend, or cocoa-backend");
            return Ok(());
        }
        app::run("TextInput completion", CompletionDemo::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    #[test]
    fn test_completion_demo_layout_and_instruction_integrity() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let mut demo = CompletionDemo::new();
        let window = demo.build(&mut ui).expect("build demo window");

        let window_spec = ui.widget(window).expect("window spec");
        assert_eq!(window_spec.size, Some((760, 600)));

        let ids = demo.ids.expect("demo ids recorded");

        // 1. Intro label has sufficient height (>= 40pt) and holds full navigation instructions.
        let intro = ui.widget(ids.intro).expect("intro spec");
        assert_eq!(intro.kind, WidgetKind::Label);
        let (_, intro_h) = ui.min_size(ids.intro).expect("intro min size");
        assert!(
            intro_h >= 40,
            "intro height must be at least 40pt to prevent instruction clipping, got {intro_h}"
        );
        let intro_text = intro.text.as_deref().unwrap_or_default();
        assert!(
            intro_text.contains("Up/Down selects, Enter commits, Escape dismisses"),
            "intro text must include all keyboard navigation instructions"
        );

        // 2. The event log is the primary pane: it has a minimum but grows.
        let input = ui.widget(ids.input).expect("input spec");
        assert_eq!(input.kind, WidgetKind::TextInput);
        assert_eq!(ui.min_size(ids.input).expect("input min size"), (360, 28));

        let status = ui.widget(ids.status).expect("status spec");
        assert_eq!(status.kind, WidgetKind::Label);

        let log = ui.widget(ids.log).expect("log spec");
        assert_eq!(log.kind, WidgetKind::TextArea);
        assert_eq!(ui.min_size(ids.log).expect("log min size"), (480, 260));
        assert_eq!(ui.flex_grow(ids.log).expect("log flex"), 1.0);

        let reset = ui.widget(ids.reset).expect("reset spec");
        assert_eq!(reset.kind, WidgetKind::Button);

        let focus = ui.widget(ids.focus).expect("focus spec");
        assert_eq!(focus.kind, WidgetKind::Button);

        let guard = ui.widget(ids.guard).expect("guard spec");
        assert_eq!(guard.kind, WidgetKind::Label);
        assert_eq!(ui.min_size(ids.guard).expect("guard min size"), (0, 44));
    }
}
