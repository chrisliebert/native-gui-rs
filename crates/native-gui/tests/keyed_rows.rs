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

#[test]
fn incremental_row_updates_avoid_full_rebuild() {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None).expect("create grid");
    let initial = vec![
        RowSet::new(1, &["a1", "b1"]),
        RowSet::new(2, &["a2", "b2"]),
        RowSet::new(3, &["a3", "b3"]),
    ];
    let d1 = ui.set_rows_keyed(grid, &initial).expect("initial set");
    assert_eq!(d1.inserted, 3);
    assert_eq!(ui.backend().row_writes.get(&grid).copied().unwrap_or(0), 1);

    // Edit a single row (key 2)
    let edited = vec![
        RowSet::new(1, &["a1", "b1"]),
        RowSet::new(2, &["a2_edited", "b2_edited"]),
        RowSet::new(3, &["a3", "b3"]),
    ];
    let d2 = ui.set_rows_keyed(grid, &edited).expect("single cell edit");
    assert_eq!(d2.updated, 1);
    assert_eq!(d2.inserted, 0);
    assert_eq!(d2.removed, 0);
    assert_eq!(
        ui.backend().created[&grid].data_grid_rows[1],
        vec!["a2_edited".to_string(), "b2_edited".to_string()]
    );
    assert_eq!(ui.backend().row_writes.get(&grid).copied().unwrap_or(0), 2);

    // Insert a new row (key 4)
    let inserted = vec![
        RowSet::new(1, &["a1", "b1"]),
        RowSet::new(4, &["a4", "b4"]),
        RowSet::new(2, &["a2_edited", "b2_edited"]),
        RowSet::new(3, &["a3", "b3"]),
    ];
    let d3 = ui.set_rows_keyed(grid, &inserted).expect("insert row");
    assert_eq!(d3.inserted, 1);
    assert_eq!(ui.backend().created[&grid].data_grid_rows.len(), 4);
    assert_eq!(
        ui.backend().created[&grid].data_grid_rows[1],
        vec!["a4".to_string(), "b4".to_string()]
    );

    // Remove a row (key 1)
    let removed = vec![
        RowSet::new(4, &["a4", "b4"]),
        RowSet::new(2, &["a2_edited", "b2_edited"]),
        RowSet::new(3, &["a3", "b3"]),
    ];
    let d4 = ui.set_rows_keyed(grid, &removed).expect("remove row");
    assert_eq!(d4.removed, 1);
    assert_eq!(ui.backend().created[&grid].data_grid_rows.len(), 3);
    assert_eq!(
        ui.backend().created[&grid].data_grid_rows[0],
        vec!["a4".to_string(), "b4".to_string()]
    );

    // Move a row (key 3 to front)
    let moved = vec![
        RowSet::new(3, &["a3", "b3"]),
        RowSet::new(4, &["a4", "b4"]),
        RowSet::new(2, &["a2_edited", "b2_edited"]),
    ];
    let d5 = ui.set_rows_keyed(grid, &moved).expect("move row");
    assert_eq!(d5.moved, 3);
    assert_eq!(
        ui.backend().created[&grid].data_grid_rows[0],
        vec!["a3".to_string(), "b3".to_string()]
    );
}

#[test]
fn test_5k_datagrid_incremental_updates_and_seam_contract() {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui.create(WidgetKind::DataGrid, None).expect("grid created");

    // 1. Initial 5,000 rows x 8 cells
    let rows_a: Vec<RowSet> = (0..5_000)
        .map(|i| {
            let cells: Vec<String> = (0..8).map(|c| format!("r{i}c{c}")).collect();
            RowSet::new(
                i as u64,
                &cells.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            )
        })
        .collect();

    let d_init = ui.set_rows_keyed(grid, &rows_a).expect("initial set");
    assert_eq!(d_init.inserted, 5_000);
    assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(1));
    assert_eq!(ui.backend().applied_row_ops.len(), 0);

    // 2. No-op apply on 5,000 rows
    let d_noop = ui.set_rows_keyed(grid, &rows_a).expect("noop set");
    assert!(d_noop.is_noop());
    assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(1));
    assert_eq!(ui.backend().applied_row_ops.len(), 0);

    // 3. Single-cell update on row 2500
    let mut rows_b = rows_a.clone();
    let mut edited_cells: Vec<String> = (0..8).map(|c| format!("r2500c{c}")).collect();
    edited_cells[3] = "r2500c3_edited".to_string();
    rows_b[2500] = RowSet::new(
        2500,
        &edited_cells.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
    );

    let d_update = ui
        .set_rows_keyed(grid, &rows_b)
        .expect("single cell update");
    assert_eq!(d_update.updated, 1);
    assert_eq!(d_update.unchanged, 4_999);
    assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(2));
    assert_eq!(ui.backend().applied_row_ops.len(), 1);
    let (w_id, ref ops) = ui.backend().applied_row_ops[0];
    assert_eq!(w_id, grid);
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0],
        native_gui::RowOp::Update { index: 2500, .. }
    ));
    assert_eq!(
        ui.widget(grid).unwrap().data_grid_rows[2500][3],
        "r2500c3_edited"
    );
    assert_eq!(
        ui.backend().created[&grid].data_grid_rows[2500][3],
        "r2500c3_edited"
    );
    assert_eq!(ui.widget(grid).unwrap().data_grid_rows[0][0], "r0c0");

    // 4. Single row insert at index 1000
    let mut rows_c = rows_b.clone();
    let new_inserted = RowSet::new(
        99_999,
        &[
            "new0", "new1", "new2", "new3", "new4", "new5", "new6", "new7",
        ],
    );
    rows_c.insert(1000, new_inserted);

    let d_insert = ui.set_rows_keyed(grid, &rows_c).expect("insert row");
    assert_eq!(d_insert.inserted, 1);
    assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(3));
    assert_eq!(ui.backend().applied_row_ops.len(), 2);
    let (w_id, ref ops) = ui.backend().applied_row_ops[1];
    assert_eq!(w_id, grid);
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0],
        native_gui::RowOp::Insert { index: 1000, .. }
    ));
    assert_eq!(ui.widget(grid).unwrap().data_grid_rows.len(), 5_001);
    assert_eq!(ui.widget(grid).unwrap().data_grid_rows[1000][0], "new0");

    // 5. Single row remove at index 1000
    let rows_d = rows_b;
    let d_remove = ui.set_rows_keyed(grid, &rows_d).expect("remove row");
    assert_eq!(d_remove.removed, 1);
    assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(4));
    assert_eq!(ui.backend().applied_row_ops.len(), 3);
    let (w_id, ref ops) = ui.backend().applied_row_ops[2];
    assert_eq!(w_id, grid);
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0],
        native_gui::RowOp::Remove {
            index: 1000,
            key: RowKey(99_999)
        }
    ));
    assert_eq!(ui.widget(grid).unwrap().data_grid_rows.len(), 5_000);
    assert_eq!(ui.widget(grid).unwrap().data_grid_rows[1000][0], "r1000c0");

    // 6. Single row move (move row from index 0 to index 50)
    let mut rows_e = rows_d.clone();
    let moved_row = rows_e.remove(0);
    rows_e.insert(50, moved_row);

    let d_move = ui.set_rows_keyed(grid, &rows_e).expect("move row");
    assert!(d_move.moved > 0);
    assert_eq!(ui.backend().row_writes.get(&grid).copied(), Some(5));
    assert_eq!(ui.backend().applied_row_ops.len(), 4);
    let (w_id, ref ops) = ui.backend().applied_row_ops[3];
    assert_eq!(w_id, grid);
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0],
        native_gui::RowOp::Move {
            from_index: 0,
            to_index: 50,
            key: RowKey(0)
        }
    ));
    assert_eq!(ui.widget(grid).unwrap().data_grid_rows[50][0], "r0c0");
}
