#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

//! B-569 GTK evidence: the DX-009 keyed-collection capabilities on the GTK
//! lane. A `ListView` inside a scrolling container reports its topmost
//! visible row through `Ui::visible_anchor` (the scrolled window's
//! `vadjustment` mapped to the first visible row), and a keyed re-apply
//! re-anchors the remembered key through `scroll_to_row` - the observable
//! shape the Mock reference pins (`scroll_to_row` moves the reported
//! anchor). `Ui::clear_selection` drops the selection and reports the reset.
//!
//! The smoke needs a display: run it under a virtual one
//! (`xvfb-run -a cargo test --features gtk-backend`), the same shape as the CI
//! `gtk-ubuntu` cell and the WSL lane. The file carries exactly one test so
//! `cargo test`'s in-process parallelism can never race `gtk::init`.

use gtk4 as gtk;
use native_gui::backend::linux_gtk::GtkBackend;
use native_gui::{RowKey, RowSet, Ui, UiEvent, WidgetKind};
use std::time::{Duration, Instant};

/// Pumps the main loop for `millis`, accumulating events (mirrors the focus
/// and selection smokes).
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

/// Pumps until `predicate` holds (or `millis` elapses), returning whether it
/// held - GTK lays the list out asynchronously, so the anchor math must wait
/// for real allocations.
fn wait_until(
    ui: &mut Ui<GtkBackend>,
    millis: u64,
    mut predicate: impl FnMut(&mut Ui<GtkBackend>) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_millis(millis);
    loop {
        if predicate(ui) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        let _ = pump_for(ui, 25);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn rows(keys: impl IntoIterator<Item = u64>) -> Vec<RowSet> {
    keys.into_iter()
        .map(|key| {
            let text = format!("Row {key}");
            RowSet::new(key, &[text.as_str()])
        })
        .collect()
}

#[test]
fn keyed_rows_anchor_and_clear_on_gtk() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_keyed_rows_smoke"));

    let window = ui
        .create(WidgetKind::Window, Some("GTK keyed rows smoke"))
        .expect("create the window");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create the container");
    let list = ui
        .create(WidgetKind::ListView, None)
        .expect("create the list");
    ui.set_container_scroll(container, true, false)
        .expect("make the container scroll");
    ui.set_size(container, 320, 220)
        .expect("constrain the scroll viewport");
    ui.attach(window, container).expect("attach the container");
    ui.attach(container, list).expect("attach the list");
    ui.set_size(list, 320, 220)
        .expect("bound the list's internal scroll viewport");
    ui.set_size(window, 320, 220).expect("size the window");
    ui.show(window).expect("show the window");
    let _ = pump_for(&mut ui, 200);

    // First keyed apply: 40 rows, and the topmost visible row is the first
    // one (the container is scrolled to the top).
    ui.set_rows_keyed(list, &rows(0..40)).expect("first apply");
    assert!(
        wait_until(&mut ui, 2_000, |ui| {
            ui.visible_anchor(list).ok().flatten() == Some(RowKey(0))
        }),
        "visible_anchor must report the first row before the reorder: {:?}",
        ui.visible_anchor(list)
    );
    // Reorder so the anchored key 0 moves to index 5 (rows 1..=5 slide up).
    // The keyed apply re-anchors the remembered key through the lane's
    // `scroll_to_row`, so the native topmost row is now index 5 - which is
    // only observable through `visible_anchor` if the scrolled window really
    // moved: a lane that skipped the scroll would still report index 0 and
    // map it to key 1.
    let reordered = rows((1..=5).chain(std::iter::once(0)).chain(6..40));
    let delta = ui.set_rows_keyed(list, &reordered).expect("reorder apply");
    assert_eq!(
        (delta.inserted, delta.updated, delta.removed, delta.moved),
        (0, 0, 0, 6),
        "the reorder moves keys 0..=5: {delta:?}"
    );
    assert!(
        wait_until(&mut ui, 2_000, |ui| {
            ui.visible_anchor(list).ok().flatten() == Some(RowKey(0))
        }),
        "the keyed apply must re-anchor the scrolled container to key 0's new row: {:?}",
        ui.visible_anchor(list)
    );

    // Programmatic selection maps the index to its key (anchor row included),
    // and `clear_selection` resets both the keyed and the shared state and
    // reports the reset once.
    ui.set_selected_index(list, 5).expect("select the row");
    assert_eq!(ui.selected_row_key(list), Some(RowKey(0)));
    let _ = pump_for(&mut ui, 200);
    ui.clear_selection(list).expect("clear the selection");
    assert_eq!(ui.selected_row_key(list), None);
    let seen = pump_for(&mut ui, 300);
    assert!(
        seen.iter().any(|event| matches!(
            event,
            UiEvent::SelectionChanged {
                widget_id,
                selected: None,
                index: None,
            } if *widget_id == list
        )),
        "clear_selection must report the reset once: {seen:?}"
    );

    ui.set_rows_keyed(
        list,
        &[RowSet::new(10, &["Ten"]), RowSet::new(11, &["Eleven"])],
    )
    .expect("shrink to rows that fit");
    assert!(
        wait_until(&mut ui, 2_000, |ui| {
            ui.rows_end_visible(list).unwrap_or(false)
        }),
        "the last row is visible when all rows fit the viewport"
    );
}
