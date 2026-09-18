//! Spreadsheet-style editable table built on the DataGrid inline editors
//! (`GridCellEditor`/`GridCellAttr`, GRID-001). The sheet model and the edit
//! rules live in `common/spreadsheet_core.rs`; this shell only wires events.

#[path = "common/spreadsheet_core.rs"]
mod spreadsheet_core;

use native_gui_rs::app::{self, App, AppFlow};
use native_gui_rs::{Backend, GuiError, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};
use spreadsheet_core::{Sheet, COL_ITEM, COL_PRICE, COL_QTY, COL_TAXABLE, COL_TOTAL};

#[derive(Clone, Copy)]
struct Ids {
    grid: WidgetId,
    status: WidgetId,
}

struct SpreadsheetApp {
    sheet: Sheet,
    ids: Option<Ids>,
    /// Set when the backend cannot apply per-column widths (typed
    /// `data_grid_metrics` capability); shown in the status line so the
    /// degradation is visible instead of looking like a bug.
    metrics_note: Option<String>,
}

impl SpreadsheetApp {
    fn new() -> Self {
        Self {
            sheet: Sheet::sample(),
            ids: None,
            metrics_note: None,
        }
    }

    fn status_text(&self) -> String {
        match &self.metrics_note {
            Some(note) => format!("{} · {note}", self.sheet.message()),
            None => self.sheet.message().to_string(),
        }
    }
}

impl<B: Backend> App<B> for SpreadsheetApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Spreadsheet"))?;
        ui.set_size(window, 720, 420)?;

        let grid = ui.create(WidgetKind::DataGrid, None)?;
        ui.attach(window, grid)?;
        ui.set_position(grid, 16, 16)?;
        ui.set_size(grid, 688, 330)?;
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

        let status_text = self.status_text();
        let status = ui.create(WidgetKind::Label, Some(status_text.as_str()))?;
        ui.attach(window, status)?;
        ui.set_position(status, 16, 362)?;
        ui.set_size(status, 688, 24)?;

        self.ids = Some(Ids { grid, status });
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        let handled = match event {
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
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run("Spreadsheet", SpreadsheetApp::new())
}
