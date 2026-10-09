use native_gui::backend::mock::MockBackend;
use native_gui::{GuiError, RowKey, RowSet, Ui, WidgetKind};

fn row(key: u64, text: &str) -> RowSet {
    RowSet::new(key, &[text])
}

#[test]
fn mock_reports_when_the_last_keyed_row_is_visible() {
    let mut ui = Ui::new(MockBackend::default());
    let list = ui.create(WidgetKind::DataList, None).expect("create list");
    ui.set_rows_keyed(
        list,
        &[
            row(1, "one"),
            row(2, "two"),
            row(3, "three"),
            row(4, "four"),
        ],
    )
    .expect("set rows");

    ui.backend_mut().scroll_anchors.insert(list, 0);
    ui.backend_mut().visible_row_counts.insert(list, 2);
    assert!(!ui.rows_end_visible(list).expect("observe top viewport"));

    ui.backend_mut().scroll_anchors.insert(list, 2);
    assert!(ui.rows_end_visible(list).expect("observe final rows"));

    ui.set_rows_keyed(list, &[]).expect("clear rows");
    assert!(!ui.rows_end_visible(list).expect("empty list is not at end"));
}

#[test]
fn keyed_row_scroll_restoration_errors_are_returned_after_model_update() {
    let mut ui = Ui::new(MockBackend::default());
    let list = ui.create(WidgetKind::DataList, None).expect("create list");
    ui.set_rows_keyed(list, &[row(1, "before")])
        .expect("set initial row");
    ui.backend_mut().scroll_anchors.insert(list, 0);
    ui.backend_mut().scroll_failures.insert(
        list,
        GuiError::Backend("scroll restoration failed".to_owned()),
    );

    let result = ui.set_rows_keyed(list, &[row(2, "after")]);
    assert_eq!(
        result,
        Err(GuiError::Backend("scroll restoration failed".to_owned()))
    );
    assert_eq!(
        ui.visible_anchor(list).expect("read updated model"),
        Some(RowKey(2))
    );
}
