//! Headless walkthrough for the columned `ListView` contract (WINWIDGET-012,
//! B-565; default features, CI-runnable).
//!
//! Mirrors `gui_widget_list_view.rs` on the Mock backend. The shipped
//! single-column path (`set_data_list_items` + selection) runs first; the
//! shared column model (B-528) is layered on top: column headers with width
//! preferences, ragged and over-long rows stored verbatim for the documented
//! cell rule (missing trailing cells render empty, cells beyond the column
//! count are ignored), selection over the columned display, and the
//! empty-column reset back to the single-column contract.
//!
//! Lane status: Cocoa renders `list_columns` when non-empty (compile-verified
//! off-Mac, B-564); the GTK and Win32 mappings are B-563/B-562.

use native_gui::backend::mock::MockBackend;
use native_gui::{ColumnSpec, Ui, UiEvent, WidgetKind};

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

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());

    // 1. Same tree as the native example: window > container > ListView.
    let window = ui
        .create(WidgetKind::Window, Some("ListView widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let list_view = ui.create(WidgetKind::ListView, None).unwrap();
    ui.attach(window, container).unwrap();
    ui.attach(container, list_view).unwrap();
    ui.set_min_size(list_view, 320, 180).unwrap();
    ui.set_flex_grow(container, 1.0).unwrap();
    ui.set_flex_grow(list_view, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 480, 280).unwrap();
    ui.show(window).unwrap();
    harness.check(
        ui.widget_count() == 3,
        "tree builds the window, container, and ListView",
    );
    harness.check(
        ui.flex_grow(container) == Ok(1.0) && ui.flex_grow(list_view) == Ok(1.0),
        "container and ListView absorb main-axis space via flex-grow",
    );
    harness.check(
        ui.widget(window).and_then(|w| w.size) == Some((480, 280)),
        "window explicit size is recorded",
    );

    // 2. Shipped single-column contract first: items plus selection.
    ui.set_data_list_items(
        list_view,
        &["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
    )
    .unwrap();
    ui.set_selected_index(list_view, 1).unwrap();
    let spec = ui.widget(list_view).expect("list view spec");
    harness.check(
        spec.data_list_items == vec!["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
        "single-column items are recorded in order",
    );
    harness.check(
        spec.selected_index == Some(1),
        "the selected index is recorded on the shared spec",
    );

    // 3. Column headers with width preferences.
    let columns = vec![
        ColumnSpec::new("Name").with_width(220),
        ColumnSpec::new("Size"),
        ColumnSpec::new("Modified").with_width(120),
    ];
    ui.set_list_columns(list_view, &columns).expect("columns");
    harness.check(
        ui.widget(list_view).unwrap().list_columns == columns,
        "column headers and width preferences are recorded in order",
    );
    harness.check(
        ui.backend()
            .created
            .get(&list_view)
            .map(|created| created.list_columns.clone())
            == Some(columns.clone()),
        "the Mock backend records the same column model",
    );

    // 4. Ragged and over-long rows are stored verbatim; the documented cell
    // rule is applied at render time by the lanes.
    let rows = vec![
        vec![
            "budget.csv".to_owned(),
            "33 B".to_owned(),
            "2026-09-24".to_owned(),
        ],
        // Ragged: no Modified cell - renders as an empty trailing cell.
        vec!["docs".to_owned(), "2 files".to_owned()],
        // Over-long: the extra cell is ignored by the column count.
        vec![
            "notes.txt".to_owned(),
            "34 B".to_owned(),
            "2026-09-24".to_owned(),
            "ignored".to_owned(),
        ],
    ];
    ui.set_list_rows(list_view, &rows).expect("rows");
    let spec = ui.widget(list_view).expect("list view spec");
    harness.check(
        spec.list_rows == rows,
        "row cells round-trip verbatim (ragged rows stay ragged)",
    );
    harness.check(
        spec.list_rows[1].len() < spec.list_columns.len(),
        "the ragged row has fewer cells than columns (empty trailing cell)",
    );
    harness.check(
        spec.list_rows[2].len() > spec.list_columns.len(),
        "the over-long row keeps its extra cell in the model (ignored when rendered)",
    );
    harness.check(
        ui.backend()
            .created
            .get(&list_view)
            .map(|created| created.list_rows.clone())
            == Some(rows.clone()),
        "the Mock backend records the same row cells",
    );

    // 5. Selection over the columned display: single, multi, and clear.
    ui.set_selected_index(list_view, 1).expect("select");
    ui.set_selected_indices(list_view, &[0, 2])
        .expect("multi-select");
    harness.check(
        ui.widget(list_view).unwrap().selected_index == Some(1)
            && ui.widget(list_view).unwrap().selected_indices == [0, 2],
        "single and multi selection coexist on the columned list",
    );
    ui.clear_selection(list_view).expect("clear selection");
    harness.check(
        ui.widget(list_view).unwrap().selected_index.is_none()
            && ui.widget(list_view).unwrap().selected_indices.is_empty(),
        "clear_selection resets both selection shapes",
    );

    // 6. Selection events survive the column model: clearing the selection
    // queues an empty SelectionChanged (so observers never miss a silent
    // reset), and a lane-style event with the row index and text round-trips
    // through the same shared path.
    let cleared = ui.poll_event().expect("poll").expect("clear event");
    harness.check(
        matches!(
            cleared,
            UiEvent::SelectionChanged { widget_id, ref selected, index }
                if widget_id == list_view && selected.is_none() && index.is_none()
        ),
        "clear_selection queues an empty SelectionChanged",
    );
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: list_view,
        selected: Some("docs".to_owned()),
        index: Some(1),
    });
    let event = ui.poll_event().expect("poll").expect("one event");
    harness.check(
        matches!(
            event,
            UiEvent::SelectionChanged { widget_id, ref selected, index }
                if widget_id == list_view
                    && selected.as_deref() == Some("docs")
                    && index == Some(1)
        ),
        "SelectionChanged carries the row index and text",
    );

    // 7. Empty columns return the widget to the shipped single-column
    // contract; the single-column items are untouched.
    ui.set_list_columns(list_view, &[]).expect("clear columns");
    let spec = ui.widget(list_view).expect("list view spec");
    harness.check(
        spec.list_columns.is_empty(),
        "an empty column list clears the columned model",
    );
    harness.check(
        spec.data_list_items == vec!["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
        "the single-column items survive the columned round-trip",
    );

    if harness.failures == 0 {
        println!(
            "mock_widget_list_view PASS — {} scenarios, {} columns, {} rows",
            harness.scenarios,
            columns.len(),
            rows.len()
        );
    } else {
        println!(
            "mock_widget_list_view FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
