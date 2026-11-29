//! Shared MarkPad application shell (MD-006, backlog B-801; PRD `docs/prds/prd-markpad.md`).
//!
//! Backend-agnostic application shell for the live Markdown word processor:
//!
//! - App state: document content, file path, is_dirty, word count, cursor pos,
//!   active styling runs, recent files, theme mode, and close guard.
//! - Menus: File (New, Open, Save, Save As, Exit), Edit (Undo, Redo, Cut, Copy, Paste,
//!   Select All), Format (Bold, Italic, Strikethrough, Code, Heading 1-3),
//!   Insert (Link, Image, Table, Rule), View (Theme Toggle, Word Wrap), Help (About).
//! - Toolbar with ArtProvider icons matching actions.
//! - RichText widget (`WidgetKind::RichText`) for the editor view with status bar below.
//! - Close guard to intercept unsaved changes before exiting.
//! - Drag & drop handling for images, markdown documents, links, and text.
//! - Theme switching (light / dark / follow-system).
//! - Word-processor commands: Find / Replace / Go to Line bars, a heading
//!   outline, list continuation and nesting, table row/column helpers,
//!   HTML export / copy / print-through-browser, pasted screenshots, zoom,
//!   native spell checking where the control has it, autosave, caret
//!   restore, and reload when the file changes on disk.

#![allow(dead_code)]

#[path = "markdown_core.rs"]
pub mod markdown_core;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use native_gui::app::{App, AppFlow};
use native_gui::artprov::IconRole;
use native_gui::file_dialog::FileDialog;
use native_gui::theme::{Theme, ThemeMode};
use native_gui::toolbar::{ToolDisplay, ToolId, ToolSpec, ToolbarItem};
use native_gui::widgets::{Color, ContainerDirection, TextRun, TextStyle};
use native_gui::{
    Backend, FileChooserMode, GuiError, GuiResult, MenuId, MenuItemId, TimerId, TimerSpec, Ui,
    UiEvent, WidgetId, WidgetKind,
};

use markdown_core::{
    html_document, is_markdown_file, pasted_image_path, Document, DropPayload, InlineFormat,
    LinePrefix, OutlineEntry, Role, Span, Stats,
};

// ---------------------------------------------------------------------------
// Tool IDs
// ---------------------------------------------------------------------------

pub const TOOL_NEW: ToolId = ToolId(1);
pub const TOOL_OPEN: ToolId = ToolId(2);
pub const TOOL_SAVE: ToolId = ToolId(3);
pub const TOOL_UNDO: ToolId = ToolId(4);
pub const TOOL_REDO: ToolId = ToolId(5);

pub const TOOL_BOLD: ToolId = ToolId(10);
pub const TOOL_ITALIC: ToolId = ToolId(11);
pub const TOOL_STRIKE: ToolId = ToolId(12);
pub const TOOL_CODE: ToolId = ToolId(13);

pub const TOOL_H1: ToolId = ToolId(21);
pub const TOOL_H2: ToolId = ToolId(22);
pub const TOOL_H3: ToolId = ToolId(23);

pub const TOOL_BULLET: ToolId = ToolId(31);
pub const TOOL_NUMBERED: ToolId = ToolId(32);
pub const TOOL_TASK: ToolId = ToolId(33);
pub const TOOL_QUOTE: ToolId = ToolId(34);

pub const TOOL_LINK: ToolId = ToolId(41);
pub const TOOL_IMAGE: ToolId = ToolId(42);
pub const TOOL_TABLE: ToolId = ToolId(43);
pub const TOOL_RULE: ToolId = ToolId(44);

pub const TOOL_THEME: ToolId = ToolId(50);

// ---------------------------------------------------------------------------
// Recent files list
// ---------------------------------------------------------------------------

pub const MAX_RECENT_FILES: usize = 10;

/// Recent-files (MRU) list with versioned JSON persistence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentFiles {
    files: Vec<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RecentFilesSchema {
    version: u32,
    files: Vec<String>,
}

impl RecentFiles {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn record(&mut self, path: &Path) {
        let path = path.to_path_buf();
        self.files.retain(|p| p != &path);
        self.files.insert(0, path);
        self.files.truncate(MAX_RECENT_FILES);
    }

    pub fn remove(&mut self, path: &Path) {
        self.files.retain(|p| p != path);
    }

    pub fn clear(&mut self) {
        self.files.clear();
    }

    pub fn default_path(data_dir: &Path) -> PathBuf {
        data_dir
            .join("native-gui")
            .join("markdown_editor")
            .join("recent.json")
    }

    pub fn load(file: &Path) -> Self {
        let json = match fs::read_to_string(file) {
            Ok(json) => json,
            Err(_) => return Self::default(),
        };
        match serde_json::from_str::<RecentFilesSchema>(&json) {
            Ok(schema) if schema.version == 1 => Self {
                files: schema
                    .files
                    .into_iter()
                    .take(MAX_RECENT_FILES)
                    .map(PathBuf::from)
                    .collect(),
            },
            _ => Self::default(),
        }
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let schema = RecentFilesSchema {
            version: 1,
            files: self.files.iter().map(|p| p.display().to_string()).collect(),
        };
        let json = serde_json::to_string_pretty(&schema).map_err(io::Error::other)?;
        fs::write(file, json)
    }
}

// ---------------------------------------------------------------------------
// Caret session (restore the caret when a file is reopened)
// ---------------------------------------------------------------------------

/// Most files remembered by [`CaretSession`].
pub const MAX_CARET_ENTRIES: usize = 100;

/// Last caret byte offset per file path, persisted as versioned JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaretSession {
    version: u32,
    /// Path → (caret byte offset, recency stamp).
    carets: BTreeMap<String, (usize, u64)>,
}

impl CaretSession {
    pub fn default_path(data_dir: &Path) -> PathBuf {
        data_dir
            .join("native-gui")
            .join("markdown_editor")
            .join("carets.json")
    }

    pub fn load(file: &Path) -> Self {
        fs::read_to_string(file)
            .ok()
            .and_then(|json| serde_json::from_str::<Self>(&json).ok())
            .filter(|session| session.version == 1)
            .unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut copy = self.clone();
        copy.version = 1;
        fs::write(
            file,
            serde_json::to_string_pretty(&copy).map_err(io::Error::other)?,
        )
    }

    pub fn caret(&self, path: &Path) -> Option<usize> {
        self.carets
            .get(&path.display().to_string())
            .map(|(c, _)| *c)
    }

    pub fn record(&mut self, path: &Path, caret: usize) {
        let stamp = self.carets.values().map(|(_, s)| *s).max().unwrap_or(0) + 1;
        self.carets
            .insert(path.display().to_string(), (caret, stamp));
        while self.carets.len() > MAX_CARET_ENTRIES {
            let oldest = self
                .carets
                .iter()
                .min_by_key(|(_, (_, s))| *s)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(key) => self.carets.remove(&key),
                None => break,
            };
        }
    }
}

// ---------------------------------------------------------------------------
// Spans to TextRuns conversion
// ---------------------------------------------------------------------------

/// Maps semantic [`Span`]s into presentation [`TextRun`]s resolved for `mode`.
pub fn spans_to_text_runs(spans: &[Span], mode: ThemeMode) -> Vec<TextRun> {
    let colors = match mode {
        ThemeMode::Light => Theme::light().colors,
        ThemeMode::Dark => Theme::dark().colors,
    };
    let (table_head_bg, table_even_bg, table_odd_bg, table_pipe_fg) = match mode {
        ThemeMode::Light => (
            Color::rgb(220, 230, 245),
            Color::rgb(245, 247, 251),
            Color::rgb(234, 240, 249),
            Color::rgb(122, 136, 156),
        ),
        ThemeMode::Dark => (
            Color::rgb(46, 56, 72),
            Color::rgb(33, 38, 46),
            Color::rgb(41, 47, 58),
            Color::rgb(112, 126, 148),
        ),
    };
    let table_ranges: Vec<std::ops::Range<usize>> = spans
        .iter()
        .filter(|s| matches!(s.role, Role::Table))
        .map(|s| s.range.clone())
        .collect();
    let table_head_ranges: Vec<std::ops::Range<usize>> = spans
        .iter()
        .filter(|s| matches!(s.role, Role::TableHead))
        .map(|s| s.range.clone())
        .collect();
    let mut table_row_bands: Vec<(std::ops::Range<usize>, Color)> = Vec::new();
    let mut row_index_in_table = 0usize;
    let mut prev_table_end = 0usize;
    for s in spans {
        if matches!(s.role, Role::TableRow) {
            if s.range.start >= prev_table_end {
                let table_end = table_ranges
                    .iter()
                    .find(|r| r.start <= s.range.start && s.range.end <= r.end)
                    .map_or(s.range.end, |r| r.end);
                prev_table_end = table_end;
                row_index_in_table = 0;
            }
            let bg = if row_index_in_table.is_multiple_of(2) {
                table_even_bg
            } else {
                table_odd_bg
            };
            row_index_in_table += 1;
            table_row_bands.push((s.range.clone(), bg));
        }
    }

    let row_bg_for = |range: &std::ops::Range<usize>| -> Color {
        table_row_bands
            .iter()
            .find(|(r, _)| r.start <= range.start && range.end <= r.end)
            .map_or(table_even_bg, |(_, bg)| *bg)
    };

    spans
        .iter()
        .map(|span| {
            let style = match &span.role {
                Role::Heading(level) => {
                    let scale = match level {
                        1 => 1.75,
                        2 => 1.4,
                        3 => 1.2,
                        _ => 1.1,
                    };
                    TextStyle::new()
                        .bold(true)
                        .scale(scale)
                        .fg_color(colors.text)
                }
                Role::Emphasis => TextStyle::new().italic(true),
                Role::Strong => TextStyle::new().bold(true),
                Role::Strikethrough => TextStyle::new().strikethrough(true),
                Role::InlineCode => TextStyle::new().monospace(true).bg_color(match mode {
                    ThemeMode::Light => Color::rgb(240, 240, 240),
                    ThemeMode::Dark => Color::rgb(45, 45, 45),
                }),
                Role::CodeBlock => TextStyle::new().monospace(true).bg_color(match mode {
                    ThemeMode::Light => Color::rgb(245, 245, 245),
                    ThemeMode::Dark => Color::rgb(40, 40, 40),
                }),
                Role::Quote => TextStyle::new()
                    .paragraph_indent(1)
                    .fg_color(colors.text_muted),
                Role::Link { url } => TextStyle::new()
                    .underline(true)
                    .fg_color(colors.accent)
                    .link(url),
                Role::Image { url } => TextStyle::new()
                    .underline(true)
                    .fg_color(colors.accent)
                    .link(url),
                Role::Rule => TextStyle::new().dimmed(true),
                Role::Table => TextStyle::new()
                    .monospace(true)
                    .fg_color(colors.text)
                    .bg_color(table_even_bg),
                Role::TableHead => TextStyle::new()
                    .bold(true)
                    .monospace(true)
                    .fg_color(colors.text)
                    .bg_color(table_head_bg),
                Role::TableRow => TextStyle::new()
                    .monospace(true)
                    .fg_color(colors.text)
                    .bg_color(row_bg_for(&span.range)),
                Role::Html => TextStyle::new().monospace(true).fg_color(colors.text_muted),
                Role::Marker | Role::ListMarker | Role::TaskMarker { .. } => {
                    let is_in_table = table_ranges
                        .iter()
                        .any(|r| r.start <= span.range.start && span.range.end <= r.end);
                    if is_in_table {
                        let in_head = table_head_ranges
                            .iter()
                            .any(|r| r.start <= span.range.start && span.range.end <= r.end);
                        let row_bg = if in_head {
                            table_head_bg
                        } else {
                            row_bg_for(&span.range)
                        };
                        let mut marker = TextStyle::new()
                            .monospace(true)
                            .dimmed(true)
                            .fg_color(table_pipe_fg)
                            .bg_color(row_bg);
                        if in_head {
                            marker = marker.bold(true);
                        }
                        marker
                    } else {
                        TextStyle::new()
                            .dimmed(true)
                            .scale(0.85)
                            .fg_color(match mode {
                                ThemeMode::Light => Color::rgb(130, 138, 148),
                                ThemeMode::Dark => Color::rgb(110, 118, 128),
                            })
                    }
                }
            };
            TextRun::new(span.range.clone(), style)
        })
        .collect()
}

/// Smallest and largest editor zoom factors.
pub const ZOOM_RANGE: (f32, f32) = (0.5, 3.0);

/// Scales `runs` by `zoom`: a document-wide base run carries the zoom and
/// every explicit run scale (headings, dimmed markers) is multiplied by it.
pub fn apply_zoom(runs: &mut Vec<TextRun>, zoom: f32, text_len: usize) {
    if (zoom - 1.0).abs() < f32::EPSILON {
        return;
    }
    for run in runs.iter_mut() {
        run.style.scale = Some(run.style.scale.unwrap_or(1.0) * zoom);
    }
    runs.insert(0, TextRun::new(0..text_len, TextStyle::new().scale(zoom)));
}

/// `N words · N chars · N min read`, plus the selected word count.
pub fn status_words_text(stats: &Stats) -> String {
    let mut text = format!(
        "{} words · {} chars · {} min read",
        stats.words, stats.chars, stats.reading_minutes
    );
    if stats.selected_words > 0 {
        text.push_str(&format!(" · {} selected", stats.selected_words));
    }
    text
}

fn autosave_label(on: bool) -> &'static str {
    if on {
        "Autosave: On"
    } else {
        "Autosave: Off"
    }
}

/// How often the editor checks the file on disk and considers autosaving.
pub const WATCH_INTERVAL: Duration = Duration::from_secs(2);
/// Quiet watch ticks (no edits) before a dirty, saved-before file autosaves.
pub const AUTOSAVE_IDLE_TICKS: u32 = 2;

/// Modification time and length of the file on disk, to notice outside edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskStamp {
    pub modified: Option<SystemTime>,
    pub len: u64,
}

impl DiskStamp {
    pub fn of(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

/// Opens a file with the OS default handler (the print path's browser).
pub type ExternalOpener = fn(&Path) -> io::Result<()>;

#[cfg(any(test, target_arch = "wasm32"))]
fn open_with_os_unsupported(_path: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "opening files with a host application is not supported in the browser",
    ))
}

fn open_with_os(path: &Path) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        open::that_detached(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        open_with_os_unsupported(path)
    }
}

// ---------------------------------------------------------------------------
// MarkPad Widget and Menu identifiers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkPadWidgets {
    pub window: WidgetId,
    pub container: WidgetId,
    pub toolbar: WidgetId,
    pub open_file_chooser: WidgetId,
    pub save_file_chooser: WidgetId,
    pub editor: WidgetId,
    pub status_bar: WidgetId,
    pub status_words: WidgetId,
    pub status_pos: WidgetId,
    pub status_dirty: WidgetId,
    pub status_msg: WidgetId,
    pub find_bar: WidgetId,
    pub find_input: WidgetId,
    pub replace_input: WidgetId,
    pub match_case: WidgetId,
    pub find_prev: WidgetId,
    pub find_next: WidgetId,
    pub replace_one: WidgetId,
    pub replace_all: WidgetId,
    pub find_close: WidgetId,
    pub goto_bar: WidgetId,
    pub goto_input: WidgetId,
    pub goto_button: WidgetId,
    pub goto_close: WidgetId,
    pub outline: WidgetId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkPadMenuItems {
    pub menu_bar: MenuId,
    pub file_menu: MenuId,
    pub edit_menu: MenuId,
    pub format_menu: MenuId,
    pub insert_menu: MenuId,
    pub view_menu: MenuId,
    pub help_menu: MenuId,

    // File
    pub item_new: MenuItemId,
    pub item_open: MenuItemId,
    pub item_save: MenuItemId,
    pub item_save_as: MenuItemId,
    pub item_export_html: MenuItemId,
    pub item_print: MenuItemId,
    pub item_autosave: MenuItemId,
    pub item_exit: MenuItemId,

    // Edit
    pub item_undo: MenuItemId,
    pub item_redo: MenuItemId,
    pub item_cut: MenuItemId,
    pub item_copy: MenuItemId,
    pub item_paste: MenuItemId,
    pub item_paste_image: MenuItemId,
    pub item_copy_html: MenuItemId,
    pub item_select_all: MenuItemId,
    pub item_find: MenuItemId,
    pub item_find_next: MenuItemId,
    pub item_find_prev: MenuItemId,
    pub item_replace: MenuItemId,
    pub item_goto: MenuItemId,

    // Format
    pub item_bold: MenuItemId,
    pub item_italic: MenuItemId,
    pub item_strikethrough: MenuItemId,
    pub item_code: MenuItemId,
    pub item_h1: MenuItemId,
    pub item_h2: MenuItemId,
    pub item_h3: MenuItemId,
    pub item_indent: MenuItemId,
    pub item_outdent: MenuItemId,

    // Insert
    pub item_link: MenuItemId,
    pub item_image: MenuItemId,
    pub item_table: MenuItemId,
    pub item_rule: MenuItemId,
    pub item_row_above: MenuItemId,
    pub item_row_below: MenuItemId,
    pub item_row_delete: MenuItemId,
    pub item_col_left: MenuItemId,
    pub item_col_right: MenuItemId,
    pub item_col_delete: MenuItemId,

    // View
    pub item_theme_toggle: MenuItemId,
    pub item_theme_system: MenuItemId,
    pub item_word_wrap: MenuItemId,
    pub item_outline: MenuItemId,
    pub item_zoom_in: MenuItemId,
    pub item_zoom_out: MenuItemId,
    pub item_zoom_reset: MenuItemId,
    pub item_spell_check: MenuItemId,

    // Help
    pub item_about: MenuItemId,
}

// ---------------------------------------------------------------------------
// MarkdownEditor Application State
// ---------------------------------------------------------------------------

/// Full application state and shell logic for MarkdownEditor.
pub struct MarkPad {
    pub doc: Document,
    pub active_runs: Vec<TextRun>,
    pub recent_files: RecentFiles,
    pub theme_mode: ThemeMode,
    pub follow_system_theme: bool,
    pub word_wrap: bool,
    pub close_guarded: bool,
    pub pending_close_token: Option<u64>,
    pub pending_new_token: Option<u64>,
    pub pending_open_token: Option<u64>,
    pub pending_open_file_token: Option<(u64, PathBuf)>,
    pub widgets: Option<MarkPadWidgets>,
    pub menu_items: Option<MarkPadMenuItems>,
    pub status_message: Option<String>,
    /// Editor zoom factor (session-level, 1.0 = 100 %).
    pub zoom: f32,
    pub spell_check: bool,
    pub outline_visible: bool,
    /// Headings shown in the outline.
    pub outline_entries: Vec<OutlineEntry>,
    /// Structure revision the outline was filled from.
    outline_revision: Option<u64>,
    pub find_visible: bool,
    pub goto_visible: bool,
    pub find_text: String,
    pub replace_text: String,
    pub find_match_case: bool,
    pub autosave: bool,
    pub watch_timer: Option<TimerId>,
    idle_ticks: u32,
    pub disk_stamp: Option<DiskStamp>,
    pub pending_reload_token: Option<u64>,
    pub pending_export_token: Option<u64>,
    pub caret_session: CaretSession,
    caret_session_file: Option<PathBuf>,
    /// Launches exported pages for printing; tests swap in a recorder.
    pub external_opener: ExternalOpener,
    /// A Shift+Tab key press waiting for the tab it may insert.
    shift_tab_pending: bool,
}

pub type MarkdownEditor = MarkPad;
pub type MarkdownEditorWidgets = MarkPadWidgets;
pub type MarkdownEditorMenuItems = MarkPadMenuItems;

impl Default for MarkPad {
    fn default() -> Self {
        Self::new()
    }
}

pub const SAMPLE_MARKDOWN: &str = "# Release Notes — Native GUI 1.0\n\n\
Welcome to **Native GUI**, the modern cross-platform GUI framework for Rust.\n\n\
## Live WYSIWYG Word Processor\n\n\
Markdown Editor renders your Markdown *live while you type* with real native controls:\n\
- **Win32** controls on Windows\n\
- **GTK4** widgets on Linux\n\
- **Cocoa / AppKit** on macOS\n\n\
### Supported Formatting\n\n\
- **Bold text**, *italic text*, and ~~strikethrough~~\n\
- Inline `code` and multi-line syntax blocks\n\
- Task lists with `- [x]` completion markers\n\
- [Documentation Links](https://github.com/chrisliebert/native-gui-rs) and image syntax\n\n\
> \"Cross-platform without compromise: native widgets, zero webview emulation.\"\n\n\
### Architecture Overview\n\n\
| Platform | Native Controls | Accessibility API |\n\
|----------|-----------------|-------------------|\n\
| macOS    | Cocoa / AppKit  | NSAccessibility   |\n\
| Windows  | Win32 Controls  | UI Automation     |\n\
| Linux    | GTK4            | AT-SPI            |\n\n\
```rust\n\
fn main() {\n\
    let app = MarkdownEditor::with_sample();\n\
    native_gui::app::run(\"Markdown Editor\", app).unwrap();\n\
}\n\
```\n\n\
---\n\
*Thank you for building native desktop software with Native GUI.*";

impl MarkPad {
    pub fn new() -> Self {
        Self::from_text("")
    }

    pub fn with_sample() -> Self {
        let mut app = Self::from_text(SAMPLE_MARKDOWN);
        app.status_message = Some("Sample document loaded — 89 words".to_owned());
        app
    }

    pub fn from_text(text: &str) -> Self {
        Self::with_document(Document::from_text(text), None)
    }

    pub fn from_file(path: &Path) -> io::Result<Self> {
        let doc = Document::open(path)?;
        let words = doc.stats().words;
        let filename = path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("document");
        let mut app = Self::with_document(doc, Some(format!("{filename} — {words} words")));
        app.disk_stamp = DiskStamp::of(path);
        Ok(app)
    }

    fn with_document(doc: Document, status_message: Option<String>) -> Self {
        let runs = spans_to_text_runs(&doc.spans(), ThemeMode::Light);
        Self {
            doc,
            active_runs: runs,
            recent_files: RecentFiles::default(),
            theme_mode: ThemeMode::Light,
            follow_system_theme: true,
            word_wrap: true,
            close_guarded: true,
            pending_close_token: None,
            pending_new_token: None,
            pending_open_token: None,
            pending_open_file_token: None,
            widgets: None,
            menu_items: None,
            status_message,
            zoom: 1.0,
            spell_check: true,
            outline_visible: false,
            outline_entries: Vec::new(),
            outline_revision: None,
            find_visible: false,
            goto_visible: false,
            find_text: String::new(),
            replace_text: String::new(),
            find_match_case: false,
            autosave: true,
            watch_timer: None,
            idle_ticks: 0,
            disk_stamp: None,
            pending_reload_token: None,
            pending_export_token: None,
            caret_session: CaretSession::default(),
            caret_session_file: None,
            external_opener: open_with_os,
            shift_tab_pending: false,
        }
    }

    pub fn text(&self) -> &str {
        self.doc.text()
    }

    pub fn path(&self) -> Option<&Path> {
        self.doc.path()
    }

    pub fn is_dirty(&self) -> bool {
        self.doc.is_dirty()
    }

    pub fn word_count(&self) -> usize {
        self.doc.stats().words
    }

    pub fn char_count(&self) -> usize {
        self.doc.stats().chars
    }

    pub fn cursor_pos(&self) -> (usize, usize) {
        let s = self.doc.stats();
        (s.line, s.column)
    }

    pub fn stats(&self) -> Stats {
        self.doc.stats()
    }

    pub fn active_runs(&self) -> &[TextRun] {
        &self.active_runs
    }

    pub fn recent_files(&self) -> &RecentFiles {
        &self.recent_files
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.theme_mode
    }

    pub fn follow_system_theme(&self) -> bool {
        self.follow_system_theme
    }

    pub fn word_wrap(&self) -> bool {
        self.word_wrap
    }

    pub fn is_close_guarded(&self) -> bool {
        self.close_guarded
    }

    /// Pure model edit helper: syncs typing into document and restyles runs.
    pub fn apply_widget_text_edit(&mut self, text: &str, sel: std::ops::Range<usize>) {
        self.doc.apply_widget_edit(text, sel);
        self.restyle();
    }

    /// Pure model formatting toggle: wraps selection and restyles.
    pub fn apply_formatting(&mut self, format: InlineFormat) {
        self.doc.toggle_inline(format);
        self.restyle();
    }

    /// Pure model heading command.
    pub fn apply_heading(&mut self, level: u8) {
        self.doc.set_heading(level);
        self.restyle();
    }

    /// Pure model line prefix command.
    pub fn apply_line_prefix(&mut self, prefix: LinePrefix) {
        self.doc.toggle_line_prefix(prefix);
        self.restyle();
    }

    /// Pure model drop translation.
    pub fn apply_drop_payload(&mut self, offset: usize, payload: &DropPayload) -> String {
        let s = self.doc.apply_drop(offset, payload);
        self.restyle();
        s
    }

    /// Default set of toolbar items using [`IconRole`] from ArtProvider.
    pub fn default_toolbar_items() -> Vec<ToolbarItem> {
        vec![
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_NEW, "New")
                    .with_icon(IconRole::New)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("New document (Ctrl+N)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_OPEN, "Open")
                    .with_icon(IconRole::Open)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Open document (Ctrl+O)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_SAVE, "Save")
                    .with_icon(IconRole::Save)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Save document (Ctrl+S)"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_UNDO, "Undo")
                    .with_icon(IconRole::Undo)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Undo (Ctrl+Z)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_REDO, "Redo")
                    .with_icon(IconRole::Redo)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Redo (Ctrl+Y)"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_BOLD, "Bold")
                    .with_icon(IconRole::FormatBold)
                    .with_display(ToolDisplay::IconOnly)
                    .with_checkable()
                    .with_tooltip("Bold (Ctrl+B)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_ITALIC, "Italic")
                    .with_icon(IconRole::FormatItalic)
                    .with_display(ToolDisplay::IconOnly)
                    .with_checkable()
                    .with_tooltip("Italic (Ctrl+I)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_STRIKE, "Strikethrough")
                    .with_icon(IconRole::FormatStrikethrough)
                    .with_display(ToolDisplay::IconOnly)
                    .with_checkable()
                    .with_tooltip("Strikethrough (Ctrl+Shift+X)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_CODE, "Code")
                    .with_icon(IconRole::FormatCode)
                    .with_display(ToolDisplay::IconOnly)
                    .with_checkable()
                    .with_tooltip("Inline code (Ctrl+`)"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_H1, "H1")
                    .with_display(ToolDisplay::TextOnly)
                    .with_tooltip("Heading 1 (Ctrl+1)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_H2, "H2")
                    .with_display(ToolDisplay::TextOnly)
                    .with_tooltip("Heading 2 (Ctrl+2)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_H3, "H3")
                    .with_display(ToolDisplay::TextOnly)
                    .with_tooltip("Heading 3 (Ctrl+3)"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_BULLET, "Bullet List")
                    .with_icon(IconRole::ListBulleted)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Bulleted list"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_NUMBERED, "Numbered List")
                    .with_icon(IconRole::ListNumbered)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Numbered list"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_TASK, "Task List")
                    .with_icon(IconRole::ListTask)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Task list"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_QUOTE, "Quote")
                    .with_icon(IconRole::Quote)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Block quote"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_LINK, "Link")
                    .with_icon(IconRole::InsertLink)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Insert link (Ctrl+K)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_IMAGE, "Image")
                    .with_icon(IconRole::InsertImage)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Insert image"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_TABLE, "Table")
                    .with_icon(IconRole::InsertTable)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Insert table"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_RULE, "Rule")
                    .with_icon(IconRole::InsertRule)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Insert horizontal rule"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_THEME, "Theme")
                    .with_icon(IconRole::ThemeToggle)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Toggle light/dark theme"),
            ),
        ]
    }

    /// Recomputes styling runs based on current document text and theme mode.
    pub fn restyle(&mut self) {
        self.active_runs = spans_to_text_runs(&self.doc.spans(), self.theme_mode);
        apply_zoom(&mut self.active_runs, self.zoom, self.doc.text().len());
    }

    /// Re-renders text and styling runs into the RichText editor widget.
    pub fn sync_editor_and_runs<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.idle_ticks = 0;
        self.restyle();
        if let Some(widgets) = &self.widgets {
            ui.set_text(widgets.editor, self.doc.text())?;
            ui.set_rich_text_runs(widgets.editor, &self.active_runs)?;
            self.push_selection(ui);
            self.sync_shell(ui)?;
        }
        Ok(())
    }

    /// Updates window title, status bar labels, and toolbar checked state.
    pub fn sync_shell<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(widgets) = &self.widgets {
            // Window title with dirty bullet
            ui.set_text(widgets.window, &self.doc.title())?;

            // Status bar
            let stats = self.doc.stats();
            ui.set_text(widgets.status_words, &status_words_text(&stats))?;
            ui.set_text(
                widgets.status_pos,
                &format!("Ln {}, Col {}", stats.line, stats.column),
            )?;
            let dirty_str = if self.doc.is_dirty() {
                "• edited"
            } else {
                "Saved"
            };
            ui.set_text(widgets.status_dirty, dirty_str)?;
            if let Some(msg) = &self.status_message {
                ui.set_text(widgets.status_msg, msg)?;
            } else {
                ui.set_text(widgets.status_msg, "")?;
            }

            // Toolbar checkable state
            let fmt = self.doc.format_at_caret();
            let _ = ui.set_tool_state(widgets.toolbar, TOOL_BOLD, fmt.bold);
            let _ = ui.set_tool_state(widgets.toolbar, TOOL_ITALIC, fmt.italic);
            let _ = ui.set_tool_state(widgets.toolbar, TOOL_STRIKE, fmt.strikethrough);
            let _ = ui.set_tool_state(widgets.toolbar, TOOL_CODE, fmt.code);
        }
        self.refresh_outline(ui)?;
        Ok(())
    }

    pub fn new_document<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.remember_caret(ui);
        self.doc = Document::new();
        self.disk_stamp = None;
        self.outline_revision = None;
        self.status_message = Some("New document".to_owned());
        self.sync_editor_and_runs(ui)
    }

    pub fn request_new_document<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.doc.is_dirty() {
            let token = ui.show_confirm_dialog(
                "Unsaved Changes",
                "The document has unsaved changes. Discard and create new document?",
            )?;
            self.pending_new_token = Some(token);
        } else {
            self.new_document(ui)?;
        }
        Ok(())
    }

    pub fn request_open_dialog<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        chooser: WidgetId,
    ) -> GuiResult<()> {
        if self.doc.is_dirty() {
            let token = ui.show_confirm_dialog(
                "Unsaved Changes",
                "The document has unsaved changes. Discard and open another file?",
            )?;
            self.pending_open_token = Some(token);
        } else {
            ui.activate(chooser)?;
        }
        Ok(())
    }

    pub fn request_open_file<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        path: PathBuf,
    ) -> GuiResult<()> {
        if self.doc.is_dirty() {
            let token = ui.show_confirm_dialog(
                "Unsaved Changes",
                "The document has unsaved changes. Discard and open file?",
            )?;
            self.pending_open_file_token = Some((token, path));
        } else {
            self.open_file(ui, &path)?;
        }
        Ok(())
    }

    pub fn open_file<B: Backend>(&mut self, ui: &mut Ui<B>, path: &Path) -> GuiResult<()> {
        match Document::open(path) {
            Ok(doc) => {
                self.remember_caret(ui);
                self.doc = doc;
                self.disk_stamp = DiskStamp::of(path);
                self.outline_revision = None;
                if let Some(caret) = self.session(ui).caret(path) {
                    self.doc.set_selection(caret..caret);
                }
                self.recent_files.record(path);
                if let Ok(data_dir) = ui.app_data_dir() {
                    let _ = self
                        .recent_files
                        .save(&RecentFiles::default_path(&data_dir));
                }
                self.status_message = Some(format!("Opened {}", path.display()));
                self.sync_editor_and_runs(ui)?;
                Ok(())
            }
            Err(e) => {
                let err_msg = format!("Failed to open {}: {e}", path.display());
                self.status_message = Some(err_msg);
                self.sync_shell(ui)
            }
        }
    }

    /// Prompts the user where to save via the Save As file chooser dialog (B-1458).
    pub fn save_as_prompt<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(widgets) = self.widgets {
            ui.activate(widgets.save_file_chooser)?;
        }
        Ok(())
    }

    /// Default path suggested for saving a new untitled document:
    /// `Untitled.md` in the user's documents directory (or app data folder),
    /// avoiding cwd pollution (B-1458).
    pub fn default_document_path<B: Backend>(&self, ui: &Ui<B>) -> PathBuf {
        let base_dir = dirs::document_dir()
            .or_else(|| ui.app_data_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        base_dir.join("Untitled.md")
    }

    /// Saves the document: writes in place if a path is bound; opens the Save As
    /// file chooser if the document is new/untitled (B-1458).
    pub fn save<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.doc.path().is_none() {
            return self.save_as_prompt(ui);
        }
        match self.doc.save() {
            Ok(()) => {
                if let Some(path) = self.doc.path() {
                    self.recent_files.record(path);
                    if let Ok(data_dir) = ui.app_data_dir() {
                        let _ = self
                            .recent_files
                            .save(&RecentFiles::default_path(&data_dir));
                    }
                    self.status_message = Some(format!("Saved {}", path.display()));
                }
                self.after_save(ui);
                self.sync_shell(ui)
            }
            Err(e) => {
                let err_msg = format!("Save failed: {e}");
                self.status_message = Some(err_msg);
                self.sync_shell(ui)
            }
        }
    }

    pub fn save_as<B: Backend>(&mut self, ui: &mut Ui<B>, path: &Path) -> GuiResult<()> {
        match self.doc.save_as(path) {
            Ok(()) => {
                self.recent_files.record(path);
                if let Ok(data_dir) = ui.app_data_dir() {
                    let _ = self
                        .recent_files
                        .save(&RecentFiles::default_path(&data_dir));
                }
                self.status_message = Some(format!("Saved as {}", path.display()));
                self.after_save(ui);
                self.sync_shell(ui)
            }
            Err(e) => {
                let err_msg = format!("Save As failed: {e}");
                self.status_message = Some(err_msg);
                self.sync_shell(ui)
            }
        }
    }

    pub fn toggle_bold<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_inline(InlineFormat::Bold);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_italic<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_inline(InlineFormat::Italic);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_strikethrough<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_inline(InlineFormat::Strikethrough);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_code<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_inline(InlineFormat::Code);
        self.sync_editor_and_runs(ui)
    }

    pub fn set_heading<B: Backend>(&mut self, ui: &mut Ui<B>, level: u8) -> GuiResult<()> {
        self.doc.set_heading(level);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_bullet_list<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_line_prefix(LinePrefix::Bullet);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_numbered_list<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_line_prefix(LinePrefix::Numbered);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_task_list<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_line_prefix(LinePrefix::Task);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_quote<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.toggle_line_prefix(LinePrefix::Quote);
        self.sync_editor_and_runs(ui)
    }

    pub fn insert_link<B: Backend>(&mut self, ui: &mut Ui<B>, url: &str) -> GuiResult<()> {
        self.doc.insert_link(url);
        self.status_message = Some("Inserted link".to_owned());
        self.sync_editor_and_runs(ui)?;
        self.sync_shell(ui)
    }

    pub fn insert_image<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        alt: &str,
        path: &str,
    ) -> GuiResult<()> {
        self.doc.insert_image(alt, path);
        self.status_message = Some("Inserted image".to_owned());
        self.sync_editor_and_runs(ui)?;
        self.sync_shell(ui)
    }

    pub fn insert_table<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        cols: usize,
        rows: usize,
    ) -> GuiResult<()> {
        self.doc.insert_table(cols, rows);
        self.status_message = Some(format!("Inserted {cols}x{rows} table"));
        self.sync_editor_and_runs(ui)?;
        self.sync_shell(ui)
    }

    pub fn insert_rule<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.insert_rule();
        self.status_message = Some("Inserted horizontal rule".to_owned());
        self.sync_editor_and_runs(ui)?;
        self.sync_shell(ui)
    }

    pub fn undo<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.doc.undo() {
            self.sync_editor_and_runs(ui)?;
        }
        Ok(())
    }

    pub fn redo<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.doc.redo() {
            self.sync_editor_and_runs(ui)?;
        }
        Ok(())
    }

    pub fn toggle_theme<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.follow_system_theme = false;
        let new_mode = match self.theme_mode {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        };
        self.status_message = Some(format!("Switched theme to {:?}", new_mode));
        self.set_theme_mode(ui, new_mode)?;
        self.sync_shell(ui)
    }

    pub fn set_theme_mode<B: Backend>(&mut self, ui: &mut Ui<B>, mode: ThemeMode) -> GuiResult<()> {
        self.theme_mode = mode;
        let _ = ui.set_theme_mode(mode);
        self.sync_editor_and_runs(ui)
    }

    pub fn toggle_word_wrap(&mut self) {
        self.word_wrap = !self.word_wrap;
        self.status_message = Some(format!(
            "Word wrap {}",
            if self.word_wrap {
                "enabled"
            } else {
                "disabled"
            }
        ));
    }

    // -- word-processor commands ----------------------------------------------

    /// Pushes the model selection to the native editor (character offsets).
    pub fn push_selection<B: Backend>(&self, ui: &mut Ui<B>) {
        if let Some(widgets) = &self.widgets {
            let sel = self.doc.selection();
            let start = self.doc.char_offset(sel.start);
            let end = start + self.doc.text()[sel].chars().count();
            let _ = ui.set_text_selection(widgets.editor, start, end);
        }
    }

    /// Syncs one native edit: list continuation on Enter, nesting on Tab,
    /// otherwise the incremental restyle path without rewriting the text.
    pub fn handle_editor_text<B: Backend>(&mut self, ui: &mut Ui<B>, text: &str) -> GuiResult<()> {
        self.idle_ticks = 0;
        let outdent = std::mem::take(&mut self.shift_tab_pending);
        let rewrote = match self.doc.apply_widget_typing(text) {
            Some(edit) if edit.deleted_len == 0 => {
                let inserted = &self.doc.text()[edit.start..edit.start + edit.inserted_len];
                match inserted {
                    "\n" | "\r\n" => self.doc.continue_list(edit.start),
                    "\t" => self.doc.tab_in_list(edit.start, outdent),
                    _ => false,
                }
            }
            _ => false,
        };
        if rewrote {
            return self.sync_editor_and_runs(ui);
        }
        self.restyle();
        if let Some(widgets) = &self.widgets {
            ui.set_rich_text_runs(widgets.editor, &self.active_runs)?;
        }
        self.sync_shell(ui)
    }

    fn session<B: Backend>(&mut self, ui: &Ui<B>) -> &mut CaretSession {
        if self.caret_session_file.is_none() {
            if let Ok(dir) = ui.app_data_dir() {
                let file = CaretSession::default_path(&dir);
                self.caret_session = CaretSession::load(&file);
                self.caret_session_file = Some(file);
            }
        }
        &mut self.caret_session
    }

    /// Records the caret of the current file for the next time it opens.
    pub fn remember_caret<B: Backend>(&mut self, ui: &Ui<B>) {
        let Some(path) = self.doc.path().map(Path::to_path_buf) else {
            return;
        };
        let caret = self.doc.selection().end;
        self.session(ui).record(&path, caret);
        if let Some(file) = &self.caret_session_file {
            let _ = self.caret_session.save(file);
        }
    }

    fn after_save<B: Backend>(&mut self, ui: &Ui<B>) {
        self.disk_stamp = self.doc.path().and_then(DiskStamp::of);
        self.idle_ticks = 0;
        self.remember_caret(ui);
    }

    fn set_status(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
    }

    /// Refills the outline when it is visible and block structure changed.
    fn refresh_outline<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(widgets) = self.widgets else {
            return Ok(());
        };
        if !self.outline_visible {
            return Ok(());
        }
        let revision = self.doc.structure_revision();
        if self.outline_revision == Some(revision) {
            return Ok(());
        }
        self.outline_revision = Some(revision);
        let entries = self.doc.outline();
        if entries != self.outline_entries || entries.is_empty() {
            let items: Vec<String> = if entries.is_empty() {
                vec!["(no headings)".to_owned()]
            } else {
                entries
                    .iter()
                    .map(|e| format!("{}{}", "    ".repeat(e.level as usize - 1), e.title))
                    .collect()
            };
            self.outline_entries = entries;
            ui.set_items(widgets.outline, &items)?;
        }
        Ok(())
    }

    pub fn toggle_outline<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.outline_visible = !self.outline_visible;
        self.outline_revision = None;
        if let Some(widgets) = &self.widgets {
            ui.set_visible(widgets.outline, self.outline_visible)?;
        }
        let shown = if self.outline_visible {
            "shown"
        } else {
            "hidden"
        };
        self.set_status(format!("Outline {shown}"));
        self.sync_shell(ui)
    }

    /// Moves the caret to outline row `index`.
    pub fn jump_to_outline<B: Backend>(&mut self, ui: &mut Ui<B>, index: usize) -> GuiResult<()> {
        if let Some(at) = self.doc.jump_to_heading(index) {
            self.push_selection(ui);
            if let Some(widgets) = &self.widgets {
                let _ = ui.focus(widgets.editor);
            }
            let line = self.doc.text()[..at.start].matches('\n').count() + 1;
            let title = self
                .outline_entries
                .get(index)
                .map_or_else(String::new, |e| e.title.clone());
            self.set_status(format!("Jumped to “{title}” (line {line})"));
        }
        self.sync_shell(ui)
    }

    pub fn show_find<B: Backend>(&mut self, ui: &mut Ui<B>, replace: bool) -> GuiResult<()> {
        let Some(widgets) = self.widgets else {
            return Ok(());
        };
        let sel = self.doc.selection();
        let selected = &self.doc.text()[sel.clone()];
        if !sel.is_empty() && sel.len() <= 200 && !selected.contains('\n') {
            self.find_text = selected.to_owned();
            ui.set_text(widgets.find_input, &self.find_text)?;
        }
        self.find_visible = true;
        ui.set_visible(widgets.find_bar, true)?;
        let _ = ui.focus(if replace && !self.find_text.is_empty() {
            widgets.replace_input
        } else {
            widgets.find_input
        });
        self.set_status(if replace { "Replace" } else { "Find" });
        self.sync_shell(ui)
    }

    pub fn hide_find<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(widgets) = self.widgets {
            self.find_visible = false;
            ui.set_visible(widgets.find_bar, false)?;
            let _ = ui.focus(widgets.editor);
        }
        Ok(())
    }

    /// Find next / previous for the find bar's text.
    pub fn find_step<B: Backend>(&mut self, ui: &mut Ui<B>, forward: bool) -> GuiResult<()> {
        if self.find_text.is_empty() {
            return self.show_find(ui, false);
        }
        let needle = self.find_text.clone();
        match self.doc.find(&needle, forward, self.find_match_case) {
            Some(range) => {
                self.push_selection(ui);
                let count = self.doc.match_count(&needle, self.find_match_case);
                let line = self.doc.stats().line;
                let plural = if count == 1 { "" } else { "es" };
                self.set_status(format!("{count} match{plural} · line {line}"));
                let _ = range;
            }
            None => self.set_status(format!("No matches for “{needle}”")),
        }
        self.sync_shell(ui)
    }

    pub fn replace_one<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.find_text.is_empty() {
            return self.show_find(ui, true);
        }
        let (needle, with) = (self.find_text.clone(), self.replace_text.clone());
        let replaced = self.doc.replace_next(&needle, &with, self.find_match_case);
        self.set_status(if replaced {
            "Replaced 1 match".to_owned()
        } else if self.doc.selection().is_empty() {
            format!("No matches for “{needle}”")
        } else {
            "Found the next match — Replace again to change it".to_owned()
        });
        self.sync_editor_and_runs(ui)
    }

    pub fn replace_all<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.find_text.is_empty() {
            return self.show_find(ui, true);
        }
        let (needle, with) = (self.find_text.clone(), self.replace_text.clone());
        let count = self.doc.replace_all(&needle, &with, self.find_match_case);
        let plural = if count == 1 { "" } else { "es" };
        self.set_status(format!("Replaced {count} match{plural}"));
        if count == 0 {
            return self.sync_shell(ui);
        }
        self.sync_editor_and_runs(ui)
    }

    pub fn show_goto<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(widgets) = self.widgets {
            self.goto_visible = true;
            ui.set_visible(widgets.goto_bar, true)?;
            let _ = ui.focus(widgets.goto_input);
        }
        let lines = self.doc.line_count();
        self.set_status(format!("Go to line (1–{lines})"));
        self.sync_shell(ui)
    }

    pub fn hide_goto<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(widgets) = self.widgets {
            self.goto_visible = false;
            ui.set_visible(widgets.goto_bar, false)?;
            let _ = ui.focus(widgets.editor);
        }
        Ok(())
    }

    /// Moves the caret to the line typed in the Go to Line bar.
    pub fn go_to_line<B: Backend>(&mut self, ui: &mut Ui<B>, input: &str) -> GuiResult<()> {
        let Ok(line) = input.trim().parse::<usize>() else {
            self.set_status(format!("“{}” is not a line number", input.trim()));
            return self.sync_shell(ui);
        };
        self.doc.go_to_line(line);
        self.push_selection(ui);
        let line = self.doc.stats().line;
        self.set_status(format!("Line {line}"));
        self.hide_goto(ui)?;
        self.sync_shell(ui)
    }

    pub fn indent_list<B: Backend>(&mut self, ui: &mut Ui<B>, outdent: bool) -> GuiResult<()> {
        if self.doc.indent_list_items(outdent) {
            self.set_status(if outdent {
                "Outdented list item"
            } else {
                "Indented list item"
            });
            self.sync_editor_and_runs(ui)
        } else {
            self.set_status("Indent and outdent apply to list items");
            self.sync_shell(ui)
        }
    }

    /// Runs a table helper; `what` names it in the status bar.
    pub fn table_command<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        what: &str,
        command: fn(&mut Document) -> bool,
    ) -> GuiResult<()> {
        if !self.doc.caret_in_table() {
            self.set_status("Place the caret in a table first");
            return self.sync_shell(ui);
        }
        if command(&mut self.doc) {
            self.set_status(what.to_owned());
            self.sync_editor_and_runs(ui)
        } else {
            self.set_status(format!("Can't {} here", what.to_lowercase()));
            self.sync_shell(ui)
        }
    }

    pub fn set_zoom<B: Backend>(&mut self, ui: &mut Ui<B>, zoom: f32) -> GuiResult<()> {
        self.zoom = (zoom * 10.0)
            .round()
            .clamp(ZOOM_RANGE.0 * 10.0, ZOOM_RANGE.1 * 10.0)
            / 10.0;
        self.restyle();
        if let Some(widgets) = &self.widgets {
            ui.set_rich_text_runs(widgets.editor, &self.active_runs)?;
        }
        self.set_status(format!("Zoom {:.0}%", self.zoom * 100.0));
        self.sync_shell(ui)
    }

    pub fn toggle_spell_check<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(widgets) = self.widgets else {
            return Ok(());
        };
        let wanted = !self.spell_check;
        match ui.set_spell_check(widgets.editor, wanted) {
            Ok(()) => {
                self.spell_check = wanted;
                self.set_status(if wanted {
                    "Spell check on"
                } else {
                    "Spell check off"
                });
            }
            Err(GuiError::UnsupportedCapability(_)) => {
                self.set_status("This platform's text control has no built-in spell checker");
            }
            Err(error) => return Err(error),
        }
        self.sync_shell(ui)
    }

    pub fn toggle_autosave<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.autosave = !self.autosave;
        if let Some(menus) = self.menu_items {
            let _ = ui.set_menu_item_text(menus.item_autosave, autosave_label(self.autosave));
        }
        self.set_status(if self.autosave {
            "Autosave on (saved files only)"
        } else {
            "Autosave off"
        });
        self.sync_shell(ui)
    }

    fn document_title(&self) -> String {
        self.doc.path().and_then(Path::file_stem).map_or_else(
            || "Untitled".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        )
    }

    fn document_dir(&self) -> Option<PathBuf> {
        self.doc
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    }

    /// The page File › Export HTML… writes.
    pub fn export_html_page(&self) -> String {
        html_document(
            &self.document_title(),
            self.doc.text(),
            self.document_dir().as_deref(),
            false,
        )
    }

    /// Writes the exported page to `path`.
    pub fn write_html_export<B: Backend>(&mut self, ui: &mut Ui<B>, path: &Path) -> GuiResult<()> {
        let message = match fs::write(path, self.export_html_page()) {
            Ok(()) => format!("Exported HTML to {}", path.display()),
            Err(e) => format!("Export failed: {e}"),
        };
        self.set_status(message);
        self.sync_shell(ui)
    }

    /// Asks where to export (native save dialog when the lane has one,
    /// otherwise beside the document / in the app data folder).
    pub fn export_html<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let name = format!("{}.html", self.document_title());
        let request = FileDialog::save()
            .title("Export HTML")
            .filter("HTML", &["*.html", "*.htm"])
            .suggested_name(name.clone());
        match ui.show_file_dialog(request) {
            Ok(token) => {
                self.pending_export_token = Some(token);
                Ok(())
            }
            Err(GuiError::UnsupportedCapability(_)) => {
                let dir = match self.document_dir() {
                    Some(dir) => dir,
                    None => ui
                        .app_data_dir()?
                        .join("native-gui")
                        .join("markdown_editor"),
                };
                let _ = fs::create_dir_all(&dir);
                self.write_html_export(ui, &dir.join(name))
            }
            Err(error) => Err(error),
        }
    }

    /// Print: renders a temporary HTML page that opens the browser's print
    /// dialog (Print or Save as PDF) — no print engine is bundled.
    pub fn print<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let file = std::env::temp_dir().join(format!(
            "markdown-editor-print-{}-{nonce}.html",
            std::process::id()
        ));
        let dir = self.document_dir();
        let page = html_document(
            &self.document_title(),
            self.doc.text(),
            dir.as_deref(),
            true,
        );
        let write_page = || -> io::Result<()> {
            use std::io::Write;
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            options.open(&file)?.write_all(page.as_bytes())
        };
        let message = match write_page().and_then(|()| (self.external_opener)(&file)) {
            Ok(()) => "Opened the print view in your browser — use Print or Save as PDF".to_owned(),
            Err(e) => format!("Print failed: {e}"),
        };
        self.set_status(message);
        self.sync_shell(ui)
    }

    pub fn copy_as_html<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let html = self.doc.selection_html();
        let scope = if self.doc.selection().is_empty() {
            "document"
        } else {
            "selection"
        };
        let message = match ui.backend_mut().set_clipboard_text(&html) {
            Ok(()) => format!("Copied the {scope} as HTML"),
            Err(e) => format!("Copy as HTML failed: {e}"),
        };
        self.set_status(message);
        self.sync_shell(ui)
    }

    /// Saves a clipboard image as a PNG beside the document (or in the app
    /// data folder while untitled) and links it. False when there is none.
    pub fn paste_image<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<bool> {
        let image = match ui.paste_image_from_clipboard() {
            Ok(Some(image)) if !image.png_bytes.is_empty() => image,
            _ => return Ok(false),
        };
        let (dir, stem) = match self.document_dir() {
            Some(dir) => (dir, self.document_title()),
            None => (
                ui.app_data_dir()?
                    .join("native-gui")
                    .join("markdown_editor")
                    .join("pasted"),
                "untitled".to_owned(),
            ),
        };
        let path = pasted_image_path(&dir, &stem);
        let write_image = || -> io::Result<()> {
            use std::io::Write;
            fs::create_dir_all(&dir)?;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?
                .write_all(&image.png_bytes)
        };
        if let Err(e) = write_image() {
            self.set_status(format!("Couldn't save the pasted image: {e}"));
            self.sync_shell(ui)?;
            return Ok(true);
        }
        let alt = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let rel = self.doc.relative_path(&path);
        self.doc.insert_image(&alt, &rel);
        self.set_status(format!(
            "Pasted {}×{} image as {}",
            image.width,
            image.height,
            path.display()
        ));
        self.sync_editor_and_runs(ui)?;
        Ok(true)
    }

    /// Edit › Paste: clipboard text first, then a clipboard image.
    pub fn paste<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Ok(Some(clip)) = ui.backend_mut().clipboard_text() {
            if !clip.is_empty() {
                self.doc.insert(&clip);
                return self.sync_editor_and_runs(ui);
            }
        }
        if !self.paste_image(ui)? {
            self.set_status("Nothing to paste");
            self.sync_shell(ui)?;
        }
        Ok(())
    }

    /// Re-reads the file from disk, keeping the caret where it was.
    pub fn reload_from_disk<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(path) = self.doc.path().map(Path::to_path_buf) else {
            return Ok(());
        };
        match Document::open(&path) {
            Ok(doc) => {
                let caret = self.doc.selection().end;
                self.doc = doc;
                self.doc.set_selection(caret..caret);
                self.disk_stamp = DiskStamp::of(&path);
                self.outline_revision = None;
                self.set_status(format!("Reloaded {} — it changed on disk", path.display()));
                self.sync_editor_and_runs(ui)
            }
            Err(e) => {
                self.set_status(format!("Reload failed: {e}"));
                self.sync_shell(ui)
            }
        }
    }

    /// Refresh the model from the native caret/selection before commands and
    /// on quiet watch ticks. Never fetch/copy the native document per keystroke.
    pub fn read_native_selection<B: Backend>(&mut self, ui: &Ui<B>) -> bool {
        let Some(widgets) = self.widgets else {
            return false;
        };
        let Ok((start, end)) = ui.text_selection(widgets.editor) else {
            return false;
        };
        let selection = self.doc.byte_offset(start)..self.doc.byte_offset(end);
        if self.doc.selection() == selection {
            return false;
        }
        self.doc.set_selection(selection);
        true
    }

    /// Periodic watch: reload outside changes (asking first when there are
    /// unsaved edits), then autosave a dirty, previously saved file once
    /// typing has paused.
    pub fn on_watch_tick<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.read_native_selection(ui) {
            self.sync_shell(ui)?;
        }
        let Some(path) = self.doc.path().map(Path::to_path_buf) else {
            return Ok(());
        };
        if self.pending_reload_token.is_some() {
            return Ok(());
        }
        let on_disk = DiskStamp::of(&path);
        if on_disk.is_some() && on_disk != self.disk_stamp {
            if self.doc.is_dirty() {
                let token = ui.show_confirm_dialog(
                    "File Changed on Disk",
                    "This file was changed outside the editor. Reload it and discard your unsaved edits?",
                )?;
                self.pending_reload_token = Some(token);
                return Ok(());
            }
            return self.reload_from_disk(ui);
        }
        self.idle_ticks = self.idle_ticks.saturating_add(1);
        if self.autosave && self.doc.is_dirty() && self.idle_ticks >= AUTOSAVE_IDLE_TICKS {
            let message = match self.doc.save() {
                Ok(()) => {
                    self.after_save(ui);
                    format!("Autosaved {}", path.display())
                }
                Err(e) => format!("Autosave failed: {e}"),
            };
            self.set_status(message);
            self.sync_shell(ui)?;
        }
        Ok(())
    }

    /// Dispatches a `UiEvent` into MarkPad, returning whether the application should continue.
    pub fn handle_event<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: UiEvent,
    ) -> GuiResult<AppFlow> {
        self.update(ui, event)
    }

    /// Dispatches a `UiEvent` into MarkPad (alias for `handle_event`).
    pub fn process_event<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: UiEvent,
    ) -> GuiResult<AppFlow> {
        self.update(ui, event)
    }
}

// ---------------------------------------------------------------------------
// App<B> Implementation
// ---------------------------------------------------------------------------

impl<B: Backend> App<B> for MarkPad {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        // Load recent files from data_dir if available
        if let Ok(data_dir) = ui.app_data_dir() {
            self.recent_files = RecentFiles::load(&RecentFiles::default_path(&data_dir));
        }

        if let Some(path) = self.doc.path().map(Path::to_path_buf) {
            if let Some(caret) = self.session(ui).caret(&path) {
                self.doc.set_selection(caret..caret);
            }
        }

        // Check system theme if follow-system is set
        if self.follow_system_theme {
            if let Some(sys_mode) = ui.system_theme_mode() {
                self.theme_mode = sys_mode;
            }
        }
        let _ = ui.set_theme_mode(self.theme_mode);
        self.restyle();

        let window = ui.create(WidgetKind::Window, Some(&self.doc.title()))?;
        ui.set_size(window, 960, 640)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;

        let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
            spec.text = Some("Markdown Editor Toolbar".to_owned());
            spec.toolbar_items = Self::default_toolbar_items();
        })?;
        ui.attach(root, toolbar)?;

        let open_file_chooser = ui.create(WidgetKind::FileChooserDialog, Some("Open document"))?;
        ui.set_file_chooser_mode(open_file_chooser, FileChooserMode::OpenFile)?;
        ui.attach(root, open_file_chooser)?;
        ui.hide(open_file_chooser)?;

        let save_file_chooser =
            ui.create(WidgetKind::FileChooserDialog, Some("Save document as…"))?;
        ui.set_file_chooser_mode(save_file_chooser, FileChooserMode::SaveFile)?;
        ui.attach(root, save_file_chooser)?;
        ui.hide(save_file_chooser)?;

        // Find / Replace bar (Edit › Find, Ctrl+F), hidden until asked for.
        let find_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(find_bar, ContainerDirection::Horizontal)?;
        ui.set_container_padding(find_bar, 4)?;
        ui.set_container_gap(find_bar, 6)?;
        ui.attach(root, find_bar)?;
        let find_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(find_input, "Find");
        ui.set_flex_grow(find_input, 1.0)?;
        let replace_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(replace_input, "Replace with");
        ui.set_flex_grow(replace_input, 1.0)?;
        let match_case = ui.create(WidgetKind::Checkbox, Some("Match case"))?;
        let find_prev = ui.create(WidgetKind::Button, Some("Previous"))?;
        let find_next = ui.create(WidgetKind::Button, Some("Next"))?;
        let replace_one = ui.create(WidgetKind::Button, Some("Replace"))?;
        let replace_all = ui.create(WidgetKind::Button, Some("Replace All"))?;
        let find_close = ui.create(WidgetKind::Button, Some("Close"))?;
        let _ = ui.set_icon(find_prev, Some(IconRole::NavigateBack));
        let _ = ui.set_icon(find_next, Some(IconRole::NavigateForward));
        let _ = ui.set_icon(find_close, Some(IconRole::Close));
        for child in [
            find_input,
            replace_input,
            match_case,
            find_prev,
            find_next,
            replace_one,
            replace_all,
            find_close,
        ] {
            ui.attach(find_bar, child)?;
        }
        ui.set_visible(find_bar, false)?;

        // Go to Line bar (Edit › Go to Line, Ctrl+G).
        let goto_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(goto_bar, ContainerDirection::Horizontal)?;
        ui.set_container_padding(goto_bar, 4)?;
        ui.set_container_gap(goto_bar, 6)?;
        ui.attach(root, goto_bar)?;
        let goto_label = ui.create(WidgetKind::Label, Some("Go to line:"))?;
        let goto_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(goto_input, "Line number");
        let goto_button = ui.create(WidgetKind::Button, Some("Go"))?;
        let goto_close = ui.create(WidgetKind::Button, Some("Close"))?;
        let _ = ui.set_icon(goto_button, Some(IconRole::NavigateForward));
        let _ = ui.set_icon(goto_close, Some(IconRole::Close));
        for child in [goto_label, goto_input, goto_button, goto_close] {
            ui.attach(goto_bar, child)?;
        }
        ui.set_visible(goto_bar, false)?;

        // Body: heading outline (View › Outline) beside the editor.
        let body = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(body, ContainerDirection::Horizontal)?;
        ui.set_container_gap(body, 4)?;
        ui.set_flex_grow(body, 1.0)?;
        ui.attach(root, body)?;
        let outline = ui.create(WidgetKind::ListView, None)?;
        ui.set_accessible_name(outline, "Outline")?;
        ui.set_min_size(outline, 220, 200)?;
        ui.attach(body, outline)?;
        ui.set_visible(outline, self.outline_visible)?;

        let editor = ui.create_with(WidgetKind::RichText, |spec| {
            spec.text = Some(self.doc.text().to_owned());
            spec.rich_text_runs = self.active_runs.clone();
        })?;
        ui.set_flex_grow(editor, 1.0)?;
        ui.set_min_size(editor, 200, 200)?;
        ui.attach(body, editor)?;
        // Built-in checking only; lanes without one keep the flag off.
        if ui.set_spell_check(editor, self.spell_check).is_err() {
            self.spell_check = false;
        }

        let status_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(status_bar, ContainerDirection::Horizontal)?;
        ui.set_container_padding(status_bar, 4)?;
        ui.set_container_gap(status_bar, 16)?;
        ui.set_min_size(status_bar, 0, 26)?;
        ui.attach(root, status_bar)?;

        let stats = self.doc.stats();
        let status_words = ui.create(WidgetKind::Label, Some(&status_words_text(&stats)))?;
        let status_pos = ui.create(
            WidgetKind::Label,
            Some(&format!("Ln {}, Col {}", stats.line, stats.column)),
        )?;
        let status_dirty = ui.create(WidgetKind::Label, Some("Saved"))?;
        let status_msg = ui.create(
            WidgetKind::Label,
            Some(self.status_message.as_deref().unwrap_or("")),
        )?;
        ui.set_flex_grow(status_words, 1.0)?;

        ui.attach(status_bar, status_words)?;
        ui.attach(status_bar, status_pos)?;
        ui.attach(status_bar, status_dirty)?;
        ui.attach(status_bar, status_msg)?;

        // Menus
        let menu_bar = ui.create_menu()?;

        let file_menu = ui.add_submenu(menu_bar, "File")?;
        let item_new = ui.add_menu_item_with_shortcut(file_menu, "New", Some("Ctrl+N"))?;
        let item_open = ui.add_menu_item_with_shortcut(file_menu, "Open...", Some("Ctrl+O"))?;
        let item_save = ui.add_menu_item_with_shortcut(file_menu, "Save", Some("Ctrl+S"))?;
        let item_save_as =
            ui.add_menu_item_with_shortcut(file_menu, "Save As...", Some("Ctrl+Shift+S"))?;
        let item_export_html =
            ui.add_menu_item_with_shortcut(file_menu, "Export HTML...", Some("Ctrl+E"))?;
        let item_print = ui.add_menu_item_with_shortcut(file_menu, "Print...", Some("Ctrl+P"))?;
        let item_autosave =
            ui.add_menu_item_with_shortcut(file_menu, autosave_label(self.autosave), None)?;
        let item_exit = ui.add_menu_item_with_shortcut(file_menu, "Exit", Some("Ctrl+Q"))?;

        let edit_menu = ui.add_submenu(menu_bar, "Edit")?;
        let item_undo = ui.add_menu_item_with_shortcut(edit_menu, "Undo", Some("Ctrl+Z"))?;
        let item_redo = ui.add_menu_item_with_shortcut(edit_menu, "Redo", Some("Ctrl+Y"))?;
        let item_cut = ui.add_menu_item_with_shortcut(edit_menu, "Cut", Some("Ctrl+X"))?;
        let item_copy = ui.add_menu_item_with_shortcut(edit_menu, "Copy", Some("Ctrl+C"))?;
        let item_paste = ui.add_menu_item_with_shortcut(edit_menu, "Paste", Some("Ctrl+V"))?;
        let item_paste_image =
            ui.add_menu_item_with_shortcut(edit_menu, "Paste Image", Some("Ctrl+Shift+V"))?;
        let item_copy_html =
            ui.add_menu_item_with_shortcut(edit_menu, "Copy as HTML", Some("Ctrl+Shift+C"))?;
        let item_select_all =
            ui.add_menu_item_with_shortcut(edit_menu, "Select All", Some("Ctrl+A"))?;
        let item_find = ui.add_menu_item_with_shortcut(edit_menu, "Find...", Some("Ctrl+F"))?;
        let item_find_next = ui.add_menu_item_with_shortcut(edit_menu, "Find Next", Some("F3"))?;
        let item_find_prev =
            ui.add_menu_item_with_shortcut(edit_menu, "Find Previous", Some("Shift+F3"))?;
        let item_replace =
            ui.add_menu_item_with_shortcut(edit_menu, "Replace...", Some("Ctrl+H"))?;
        let item_goto =
            ui.add_menu_item_with_shortcut(edit_menu, "Go to Line...", Some("Ctrl+G"))?;

        let format_menu = ui.add_submenu(menu_bar, "Format")?;
        let item_bold = ui.add_menu_item_with_shortcut(format_menu, "Bold", Some("Ctrl+B"))?;
        let item_italic = ui.add_menu_item_with_shortcut(format_menu, "Italic", Some("Ctrl+I"))?;
        let item_strikethrough =
            ui.add_menu_item_with_shortcut(format_menu, "Strikethrough", Some("Ctrl+Shift+X"))?;
        let item_code =
            ui.add_menu_item_with_shortcut(format_menu, "Inline Code", Some("Ctrl+`"))?;
        let item_h1 = ui.add_menu_item_with_shortcut(format_menu, "Heading 1", Some("Ctrl+1"))?;
        let item_h2 = ui.add_menu_item_with_shortcut(format_menu, "Heading 2", Some("Ctrl+2"))?;
        let item_h3 = ui.add_menu_item_with_shortcut(format_menu, "Heading 3", Some("Ctrl+3"))?;
        let item_indent =
            ui.add_menu_item_with_shortcut(format_menu, "Indent List Item", Some("Ctrl+]"))?;
        let item_outdent =
            ui.add_menu_item_with_shortcut(format_menu, "Outdent List Item", Some("Ctrl+["))?;

        let insert_menu = ui.add_submenu(menu_bar, "Insert")?;
        let item_link = ui.add_menu_item_with_shortcut(insert_menu, "Link...", Some("Ctrl+K"))?;
        let item_image =
            ui.add_menu_item_with_shortcut(insert_menu, "Image...", Some("Ctrl+Shift+I"))?;
        let item_table =
            ui.add_menu_item_with_shortcut(insert_menu, "Table (3x3)", Some("Ctrl+Shift+T"))?;
        let item_rule =
            ui.add_menu_item_with_shortcut(insert_menu, "Horizontal Rule", Some("Ctrl+Shift+R"))?;
        let item_row_above = ui.add_menu_item(insert_menu, "Table: Row Above")?;
        let item_row_below = ui.add_menu_item(insert_menu, "Table: Row Below")?;
        let item_row_delete = ui.add_menu_item(insert_menu, "Table: Delete Row")?;
        let item_col_left = ui.add_menu_item(insert_menu, "Table: Column Left")?;
        let item_col_right = ui.add_menu_item(insert_menu, "Table: Column Right")?;
        let item_col_delete = ui.add_menu_item(insert_menu, "Table: Delete Column")?;

        let view_menu = ui.add_submenu(menu_bar, "View")?;
        let item_theme_toggle =
            ui.add_menu_item_with_shortcut(view_menu, "Toggle Theme", Some("Ctrl+T"))?;
        let item_theme_system =
            ui.add_menu_item_with_shortcut(view_menu, "Follow System Theme", None)?;
        let item_word_wrap =
            ui.add_menu_item_with_shortcut(view_menu, "Word Wrap", Some("Ctrl+W"))?;
        let item_outline =
            ui.add_menu_item_with_shortcut(view_menu, "Outline", Some("Ctrl+Shift+L"))?;
        let item_zoom_in = ui.add_menu_item_with_shortcut(view_menu, "Zoom In", Some("Ctrl+="))?;
        let item_zoom_out =
            ui.add_menu_item_with_shortcut(view_menu, "Zoom Out", Some("Ctrl+-"))?;
        let item_zoom_reset =
            ui.add_menu_item_with_shortcut(view_menu, "Actual Size", Some("Ctrl+0"))?;
        let item_spell_check = ui.add_menu_item(view_menu, "Spell Check")?;

        let help_menu = ui.add_submenu(menu_bar, "Help")?;
        let item_about =
            ui.add_menu_item_with_shortcut(help_menu, "About Markdown Editor", Some("F1"))?;

        ui.attach_menu_to_window(window, menu_bar)?;
        // B-878 / B-1303: re-apply size after attaching menu so the client area
        // is not reduced by the menu bar height on Win32.
        ui.set_size(window, 960, 640)?;

        // A lane without close interception (TUI/Web) degrades to a direct
        // close; the typed unsupported capability must not abort the app
        // (B-1216).
        match ui.set_close_guard(window, true) {
            Ok(()) => self.close_guarded = true,
            Err(GuiError::UnsupportedCapability(_)) => {}
            Err(error) => return Err(error),
        }
        ui.set_layout_root(window)?;

        // Disk watch + autosave; lanes without timers simply skip both.
        self.watch_timer = ui
            .start_timer(TimerSpec {
                first_delay: WATCH_INTERVAL,
                interval: Some(WATCH_INTERVAL),
                coalesce: true,
            })
            .ok();
        if let Some(path) = self.doc.path().map(Path::to_path_buf) {
            if self.disk_stamp.is_none() {
                self.disk_stamp = DiskStamp::of(&path);
            }
            if let Some(caret) = self.session(ui).caret(&path) {
                self.doc.set_selection(caret..caret);
            }
        }

        self.widgets = Some(MarkPadWidgets {
            window,
            container: root,
            toolbar,
            open_file_chooser,
            save_file_chooser,
            editor,
            status_bar,
            status_words,
            status_pos,
            status_dirty,
            status_msg,
            find_bar,
            find_input,
            replace_input,
            match_case,
            find_prev,
            find_next,
            replace_one,
            replace_all,
            find_close,
            goto_bar,
            goto_input,
            goto_button,
            goto_close,
            outline,
        });
        self.push_selection(ui);

        self.menu_items = Some(MarkPadMenuItems {
            menu_bar,
            file_menu,
            edit_menu,
            format_menu,
            insert_menu,
            view_menu,
            help_menu,
            item_new,
            item_open,
            item_save,
            item_save_as,
            item_export_html,
            item_print,
            item_autosave,
            item_exit,
            item_undo,
            item_redo,
            item_cut,
            item_copy,
            item_paste,
            item_paste_image,
            item_copy_html,
            item_select_all,
            item_find,
            item_find_next,
            item_find_prev,
            item_replace,
            item_goto,
            item_bold,
            item_italic,
            item_strikethrough,
            item_code,
            item_h1,
            item_h2,
            item_h3,
            item_indent,
            item_outdent,
            item_link,
            item_image,
            item_table,
            item_rule,
            item_row_above,
            item_row_below,
            item_row_delete,
            item_col_left,
            item_col_right,
            item_col_delete,
            item_theme_toggle,
            item_theme_system,
            item_word_wrap,
            item_outline,
            item_zoom_in,
            item_zoom_out,
            item_zoom_reset,
            item_spell_check,
            item_about,
        });

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(widgets) = self.widgets else {
            return Ok(AppFlow::Continue);
        };

        if matches!(
            &event,
            UiEvent::MenuItemSelected { .. }
                | UiEvent::ToolActivated { .. }
                | UiEvent::ToolToggled { .. }
                | UiEvent::Clicked { .. }
                | UiEvent::CloseRequested { .. }
                | UiEvent::KeyDown { ctrl: true, .. }
        ) {
            self.read_native_selection(ui);
        }

        match event {
            // Typing in editor
            UiEvent::TextChanged { widget_id, text } if widget_id == widgets.editor => {
                self.handle_editor_text(ui, &text)?;
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == widgets.find_input => {
                self.find_text = text;
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == widgets.replace_input => {
                self.replace_text = text;
            }
            UiEvent::TextSubmitted { widget_id, text } if widget_id == widgets.find_input => {
                self.find_text = text;
                self.find_step(ui, true)?;
            }
            UiEvent::TextSubmitted { widget_id, text } if widget_id == widgets.replace_input => {
                self.replace_text = text;
                self.replace_one(ui)?;
            }
            UiEvent::TextSubmitted { widget_id, text } if widget_id == widgets.goto_input => {
                self.go_to_line(ui, &text)?;
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == widgets.match_case => {
                self.find_match_case = checked;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.find_next => {
                self.find_step(ui, true)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.find_prev => {
                self.find_step(ui, false)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.replace_one => {
                self.replace_one(ui)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.replace_all => {
                self.replace_all(ui)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.find_close => {
                self.hide_find(ui)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.goto_button => {
                let text = ui
                    .text(widgets.goto_input)
                    .map(|t| t.to_owned())
                    .unwrap_or_default();
                self.go_to_line(ui, &text)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == widgets.goto_close => {
                self.hide_goto(ui)?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            }
            | UiEvent::Activated {
                widget_id,
                index: Some(index),
            } if widget_id == widgets.outline => {
                self.jump_to_outline(ui, index)?;
            }
            UiEvent::TimerFired { timer, .. } if Some(timer) == self.watch_timer => {
                self.on_watch_tick(ui)?;
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.pending_reload_token == Some(token) =>
            {
                self.pending_reload_token = None;
                if confirmed {
                    self.reload_from_disk(ui)?;
                } else {
                    // Declining a destructive reload is not permission to
                    // overwrite the outside edit on the next autosave tick.
                    self.disk_stamp = self.doc.path().and_then(DiskStamp::of);
                    if self.autosave {
                        self.toggle_autosave(ui)?;
                    }
                    self.status_message = Some(
                        "Kept your edits; autosave is off. Save explicitly to overwrite the disk copy".to_owned(),
                    );
                    self.sync_shell(ui)?;
                }
            }
            UiEvent::FileDialogResponse { token, paths }
                if self.pending_export_token == Some(token) =>
            {
                self.pending_export_token = None;
                if let Some(path) = paths.first() {
                    self.write_html_export(ui, path)?;
                }
            }

            // Toolbar activations
            UiEvent::ToolActivated { widget_id, tool_id }
            | UiEvent::ToolToggled {
                widget_id, tool_id, ..
            } if widget_id == widgets.toolbar => match tool_id {
                TOOL_NEW => self.request_new_document(ui)?,
                TOOL_OPEN => self.request_open_dialog(ui, widgets.open_file_chooser)?,
                TOOL_SAVE => self.save(ui)?,
                TOOL_UNDO => self.undo(ui)?,
                TOOL_REDO => self.redo(ui)?,
                TOOL_BOLD => self.toggle_bold(ui)?,
                TOOL_ITALIC => self.toggle_italic(ui)?,
                TOOL_STRIKE => self.toggle_strikethrough(ui)?,
                TOOL_CODE => self.toggle_code(ui)?,
                TOOL_H1 => self.set_heading(ui, 1)?,
                TOOL_H2 => self.set_heading(ui, 2)?,
                TOOL_H3 => self.set_heading(ui, 3)?,
                TOOL_BULLET => self.toggle_bullet_list(ui)?,
                TOOL_NUMBERED => self.toggle_numbered_list(ui)?,
                TOOL_TASK => self.toggle_task_list(ui)?,
                TOOL_QUOTE => self.toggle_quote(ui)?,
                TOOL_LINK => self.insert_link(ui, "https://")?,
                TOOL_IMAGE => self.insert_image(ui, "image", "image.png")?,
                TOOL_TABLE => self.insert_table(ui, 3, 3)?,
                TOOL_RULE => self.insert_rule(ui)?,
                TOOL_THEME => self.toggle_theme(ui)?,
                _ => {}
            },

            // Menu item selections
            UiEvent::MenuItemSelected { item_id, .. } => {
                if let Some(menus) = self.menu_items {
                    if item_id == menus.item_new {
                        self.request_new_document(ui)?;
                    } else if item_id == menus.item_open {
                        self.request_open_dialog(ui, widgets.open_file_chooser)?;
                    } else if item_id == menus.item_save {
                        self.save(ui)?;
                    } else if item_id == menus.item_save_as {
                        self.save_as_prompt(ui)?;
                    } else if item_id == menus.item_export_html {
                        self.export_html(ui)?;
                    } else if item_id == menus.item_print {
                        self.print(ui)?;
                    } else if item_id == menus.item_autosave {
                        self.toggle_autosave(ui)?;
                    } else if item_id == menus.item_paste_image {
                        if !self.paste_image(ui)? {
                            self.status_message = Some("The clipboard has no image".to_owned());
                            self.sync_shell(ui)?;
                        }
                    } else if item_id == menus.item_copy_html {
                        self.copy_as_html(ui)?;
                    } else if item_id == menus.item_find {
                        self.show_find(ui, false)?;
                    } else if item_id == menus.item_find_next {
                        self.find_step(ui, true)?;
                    } else if item_id == menus.item_find_prev {
                        self.find_step(ui, false)?;
                    } else if item_id == menus.item_replace {
                        self.show_find(ui, true)?;
                    } else if item_id == menus.item_goto {
                        self.show_goto(ui)?;
                    } else if item_id == menus.item_indent {
                        self.indent_list(ui, false)?;
                    } else if item_id == menus.item_outdent {
                        self.indent_list(ui, true)?;
                    } else if item_id == menus.item_row_above {
                        self.table_command(ui, "Inserted row above", |d| {
                            d.table_insert_row(false)
                        })?;
                    } else if item_id == menus.item_row_below {
                        self.table_command(ui, "Inserted row below", |d| d.table_insert_row(true))?;
                    } else if item_id == menus.item_row_delete {
                        self.table_command(ui, "Deleted row", Document::table_delete_row)?;
                    } else if item_id == menus.item_col_left {
                        self.table_command(ui, "Inserted column left", |d| {
                            d.table_insert_column(false)
                        })?;
                    } else if item_id == menus.item_col_right {
                        self.table_command(ui, "Inserted column right", |d| {
                            d.table_insert_column(true)
                        })?;
                    } else if item_id == menus.item_col_delete {
                        self.table_command(ui, "Deleted column", Document::table_delete_column)?;
                    } else if item_id == menus.item_outline {
                        self.toggle_outline(ui)?;
                    } else if item_id == menus.item_zoom_in {
                        self.set_zoom(ui, self.zoom + 0.1)?;
                    } else if item_id == menus.item_zoom_out {
                        self.set_zoom(ui, self.zoom - 0.1)?;
                    } else if item_id == menus.item_zoom_reset {
                        self.set_zoom(ui, 1.0)?;
                    } else if item_id == menus.item_spell_check {
                        self.toggle_spell_check(ui)?;
                    } else if item_id == menus.item_exit {
                        if self.doc.is_dirty() {
                            let token = ui.show_confirm_dialog(
                                "Unsaved Changes",
                                "The document has unsaved changes. Discard and quit?",
                            )?;
                            self.pending_close_token = Some(token);
                        } else {
                            self.remember_caret(ui);
                            let _ = ui.set_close_guard(widgets.window, false);
                            self.close_guarded = false;
                            ui.remove(widgets.window)?;
                            return Ok(AppFlow::Exit);
                        }
                    } else if item_id == menus.item_undo {
                        self.undo(ui)?;
                    } else if item_id == menus.item_redo {
                        self.redo(ui)?;
                    } else if item_id == menus.item_cut {
                        let sel = self.doc.selection();
                        if !sel.is_empty() {
                            let text = self.doc.text()[sel.clone()].to_owned();
                            let _ = ui.backend_mut().set_clipboard_text(&text);
                            self.doc.replace(sel.clone(), "", sel.start..sel.start);
                            self.sync_editor_and_runs(ui)?;
                        }
                    } else if item_id == menus.item_copy {
                        let sel = self.doc.selection();
                        if !sel.is_empty() {
                            let text = self.doc.text()[sel].to_owned();
                            let _ = ui.backend_mut().set_clipboard_text(&text);
                        }
                    } else if item_id == menus.item_paste {
                        self.paste(ui)?;
                    } else if item_id == menus.item_select_all {
                        let len = self.doc.text().len();
                        self.doc.set_selection(0..len);
                        self.sync_shell(ui)?;
                    } else if item_id == menus.item_bold {
                        self.toggle_bold(ui)?;
                    } else if item_id == menus.item_italic {
                        self.toggle_italic(ui)?;
                    } else if item_id == menus.item_strikethrough {
                        self.toggle_strikethrough(ui)?;
                    } else if item_id == menus.item_code {
                        self.toggle_code(ui)?;
                    } else if item_id == menus.item_h1 {
                        self.set_heading(ui, 1)?;
                    } else if item_id == menus.item_h2 {
                        self.set_heading(ui, 2)?;
                    } else if item_id == menus.item_h3 {
                        self.set_heading(ui, 3)?;
                    } else if item_id == menus.item_link {
                        self.insert_link(ui, "https://")?;
                    } else if item_id == menus.item_image {
                        self.insert_image(ui, "image", "image.png")?;
                    } else if item_id == menus.item_table {
                        self.insert_table(ui, 3, 3)?;
                    } else if item_id == menus.item_rule {
                        self.insert_rule(ui)?;
                    } else if item_id == menus.item_theme_toggle {
                        self.toggle_theme(ui)?;
                    } else if item_id == menus.item_theme_system {
                        self.follow_system_theme = true;
                        if let Some(sys) = ui.system_theme_mode() {
                            self.set_theme_mode(ui, sys)?;
                        }
                    } else if item_id == menus.item_word_wrap {
                        self.toggle_word_wrap();
                        self.sync_shell(ui)?;
                    } else if item_id == menus.item_about {
                        self.status_message =
                            Some("Markdown Editor v1.0 — Live Markdown Word Processor".to_owned());
                        self.sync_shell(ui)?;
                    }
                }
            }

            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == widgets.open_file_chooser => {
                self.request_open_file(ui, PathBuf::from(path))?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: None,
                ..
            } if widget_id == widgets.open_file_chooser => {}

            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == widgets.save_file_chooser => {
                self.save_as(ui, Path::new(&path))?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: None,
                ..
            } if widget_id == widgets.save_file_chooser => {}

            // Drag and drop
            UiEvent::FilesDropped {
                widget_id: _,
                paths,
            } => {
                let path_bufs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
                if path_bufs.len() == 1 && is_markdown_file(&path_bufs[0]) {
                    self.request_open_file(ui, path_bufs[0].clone())?;
                } else {
                    let offset = self.doc.selection().end;
                    self.doc.apply_drop(offset, &DropPayload::Files(path_bufs));
                    self.sync_editor_and_runs(ui)?;
                }
            }

            // System theme changes
            UiEvent::ThemeChanged { mode, .. } => {
                if self.follow_system_theme {
                    self.set_theme_mode(ui, mode)?;
                }
            }

            // Close guard prompt
            UiEvent::CloseRequested { widget_id } if widget_id == widgets.window => {
                if self.doc.is_dirty() {
                    let token = ui.show_confirm_dialog(
                        "Unsaved Changes",
                        "The document has unsaved changes. Discard and quit?",
                    )?;
                    self.pending_close_token = Some(token);
                } else {
                    self.remember_caret(ui);
                    let _ = ui.set_close_guard(widgets.window, false);
                    self.close_guarded = false;
                    ui.remove(widgets.window)?;
                    return Ok(AppFlow::Exit);
                }
            }

            // Confirm dialog response
            UiEvent::DialogResponse { token, confirmed }
                if self.pending_close_token == Some(token) =>
            {
                self.pending_close_token = None;
                if confirmed {
                    self.remember_caret(ui);
                    let _ = ui.set_close_guard(widgets.window, false);
                    self.close_guarded = false;
                    ui.remove(widgets.window)?;
                    return Ok(AppFlow::Exit);
                }
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.pending_new_token == Some(token) =>
            {
                self.pending_new_token = None;
                if confirmed {
                    self.new_document(ui)?;
                }
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.pending_open_token == Some(token) =>
            {
                self.pending_open_token = None;
                if confirmed {
                    ui.activate(widgets.open_file_chooser)?;
                }
            }
            UiEvent::DialogResponse { token, confirmed }
                if self.pending_open_file_token.as_ref().map(|(t, _)| *t) == Some(token) =>
            {
                if let Some((_, path)) = self.pending_open_file_token.take() {
                    if confirmed {
                        self.open_file(ui, &path)?;
                    }
                }
            }

            UiEvent::WindowClosed { widget_id } if widget_id == widgets.window => {
                return Ok(AppFlow::Exit);
            }

            // A Shift+Tab whose tab the control inserts outdents instead.
            UiEvent::KeyDown {
                widget_id,
                ref key,
                ctrl: false,
                shift,
                ..
            } if widget_id == widgets.editor
                && (key.eq_ignore_ascii_case("tab")
                    || key.eq_ignore_ascii_case("ISO_Left_Tab")
                    || key == "\t"
                    || key == "U+0009") =>
            {
                self.shift_tab_pending = shift || key.eq_ignore_ascii_case("ISO_Left_Tab");
            }
            UiEvent::KeyDown {
                widget_id, ref key, ..
            } if key.eq_ignore_ascii_case("escape")
                && (widget_id == widgets.find_input
                    || widget_id == widgets.replace_input
                    || widget_id == widgets.goto_input) =>
            {
                self.hide_find(ui)?;
                self.hide_goto(ui)?;
            }

            // Keyboard shortcut fallbacks
            UiEvent::KeyDown {
                key,
                ctrl: true,
                shift,
                ..
            } => {
                if key.eq_ignore_ascii_case("n") {
                    self.request_new_document(ui)?;
                } else if key.eq_ignore_ascii_case("o") {
                    self.request_open_dialog(ui, widgets.open_file_chooser)?;
                } else if key.eq_ignore_ascii_case("s") {
                    if shift {
                        self.save_as_prompt(ui)?;
                    } else {
                        self.save(ui)?;
                    }
                } else if key.eq_ignore_ascii_case("z") {
                    self.undo(ui)?;
                } else if key.eq_ignore_ascii_case("y") {
                    self.redo(ui)?;
                } else if key.eq_ignore_ascii_case("b") {
                    self.toggle_bold(ui)?;
                } else if key.eq_ignore_ascii_case("i") {
                    self.toggle_italic(ui)?;
                } else if key.eq_ignore_ascii_case("k") {
                    self.insert_link(ui, "https://")?;
                } else if key.eq_ignore_ascii_case("t") {
                    self.toggle_theme(ui)?;
                } else if key.eq_ignore_ascii_case("f") {
                    self.show_find(ui, false)?;
                } else if key.eq_ignore_ascii_case("h") {
                    self.show_find(ui, true)?;
                } else if key.eq_ignore_ascii_case("g") {
                    self.show_goto(ui)?;
                }
            }

            _ => {}
        }

        Ok(AppFlow::Continue)
    }

    fn finish(&mut self) {
        // Persistence upon app termination if any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_marker_runs_are_monospace_and_full_scale() {
        let text = "| A | B |\n|---|---|\n| 1 | 2 |\n";
        let doc = Document::from_text(text);
        let runs = spans_to_text_runs(&doc.spans(), ThemeMode::Light);
        assert!(!runs.is_empty());
        let pipe_runs: Vec<&TextRun> = runs
            .iter()
            .filter(|r| {
                let slice = &text[r.range.clone()];
                slice.contains('|') || slice.contains("---")
            })
            .collect();
        assert!(!pipe_runs.is_empty());
        for run in pipe_runs {
            assert!(run.style.monospace, "table markers must be monospace");
            assert_eq!(
                run.style.scale, None,
                "table markers must not be scaled down"
            );
        }
    }

    #[test]
    fn sample_markdown_table_runs_align_without_scale_down() {
        let doc = Document::from_text(SAMPLE_MARKDOWN);
        let spans = doc.spans();
        let runs = spans_to_text_runs(&spans, ThemeMode::Light);
        let table_start = SAMPLE_MARKDOWN
            .find("| Platform |")
            .expect("sample table header");
        let table_end = SAMPLE_MARKDOWN
            .find("AT-SPI            |")
            .map(|p| p + "AT-SPI            |".len())
            .expect("sample table end");
        let table_runs: Vec<&TextRun> = runs
            .iter()
            .filter(|r| r.range.end > table_start && r.range.start < table_end)
            .collect();
        assert!(!table_runs.is_empty());
        for run in &table_runs {
            let slice = &SAMPLE_MARKDOWN[run.range.clone()];
            assert!(
                run.style.monospace,
                "expected monospace on sample table slice {slice:?}, got {:?}",
                run.style
            );
            assert_eq!(
                run.style.scale, None,
                "expected scale None on sample table slice {slice:?}, got {:?}",
                run.style
            );
        }
        let mut zoomed_runs = runs;
        apply_zoom(&mut zoomed_runs, 1.5, SAMPLE_MARKDOWN.len());
        assert_eq!(zoomed_runs[0].range, 0..SAMPLE_MARKDOWN.len());
        assert_eq!(zoomed_runs[0].style.scale, Some(1.5));
        for run in zoomed_runs
            .iter()
            .skip(1)
            .filter(|r| r.range.end > table_start && r.range.start < table_end)
        {
            assert!(
                run.style.monospace,
                "zoomed sample table slice {:?} lost monospace",
                &SAMPLE_MARKDOWN[run.range.clone()]
            );
            assert_eq!(
                run.style.scale,
                Some(1.5),
                "zoomed sample table slice {:?} must keep uniform 1.5x scale",
                &SAMPLE_MARKDOWN[run.range.clone()]
            );
        }
    }

    #[test]
    fn table_runs_have_header_and_alternating_row_backgrounds() {
        let mut doc = Document::from_text("");
        doc.insert_table(2, 2);
        let inserted = doc.text();
        assert!(
            inserted.contains("| Column 1 | Column 2 |"),
            "unexpected table header: {inserted:?}"
        );
        assert!(
            inserted.contains("| -------- | -------- |"),
            "delimiter row must pad to header width: {inserted:?}"
        );

        let text = "| Name | Role |\n| ---- | ---- |\n| Ada | Eng |\n| Bob | Ops |\n";
        let styled_doc = Document::from_text(text);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let runs = spans_to_text_runs(&styled_doc.spans(), mode);
            let top_style_for = |needle: &str| -> TextStyle {
                let start = text.find(needle).expect("needle present");
                let mut merged = TextStyle::new();
                for run in runs.iter().filter(|r| r.range.contains(&start)) {
                    if let Some(bg) = run.style.bg_color {
                        merged.bg_color = Some(bg);
                    }
                    if let Some(fg) = run.style.fg_color {
                        merged.fg_color = Some(fg);
                    }
                    if run.style.bold {
                        merged.bold = true;
                    }
                    if run.style.monospace {
                        merged.monospace = true;
                    }
                }
                merged
            };
            let head_style = top_style_for("Name");
            let head_bg = head_style.bg_color.expect("header bg_color");
            assert!(head_style.bold && head_style.monospace);
            let row1_bg = top_style_for("Ada").bg_color.expect("row1 bg_color");
            let row2_bg = top_style_for("Bob").bg_color.expect("row2 bg_color");
            assert_ne!(head_bg, row1_bg, "header and first body row must differ");
            assert_ne!(
                row1_bg, row2_bg,
                "consecutive body rows must alternate backgrounds"
            );

            let pipe_start = text.find("| Ada").expect("row pipe");
            let pipe_run = runs
                .iter()
                .rfind(|r| r.range.contains(&pipe_start))
                .expect("row pipe run");
            assert_eq!(
                pipe_run.style.bg_color,
                Some(row1_bg),
                "table pipes must share their row background color"
            );
        }
    }

    #[test]
    fn save_on_untitled_document_does_not_write_to_cwd_and_clears_dirty_after_save() {
        use native_gui::backend::mock::MockBackend;

        let cwd_untitled = PathBuf::from("Untitled.md");
        let _ = fs::remove_file(&cwd_untitled);

        let temp_dir = std::env::temp_dir().join(format!(
            "md_editor_test_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data_dir = temp_dir.join("app_data");
        let _ = fs::create_dir_all(&data_dir);

        let mut ui = Ui::new(MockBackend::default().with_data_dir(&data_dir));
        let mut app = MarkPad::new();
        app.build(&mut ui).expect("build");

        // Type something so the document is dirty
        app.handle_editor_text(&mut ui, "New unsaved content")
            .expect("type");
        assert!(app.is_dirty());
        let widgets = app.widgets.expect("widgets");
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "• edited");
        assert!(app.doc.title().starts_with("• "));

        // Attempt Save: must NOT write Untitled.md to cwd, must prompt chooser
        app.save(&mut ui).expect("save prompt");
        assert!(
            !cwd_untitled.exists(),
            "Save on untitled must not silently write Untitled.md in cwd (B-1458)"
        );
        assert!(
            app.is_dirty(),
            "Document must remain dirty while chooser is open"
        );
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "• edited");

        // Cancel the chooser: document remains unsaved and dirty
        app.process_event(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: widgets.save_file_chooser,
                selected: None,
                index: None,
            },
        )
        .expect("cancel");
        assert!(!cwd_untitled.exists());
        assert!(app.is_dirty());
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "• edited");
        assert!(app.doc.title().starts_with("• "));

        // Provide a real path from the chooser
        let save_target = temp_dir.join("saved_document.md");

        app.process_event(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: widgets.save_file_chooser,
                selected: Some(save_target.to_string_lossy().into_owned()),
                index: None,
            },
        )
        .expect("save as selection");

        // File must exist on disk with the content
        assert!(save_target.exists());
        assert_eq!(
            fs::read_to_string(&save_target).unwrap(),
            "New unsaved content"
        );

        // Dirty marker must be cleared from document, window title, and status bar
        assert!(!app.is_dirty());
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "Saved");
        assert!(!app.doc.title().starts_with("• "));
        assert!(app.doc.title().starts_with("saved_document.md"));

        // Cleanup
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::remove_file(&cwd_untitled);
    }

    #[test]
    fn save_on_saved_document_writes_in_place_and_clears_dirty() {
        use native_gui::backend::mock::MockBackend;

        let temp_dir = std::env::temp_dir().join(format!(
            "md_editor_saved_test_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let data_dir = temp_dir.join("app_data");
        let _ = fs::create_dir_all(&data_dir);
        let doc_path = temp_dir.join("existing.md");
        fs::write(&doc_path, "Initial").expect("seed");

        let mut ui = Ui::new(MockBackend::default().with_data_dir(&data_dir));
        let mut app = MarkPad::from_file(&doc_path).expect("open");
        app.build(&mut ui).expect("build");

        assert!(!app.is_dirty());
        let widgets = app.widgets.expect("widgets");
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "Saved");

        // Type edits
        app.handle_editor_text(&mut ui, "Initial and modified")
            .expect("type");
        assert!(app.is_dirty());
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "• edited");
        assert!(app.doc.title().starts_with("• "));

        // Save in place
        app.save(&mut ui).expect("save");

        assert!(!app.is_dirty());
        assert_eq!(ui.text(widgets.status_dirty).unwrap(), "Saved");
        assert!(!app.doc.title().starts_with("• "));
        assert_eq!(
            fs::read_to_string(&doc_path).unwrap(),
            "Initial and modified"
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_b1457_markdown_editor_new_and_open_guard_unsaved_changes() {
        use native_gui::backend::mock::MockBackend;

        let data_dir = std::env::temp_dir().join(format!(
            "md_editor_b1457_test_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::create_dir_all(&data_dir);
        let mut ui = Ui::new(MockBackend::default().with_data_dir(&data_dir));
        let mut app = MarkPad::default();
        app.build(&mut ui).expect("build");

        // Document dirty after typing
        app.handle_editor_text(&mut ui, "Unsaved text")
            .expect("type");
        assert!(app.is_dirty());

        // Requesting New while dirty must raise confirm dialog and preserve content
        app.request_new_document(&mut ui).expect("request new");
        assert!(
            app.pending_new_token.is_some(),
            "pending_new_token must be set"
        );
        assert_eq!(
            app.text(),
            "Unsaved text",
            "content must remain intact before confirmation"
        );

        // Cancel confirm: content preserved, token cleared
        let token = app.pending_new_token.unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::DialogResponse {
                token,
                confirmed: false,
            },
        )
        .expect("handle dialog cancel");
        assert!(app.pending_new_token.is_none());
        assert_eq!(app.text(), "Unsaved text");

        // Confirm New: document is cleared
        app.request_new_document(&mut ui)
            .expect("request new again");
        let token = app.pending_new_token.unwrap();
        app.handle_event(
            &mut ui,
            UiEvent::DialogResponse {
                token,
                confirmed: true,
            },
        )
        .expect("handle dialog confirm");
        assert_eq!(app.text(), "");
        assert!(!app.is_dirty());
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn print_reports_unsupported_external_opener_error_in_status() {
        use native_gui::backend::mock::MockBackend;

        fn fail_unsupported(path: &Path) -> io::Result<()> {
            assert!(
                path.is_file(),
                "print view HTML should exist before opener runs"
            );
            let _ = fs::remove_file(path);
            open_with_os_unsupported(path)
        }

        let err = open_with_os_unsupported(Path::new("print.html"))
            .expect_err("browser opener must refuse with Unsupported");
        assert_eq!(err.kind(), io::ErrorKind::Unsupported);

        let data_dir = std::env::temp_dir().join(format!(
            "md_editor_b1717_test_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::create_dir_all(&data_dir);
        let mut ui = Ui::new(MockBackend::default().with_data_dir(&data_dir));
        let mut app = MarkPad::default();
        app.build(&mut ui).expect("build");
        app.external_opener = fail_unsupported;

        app.print(&mut ui).expect("print handles opener failure");
        let widgets = app.widgets.expect("widgets");
        let status = ui.text(widgets.status_msg).expect("status text");
        assert!(
            status.starts_with("Print failed:") && status.contains("not supported in the browser"),
            "unexpected print error status: {status}"
        );

        let _ = fs::remove_dir_all(&data_dir);
    }
}
