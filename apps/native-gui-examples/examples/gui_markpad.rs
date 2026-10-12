//! Native MarkPad Markdown word processor demo (B-801, MD-006).
//!
//! Provides a WordPad-style live Markdown word processor with:
//! - RichText editor displaying styled runs (bold, italic, code, headings, etc.)
//! - ArtProvider toolbar and standard menus (File, Edit, Format, Insert, View, Help)
//! - Word count, line/column tracking, and status bar
//! - Drag & drop handling and close guard
//!
//! Shared core is in `examples/common/markpad.rs`; headless tests in
//! `examples/mock_markpad.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/markpad.rs"]
mod markpad;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use markpad::MarkPad;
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
    let app = if let Ok(readme) = std::fs::read_to_string("README.md") {
        let mut mp = MarkPad::from_text(&readme);
        mp.doc.path = Some(std::path::PathBuf::from("README.md"));
        mp.doc.is_dirty = false;
        mp.status_message = Some(format!("README.md — {} words", mp.doc.stats().words));
        mp
    } else {
        MarkPad::new()
    };
    if let Err(e) = app::run("MarkPad", app) {
        eprintln!("MarkPad error: {e}");
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    println!("gui_markpad requires a native backend feature (gtk-backend, windows-backend, cocoa-backend)");
}
