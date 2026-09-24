//! File-operation UI helpers shared by the GUI shell and the mock walkthrough.
//!
//! This module (FS-004, backlog B-025) is deliberately self-contained: it
//! builds dialog widgets and formatting helpers against the public `Ui` API
//! only, so `gui_file_manager.rs` (owned by FS-003/B-024) can consume it
//! without this module knowing anything about the shell's widget graph.

#![allow(dead_code)]

use std::cell::Cell;
use std::path::PathBuf;

use native_gui_rs::{Backend, ContainerDirection, GuiResult, Ui, WidgetId, WidgetKind};

use crate::file_manager_core::{human_size, Entry};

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

/// Formats one listing row: a fixed-width kind/size column plus the name.
/// The name keeps every row text unique, so selection text can be mapped
/// back to an entry unambiguously.
pub fn format_row(entry: &Entry) -> String {
    let kind = if entry.is_dir {
        "[DIR]".to_string()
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
    /// Whether the dialog is currently shown (FS-312). Interior mutability
    /// keeps the shared helpers' `&DialogWidgets` signatures, so the shell
    /// can ask the dialog whether Escape and Enter belong to it.
    visible: Cell<bool>,
}

impl DialogWidgets {
    /// True while the dialog is shown (after [`show_dialog`], before
    /// [`hide_dialog`]).
    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }
}

/// Creates (but keeps hidden) the shared prompt/confirm dialog window.
pub fn build_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<DialogWidgets> {
    let window = ui.create(WidgetKind::Window, Some("File Manager"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    let message = ui.create(WidgetKind::Label, Some(""))?;
    let input = ui.create(WidgetKind::TextInput, None)?;
    let buttons = ui.create(WidgetKind::Container, None)?;
    let ok = ui.create(WidgetKind::Button, Some("OK"))?;
    let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
    ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
    ui.attach(window, container)?;
    ui.attach(container, message)?;
    ui.attach(container, input)?;
    ui.attach(container, buttons)?;
    ui.attach(buttons, ok)?;
    ui.attach(buttons, cancel)?;
    ui.set_size(window, 460, 240)?;
    ui.hide(window)?;
    Ok(DialogWidgets {
        window,
        message,
        input,
        ok,
        cancel,
        visible: Cell::new(false),
    })
}

/// Presents the shared dialog with a title, message, and input prefill.
///
/// FS-312 makes the dialog keyboard-complete: focus moves into the input so
/// typing lands in the field, Enter submits through `TextSubmitted`, and
/// Escape cancels. The blank input of a confirmation keeps those keys out
/// of the file listing, which is why focus does not go to the OK button
/// (a plain button has no Enter-to-default behavior on every lane).
pub fn show_dialog<B: Backend>(
    ui: &mut Ui<B>,
    dialog: &DialogWidgets,
    title: &str,
    message: &str,
    prefill: &str,
) -> GuiResult<()> {
    ui.set_text(dialog.window, title)?;
    ui.set_text(dialog.message, message)?;
    ui.set_text(dialog.input, prefill)?;
    ui.show(dialog.window)?;
    ui.focus(dialog.input)?;
    dialog.visible.set(true);
    Ok(())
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
    use super::{basename_selection, is_enter_key, is_escape_key};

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
