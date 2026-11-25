//! CSV Workbench action tour (B-1038).
//!
//! Every step starts from the bundled `assets/showcase/sales_pipeline.csv`
//! (120 deals, eight columns, quoted commas, and four deliberately missing or
//! invalid amounts), so no capture shows the empty first-launch workbench.

use crate::csv_editor::shell::{CsvEditorApp, WidgetIds};
use crate::showcase::{Exclusion, Expect, Input, Step, Tour};

/// Absolute path of the bundled sample CSV.
pub fn sample_csv_path() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/examples/assets/showcase/sales_pipeline.csv"
    )
    .to_owned()
}

/// Where the export step writes. A fixed demo folder is used so captures
/// never show a real user temp path (X12).
pub fn export_path() -> String {
    let dir = if cfg!(windows) {
        std::path::PathBuf::from(r"C:\Users\Public\sample-home")
    } else {
        std::path::PathBuf::from("/tmp/sample-home")
    };
    let _ = std::fs::create_dir_all(&dir);
    dir.join("native-gui-showcase-germany-deals.csv")
        .display()
        .to_string()
}

fn ids(app: &CsvEditorApp) -> WidgetIds {
    app.widget_ids()
        .expect("workbench is built before a step runs")
}

fn status(app: &CsvEditorApp) -> Option<native_gui::WidgetId> {
    app.widget_ids().map(|ids| ids.status)
}

/// Column index of `amount_usd` in the sample file.
const AMOUNT: usize = 5;
/// Column index of `stage` in the sample file.
const STAGE: usize = 4;

/// Opens the sample and confirms the import (the state most steps start from).
fn imported(app: &CsvEditorApp) -> Vec<Input> {
    let ids = ids(app);
    vec![
        Input::Choose(ids.open, sample_csv_path()),
        Input::Click(ids.confirm_import),
    ]
}

fn with(mut base: Vec<Input>, more: impl IntoIterator<Item = Input>) -> Vec<Input> {
    base.extend(more);
    base
}

fn edited(app: &CsvEditorApp) -> Vec<Input> {
    let ids = ids(app);
    with(
        imported(app),
        [
            Input::GridCell(ids.grid, 3, STAGE),
            Input::Type(ids.inspector, "Closed Won".into()),
            Input::Click(ids.apply),
        ],
    )
}

/// The CSV Workbench tour: one step per command button plus cell selection.
pub fn tour() -> Tour<CsvEditorApp> {
    Tour {
        app: "gui_csv_editor",
        title: "CSV Workbench",
        sample_data: "sales_pipeline.csv: 120 sales deals with deal id, company, contact, country, stage, \
amount, close date, and owner. Company names contain quoted commas, and three blank amounts plus one \
`TBD` give the validator real findings.",
        steps: vec![
            Step {
                id: "open-preview",
                title: "Open a CSV and preview the import",
                trigger: "Open CSV…",
                description: "The sniffed import proposal: detected delimiter, header row, and a preview page of records, waiting for confirmation.",
                script: |app| vec![Input::Choose(ids(app).open, sample_csv_path())],
                expect: Some(Expect { widget: status, contains: "Preview: " }),
            },
            Step {
                id: "confirm-import",
                title: "Confirm the import",
                trigger: "Confirm import",
                description: "The confirmed document, indexed and shown one page at a time in the grid.",
                script: imported,
                expect: Some(Expect { widget: status, contains: "Indexed" }),
            },
            Step {
                id: "next-page",
                title: "Next page",
                trigger: "Next / index",
                description: "Page two of the indexed records; indexing continues on demand as you page.",
                script: |app| with(imported(app), [Input::Click(ids(app).next)]),
                expect: None,
            },
            Step {
                id: "previous-page",
                title: "Previous page",
                trigger: "Previous page",
                description: "Back to the first page, header row included.",
                script: |app| {
                    let ids = ids(app);
                    with(imported(app), [Input::Click(ids.next), Input::Click(ids.previous)])
                },
                expect: None,
            },
            Step {
                id: "select-cell",
                title: "Inspect a cell",
                trigger: "Click a grid cell",
                description: "Selecting a cell loads its value into the inspector below the grid.",
                script: |app| with(imported(app), [Input::GridCell(ids(app).grid, 3, 1)]),
                expect: Some(Expect { widget: status, contains: "column 2 selected" }),
            },
            Step {
                id: "filter",
                title: "Filter records",
                trigger: "Filter",
                description: "Every record that mentions Germany in any column.",
                script: |app| {
                    let ids = ids(app);
                    with(imported(app), [Input::Type(ids.filter_input, "Germany".into()), Input::Click(ids.filter_button)])
                },
                expect: Some(Expect { widget: status, contains: "Filter 'Germany': 13 matching record(s)" }),
            },
            Step {
                id: "reset-view",
                title: "Reset the view",
                trigger: "Reset view",
                description: "Clears the filter and sort and returns to all document records.",
                script: |app| {
                    let ids = ids(app);
                    with(
                        imported(app),
                        [
                            Input::Type(ids.filter_input, "Germany".into()),
                            Input::Click(ids.filter_button),
                            Input::Click(ids.reset_view),
                        ],
                    )
                },
                expect: Some(Expect { widget: status, contains: "Reset view" }),
            },
            Step {
                id: "sort",
                title: "Sort by the selected column",
                trigger: "Sort col",
                description: "Deals sorted by stage, the column of the selected cell.",
                script: |app| {
                    let ids = ids(app);
                    with(imported(app), [Input::GridCell(ids.grid, 1, STAGE), Input::Click(ids.sort_button)])
                },
                expect: Some(Expect { widget: status, contains: "Sorted 120 records by column 5" }),
            },
            Step {
                id: "validate",
                title: "Validate a column",
                trigger: "Validate",
                description: "Validate counts blanks once and applies the type the column fits (number here), flagging the 3 blank amounts and the TBD one.",
                script: |app| {
                    let ids = ids(app);
                    with(imported(app), [Input::GridCell(ids.grid, 2, AMOUNT), Input::Click(ids.validate_button)])
                },
                expect: Some(Expect { widget: status, contains: "4 data check issue(s) on column 6 (3 blank, 1 not a number)" }),
            },
            Step {
                id: "apply-cell",
                title: "Edit a cell",
                trigger: "Apply cell",
                description: "A deal moved to Closed Won through the inspector, committed as an undoable transaction.",
                script: edited,
                expect: Some(Expect { widget: status, contains: "Updated record" }),
            },
            Step {
                id: "undo",
                title: "Undo an edit",
                trigger: "Undo",
                description: "The previous edit rolled back.",
                script: |app| with(edited(app), [Input::Click(ids(app).undo)]),
                expect: Some(Expect { widget: status, contains: "Undid 1 cell changes" }),
            },
            Step {
                id: "redo",
                title: "Redo an edit",
                trigger: "Redo",
                description: "The undone edit re-applied.",
                script: |app| {
                    let ids = ids(app);
                    with(edited(app), [Input::Click(ids.undo), Input::Click(ids.redo)])
                },
                expect: Some(Expect { widget: status, contains: "Redid 1 cell changes" }),
            },
            Step {
                id: "copy",
                title: "Copy cells",
                trigger: "Copy",
                description: "The selected cell copied to the clipboard as quoted TSV.",
                script: |app| {
                    let ids = ids(app);
                    with(imported(app), [Input::GridCell(ids.grid, 2, 1), Input::Click(ids.copy)])
                },
                expect: Some(Expect { widget: status, contains: "Copied" }),
            },
            Step {
                id: "paste",
                title: "Paste cells",
                trigger: "Paste",
                description: "A copied company name pasted into another deal as one edit transaction.",
                script: |app| {
                    let ids = ids(app);
                    with(
                        imported(app),
                        [
                            Input::GridCell(ids.grid, 2, 1),
                            Input::Click(ids.copy),
                            Input::GridCell(ids.grid, 4, 1),
                            Input::Click(ids.paste),
                        ],
                    )
                },
                expect: Some(Expect { widget: status, contains: "Pasted 1 cells" }),
            },
            Step {
                id: "export",
                title: "Export the visible records",
                trigger: "Export visible…",
                description: "The filtered German deals written to a new CSV file.",
                script: |app| {
                    let ids = ids(app);
                    with(
                        imported(app),
                        [
                            Input::Type(ids.filter_input, "Germany".into()),
                            Input::Click(ids.filter_button),
                            Input::Choose(ids.export_button, export_path()),
                        ],
                    )
                },
                expect: Some(Expect { widget: status, contains: "Exported 13 visible record(s)" }),
            },
        ],
        exclusions: vec![Exclusion {
            label: "Close",
            reason: "Window lifecycle action; clean close and unsaved-edit confirmation are tested on Mock, not captured as an empty window.",
        }],
        twins: Vec::new(),
    }
}

/// Returns the widget IDs for the top import and navigation controls (B-1357).
#[allow(dead_code)]
pub fn top_import_nav_controls(app: &CsvEditorApp) -> [native_gui::WidgetId; 4] {
    let ids = ids(app);
    [ids.open, ids.confirm_import, ids.previous, ids.next]
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::app::App;
    use native_gui::backend::mock::MockBackend;
    use native_gui::Ui;

    #[test]
    fn open_preview_step_keeps_top_import_navigation_controls_laid_out_and_visible_b_1357() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).expect("build workbench");

        // Replay open-preview step
        let tour = tour();
        let step = tour.step("open-preview").expect("open-preview step");
        let inputs = (step.script)(&app);
        crate::showcase::replay_inputs(&mut app, &mut ui, inputs, |app, ui, event| {
            app.update(ui, event).map(|_| ())
        })
        .expect("replay inputs");
        ui.compute_layout_if_dirty();

        let [open_id, confirm_id, prev_id, next_id] = top_import_nav_controls(&app);

        // Ensure top import/navigation controls remain properly laid out and visible
        for (name, id) in [
            ("open", open_id),
            ("confirm_import", confirm_id),
            ("previous", prev_id),
            ("next", next_id),
        ] {
            assert!(
                ui.is_visible(id),
                "top control '{name}' must remain visible during open-preview"
            );
            let spec = ui
                .widget(id)
                .unwrap_or_else(|| panic!("widget '{name}' must exist"));
            let (w, h) = spec
                .size
                .unwrap_or_else(|| panic!("widget '{name}' must have size"));
            assert!(
                w >= 100 && h >= 24,
                "top control '{name}' size ({w}, {h}) must remain properly laid out during open-preview"
            );
        }
    }

    #[test]
    fn next_page_retains_column_headers_and_accurate_footer_b_1366() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).expect("build workbench");

        let tour = tour();
        // Replay through confirm-import
        let confirm_step = tour.step("confirm-import").expect("confirm-import step");
        let inputs = (confirm_step.script)(&app);
        crate::showcase::replay_inputs(&mut app, &mut ui, inputs, |app, ui, event| {
            app.update(ui, event).map(|_| ())
        })
        .expect("replay confirm-import inputs");
        ui.compute_layout_if_dirty();

        let ids = ids(&app);
        let confirm_status = ui
            .widget(ids.status)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        assert!(
            confirm_status.contains("Indexed"),
            "confirm-import must report indexed records in footer: {confirm_status}"
        );
        assert!(
            !confirm_status.contains("provisional"),
            "confirm-import footer must not report provisional totals: {confirm_status}"
        );

        // Grid on confirm-import (page 1) must have header in row 0 and D-2401 in row 1
        let grid_widget = ui.widget(ids.grid).expect("grid widget");
        assert_eq!(
            grid_widget
                .data_grid_rows
                .first()
                .and_then(|r| r.first())
                .map(String::as_str),
            Some("deal_id"),
            "page 1 row 0 must be column header deal_id"
        );
        assert_eq!(
            grid_widget
                .data_grid_rows
                .get(1)
                .and_then(|r| r.first())
                .map(String::as_str),
            Some("D-2401"),
            "page 1 row 1 must be first data record D-2401"
        );

        // Replay next-page step
        let next_step = tour.step("next-page").expect("next-page step");
        let next_inputs = (next_step.script)(&app);
        crate::showcase::replay_inputs(&mut app, &mut ui, next_inputs, |app, ui, event| {
            app.update(ui, event).map(|_| ())
        })
        .expect("replay next-page inputs");
        ui.compute_layout_if_dirty();

        let next_status = ui
            .widget(ids.status)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        assert!(
            next_status.contains("Indexed 32 records"),
            "next-page must accurately report 32 indexed records: {next_status}"
        );
        assert!(
            !next_status.contains("provisional"),
            "next-page footer must not report provisional totals after indexing: {next_status}"
        );

        // Grid on next-page (page 2+) MUST retain column header in row 0 and D-2416 in row 1
        let grid_widget = ui.widget(ids.grid).expect("grid widget");
        assert_eq!(
            grid_widget
                .data_grid_rows
                .first()
                .and_then(|r| r.first())
                .map(String::as_str),
            Some("deal_id"),
            "next-page row 0 must retain column header deal_id (B-1366)"
        );
        assert_eq!(
            grid_widget
                .data_grid_rows
                .first()
                .and_then(|r| r.get(1))
                .map(String::as_str),
            Some("company"),
            "next-page row 0 column 1 must retain company header (B-1366)"
        );
        assert_eq!(
            grid_widget
                .data_grid_rows
                .get(1)
                .and_then(|r| r.first())
                .map(String::as_str),
            Some("D-2416"),
            "next-page row 1 must be record D-2416 below column headers (B-1366)"
        );
        assert_eq!(
            grid_widget
                .data_grid_rows
                .get(1)
                .and_then(|r| r.get(1))
                .map(String::as_str),
            Some("Cyberdyne Systems"),
            "next-page row 1 column 1 must be Cyberdyne Systems below column headers (B-1366)"
        );
    }
}
