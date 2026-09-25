#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

//! B-563 GTK evidence: the WINWIDGET-012 columned `ListView` through the
//! shared `Ui`. The lane composes columns inside the shipped `gtk::ListBox`
//! row contract (see `columned_list_view_composes_headers_and_cells` in
//! `src/backend/linux_gtk.rs` for the native structure), so the shipped
//! shared behaviors keep working over a columned widget: the shared guards
//! accept the column model, keyed applies still classify and apply, keyed
//! selection maps indexes to row keys, and clearing the selection reports
//! the reset.
//!
//! The smoke needs a display: run it under a virtual one
//! (`xvfb-run -a cargo test --features gtk-backend`), the same shape as the CI
//! `gtk-ubuntu` cell and the WSL lane. The file carries exactly one test so
//! `cargo test`'s in-process parallelism can never race `gtk::init`.

use gtk4 as gtk;
use native_gui_rs::backend::linux_gtk::GtkBackend;
use native_gui_rs::{ColumnSpec, RowKey, RowSet, Ui, UiEvent, WidgetKind};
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

#[test]
fn columned_list_keeps_the_row_contract_on_gtk() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new(
        "com.native_gui_rs.tests.gtk_list_columns_smoke",
    ));

    let window = ui
        .create(WidgetKind::Window, Some("GTK columned list smoke"))
        .expect("create the window");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create the container");
    let list = ui
        .create(WidgetKind::ListView, None)
        .expect("create the list");
    ui.set_container_scroll(container, true, false)
        .expect("make the container scroll");
    ui.attach(window, container).expect("attach the container");
    ui.attach(container, list).expect("attach the list");
    ui.set_size(window, 360, 220).expect("size the window");
    ui.show(window).expect("show the window");
    let _ = pump_for(&mut ui, 200);

    // The columned mapping accepts the shared model instead of reporting the
    // typed `list_view_columns` refusal, and cells apply over it.
    ui.set_list_columns(
        list,
        &[
            ColumnSpec::new("Name").with_width(120),
            ColumnSpec::new("Size"),
        ],
    )
    .expect("install columns on the GTK lane");
    ui.set_list_rows(
        list,
        &[
            vec!["alpha".to_owned(), "1 KB".to_owned()],
            vec!["beta".to_owned(), "2 KB".to_owned()],
        ],
    )
    .expect("install row cells");

    // A keyed apply still classifies through the shared model; the ListView
    // keyed contract is one cell per row (DX-009).
    let delta = ui
        .set_rows_keyed(
            list,
            &[RowSet::new(1, &["alpha"]), RowSet::new(2, &["beta"])],
        )
        .expect("keyed apply over the columned widget");
    assert_eq!(
        (delta.inserted, delta.updated, delta.removed),
        (2, 0, 0),
        "the first keyed apply inserts both rows: {delta:?}"
    );
    let _ = pump_for(&mut ui, 400);

    // Keyed selection maps the index to its row key, and the clear reports
    // the reset once - the same observable contract as the shipped list.
    ui.set_selected_index(list, 1).expect("select the row");
    assert_eq!(ui.selected_row_key(list), Some(RowKey(2)));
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

    // Empty columns return the widget to the shipped single-column contract
    // without an error.
    ui.set_list_columns(list, &[]).expect("clear columns");
    ui.set_data_list_items(list, &["solo".to_owned()])
        .expect("plain items over the cleared contract");
}
