#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

//! CAP-002b GTK evidence (B-541): the shared focus API drives the GTK focus
//! implementation (B-224) end to end through `Ui<GtkBackend>` - two buttons, a
//! programmatic grab on the first reports its focus-in, and the next grab
//! reports the loss before the sibling's gain.
//!
//! The smoke needs a display: run it under a virtual one
//! (`xvfb-run -a cargo test --features gtk-backend`), the same shape as the CI
//! `gtk-ubuntu` cell and the WSL lane. The file carries exactly one test so
//! `cargo test`'s in-process parallelism can never race `gtk::init`.

use gtk4 as gtk;
use native_gui_rs::backend::linux_gtk::GtkBackend;
use native_gui_rs::{Ui, UiEvent, WidgetId, WidgetKind};
use std::time::{Duration, Instant};

/// Pumps until `predicate` holds over the accumulated stream (or `millis`
/// elapses), returning everything seen.
fn pump_until(
    ui: &mut Ui<GtkBackend>,
    millis: u64,
    mut predicate: impl FnMut(&[UiEvent]) -> bool,
) -> Vec<UiEvent> {
    let deadline = Instant::now() + Duration::from_millis(millis);
    let mut seen = Vec::new();
    loop {
        while let Some(event) = ui.poll_event().expect("the shared pump returns Ok") {
            seen.push(event);
            if predicate(&seen) {
                return seen;
            }
        }
        if predicate(&seen) || Instant::now() >= deadline {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn has_focus_change(events: &[UiEvent], widget_id: WidgetId, focused: bool) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            UiEvent::FocusChanged { widget_id: id, focused: state }
                if *id == widget_id && *state == focused
        )
    })
}

#[test]
fn focus_moves_between_two_buttons_through_the_shared_ui() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui_rs.tests.gtk_focus_smoke"));

    let window = ui
        .create(WidgetKind::Window, Some("GTK focus smoke"))
        .expect("create the window");
    let first = ui
        .create(WidgetKind::Button, Some("First"))
        .expect("create the first button");
    let second = ui
        .create(WidgetKind::Button, Some("Second"))
        .expect("create the second button");
    ui.attach(window, first).expect("attach the first button");
    ui.attach(window, second).expect("attach the second button");
    ui.show(window).expect("show the window");

    // The window has to map before GTK can move focus into it, and presenting
    // is asynchronous under Xvfb: retry the park grab until the second button
    // reports its focus-in. Parking first keeps the transitions asserted below
    // real changes rather than the initial focus settling.
    let mut parked = false;
    for _ in 0..8 {
        ui.focus(second).expect("park focus on the second button");
        let seen = pump_until(&mut ui, 400, |events| {
            has_focus_change(events, second, true)
        });
        if has_focus_change(&seen, second, true) {
            parked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        parked,
        "the second button never took GTK focus; the window may not have mapped"
    );

    ui.focus(first).expect("focus the first button");
    let seen = pump_until(&mut ui, 2_000, |events| {
        has_focus_change(events, first, true)
    });
    assert!(
        has_focus_change(&seen, first, true),
        "the first button reports focus-in: {seen:?}"
    );

    ui.focus(second).expect("focus the second button");
    let seen = pump_until(&mut ui, 2_000, |events| {
        has_focus_change(events, first, false) && has_focus_change(events, second, true)
    });
    let lost = seen.iter().position(|event| {
        matches!(
            event,
            UiEvent::FocusChanged { widget_id, focused: false } if *widget_id == first
        )
    });
    let gained = seen.iter().position(|event| {
        matches!(
            event,
            UiEvent::FocusChanged { widget_id, focused: true } if *widget_id == second
        )
    });
    assert!(
        lost.is_some(),
        "the first button reports focus loss: {seen:?}"
    );
    assert!(
        gained.is_some(),
        "the second button reports focus gain: {seen:?}"
    );
    assert!(
        lost < gained,
        "the loss precedes the sibling gain: {seen:?}"
    );
}
