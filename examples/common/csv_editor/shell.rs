//! Native-facing CSV editor shell over the bounded document and interaction cores.

use std::path::Path;

use native_gui_rs::app::{App, AppFlow};
use native_gui_rs::declarative::{
    Button as DeclarativeButton, Container, DeclarativeUi, FileChooserDialog, Label, Node,
    TextInput, Window,
};
use native_gui_rs::widgets::{DataGridModel, GridCellEditor};
use native_gui_rs::{
    Backend, FileChooserMode, GuiError, GuiResult, Ui, UiEvent, WidgetId, WidgetKind,
};

use super::document::{CellEdit, CsvEditorDocument};
use super::interaction::{
    copy_selection, editor_command, paste_selection, EditorCommand, GridPosition, GridSelection,
    NavigationKey,
};
use super::parser::{
    CsvRecord, CsvSource, Dialect, ImportChoice, ImportProposal, IndexStatus, ParserLimits,
};
use super::storage::{CancellationToken, RecordId, ScratchSpace, StorageConfig};

const PAGE_ROWS: usize = 16;
const MAX_COLUMNS: usize = 4096;

#[derive(Clone, Copy)]
struct WidgetIds {
    window: WidgetId,
    open: WidgetId,
    confirm_import: WidgetId,
    previous: WidgetId,
    next: WidgetId,
    grid: WidgetId,
    inspector: WidgetId,
    apply: WidgetId,
    undo: WidgetId,
    redo: WidgetId,
    copy: WidgetId,
    paste: WidgetId,
    status: WidgetId,
}

#[derive(Clone, Default)]
struct CsvGridModel {
    rows: Vec<Vec<String>>,
    has_header: bool,
}

impl DataGridModel for CsvGridModel {
    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn col_count(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }

    fn value_at(&self, row: usize, column: usize) -> String {
        self.rows
            .get(row)
            .and_then(|cells| cells.get(column))
            .cloned()
            .unwrap_or_default()
    }

    fn get_editor(&self, row: usize, _column: usize) -> Option<GridCellEditor> {
        if self.has_header && row == 0 {
            None
        } else if self.rows.get(row).is_some() {
            Some(GridCellEditor::Text)
        } else {
            None
        }
    }
}

pub struct CsvEditorApp {
    ids: Option<WidgetIds>,
    scratch: Option<ScratchSpace>,
    pending_source: Option<CsvSource>,
    proposal: Option<ImportProposal>,
    document: Option<CsvEditorDocument>,
    page_start: u64,
    visible: Vec<CsvRecord>,
    selection: Option<GridSelection>,
    status: String,
    clipboard: String,
    metrics_note: Option<String>,
    close_confirmation: Option<u64>,
}

impl Default for CsvEditorApp {
    fn default() -> Self {
        Self {
            ids: None,
            scratch: None,
            pending_source: None,
            proposal: None,
            document: None,
            page_start: 0,
            visible: Vec::new(),
            selection: None,
            status: "Open a UTF-8 CSV file to inspect its import preview".to_owned(),
            clipboard: String::new(),
            metrics_note: None,
            close_confirmation: None,
        }
    }
}

impl CsvEditorApp {
    pub fn new() -> Self {
        Self::default()
    }

    fn status_text(&self) -> String {
        let dirty = self
            .document
            .as_ref()
            .is_some_and(CsvEditorDocument::is_dirty);
        let prefix = if dirty { "Modified · " } else { "" };
        match &self.metrics_note {
            Some(note) => format!("{prefix}{} · {note}", self.status),
            None => format!("{prefix}{}", self.status),
        }
    }

    fn set_status<B: Backend>(&mut self, ui: &mut Ui<B>, text: impl Into<String>) -> GuiResult<()> {
        self.status = text.into();
        if let Some(ids) = self.ids {
            let text = self.status_text();
            ui.set_text(ids.status, &text)?;
        }
        Ok(())
    }

    fn open_source(&mut self, path: &Path) -> Result<(), String> {
        let config = StorageConfig::new(
            64 * 1024,
            4 * 1024 * 1024,
            16 * 1024 * 1024,
            4 * 1024 * 1024 * 1024,
        )
        .map_err(|error| error.to_string())?;
        let limits = ParserLimits {
            max_field_bytes: 1024 * 1024,
            max_record_bytes: 4 * 1024 * 1024,
            max_columns: MAX_COLUMNS,
            sniff_bytes: 256 * 1024,
            sniff_records: 128,
            preview_records: PAGE_ROWS,
            preview_bytes: 2 * 1024 * 1024,
        };
        let cancellation = CancellationToken::new();
        let mut source = CsvSource::open(path, config, limits, &cancellation)
            .map_err(|error| error.to_string())?;
        let proposal = source
            .propose(Dialect::default(), &cancellation)
            .map_err(|error| error.to_string())?;
        self.document = None;
        self.page_start = 0;
        self.visible = proposal.preview.records.clone();
        self.selection = self.visible.first().and_then(|record| {
            (!record.fields.is_empty()).then(|| {
                GridSelection::single(GridPosition {
                    record_id: record.id,
                    column: 0,
                })
            })
        });
        self.pending_source = Some(source);
        self.proposal = Some(proposal);
        Ok(())
    }

    fn confirm_import(&mut self) -> Result<(), String> {
        let proposal = self
            .proposal
            .as_ref()
            .cloned()
            .ok_or_else(|| "There is no import proposal to confirm".to_owned())?;
        let import = proposal
            .confirm(ImportChoice {
                delimiter: Some(proposal.dialect.delimiter),
                header: Some(proposal.header),
            })
            .map_err(|error| error.to_string())?;
        let scratch = ScratchSpace::create(&std::env::temp_dir(), 4 * 1024 * 1024 * 1024)
            .map_err(|error| error.to_string())?;
        let source = self
            .pending_source
            .take()
            .ok_or_else(|| "The selected source is no longer available".to_owned())?;
        let parsed = source
            .into_document(import, &scratch)
            .map_err(|error| error.to_string())?;
        self.document = Some(CsvEditorDocument::new(parsed));
        self.scratch = Some(scratch);
        self.proposal = None;
        self.visible.clear();
        self.page_start = 0;
        self.selection = None;
        Ok(())
    }

    fn refresh_page(&mut self) -> Result<(), String> {
        let Some(document) = self.document.as_mut() else {
            return Ok(());
        };
        let cancellation = CancellationToken::new();
        let end = document
            .indexed_records()
            .min(self.page_start.saturating_add(PAGE_ROWS as u64));
        let mut visible = Vec::new();
        visible
            .try_reserve_exact(usize::try_from(end.saturating_sub(self.page_start)).unwrap_or(0))
            .map_err(|_| "Could not reserve the visible grid page".to_owned())?;
        for id in self.page_start..end {
            visible.push(
                document
                    .record(RecordId::new(id), &cancellation)
                    .map_err(|error| error.to_string())?,
            );
        }
        self.visible = visible;
        if self.selection.is_none() {
            self.selection = self.visible.first().and_then(|record| {
                (!record.fields.is_empty()).then(|| {
                    GridSelection::single(GridPosition {
                        record_id: record.id,
                        column: 0,
                    })
                })
            });
        }
        Ok(())
    }

    fn refresh_widgets<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        let has_header = self
            .document
            .as_ref()
            .is_some_and(|document| document.header_mode() == super::parser::HeaderMode::Present);
        let width = self
            .document
            .as_ref()
            .map_or_else(
                || self.visible.iter().map(CsvRecord::width).max().unwrap_or(0),
                |document| document.width_stats().max,
            )
            .min(MAX_COLUMNS);
        let rows: Vec<Vec<String>> = self
            .visible
            .iter()
            .map(|record| {
                (0..width)
                    .map(|column| record.cell(column).unwrap_or("").to_owned())
                    .collect()
            })
            .collect();
        ui.set_data_grid_rows(ids.grid, &rows)?;
        ui.set_data_grid_model(ids.grid, Box::new(CsvGridModel { rows, has_header }))?;
        if let Some(selection) = self.selection {
            let (first_row, last_row, first_column, last_column) = selection.bounds();
            let page_last = self.page_start.saturating_add(self.visible.len() as u64);
            let visible_first = first_row.max(self.page_start);
            let visible_last = last_row.min(page_last.saturating_sub(1));
            let visible_rows = visible_last.saturating_sub(visible_first) + 1;
            let visible_columns = last_column.saturating_sub(first_column) + 1;
            let selected_cells = visible_rows.saturating_mul(visible_columns as u64);
            let selected: Vec<(usize, usize)> = if selected_cells == 0
                || selected_cells > super::interaction::MAX_CLIPBOARD_CELLS as u64
            {
                vec![(
                    selection
                        .focus
                        .record_id
                        .get()
                        .saturating_sub(self.page_start) as usize,
                    selection.focus.column,
                )]
            } else {
                let page_start = self.page_start;
                (visible_first..=visible_last)
                    .flat_map(|row| {
                        (first_column..=last_column)
                            .map(move |column| (row.saturating_sub(page_start) as usize, column))
                    })
                    .collect()
            };
            ui.set_data_grid_selection(ids.grid, &selected)?;
            let value = self
                .visible
                .iter()
                .find(|record| record.id == selection.focus.record_id)
                .and_then(|record| record.cell(selection.focus.column))
                .unwrap_or("");
            ui.set_text(ids.inspector, value)?;
        }
        let status = self.status_text();
        ui.set_text(ids.status, &status)
    }

    fn advance_index(&mut self) -> Result<(), String> {
        let Some(document) = self.document.as_mut() else {
            return Err("Confirm an import before indexing records".to_owned());
        };
        let status = document
            .source_index_step(PAGE_ROWS as u64, &CancellationToken::new())
            .map_err(|error| error.to_string())?;
        self.status = match status {
            IndexStatus::Provisional {
                indexed,
                scanned_bytes,
            } => format!(
                "Indexed {indexed} records · {scanned_bytes} source bytes · totals provisional"
            ),
            IndexStatus::Complete { total } => format!("Indexed {total} records · ready"),
            IndexStatus::Failed {
                indexed, reason, ..
            } => format!("Import incomplete after {indexed} records: {reason}"),
        };
        self.refresh_page()?;
        Ok(())
    }

    fn navigate_page(&mut self, next: bool) -> Result<(), String> {
        let Some(document) = self.document.as_ref() else {
            return Err("Confirm an import before paging".to_owned());
        };
        if next {
            let target = self.page_start.saturating_add(PAGE_ROWS as u64);
            if target >= document.indexed_records() {
                self.advance_index()?;
            }
            let indexed = self
                .document
                .as_ref()
                .map_or(0, CsvEditorDocument::indexed_records);
            if target < indexed {
                self.page_start = target;
                self.selection = None;
            } else if self
                .document
                .as_ref()
                .is_some_and(CsvEditorDocument::is_complete)
            {
                self.status = "End of document".to_owned();
            }
        } else if self.page_start > 0 {
            self.page_start = self.page_start.saturating_sub(PAGE_ROWS as u64);
            self.selection = None;
        }
        self.refresh_page()
    }

    fn apply_inspector<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        let ids = self
            .ids
            .ok_or_else(|| "Editor widgets are not ready".to_owned())?;
        let selection = self
            .selection
            .ok_or_else(|| "Select a cell before editing".to_owned())?;
        let value = ui
            .widget(ids.inspector)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default();
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before editing".to_owned())?;
        document
            .apply_transaction(
                &[CellEdit::new(
                    selection.focus.record_id,
                    selection.focus.column,
                    value,
                )],
                &CancellationToken::new(),
            )
            .map_err(|error| error.to_string())?;
        self.status = format!(
            "Updated record {}, column {}",
            selection.focus.record_id.get() + 1,
            selection.focus.column + 1
        );
        self.refresh_page().map_err(|error| error.to_string())?;
        self.refresh_widgets(ui).map_err(|error| error.to_string())
    }

    fn copy<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        let ids = self
            .ids
            .ok_or_else(|| "Editor widgets are not ready".to_owned())?;
        let selection = self
            .selection
            .ok_or_else(|| "Select cells before copying".to_owned())?;
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before copying".to_owned())?;
        self.clipboard = copy_selection(document, selection, &CancellationToken::new())
            .map_err(|error| error.to_string())?;
        ui.set_text(ids.status, &self.clipboard)
            .map_err(|error| error.to_string())?;
        ui.copy_to_clipboard(ids.status)
            .map_err(|error| error.to_string())?;
        self.status = format!("Copied {} bytes as quoted TSV", self.clipboard.len());
        let status = self.status_text();
        ui.set_text(ids.status, &status)
            .map_err(|error| error.to_string())
    }

    fn paste<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        let ids = self
            .ids
            .ok_or_else(|| "Editor widgets are not ready".to_owned())?;
        ui.paste_from_clipboard(ids.inspector)
            .map_err(|error| error.to_string())?;
        let clipboard = ui
            .widget(ids.inspector)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default();
        let start = self
            .selection
            .ok_or_else(|| "Select a start cell before pasting".to_owned())?
            .focus;
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before pasting".to_owned())?;
        let count = paste_selection(document, start, &clipboard, &CancellationToken::new())
            .map_err(|error| error.to_string())?;
        self.status = format!("Pasted {count} cells as one edit transaction");
        self.refresh_page()?;
        self.refresh_widgets(ui).map_err(|error| error.to_string())
    }

    fn run_command<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        command: EditorCommand,
    ) -> Result<(), String> {
        match command {
            EditorCommand::Undo => {
                let document = self
                    .document
                    .as_mut()
                    .ok_or_else(|| "No document is open".to_owned())?;
                self.status = match document.undo().map_err(|error| error.to_string())? {
                    Some(cells) => format!("Undid {cells} cell changes"),
                    None => "Nothing to undo".to_owned(),
                };
                self.refresh_page()?;
                self.refresh_widgets(ui).map_err(|error| error.to_string())
            }
            EditorCommand::Redo => {
                let document = self
                    .document
                    .as_mut()
                    .ok_or_else(|| "No document is open".to_owned())?;
                self.status = match document.redo().map_err(|error| error.to_string())? {
                    Some(cells) => format!("Redid {cells} cell changes"),
                    None => "Nothing to redo".to_owned(),
                };
                self.refresh_page()?;
                self.refresh_widgets(ui).map_err(|error| error.to_string())
            }
            EditorCommand::Copy => self.copy(ui),
            EditorCommand::Paste => self.paste(ui),
            EditorCommand::SelectAll => {
                let Some(document) = self.document.as_ref() else {
                    return Err("No document is open".to_owned());
                };
                let rows = document.indexed_records();
                let columns = document.width_stats().max;
                if rows == 0 || columns == 0 {
                    return Err("The document has no cells to select".to_owned());
                }
                let has_header = document.header_mode() == super::parser::HeaderMode::Present;
                let first_row = u64::from(has_header);
                if first_row >= rows {
                    return Err("The document has no editable data rows".to_owned());
                }
                self.selection = Some(GridSelection {
                    anchor: GridPosition {
                        record_id: RecordId::new(first_row),
                        column: 0,
                    },
                    focus: GridPosition {
                        record_id: RecordId::new(rows - 1),
                        column: columns - 1,
                    },
                });
                self.status = "Selected indexed data cells".to_owned();
                self.refresh_widgets(ui).map_err(|error| error.to_string())
            }
        }
    }

    fn handle_error<B: Backend>(&mut self, ui: &mut Ui<B>, error: impl Into<String>) {
        self.status = error.into();
        if let Some(ids) = self.ids {
            let text = self.status_text();
            if let Err(error) = ui.set_text(ids.status, &text) {
                eprintln!("CSV editor status update failed: {error}");
            }
        }
    }
}

impl<B: Backend> App<B> for CsvEditorApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("CSV Workbench"))?;
        ui.set_size(window, 1040, 720)?;
        ui.set_close_guard(window, true)?;

        let open = ui.create(WidgetKind::FileChooserDialog, Some("Open CSV…"))?;
        ui.set_file_chooser_mode(open, FileChooserMode::OpenFile)?;
        let confirm_import = ui.create(WidgetKind::Button, Some("Confirm import"))?;
        let previous = ui.create(WidgetKind::Button, Some("Previous page"))?;
        let next = ui.create(WidgetKind::Button, Some("Next / index"))?;
        let grid = ui.create(WidgetKind::DataGrid, None)?;
        let inspector = ui.create(WidgetKind::TextInput, Some(""))?;
        let apply = ui.create(WidgetKind::Button, Some("Apply cell"))?;
        let undo = ui.create(WidgetKind::Button, Some("Undo"))?;
        let redo = ui.create(WidgetKind::Button, Some("Redo"))?;
        let copy = ui.create(WidgetKind::Button, Some("Copy"))?;
        let paste = ui.create(WidgetKind::Button, Some("Paste"))?;
        let status = ui.create(WidgetKind::Label, Some(&self.status_text()))?;
        let ids = WidgetIds {
            window,
            open,
            confirm_import,
            previous,
            next,
            grid,
            inspector,
            apply,
            undo,
            redo,
            copy,
            paste,
            status,
        };
        for child in [
            open,
            confirm_import,
            previous,
            next,
            grid,
            inspector,
            apply,
            undo,
            redo,
            copy,
            paste,
            status,
        ] {
            ui.attach(window, child)?;
        }
        for (widget, x, y, width, height) in [
            (open, 12, 12, 140, 34),
            (confirm_import, 162, 12, 150, 34),
            (previous, 322, 12, 125, 34),
            (next, 457, 12, 140, 34),
            (grid, 12, 56, 1016, 570),
            (inspector, 12, 640, 580, 32),
            (apply, 602, 640, 105, 32),
            (undo, 717, 640, 70, 32),
            (redo, 797, 640, 70, 32),
            (copy, 877, 640, 70, 32),
            (paste, 957, 640, 70, 32),
            (status, 12, 680, 1016, 24),
        ] {
            ui.set_position(widget, x, y)?;
            ui.set_size(widget, width, height)?;
        }
        ui.set_data_grid_model(grid, Box::new(CsvGridModel::default()))?;
        self.metrics_note = match ui.set_data_grid_col_width(grid, 0, 260) {
            Ok(()) => None,
            Err(GuiError::UnsupportedCapability(_)) => {
                Some("column widths use backend defaults".to_owned())
            }
            Err(error) => return Err(error),
        };
        self.ids = Some(ids);
        ui.show(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.open => match self.open_source(Path::new(&path)) {
                Ok(()) => {
                    if let Some(proposal) = &self.proposal {
                        let preview_rows = proposal.preview.records.len();
                        let confidence = format!("{:?}", proposal.delimiter_confidence);
                        let preview_error = proposal
                            .preview
                            .error
                            .as_ref()
                            .map(|error| format!(" · preview stopped: {}", error.message))
                            .unwrap_or_default();
                        self.set_status(
                            ui,
                            format!(
                                "Preview: {preview_rows} records · delimiter {:?} ({confidence}) · {:?} header{preview_error} · press Confirm import",
                                proposal.dialect.delimiter as char,
                                proposal.header
                            ),
                        )?;
                    }
                    self.refresh_widgets(ui)?;
                }
                Err(error) => self.handle_error(ui, error),
            },
            UiEvent::Clicked { widget_id } if widget_id == ids.confirm_import => {
                match self.confirm_import() {
                    Ok(()) => {
                        if let Err(error) = self.advance_index() {
                            self.handle_error(ui, error);
                        } else {
                            self.refresh_widgets(ui)?;
                        }
                    }
                    Err(error) => self.handle_error(ui, error),
                }
            }
            UiEvent::Clicked { widget_id }
                if widget_id == ids.next || widget_id == ids.previous =>
            {
                match self.navigate_page(widget_id == ids.next) {
                    Ok(()) => self.refresh_widgets(ui)?,
                    Err(error) => self.handle_error(ui, error),
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.apply => {
                if let Err(error) = self.apply_inspector(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.undo => {
                if let Err(error) = self.run_command(ui, EditorCommand::Undo) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.redo => {
                if let Err(error) = self.run_command(ui, EditorCommand::Redo) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.copy => {
                if let Err(error) = self.copy(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.paste => {
                if let Err(error) = self.paste(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::GridCellClicked {
                widget_id,
                row,
                col,
            } if widget_id == ids.grid => {
                if let Some(record) = self.visible.get(row) {
                    self.selection = Some(GridSelection::single(GridPosition {
                        record_id: record.id,
                        column: col,
                    }));
                    self.status = format!(
                        "Record {}, column {} selected",
                        record.id.get() + 1,
                        col + 1
                    );
                    self.refresh_widgets(ui)?;
                }
            }
            UiEvent::GridSelectionChanged {
                widget_id,
                selected_ranges,
            } if widget_id == ids.grid => {
                if let (Some((first_row, first_col)), Some((last_row, last_col))) =
                    (selected_ranges.first(), selected_ranges.last())
                {
                    if let (Some(first), Some(last)) =
                        (self.visible.get(*first_row), self.visible.get(*last_row))
                    {
                        self.selection = Some(GridSelection {
                            anchor: GridPosition {
                                record_id: first.id,
                                column: *first_col,
                            },
                            focus: GridPosition {
                                record_id: last.id,
                                column: *last_col,
                            },
                        });
                        self.refresh_widgets(ui)?;
                    }
                }
            }
            UiEvent::GridCellEditingFinished {
                widget_id,
                row,
                col,
                new_value,
            } if widget_id == ids.grid => {
                if let Some(record) = self.visible.get(row) {
                    if self.document.as_mut().is_some_and(|document| {
                        document
                            .apply_transaction(
                                &[CellEdit::new(record.id, col, new_value)],
                                &CancellationToken::new(),
                            )
                            .is_ok()
                    }) {
                        self.status = "Cell edit committed".to_owned();
                        self.refresh_page()
                            .map_err(|error| GuiError::Backend(error))?;
                        self.refresh_widgets(ui)?;
                    } else {
                        self.handle_error(ui, "Cell edit was rejected; no change was applied");
                    }
                }
            }
            UiEvent::KeyDown {
                widget_id,
                key,
                ctrl,
                shift,
                ..
            } if widget_id == ids.grid => {
                if let Some(command) = editor_command(&key, ctrl, shift) {
                    if let Err(error) = self.run_command(ui, command) {
                        self.handle_error(ui, error);
                    }
                } else if let (Some(mut selection), Some(document)) =
                    (self.selection, self.document.as_ref())
                {
                    let navigation = match key.as_str() {
                        "Up" => Some(NavigationKey::Up),
                        "Down" => Some(NavigationKey::Down),
                        "Left" => Some(NavigationKey::Left),
                        "Right" => Some(NavigationKey::Right),
                        "Home" => Some(NavigationKey::Home),
                        "End" => Some(NavigationKey::End),
                        "PageUp" => Some(NavigationKey::PageUp),
                        "PageDown" => Some(NavigationKey::PageDown),
                        _ => None,
                    };
                    if let Some(navigation) = navigation {
                        selection.move_focus(
                            navigation,
                            document.indexed_records(),
                            document.width_stats().max,
                            shift,
                        );
                        self.selection = Some(selection);
                        self.status = "Cell selection moved".to_owned();
                        self.refresh_widgets(ui)?;
                    }
                }
            }
            UiEvent::CloseRequested { widget_id } if widget_id == ids.window => {
                if self
                    .document
                    .as_ref()
                    .is_some_and(CsvEditorDocument::is_dirty)
                {
                    let token = ui.show_confirm_dialog(
                        "Discard CSV edits?",
                        "The current implementation does not save edits to disk. Close and discard them?",
                    )?;
                    self.close_confirmation = Some(token);
                    self.status = "Confirm whether to discard unsaved edits".to_owned();
                    self.refresh_widgets(ui)?;
                } else {
                    ui.set_close_guard(ids.window, false)?;
                    ui.remove(ids.window)?;
                    return Ok(AppFlow::Exit);
                }
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.close_confirmation == Some(token) =>
            {
                self.close_confirmation = None;
                if confirmed {
                    ui.set_close_guard(ids.window, false)?;
                    ui.remove(ids.window)?;
                    return Ok(AppFlow::Exit);
                }
                self.status = "Close cancelled; document remains open".to_owned();
                self.refresh_widgets(ui)?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}
