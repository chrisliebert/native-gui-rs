//! Backend-agnostic paint shell state and command mapping (PA-101e / B-305).
//!
//! `gui_paint` used to drive everything inline: shortcut letters, save-path
//! decisions, chrome text, and the surface-refresh policy all lived in the
//! event loop. This module lifts those decisions into pure functions so the
//! native shell stays thin (AGENTS.md) and the whole command surface is
//! testable headlessly — `mock_paint` runs the flows on the Mock side and the
//! unit tests below pin each decision.
//!
//! Consumers declare the engine as a crate module named `paint_core`
//! (`#[path = "common/paint_core.rs"] mod paint_core;`), which is how both
//! `gui_paint` and `mock_paint` already load it.

use std::path::{Path, PathBuf};

use crate::paint_core::{PaintDocument, PaintTool, StrokeOutcome};

/// Fixed palette swatches: accessibility name plus RGB bytes, so the core
/// stays independent of the native `Color` type.
pub const PALETTE: &[(&str, [u8; 3])] = &[
    ("Black", [0, 0, 0]),
    ("White", [255, 255, 255]),
    ("Gray", [128, 128, 128]),
    ("Dark red", [120, 20, 20]),
    ("Red", [220, 30, 30]),
    ("Orange", [245, 130, 32]),
    ("Yellow", [250, 220, 60]),
    ("Green", [60, 170, 70]),
    ("Teal", [30, 150, 150]),
    ("Light blue", [170, 200, 240]),
    ("Blue", [40, 80, 200]),
    ("Dark blue", [20, 40, 90]),
    ("Purple", [120, 60, 180]),
    ("Pink", [240, 130, 180]),
    ("Brown", [150, 90, 50]),
    ("Light green", [180, 230, 180]),
];

/// Label of the native colour-picker button beside the quick swatches.
pub const MORE_COLORS_LABEL: &str = "More colors…";

/// Applies a native colour-dialog result (`UiEvent::ColorSelected`) to the
/// primary colour. `Some(rgb)` replaces RGB while preserving the current
/// primary alpha. `None` (the user cancelled) leaves the colour unchanged.
/// Returns whether the
/// primary was set.
pub fn apply_color_choice(doc: &mut PaintDocument, choice: Option<[u8; 3]>) -> bool {
    match choice {
        Some([r, g, b]) => {
            doc.set_primary([r, g, b, doc.primary()[3]]);
            true
        }
        None => false,
    }
}

/// Image extensions the decoder is built with (the `image` crate features in
/// this package's manifest); a dropped file must carry one to be opened.
pub const OPENABLE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp"];

/// What a file drop onto the Drawing Board asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropOpen {
    /// Open this image (the first supported one in the drop).
    Open(PathBuf),
    /// Nothing in the drop is an image this build can open; the message is
    /// shown in the status bar.
    Unsupported(String),
}

/// Decodes `%XX` escapes (file URLs); malformed escapes are kept as typed.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let value = std::str::from_utf8(&bytes[index + 1..index + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok());
            if let Some(value) = value {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// One dropped entry as a local path: plain paths as-is, `file://` URLs
/// decoded (`file:///C:/x` → `C:/x`). Other URL schemes are not files.
/// A plain path that does not exist but contains `%` escapes is decoded
/// too, because some lanes strip `file://` without unescaping.
pub fn dropped_path(entry: &str) -> Option<PathBuf> {
    let entry = entry.trim();
    if entry.is_empty() {
        return None;
    }
    if let Some(rest) = entry.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let decoded = percent_decode(rest);
        let bytes = decoded.as_bytes();
        let local = if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
            decoded[1..].to_owned()
        } else {
            decoded
        };
        return Some(PathBuf::from(local));
    }
    if entry.contains("://") {
        return None;
    }
    let raw = PathBuf::from(entry);
    if !raw.exists() && entry.contains('%') {
        let decoded = PathBuf::from(percent_decode(entry));
        if decoded.exists() {
            return Some(decoded);
        }
    }
    Some(raw)
}

/// Whether `path` has an extension this build can decode.
pub fn is_openable_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            OPENABLE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// Picks what a drop opens (`UiEvent::FilesDropped` paths or
/// `UiEvent::UrlsDropped` file URLs): the first entry with a supported
/// image extension. Decode failures surface later through the normal open
/// path ("Open failed: …").
pub fn drop_open_choice(entries: &[String]) -> DropOpen {
    let paths: Vec<PathBuf> = entries
        .iter()
        .filter_map(|entry| dropped_path(entry))
        .collect();
    if let Some(path) = paths.iter().find(|path| is_openable_image(path)) {
        return DropOpen::Open(path.clone());
    }
    let message = match paths.first() {
        Some(path) => format!(
            "Cannot open {}: not a supported image (PNG, JPEG, GIF, BMP, WebP)",
            display_name(path)
        ),
        None => "Drop ignored: no local files".to_owned(),
    };
    DropOpen::Unsupported(message)
}

/// Confirmation text shown before a drop replaces a document with unsaved
/// changes (same guard as closing, GH-056).
pub fn discard_for_open_message(path: &Path) -> String {
    format!(
        "Open {} and discard the unsaved changes?",
        display_name(path)
    )
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| path.display().to_string())
}

/// JPEG quality used when a save target has a `.jpg`/`.jpeg` extension.
pub const JPEG_QUALITY: u8 = 90;

/// What a key press means to the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Select a tool (tool-letter shortcuts).
    SelectTool(PaintTool),
    /// Grow or shrink the brush; apply via [`apply_brush_delta`].
    BrushSizeDelta(i32),
    /// Undo the last committed operation.
    Undo,
    /// Redo the last undone operation.
    Redo,
    /// `Esc` (GH-059): cancel an in-progress shape drag; apply via
    /// [`PaintDocument::cancel_stroke`].
    CancelStroke,
}

/// Normalizes a backend key name to the portable lowercase token used by
/// [`key_action`].
///
/// Backends report the same stroke differently: GTK uses GDK key names
/// (`"p"`, `"bracketleft"`, `"Escape"`), Cocoa reports the typed character
/// (`"p"`, `"["`, and the raw `\u{1b}` for Escape), and Win32 reports the
/// virtual-key code as `U+00XX` (`"U+0050"` for `P`; the US-layout bracket
/// keys are `VK_OEM_4`/`VK_OEM_6`, so `"U+00DB"`/`"U+00DD"`). Normalizing
/// here keeps the shell map portable without changing the raw
/// [`native_gui::UiEvent::KeyDown`] contract.
fn normalize_key(key: &str) -> String {
    if let Some(hex) = key.strip_prefix("U+").or_else(|| key.strip_prefix("u+")) {
        if let Ok(code) = u32::from_str_radix(hex, 16) {
            return match code {
                // Virtual-key codes for digits and letters follow ASCII.
                0x30..=0x39 => char::from(code as u8).to_string(),
                0x41..=0x5A => char::from(code as u8).to_ascii_lowercase().to_string(),
                0xDB => "[".to_owned(),
                0xDD => "]".to_owned(),
                0x1B => "escape".to_owned(),
                _ => format!("u+{code:04x}"),
            };
        }
    }
    // Cocoa delivers Escape as the raw control character.
    if key == "\u{1b}" {
        return "escape".to_owned();
    }
    key.to_lowercase()
}

/// Maps a key event to a shell action.
///
/// Keys match case-insensitively across all backends: literals (`"["`),
/// GDK names (`"bracketleft"`), Win32 virtual-key codes (`"U+00DB"`), and
/// the raw Escape control character all map to the same actions. `None`
/// means the shell ignores the key.
pub fn key_action(key: &str, ctrl: bool) -> Option<KeyAction> {
    let normalized = normalize_key(key);
    if ctrl {
        return match normalized.as_str() {
            "z" => Some(KeyAction::Undo),
            "y" => Some(KeyAction::Redo),
            _ => None,
        };
    }
    match normalized.as_str() {
        "p" => Some(KeyAction::SelectTool(PaintTool::Pencil)),
        "e" => Some(KeyAction::SelectTool(PaintTool::Eraser)),
        "l" => Some(KeyAction::SelectTool(PaintTool::Line)),
        "r" => Some(KeyAction::SelectTool(PaintTool::Rectangle)),
        "o" => Some(KeyAction::SelectTool(PaintTool::Ellipse)),
        "f" => Some(KeyAction::SelectTool(PaintTool::FloodFill)),
        "i" => Some(KeyAction::SelectTool(PaintTool::Eyedropper)),
        "[" | "bracketleft" => Some(KeyAction::BrushSizeDelta(-1)),
        "]" | "bracketright" => Some(KeyAction::BrushSizeDelta(1)),
        "escape" | "esc" => Some(KeyAction::CancelStroke),
        _ => None,
    }
}

/// Save-family key action (GH-056).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveKey {
    /// `Ctrl+S`: save over the opened path, or ask when the document is
    /// untitled.
    Save,
    /// `Ctrl+Shift+S`: always ask through the Save As prompt.
    SaveAs,
}

/// Maps `Ctrl+S` / `Ctrl+Shift+S` in any backend key spelling (literals,
/// GDK names, Win32 virtual-key codes) to [`SaveKey`].
///
/// The menu accelerators register the same combinations; this covers the raw
/// key path so a canvas-focused window behaves identically.
pub fn save_key_action(key: &str, ctrl: bool, shift: bool) -> Option<SaveKey> {
    if !ctrl {
        return None;
    }
    match normalize_key(key).as_str() {
        "s" if shift => Some(SaveKey::SaveAs),
        "s" => Some(SaveKey::Save),
        _ => None,
    }
}

/// True for Escape in any backend spelling (`"Escape"`, `"esc"`,
/// `"U+001B"`, or the raw control character); cancels the Save As prompt.
pub fn is_escape_key(key: &str) -> bool {
    matches!(normalize_key(key).as_str(), "escape" | "esc")
}

/// Applies a brush-size delta, clamped by the engine (never below 1) and by
/// [`PaintDocument::set_brush_size`] (the maximum). Returns the new size.
pub fn apply_brush_delta(doc: &mut PaintDocument, delta: i32) -> u32 {
    let size = doc.brush_size();
    let next = if delta < 0 {
        size.saturating_sub(delta.unsigned_abs()).max(1)
    } else {
        size.saturating_add(delta.unsigned_abs())
    };
    doc.set_brush_size(next);
    doc.brush_size()
}

/// Window title and status line for the current document state.
pub fn chrome_texts(doc: &PaintDocument) -> (String, String) {
    let name = doc
        .path()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("Untitled");
    let mark = if doc.dirty() { " *" } else { "" };
    let state = if doc.dirty() { "modified" } else { "saved" };
    (
        format!("Drawing Board — {name}{mark}"),
        format!(
            "{}×{} · {} · {name} · {state}",
            doc.width(),
            doc.height(),
            doc.tool().label()
        ),
    )
}

/// Status line including the pointer position over the canvas image.
pub fn status_with_pointer(doc: &PaintDocument, x: i32, y: i32) -> String {
    let (_, status) = chrome_texts(doc);
    format!("{status} · pos {x},{y}")
}

/// Whether the canvas surface must be republished after a pointer-down
/// outcome: committed edits and eyedropper picks changed the visible state,
/// while started/busy/no-op outcomes did not.
pub fn refresh_after_pointer_down(outcome: StrokeOutcome) -> bool {
    matches!(outcome, StrokeOutcome::Picked(_) | StrokeOutcome::Committed)
}

/// Whether a key action changes pixels (undo/redo and cancelled strokes)
/// and therefore needs a surface refresh; tool and brush changes only touch
/// the chrome.
pub fn refresh_after_key_action(action: KeyAction) -> bool {
    matches!(
        action,
        KeyAction::Undo | KeyAction::Redo | KeyAction::CancelStroke
    )
}

/// Where File Save writes: the document's own path when it has one, else
/// `app_data_dir/native-gui/paint/untitled.png`, else the temp directory.
pub fn save_path(doc: &PaintDocument, app_data_dir: Option<&Path>) -> PathBuf {
    if let Some(path) = doc.path() {
        return path.to_path_buf();
    }
    let dir = app_data_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("native-gui").join("paint").join("untitled.png")
}

/// Encoder chosen for a save target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFormat {
    /// PNG (also the fallback for unknown extensions).
    Png,
    /// JPEG, which flattens transparency onto white.
    Jpeg,
}

/// JPEG for `.jpg`/`.jpeg` in either case, PNG for everything else.
pub fn save_format(path: &Path) -> SaveFormat {
    let is_jpeg = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg")
        })
        .unwrap_or(false);
    if is_jpeg {
        SaveFormat::Jpeg
    } else {
        SaveFormat::Png
    }
}

/// Saves by extension so a JPEG source round-trips as JPEG (alpha flattened
/// by the engine) and everything else stays PNG.
pub fn save_document(doc: &mut PaintDocument, path: &Path) -> Result<(), String> {
    match save_format(path) {
        SaveFormat::Jpeg => doc
            .save_jpeg(path, JPEG_QUALITY)
            .map_err(|error| error.to_string()),
        SaveFormat::Png => doc.save_png(path).map_err(|error| error.to_string()),
    }
}

/// Suggested file name shown when the Save As prompt opens: the document's
/// current file name when it has one, else `untitled.png` (GH-056).
pub fn suggested_save_name(doc: &PaintDocument) -> String {
    doc.path()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("untitled.png")
        .to_owned()
}

/// `Ctrl+S` target (PRD §5.5 / GH-056): save over the opened path, or ask
/// for one — `None` means the shell opens the Save As prompt. `Ctrl+Shift+S`
/// always asks and does not consult this.
pub fn save_shortcut(doc: &PaintDocument) -> Option<PathBuf> {
    doc.path().map(Path::to_path_buf)
}

/// Result of confirming the Save As prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveAsOutcome {
    /// The document was written to the typed path.
    Saved { path: PathBuf },
    /// The prompt was confirmed without a file name; nothing was written.
    EmptyPath,
    /// Writing failed; the document keeps its dirty state and path.
    Failed { error: String },
}

impl SaveAsOutcome {
    /// Status-line feedback for the outcome.
    pub fn status_message(&self) -> String {
        match self {
            SaveAsOutcome::Saved { path } => format!("Saved {}", file_label(path)),
            SaveAsOutcome::EmptyPath => "Save As: enter a file name".to_owned(),
            SaveAsOutcome::Failed { error } => format!("Save failed: {error}"),
        }
    }
}

/// Saves to the path typed into the Save As prompt. The format follows the
/// extension (see [`save_format`]) and the parent directory is created like
/// the `Ctrl+S` path does. An empty/whitespace name writes nothing and
/// leaves the document untouched.
pub fn save_as(doc: &mut PaintDocument, input: &str) -> SaveAsOutcome {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return SaveAsOutcome::EmptyPath;
    }
    let path = PathBuf::from(trimmed);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                return SaveAsOutcome::Failed {
                    error: error.to_string(),
                };
            }
        }
    }
    match save_document(doc, &path) {
        Ok(()) => SaveAsOutcome::Saved { path },
        Err(error) => SaveAsOutcome::Failed { error },
    }
}

/// File name for status messages; falls back to the full path.
fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .or_else(|| path.to_str())
        .unwrap_or("(unnamed)")
        .to_owned()
}

/// What a window-close request should do for the current document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseIntent {
    /// The document is clean: close without asking.
    Close,
    /// Unsaved changes exist: ask for confirmation (GH-056; the native prompt
    /// lands with the remaining B-249 scope, the decision is pinned here).
    Confirm,
}

/// GH-056 unsaved-changes guard decision.
pub fn close_intent(doc: &PaintDocument) -> CloseIntent {
    if doc.dirty() {
        CloseIntent::Confirm
    } else {
        CloseIntent::Close
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "native_gui_drawing_board_shell_{}_{name}",
            std::process::id()
        ))
    }

    /// Drop payloads: file URLs decode (Windows drive form included), web
    /// URLs are not files, and extensions match case-insensitively.
    #[test]
    fn drop_choice_picks_first_openable_image() {
        assert_eq!(
            dropped_path("file:///C:/Pics/a%20b.PNG"),
            Some(PathBuf::from("C:/Pics/a b.PNG"))
        );
        assert_eq!(
            dropped_path("file://localhost/tmp/x.png"),
            Some(PathBuf::from("/tmp/x.png"))
        );
        assert_eq!(dropped_path("https://example.com/x.png"), None);
        assert_eq!(dropped_path("  "), None);
        assert!(is_openable_image(Path::new("/x/Photo.JPEG")));
        assert!(!is_openable_image(Path::new("/x/notes.txt")));
        assert!(!is_openable_image(Path::new("/x/noext")));
        assert_eq!(
            drop_open_choice(&["/a/readme.md".to_owned(), "/a/pic.webp".to_owned()]),
            DropOpen::Open(PathBuf::from("/a/pic.webp"))
        );
        assert_eq!(
            drop_open_choice(&[]),
            DropOpen::Unsupported("Drop ignored: no local files".to_owned())
        );
        assert!(matches!(
            drop_open_choice(&["/a/readme.md".to_owned()]),
            DropOpen::Unsupported(message) if message.contains("readme.md")
        ));
    }

    #[test]
    fn palette_is_the_documented_swatch_set() {
        assert_eq!(PALETTE.len(), 16);
        assert_eq!(PALETTE[0], ("Black", [0, 0, 0]));
        assert_eq!(PALETTE[1], ("White", [255, 255, 255]));
        assert!(PALETTE[4].0 == "Red" && PALETTE[4].1 == [220, 30, 30]);
        let mut names: Vec<&str> = PALETTE.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PALETTE.len(), "palette names must be unique");
    }

    #[test]
    fn key_action_maps_tools_shortcuts_and_aliases() {
        assert_eq!(
            key_action("p", false),
            Some(KeyAction::SelectTool(PaintTool::Pencil))
        );
        assert_eq!(
            key_action("E", false),
            Some(KeyAction::SelectTool(PaintTool::Eraser))
        );
        assert_eq!(
            key_action("l", false),
            Some(KeyAction::SelectTool(PaintTool::Line))
        );
        assert_eq!(
            key_action("r", false),
            Some(KeyAction::SelectTool(PaintTool::Rectangle))
        );
        assert_eq!(
            key_action("o", false),
            Some(KeyAction::SelectTool(PaintTool::Ellipse))
        );
        assert_eq!(
            key_action("f", false),
            Some(KeyAction::SelectTool(PaintTool::FloodFill))
        );
        assert_eq!(
            key_action("i", false),
            Some(KeyAction::SelectTool(PaintTool::Eyedropper))
        );
        assert_eq!(key_action("z", true), Some(KeyAction::Undo));
        assert_eq!(key_action("Y", true), Some(KeyAction::Redo));
        assert_eq!(key_action("[", false), Some(KeyAction::BrushSizeDelta(-1)));
        assert_eq!(key_action("]", false), Some(KeyAction::BrushSizeDelta(1)));
        assert_eq!(
            key_action("bracketleft", false),
            Some(KeyAction::BrushSizeDelta(-1))
        );
        assert_eq!(
            key_action("bracketright", false),
            Some(KeyAction::BrushSizeDelta(1))
        );
        assert_eq!(key_action("Escape", false), Some(KeyAction::CancelStroke));
        // Unmapped keys and Ctrl combinations that are not shell shortcuts.
        assert_eq!(key_action("q", false), None);
        assert_eq!(key_action("p", true), None);
        assert_eq!(key_action("[", true), None);
    }

    #[test]
    fn key_action_accepts_every_backend_key_name() {
        // Win32 reports virtual-key codes: letters and digits are ASCII,
        // the bracket keys are VK_OEM_4/VK_OEM_6, Escape is 0x1B.
        assert_eq!(
            key_action("U+0050", false),
            Some(KeyAction::SelectTool(PaintTool::Pencil))
        );
        assert_eq!(
            key_action("U+0049", false),
            Some(KeyAction::SelectTool(PaintTool::Eyedropper))
        );
        assert_eq!(key_action("U+005A", true), Some(KeyAction::Undo));
        assert_eq!(key_action("U+0059", true), Some(KeyAction::Redo));
        assert_eq!(
            key_action("U+00DB", false),
            Some(KeyAction::BrushSizeDelta(-1))
        );
        assert_eq!(
            key_action("U+00DD", false),
            Some(KeyAction::BrushSizeDelta(1))
        );
        assert_eq!(key_action("U+001B", false), Some(KeyAction::CancelStroke));
        // Cocoa reports the typed character; Escape is the raw control char.
        assert_eq!(key_action("[", false), Some(KeyAction::BrushSizeDelta(-1)));
        assert_eq!(key_action("\u{1b}", false), Some(KeyAction::CancelStroke));
        // Unknown virtual-key codes and unmapped GDK names stay unmapped.
        assert_eq!(key_action("U+0070", false), None);
        assert_eq!(key_action("F5", false), None);
    }

    #[test]
    fn refresh_policy_includes_cancelled_strokes() {
        assert!(refresh_after_key_action(KeyAction::CancelStroke));
    }

    #[test]
    fn brush_delta_clamps_between_one_and_the_engine_maximum() {
        let mut doc = PaintDocument::new(16, 16).expect("doc");
        doc.set_brush_size(3);
        assert_eq!(apply_brush_delta(&mut doc, -1), 2);
        doc.set_brush_size(1);
        assert_eq!(apply_brush_delta(&mut doc, -1), 1, "never below one");
        assert_eq!(apply_brush_delta(&mut doc, 1), 2);
        doc.set_brush_size(u32::MAX);
        let capped = apply_brush_delta(&mut doc, 1);
        assert!(
            capped >= 2 && capped <= 32,
            "engine caps the brush: {capped}"
        );
    }

    #[test]
    fn chrome_text_tracks_name_dirty_state_and_tool() {
        let mut doc = PaintDocument::new(64, 48).expect("doc");
        let (title, status) = chrome_texts(&doc);
        assert_eq!(title, "Drawing Board — Untitled");
        assert_eq!(status, "64×48 · Pencil · Untitled · saved");

        doc.set_tool(PaintTool::Line);
        doc.set_primary([220, 30, 30, 255]);
        doc.begin_stroke(2, 2);
        doc.stroke_to(10, 10);
        doc.end_stroke().expect("line commits");
        let (title, status) = chrome_texts(&doc);
        assert_eq!(title, "Drawing Board — Untitled *");
        assert!(status.ends_with("· modified"), "{status}");
        assert!(status.contains("Line"), "{status}");

        let path = temp_path("chrome.png");
        doc.save_png(&path).expect("save");
        assert!(!doc.dirty());
        let (title, _) = chrome_texts(&doc);
        assert!(title.contains("chrome.png"), "{title}");
        assert_eq!(
            status_with_pointer(&doc, 5, 7).split(" · ").last(),
            Some("pos 5,7")
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn refresh_policy_follows_committed_changes_only() {
        assert!(refresh_after_pointer_down(StrokeOutcome::Committed));
        assert!(refresh_after_pointer_down(StrokeOutcome::Picked([
            1, 2, 3, 255
        ])));
        assert!(!refresh_after_pointer_down(StrokeOutcome::Started));
        assert!(!refresh_after_pointer_down(StrokeOutcome::Busy));
        assert!(!refresh_after_pointer_down(StrokeOutcome::NoOp));

        assert!(refresh_after_key_action(KeyAction::Undo));
        assert!(refresh_after_key_action(KeyAction::Redo));
        assert!(!refresh_after_key_action(KeyAction::SelectTool(
            PaintTool::Pencil
        )));
        assert!(!refresh_after_key_action(KeyAction::BrushSizeDelta(1)));
    }

    #[test]
    fn save_path_prefers_document_then_app_data_then_temp() {
        let mut fresh = PaintDocument::new(16, 16).expect("doc");
        let app_dir = Path::new("/app-data");
        assert_eq!(
            save_path(&fresh, Some(app_dir)),
            Path::new("/app-data")
                .join("native-gui")
                .join("paint")
                .join("untitled.png")
        );
        assert_eq!(
            save_path(&fresh, None),
            std::env::temp_dir()
                .join("native-gui")
                .join("paint")
                .join("untitled.png")
        );

        let path = temp_path("own.png");
        fresh.save_png(&path).expect("save");
        assert_eq!(save_path(&fresh, Some(app_dir)), path);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_keys_map_ctrl_and_ctrl_shift_in_all_spellings() {
        assert_eq!(save_key_action("s", true, false), Some(SaveKey::Save));
        assert_eq!(save_key_action("S", true, false), Some(SaveKey::Save));
        assert_eq!(save_key_action("U+0053", true, false), Some(SaveKey::Save));
        assert_eq!(save_key_action("s", true, true), Some(SaveKey::SaveAs));
        assert_eq!(save_key_action("U+0053", true, true), Some(SaveKey::SaveAs));
        assert_eq!(save_key_action("s", false, false), None);
        assert_eq!(
            save_key_action("s", false, true),
            None,
            "Shift alone is not Save As"
        );
        assert_eq!(save_key_action("z", true, true), None);
    }

    #[test]
    fn escape_spellings_are_recognized_for_prompt_cancel() {
        assert!(is_escape_key("Escape"));
        assert!(is_escape_key("esc"));
        assert!(is_escape_key("U+001B"));
        assert!(is_escape_key("\u{1b}"));
        assert!(!is_escape_key("e"));
        assert!(!is_escape_key("F5"));
    }

    #[test]
    fn save_format_picks_jpeg_only_for_jpeg_extensions() {
        assert_eq!(save_format(Path::new("a.png")), SaveFormat::Png);
        assert_eq!(save_format(Path::new("a.bmp")), SaveFormat::Png);
        assert_eq!(save_format(Path::new("a.jpg")), SaveFormat::Jpeg);
        assert_eq!(save_format(Path::new("a.JPEG")), SaveFormat::Jpeg);
        assert_eq!(save_format(Path::new("noext")), SaveFormat::Png);
    }

    #[test]
    fn save_document_round_trips_and_clears_the_dirty_flag() {
        let mut doc = PaintDocument::new(24, 24).expect("doc");
        doc.set_primary([220, 30, 30, 255]);
        doc.begin_stroke(4, 4);
        doc.end_stroke();
        assert!(doc.dirty());
        assert_eq!(close_intent(&doc), CloseIntent::Confirm);

        let path = temp_path("roundtrip.png");
        save_document(&mut doc, &path).expect("save via shell core");
        assert!(!doc.dirty());
        assert_eq!(close_intent(&doc), CloseIntent::Close);

        let reopened = PaintDocument::open(&path).expect("reopen");
        assert_eq!(reopened.pixel(4, 4), Some([220, 30, 30, 255]));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn close_intent_asks_only_for_unsaved_changes() {
        let doc = PaintDocument::new(8, 8).expect("doc");
        assert_eq!(close_intent(&doc), CloseIntent::Close);
    }

    #[test]
    fn save_as_requires_a_name_and_records_the_chosen_path() {
        let mut doc = PaintDocument::new(16, 16).expect("doc");
        assert_eq!(suggested_save_name(&doc), "untitled.png");
        assert_eq!(save_shortcut(&doc), None, "untitled documents must ask");

        for blank in ["", "   ", "\t"] {
            let outcome = save_as(&mut doc, blank);
            assert_eq!(outcome, SaveAsOutcome::EmptyPath);
            assert_eq!(outcome.status_message(), "Save As: enter a file name");
        }
        assert!(doc.path().is_none(), "a blank name must not save");

        let path = temp_path("save_as.png");
        let outcome = save_as(&mut doc, &format!("  {}  ", path.display()));
        assert_eq!(
            outcome,
            SaveAsOutcome::Saved { path: path.clone() },
            "the typed path is trimmed"
        );
        assert!(outcome.status_message().starts_with("Saved "));
        assert_eq!(doc.path(), Some(path.as_path()));
        assert_eq!(
            suggested_save_name(&doc),
            path.file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(
            save_shortcut(&doc),
            Some(path.clone()),
            "Ctrl+S now saves over the chosen path"
        );
        assert!(!doc.dirty());

        // A directory target fails without losing the document state.
        let dir = std::env::temp_dir();
        let failed = save_as(&mut doc, dir.to_str().unwrap());
        assert!(matches!(failed, SaveAsOutcome::Failed { .. }));
        assert!(failed.status_message().starts_with("Save failed: "));
        assert_eq!(doc.path(), Some(path.as_path()));
        let _ = std::fs::remove_file(&path);
    }
}

/// Shared handlers for the native image menu and portable typed fallback.
/// mode: 0 resize (WIDTHxHEIGHT), 1 import, 2 export.
pub fn image_command(
    doc: &mut PaintDocument,
    mode: u8,
    input: &str,
) -> Result<(), crate::paint_core::PaintError> {
    use crate::paint_core::{PaintError, Rgba8Image};
    match mode {
        0 => {
            let (w, h) = input
                .trim()
                .split_once('x')
                .ok_or(PaintError::InvalidDimensions {
                    width: 0,
                    height: 0,
                })?;
            let width = w
                .trim()
                .parse()
                .map_err(|_| PaintError::InvalidDimensions {
                    width: 0,
                    height: 0,
                })?;
            let height = h
                .trim()
                .parse()
                .map_err(|_| PaintError::InvalidDimensions {
                    width: 0,
                    height: 0,
                })?;
            doc.resize(width, height)
        }
        1 => doc.import_image(&Rgba8Image::open(std::path::Path::new(input.trim()))?),
        _ => doc.export(std::path::Path::new(input.trim())),
    }
}

/// Starts a fresh document only after the shell has obtained discard consent.
/// A rejected/cancelled action must leave pixels, text and undo history alone.
pub fn new_transparent_canvas(
    doc: &mut PaintDocument,
    discard: bool,
) -> Result<bool, crate::paint_core::PaintError> {
    if close_intent(doc) == CloseIntent::Confirm && !discard {
        return Ok(false);
    }
    *doc = PaintDocument::new_transparent(800, 600)?;
    Ok(true)
}

/// Cocoa emits Char after KeyDown even for function/command keys.
#[derive(Default)]
pub struct TextCharFilter {
    command: bool,
}
impl TextCharFilter {
    pub fn key_down(&mut self, ctrl: bool) {
        self.command = ctrl;
    }
    pub fn committed(&mut self, text: &str) -> String {
        if std::mem::take(&mut self.command) {
            return String::new();
        }
        text.chars()
            .filter(|c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(c))
            .collect()
    }
}

#[cfg(test)]
mod input_and_new_regressions {
    use super::*;
    use native_gui::{UiEvent, WidgetId};
    #[test]
    fn cocoa_keydown_then_char_does_not_insert_commands() {
        let canvas = WidgetId(42);
        let mut filter = TextCharFilter::default();
        for (key, ctrl) in [
            ("\u{f702}", false),
            ("\u{f703}", false),
            ("\u{f728}", false),
            ("\r", false),
            ("\u{7f}", false),
            ("\t", false),
            ("z", true),
        ] {
            let events = [
                UiEvent::KeyDown {
                    widget_id: canvas,
                    key: key.into(),
                    ctrl,
                    shift: false,
                    alt: false,
                },
                UiEvent::Char {
                    widget_id: canvas,
                    text: key.into(),
                },
            ];
            for event in events {
                match event {
                    UiEvent::KeyDown { ctrl, .. } => filter.key_down(ctrl),
                    UiEvent::Char { text, .. } => assert!(filter.committed(&text).is_empty()),
                    _ => unreachable!(),
                }
            }
        }
        // A command which produced no Char must not eat the next typed letter.
        filter.key_down(true);
        filter.key_down(false);
        assert_eq!(filter.committed("Hello é"), "Hello é");
    }
    #[test]
    fn new_transparent_requires_discard_consent_when_dirty() {
        let mut doc = PaintDocument::new(8, 8).unwrap();
        doc.begin_stroke(1, 1);
        doc.end_stroke();
        assert_eq!(close_intent(&doc), CloseIntent::Confirm);
        assert!(!new_transparent_canvas(&mut doc, false).unwrap());
        assert_eq!(doc.image().width(), 8);
        assert!(doc.undo().is_some()); // cancel preserved history
        doc.redo();
        assert!(new_transparent_canvas(&mut doc, true).unwrap());
        assert_eq!(doc.image().width(), 800);
        assert_eq!(doc.image().pixel(0, 0), Some([0, 0, 0, 0]));
        assert!(doc.undo().is_none());
        assert!(new_transparent_canvas(&mut doc, false).unwrap());
    }
}

#[cfg(test)]
mod alpha_regression {
    use super::*;
    #[test]
    fn rgb_choice_preserves_alpha_and_cancel_is_noop() {
        let mut doc = PaintDocument::new(8, 8).unwrap();
        doc.set_primary([1, 2, 3, 42]);
        assert!(apply_color_choice(&mut doc, Some([4, 5, 6])));
        assert_eq!(doc.primary(), [4, 5, 6, 42]);
        assert!(!apply_color_choice(&mut doc, None));
        assert_eq!(doc.primary(), [4, 5, 6, 42]);
    }
}
