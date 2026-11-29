//! Spreadsheet-style editable table built on the DataGrid inline editors
//! (`GridCellEditor`/`GridCellAttr`, GRID-001). The sheet model and the edit
//! rules live in `common/spreadsheet_core.rs`; this shell only wires events.

#[path = "spreadsheet_core.rs"]
pub mod spreadsheet_core;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiError, GuiResult, IconRole, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};
use spreadsheet_core::{Sheet, COL_ITEM, COL_PRICE, COL_QTY, COL_TAXABLE, COL_TOTAL};

#[derive(Clone, Copy)]
pub struct SpreadsheetMenuIds {
    pub mi_exit: MenuItemId,
    pub mi_copy: MenuItemId,
    pub mi_about: MenuItemId,
}

#[derive(Clone, Copy)]
struct Ids {
    open: WidgetId,
    save: WidgetId,
    grid: WidgetId,
    status: WidgetId,
    selection_status: WidgetId,
    copy: WidgetId,
    menu: SpreadsheetMenuIds,
}

pub struct SpreadsheetApp {
    sheet: Sheet,
    ids: Option<Ids>,
    /// Set when the backend cannot apply per-column widths (typed
    /// `data_grid_metrics` capability); shown in the status line so the
    /// degradation is visible instead of looking like a bug.
    metrics_note: Option<String>,
    cell_selection: bool,
    saved_items: Vec<spreadsheet_core::LineItem>,
}

impl SpreadsheetApp {
    pub fn new() -> Self {
        Self {
            sheet: Sheet::sample(),
            ids: None,
            metrics_note: None,
            cell_selection: true,
            saved_items: Sheet::sample().items().to_vec(),
        }
    }

    pub fn menu_ids(&self) -> Option<SpreadsheetMenuIds> {
        self.ids.map(|ids| ids.menu)
    }

    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }

    pub fn status_text(&self) -> String {
        match &self.metrics_note {
            Some(note) => format!("{} · {note}", self.sheet.message()),
            None => self.sheet.message().to_string(),
        }
    }

    pub fn grid_widget_id(&self) -> Option<WidgetId> {
        self.ids.map(|ids| ids.grid)
    }

    pub fn open_widget_id(&self) -> Option<WidgetId> {
        self.ids.map(|ids| ids.open)
    }

    fn copy<B: Backend>(&mut self, ui: &mut Ui<B>) {
        let result = match self.sheet.selected_tsv() {
            Some(text) => ui
                .backend_mut()
                .set_clipboard_text(&text)
                .map_err(|e| e.to_string()),
            None => Err("select cells before copying".to_owned()),
        };
        self.sheet.copy_result(result);
    }
}

impl<B: Backend> App<B> for SpreadsheetApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Spreadsheet"))?;
        ui.set_size(window, 720, 420)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 16)?;
        ui.set_container_gap(root, 10)?;
        ui.attach(window, root)?;

        let toolbar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(toolbar, ContainerDirection::Horizontal)?;
        ui.set_container_gap(toolbar, 12)?;
        ui.attach(root, toolbar)?;

        let open = ui.create(WidgetKind::FileChooserDialog, Some("Open CSV"))?;
        ui.set_file_chooser_mode(open, native_gui::FileChooserMode::OpenFile)?;
        ui.attach(toolbar, open)?;
        ui.set_size(open, 120, 30)?;
        ui.set_min_size(open, 120, 30)?;
        ui.set_icon(open, Some(IconRole::Open))?;
        let save = ui.create(WidgetKind::FileChooserDialog, Some("Save CSV"))?;
        ui.set_file_chooser_mode(save, native_gui::FileChooserMode::SaveFile)?;
        ui.attach(toolbar, save)?;
        ui.set_size(save, 120, 30)?;
        ui.set_min_size(save, 120, 30)?;
        ui.set_icon(save, Some(IconRole::Save))?;
        let copy = ui.create(WidgetKind::Button, Some("Copy cells"))?;
        ui.attach(toolbar, copy)?;
        ui.set_size(copy, 120, 30)?;
        ui.set_min_size(copy, 120, 30)?;
        ui.set_icon(copy, Some(IconRole::Copy))?;
        let hint = ui.create(
            WidgetKind::Label,
            Some("Drag or Shift-click to select; Ctrl+C copies"),
        )?;
        ui.attach(toolbar, hint)?;
        ui.set_min_size(hint, 0, 30)?;
        ui.set_flex_grow(hint, 1.0)?;

        let grid = ui.create(WidgetKind::DataGrid, None)?;
        ui.set_accessible_name(grid, "Spreadsheet")?;
        ui.attach(root, grid)?;
        ui.set_min_size(grid, 688, 240)?;
        ui.set_flex_grow(grid, 1.0)?;
        // The backend owns the rendering copy so the inline editors and the
        // `GridCellAttr` formatting apply; the app keeps its own copy for the
        // derived totals and the status line (see spreadsheet_core).
        ui.set_data_grid_model(grid, Box::new(self.sheet.clone()))?;
        for (col, width) in [
            (COL_ITEM, 240),
            (COL_QTY, 70),
            (COL_PRICE, 100),
            (COL_TAXABLE, 90),
            (COL_TOTAL, 110),
        ] {
            match ui.set_data_grid_col_width(grid, col, width) {
                Ok(()) => {}
                // Uniform metrics are an honest degrade, not a failure: keep
                // the grid usable and say so in the status line (B-437).
                Err(GuiError::UnsupportedCapability(_)) => {
                    self.metrics_note =
                        Some("column widths not applied (uniform metrics on this backend)".into());
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        match ui.set_data_grid_selection(grid, &[]) {
            Ok(()) => {}
            Err(GuiError::UnsupportedCapability(_)) => {
                self.cell_selection = false;
                ui.set_text(
                    hint,
                    "This backend selects whole rows; use Copy cells to copy selected rows",
                )?;
                let note = "cell selection unavailable; selecting whole rows";
                self.metrics_note = Some(match self.metrics_note.take() {
                    Some(metrics) => format!("{metrics}; {note}"),
                    None => note.to_owned(),
                });
            }
            Err(error) => return Err(error),
        }

        let status_text = self.status_text();
        let selection_status =
            ui.create(WidgetKind::Label, Some(&self.sheet.selection_status()))?;
        ui.attach(root, selection_status)?;
        ui.set_min_size(selection_status, 0, 24)?;
        let status = ui.create(WidgetKind::Label, Some(status_text.as_str()))?;
        ui.attach(root, status)?;
        ui.set_min_size(status, 0, 24)?;
        ui.set_layout_root(window)?;

        let menu_bar = ui.create_menu()?;
        let file = ui.add_submenu(menu_bar, "File")?;
        let mi_exit = ui.add_menu_item_with_shortcut(file, "Exit", Some("Ctrl+Q"))?;
        let edit = ui.add_submenu(menu_bar, "Edit")?;
        let mi_copy = ui.add_menu_item_with_shortcut(edit, "Copy Cells", Some("Ctrl+C"))?;
        let help = ui.add_submenu(menu_bar, "Help")?;
        let mi_about = ui.add_menu_item(help, "About Spreadsheet")?;
        ui.attach_menu_to_window(window, menu_bar)?;
        // B-878 / B-1303: re-apply size after attaching menu so the client area
        // is not reduced by the menu bar height on Win32.
        ui.set_size(window, 720, 420)?;

        let menu = SpreadsheetMenuIds {
            mi_exit,
            mi_copy,
            mi_about,
        };

        self.ids = Some(Ids {
            open,
            save,
            grid,
            status,
            selection_status,
            copy,
            menu,
        });
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        let handled = match event {
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.open => {
                if self.sheet.items() != self.saved_items {
                    self.metrics_note =
                        Some("Save CSV before opening another sheet; edits retained".into());
                } else {
                    match std::fs::read(path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| Sheet::from_csv(&b))
                    {
                        Ok(sheet) => {
                            self.sheet = sheet;
                            self.saved_items = self.sheet.items().to_vec();
                            ui.set_data_grid_model(ids.grid, Box::new(self.sheet.clone()))?;
                            let _ = ui.set_data_grid_selection(ids.grid, &[]);
                            if !self.cell_selection {
                                let _ = ui.set_selected_indices(ids.grid, &[]);
                            }
                            self.metrics_note = None;
                        }
                        Err(e) => self.metrics_note = Some(e),
                    }
                }
                true
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.save => {
                let result = self.sheet.to_csv().and_then(|b| {
                    let path = std::path::Path::new(&path);
                    let tmp = path.with_extension("csv.tmp");
                    std::fs::write(&tmp, b)
                        .and_then(|()| std::fs::rename(tmp, path))
                        .map_err(|e| e.to_string())
                });
                match result {
                    Ok(()) => {
                        self.saved_items = self.sheet.items().to_vec();
                        self.metrics_note = Some("Saved CSV".into());
                    }
                    Err(e) => self.metrics_note = Some(e),
                }
                true
            }

            UiEvent::SelectionChanged {
                widget_id, index, ..
            } if widget_id == ids.grid && !self.cell_selection => {
                let cells = index
                    .into_iter()
                    .flat_map(|row| (0..spreadsheet_core::COL_COUNT).map(move |col| (row, col)))
                    .collect::<Vec<_>>();
                self.sheet.select_range(&cells);
                true
            }
            UiEvent::MultiSelectionChanged { widget_id, indices }
                if widget_id == ids.grid && !self.cell_selection =>
            {
                let cells = indices
                    .into_iter()
                    .flat_map(|row| (0..spreadsheet_core::COL_COUNT).map(move |col| (row, col)))
                    .collect::<Vec<_>>();
                self.sheet.select_range(&cells);
                true
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.copy => {
                self.copy(ui);
                true
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == ids.menu.mi_copy {
                    self.copy(ui);
                    true
                } else if item_id == ids.menu.mi_exit {
                    return Ok(AppFlow::Exit);
                } else if item_id == ids.menu.mi_about {
                    self.metrics_note = Some("Native GUI Spreadsheet 1.0".to_owned());
                    true
                } else {
                    false
                }
            }
            UiEvent::KeyDown {
                widget_id,
                key,
                ctrl: true,
                alt: false,
                ..
            } if widget_id == ids.grid && key.eq_ignore_ascii_case("c") => {
                self.copy(ui);
                true
            }
            UiEvent::GridCellEditingStarted {
                widget_id,
                row,
                col,
            } if widget_id == ids.grid => {
                self.sheet.editing_hint(row, col);
                true
            }
            UiEvent::GridCellEditingFinished {
                widget_id,
                row,
                col,
                new_value,
            } if widget_id == ids.grid => {
                self.sheet.apply_edit(row, col, &new_value);
                true
            }
            UiEvent::GridCellClicked {
                widget_id,
                row,
                col,
            } if widget_id == ids.grid => {
                self.sheet.select_cell(row, col);
                true
            }
            UiEvent::GridSelectionChanged {
                widget_id,
                selected_ranges,
            } if widget_id == ids.grid => {
                self.sheet.select_range(&selected_ranges);
                true
            }
            UiEvent::Activated {
                widget_id,
                index: Some(row),
            } if widget_id == ids.grid => {
                self.sheet.activate_row(row);
                true
            }
            _ => false,
        };
        if handled {
            let text = self.status_text();
            ui.set_text(ids.status, &text)?;
            ui.set_text(ids.selection_status, &self.sheet.selection_status())?;
        }
        Ok(AppFlow::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::MenuId;

    #[test]
    fn row_only_backend_fallback_counts_and_copies_complete_rows() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SpreadsheetApp::new();
        app.build(&mut ui).unwrap();
        app.cell_selection = false;
        let ids = app.ids.unwrap();
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.grid,
                selected: None,
                index: Some(1),
            },
        )
        .unwrap();
        assert_eq!(
            app.sheet.selection_status(),
            "A2:E2 selected — 5 cells selected"
        );
        app.update(
            &mut ui,
            UiEvent::MultiSelectionChanged {
                widget_id: ids.grid,
                indices: vec![2, 1, 2],
            },
        )
        .unwrap();
        assert_eq!(
            app.sheet.selection_status(),
            "A2:E3 selected — 10 cells selected"
        );
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.copy,
            },
        )
        .unwrap();
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap(),
            app.sheet.selected_tsv()
        );
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.grid,
                selected: None,
                index: None,
            },
        )
        .unwrap();
        assert!(app.sheet.selection().is_empty());
    }

    #[test]
    fn menu_bar_provides_paired_commands_and_shortcuts() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SpreadsheetApp::new();
        let window = app.build(&mut ui).unwrap();
        assert!(ui.widget(window).is_some());
        let menu = app.menu_ids().expect("menu ids recorded");

        // Menu bar has File, Edit, Help submenus
        assert!(
            ui.backend().menus.len() >= 3,
            "menu bar and submenus attached"
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&menu.mi_copy)
                .map(String::as_str),
            Some("Ctrl+C")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&menu.mi_exit)
                .map(String::as_str),
            Some("Ctrl+Q")
        );

        // Selecting a cell and using menu Copy performs copy
        app.sheet.select_cell(1, 0);
        let flow = app
            .update(
                &mut ui,
                UiEvent::MenuItemSelected {
                    menu_id: MenuId(0),
                    item_id: menu.mi_copy,
                },
            )
            .unwrap();
        assert_eq!(flow, AppFlow::Continue);
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap(),
            app.sheet.selected_tsv()
        );

        // Exit menu command returns AppFlow::Exit
        let flow = app
            .update(
                &mut ui,
                UiEvent::MenuItemSelected {
                    menu_id: MenuId(0),
                    item_id: menu.mi_exit,
                },
            )
            .unwrap();
        assert_eq!(flow, AppFlow::Exit);
    }

    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    #[test]
    #[ignore = "requires an isolated X11 display and xdotool"]
    fn gtk_mouse_selection_and_clipboard() {
        use native_gui::backend::linux_gtk::GtkBackend;
        use std::process::Command;
        use std::time::{Duration, Instant};

        gtk4::init().unwrap();
        let mut ui = Ui::new(GtkBackend::new("org.native_gui.spreadsheet.selection.test"));
        let mut app = SpreadsheetApp::new();
        let window = app.build(&mut ui).unwrap();
        ui.show(window).unwrap();
        let ids = app.ids.unwrap();
        let pump = |ui: &mut Ui<GtkBackend>, app: &mut SpreadsheetApp, expected: &str| {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                while let Some(event) = ui.poll_event().unwrap() {
                    app.update(ui, event).unwrap();
                }
                if ui.widget(ids.selection_status).unwrap().text.as_deref() == Some(expected) {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "expected {expected:?}, got {:?}",
                    ui.widget(ids.selection_status).unwrap().text
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        for _ in 0..20 {
            while let Some(event) = ui.poll_event().unwrap() {
                app.update(&mut ui, event).unwrap();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let output = Command::new("xdotool")
            .args(["search", "--onlyvisible", "--name", "^Spreadsheet$"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let window_id = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_owned();
        let x = |args: &[&str]| {
            let output = Command::new("xdotool").args(args).output().unwrap();
            assert!(output.status.success(), "{output:?}");
        };
        x(&[
            "mousemove",
            "--window",
            &window_id,
            "36",
            "88",
            "click",
            "1",
        ]);
        pump(&mut ui, &mut app, "A2 selected — 1 cell selected");
        x(&[
            "keydown",
            "Shift_L",
            "mousemove",
            "--window",
            &window_id,
            "156",
            "112",
            "click",
            "1",
            "keyup",
            "Shift_L",
        ]);
        pump(&mut ui, &mut app, "A2:B3 selected — 4 cells selected");
        x(&["keydown", "Control_L", "click", "1", "keyup", "Control_L"]);
        pump(&mut ui, &mut app, "A2, B2, A3 selected — 3 cells selected");
        x(&[
            "mousemove",
            "--window",
            &window_id,
            "36",
            "88",
            "mousedown",
            "1",
        ]);
        pump(&mut ui, &mut app, "A2 selected — 1 cell selected");
        x(&[
            "mousemove",
            "--window",
            &window_id,
            "276",
            "112",
            "mouseup",
            "1",
        ]);
        pump(&mut ui, &mut app, "A2:C3 selected — 6 cells selected");
        x(&["key", "ctrl+c"]);
        let deadline = Instant::now() + Duration::from_secs(3);
        while !app.sheet.message().starts_with("Copied 6 cells") {
            while let Some(event) = ui.poll_event().unwrap() {
                app.update(&mut ui, event).unwrap();
            }
            assert!(Instant::now() < deadline, "copy shortcut not delivered");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap().as_deref(),
            Some("Standing desk\t2\t449.00\r\nMonitor arm\t4\t89.50")
        );
    }

    #[test]
    fn selection_status_and_copy_follow_the_same_app_events() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SpreadsheetApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        assert_eq!(
            ui.widget(ids.selection_status).unwrap().text.as_deref(),
            Some("No cells selected (0 cells)")
        );
        app.update(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.grid,
                row: 1,
                col: 0,
            },
        )
        .unwrap();
        assert_eq!(
            ui.widget(ids.selection_status).unwrap().text.as_deref(),
            Some("A2 selected — 1 cell selected")
        );
        app.update(
            &mut ui,
            UiEvent::GridSelectionChanged {
                widget_id: ids.grid,
                selected_ranges: vec![(2, 1), (1, 0), (1, 1), (2, 0)],
            },
        )
        .unwrap();
        assert_eq!(
            ui.widget(ids.selection_status).unwrap().text.as_deref(),
            Some("A2:B3 selected — 4 cells selected")
        );
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.copy,
            },
        )
        .unwrap();
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap().as_deref(),
            Some("Standing desk\t2\r\nMonitor arm\t4")
        );
        assert!(ui
            .widget(ids.status)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("Copied 4 cells"));
        app.update(
            &mut ui,
            UiEvent::GridCellEditingFinished {
                widget_id: ids.grid,
                row: 1,
                col: 1,
                new_value: "5".to_owned(),
            },
        )
        .unwrap();
        assert!(ui
            .widget(ids.selection_status)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("4 cells selected"));
        app.update(
            &mut ui,
            UiEvent::KeyDown {
                widget_id: ids.grid,
                key: "c".to_owned(),
                ctrl: true,
                shift: false,
                alt: false,
            },
        )
        .unwrap();
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap().as_deref(),
            Some("Standing desk\t5\r\nMonitor arm\t4")
        );
        app.update(
            &mut ui,
            UiEvent::GridSelectionChanged {
                widget_id: ids.grid,
                selected_ranges: vec![],
            },
        )
        .unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.copy,
            },
        )
        .unwrap();
        assert!(ui
            .widget(ids.status)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("Copy failed: select cells before copying"));
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap().as_deref(),
            Some("Standing desk\t5\r\nMonitor arm\t4")
        );
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    #[test]
    fn csv_picker_and_copy_buttons_carry_stock_icons() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SpreadsheetApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();

        assert_eq!(
            ui.widget(ids.open).and_then(|spec| spec.icon),
            Some(IconRole::Open),
            "Open CSV FileChooserDialog must attach IconRole::Open"
        );
        assert_eq!(
            ui.widget(ids.save).and_then(|spec| spec.icon),
            Some(IconRole::Save),
            "Save CSV FileChooserDialog must attach IconRole::Save"
        );
        assert_eq!(
            ui.widget(ids.copy).and_then(|spec| spec.icon),
            Some(IconRole::Copy),
            "Copy cells button must attach IconRole::Copy"
        );
    }

    #[test]
    fn csv_picker_events_roundtrip_and_keep_unsaved_cells() {
        let dir = std::env::temp_dir().join(format!("suite-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sheet.csv");
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SpreadsheetApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        let save = || UiEvent::SelectionChanged {
            widget_id: ids.save,
            selected: Some(path.to_string_lossy().into()),
            index: None,
        };
        let open = || UiEvent::SelectionChanged {
            widget_id: ids.open,
            selected: Some(path.to_string_lossy().into()),
            index: None,
        };
        app.update(&mut ui, save()).unwrap();
        let original = std::fs::read(&path).unwrap();
        let _ = app.sheet.apply_edit(1, COL_QTY, "7");
        let edited = app.sheet.items().to_vec();
        app.update(&mut ui, open()).unwrap();
        assert_eq!(app.sheet.items(), edited);
        assert!(app
            .metrics_note
            .as_deref()
            .unwrap()
            .contains("edits retained"));
        app.update(&mut ui, save()).unwrap();
        assert_ne!(std::fs::read(&path).unwrap(), original);
        app.update(&mut ui, open()).unwrap();
        assert_eq!(app.sheet.items(), edited);
        std::fs::write(&path, "wrong,headers\na,b\n").unwrap();
        app.update(&mut ui, open()).unwrap();
        assert_eq!(app.sheet.items(), edited);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_csv_clears_grid_selection_and_accepts_dollar_prices() {
        let dir = std::env::temp_dir().join(format!("suite-sheet-dollar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dollar_sheet.csv");
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SpreadsheetApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();

        // 1. Select cells in the grid and backend
        app.update(
            &mut ui,
            UiEvent::GridSelectionChanged {
                widget_id: ids.grid,
                selected_ranges: vec![(1, 1), (1, 2)],
            },
        )
        .unwrap();
        ui.set_data_grid_selection(ids.grid, &[(1, 1), (1, 2)])
            .unwrap();
        assert_eq!(app.sheet.selection().len(), 2);
        assert_eq!(
            ui.backend().data_grid_selection(ids.grid),
            Some(&[(1, 1), (1, 2)][..])
        );

        // 2. Write CSV with $89.50 price
        let csv_content =
            b"item,qty,price,taxable\nStanding desk,2,$449.00,true\nMonitor arm,4,$89.50,false\n";
        std::fs::write(&path, csv_content).unwrap();

        // 3. Open CSV
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(path.to_string_lossy().into()),
                index: None,
            },
        )
        .unwrap();

        // 4. Assert loaded sheet has correct items and parsed prices
        assert_eq!(app.sheet.items().len(), 2);
        assert_eq!(app.sheet.items()[0].price, 449.00);
        assert_eq!(app.sheet.items()[1].price, 89.50);

        // 5. Assert native grid selection is cleared (B-1467)
        assert_eq!(
            ui.backend().data_grid_selection(ids.grid),
            Some(&[][..]),
            "native grid selection must be empty after Open"
        );
        assert!(app.sheet.selection().is_empty());
        assert_eq!(app.sheet.selection_status(), "No cells selected (0 cells)");
        assert_eq!(app.status_text(), "Opened CSV");

        // 6. Test opening CSV with invalid price surfaces readable error without raw Rust float errors
        let bad_path = dir.join("bad_price.csv");
        std::fs::write(
            &bad_path,
            b"item,qty,price,taxable\nMonitor arm,4,\"1,5\",false\n",
        )
        .unwrap();
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(bad_path.to_string_lossy().into()),
                index: None,
            },
        )
        .unwrap();
        let status = app.status_text();
        assert!(
            status.contains("price must look like 89.50 or $1,234.50"),
            "status must explain expected format, got: {status}"
        );
        assert!(
            !status.contains("invalid float literal"),
            "status must never show raw Rust float errors, got: {status}"
        );

        std::fs::remove_dir_all(dir).unwrap();
    }
}
