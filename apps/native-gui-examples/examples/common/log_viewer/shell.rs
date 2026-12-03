//! Native Log Viewer Application Shell (B-712).
//!
//! Provides a responsive, live-tailing log viewer with file chooser,
//! pause/resume, severity/literal filtering, color-coded clickable rows,
//! detail inspection, and clipboard copy.

use super::{Model, Nav, Severity, Worker};
use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, Color, ContainerDirection, FileChooserMode, GuiError, GuiResult, IconRole,
    LabelAlignment, Ui, UiEvent, WidgetId, WidgetKind,
};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Controls {
    pub window: WidgetId,
    pub file_chooser: WidgetId,
    pub pause_btn: WidgetId,
    pub start_btn: WidgetId,
    pub older_btn: WidgetId,
    pub newer_btn: WidgetId,
    pub tail_btn: WidgetId,
    pub filter_input: WidgetId,
    pub sev_all: WidgetId,
    pub sev_info: WidgetId,
    pub sev_warn: WidgetId,
    pub sev_error: WidgetId,
    pub rows: WidgetId,
    pub detail: WidgetId,
    pub copy_btn: WidgetId,
    pub reveal_btn: WidgetId,
    pub status: WidgetId,
}

pub struct LogViewerApp {
    pub controls: Option<Controls>,
    pub model: Model,
    pub worker: Option<Worker>,
    pub path: Option<PathBuf>,
    pub generation: u64,
    pub paused: bool,
    pub following_tail: bool,
    pub filter_text: String,
    pub filter_severity: Option<Severity>,
    row_widgets: Vec<RowWidget>,
    last_detail: Option<String>,
    last_status: Option<String>,
}

#[derive(Clone, Debug)]
struct RowWidget {
    row: WidgetId,
    severity_indicator: WidgetId,
    button: WidgetId,
    id: u64,
    visible: bool,
    rendered_text: String,
    rendered_severity: Severity,
    rendered_tooltip: String,
}

impl Default for LogViewerApp {
    fn default() -> Self {
        Self {
            controls: None,
            model: Model::new(1),
            worker: None,
            path: None,
            generation: 1,
            paused: false,
            following_tail: true,
            filter_text: String::new(),
            filter_severity: None,
            row_widgets: Vec::new(),
            last_detail: None,
            last_status: None,
        }
    }
}

fn child<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    kind: WidgetKind,
    name: &str,
) -> GuiResult<WidgetId> {
    let id = ui.create(kind, Some(name))?;
    ui.attach(parent, id)?;
    ui.set_accessible_name(id, name)?;
    Ok(id)
}

fn severity_color(severity: Severity) -> Color {
    match severity {
        Severity::Info => Color::rgb(226, 239, 255),
        Severity::Warn => Color::rgb(255, 244, 199),
        Severity::Error => Color::rgb(255, 224, 224),
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn reveal_in_os_unsupported(_path: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Revealing files in a host file manager is not supported in the browser",
    ))
}

fn reveal_in_os(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        open::that(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        reveal_in_os_unsupported(path)
    }
}

fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Info => "[INFO]",
        Severity::Warn => "[WARN]",
        Severity::Error => "[ERROR]",
    }
}

fn format_row_button_text(entry: &super::Entry) -> (&'static str, String) {
    let label = severity_label(entry.severity);
    let first_line = entry.text.lines().next().unwrap_or("");
    let message = first_line
        .strip_prefix(label)
        .unwrap_or(first_line)
        .trim_start();
    (label, format!("#{:04}  {:<7} {message}", entry.id, label))
}

impl LogViewerApp {
    pub fn with_file(path: Option<PathBuf>) -> Self {
        Self {
            path,
            ..Self::default()
        }
    }

    pub fn row_widget_for_entry(&self, entry_id: u64) -> Option<WidgetId> {
        self.row_widgets
            .iter()
            .find_map(|rw| (rw.id == entry_id && rw.visible).then_some(rw.button))
    }

    /// Folder handed to the desktop file browser by Reveal (never the log contents).
    pub fn reveal_path(&self) -> Option<PathBuf> {
        self.path
            .as_ref()
            .map(|p| p.parent().unwrap_or(p).to_path_buf())
    }

    fn set_status_text<B: Backend>(&mut self, ui: &mut Ui<B>, text: &str) -> GuiResult<()> {
        let Some(c) = self.controls else {
            return Ok(());
        };
        if self.last_status.as_deref() == Some(text) {
            return Ok(());
        }
        ui.set_text(c.status, text)?;
        self.last_status = Some(text.to_owned());
        Ok(())
    }

    fn reveal_with<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        opener: fn(&std::path::Path) -> std::io::Result<()>,
    ) -> GuiResult<()> {
        if self.controls.is_none() {
            return Ok(());
        }
        if let Some(path) = self.reveal_path() {
            if let Err(e) = opener(&path) {
                self.set_status_text(ui, &e.to_string())?;
            }
        } else {
            self.set_status_text(ui, "Open a log file before revealing it")?;
        }
        Ok(())
    }

    pub fn open_file<B: Backend>(&mut self, ui: &mut Ui<B>, path: PathBuf) -> GuiResult<()> {
        self.generation += 1;
        let _ = self.model.change_source(self.generation);
        if let Some(old_worker) = self.worker.take() {
            old_worker.cancel();
        }

        match Worker::spawn(path.clone(), self.generation, Duration::from_millis(50)) {
            Ok(worker) => {
                self.worker = Some(worker);
                self.path = Some(path.clone());
                self.paused = false;
                self.following_tail = true;
                if let Some(c) = self.controls {
                    ui.set_text(c.pause_btn, "Pause")?;
                    ui.set_icon(c.pause_btn, Some(IconRole::Stop))?;
                    self.set_status_text(ui, &format!("Tailing {}", path.display()))?;
                }
            }
            Err(err) => {
                if self.controls.is_some() {
                    self.set_status_text(ui, &format!("Failed to open {}: {err}", path.display()))?;
                }
            }
        }
        self.refresh_views(ui)?;
        Ok(())
    }

    /// Re-window the open file by seeking; never loads the whole file.
    pub fn navigate<B: Backend>(&mut self, ui: &mut Ui<B>, nav: Nav) -> GuiResult<()> {
        if let Some(ref worker) = self.worker {
            worker.navigate(nav);
            self.following_tail = nav == Nav::FollowTail;
            if self.following_tail {
                self.paused = false;
                worker.pause(false);
                if let Some(c) = self.controls {
                    ui.set_text(c.pause_btn, "Pause")?;
                    ui.set_icon(c.pause_btn, Some(IconRole::Stop))?;
                }
            }
        }
        self.refresh_views(ui)
    }

    pub fn poll_incoming<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let mut changed = false;
        if let Some(ref worker) = self.worker {
            changed = worker.drain(&mut self.model, super::QUEUED_FRAMES) > 0;
            self.following_tail = worker.status().window.following;
        }
        if changed {
            self.refresh_views(ui)?;
        }
        Ok(())
    }

    pub fn refresh_views<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(c) = self.controls else {
            return Ok(());
        };
        let visible_ids = self.model.visible_ids();
        let visible_count = visible_ids.len();
        let mut rows_iter = self.model.rows().iter();
        let mut entries = Vec::with_capacity(visible_count);
        for &id in visible_ids {
            if let Some(entry) = rows_iter.find(|entry| entry.id == id) {
                entries.push(entry);
            }
        }
        let mut display_errors = 0usize;
        for (i, entry) in entries.iter().enumerate() {
            if i < self.row_widgets.len() {
                let row_item = &mut self.row_widgets[i];
                if row_item.id != entry.id {
                    let (label, button_text) = format_row_button_text(entry);
                    row_item.id = entry.id;
                    if row_item.rendered_text != button_text {
                        if ui.set_text(row_item.button, &button_text).is_err() {
                            display_errors += 1;
                            let fallback =
                                format!("#{:04}  {:<7} [Display error]", entry.id, label);
                            let _ = ui.set_text(row_item.button, &fallback);
                            row_item.rendered_text = fallback;
                        } else {
                            row_item.rendered_text.clear();
                            row_item.rendered_text.push_str(&button_text);
                        }
                    }
                    if row_item.rendered_severity != entry.severity {
                        ui.set_background_color(
                            row_item.severity_indicator,
                            severity_color(entry.severity),
                        )?;
                        row_item.rendered_severity = entry.severity;
                    }
                }
                if row_item.rendered_tooltip != entry.text {
                    if ui.set_tooltip(row_item.button, &entry.text).is_err() {
                        let _ = ui.set_tooltip(row_item.button, "");
                        row_item.rendered_tooltip.clear();
                    } else {
                        row_item.rendered_tooltip.clear();
                        row_item.rendered_tooltip.push_str(&entry.text);
                    }
                }
                if !row_item.visible {
                    ui.show(row_item.row)?;
                    row_item.visible = true;
                }
            } else {
                let (label, button_text) = format_row_button_text(entry);
                // Build and populate the row before attaching it to `c.rows` so
                // native backends do not re-layout the entire scroll list for
                // every child property setup (B-1742).
                let row_name = format!("Log entry row {}", entry.id);
                let row = ui.create(WidgetKind::Container, Some(&row_name))?;
                ui.set_accessible_name(row, &row_name)?;
                ui.set_container_direction(row, ContainerDirection::Horizontal)?;
                ui.set_container_gap(row, 8)?;
                ui.set_size(row, 918, ENTRY_ROW_HEIGHT)?;

                let severity_indicator =
                    child(ui, row, WidgetKind::Container, &format!("{label} severity"))?;
                ui.set_size(severity_indicator, 10, ENTRY_ROW_HEIGHT)?;
                ui.set_background_color(severity_indicator, severity_color(entry.severity))?;

                let name = format!("Log entry {}", entry.id);
                let button = child(ui, row, WidgetKind::Button, &name)?;
                let rendered_text = if ui.set_text(button, &button_text).is_err() {
                    display_errors += 1;
                    let fallback = format!("#{:04}  {:<7} [Display error]", entry.id, label);
                    let _ = ui.set_text(button, &fallback);
                    fallback
                } else {
                    button_text
                };
                ui.set_size(button, 900, ENTRY_ROW_HEIGHT)?;
                ui.set_label_alignment(button, LabelAlignment::Left)?;
                let rendered_tooltip = if ui.set_tooltip(button, &entry.text).is_err() {
                    let _ = ui.set_tooltip(button, "");
                    String::new()
                } else {
                    entry.text.clone()
                };
                ui.attach(c.rows, row)?;
                self.row_widgets.push(RowWidget {
                    row,
                    severity_indicator,
                    button,
                    id: entry.id,
                    visible: true,
                    rendered_text,
                    rendered_severity: entry.severity,
                    rendered_tooltip,
                });
            }
        }

        for row_item in self.row_widgets[entries.len()..].iter_mut().rev() {
            if row_item.visible {
                ui.hide(row_item.row)?;
                row_item.visible = false;
            }
        }
        // Update detail view if an entry is selected and currently visible
        if let Some(entry) = self.model.selected_visible() {
            if self.last_detail.as_deref() != Some(entry.text.as_str()) {
                if ui.set_text(c.detail, &entry.text).is_err() {
                    display_errors += 1;
                    let fallback =
                        "[Entry details could not be displayed due to invalid characters]";
                    let _ = ui.set_text(c.detail, fallback);
                    self.last_detail = Some(fallback.to_owned());
                } else {
                    self.last_detail = Some(entry.text.clone());
                }
            }
        } else {
            let empty_detail = "Select a log entry to view full multiline details";
            if self.last_detail.as_deref() != Some(empty_detail) {
                ui.set_text(c.detail, empty_detail)?;
                self.last_detail = Some(empty_detail.to_owned());
            }
        }

        // Update status bar
        let file_name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "No file open".into());

        let window = self
            .worker
            .as_ref()
            .map(|worker| worker.status().window)
            .unwrap_or_default();
        let mode = if window.following {
            "following tail"
        } else {
            "browsing"
        };
        let mut status_str = format!(
            "{} | {} bytes, window {}..{} ({mode}) | {} entries ({} visible; filter applies to loaded window) | {} evicted, {} dropped",
            file_name,
            window.file_len,
            window.start,
            window.end,
            self.model.rows().len(),
            visible_count,
            self.model.counters.evicted,
            self.model.counters.queue_dropped
        );
        if display_errors > 0 {
            status_str.push_str(&format!(
                " | {display_errors} line(s) could not be displayed"
            ));
        }
        if self.set_status_text(ui, &status_str).is_err() {
            let _ = self.set_status_text(ui, "Status: file details displayed with warnings");
        }

        Ok(())
    }
}

/// Height of one log entry row. Native buttons need about 34 px on GTK, so a
/// shorter row would clip the entry button's bottom border there.
const ENTRY_ROW_HEIGHT: i32 = 34;
/// Gap between log entry rows.
const ENTRY_ROW_GAP: i32 = 2;
/// Whole entry rows the list shows without scrolling.
const VISIBLE_ENTRY_ROWS: i32 = 12;
/// List viewport height: [`VISIBLE_ENTRY_ROWS`] rows and the gaps between them.
const LIST_HEIGHT: i32 =
    VISIBLE_ENTRY_ROWS * ENTRY_ROW_HEIGHT + (VISIBLE_ENTRY_ROWS - 1) * ENTRY_ROW_GAP;

impl<B: Backend> App<B> for LogViewerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Log Viewer"))?;
        ui.set_size(window, 960, 820)?;

        let root = child(ui, window, WidgetKind::Container, "Root")?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 8)?;
        ui.set_container_padding(root, 12)?;

        let heading = child(ui, root, WidgetKind::Container, "Heading")?;
        ui.set_container_direction(heading, ContainerDirection::Horizontal)?;
        ui.set_container_gap(heading, 12)?;
        child(ui, heading, WidgetKind::Label, "LOG VIEWER")?;
        child(
            ui,
            heading,
            WidgetKind::Label,
            "Follow a live file, filter events, and inspect details",
        )?;

        let toolbar = child(ui, root, WidgetKind::Container, "Actions")?;
        ui.set_container_direction(toolbar, ContainerDirection::Horizontal)?;
        ui.set_container_gap(toolbar, 8)?;

        let file_chooser = child(ui, toolbar, WidgetKind::FileChooserDialog, "Open Log File")?;
        ui.set_file_chooser_mode(file_chooser, FileChooserMode::OpenFile)?;
        match ui.set_file_drop_target(window, true) {
            Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
            Err(e) => return Err(e),
        }
        let reveal_btn = child(ui, toolbar, WidgetKind::Button, "Reveal log file")?;
        ui.set_size(file_chooser, 180, 32)?;
        ui.set_size(reveal_btn, 180, 32)?;
        ui.set_icon(file_chooser, Some(IconRole::Open))?;
        ui.set_icon(reveal_btn, Some(IconRole::Folder))?;
        ui.set_tooltip(file_chooser, "Choose a log file to follow")?;

        let pause_btn = child(ui, toolbar, WidgetKind::Button, "Pause")?;
        ui.set_size(pause_btn, 104, 32)?;
        ui.set_icon(pause_btn, Some(IconRole::Stop))?;
        ui.set_tooltip(pause_btn, "Pause or resume the live tail")?;

        let nav_button = |ui: &mut Ui<B>, name: &str, tip: &str| -> GuiResult<WidgetId> {
            let id = child(ui, toolbar, WidgetKind::Button, name)?;
            ui.set_size(id, 96, 32)?;
            ui.set_tooltip(id, tip)?;
            Ok(id)
        };
        let start_btn = nav_button(ui, "Start", "Show the first lines of the file")?;
        let older_btn = nav_button(ui, "Older", "Show the page before this window")?;
        let newer_btn = nav_button(ui, "Newer", "Show the page after this window")?;
        let tail_btn = nav_button(ui, "Tail", "Jump to the end and follow new lines")?;

        let filters = child(ui, root, WidgetKind::Container, "Filters")?;
        ui.set_container_direction(filters, ContainerDirection::Horizontal)?;
        ui.set_container_gap(filters, 8)?;
        child(ui, filters, WidgetKind::Label, "SEVERITY")?;

        let sev_all = child(ui, filters, WidgetKind::Button, "All")?;
        let sev_info = child(ui, filters, WidgetKind::Button, "Info")?;
        let sev_warn = child(ui, filters, WidgetKind::Button, "Warn")?;
        let sev_error = child(ui, filters, WidgetKind::Button, "Error")?;
        for button in [sev_all, sev_info, sev_warn, sev_error] {
            ui.set_size(button, 76, 32)?;
        }
        ui.set_icon(sev_all, Some(IconRole::ListBulleted))?;
        ui.set_icon(sev_info, Some(IconRole::Information))?;
        ui.set_icon(sev_warn, Some(IconRole::Warning))?;
        ui.set_icon(sev_error, Some(IconRole::Error))?;

        let filter_input = child(ui, filters, WidgetKind::TextInput, "")?;
        ui.set_accessible_name(filter_input, "Filter log messages")?;
        ui.set_placeholder_text(filter_input, "Filter log messages...")?;
        ui.set_size(filter_input, 260, 32)?;

        // Main content
        let split = child(ui, root, WidgetKind::Container, "Content")?;
        ui.set_container_direction(split, ContainerDirection::Vertical)?;
        ui.set_container_gap(split, 8)?;

        child(ui, split, WidgetKind::Label, "LIVE LOG")?;
        let rows = child(ui, split, WidgetKind::Container, "Log entries")?;
        ui.set_container_direction(rows, ContainerDirection::Vertical)?;
        ui.set_container_gap(rows, ENTRY_ROW_GAP)?;
        ui.set_container_scroll(rows, true, false)?;
        ui.set_size(rows, 936, LIST_HEIGHT)?;

        let detail_header = child(ui, split, WidgetKind::Container, "DetailHeader")?;
        ui.set_container_direction(detail_header, ContainerDirection::Horizontal)?;
        ui.set_container_gap(detail_header, 8)?;
        child(ui, detail_header, WidgetKind::Label, "ENTRY DETAILS")?;
        let copy_btn = child(ui, detail_header, WidgetKind::Button, "Copy")?;
        ui.set_size(copy_btn, 104, ENTRY_ROW_HEIGHT)?;
        ui.set_icon(copy_btn, Some(IconRole::Copy))?;
        ui.set_tooltip(copy_btn, "Copy the selected entry details")?;

        let detail = child(ui, split, WidgetKind::TextArea, "")?;
        ui.set_size(detail, 936, 140)?;

        // Status bar
        let status = child(
            ui,
            root,
            WidgetKind::Label,
            "Ready. Open a log file to begin.",
        )?;
        ui.set_size(status, 936, 24)?;

        let controls = Controls {
            window,
            file_chooser,
            pause_btn,
            start_btn,
            older_btn,
            newer_btn,
            tail_btn,
            filter_input,
            sev_all,
            sev_info,
            sev_warn,
            sev_error,
            rows,
            detail,
            copy_btn,
            reveal_btn,
            status,
        };
        self.controls = Some(controls);

        if let Some(ref path) = self.path.clone() {
            self.open_file(ui, path.clone())?;
        }

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(c) = self.controls else {
            return Ok(AppFlow::Continue);
        };

        // Poll background tail worker for newly arrived logs
        self.poll_incoming(ui)?;

        match event {
            UiEvent::FilesDropped { widget_id, paths } if widget_id == c.window => {
                if paths.len() == 1 && std::path::Path::new(&paths[0]).is_file() {
                    self.open_file(ui, PathBuf::from(&paths[0]))?;
                } else {
                    self.set_status_text(ui, "Drop one existing log file")?;
                }
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.reveal_btn => {
                self.reveal_with(ui, reveal_in_os)?;
                Ok(AppFlow::Continue)
            }

            UiEvent::CloseRequested { .. } => Ok(AppFlow::Exit),
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(ref path_str),
                ..
            } if widget_id == c.file_chooser => {
                self.open_file(ui, PathBuf::from(path_str))?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.pause_btn => {
                self.paused = !self.paused;
                if let Some(ref w) = self.worker {
                    w.pause(self.paused);
                }
                let (label, icon) = if self.paused {
                    ("Resume", IconRole::Play)
                } else {
                    ("Pause", IconRole::Stop)
                };
                ui.set_text(c.pause_btn, label)?;
                ui.set_icon(c.pause_btn, Some(icon))?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id }
                if [c.start_btn, c.older_btn, c.newer_btn, c.tail_btn].contains(&widget_id) =>
            {
                let nav = if widget_id == c.start_btn {
                    Nav::Start
                } else if widget_id == c.older_btn {
                    Nav::Older
                } else if widget_id == c.newer_btn {
                    Nav::Newer
                } else {
                    Nav::FollowTail
                };
                self.navigate(ui, nav)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.copy_btn => {
                ui.copy_to_clipboard(c.detail)?;
                self.set_status_text(ui, "Copied entry details to clipboard")?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.sev_all => {
                self.filter_severity = None;
                let _ = self.model.set_filter(&self.filter_text, None);
                self.refresh_views(ui)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.sev_info => {
                self.filter_severity = Some(Severity::Info);
                let _ = self
                    .model
                    .set_filter(&self.filter_text, Some(Severity::Info));
                self.refresh_views(ui)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.sev_warn => {
                self.filter_severity = Some(Severity::Warn);
                let _ = self
                    .model
                    .set_filter(&self.filter_text, Some(Severity::Warn));
                self.refresh_views(ui)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } if widget_id == c.sev_error => {
                self.filter_severity = Some(Severity::Error);
                let _ = self
                    .model
                    .set_filter(&self.filter_text, Some(Severity::Error));
                self.refresh_views(ui)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == c.filter_input => {
                self.filter_text = text;
                let _ = self
                    .model
                    .set_filter(&self.filter_text, self.filter_severity);
                self.refresh_views(ui)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } if widget_id == c.rows => {
                let _ = self.model.select_visible(index);
                self.refresh_views(ui)?;
                Ok(AppFlow::Continue)
            }
            UiEvent::Clicked { widget_id } => {
                if let Some(index) = self
                    .row_widgets
                    .iter()
                    .filter(|rw| rw.visible)
                    .position(|rw| rw.button == widget_id)
                {
                    self.model
                        .select_visible(Some(index))
                        .map_err(|error| GuiError::Backend(error.to_string()))?;
                    self.refresh_views(ui)?;
                }
                Ok(AppFlow::Continue)
            }
            _ => Ok(AppFlow::Continue),
        }
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    #[test]
    fn file_drop_opens_log_and_reveal_tracks_its_parent() {
        let root = std::env::temp_dir().join(format!("suite-log-drop-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("log é.txt");
        std::fs::write(&path, "INFO started\n").unwrap();
        let mut app = LogViewerApp::default();
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let c = app.controls.unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: c.reveal_btn,
            },
        )
        .unwrap();
        assert!(ui
            .widget(c.status)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("Open a log"));
        app.update(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: c.window,
                paths: vec![path.to_string_lossy().into()],
            },
        )
        .unwrap();
        assert_eq!(app.path.as_ref(), Some(&path));
        assert_eq!(app.reveal_path(), Some(root.clone()));
        app.update(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: c.window,
                paths: vec![root.to_string_lossy().into()],
            },
        )
        .unwrap();
        assert_eq!(app.path.as_ref(), Some(&path));
        if let Some(worker) = app.worker.take() {
            worker.cancel();
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn file_with_embedded_nul_keeps_running_and_displays_symbol() {
        let root = std::env::temp_dir().join(format!("suite-log-nul-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("nul_test.log");
        std::fs::write(
            &path,
            "INFO startup\nERROR line\x00with\x00nul\nINFO shutdown\n",
        )
        .unwrap();
        let mut app = LogViewerApp::with_file(Some(path.clone()));
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let c = app.controls.unwrap();

        // Wait until all 3 rows are polled and rendered
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while app.model.rows().len() < 3 && std::time::Instant::now() < deadline {
            app.poll_incoming(&mut ui).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.model.rows().len(), 3);
        let nul_row_id = app.model.rows()[1].id;
        let nul_row_text = app.model.rows()[1].text.clone();
        assert_eq!(nul_row_text, "ERROR line\u{2400}with\u{2400}nul");

        // Clear filter / click All (which re-renders views as in F-07)
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: c.sev_all,
            },
        )
        .unwrap();

        // Check row widget button text has visible symbol and no NUL
        let btn = app.row_widget_for_entry(nul_row_id).expect("row widget");
        let btn_text = ui.widget(btn).unwrap().text.as_deref().unwrap();
        assert!(
            btn_text.contains('\u{2400}'),
            "button text should contain visible symbol ␀: {btn_text}"
        );
        assert!(
            !btn_text.contains('\0'),
            "button text must not contain NUL byte"
        );

        let status = ui.widget(c.status).unwrap().text.as_deref().unwrap();
        assert!(status.contains("3 entries"));

        if let Some(worker) = app.worker.take() {
            worker.cancel();
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn reveal_reports_unsupported_error_in_status() {
        let err = reveal_in_os_unsupported(std::path::Path::new("demo.log"))
            .expect_err("browser reveal must return Unsupported");
        assert_eq!(err.kind(), std::io::ErrorKind::Unsupported);

        let root = std::env::temp_dir().join(format!("suite-log-reveal-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("sample.log");
        std::fs::write(&path, "INFO ready\n").unwrap();

        let mut app = LogViewerApp::with_file(Some(path.clone()));
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let c = app.controls.unwrap();

        app.reveal_with(&mut ui, reveal_in_os_unsupported).unwrap();
        let status = ui.widget(c.status).unwrap().text.as_deref().unwrap();
        assert!(
            status.contains("not supported in the browser"),
            "unexpected reveal status: {status}"
        );

        if let Some(worker) = app.worker.take() {
            worker.cancel();
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn status_bar_cache_resyncs_after_copy_and_refresh() {
        let root = std::env::temp_dir().join(format!("suite-log-status-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("status_test.log");
        std::fs::write(&path, "INFO boot\nWARN slow disk\nERROR failed socket\n").unwrap();

        let mut app = LogViewerApp::with_file(Some(path.clone()));
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let c = app.controls.unwrap();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while app.model.rows().len() < 3 && std::time::Instant::now() < deadline {
            app.poll_incoming(&mut ui).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.model.rows().len(), 3);
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: c.sev_all,
            },
        )
        .unwrap();

        let initial_status = ui
            .widget(c.status)
            .unwrap()
            .text
            .as_deref()
            .unwrap()
            .to_owned();
        assert!(
            initial_status.contains("3 entries"),
            "unexpected initial status: {initial_status}"
        );
        assert_eq!(app.last_status.as_deref(), Some(initial_status.as_str()));

        // Clicking Copy updates status outside `refresh_views` via `set_status_text`.
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: c.copy_btn,
            },
        )
        .unwrap();
        let after_copy = ui
            .widget(c.status)
            .unwrap()
            .text
            .as_deref()
            .unwrap()
            .to_owned();
        assert_ne!(after_copy, initial_status);
        assert_eq!(app.last_status.as_deref(), Some(after_copy.as_str()));

        // Clicking All produces the exact same summary text as `initial_status`;
        // `refresh_views` must still rewrite `c.status` rather than skipping on a stale cache.
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: c.sev_all,
            },
        )
        .unwrap();
        let after_refresh = ui
            .widget(c.status)
            .unwrap()
            .text
            .as_deref()
            .unwrap()
            .to_owned();
        assert_eq!(after_refresh, initial_status);
        assert_eq!(app.last_status.as_deref(), Some(initial_status.as_str()));

        if let Some(worker) = app.worker.take() {
            worker.cancel();
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
