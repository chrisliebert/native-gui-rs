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

#![allow(dead_code)]

#[path = "markdown_core.rs"]
pub mod markdown_core;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use native_gui::app::{App, AppFlow};
use native_gui::artprov::IconRole;
use native_gui::theme::{Theme, ThemeMode};
use native_gui::toolbar::{ToolDisplay, ToolId, ToolSpec, ToolbarItem};
use native_gui::widgets::{Color, ContainerDirection, TextRun, TextStyle};
use native_gui::{
    Backend, FileChooserMode, GuiError, GuiResult, MenuId, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};

use markdown_core::{
    is_markdown_file, Document, DropPayload, InlineFormat, LinePrefix, Role, Span, Stats,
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
// Spans to TextRuns conversion
// ---------------------------------------------------------------------------

/// Maps semantic [`Span`]s into presentation [`TextRun`]s resolved for `mode`.
pub fn spans_to_text_runs(spans: &[Span], mode: ThemeMode) -> Vec<TextRun> {
    let colors = match mode {
        ThemeMode::Light => Theme::light().colors,
        ThemeMode::Dark => Theme::dark().colors,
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
                Role::Table => TextStyle::new().monospace(true),
                Role::TableHead => TextStyle::new().bold(true).monospace(true),
                Role::Html => TextStyle::new().monospace(true).fg_color(colors.text_muted),
                Role::Marker | Role::ListMarker | Role::TaskMarker { .. } => TextStyle::new()
                    .dimmed(true)
                    .scale(0.85)
                    .fg_color(match mode {
                        ThemeMode::Light => Color::rgb(180, 186, 194),
                        ThemeMode::Dark => Color::rgb(90, 96, 105),
                    }),
            };
            TextRun::new(span.range.clone(), style)
        })
        .collect()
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
    pub editor: WidgetId,
    pub status_bar: WidgetId,
    pub status_words: WidgetId,
    pub status_pos: WidgetId,
    pub status_dirty: WidgetId,
    pub status_msg: WidgetId,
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
    pub item_exit: MenuItemId,

    // Edit
    pub item_undo: MenuItemId,
    pub item_redo: MenuItemId,
    pub item_cut: MenuItemId,
    pub item_copy: MenuItemId,
    pub item_paste: MenuItemId,
    pub item_select_all: MenuItemId,

    // Format
    pub item_bold: MenuItemId,
    pub item_italic: MenuItemId,
    pub item_strikethrough: MenuItemId,
    pub item_code: MenuItemId,
    pub item_h1: MenuItemId,
    pub item_h2: MenuItemId,
    pub item_h3: MenuItemId,

    // Insert
    pub item_link: MenuItemId,
    pub item_image: MenuItemId,
    pub item_table: MenuItemId,
    pub item_rule: MenuItemId,

    // View
    pub item_theme_toggle: MenuItemId,
    pub item_theme_system: MenuItemId,
    pub item_word_wrap: MenuItemId,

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
    pub widgets: Option<MarkPadWidgets>,
    pub menu_items: Option<MarkPadMenuItems>,
    pub status_message: Option<String>,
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
        let doc = Document::from_text(text);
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
            widgets: None,
            menu_items: None,
            status_message: None,
        }
    }

    pub fn from_file(path: &Path) -> io::Result<Self> {
        let doc = Document::open(path)?;
        let runs = spans_to_text_runs(&doc.spans(), ThemeMode::Light);
        let words = doc.stats().words;
        let filename = path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("document");
        Ok(Self {
            doc,
            active_runs: runs,
            recent_files: RecentFiles::default(),
            theme_mode: ThemeMode::Light,
            follow_system_theme: true,
            word_wrap: true,
            close_guarded: true,
            pending_close_token: None,
            widgets: None,
            menu_items: None,
            status_message: Some(format!("{filename} — {words} words")),
        })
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
                    .with_icon(IconRole::FormatHeading)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Heading 1 (Ctrl+1)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_H2, "H2")
                    .with_icon(IconRole::FormatHeading)
                    .with_display(ToolDisplay::IconOnly)
                    .with_tooltip("Heading 2 (Ctrl+2)"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_H3, "H3")
                    .with_icon(IconRole::FormatHeading)
                    .with_display(ToolDisplay::IconOnly)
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
    }

    /// Re-renders text and styling runs into the RichText editor widget.
    pub fn sync_editor_and_runs<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.restyle();
        if let Some(widgets) = &self.widgets {
            ui.set_text(widgets.editor, self.doc.text())?;
            ui.set_rich_text_runs(widgets.editor, &self.active_runs)?;
            self.sync_chrome(ui)?;
        }
        Ok(())
    }

    /// Updates window title, status bar labels, and toolbar checked state.
    pub fn sync_chrome<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(widgets) = &self.widgets {
            // Window title with dirty bullet
            ui.set_text(widgets.window, &self.doc.title())?;

            // Status bar
            let stats = self.doc.stats();
            ui.set_text(
                widgets.status_words,
                &format!("{} words · {} chars", stats.words, stats.chars),
            )?;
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
        Ok(())
    }

    pub fn new_document<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc = Document::new();
        self.status_message = Some("New document".to_owned());
        self.sync_editor_and_runs(ui)
    }

    pub fn open_file<B: Backend>(&mut self, ui: &mut Ui<B>, path: &Path) -> GuiResult<()> {
        match Document::open(path) {
            Ok(doc) => {
                self.doc = doc;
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
                self.sync_chrome(ui)
            }
        }
    }

    pub fn save<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if self.doc.path().is_none() {
            let default_path = PathBuf::from("Untitled.md");
            return self.save_as(ui, &default_path);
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
                self.sync_chrome(ui)
            }
            Err(e) => {
                let err_msg = format!("Save failed: {e}");
                self.status_message = Some(err_msg);
                self.sync_chrome(ui)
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
                self.sync_chrome(ui)
            }
            Err(e) => {
                let err_msg = format!("Save As failed: {e}");
                self.status_message = Some(err_msg);
                self.sync_chrome(ui)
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
        self.sync_chrome(ui)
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
        self.sync_chrome(ui)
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
        self.sync_chrome(ui)
    }

    pub fn insert_rule<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.doc.insert_rule();
        self.status_message = Some("Inserted horizontal rule".to_owned());
        self.sync_editor_and_runs(ui)?;
        self.sync_chrome(ui)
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
        self.sync_chrome(ui)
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

        let editor = ui.create_with(WidgetKind::RichText, |spec| {
            spec.text = Some(self.doc.text().to_owned());
            spec.rich_text_runs = self.active_runs.clone();
        })?;
        ui.set_flex_grow(editor, 1.0)?;
        ui.set_min_size(editor, 200, 200)?;
        ui.attach(root, editor)?;

        let status_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(status_bar, ContainerDirection::Horizontal)?;
        ui.set_container_padding(status_bar, 4)?;
        ui.set_container_gap(status_bar, 16)?;
        ui.set_min_size(status_bar, 0, 26)?;
        ui.attach(root, status_bar)?;

        let stats = self.doc.stats();
        let status_words = ui.create(
            WidgetKind::Label,
            Some(&format!("{} words · {} chars", stats.words, stats.chars)),
        )?;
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
        let item_exit = ui.add_menu_item_with_shortcut(file_menu, "Exit", Some("Ctrl+Q"))?;

        let edit_menu = ui.add_submenu(menu_bar, "Edit")?;
        let item_undo = ui.add_menu_item_with_shortcut(edit_menu, "Undo", Some("Ctrl+Z"))?;
        let item_redo = ui.add_menu_item_with_shortcut(edit_menu, "Redo", Some("Ctrl+Y"))?;
        let item_cut = ui.add_menu_item_with_shortcut(edit_menu, "Cut", Some("Ctrl+X"))?;
        let item_copy = ui.add_menu_item_with_shortcut(edit_menu, "Copy", Some("Ctrl+C"))?;
        let item_paste = ui.add_menu_item_with_shortcut(edit_menu, "Paste", Some("Ctrl+V"))?;
        let item_select_all =
            ui.add_menu_item_with_shortcut(edit_menu, "Select All", Some("Ctrl+A"))?;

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

        let insert_menu = ui.add_submenu(menu_bar, "Insert")?;
        let item_link = ui.add_menu_item_with_shortcut(insert_menu, "Link...", Some("Ctrl+K"))?;
        let item_image =
            ui.add_menu_item_with_shortcut(insert_menu, "Image...", Some("Ctrl+Shift+I"))?;
        let item_table =
            ui.add_menu_item_with_shortcut(insert_menu, "Table (3x3)", Some("Ctrl+Shift+T"))?;
        let item_rule =
            ui.add_menu_item_with_shortcut(insert_menu, "Horizontal Rule", Some("Ctrl+Shift+R"))?;

        let view_menu = ui.add_submenu(menu_bar, "View")?;
        let item_theme_toggle =
            ui.add_menu_item_with_shortcut(view_menu, "Toggle Theme", Some("Ctrl+T"))?;
        let item_theme_system =
            ui.add_menu_item_with_shortcut(view_menu, "Follow System Theme", None)?;
        let item_word_wrap =
            ui.add_menu_item_with_shortcut(view_menu, "Word Wrap", Some("Ctrl+W"))?;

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

        self.widgets = Some(MarkPadWidgets {
            window,
            container: root,
            toolbar,
            open_file_chooser,
            editor,
            status_bar,
            status_words,
            status_pos,
            status_dirty,
            status_msg,
        });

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
            item_exit,
            item_undo,
            item_redo,
            item_cut,
            item_copy,
            item_paste,
            item_select_all,
            item_bold,
            item_italic,
            item_strikethrough,
            item_code,
            item_h1,
            item_h2,
            item_h3,
            item_link,
            item_image,
            item_table,
            item_rule,
            item_theme_toggle,
            item_theme_system,
            item_word_wrap,
            item_about,
        });

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(widgets) = self.widgets else {
            return Ok(AppFlow::Continue);
        };

        match event {
            // Typing in editor
            UiEvent::TextChanged { widget_id, text } if widget_id == widgets.editor => {
                let sel = self.doc.selection();
                self.doc.apply_widget_edit(&text, sel);
                self.restyle();
                ui.set_rich_text_runs(widgets.editor, &self.active_runs)?;
                self.sync_chrome(ui)?;
            }

            // Toolbar activations
            UiEvent::ToolActivated { widget_id, tool_id }
            | UiEvent::ToolToggled {
                widget_id, tool_id, ..
            } if widget_id == widgets.toolbar => match tool_id {
                TOOL_NEW => self.new_document(ui)?,
                TOOL_OPEN => ui.activate(widgets.open_file_chooser)?,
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
                        self.new_document(ui)?;
                    } else if item_id == menus.item_open {
                        ui.activate(widgets.open_file_chooser)?;
                    } else if item_id == menus.item_save {
                        self.save(ui)?;
                    } else if item_id == menus.item_save_as {
                        let default_path = PathBuf::from("Untitled.md");
                        self.save_as(ui, &default_path)?;
                    } else if item_id == menus.item_exit {
                        if self.doc.is_dirty() {
                            let token = ui.show_confirm_dialog(
                                "Unsaved Changes",
                                "The document has unsaved changes. Discard and quit?",
                            )?;
                            self.pending_close_token = Some(token);
                        } else {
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
                        if let Ok(Some(clip)) = ui.backend_mut().clipboard_text() {
                            self.doc.insert(&clip);
                            self.sync_editor_and_runs(ui)?;
                        }
                    } else if item_id == menus.item_select_all {
                        let len = self.doc.text().len();
                        self.doc.set_selection(0..len);
                        self.sync_chrome(ui)?;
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
                        self.sync_chrome(ui)?;
                    } else if item_id == menus.item_about {
                        self.status_message =
                            Some("Markdown Editor v1.0 — Live Markdown Word Processor".to_owned());
                        self.sync_chrome(ui)?;
                    }
                }
            }

            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == widgets.open_file_chooser => {
                self.open_file(ui, Path::new(&path))?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: None,
                ..
            } if widget_id == widgets.open_file_chooser => {}

            // Drag and drop
            UiEvent::FilesDropped {
                widget_id: _,
                paths,
            } => {
                let path_bufs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
                if path_bufs.len() == 1 && is_markdown_file(&path_bufs[0]) {
                    self.open_file(ui, &path_bufs[0])?;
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
                    let _ = ui.set_close_guard(widgets.window, false);
                    self.close_guarded = false;
                    ui.remove(widgets.window)?;
                    return Ok(AppFlow::Exit);
                }
            }

            UiEvent::WindowClosed { widget_id } if widget_id == widgets.window => {
                return Ok(AppFlow::Exit);
            }

            // Keyboard shortcut fallbacks
            UiEvent::KeyDown {
                key, ctrl: true, ..
            } => {
                if key.eq_ignore_ascii_case("n") {
                    self.new_document(ui)?;
                } else if key.eq_ignore_ascii_case("o") {
                    ui.activate(widgets.open_file_chooser)?;
                } else if key.eq_ignore_ascii_case("s") {
                    self.save(ui)?;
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
