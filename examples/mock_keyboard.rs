//! Headless walkthrough for the keyboard/IME model (default features, CI-runnable).
//!
//! Drives `examples/common/keyboard_core.rs` through the CAP-002c contract:
//! `KeyDown` → `Char` → `KeyUp` ordering, modifier strokes, IME preedit
//! lifecycle, commit handling, the contract guards, log capping, clearing,
//! and rendering — the scenarios `gui_keyboard` exposes interactively. The
//! events are pushed through the real `MockBackend` queue and drained exactly
//! like the native loop does.

#[path = "common/keyboard_core.rs"]
mod keyboard_core;

use keyboard_core::{KeyboardDemo, MAX_LOG_LINES};
use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, UiEvent, WidgetId};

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

fn key_down(widget_id: WidgetId, key: &str, ctrl: bool, shift: bool, alt: bool) -> UiEvent {
    UiEvent::KeyDown {
        widget_id,
        key: key.to_owned(),
        ctrl,
        shift,
        alt,
    }
}

fn key_up(widget_id: WidgetId, key: &str, ctrl: bool, shift: bool, alt: bool) -> UiEvent {
    UiEvent::KeyUp {
        widget_id,
        key: key.to_owned(),
        ctrl,
        shift,
        alt,
    }
}

fn drain(ui: &mut Ui<MockBackend>, demo: &mut KeyboardDemo) -> usize {
    ui.dispatch_events(|event| demo.on_event(&event))
        .expect("event dispatch should succeed")
}

fn label_text(ui: &Ui<MockBackend>, widget_id: WidgetId) -> Option<String> {
    ui.widget(widget_id).and_then(|spec| spec.text.clone())
}

fn log_items(ui: &Ui<MockBackend>, widget_id: WidgetId) -> Vec<String> {
    ui.widget(widget_id)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default()
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());
    let mut demo = KeyboardDemo::build(&mut ui).expect("keyboard demo should build");
    let widgets = demo.widgets;

    // 1. Idle state: nothing focused, nothing committed, no violations.
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        label_text(&ui, widgets.status)
            == Some("No widget focused · the message field takes keyboard input".to_owned()),
        "idle status line explains where to type",
    );
    harness.check(
        label_text(&ui, widgets.preedit) == Some("Preedit: (none)".to_owned())
            && label_text(&ui, widgets.committed) == Some("Committed: (nothing yet)".to_owned()),
        "idle preedit and committed lines are placeholders",
    );
    harness.check(
        label_text(&ui, widgets.counters)
            == Some(
                "KeyDown 0 · Char 0 · KeyUp 0 · Text strokes 0 · Composition updates 0 · Violations 0"
                    .to_owned(),
            ),
        "counters start at zero",
    );

    // 2. Focus is folded from the event stream and echoed by Ui.
    ui.focus(widgets.input)
        .expect("focusing the message field should succeed");
    let dispatched = drain(&mut ui, &mut demo);
    harness.check(dispatched == 1, "the focus change dispatches one event");
    harness.check(
        demo.focused == Some(widgets.input) && ui.focused() == Some(widgets.input),
        "demo and Ui agree on the focused widget",
    );
    harness.check(
        demo.log
            .iter()
            .any(|line| line.contains("Message (focused)")),
        "focus gains are logged",
    );
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        label_text(&ui, widgets.status)
            == Some("Focused: Message · type to see the stream".to_owned()),
        "status line names the focused widget",
    );

    // 3. Direct typing: KeyDown -> Char -> KeyUp, one complete text stroke.
    ui.backend_mut()
        .push_event(key_down(widgets.input, "U+0041", false, false, false));
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: widgets.input,
        text: "a".to_owned(),
    });
    ui.backend_mut()
        .push_event(key_up(widgets.input, "U+0041", false, false, false));
    let dispatched = drain(&mut ui, &mut demo);
    harness.check(
        dispatched == 3,
        "the stroke dispatches three events in order",
    );
    harness.check(
        demo.committed_line() == "Committed: a",
        "the committed text extends through Char",
    );
    harness.check(
        demo.counters_line()
            == "KeyDown 1 · Char 1 · KeyUp 1 · Text strokes 1 · Composition updates 0 · Violations 0",
        "counters record the complete stroke",
    );
    harness.check(
        demo.log.len() == 4
            && demo.log[1].starts_with("KeyDown")
            && demo.log[1].ends_with("key=U+0041")
            && demo.log[2].contains("\"a\"")
            && demo.log[3].ends_with("key=U+0041"),
        "log tail preserves KeyDown -> Char -> KeyUp order",
    );
    harness.check(
        demo.violations.is_empty(),
        "a clean stroke raises no contract violations",
    );

    // 4. A modifier stroke commits no text: no Char, no extra stroke, but the
    //    KeyUp still arrives so apps can clear pressed-key state.
    ui.backend_mut()
        .push_event(key_down(widgets.input, "U+0053", true, false, false));
    ui.backend_mut()
        .push_event(key_up(widgets.input, "U+0053", true, false, false));
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.chars == 1 && demo.strokes == 1 && demo.key_downs == 2 && demo.key_ups == 2,
        "a modifier stroke adds no Char and no text stroke",
    );
    harness.check(
        demo.log
            .last()
            .is_some_and(|line| line.ends_with("key=U+0053 ctrl")),
        "modifier state is rendered in the log",
    );

    // 5. IME lifecycle: preedits, a commit Char, then the single end marker.
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: widgets.input,
        text: Some("に".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: widgets.input,
        text: Some("にほ".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: widgets.input,
        text: "日本".to_owned(),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: widgets.input,
        text: None,
    });
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.composition_updates == 3,
        "two preedits and one end marker are counted",
    );
    harness.check(
        demo.committed_line() == "Committed: a日本",
        "the IME commit lands in the committed text",
    );
    harness.check(
        demo.preedit_line() == "Preedit: (none)" && !demo.composition_active,
        "the composition ends cleanly",
    );
    harness.check(
        demo.violations.is_empty(),
        "a commit before the end marker is legal (platform-defined order)",
    );

    // 6. A Char without a KeyDown is legal: pointer-picked IME candidates and
    //    dead-key sequences arrive that way.
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: widgets.input,
        text: "漢".to_owned(),
    });
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.chars == 3 && demo.violations.is_empty(),
        "a Char without a KeyDown is accepted",
    );

    // 7. Guard: an end marker without a start is a contract violation.
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: widgets.input,
        text: None,
    });
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.violations.len() == 1 && demo.violations[0].contains("without a start"),
        "a duplicate composition end marker is flagged",
    );
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        label_text(&ui, widgets.counters).is_some_and(|text| text.ends_with("Violations 1")),
        "the guard surfaces in the rendered counters",
    );

    // 8. Guard: a KeyUp without a matching KeyDown is a contract violation.
    ui.backend_mut()
        .push_event(key_up(widgets.input, "U+0042", false, false, false));
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.violations.len() == 2,
        "a stray KeyUp is flagged and attributed",
    );

    // 9. The log keeps only the newest MAX_LOG_LINES lines.
    demo.clear();
    for index in 0..(MAX_LOG_LINES + 5) {
        let key = format!("F{index}");
        ui.backend_mut().push_event(UiEvent::KeyDown {
            widget_id: widgets.input,
            key,
            ctrl: false,
            shift: false,
            alt: false,
        });
    }
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.log.len() == MAX_LOG_LINES,
        "the log cap keeps the newest lines only",
    );
    harness.check(
        demo.log[0].ends_with("key=F5") && demo.log[MAX_LOG_LINES - 1].ends_with("key=F16"),
        "the oldest lines are the ones dropped",
    );

    // 10. clear() resets counters, composition state, and violations.
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: widgets.input,
        text: Some("あ".to_owned()),
    });
    ui.backend_mut()
        .push_event(key_up(widgets.input, "U+0043", false, false, false));
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        !demo.violations.is_empty(),
        "state before clearing includes a violation",
    );
    demo.clear();
    harness.check(
        demo.counters_line()
            == "KeyDown 0 · Char 0 · KeyUp 0 · Text strokes 0 · Composition updates 0 · Violations 0",
        "clearing resets every counter",
    );
    harness.check(
        demo.preedit_line() == "Preedit: (none)"
            && demo.committed_line() == "Committed: (nothing yet)"
            && demo.log == vec!["Log cleared · counters reset".to_owned()],
        "clearing resets composition, committed text, and the log",
    );
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        log_items(&ui, widgets.log_list) == demo.log,
        "the cleared log is rendered into the list view",
    );

    // 11. Rendering round-trips the whole model into the widgets.
    ui.backend_mut()
        .push_event(key_down(widgets.input, "U+0044", false, true, false));
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: widgets.input,
        text: "D".to_owned(),
    });
    ui.backend_mut()
        .push_event(key_up(widgets.input, "U+0044", false, true, false));
    let _ = drain(&mut ui, &mut demo);
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        label_text(&ui, widgets.status) == Some(demo.status_line())
            && label_text(&ui, widgets.preedit) == Some(demo.preedit_line())
            && label_text(&ui, widgets.committed) == Some(demo.committed_line())
            && label_text(&ui, widgets.counters) == Some(demo.counters_line()),
        "every label matches the model after rendering",
    );
    harness.check(
        label_text(&ui, widgets.counters).is_some_and(|text| text.contains("Text strokes 1"))
            && log_items(&ui, widgets.log_list) == demo.log,
        "shifted strokes still count and the log list matches",
    );

    if harness.failures == 0 {
        println!(
            "mock_keyboard PASS — {} scenarios, {}",
            harness.scenarios,
            demo.counters_line()
        );
    } else {
        eprintln!(
            "mock_keyboard FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
