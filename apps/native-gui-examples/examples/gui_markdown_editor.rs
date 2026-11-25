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
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/markdown_editor.rs"]
mod markdown_editor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_editors.rs"]
mod showcase_editors;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use markdown_editor::MarkdownEditor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let tour = showcase_editors::markdown_editor_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        if let Err(e) = platform_backend::run_app(
            "NativeGuiRsMarkdownEditor",
            "Markdown Editor",
            showcase::Showcased::from_env(
                showcase_editors::markdown_editor::MarkdownEditor::with_sample(),
                tour,
            ),
        ) {
            eprintln!("Markdown Editor error: {e}");
        }
        return;
    }

    let app = MarkdownEditor::with_sample();
    // `run_app` publishes the TUI/Web capture-ready signal and honours the
    // autoclose budget; the facade's `app::run` selects a backend from
    // `native-gui`'s own features and would never print READY here (B-1216).
    if let Err(e) = platform_backend::run_app("NativeGuiRsMarkdownEditor", "Markdown Editor", app) {
        eprintln!("Markdown Editor error: {e}");
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    println!("gui_markdown_editor requires a native backend feature (gtk-backend, windows-backend, cocoa-backend)");
}
