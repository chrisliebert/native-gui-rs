//! File-operation UI helpers shared by the GUI shell and the mock walkthrough.
//!
//! This module (FS-004, backlog B-025) is deliberately self-contained: it
//! builds dialog widgets and formatting helpers against the public `Ui` API
//! only, so `gui_file_manager.rs` (owned by FS-003/B-024) can consume it
//! without this module knowing anything about the shell's widget graph.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use native_gui::{Backend, ContainerDirection, GuiResult, Ui, WidgetId, WidgetKind};

use crate::file_manager_core::{human_size, Entry, FileManagerModel, Fs};

/// A quick-access location shown in the places sidebar.
pub struct Place {
    pub name: String,
    pub path: PathBuf,
}

/// The filesystem root, derived from the home directory's ancestors so it is
/// correct on both Unix (`/`) and Windows (`C:\`).
pub fn root_dir() -> PathBuf {
    dirs::home_dir()
        .and_then(|home| home.ancestors().last().map(|root| root.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Quick places for the sidebar: Home, Documents, Downloads, Desktop, and the
/// filesystem root. Only directories that actually exist are returned.
pub fn places() -> Vec<Place> {
    let mut out = Vec::new();
    if let Some(home) = dirs::home_dir() {
        out.push(Place {
            name: "Home".to_string(),
            path: home,
        });
    }
    if let Some(path) = dirs::document_dir() {
        out.push(Place {
            name: "Documents".to_string(),
            path,
        });
    }
    if let Some(path) = dirs::download_dir() {
        out.push(Place {
            name: "Downloads".to_string(),
            path,
        });
    }
    if let Some(path) = dirs::desktop_dir() {
        out.push(Place {
            name: "Desktop".to_string(),
            path,
        });
    }
    out.push(Place {
        name: "Filesystem root".to_string(),
        path: root_dir(),
    });
    out.retain(|place| place.path.is_dir());
    out
}

/// Display label for a folder path: its final component, or the full path
/// when there is none (a filesystem root).
pub fn folder_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| path.to_str().unwrap_or("/").to_owned())
}

/// Composes the sidebar rows (GH-025 / FS-316): the standard quick places
/// (only directories that exist), then user bookmarks.
///
/// Home is labeled "Home" and follows the session's Home folder, so the
/// capture fixture keeps the sidebar, the Home button, and the tree root on
/// one folder. Bookmarks carry the `*` pin marker (ASCII, so it survives on
/// fonts without pictographs - B-482) and dedupe against the quick places.
pub fn place_rows(home: &Path, bookmarks: &[PathBuf]) -> Vec<Place> {
    let mut rows: Vec<Place> = Vec::new();
    for place in places() {
        let path = if place.name == "Home" {
            home.to_path_buf()
        } else {
            place.path
        };
        if !rows.iter().any(|row| row.path == path) {
            rows.push(Place {
                name: place.name,
                path,
            });
        }
    }
    for path in bookmarks {
        if !rows.iter().any(|row| row.path == *path) {
            rows.push(Place {
                name: format!("* {}", folder_label(path)),
                path: path.clone(),
            });
        }
    }
    rows
}

/// Resolves a drop on the places list (FS-317): the row actually dropped on,
/// validated as an existing directory. Returns `None` when the row is out of
/// range or not a folder, so a stray drop is ignored instead of moving files
/// somewhere unintended (the old shell always moved to Home).
pub fn place_drop_target(paths: &[PathBuf], target_index: usize) -> Option<PathBuf> {
    paths
        .get(target_index)
        .cloned()
        .filter(|path| path.is_dir())
}

/// Resolves a row drop on a file grid: the folder row under the pointer, or
/// the grid's own folder when the drop lands on a file row, a placeholder,
/// or the empty area below the last row. This is what makes dual-pane
/// left-to-right and right-to-left drags land in the other pane's folder.
pub fn grid_drop_target(entry: Option<&Entry>, current_dir: &Path) -> PathBuf {
    entry
        .filter(|entry| entry.is_dir)
        .map(|entry| entry.path.clone())
        .unwrap_or_else(|| current_dir.to_path_buf())
}

/// [`grid_drop_target`] against a browsing model's visible rows.
pub fn model_drop_target(model: &FileManagerModel, target_index: usize) -> PathBuf {
    let visible = model.visible_entries();
    grid_drop_target(
        visible.get(target_index).map(|(_, entry)| *entry),
        model.current_dir(),
    )
}

/// Paths of the dragged rows of a browsing model (visible row positions).
pub fn model_row_sources(model: &FileManagerModel, source_indices: &[usize]) -> Vec<PathBuf> {
    let visible = model.visible_entries();
    source_indices
        .iter()
        .filter_map(|&row| visible.get(row))
        .map(|(_, entry)| entry.path.clone())
        .collect()
}

/// Outcome of validating a drag-and-drop transfer before any worker starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropCheck {
    /// Transfer these sources into the destination.
    Transfer(Vec<PathBuf>),
    /// Every source already lives in the destination: nothing to do.
    AlreadyThere,
    /// The drop is refused with a user-visible reason.
    Refused(String),
}

/// Validates dropping `sources` into `dest`: refuses a folder dropped into
/// itself or one of its descendants (the same guard `move_into` and
/// `paste_into` apply), and skips sources already in `dest`.
pub fn check_drop(sources: &[PathBuf], dest: &Path) -> DropCheck {
    if sources.is_empty() {
        return DropCheck::Refused("Nothing to drop".to_owned());
    }
    if let Some(source) = sources.iter().find(|source| dest.starts_with(source)) {
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| source.display().to_string());
        return DropCheck::Refused(format!("Cannot drop {name} into itself"));
    }
    let moving: Vec<PathBuf> = sources
        .iter()
        .filter(|source| source.parent() != Some(dest))
        .cloned()
        .collect();
    if moving.is_empty() {
        DropCheck::AlreadyThere
    } else {
        DropCheck::Transfer(moving)
    }
}

/// Decodes `%XX` escapes (as in `file://` URIs); invalid escapes are kept.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Turns one dropped or pasted line into a path: plain absolute paths and
/// `file://` URIs (percent-decoded; `file:///C:/x` maps to `C:/x`). Returns
/// `None` for anything else (relative paths, other URI schemes, prose).
pub fn path_from_shell_text(line: &str) -> Option<PathBuf> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let raw = match line.strip_prefix("file://") {
        Some(rest) => {
            // `file://localhost/path` and `file:///path` both name `/path`.
            let rest = rest.strip_prefix("localhost").unwrap_or(rest);
            let decoded = percent_decode(rest);
            let bytes = decoded.as_bytes();
            if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
                decoded[1..].to_owned()
            } else {
                decoded
            }
        }
        None => line.to_owned(),
    };
    let bytes = raw.as_bytes();
    // Accept both separators' absolute forms on every host: `/x` and
    // `C:\x` / `C:/x`, so parsing does not depend on the build platform.
    let drive_absolute = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\');
    let path = PathBuf::from(&raw);
    (path.is_absolute() || raw.starts_with('/') || drive_absolute).then_some(path)
}

/// Sources of an external OS file drop (`UiEvent::FilesDropped`): the
/// dropped paths that still exist, de-duplicated in drop order.
pub fn external_drop_sources(paths: &[String], fs: &dyn Fs) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for path in paths.iter().filter_map(|path| path_from_shell_text(path)) {
        if fs.exists(&path) && !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// Text published to the OS clipboard after Copy/Cut: absolute paths, one
/// per line, so they can be pasted into a terminal, editor, or chat.
pub fn clipboard_paths_text(sources: &[PathBuf]) -> String {
    sources
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Paste sources read from clipboard text: every non-empty line must be an
/// absolute path (or `file://` URI) that exists; otherwise the text is not
/// a file list and nothing is returned.
pub fn paths_from_clipboard_text(text: &str, fs: &dyn Fs) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match path_from_shell_text(line) {
            Some(path) if fs.exists(&path) => {
                if !out.contains(&path) {
                    out.push(path);
                }
            }
            _ => return Vec::new(),
        }
    }
    out
}

/// Formats one listing row: a fixed-width kind/size column plus the name.
/// The name keeps every row text unique, so selection text can be mapped
/// back to an entry unambiguously.
pub fn format_row(entry: &Entry) -> String {
    let kind = if entry.is_dir {
        "Folder".to_string()
    } else {
        human_size(entry.size)
    };
    format!("{kind:<9} {}", entry.name)
}

/// Maps a `SelectionChanged` event back to a row position.
///
/// Prefer the backend-reported `index` (newer `UiEvent` shape); fall back to
/// matching the selected text, which works because [`format_row`] embeds the
/// unique entry name.
pub fn row_index(
    rows: &[String],
    selected: Option<&str>,
    event_index: Option<usize>,
) -> Option<usize> {
    if let Some(index) = event_index {
        if index < rows.len() {
            return Some(index);
        }
    }
    selected.and_then(|text| rows.iter().position(|row| row == text))
}

/// Copy progress as a whole-number percentage (0–100).
pub fn progress_percent(done: u64, total: u64) -> u8 {
    // A zero total means there is nothing to copy, which counts as complete.
    (done * 100)
        .checked_div(total)
        .map(|percent| percent.min(100) as u8)
        .unwrap_or(100)
}

/// Short, portable type tag for file-grid rows (first-cut icon substitute;
/// native per-type icons remain a later enhancement, PRD GH "native
/// file-type icons" P2).
///
/// Deliberately plain ASCII: the Win32 file grid is a classic GDI list box
/// with no color-emoji fallback, so the earlier emoji set (folder/picture/
/// note glyphs) rendered as tofu boxes on the Windows lane (B-482). Tags read
/// the same on every backend.
pub fn type_tag(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "dir";
    }
    let lower = name.to_lowercase();
    if let Some(ext) = lower.rsplit('.').next() {
        match ext {
            "png" | "jpg" | "jpeg" | "gif" | "svg" | "bmp" | "webp" => return "img",
            "txt" | "md" | "rs" | "toml" | "json" | "yaml" | "yml" => return "txt",
            "zip" | "tar" | "gz" | "xz" | "7z" => return "zip",
            "mp3" | "wav" | "flac" | "ogg" => return "snd",
            "mp4" | "mkv" | "webm" | "mov" => return "vid",
            "pdf" => return "pdf",
            _ => {}
        }
    }
    "file"
}

/// Widgets of the shared prompt/confirm dialog window.
///
/// The dialog is created once and shown/hidden on demand: on GTK, `remove`
/// does not destroy a top-level window, so show/hide is the portable
/// lifecycle. The text input doubles as the name field for prompts and is
/// simply left blank for confirmations.
pub struct DialogWidgets {
    pub window: WidgetId,
    pub message: WidgetId,
    pub input: WidgetId,
    pub ok: WidgetId,
    pub cancel: WidgetId,
    content: WidgetId,
    button_bar: WidgetId,
    message_lines: RefCell<Vec<WidgetId>>,
    message_text: RefCell<String>,
    mode: Cell<DialogMode>,
    size: Cell<(i32, i32)>,
    /// Whether the dialog is currently shown (FS-312). Interior mutability
    /// keeps the shared helpers' `&DialogWidgets` signatures, so the shell
    /// can ask the dialog whether Escape and Enter belong to it.
    visible: Cell<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogMode {
    Prompt,
    Confirm,
    Message,
}

impl DialogWidgets {
    /// True while the dialog is shown (after [`show_dialog`], before
    /// [`hide_dialog`]).
    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }
}

/// Creates (but keeps hidden) the shared prompt/confirm dialog window.
///
/// The window starts with its own title ("File Manager dialog") so it is
/// never mistaken for the main window; each presentation sets the specific
/// title (FS-319).
pub fn build_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<DialogWidgets> {
    let window = ui.create(WidgetKind::Window, Some("File Manager dialog"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    let message = ui.create(WidgetKind::Container, None)?;
    let input = ui.create(WidgetKind::TextInput, None)?;
    let buttons = ui.create(WidgetKind::Container, None)?;
    let ok = ui.create(WidgetKind::Button, Some("OK"))?;
    let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_direction(message, ContainerDirection::Vertical)?;
    ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
    ui.attach(window, container)?;
    ui.attach(container, message)?;
    ui.attach(container, input)?;
    ui.attach(container, buttons)?;
    ui.attach(buttons, ok)?;
    ui.attach(buttons, cancel)?;
    ui.set_size(window, 460, 240)?;
    ui.set_layout_root(window)?;
    ui.hide(window)?;
    let dialog = DialogWidgets {
        window,
        message,
        input,
        ok,
        cancel,
        content: container,
        button_bar: buttons,
        message_lines: RefCell::new(Vec::new()),
        message_text: RefCell::new(String::new()),
        mode: Cell::new(DialogMode::Prompt),
        size: Cell::new((460, 240)),
        visible: Cell::new(false),
    };
    layout_dialog(ui, &dialog)?;
    Ok(dialog)
}

/// Presents the shared dialog as a prompt (FS-312): title, message, and an
/// editable input pre-filled with `prefill`, plus OK/Cancel.
///
/// Focus moves into the input so typing lands in the field, Enter submits
/// through `TextSubmitted`, and Escape cancels. The blank input of a
/// confirmation keeps those keys out of the file listing, which is why focus
/// does not go to the OK button (a plain button has no Enter-to-default
/// behavior on every lane).
pub fn show_dialog<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    title: &str,
    message: &str,
    prefill: &str,
) -> GuiResult<()> {
    ui.set_text(dialog.window, title)?;
    ui.set_text(dialog.input, prefill)?;
    ui.set_text(dialog.ok, "OK")?;
    *dialog.message_text.borrow_mut() = message.to_owned();
    dialog.mode.set(DialogMode::Prompt);
    ui.show(dialog.input)?;
    ui.show(dialog.cancel)?;
    layout_dialog(ui, dialog)?;
    ui.show(dialog.window)?;
    ui.focus(dialog.input)?;
    dialog.visible.set(true);
    Ok(())
}

/// Presents the shared dialog as a prompt (FS-312): title, message, and an
/// editable input pre-filled with `prefill`, plus OK/Cancel. Alias for [`show_dialog`].
pub fn show_prompt<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    title: &str,
    message: &str,
    prefill: &str,
) -> GuiResult<()> {
    show_dialog(ui, dialog, title, message, prefill)
}

/// Presents a confirmation (FS-319): title, message, and OK/Cancel with no
/// input field - the blank input prompts show is hidden, and focus sits on
/// OK so the keyboard can confirm.
pub fn show_confirm<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    title: &str,
    message: &str,
) -> GuiResult<()> {
    ui.set_text(dialog.window, title)?;
    ui.set_text(dialog.input, "")?;
    let ok_text = if title.to_ascii_lowercase().contains("delete") {
        "Delete"
    } else {
        "OK"
    };
    ui.set_text(dialog.ok, ok_text)?;
    *dialog.message_text.borrow_mut() = message.to_owned();
    dialog.mode.set(DialogMode::Confirm);
    ui.hide(dialog.input)?;
    ui.show(dialog.cancel)?;
    layout_dialog(ui, dialog)?;
    ui.show(dialog.window)?;
    ui.focus(dialog.ok)?;
    dialog.visible.set(true);
    Ok(())
}

/// Presents a delete confirmation dialog (FS-319): title "Delete", message,
/// and action buttons "Delete" and "Cancel" with focus on "Delete".
pub fn show_delete_confirm<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    message: &str,
) -> GuiResult<()> {
    show_confirm(ui, dialog, "Delete", message)?;
    ui.set_text(dialog.ok, "Delete")?;
    Ok(())
}

/// Presents a message (FS-319): title, message, and a single OK button -
/// About and Properties need no input and no cancel.
pub fn show_message<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    title: &str,
    message: &str,
) -> GuiResult<()> {
    ui.set_text(dialog.window, title)?;
    ui.set_text(dialog.input, "")?;
    ui.set_text(dialog.ok, "OK")?;
    *dialog.message_text.borrow_mut() = message.to_owned();
    dialog.mode.set(DialogMode::Message);
    ui.hide(dialog.input)?;
    ui.hide(dialog.cancel)?;
    layout_dialog(ui, dialog)?;
    ui.show(dialog.window)?;
    ui.focus(dialog.ok)?;
    dialog.visible.set(true);
    Ok(())
}

/// Reflows the currently shown dialog after its native window is resized.
pub fn resize_dialog<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    width: i32,
    height: i32,
) -> GuiResult<()> {
    if dialog.is_visible() && width > 0 && height > 0 {
        dialog.size.set((width, height));
        layout_dialog(ui, dialog)?;
    }
    Ok(())
}

fn layout_dialog<B: Backend>(ui: &mut Ui<B>, dialog: &DialogWidgets) -> GuiResult<()> {
    let (requested_width, requested_height) = dialog.size.get();
    let width = requested_width.max(220);
    let content_width = width - 32;
    let lines = wrap_dialog_message(&dialog.message_text.borrow(), content_width);
    for line_id in dialog.message_lines.borrow_mut().drain(..) {
        ui.remove(line_id)?;
    }

    for line in &lines {
        let line_id = ui.create(WidgetKind::Label, Some(line))?;
        ui.attach(dialog.message, line_id)?;
        dialog.message_lines.borrow_mut().push(line_id);
    }

    let message_height = lines.len() as i32 * 20;
    let mode = dialog.mode.get();
    let minimum_height = match mode {
        DialogMode::Prompt => 120 + message_height,
        DialogMode::Confirm | DialogMode::Message => 76 + message_height,
    };
    let height = requested_height.max(minimum_height);
    ui.set_size(dialog.window, width, height)?;
    ui.compute_layout(dialog.window, width as f32, height as f32)?;

    ui.set_size(dialog.content, width, height)?;
    ui.set_position(dialog.content, 0, 0)?;
    ui.set_size(dialog.message, content_width, message_height.max(20))?;
    ui.set_position(dialog.message, 16, 16)?;

    let input_y = 16 + message_height + 12;
    ui.set_size(dialog.input, content_width, 32)?;
    ui.set_position(dialog.input, 16, input_y)?;

    ui.set_size(dialog.button_bar, content_width, 32)?;
    ui.set_position(dialog.button_bar, 16, height - 48)?;
    ui.set_size(dialog.ok, 84, 32)?;
    ui.set_position(dialog.ok, content_width - 84, 0)?;
    if mode != DialogMode::Message {
        ui.set_size(dialog.cancel, 84, 32)?;
        ui.set_position(dialog.cancel, content_width - 84, 0)?;
        ui.set_position(dialog.ok, content_width - 178, 0)?;
    }
    for (index, line_id) in dialog.message_lines.borrow().iter().copied().enumerate() {
        ui.set_size(line_id, content_width, 20)?;
        ui.set_position(line_id, 0, index as i32 * 20)?;
    }
    dialog.size.set((width, height));
    Ok(())
}

fn wrap_dialog_message(message: &str, content_width: i32) -> Vec<String> {
    let max_width = content_width.saturating_sub(16).max(1) as usize;
    let mut lines = Vec::new();

    for paragraph in message.split('\n') {
        let mut line = String::new();
        let mut line_width = 0;
        for word in paragraph.split_whitespace() {
            let word_width: usize = word.chars().map(dialog_char_width).sum();
            if !line.is_empty() && line_width + 4 + word_width > max_width {
                lines.push(std::mem::take(&mut line));
                line_width = 0;
            }
            if !line.is_empty() {
                line.push(' ');
                line_width += 4;
            }
            for character in word.chars() {
                let character_width = dialog_char_width(character);
                if !line.is_empty() && line_width + character_width > max_width {
                    lines.push(std::mem::take(&mut line));
                    line_width = 0;
                }
                line.push(character);
                line_width += character_width;
            }
        }
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn dialog_char_width(character: char) -> usize {
    match character {
        ' ' => 4,
        '\t' => 16,
        character if character.is_ascii_uppercase() => 12,
        character if character.is_ascii_punctuation() => 7,
        character if character.is_ascii() => 8,
        _ => 18,
    }
}

/// Like [`show_dialog`], but selects the `(start, end)` character range in
/// the input after focusing it — the rename prompt selects the basename
/// (FS-312) so typing replaces the name and keeps the extension.
pub fn show_dialog_with_selection<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    title: &str,
    message: &str,
    prefill: &str,
    selection: (usize, usize),
) -> GuiResult<()> {
    show_dialog(ui, dialog, title, message, prefill)?;
    ui.set_text_selection(dialog.input, selection.0, selection.1)
}

/// Hides the shared dialog after OK or Cancel.
pub fn hide_dialog<B: Backend>(ui: &mut Ui<B>, dialog: &DialogWidgets) -> GuiResult<()> {
    dialog.visible.set(false);
    ui.hide(dialog.window)
}

/// Character range selected when the rename prompt opens: the basename
/// (everything before the final extension), Explorer-style (FS-312).
///
/// A leading dot (`.bashrc`), a missing extension, and a trailing dot all
/// keep the whole name selected, so the range never selects nothing.
pub fn basename_selection(name: &str) -> (usize, usize) {
    let total = name.chars().count();
    let stem = match name.rfind('.') {
        Some(index) if index > 0 && index < name.len() - 1 => name[..index].chars().count(),
        _ => total,
    };
    (0, stem)
}

/// Normalizes the backend key spellings for one logical key (FS-312):
/// Win32 reports `U+XXXX` virtual-key codes, GTK reports GDK names
/// (`"Return"`, `"Escape"`), and Cocoa reports the raw control character.
fn normalize_key(key: &str) -> String {
    if let Some(hex) = key.strip_prefix("U+").or_else(|| key.strip_prefix("u+")) {
        if let Ok(code) = u32::from_str_radix(hex, 16) {
            return match code {
                0x0D => "return".to_owned(),
                0x1B => "escape".to_owned(),
                0x2E => "delete".to_owned(),
                _ => format!("u+{code:04x}"),
            };
        }
    }
    match key {
        "\r" | "\n" => "return".to_owned(),
        "\u{1b}" => "escape".to_owned(),
        other => other.to_lowercase(),
    }
}

/// True for Enter in any backend spelling (`"Return"`, `"KP_Enter"`,
/// `"U+000D"`, or the raw carriage return).
pub fn is_enter_key(key: &str) -> bool {
    matches!(normalize_key(key).as_str(), "return" | "enter" | "kp_enter")
}

/// True for Escape in any backend spelling (`"Escape"`, `"esc"`,
/// `"U+001B"`, or the raw control character).
pub fn is_escape_key(key: &str) -> bool {
    matches!(normalize_key(key).as_str(), "escape" | "esc")
}

#[cfg(test)]
mod tests {
    use super::{
        basename_selection, build_dialog, hide_dialog, is_enter_key, is_escape_key,
        place_drop_target, resize_dialog, show_confirm, show_delete_confirm, show_dialog,
        show_message, show_prompt,
    };

    /// Shell drop/paste text: absolute paths and `file://` URIs (decoded,
    /// Windows drive form included) become paths; anything else is ignored.
    #[test]
    fn shell_text_parses_paths_and_file_uris() {
        use super::path_from_shell_text;
        use std::path::PathBuf;
        assert_eq!(
            path_from_shell_text("/tmp/a b.txt"),
            Some(PathBuf::from("/tmp/a b.txt"))
        );
        assert_eq!(
            path_from_shell_text("file:///tmp/a%20b.txt"),
            Some(PathBuf::from("/tmp/a b.txt"))
        );
        assert_eq!(
            path_from_shell_text("file://localhost/tmp/x"),
            Some(PathBuf::from("/tmp/x"))
        );
        assert_eq!(
            path_from_shell_text("file:///C:/Users/me/x.txt"),
            Some(PathBuf::from("C:/Users/me/x.txt"))
        );
        assert_eq!(path_from_shell_text("relative/x"), None);
        assert_eq!(path_from_shell_text("https://example.com"), None);
        assert_eq!(path_from_shell_text("   "), None);
        assert_eq!(
            path_from_shell_text("file:///bad%zzescape"),
            Some(PathBuf::from("/bad%zzescape"))
        );
    }

    /// FS-319: one shared dialog serves three presentations - prompt (input
    /// focused), confirm (no input, OK focused), message (OK only) - each
    /// with its own window title.
    #[test]
    fn dialog_presentations_share_one_window_with_distinct_modes() {
        use native_gui::backend::mock::MockBackend;
        use native_gui::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let dialog = build_dialog(&mut ui).expect("build dialog");
        assert!(ui.is_layout_root(dialog.window));
        assert_eq!(
            ui.widget(dialog.window).and_then(|spec| spec.text.clone()),
            Some("File Manager dialog".to_owned()),
            "the hidden dialog is not titled like the main window"
        );

        show_dialog(&mut ui, &dialog, "Rename", "New name:", "report.txt").expect("prompt");
        assert_eq!(ui.focused(), Some(dialog.input), "prompts focus the input");
        assert_dialog_geometry(&ui, &dialog);

        show_confirm(&mut ui, &dialog, "Delete", "Move 2 item(s) to the trash?").expect("confirm");
        assert_eq!(
            ui.focused(),
            Some(dialog.ok),
            "confirmations focus OK instead of the (hidden) input"
        );
        assert_eq!(
            ui.widget(dialog.window).and_then(|spec| spec.text.clone()),
            Some("Delete".to_owned())
        );
        assert_dialog_geometry(&ui, &dialog);

        show_delete_confirm(&mut ui, &dialog, "Move 1 item(s) to the trash?")
            .expect("delete confirm");
        assert_eq!(
            ui.focused(),
            Some(dialog.ok),
            "delete confirmation focuses Delete action button"
        );
        assert_eq!(
            ui.widget(dialog.ok).and_then(|spec| spec.text.clone()),
            Some("Delete".to_owned()),
            "action button is labeled Delete in delete confirm mode"
        );
        assert_dialog_geometry(&ui, &dialog);

        show_prompt(&mut ui, &dialog, "New folder", "Folder name:", "").expect("prompt alias");
        assert_eq!(ui.focused(), Some(dialog.input));
        assert_eq!(
            ui.widget(dialog.ok).and_then(|spec| spec.text.clone()),
            Some("OK".to_owned()),
            "action button resets to OK in prompt mode"
        );
        assert_dialog_geometry(&ui, &dialog);

        show_message(&mut ui, &dialog, "About", "native-gui 0.1.1 · MIT").expect("message");
        assert_eq!(ui.focused(), Some(dialog.ok));
        assert_dialog_geometry(&ui, &dialog);
        hide_dialog(&mut ui, &dialog).expect("hide");
        assert!(!dialog.is_visible());
    }

    #[test]
    fn dialog_layout_reflows_long_multiline_messages_on_resize() {
        use native_gui::backend::mock::MockBackend;
        use native_gui::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let dialog = build_dialog(&mut ui).expect("build dialog");
        let message = "Move this exceptionally-long-file-name-that-needs-wrapping.txt and several other selected items to the trash?\nThis action can be canceled.";
        show_confirm(&mut ui, &dialog, "Delete", message).expect("confirm");
        resize_dialog(&mut ui, &dialog, 320, 180).expect("resize");

        let (width, height) = ui.widget(dialog.window).unwrap().size.unwrap();
        assert_eq!(width, 320);
        assert!(height >= 180, "wrapped message must fit vertically");
        assert!(dialog.message_lines.borrow().len() >= 4);
        let rendered_message = dialog
            .message_lines
            .borrow()
            .iter()
            .map(|id| ui.widget(*id).unwrap().text.as_deref().unwrap())
            .collect::<Vec<_>>()
            .join(" ");
        let rendered_chars: String = rendered_message
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        let source_chars: String = message
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        assert_eq!(rendered_chars, source_chars);
        for line_id in dialog.message_lines.borrow().iter() {
            let line = ui.widget(*line_id).unwrap().text.as_deref().unwrap();
            let estimated_width: usize = line.chars().map(super::dialog_char_width).sum();
            assert!(estimated_width <= 320 - 32 - 16);
        }
        assert_dialog_geometry(&ui, &dialog);
        assert_eq!(
            ui.focused(),
            Some(dialog.ok),
            "resizing must preserve focus"
        );

        show_message(&mut ui, &dialog, "About", "Native file manager example\n").expect("message");
        resize_dialog(&mut ui, &dialog, 460, 240).expect("widen message");
        assert_eq!(dialog.message_lines.borrow().len(), 2);
        assert_eq!(ui.focused(), Some(dialog.ok));
        assert_dialog_geometry(&ui, &dialog);

        show_dialog(
            &mut ui,
            &dialog,
            "Rename",
            "Enter a new name for the selected file:",
            "a-very-long-filename.txt",
        )
        .expect("prompt");
        resize_dialog(&mut ui, &dialog, 320, 180).expect("narrow prompt");
        assert_eq!(ui.focused(), Some(dialog.input));
        assert_dialog_geometry(&ui, &dialog);
    }

    fn assert_dialog_geometry(
        ui: &native_gui::Ui<native_gui::backend::mock::MockBackend>,
        dialog: &super::DialogWidgets,
    ) {
        let rect = |id| {
            let spec = ui.widget(id).expect("widget exists");
            let (mut x, mut y) = spec.position.unwrap_or((0, 0));
            let (width, height) = spec.size.expect("widget has laid out size");
            let mut parent = spec.parent;
            while let Some(parent_id) = parent {
                let parent_spec = ui.widget(parent_id).expect("parent exists");
                let (parent_x, parent_y) = parent_spec.position.unwrap_or((0, 0));
                x += parent_x;
                y += parent_y;
                parent = parent_spec.parent;
            }
            (x, y, width, height)
        };
        let (window_width, window_height) = ui.widget(dialog.window).unwrap().size.unwrap();
        let message_rects: Vec<_> = dialog
            .message_lines
            .borrow()
            .iter()
            .map(|id| rect(*id))
            .collect();
        let input_rect = rect(dialog.input);
        let ok_rect = rect(dialog.ok);
        let cancel_rect = rect(dialog.cancel);

        assert!(!message_rects.is_empty());
        for (index, (x, y, width, height)) in message_rects.iter().copied().enumerate() {
            assert!(width > 0 && height > 0);
            assert!(x >= 0 && y >= 0 && x + width <= window_width && y + height <= window_height);
            if index > 0 {
                assert!(message_rects[index - 1].1 + message_rects[index - 1].3 <= y);
            }
            assert!(y + height <= ok_rect.1, "message must not overlap actions");
            assert!(
                y + height <= cancel_rect.1,
                "message must not overlap Cancel"
            );
        }
        assert!(ok_rect.2 > 0 && ok_rect.3 > 0);
        if dialog.mode.get() != super::DialogMode::Message {
            assert!(cancel_rect.2 > 0 && cancel_rect.3 > 0);
            assert!(
                ok_rect.0 + ok_rect.2 <= cancel_rect.0
                    || cancel_rect.0 + cancel_rect.2 <= ok_rect.0,
                "OK and Cancel must remain separate"
            );
        }
        if dialog.mode.get() == super::DialogMode::Prompt {
            assert!(input_rect.2 > 0 && input_rect.3 > 0);
            assert!(
                input_rect.1 >= message_rects.last().unwrap().1 + message_rects.last().unwrap().3
            );
            assert!(input_rect.1 + input_rect.3 <= ok_rect.1);
        }
    }

    fn sanitize_module(module: &str) -> String {
        module
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    }

    struct IsolatedTempDir(std::path::PathBuf);

    impl IsolatedTempDir {
        fn new(tag: &str, module: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            use std::time::{SystemTime, UNIX_EPOCH};

            static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
            let sanitized_module = sanitize_module(module);
            let base = std::env::temp_dir();
            let _ = std::fs::create_dir_all(&base);
            let pid = std::process::id();
            loop {
                let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let path = base.join(format!(
                    "native_gui_places_{tag}_{sanitized_module}_{pid}_{seq}_{nanos}"
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create isolated temp dir {}: {err}", path.display()),
                }
            }
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for IsolatedTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn place_drops_resolve_to_the_dropped_on_folder() {
        let dir = IsolatedTempDir::new("places", module_path!());
        std::fs::create_dir_all(dir.path().join("Documents")).unwrap();
        std::fs::write(dir.path().join("file.txt"), b"x").unwrap();
        let paths = vec![dir.path().to_path_buf(), dir.path().join("Documents")];

        assert_eq!(
            place_drop_target(&paths, 1),
            Some(dir.path().join("Documents")),
            "the row dropped on, not always Home"
        );
        assert_eq!(place_drop_target(&paths, 0), Some(dir.path().to_path_buf()));
        assert_eq!(
            place_drop_target(&paths, 7),
            None,
            "out-of-range rows are ignored"
        );
        assert_eq!(
            place_drop_target(&[dir.path().join("file.txt")], 0),
            None,
            "non-folder rows are ignored"
        );
    }

    /// B-1726 regression: consecutive/concurrent callers and twin `#[path]`
    /// module mounts must get distinct temp directories and clean them up on drop.
    #[test]
    fn isolated_temp_dir_isolates_concurrent_and_twin_module_dirs_b1726() {
        use std::collections::HashSet;

        let module_tag = sanitize_module(module_path!());
        let paths: Vec<std::path::PathBuf> = {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    std::thread::spawn(|| {
                        (0..4)
                            .map(|_| {
                                let dir = IsolatedTempDir::new("b1726", module_path!());
                                assert!(dir.path().is_dir(), "temp dir must exist on disk");
                                dir
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();

            let mut guards = Vec::new();
            let mut seen = HashSet::new();
            for handle in handles {
                for dir in handle.join().expect("thread join") {
                    let name = dir
                        .path()
                        .file_name()
                        .and_then(|n| n.to_str())
                        .expect("utf-8 temp dir name");
                    assert!(
                        name.contains(&module_tag),
                        "temp dir name {name} must carry module tag {module_tag}"
                    );
                    assert!(
                        seen.insert(dir.path().to_path_buf()),
                        "duplicate temp dir allocated: {}",
                        dir.path().display()
                    );
                    guards.push(dir);
                }
            }

            let twin_a = IsolatedTempDir::new("b1726", "gui_file_manager::file_manager_ops::tests");
            let twin_b = IsolatedTempDir::new(
                "b1726",
                "gui_file_manager::showcase_utils::file_manager_ops::tests",
            );
            assert_ne!(twin_a.path(), twin_b.path());
            assert!(seen.insert(twin_a.path().to_path_buf()));
            assert!(seen.insert(twin_b.path().to_path_buf()));
            guards.push(twin_a);
            guards.push(twin_b);
            seen.into_iter().collect()
        };

        for path in paths {
            assert!(
                !path.exists(),
                "RAII drop must remove isolated temp dir {}",
                path.display()
            );
        }
    }

    #[test]
    fn rename_prompt_selects_the_basename() {
        assert_eq!(basename_selection("report.txt"), (0, 6));
        assert_eq!(basename_selection("archive.tar.gz"), (0, 11));
        assert_eq!(basename_selection(".bashrc"), (0, 7));
        assert_eq!(basename_selection("no-extension"), (0, 12));
        assert_eq!(basename_selection("trailing."), (0, 9));
        assert_eq!(basename_selection(""), (0, 0));
        assert_eq!(basename_selection("héllo.txt"), (0, 5));
    }

    #[test]
    fn dialog_keys_match_every_backend_spelling() {
        for key in ["Return", "return", "KP_Enter", "U+000D", "\r", "Enter"] {
            assert!(is_enter_key(key), "{key:?} should count as Enter");
        }
        for key in ["Escape", "escape", "Esc", "U+001B", "\u{1b}"] {
            assert!(is_escape_key(key), "{key:?} should count as Escape");
        }
        assert!(!is_enter_key("Escape"));
        assert!(!is_escape_key("Return"));
        assert!(!is_escape_key("F5"));
    }
}
