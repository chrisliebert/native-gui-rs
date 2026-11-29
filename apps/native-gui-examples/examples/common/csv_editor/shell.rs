//! Native-facing CSV editor shell over the bounded document, query, and interaction cores.

use std::path::{Path, PathBuf};

use native_gui::app::{App, AppFlow};
use native_gui::declarative::{
    Button as DeclarativeButton, Container, DeclarativeUi, FileChooserDialog, Label, Node,
    TextInput, Window,
};
use native_gui::widgets::{DataGridModel, GridCellEditor};
use native_gui::{
    Backend, FileChooserMode, GuiError, GuiResult, IconRole, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};

use super::document::{ApplyResult, CellEdit, CsvEditorDocument, IndexingJob};
use super::interaction::{
    copy_selection, editor_command, paste_selection, EditorCommand, GridPosition, GridSelection,
    NavigationKey,
};
use super::parser::{CsvRecord, CsvSource, Dialect, ImportChoice, ImportProposal, ParserLimits};
use super::query::{
    export_visible, validate_headers, DiskRecordProjection, LiteralFilter, LiteralQueryJob,
    SortDirection, SortJob, ValidationJob, ValidationRule,
};
use super::storage::{CancellationToken, RecordId, ScratchSpace, StorageConfig};

const PAGE_ROWS: usize = 16;
const MAX_COLUMNS: usize = 4096;

/// A bounded sliding window / viewport for native grid rendering.
///
/// Ensures only a bounded number of rows and columns are ever materialized,
/// preventing unbounded widget creation or out-of-core memory exhaustion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridViewport {
    pub page_start: u64,
    pub page_size: usize,
    pub max_columns: usize,
}

impl GridViewport {
    pub const DEFAULT_PAGE_ROWS: usize = PAGE_ROWS;
    pub const DEFAULT_MAX_COLUMNS: usize = MAX_COLUMNS;

    pub fn new(page_size: usize, max_columns: usize) -> Self {
        Self {
            page_start: 0,
            page_size: page_size.max(1),
            max_columns: max_columns.max(1),
        }
    }

    pub fn window_range(&self, total_records: u64) -> (u64, u64) {
        let start = self.page_start.min(total_records);
        let end = total_records.min(start.saturating_add(self.page_size as u64));
        (start, end)
    }

    pub fn next_page(&mut self, total_records: u64) -> bool {
        let target = self.page_start.saturating_add(self.page_size as u64);
        if target < total_records {
            self.page_start = target;
            true
        } else {
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.page_start > 0 {
            self.page_start = self.page_start.saturating_sub(self.page_size as u64);
            true
        } else {
            false
        }
    }

    pub fn jump_to(&mut self, row: u64) {
        self.page_start = (row / self.page_size as u64) * self.page_size as u64;
    }

    pub fn reset(&mut self) {
        self.page_start = 0;
    }

    /// Materializes only the bounded visible rows and columns into grid strings,
    /// strictly avoiding unbounded memory allocation or native widget creation.
    /// Cells exceeding the readable column capacity truncate cleanly with an ellipsis (`…`).
    pub fn materialize_rows(&self, records: &[CsvRecord], num_columns: usize) -> Vec<Vec<String>> {
        let width = num_columns.min(self.max_columns);
        let count = records.len().min(self.page_size);
        let mut rows = Vec::with_capacity(count);
        for record in records.iter().take(count) {
            let mut row = Vec::with_capacity(width);
            for col in 0..width {
                let cell_val = record.cell(col).unwrap_or("");
                row.push(Self::truncate_cell_ellipsis(cell_val, col));
            }
            rows.push(row);
        }
        rows
    }

    /// Truncates a table cell cleanly with an ellipsis (`…`) if its character length
    /// exceeds the readable limit for that column.
    pub fn truncate_cell_ellipsis(val: &str, col: usize) -> String {
        let max_chars = match col {
            0 => 12, // deal_id (e.g. D-2401)
            1 => 26, // company (e.g. Globex Corporation)
            2 => 20, // contact (e.g. Diego Eriksen)
            3 => 18, // country (e.g. United States)
            4 => 16, // stage (e.g. Negotiation)
            5 => 14, // amount (e.g. 20250.00)
            6 => 14, // date (e.g. 2026-02-26)
            7 => 18, // owner (e.g. M. Okafor)
            _ => 24,
        };
        if val.chars().count() > max_chars && max_chars > 3 {
            let mut s: String = val.chars().take(max_chars - 1).collect();
            s.push('…');
            s
        } else {
            val.to_owned()
        }
    }
}

impl Default for GridViewport {
    fn default() -> Self {
        Self::new(Self::DEFAULT_PAGE_ROWS, Self::DEFAULT_MAX_COLUMNS)
    }
}

#[derive(Clone, Copy)]
pub struct WidgetIds {
    pub window: WidgetId,
    pub open: WidgetId,
    pub confirm_import: WidgetId,
    pub previous: WidgetId,
    pub next: WidgetId,
    pub filter_input: WidgetId,
    pub filter_button: WidgetId,
    pub reset_view: WidgetId,
    pub sort_button: WidgetId,
    pub validate_button: WidgetId,
    pub export_button: WidgetId,
    pub grid: WidgetId,
    pub inspector: WidgetId,
    pub apply: WidgetId,
    pub undo: WidgetId,
    pub redo: WidgetId,
    pub copy: WidgetId,
    pub paste: WidgetId,
    pub status: WidgetId,
}

/// Stock-art role for every art-capable workbench command, in on-screen order
/// (ARTPROV-UI-005).
///
/// Single source of truth shared by the shell's `set_icon` pass and the
/// headless walkthrough, which asserts the applied roles match this table.
pub fn button_icons(ids: &WidgetIds) -> [(WidgetId, IconRole); 14] {
    [
        (ids.open, IconRole::Open),
        (ids.confirm_import, IconRole::InsertTable),
        (ids.previous, IconRole::NavigateBack),
        (ids.next, IconRole::NavigateForward),
        (ids.filter_button, IconRole::Search),
        (ids.reset_view, IconRole::Refresh),
        (ids.sort_button, IconRole::ListNumbered),
        (ids.validate_button, IconRole::ListTask),
        (ids.export_button, IconRole::Save),
        (ids.apply, IconRole::Play),
        (ids.undo, IconRole::Undo),
        (ids.redo, IconRole::Redo),
        (ids.copy, IconRole::Copy),
        (ids.paste, IconRole::Paste),
    ]
}

#[derive(Clone, Default)]
pub struct CsvGridModel {
    pub rows: Vec<Vec<String>>,
    pub col_count: usize,
    pub has_header: bool,
}

impl CsvGridModel {
    pub fn new(rows: Vec<Vec<String>>, col_count: usize, has_header: bool) -> Self {
        let max_width = rows.iter().map(Vec::len).max().unwrap_or(0);
        Self {
            rows,
            col_count: col_count.max(max_width),
            has_header,
        }
    }
}

impl DataGridModel for CsvGridModel {
    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn col_count(&self) -> usize {
        self.col_count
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
    menu_actions: Vec<(MenuItemId, UiEvent)>,
    scratch: Option<ScratchSpace>,
    source_path: Option<PathBuf>,
    pending_source: Option<CsvSource>,
    proposal: Option<ImportProposal>,
    document: Option<CsvEditorDocument>,
    active_projection: Option<DiskRecordProjection>,
    sort_column: Option<usize>,
    sort_direction: SortDirection,
    viewport: GridViewport,
    visible: Vec<CsvRecord>,
    selection: Option<GridSelection>,
    status: String,
    clipboard: String,
    metrics_note: Option<String>,
    icon_note: Option<String>,
    close_confirmation: Option<u64>,
    open_confirmation: Option<(u64, PathBuf)>,
    indexing_job: Option<IndexingJob>,
}

impl Default for CsvEditorApp {
    fn default() -> Self {
        Self {
            ids: None,
            menu_actions: Vec::new(),
            scratch: None,
            source_path: None,
            pending_source: None,
            proposal: None,
            document: None,
            active_projection: None,
            sort_column: None,
            sort_direction: SortDirection::Ascending,
            viewport: GridViewport::default(),
            visible: Vec::new(),
            selection: None,
            status: "Open a UTF-8 CSV file to inspect its import preview".to_owned(),
            clipboard: String::new(),
            metrics_note: None,
            icon_note: None,
            close_confirmation: None,
            open_confirmation: None,
            indexing_job: None,
        }
    }
}

#[path = "../user_path.rs"]
#[allow(clippy::duplicate_mod)]
mod user_path;

fn display_user_path(path: &std::path::Path) -> String {
    user_path::abbreviate_user_path(path)
}

impl CsvEditorApp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn widget_ids(&self) -> Option<WidgetIds> {
        self.ids
    }

    pub fn menu_event(&self, item_id: MenuItemId) -> Option<UiEvent> {
        self.menu_actions
            .iter()
            .find(|(id, _)| *id == item_id)
            .map(|(_, event)| event.clone())
    }

    fn build_menu<B: Backend>(&mut self, ui: &mut Ui<B>, ids: WidgetIds) -> GuiResult<()> {
        self.menu_actions.clear();
        let bar = ui.create_menu()?;
        for (title, commands) in [
            (
                "&File",
                vec![
                    ("Open CSV…", Some("Ctrl+O"), ids.open),
                    ("Confirm import", None, ids.confirm_import),
                    ("Export visible…", Some("Ctrl+Shift+E"), ids.export_button),
                ],
            ),
            (
                "&Edit",
                vec![
                    ("Undo", Some("Ctrl+Z"), ids.undo),
                    ("Redo", Some("Ctrl+Y"), ids.redo),
                    ("Copy", Some("Ctrl+C"), ids.copy),
                    ("Paste", Some("Ctrl+V"), ids.paste),
                    ("Apply cell", None, ids.apply),
                ],
            ),
            (
                "&View",
                vec![
                    ("Previous page", None, ids.previous),
                    ("Next / index", None, ids.next),
                    ("Filter", None, ids.filter_button),
                    ("Reset view", None, ids.reset_view),
                    ("Sort col", None, ids.sort_button),
                    ("Validate", None, ids.validate_button),
                ],
            ),
        ] {
            let menu = ui.add_submenu(bar, title)?;
            for (label, shortcut, widget_id) in commands {
                let item = ui.add_menu_item_with_shortcut(menu, label, shortcut)?;
                self.menu_actions
                    .push((item, UiEvent::Clicked { widget_id }));
            }
            if title == "&File" {
                let item = ui.add_menu_item(menu, "Close")?;
                self.menu_actions.push((
                    item,
                    UiEvent::CloseRequested {
                        widget_id: ids.window,
                    },
                ));
            }
        }
        ui.attach_menu_to_window(ids.window, bar)
    }

    pub fn viewport(&self) -> &GridViewport {
        &self.viewport
    }

    pub fn viewport_mut(&mut self) -> &mut GridViewport {
        &mut self.viewport
    }

    pub fn page_start(&self) -> u64 {
        self.viewport.page_start
    }

    pub fn visible_records(&self) -> &[CsvRecord] {
        &self.visible
    }

    pub fn selection(&self) -> Option<GridSelection> {
        self.selection
    }

    pub fn clipboard(&self) -> &str {
        &self.clipboard
    }

    pub fn selected_cells(&self) -> Vec<(usize, usize)> {
        let Some(selection) = self.selection else {
            return Vec::new();
        };
        let (first_row, last_row, first_col, last_col) = selection.bounds();
        let mut selected = Vec::new();
        for (row_idx, record) in self.visible.iter().enumerate() {
            let rid = record.id.get();
            if rid >= first_row && rid <= last_row {
                for c in first_col..=last_col {
                    if c < record.width() {
                        selected.push((row_idx, c));
                    }
                }
            }
        }
        selected
    }

    fn status_text(&self) -> String {
        let dirty = self
            .document
            .as_ref()
            .is_some_and(CsvEditorDocument::is_dirty);
        let prefix = if dirty { "Modified · " } else { "" };
        let mut text = match &self.metrics_note {
            Some(note) => format!("{prefix}{} · {note}", self.status),
            None => format!("{prefix}{}", self.status),
        };
        if let Some(note) = &self.icon_note {
            text.push_str(" · ");
            text.push_str(note);
        }
        text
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
        self.source_path = Some(path.to_path_buf());
        self.document = None;
        self.active_projection = None;
        self.sort_column = None;
        self.viewport.reset();
        self.indexing_job = None;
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
        self.active_projection = None;
        self.sort_column = None;
        self.visible.clear();
        self.viewport.reset();
        self.indexing_job = Some(IndexingJob::new(self.viewport.page_size as u64));
        self.selection = None;
        Ok(())
    }

    fn viewport_data_stride(viewport: &GridViewport, has_header: bool) -> u64 {
        let page_size = viewport.page_size as u64;
        if has_header {
            page_size.saturating_sub(1).max(1)
        } else {
            page_size
        }
    }

    fn viewport_data_range(
        viewport: &GridViewport,
        has_header: bool,
        total_view_records: u64,
    ) -> (u64, u64) {
        if has_header {
            let data_start = viewport.page_start.max(1).min(total_view_records);
            let stride = Self::viewport_data_stride(viewport, true);
            let data_end = total_view_records.min(data_start.saturating_add(stride));
            (data_start, data_end)
        } else {
            viewport.window_range(total_view_records)
        }
    }

    fn page_data_stride(&self, has_header: bool) -> u64 {
        Self::viewport_data_stride(&self.viewport, has_header)
    }

    fn page_data_range(&self, has_header: bool, total_view_records: u64) -> (u64, u64) {
        Self::viewport_data_range(&self.viewport, has_header, total_view_records)
    }

    fn refresh_page(&mut self) -> Result<(), String> {
        let Some(document) = self.document.as_mut() else {
            return Ok(());
        };
        let cancellation = CancellationToken::new();
        let has_header = document.header_mode() == super::parser::HeaderMode::Present;
        let total_view_records = if let Some(ref proj) = self.active_projection {
            (if has_header { 1 } else { 0 }) + proj.len()
        } else {
            document.indexed_records()
        };
        let (start, end) =
            Self::viewport_data_range(&self.viewport, has_header, total_view_records);
        let page_len = usize::try_from(end.saturating_sub(start)).unwrap_or(0);
        let mut visible = Vec::new();
        visible
            .try_reserve_exact(page_len.saturating_add(usize::from(has_header)).max(1))
            .map_err(|_| "Could not reserve the visible grid page".to_owned())?;

        if has_header {
            visible.push(
                document
                    .record(RecordId::new(0), &cancellation)
                    .map_err(|error| error.to_string())?,
            );
            for view_idx in start..end {
                let id = if let Some(ref mut proj) = self.active_projection {
                    let data_idx = view_idx.saturating_sub(1);
                    proj.get(data_idx, &cancellation)
                        .map_err(|error| error.to_string())?
                } else {
                    RecordId::new(view_idx)
                };
                visible.push(
                    document
                        .record(id, &cancellation)
                        .map_err(|error| error.to_string())?,
                );
            }
        } else {
            for view_idx in start..end {
                let id = if let Some(ref mut proj) = self.active_projection {
                    proj.get(view_idx, &cancellation)
                        .map_err(|error| error.to_string())?
                } else {
                    RecordId::new(view_idx)
                };
                visible.push(
                    document
                        .record(id, &cancellation)
                        .map_err(|error| error.to_string())?,
                );
            }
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
        let has_header =
            self.document.as_ref().is_some_and(|document| {
                document.header_mode() == super::parser::HeaderMode::Present
            }) || self
                .proposal
                .as_ref()
                .is_some_and(|proposal| proposal.header == super::parser::HeaderMode::Present);
        let width = self.document.as_ref().map_or_else(
            || self.visible.iter().map(CsvRecord::width).max().unwrap_or(0),
            |document| document.width_stats().max,
        );
        let rows = self.viewport.materialize_rows(&self.visible, width);
        ui.set_data_grid_rows(ids.grid, &rows)?;
        ui.set_data_grid_model(
            ids.grid,
            Box::new(CsvGridModel::new(rows, width, has_header)),
        )?;
        let selected = self.selected_cells();
        ui.set_data_grid_selection(ids.grid, &selected)?;
        if let Some(selection) = self.selection {
            let value = self
                .visible
                .iter()
                .find(|record| record.id == selection.focus.record_id)
                .and_then(|record| record.cell(selection.focus.column))
                .unwrap_or("");
            ui.set_text(ids.inspector, value)?;
        } else {
            ui.set_text(ids.inspector, "")?;
        }
        let status = self.status_text();
        ui.set_text(ids.status, &status)?;
        let can_undo = self
            .document
            .as_ref()
            .is_some_and(|doc| doc.undo_depth() > 0);
        let can_redo = self
            .document
            .as_ref()
            .is_some_and(|doc| doc.redo_depth() > 0);
        ui.set_enabled(ids.undo, can_undo)?;
        ui.set_enabled(ids.redo, can_redo)?;
        for (item_id, event) in &self.menu_actions {
            if let UiEvent::Clicked { widget_id } = event {
                if *widget_id == ids.undo {
                    let _ = ui.set_menu_item_enabled(*item_id, can_undo);
                } else if *widget_id == ids.redo {
                    let _ = ui.set_menu_item_enabled(*item_id, can_redo);
                }
            }
        }
        Ok(())
    }

    fn advance_index(&mut self) -> Result<(), String> {
        let Some(document) = self.document.as_mut() else {
            return Err("Confirm an import before indexing records".to_owned());
        };
        let job = self
            .indexing_job
            .get_or_insert_with(|| IndexingJob::new(self.viewport.page_size as u64));
        let progress = job.step(document).map_err(|error| error.to_string())?;
        let has_header = document.header_mode() == super::parser::HeaderMode::Present;
        let count = if has_header && progress.is_complete && progress.indexed_records <= 1 {
            0
        } else {
            progress.indexed_records
        };
        self.status = if progress.is_complete {
            format!("Indexed {count} records · ready")
        } else {
            format!(
                "Indexed {count} records · {} source bytes",
                progress.scanned_bytes
            )
        };
        self.refresh_page()?;
        Ok(())
    }

    fn navigate_page(&mut self, next: bool) -> Result<(), String> {
        let Some(document) = self.document.as_ref() else {
            return Err("Confirm an import before paging".to_owned());
        };
        let has_header = document.header_mode() == super::parser::HeaderMode::Present;
        if next {
            let stride = self.page_data_stride(has_header);
            let target = if has_header {
                if self.viewport.page_start == 0 {
                    1 + stride
                } else {
                    self.viewport.page_start.saturating_add(stride)
                }
            } else {
                self.viewport.page_start.saturating_add(stride)
            };
            if self.active_projection.is_none()
                && (target >= document.indexed_records()
                    || (!document.is_complete()
                        && target.saturating_add(stride) > document.indexed_records()))
            {
                self.advance_index()?;
            }
            let total = if let Some(ref proj) = self.active_projection {
                (if has_header { 1 } else { 0 }) + proj.len()
            } else {
                self.document
                    .as_ref()
                    .map_or(0, CsvEditorDocument::indexed_records)
            };
            let moved = if has_header {
                if target < total {
                    self.viewport.page_start = target;
                    true
                } else {
                    false
                }
            } else {
                self.viewport.next_page(total)
            };
            if !moved
                && (self
                    .document
                    .as_ref()
                    .is_some_and(CsvEditorDocument::is_complete)
                    || self.active_projection.is_some())
            {
                self.status = "End of view".to_owned();
            }
        } else if has_header {
            let stride = self.page_data_stride(true);
            if self.viewport.page_start <= 1 + stride {
                self.viewport.page_start = 0;
            } else {
                self.viewport.page_start = self.viewport.page_start.saturating_sub(stride);
            }
        } else {
            self.viewport.prev_page();
        }
        self.refresh_page()
    }

    fn run_filter<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        let ids = self
            .ids
            .ok_or_else(|| "Editor widgets are not ready".to_owned())?;
        let needle = ui
            .widget(ids.filter_input)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default();
        let trimmed = needle.trim();
        if trimmed.is_empty() {
            self.active_projection = None;
            self.viewport.reset();
            self.status = "Filter cleared; showing all records".to_owned();
            self.refresh_page()?;
            return self.refresh_widgets(ui).map_err(|e| e.to_string());
        }

        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before filtering".to_owned())?;
        let cancellation = CancellationToken::new();
        if !document.is_complete() {
            document
                .index_all(&cancellation)
                .map_err(|e| e.to_string())?;
        }
        let scratch = self
            .scratch
            .as_ref()
            .ok_or_else(|| "Scratch space not available".to_owned())?;
        let filter = LiteralFilter::all_columns(trimmed, false);
        let mut job = LiteralQueryJob::new(document, scratch, filter).map_err(|e| e.to_string())?;
        while !job
            .step(document, 256, &cancellation)
            .map_err(|e| e.to_string())?
            .complete
        {}
        let proj = job.into_projection().map_err(|e| e.to_string())?;
        let matches = proj.len();
        self.active_projection = Some(proj);
        self.viewport.reset();
        if let Some(selection) = self.selection {
            let (first_row, last_row, _, _) = selection.bounds();
            let mut intersects = false;
            if let Some(ref mut active) = self.active_projection {
                for i in 0..active.len() {
                    if let Ok(id) = active.get(i, &cancellation) {
                        if id.get() >= first_row && id.get() <= last_row {
                            intersects = true;
                            break;
                        }
                    }
                }
            }
            if !intersects {
                self.selection = None;
            }
        }
        self.status = format!("Filter '{trimmed}': {matches} matching record(s)");
        self.refresh_page()?;
        self.refresh_widgets(ui).map_err(|e| e.to_string())
    }

    fn reset_view<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        self.active_projection = None;
        self.sort_column = None;
        self.viewport.reset();
        if let Some(ids) = self.ids {
            let _ = ui.set_text(ids.filter_input, "");
        }
        self.status = "Reset view to all document records".to_owned();
        self.refresh_page()?;
        self.refresh_widgets(ui).map_err(|e| e.to_string())
    }

    fn run_sort<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        let col = self.selection.map(|s| s.focus.column).unwrap_or(0);
        let direction =
            if self.sort_column == Some(col) && self.sort_direction == SortDirection::Ascending {
                SortDirection::Descending
            } else {
                SortDirection::Ascending
            };
        self.sort_column = Some(col);
        self.sort_direction = direction;

        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before sorting".to_owned())?;
        let cancellation = CancellationToken::new();
        if !document.is_complete() {
            document
                .index_all(&cancellation)
                .map_err(|e| e.to_string())?;
        }
        let scratch = self
            .scratch
            .as_ref()
            .ok_or_else(|| "Scratch space not available".to_owned())?;

        let mut job = if let Some(proj) = self.active_projection.take() {
            SortJob::new_with_projection(document, scratch, proj, col, direction)
                .map_err(|e| e.to_string())?
        } else {
            SortJob::new(document, scratch, col, direction).map_err(|e| e.to_string())?
        };

        while !job
            .step(document, 256, &cancellation)
            .map_err(|e| e.to_string())?
            .complete
        {}
        let sorted = job.into_projection().map_err(|e| e.to_string())?;
        let count = sorted.len();
        self.active_projection = Some(sorted);
        self.viewport.reset();
        let dir_str = match direction {
            SortDirection::Ascending => "ascending",
            SortDirection::Descending => "descending",
        };
        self.status = format!("Sorted {count} records by column {} ({dir_str})", col + 1);
        self.refresh_page()?;
        self.refresh_widgets(ui).map_err(|e| e.to_string())
    }

    fn run_validate<B: Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), String> {
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before validating".to_owned())?;
        let cancellation = CancellationToken::new();
        if !document.is_complete() {
            document
                .index_all(&cancellation)
                .map_err(|e| e.to_string())?;
        }
        let header_issues = validate_headers(document, &cancellation).map_err(|e| e.to_string())?;
        let mut data_issues = 0;
        let mut detail = String::new();
        let col = self.selection.map(|s| s.focus.column).unwrap_or(0);
        let max_cols = document.width_stats().max;
        if col < max_cols {
            let mut run = |rule| -> Result<(u64, usize), String> {
                let mut job = ValidationJob::new(document, col, rule).map_err(|e| e.to_string())?;
                let (progress, issues) = job
                    .step(document, 512, &cancellation)
                    .map_err(|e| e.to_string())?;
                Ok((progress.total, issues.len()))
            };
            let (records, blanks) = run(ValidationRule::Required)?;
            // Number and Date also flag blanks; count those once, and only
            // apply a typed rule the column mostly conforms to, so a numeric
            // column is not reported as one long list of "invalid dates".
            let filled = (records as usize).saturating_sub(blanks);
            let typed = [
                (ValidationRule::Number, "number"),
                (ValidationRule::Date, "date"),
            ]
            .into_iter()
            .map(|(rule, name)| Ok((name, run(rule)?.1.saturating_sub(blanks))))
            .collect::<Result<Vec<_>, String>>()?
            .into_iter()
            .filter(|(_, failures)| failures * 2 <= filled)
            .min_by_key(|(_, failures)| *failures);
            data_issues = blanks;
            detail = match typed {
                Some((name, failures)) => {
                    data_issues += failures;
                    format!(" ({blanks} blank, {failures} not a {name})")
                }
                None => format!(" ({blanks} blank; text column)"),
            };
        }

        self.status = format!(
            "Validation: {} header issue(s), {} data check issue(s) on column {}{}",
            header_issues.len(),
            data_issues,
            col + 1,
            detail
        );
        self.refresh_widgets(ui).map_err(|e| e.to_string())
    }

    fn run_export<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        target_path: Option<&Path>,
    ) -> Result<(), String> {
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| "Confirm an import before exporting".to_owned())?;
        let cancellation = CancellationToken::new();
        if !document.is_complete() {
            document
                .index_all(&cancellation)
                .map_err(|e| e.to_string())?;
        }
        let scratch = self
            .scratch
            .as_ref()
            .ok_or_else(|| "Scratch space not available".to_owned())?;

        let mut temp_proj;
        let projection = if let Some(ref mut proj) = self.active_projection {
            proj
        } else {
            temp_proj =
                super::query::project_all_data(document, scratch).map_err(|e| e.to_string())?;
            &mut temp_proj
        };

        let export_path = match target_path {
            Some(p) => p.to_path_buf(),
            None => {
                if let Some(ref src) = self.source_path {
                    src.with_extension("visible.csv")
                } else {
                    std::env::temp_dir().join(format!("csv-export-{}.csv", std::process::id()))
                }
            }
        };

        let file = std::fs::File::create(&export_path).map_err(|e| e.to_string())?;
        let count = projection.len();
        export_visible(document, projection, &cancellation, file).map_err(|e| e.to_string())?;
        self.status = format!(
            "Exported {count} visible record(s) to {}",
            display_user_path(&export_path)
        );
        self.refresh_widgets(ui).map_err(|e| e.to_string())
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
        let has_header = document.header_mode() == super::parser::HeaderMode::Present;
        let record_num = if has_header {
            if selection.focus.record_id.get() == 0 {
                0
            } else {
                selection.focus.record_id.get()
            }
        } else {
            selection.focus.record_id.get() + 1
        };
        let result = document
            .apply_transaction(
                &[CellEdit::new(
                    selection.focus.record_id,
                    selection.focus.column,
                    value,
                )],
                &CancellationToken::new(),
            )
            .map_err(|error| error.to_string())?;
        match result {
            ApplyResult::Applied { .. } => {
                self.status = if has_header && record_num == 0 {
                    format!("Updated header, column {}", selection.focus.column + 1)
                } else {
                    format!(
                        "Updated record {}, column {}",
                        record_num,
                        selection.focus.column + 1
                    )
                };
            }
            ApplyResult::NoChange => {
                self.status = if has_header && record_num == 0 {
                    format!("No change to header, column {}", selection.focus.column + 1)
                } else {
                    format!(
                        "No change to record {}, column {}",
                        record_num,
                        selection.focus.column + 1
                    )
                };
            }
        }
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
        // The bounds check needs an exact record total (B-1038).
        if !document.is_complete() {
            document
                .index_all(&CancellationToken::new())
                .map_err(|e| e.to_string())?;
        }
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
        let mut ids = WidgetIds {
            window: WidgetId(0),
            open: WidgetId(0),
            confirm_import: WidgetId(0),
            previous: WidgetId(0),
            next: WidgetId(0),
            filter_input: WidgetId(0),
            filter_button: WidgetId(0),
            reset_view: WidgetId(0),
            sort_button: WidgetId(0),
            validate_button: WidgetId(0),
            export_button: WidgetId(0),
            grid: WidgetId(0),
            inspector: WidgetId(0),
            apply: WidgetId(0),
            undo: WidgetId(0),
            redo: WidgetId(0),
            copy: WidgetId(0),
            paste: WidgetId(0),
            status: WidgetId(0),
        };
        let mut pad_root = WidgetId(0);
        let mut status = Label::new(self.status_text()).bind_id(&mut ids.status);
        status.style.size.height = native_gui::layout::Dimension::Length(28.0);
        status.style.min_size.height = native_gui::layout::Dimension::Length(28.0);
        status.style.flex_shrink = 0.0;
        let mut root = Window::new("CSV Workbench")
            .size(1040.0, 720.0)
            .bind_id(&mut ids.window)
            .child(
                Container::vertical()
                    .padding(12.0)
                    .gap(12.0, 12.0)
                    .flex_grow(1.0)
                    .bind_id(&mut pad_root)
                    .child(
                        Container::horizontal()
                            .gap(8.0, 0.0)
                            .flex_wrap(native_gui::layout::FlexWrap::Wrap)
                            .min_height(34.0)
                            .flex_shrink(0.0)
                            .child(
                                FileChooserDialog::new("Open CSV…")
                                    .size(150.0, 34.0)
                                    .bind_id(&mut ids.open),
                            )
                            .child(
                                DeclarativeButton::new("Confirm import")
                                    .size(170.0, 34.0)
                                    .bind_id(&mut ids.confirm_import),
                            )
                            .child(
                                DeclarativeButton::new("Previous page")
                                    .size(155.0, 34.0)
                                    .bind_id(&mut ids.previous),
                            )
                            .child(
                                DeclarativeButton::new("Next / index")
                                    .size(155.0, 34.0)
                                    .bind_id(&mut ids.next),
                            ),
                    )
                    .child(
                        Container::horizontal()
                            .gap(8.0, 0.0)
                            .flex_wrap(native_gui::layout::FlexWrap::Wrap)
                            .min_height(32.0)
                            .flex_shrink(0.0)
                            .child(
                                TextInput::new("")
                                    .flex_grow(1.0)
                                    .size(180.0, 32.0)
                                    .bind_id(&mut ids.filter_input),
                            )
                            .child(
                                DeclarativeButton::new("Filter")
                                    .size(85.0, 32.0)
                                    .bind_id(&mut ids.filter_button),
                            )
                            .child(
                                DeclarativeButton::new("Reset view")
                                    .size(120.0, 32.0)
                                    .bind_id(&mut ids.reset_view),
                            )
                            .child(
                                DeclarativeButton::new("Sort col")
                                    .size(115.0, 32.0)
                                    .bind_id(&mut ids.sort_button),
                            )
                            .child(
                                DeclarativeButton::new("Validate")
                                    .size(115.0, 32.0)
                                    .bind_id(&mut ids.validate_button),
                            )
                            .child(
                                FileChooserDialog::new("Export visible…")
                                    .size(165.0, 32.0)
                                    .bind_id(&mut ids.export_button),
                            ),
                    )
                    .child(
                        Node::new(WidgetKind::DataGrid)
                            .flex_grow(1.0)
                            .bind_id(&mut ids.grid),
                    )
                    .child(
                        Container::horizontal()
                            .gap(8.0, 0.0)
                            .flex_wrap(native_gui::layout::FlexWrap::Wrap)
                            .min_height(32.0)
                            .flex_shrink(0.0)
                            .child(
                                TextInput::new("")
                                    .flex_grow(1.0)
                                    .size(200.0, 32.0)
                                    .bind_id(&mut ids.inspector),
                            )
                            .child(
                                DeclarativeButton::new("Apply cell")
                                    .size(120.0, 32.0)
                                    .bind_id(&mut ids.apply),
                            )
                            .child(
                                DeclarativeButton::new("Undo")
                                    .size(90.0, 32.0)
                                    .bind_id(&mut ids.undo),
                            )
                            .child(
                                DeclarativeButton::new("Redo")
                                    .size(90.0, 32.0)
                                    .bind_id(&mut ids.redo),
                            )
                            .child(
                                DeclarativeButton::new("Copy")
                                    .size(90.0, 32.0)
                                    .bind_id(&mut ids.copy),
                            )
                            .child(
                                DeclarativeButton::new("Paste")
                                    .size(90.0, 32.0)
                                    .bind_id(&mut ids.paste),
                            ),
                    )
                    .child(status),
            );
        let window = ui.render(&mut root)?;
        ui.set_container_padding(pad_root, 12)?;
        ui.set_container_gap(pad_root, 12)?;
        ui.set_min_size(window, 960, 600)?;
        ui.set_layout_root(window)?;
        ui.compute_layout(window, 1040.0, 720.0)?;
        // A lane without close interception (TUI/Web) degrades to a direct
        // close; the typed unsupported capability must not abort the app
        // (B-1216).
        match ui.set_close_guard(window, true) {
            Ok(()) => {}
            Err(GuiError::UnsupportedCapability(_)) => {}
            Err(error) => return Err(error),
        }

        match ui.set_file_drop_target(ids.window, true) {
            Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
            Err(e) => return Err(e),
        }
        ui.set_file_chooser_mode(ids.open, FileChooserMode::OpenFile)?;
        ui.set_file_chooser_mode(ids.export_button, FileChooserMode::SaveFile)?;
        self.build_menu(ui, ids)?;
        // ARTPROV-UI-005: every art-capable command renders the art provider's
        // stock art beside its label, resolved natively per lane. A lane with
        // no system art reports one typed capability note instead of failing
        // the build (mirrors the column-width fallback below).
        self.icon_note = None;
        for (widget_id, role) in button_icons(&ids) {
            match ui.set_icon(widget_id, Some(role)) {
                Ok(()) => {}
                Err(GuiError::UnsupportedCapability(note)) => {
                    self.icon_note = Some(format!("no button art on this lane ({note})"));
                }
                Err(error) => return Err(error),
            }
        }
        ui.set_data_grid_model(ids.grid, Box::new(CsvGridModel::default()))?;
        ui.set_accessible_name(ids.grid, "CSV table")?;
        const STANDARD_COL_WIDTHS: [(usize, i32); 8] = [
            (0, 90),
            (1, 180),
            (2, 135),
            (3, 130),
            (4, 115),
            (5, 115),
            (6, 115),
            (7, 120),
        ];
        self.metrics_note = None;
        for (col, w) in STANDARD_COL_WIDTHS {
            match ui.set_data_grid_col_width(ids.grid, col, w) {
                Ok(()) => {}
                Err(GuiError::UnsupportedCapability(_)) => {
                    self.metrics_note = Some("column widths use backend defaults".to_owned());
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        self.ids = Some(ids);
        ui.set_enabled(ids.undo, false)?;
        ui.set_enabled(ids.redo, false)?;
        for (item_id, event) in &self.menu_actions {
            if let UiEvent::Clicked { widget_id } = event {
                if *widget_id == ids.undo || *widget_id == ids.redo {
                    let _ = ui.set_menu_item_enabled(*item_id, false);
                }
            }
        }
        ui.show(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        let event = if let UiEvent::MenuItemSelected { item_id, .. } = event {
            let Some(command) = self.menu_event(item_id) else {
                return Ok(AppFlow::Continue);
            };
            if let UiEvent::Clicked { widget_id } = command {
                if widget_id == ids.open || widget_id == ids.export_button {
                    ui.activate(widget_id)?;
                    return Ok(AppFlow::Continue);
                }
            }
            command
        } else {
            event
        };
        let event = if let UiEvent::FilesDropped { widget_id, paths } = event {
            if widget_id != ids.window || paths.len() != 1 {
                return Ok(AppFlow::Continue);
            }
            if self
                .document
                .as_ref()
                .is_some_and(CsvEditorDocument::is_dirty)
            {
                self.set_status(
                    ui,
                    "Save or discard your edits before dropping another file",
                )?;
                return Ok(AppFlow::Continue);
            }
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(paths[0].clone()),
                index: None,
            }
        } else {
            event
        };
        match event {
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.open => {
                if self
                    .document
                    .as_ref()
                    .is_some_and(CsvEditorDocument::is_dirty)
                {
                    let token = ui.show_confirm_dialog(
                        "Discard CSV edits?",
                        "The document has unsaved edits. Open another file and discard them?",
                    )?;
                    self.open_confirmation = Some((token, PathBuf::from(&path)));
                    self.status =
                        "Confirm whether to discard unsaved edits before opening".to_owned();
                    self.refresh_widgets(ui)?;
                    return Ok(AppFlow::Continue);
                }
                match self.open_source(Path::new(&path)) {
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
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.export_button => {
                if let Err(error) = self.run_export(ui, Some(Path::new(&path))) {
                    self.handle_error(ui, error);
                }
            }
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
            UiEvent::Clicked { widget_id } if widget_id == ids.filter_button => {
                if let Err(error) = self.run_filter(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reset_view => {
                if let Err(error) = self.reset_view(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.sort_button => {
                if let Err(error) = self.run_sort(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.validate_button => {
                if let Err(error) = self.run_validate(ui) {
                    self.handle_error(ui, error);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.export_button => {
                if let Err(error) = self.run_export(ui, None) {
                    self.handle_error(ui, error);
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
                if let (Some(&min_r), Some(&max_r), Some(&min_c), Some(&max_c)) = (
                    selected_ranges.iter().map(|(r, _)| r).min(),
                    selected_ranges.iter().map(|(r, _)| r).max(),
                    selected_ranges.iter().map(|(_, c)| c).min(),
                    selected_ranges.iter().map(|(_, c)| c).max(),
                ) {
                    if let (Some(first), Some(last)) =
                        (self.visible.get(min_r), self.visible.get(max_r))
                    {
                        self.selection = Some(GridSelection {
                            anchor: GridPosition {
                                record_id: first.id,
                                column: min_c,
                            },
                            focus: GridPosition {
                                record_id: last.id,
                                column: max_c,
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
                        self.refresh_page().map_err(GuiError::Backend)?;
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
                        let old_row = selection.focus.record_id.get();
                        let has_header =
                            document.header_mode() == super::parser::HeaderMode::Present;
                        let mut row_count = document.indexed_records();
                        let column_count = document.width_stats().max;
                        let complete = document.is_complete();
                        selection.move_focus(navigation, row_count, column_count, shift);
                        if navigation == NavigationKey::Down
                            && selection.focus.record_id.get() == old_row
                            && !complete
                        {
                            self.advance_index().map_err(GuiError::Backend)?;
                            row_count = self
                                .document
                                .as_ref()
                                .map_or(row_count, CsvEditorDocument::indexed_records);
                            selection.move_focus(
                                NavigationKey::Down,
                                row_count,
                                column_count,
                                shift,
                            );
                        }
                        self.selection = Some(selection);
                        let focus_row = selection.focus.record_id.get();
                        let (start, end) = self.page_data_range(has_header, row_count);
                        if has_header {
                            if focus_row == 0 {
                                if self.viewport.page_start != 0 {
                                    self.viewport.reset();
                                    self.refresh_page().map_err(GuiError::Backend)?;
                                }
                            } else if focus_row < start || focus_row >= end {
                                let stride = self.page_data_stride(true);
                                let data_page = (focus_row - 1) / stride;
                                let target_start = if data_page == 0 {
                                    0
                                } else {
                                    1 + data_page * stride
                                };
                                if self.active_projection.is_none()
                                    && !self
                                        .document
                                        .as_ref()
                                        .is_some_and(CsvEditorDocument::is_complete)
                                    && target_start.saturating_add(stride) > row_count
                                {
                                    self.advance_index().map_err(GuiError::Backend)?;
                                }
                                self.viewport.page_start = target_start;
                                self.refresh_page().map_err(GuiError::Backend)?;
                            }
                        } else if focus_row < start || focus_row >= end {
                            self.viewport.jump_to(focus_row);
                            self.refresh_page().map_err(GuiError::Backend)?;
                        }
                        self.status = "Cell selection moved".to_owned();
                        self.refresh_widgets(ui)?;
                    }
                }
            }
            UiEvent::KeyDown { widget_id, key, .. }
                if widget_id == ids.filter_input && key == "Enter" =>
            {
                if let Err(error) = self.run_filter(ui) {
                    self.handle_error(ui, error);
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
                    let _ = ui.set_close_guard(ids.window, false);
                    ui.remove(ids.window)?;
                    return Ok(AppFlow::Exit);
                }
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.close_confirmation == Some(token) =>
            {
                self.close_confirmation = None;
                if confirmed {
                    let _ = ui.set_close_guard(ids.window, false);
                    ui.remove(ids.window)?;
                    return Ok(AppFlow::Exit);
                }
                self.status = "Close cancelled; document remains open".to_owned();
                self.refresh_widgets(ui)?;
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.open_confirmation.as_ref().map(|(t, _)| *t) == Some(token) =>
            {
                if let Some((_, path)) = self.open_confirmation.take() {
                    if confirmed {
                        match self.open_source(&path) {
                            Ok(()) => {
                                self.status = format!("Opened {}", path.display());
                                self.refresh_widgets(ui)?;
                            }
                            Err(e) => {
                                self.status = format!("Open failed: {e}");
                                self.refresh_widgets(ui)?;
                            }
                        }
                    } else {
                        self.status = "Open cancelled; document remains open".to_owned();
                        self.refresh_widgets(ui)?;
                    }
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_editor::storage::{RecordId, SourceOffset};
    use native_gui::backend::mock::MockBackend;

    #[test]
    fn dropping_csv_uses_import_preview_and_never_discards_dirty_edits() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).unwrap();
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/assets/showcase/sales_pipeline.csv"
        );
        app.update(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: window,
                paths: vec![path.into()],
            },
        )
        .unwrap();
        assert!(app.proposal.is_some());
        assert!(app.document.is_none()); // same explicit Confirm import as the picker
        app.confirm_import().unwrap();
        app.advance_index().unwrap();
        app.document
            .as_mut()
            .unwrap()
            .apply_transaction(
                &[CellEdit::new(RecordId::new(1), 1, "local change")],
                &CancellationToken::new(),
            )
            .unwrap();
        app.update(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: window,
                paths: vec![path.into()],
            },
        )
        .unwrap();
        assert!(app.document.as_ref().unwrap().is_dirty());
        assert!(app.status.contains("Save or discard"));
    }

    fn menu_pick(ui: &Ui<MockBackend>, label: &str) -> UiEvent {
        let item_id = *ui
            .backend()
            .menu_item_text
            .iter()
            .find(|(_, text)| text.as_str() == label)
            .expect("menu command exists")
            .0;
        let menu_id = *ui
            .backend()
            .menus
            .iter()
            .find(|(_, items)| items.contains(&item_id))
            .expect("command belongs to a menu")
            .0;
        UiEvent::MenuItemSelected { menu_id, item_id }
    }

    #[test]
    fn menu_bar_contains_all_commands_and_activates_file_choosers() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();
        assert_eq!(ui.backend().menus.len(), 4, "bar plus File/Edit/View");
        let mut menu_sizes: Vec<_> = ui.backend().menus.values().map(Vec::len).collect();
        menu_sizes.sort_unstable();
        assert_eq!(menu_sizes, vec![3, 4, 5, 6]);
        assert_eq!(ui.backend().menu_submenu_slots.len(), 3);
        assert_eq!(app.menu_actions.len(), 15, "14 command twins plus Close");
        for (label, shortcut) in [
            ("Open CSV…", "Ctrl+O"),
            ("Export visible…", "Ctrl+Shift+E"),
            ("Undo", "Ctrl+Z"),
            ("Redo", "Ctrl+Y"),
            ("Copy", "Ctrl+C"),
            ("Paste", "Ctrl+V"),
        ] {
            let UiEvent::MenuItemSelected { item_id, .. } = menu_pick(&ui, label) else {
                unreachable!()
            };
            assert_eq!(ui.backend().menu_shortcuts[&item_id], shortcut);
        }
        for (label, target) in [
            ("Open CSV…", ids.open),
            ("Export visible…", ids.export_button),
        ] {
            let event = menu_pick(&ui, label);
            assert_eq!(app.update(&mut ui, event).unwrap(), AppFlow::Continue);
            assert_eq!(
                ui.backend_mut().events.pop_back(),
                Some(UiEvent::Clicked { widget_id: target }),
                "menu activates the chooser instead of exporting to a default path"
            );
        }
    }

    #[test]
    fn menu_close_exits_clean_document() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).unwrap();
        let event = menu_pick(&ui, "Close");
        assert_eq!(app.update(&mut ui, event).unwrap(), AppFlow::Exit);
        assert!(ui.widget(window).is_none());
        assert!(ui.backend().confirm_requests.is_empty());
    }

    #[test]
    fn menu_close_preserves_dirty_document_until_discard_confirmed() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).unwrap();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/assets/showcase/sales_pipeline.csv"
        ));
        app.open_source(path).unwrap();
        app.confirm_import().unwrap();
        app.advance_index().unwrap();
        app.document
            .as_mut()
            .unwrap()
            .apply_transaction(
                &[CellEdit::new(RecordId::new(1), 1, "Changed company")],
                &CancellationToken::new(),
            )
            .unwrap();
        let event = menu_pick(&ui, "Close");
        assert_eq!(app.update(&mut ui, event).unwrap(), AppFlow::Continue);
        let token = app.close_confirmation.unwrap();
        assert_eq!(ui.backend().confirm_requests.len(), 1);
        assert_eq!(
            app.update(
                &mut ui,
                UiEvent::DialogResponse {
                    token,
                    confirmed: false
                }
            )
            .unwrap(),
            AppFlow::Continue
        );
        assert!(ui.widget(window).is_some());
        assert!(app.document.as_ref().unwrap().is_dirty());
        let event = menu_pick(&ui, "Close");
        app.update(&mut ui, event).unwrap();
        let token = app.close_confirmation.unwrap();
        assert_eq!(
            app.update(
                &mut ui,
                UiEvent::DialogResponse {
                    token,
                    confirmed: true
                }
            )
            .unwrap(),
            AppFlow::Exit
        );
        assert!(ui.widget(window).is_none());
    }

    #[test]
    fn test_b1457_open_chooser_guards_dirty_csv_document() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).unwrap();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/assets/showcase/sales_pipeline.csv"
        ));
        app.open_source(path).unwrap();
        app.confirm_import().unwrap();
        app.advance_index().unwrap();
        app.document
            .as_mut()
            .unwrap()
            .apply_transaction(
                &[CellEdit::new(RecordId::new(1), 1, "Changed company")],
                &CancellationToken::new(),
            )
            .unwrap();
        assert!(app.document.as_ref().unwrap().is_dirty());

        // Attempt to open another file via chooser while dirty
        let open_id = app.ids.as_ref().unwrap().open;
        let event = UiEvent::SelectionChanged {
            widget_id: open_id,
            selected: Some(path.to_str().unwrap().to_owned()),
            index: None,
        };
        assert_eq!(app.update(&mut ui, event).unwrap(), AppFlow::Continue);
        assert!(
            app.open_confirmation.is_some(),
            "open_confirmation token must be set"
        );
        let token = app.open_confirmation.as_ref().unwrap().0;
        assert_eq!(ui.backend().confirm_requests.len(), 1);

        // Cancel open: document remains dirty
        assert_eq!(
            app.update(
                &mut ui,
                UiEvent::DialogResponse {
                    token,
                    confirmed: false
                }
            )
            .unwrap(),
            AppFlow::Continue
        );
        assert!(app.open_confirmation.is_none());
        assert!(app.document.as_ref().unwrap().is_dirty());
    }

    #[test]
    fn viewport_window_range_and_paging() {
        let mut vp = GridViewport::new(16, 4096);
        assert_eq!(vp.page_start, 0);
        assert_eq!(vp.page_size, 16);

        // Under 100 records
        assert_eq!(vp.window_range(100), (0, 16));

        // Next page
        assert!(vp.next_page(100));
        assert_eq!(vp.page_start, 16);
        assert_eq!(vp.window_range(100), (16, 32));

        // Previous page
        assert!(vp.prev_page());
        assert_eq!(vp.page_start, 0);
        assert_eq!(vp.window_range(100), (0, 16));

        // Cannot go before 0
        assert!(!vp.prev_page());
        assert_eq!(vp.page_start, 0);

        // Jump to row 55 -> jumps to page start 48
        vp.jump_to(55);
        assert_eq!(vp.page_start, 48);
        assert_eq!(vp.window_range(100), (48, 64));

        // Clamped at end of view for 50 records
        assert_eq!(vp.window_range(50), (48, 50));

        // Reset
        vp.reset();
        assert_eq!(vp.page_start, 0);
    }

    #[test]
    fn viewport_bounded_row_and_column_materialization() {
        let vp = GridViewport::new(4, 3);
        let records: Vec<CsvRecord> = (0..10)
            .map(|i| CsvRecord {
                id: RecordId::new(i),
                start: SourceOffset::new(i * 10),
                end: SourceOffset::new((i + 1) * 10),
                fields: vec![
                    format!("c0_{i}"),
                    format!("c1_{i}"),
                    format!("c2_{i}"),
                    format!("c3_{i}"),
                    format!("c4_{i}"),
                ],
            })
            .collect();

        // 10 records provided, but viewport.page_size = 4, so at most 4 rows materialized
        // 5 columns per record, but viewport.max_columns = 3, so at most 3 columns materialized
        let rows = vp.materialize_rows(&records, 5);
        assert_eq!(
            rows.len(),
            4,
            "bounded row count prevents unbounded allocation"
        );
        for row in &rows {
            assert_eq!(row.len(), 3, "bounded column count avoids unbounded width");
        }
        assert_eq!(rows[0], vec!["c0_0", "c1_0", "c2_0"]);
        assert_eq!(rows[3], vec!["c0_3", "c1_3", "c2_3"]);
    }

    #[test]
    fn declarative_window_size_applied_without_app_workaround() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).unwrap();
        assert_eq!(
            ui.widget(window).and_then(|spec| spec.size),
            Some((1040, 720)),
            "Window::size(1040, 720) must be forwarded by declarative render"
        );
        assert_eq!(
            ui.backend().created[&window].size,
            Some((1040, 720)),
            "backend receives initial declarative window size"
        );
        assert_eq!(
            ui.backend().size_writes.get(&window).copied(),
            Some(1),
            "window size applied exactly once via declarative render without app-level set_size"
        );
    }

    #[test]
    fn csv_grid_model_col_count_matches_materialized_width_for_ragged_input() {
        let rows = vec![
            vec!["h1".to_string(), "h2".to_string()],
            vec![
                "c1".to_string(),
                "c2".to_string(),
                "c3".to_string(),
                "c4".to_string(),
                "c5".to_string(),
            ],
        ];
        let model = CsvGridModel::new(rows, 5, true);
        assert_eq!(
            model.col_count(),
            5,
            "col_count must reflect widest materialized row, not just first row"
        );
        assert_eq!(model.row_count(), 2);
        assert_eq!(model.value_at(0, 0), "h1");
        assert_eq!(model.value_at(0, 4), "");
        assert_eq!(model.value_at(1, 4), "c5");
    }

    #[test]
    fn rectangular_selection_projects_all_cells_and_survives_navigation_and_copy() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/assets/showcase/sales_pipeline.csv"
        ));
        app.open_source(path).unwrap();
        app.confirm_import().unwrap();
        app.advance_index().unwrap();
        app.refresh_widgets(&mut ui).unwrap();

        // Select a 2x2 rectangular block: rows 1..2, columns 0..1
        app.update(
            &mut ui,
            UiEvent::GridSelectionChanged {
                widget_id: ids.grid,
                selected_ranges: vec![(1, 0), (1, 1), (2, 0), (2, 1)],
            },
        )
        .unwrap();

        // Verify the observable highlight in the grid contains all 4 cells
        let selection = app.selected_cells();
        assert_eq!(
            selection.len(),
            4,
            "grid highlight must project full rectangle, not just singleton focus"
        );
        assert!(selection.contains(&(1, 0)));
        assert!(selection.contains(&(1, 1)));
        assert!(selection.contains(&(2, 0)));
        assert!(selection.contains(&(2, 1)));

        // Copy command: verify clipboard receives the exact 2x2 cells
        app.run_command(&mut ui, EditorCommand::Copy).unwrap();
        let clipboard = app.clipboard.clone();
        let lines: Vec<&str> = clipboard.lines().collect();
        assert_eq!(lines.len(), 2, "copied TSV has 2 rows");
        assert_eq!(
            lines[0].split('\t').count(),
            2,
            "copied TSV has 2 columns in row 1"
        );
        assert_eq!(
            lines[1].split('\t').count(),
            2,
            "copied TSV has 2 columns in row 2"
        );

        // Sorting: selection must be preserved in model
        app.run_sort(&mut ui).unwrap();
        assert!(app.selection.is_some(), "sort must preserve selection");
        // Resetting view back to original record order restores the visible highlight
        app.reset_view(&mut ui).unwrap();
        let selection_restored = app.selected_cells();
        assert_eq!(
            selection_restored.len(),
            4,
            "grid highlight remains 4 cells when viewing records 1..2"
        );
    }

    #[test]
    fn cell_truncation_with_clean_ellipsis() {
        // Cells within limit retain their complete text
        assert_eq!(
            GridViewport::truncate_cell_ellipsis("Globex Corporation", 1),
            "Globex Corporation"
        );
        assert_eq!(GridViewport::truncate_cell_ellipsis("D-2401", 0), "D-2401");
        // Overly long cells truncate cleanly with an ellipsis
        let long_company = "A Very Long International Mega Corporation That Overflows";
        let truncated = GridViewport::truncate_cell_ellipsis(long_company, 1);
        assert!(
            truncated.ends_with('…'),
            "long cell must end with an ellipsis: {truncated}"
        );
        assert!(
            truncated.chars().count() <= 26,
            "truncated cell must fit within column character limit: {truncated}"
        );
    }

    #[test]
    fn toolbar_controls_and_status_sufficient_geometry_b_1353() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();

        // Window size and min_size
        assert_eq!(
            ui.widget(window).and_then(|spec| spec.size),
            Some((1040, 720))
        );
        assert_eq!(
            ui.backend().min_sizes.get(&window).copied(),
            Some((960, 600))
        );

        // Status label height
        let status_spec = ui.widget(ids.status).expect("status widget");
        assert!(status_spec.size.is_some_and(|(_, h)| h >= 28));

        // Toolbar button sizes preventing Windows clipping
        let check_min = |id, min_w, min_h, name| {
            let spec = ui
                .widget(id)
                .unwrap_or_else(|| panic!("{name} widget missing"));
            let (w, h) = spec.size.unwrap_or_else(|| panic!("{name} size missing"));
            assert!(
                w >= min_w,
                "{name} width {w} is below minimum {min_w} needed to avoid Windows clipping"
            );
            assert!(h >= min_h, "{name} height {h} is below minimum {min_h}");
        };

        check_min(ids.confirm_import, 160, 32, "Confirm import");
        check_min(ids.previous, 150, 32, "Previous page");
        check_min(ids.next, 150, 32, "Next / index");
        check_min(ids.reset_view, 115, 30, "Reset view");
        check_min(ids.sort_button, 110, 30, "Sort col");
        check_min(ids.validate_button, 110, 30, "Validate");
        check_min(ids.export_button, 160, 30, "Export visible…");
        check_min(ids.apply, 115, 30, "Apply cell");
        check_min(ids.undo, 85, 30, "Undo");
        check_min(ids.redo, 85, 30, "Redo");
        check_min(ids.copy, 85, 30, "Copy");
        check_min(ids.paste, 85, 30, "Paste");
    }

    #[test]
    fn paging_retains_column_headers_and_status_without_provisional_b_1366() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/assets/showcase/sales_pipeline.csv"
        ));
        app.open_source(path).unwrap();
        app.confirm_import().unwrap();
        app.advance_index().unwrap();
        app.refresh_widgets(&mut ui).unwrap();

        // Status must accurately report indexed records without provisional totals
        assert!(!app.status_text().contains("provisional"));
        assert!(app.status_text().contains("Indexed 16 records"));

        // Page 1: row 0 is column header, row 1 is D-2401
        assert_eq!(app.visible[0].cell(0), Some("deal_id"));
        assert_eq!(app.visible[1].cell(0), Some("D-2401"));

        // Navigate to next page
        app.navigate_page(true).unwrap();
        app.refresh_widgets(&mut ui).unwrap();

        // Status on page 2: must accurately report 32 indexed records without provisional
        assert!(!app.status_text().contains("provisional"));
        assert!(app.status_text().contains("Indexed 32 records"));

        // Page 2: row 0 MUST retain header deal_id, row 1 MUST be D-2416
        assert_eq!(app.visible[0].cell(0), Some("deal_id"));
        assert_eq!(app.visible[0].cell(1), Some("company"));
        assert_eq!(app.visible[1].cell(0), Some("D-2416"));
        assert_eq!(app.visible[1].cell(1), Some("Cyberdyne Systems"));

        let grid_widget = ui.widget(ids.grid).unwrap();
        assert_eq!(grid_widget.data_grid_rows[0][0], "deal_id");
        assert_eq!(grid_widget.data_grid_rows[1][0], "D-2416");
    }

    #[test]
    fn paging_across_32_plus_records_does_not_skip_boundary_rows_b_1706() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/assets/showcase/sales_pipeline.csv"
        ));
        app.open_source(path).unwrap();
        app.confirm_import().unwrap();
        app.advance_index().unwrap();
        app.refresh_widgets(&mut ui).unwrap();

        assert_eq!(app.visible.len(), 16);
        assert_eq!(app.visible[1].cell(0), Some("D-2401"));
        assert_eq!(app.visible[15].cell(0), Some("D-2415"));

        // Page 2: header + D-2416..=D-2430
        app.navigate_page(true).unwrap();
        app.refresh_widgets(&mut ui).unwrap();
        assert_eq!(app.visible.len(), 16);
        assert_eq!(app.visible[0].cell(0), Some("deal_id"));
        assert_eq!(app.visible[1].cell(0), Some("D-2416"));
        assert_eq!(app.visible[15].cell(0), Some("D-2430"));

        // Page 3: header + D-2431..=D-2445 (must not skip D-2431)
        app.navigate_page(true).unwrap();
        app.refresh_widgets(&mut ui).unwrap();
        assert_eq!(app.visible.len(), 16);
        assert_eq!(app.visible[0].cell(0), Some("deal_id"));
        assert_eq!(app.visible[1].cell(0), Some("D-2431"));
        assert_eq!(app.visible[15].cell(0), Some("D-2445"));

        // Previous page steps cleanly back to Page 2, then Page 1
        app.navigate_page(false).unwrap();
        app.refresh_widgets(&mut ui).unwrap();
        assert_eq!(app.visible[1].cell(0), Some("D-2416"));
        assert_eq!(app.visible[15].cell(0), Some("D-2430"));

        // Crossing Page 2 -> Page 3 with KeyDown("Down") from D-2430 reveals D-2431
        app.update(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.grid,
                row: 15,
                col: 0,
            },
        )
        .unwrap();
        app.update(
            &mut ui,
            UiEvent::KeyDown {
                widget_id: ids.grid,
                key: "Down".to_owned(),
                ctrl: false,
                shift: false,
                alt: false,
            },
        )
        .unwrap();
        assert_eq!(app.visible.len(), 16);
        assert_eq!(app.visible[0].cell(0), Some("deal_id"));
        assert_eq!(app.visible[1].cell(0), Some("D-2431"));
        assert_eq!(app.selected_cells(), vec![(1, 0)]);
        assert_eq!(
            ui.widget(ids.inspector).and_then(|s| s.text.as_deref()),
            Some("D-2431")
        );

        app.navigate_page(false).unwrap();
        app.navigate_page(false).unwrap();
        assert_eq!(app.page_start(), 0);
        assert_eq!(app.visible[1].cell(0), Some("D-2401"));
    }
}
