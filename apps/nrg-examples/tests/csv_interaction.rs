#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
#[path = "../examples/common/csv_editor/mod.rs"]
mod csv_editor;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
mod gtk_shell_tests {
    use super::csv_editor::shell::CsvEditorApp;
    use nrg::app::{App, AppFlow};
    use nrg::backend::linux_gtk::GtkBackend;
    use nrg::{Ui, UiEvent};
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn gtk_shell_applies_grid_commits_and_leaves_cancelled_edits_unchanged() {
        gtk4::init().expect("GTK test display must be available");
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("nrg-csv-gtk-shell-{}-{id}.csv", std::process::id()));
        fs::write(&path, "name,qty\napples,2\npears,3\n").expect("write CSV fixture");

        let backend = GtkBackend::new(&format!(
            "dev.nrg.tests.csveditor.p{}.n{}",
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
