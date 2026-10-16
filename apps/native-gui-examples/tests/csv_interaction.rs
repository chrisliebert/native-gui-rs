#[path = "../examples/common/csv_editor/mod.rs"]
mod csv_editor;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
mod gtk_shell_tests {
    use super::csv_editor::shell::CsvEditorApp;
    use native_gui::app::{App, AppFlow};
    use native_gui::backend::linux_gtk::GtkBackend;
    use native_gui::{Ui, UiEvent};
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn gtk_shell_applies_grid_commits_and_leaves_cancelled_edits_unchanged() {
        gtk4::init().expect("GTK test display must be available");
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-csv-gtk-shell-{}-{id}.csv",
            std::process::id()
        ));
        fs::write(&path, "name,qty\napples,2\npears,3\n").expect("write CSV fixture");

        let backend = GtkBackend::new(&format!(
            "dev.native_gui.tests.csveditor.p{}.n{}",
            std::process::id(),
            id
        ));
        let mut ui = Ui::new(backend);
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).expect("build native CSV shell");
        let ids = app.widget_ids().expect("shell widgets");
        assert_eq!(window, ids.window);

        assert_eq!(
            app.update(
                &mut ui,
                UiEvent::SelectionChanged {
                    widget_id: ids.open,
                    selected: Some(path.display().to_string()),
                    index: None,
                }
            )
            .expect("open source"),
            AppFlow::Continue
        );
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .expect("confirm import");

        app.update(
            &mut ui,
            UiEvent::GridCellEditingStarted {
                widget_id: ids.grid,
                row: 1,
                col: 0,
            },
        )
        .expect("begin grid edit");
        assert_eq!(
            ui.widget(ids.grid)
                .and_then(|spec| spec.data_grid_rows.get(1))
                .and_then(|row| row.first())
                .map(String::as_str),
            Some("apples"),
            "starting an edit does not mutate the document"
        );
        app.update(
            &mut ui,
            UiEvent::GridCellEditingFinished {
                widget_id: ids.grid,
                row: 1,
                col: 0,
                new_value: "oranges".to_owned(),
            },
        )
        .expect("commit native grid edit");
        assert_eq!(
            ui.widget(ids.grid)
                .and_then(|spec| spec.data_grid_rows.get(1))
                .and_then(|row| row.first())
                .map(String::as_str),
            Some("oranges")
        );

        app.update(
            &mut ui,
            UiEvent::GridCellEditingStarted {
                widget_id: ids.grid,
                row: 2,
                col: 0,
            },
        )
        .expect("begin second edit");
        assert_eq!(
            ui.widget(ids.grid)
                .and_then(|spec| spec.data_grid_rows.get(2))
                .and_then(|row| row.first())
                .map(String::as_str),
            Some("pears"),
            "a cancelled edit emits no finish event and leaves its value intact"
        );

        ui.set_close_guard(window, false)
            .expect("release close guard before test teardown");
        ui.remove(window).expect("remove test window");
        drop(app);
        drop(ui);
        fs::remove_file(path).expect("remove CSV fixture");
    }
}

mod mock_interaction_tests {
    use super::csv_editor::shell::CsvEditorApp;
    use native_gui::app::App;
    use native_gui::backend::mock::MockBackend;
    use native_gui::{Ui, UiEvent};
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(100);

    #[test]
    fn mock_shell_sorts_numeric_column_by_value_not_lexicographically() {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-csv-mock-sort-{}-{id}.csv",
            std::process::id()
        ));
        fs::write(&path, "name,qty\napples,10\npears,2\nbananas,9\n").expect("write CSV fixture");

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).expect("build CSV shell");
        let ids = app.widget_ids().expect("shell widgets");
        assert_eq!(window, ids.window);

        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(path.display().to_string()),
                index: None,
            },
        )
        .expect("open source");
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .expect("confirm import");

        // Select cell at row 1, col 1 ("10" in qty column)
        app.update(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.grid,
                row: 1,
                col: 1,
            },
        )
        .expect("select qty cell");

        // Click sort button: Ascending sort on qty (numeric): 2, 9, 10
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.sort_button,
            },
        )
        .expect("sort ascending");

        let rows = ui.widget(ids.grid).unwrap().data_grid_rows.clone();
        // Row 0 is header ["name", "qty"]
        assert_eq!(rows[1], vec!["pears", "2"]);
        assert_eq!(rows[2], vec!["bananas", "9"]);
        assert_eq!(rows[3], vec!["apples", "10"]);

        // Click sort button again: Descending sort on qty (numeric): 10, 9, 2
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.sort_button,
            },
        )
        .expect("sort descending");

        let rows_desc = ui.widget(ids.grid).unwrap().data_grid_rows.clone();
        assert_eq!(rows_desc[1], vec!["apples", "10"]);
        assert_eq!(rows_desc[2], vec!["bananas", "9"]);
        assert_eq!(rows_desc[3], vec!["pears", "2"]);

        // Now select text column (col 0: "name")
        app.update(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.grid,
                row: 1,
                col: 0,
            },
        )
        .expect("select name cell");

        // Click sort button: Ascending sort on name (text): apples, bananas, pears
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.sort_button,
            },
        )
        .expect("sort name ascending");

        let rows_text = ui.widget(ids.grid).unwrap().data_grid_rows.clone();
        assert_eq!(rows_text[1], vec!["apples", "10"]);
        assert_eq!(rows_text[2], vec!["bananas", "9"]);
        assert_eq!(rows_text[3], vec!["pears", "2"]);

        // Click sort button again: Descending sort on name (text): pears, bananas, apples
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.sort_button,
            },
        )
        .expect("sort name descending");

        let rows_text_desc = ui.widget(ids.grid).unwrap().data_grid_rows.clone();
        assert_eq!(rows_text_desc[1], vec!["pears", "2"]);
        assert_eq!(rows_text_desc[2], vec!["bananas", "9"]);
        assert_eq!(rows_text_desc[3], vec!["apples", "10"]);

        fs::remove_file(path).ok();
    }

    #[test]
    fn mock_shell_rectangular_selection_highlights_match_copied_cells() {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-csv-mock-rect-sel-{}-{id}.csv",
            std::process::id()
        ));
        fs::write(&path, "colA,colB,colC\n1,2,3\n4,5,6\n7,8,9\n").expect("write CSV fixture");

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).expect("build CSV shell");
        let ids = app.widget_ids().expect("shell widgets");
        assert_eq!(window, ids.window);

        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(path.display().to_string()),
                index: None,
            },
        )
        .expect("open source");
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .expect("confirm import");

        // Select a 2x2 rectangle across rows 1..=2 and columns 0..=1
        // (records 1 and 2, cells (1, 0), (1, 1), (2, 0), (2, 1))
        app.update(
            &mut ui,
            UiEvent::GridSelectionChanged {
                widget_id: ids.grid,
                selected_ranges: vec![(1, 0), (2, 1)],
            },
        )
        .expect("select 2x2 rectangle");

        // Verify logical selection bounds
        let sel = app.selection().expect("selection present");
        assert_eq!(sel.bounds(), (1, 2, 0, 1));
        assert_eq!(app.selected_cells(), vec![(1, 0), (1, 1), (2, 0), (2, 1)]);

        // Trigger Copy command via copy button
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.copy,
            },
        )
        .expect("copy selection");

        // Assert clipboard content matches the 2x2 rectangle as TSV:
        // row 1: "1\t2", row 2: "4\t5"
        assert_eq!(app.clipboard(), "1\t2\n4\t5\n");

        // Test filter preservation: filter for "4" (matches record 2, intersecting selection)
        ui.set_text(ids.filter_input, "4")
            .expect("set filter input");
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.filter_button,
            },
        )
        .expect("apply filter matching selection");

        // Selection is preserved because the filtered projection intersects it
        assert!(app.selection().is_some());

        // Test filter non-intersecting: filter for "7" (record 3, outside selection rows 1..=2)
        ui.set_text(ids.filter_input, "7")
            .expect("set filter input");
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.filter_button,
            },
        )
        .expect("apply filter non-matching selection");

        // The previous 2x2 rectangular selection was cleared; the grid reset to single focus on the first visible record
        let new_sel = app
            .selection()
            .expect("selection defaulted to first visible record");
        assert_eq!(new_sel.bounds(), (0, 0, 0, 0));
        assert_eq!(app.selected_cells(), vec![(0, 0)]);

        fs::remove_file(path).ok();
    }

    #[test]
    fn mock_ragged_file_col_count_matches_materialized_width() {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-csv-mock-ragged-{}-{id}.csv",
            std::process::id()
        ));
        // First row (header) has 2 columns; data row 1 has 4 columns; data row 2 has 3 columns
        fs::write(&path, "col1,col2\n10,20,30,40\n50,60,70\n").expect("write ragged CSV fixture");

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).expect("build CSV shell");
        let ids = app.widget_ids().expect("shell widgets");
        assert_eq!(window, ids.window);

        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(path.display().to_string()),
                index: None,
            },
        )
        .expect("open source");
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .expect("confirm import");

        // Verify that the grid widget materialized all rows to the widest width (4 columns)
        let rows = ui.widget(ids.grid).unwrap().data_grid_rows.clone();
        assert_eq!(rows.len(), 3); // header + 2 data rows
        assert_eq!(rows[0].len(), 4, "header row materialized to widest width");
        assert_eq!(rows[1].len(), 4, "widest data row materialized to width 4");
        assert_eq!(rows[2].len(), 4, "shorter data row padded to width 4");
        assert_eq!(rows[0], vec!["col1", "col2", "", ""]);
        assert_eq!(rows[1], vec!["10", "20", "30", "40"]);
        assert_eq!(rows[2], vec!["50", "60", "70", ""]);

        // Verify CsvGridModel::col_count() equals 4 (materialized width == width_stats().max)
        let model = super::csv_editor::shell::CsvGridModel::new((*rows).clone(), 4, true);
        use native_gui::widgets::DataGridModel;
        assert_eq!(model.col_count(), 4);

        fs::remove_file(path).ok();
    }
}
