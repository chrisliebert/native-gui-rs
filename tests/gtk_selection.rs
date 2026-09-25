#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

//! B-545 GTK evidence: gaining keyboard focus must not report a selection.
//!
//! `GtkListBox` selects the first focusable row when it gains keyboard focus
//! and the lane reports it as a normal `SelectionChanged`; apps that navigate
//! on selection then act on a row the user never chose (B-473's gallery
//! nondeterminism). The shared wiring gates selection reporting on a
//! preceding pointer/key press, so focus alone stays silent while click and
//! arrow-key selections keep reporting.
//!
//! The smoke needs a display: run it under a virtual one
//! (`xvfb-run -a cargo test --features gtk-backend`), the same shape as the CI
//! `gtk-ubuntu` cell and the WSL lane. The file carries exactly one test so
//! `cargo test`'s in-process parallelism can never race `gtk::init`.

use gtk4 as gtk;
use native_gui_rs::backend::linux_gtk::GtkBackend;
use native_gui_rs::{Ui, UiEvent, WidgetKind};
use std::time::{Duration, Instant};

/// Pumps for `millis`, returning everything seen (mirrors the focus smoke).
fn pump_for(ui: &mut Ui<GtkBackend>, millis: u64) -> Vec<UiEvent> {
    let deadline = Instant::now() + Duration::from_millis(millis);
    let mut seen = Vec::new();
    loop {
        while let Some(event) = ui.poll_event().expect("the shared pump returns Ok") {
            seen.push(event);
        }
        if Instant::now() >= deadline {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn list_focus_does_not_report_a_selection() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(
        "com.native_gui_rs.tests.gtk_selection_smoke",
    ));

    let window = ui
        .create(WidgetKind::Window, Some("GTK selection smoke"))
        .expect("create the window");
    let list = ui
        .create(WidgetKind::DataList, None)
        .expect("create the list");
    ui.set_data_list_items(
        list,
        &["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()],
    )
    .expect("fill the list");
    ui.attach(window, list).expect("attach the list");
    ui.show(window).expect("show the window");

    // The window must map before GTK can move focus into it; presenting is
    // asynchronous under Xvfb, and mapping may already focus the list on its
    // own (the auto-selection B-473 observed), so accumulate everything the
    // whole exercise produces.
    let mut seen = Vec::new();
    let mut focused = false;
    for _ in 0..8 {
        ui.focus(list).expect("focus the list");
        seen.extend(pump_for(&mut ui, 400));
        if seen.iter().any(|event| {
            matches!(
                event,
                UiEvent::FocusChanged {
                    widget_id,
                    focused: true,
                } if *widget_id == list
            )
        }) {
            focused = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        focused,
        "the list never took GTK focus; the window may not have mapped"
    );

    // B-545: the row GTK selects as focus lands is not a user choice; a
    // `SelectionChanged` here would make navigating apps act twice.
    seen.extend(pump_for(&mut ui, 1_000));
    let focus_driven = seen.iter().find(|event| {
        matches!(
            event,
            UiEvent::SelectionChanged { widget_id, .. } if *widget_id == list
        )
    });
    assert!(
        focus_driven.is_none(),
        "focus alone must not report a selection: {seen:?}"
    );
}
