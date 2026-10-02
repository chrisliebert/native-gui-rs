//! Headless walkthrough for the `pair_demo` example pair.
//!
//! Drives the same `UiEvent`s the native twin consumes and asserts the
//! behavior without a display; runs headlessly with default features.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, UiEvent, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());

    let window = ui
        .create(WidgetKind::Window, Some("Pair Demo"))
        .expect("window should be created");
    let button = ui
        .create(WidgetKind::Button, Some("Click me"))
        .expect("button should be created");
    let status = ui
        .create(WidgetKind::Label, Some("ready"))
        .expect("status label should be created");
    ui.attach(window, button).expect("button attaches");
    ui.attach(window, status).expect("status label attaches");

    let mut scenarios = 0;

    // 1. The initial widget graph matches the native twin's build step.
    scenarios += 1;
    assert_eq!(ui.widget_count(), 3);
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.text.as_deref()),
        Some("ready")
    );

    // 2. A click dispatches through the same event path the native app uses.
    scenarios += 1;
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: button });
    match ui.poll_event().expect("event should dispatch") {
        Some(UiEvent::Clicked { widget_id }) => assert_eq!(widget_id, button),
        other => panic!("expected Clicked, got {other:?}"),
    }

    ui.show(window).expect("window should be shown");
    assert_eq!(ui.backend().shown, vec![window]);

    println!(
        "mock_pair_demo PASS — {scenarios} scenarios, {} widgets",
        ui.widget_count()
    );
}
