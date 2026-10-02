//! Headless walkthrough for the `TextInput` completion demo (INPUT-001d).
//!
//! Drives the shared completion contract on the Mock backend: the item list
//! is recorded only after the backend accepts it (transactional), the
//! fixtures inject `SuggestionSelected` / `SuggestionDismissed` exactly like
//! a native popup session, and the demo's commit rule is asserted — the app
//! applies accepted text through `Ui::set_text` (a commit is a notification,
//! not a model write), while a dismissal never touches the field.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{GuiError, Ui, UiEvent, WidgetId, WidgetKind, WidgetSpec};

/// Mirrors the corpus in `gui_widget_text_input.rs`.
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

fn text_of(ui: &Ui<MockBackend>, widget: WidgetId) -> String {
    ui.widget(widget)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn items_of(ui: &Ui<MockBackend>, widget: WidgetId) -> Vec<String> {
    ui.widget(widget)
        .map(|spec| spec.completion_items.clone())
        .unwrap_or_default()
}

/// The documented default filter (case-insensitive prefix on the trimmed
/// query), mirrored here so the walkthrough asserts the shared vocabulary.
fn matches(query: &str) -> Vec<&'static str> {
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

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("TextInput completion"))
        .expect("window should be created");
    let input = ui
        .create(WidgetKind::TextInput, Some(""))
        .expect("text input should be created");
    let log = ui
        .create(WidgetKind::TextArea, None)
        .expect("event log should be created");
    ui.attach(window, input).expect("attach input");
    ui.attach(window, log).expect("attach log");

    // 1. The attach is transactional and typed.
    let items: Vec<String> = COMMANDS
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    harness.check(
        ui.set_text_completion_items(input, &items).is_ok(),
        "completion items attach to a TextInput",
    );
    harness.check(
        items_of(&ui, input) == items,
        "the shared spec records the accepted item list",
    );

    let button = ui
        .create(WidgetKind::Button, Some("Not an input"))
        .expect("button should be created");
    let refusal = ui.set_text_completion_items(button, &["nope".to_owned()]);
    harness.check(
        refusal == Err(GuiError::UnsupportedWidget("set_text_completion_items")),
        "a non-TextInput refuses the attach with the shared typed error",
    );
    harness.check(
        items_of(&ui, button).is_empty(),
        "a refused attach leaves the model unchanged",
    );

    // 2. Fixture refusal mirrors the native popup contract.
    harness.check(
        ui.backend_mut().inject_suggestion_selected(button, "x")
            == Err(GuiError::UnsupportedWidget("set_text_completion_items")),
        "the fixture refuses popup events for non-TextInputs",
    );

    // 3. Commit: one SuggestionSelected, applied by the app.
    ui.backend_mut()
        .inject_suggestion_selected(input, "build")
        .expect("inject selected");
    let event = ui.poll_event().expect("poll").expect("event queued");
    harness.check(
        event
            == UiEvent::SuggestionSelected {
                widget_id: input,
                text: "build".to_owned(),
            },
        "the popup commit surfaces as SuggestionSelected",
    );
    harness.check(
        text_of(&ui, input).is_empty(),
        "the model does not rewrite the field on a commit",
    );
    ui.set_text(input, "build").expect("apply committed text");
    harness.check(
        text_of(&ui, input) == "build",
        "the app applies the accepted text through Ui::set_text",
    );

    // 4. Dismissal: popup closed without acceptance, field untouched.
    ui.set_text(input, "bu").expect("typed prefix");
    ui.backend_mut()
        .inject_suggestion_dismissed(input)
        .expect("inject dismissed");
    let event = ui.poll_event().expect("poll").expect("event queued");
    harness.check(
        event == UiEvent::SuggestionDismissed { widget_id: input },
        "a dismissal surfaces as SuggestionDismissed",
    );
    harness.check(
        text_of(&ui, input) == "bu",
        "a dismissal leaves the field unchanged",
    );

    // 5. The shared filter vocabulary matches the documented default.
    harness.check(
        matches("re") == vec!["redo", "rename", "replace"]
            && matches("  S  ") == vec!["save", "search", "select", "settings", "sort"],
        "the documented prefix filter selects the expected commands",
    );

    // 6. The IME guard is a composition-state contract; both edges surface.
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: Some("にほ".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: None,
    });
    let first = ui.poll_event().expect("poll").expect("preedit queued");
    let second = ui.poll_event().expect("poll").expect("end queued");
    harness.check(
        first
            == UiEvent::CompositionChanged {
                widget_id: input,
                text: Some("にほ".to_owned()),
            }
            && second
                == UiEvent::CompositionChanged {
                    widget_id: input,
                    text: None,
                },
        "a composition session surfaces start and end edges for the guard",
    );

    // 7. The builder path records the same list, and clearing is legal.
    let spec = WidgetSpec::new(input, WidgetKind::TextInput).with_completion_items(items.clone());
    harness.check(
        spec.completion_items == items,
        "the WidgetSpec builder carries the completion items",
    );
    harness.check(
        ui.set_text_completion_items(input, &[]).is_ok() && items_of(&ui, input).is_empty(),
        "an empty list clears completion (off) and is accepted",
    );
    harness.check(
        ui.set_text_completion_items(input, &items).is_ok() && items_of(&ui, input) == items,
        "re-attaching the list restores completion",
    );

    ui.show(window).expect("window should be shown");
    harness.check(
        ui.backend().shown.contains(&window),
        "the demo window shows with the completion field attached",
    );

    println!();
    if harness.failures == 0 {
        println!(
            "mock_widget_text_input PASS — {} scenarios",
            harness.scenarios
        );
    } else {
        println!(
            "mock_widget_text_input FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
