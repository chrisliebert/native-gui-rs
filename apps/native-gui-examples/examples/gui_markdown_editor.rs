//! Native Markdown Editor word processor demo (B-801, MD-006).
//!
//! Provides a WordPad-style live Markdown word processor with:
//! - RichText editor displaying styled runs (bold, italic, code, headings, etc.)
//! - ArtProvider toolbar and standard menus (File, Edit, Format, Insert, View, Help)
//! - Word count, line/column tracking, and status bar
//! - Drag & drop handling and close guard
//!
//! Shared core is in `examples/common/markdown_editor.rs`; headless tests in
//! `examples/mock_markdown_editor.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/markdown_editor.rs"]
mod markdown_editor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use markdown_editor::MarkdownEditor;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui::app;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let app = MarkdownEditor::with_sample();
    if let Err(e) = app::run("Markdown Editor", app) {
        eprintln!("Markdown Editor error: {e}");
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    println!("gui_markdown_editor requires a native backend feature (gtk-backend, windows-backend, cocoa-backend)");
}
