//! Example Browser: a branded launcher for every Native GUI example.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).
//!
//! Browse the catalog by category or search, read a short description and
//! the example's own documentation, preview its screenshot from the capture
//! gallery (preferring this platform's toolkit), and launch it with one
//! click: the browser runs `cargo run --features <host backend> --example
//! <name>` in the background and reports in its status bar when the example
//! exits. The command can also be copied, and the source or widget reference
//! opened in the default app.
//!
//! The backend-agnostic app lives in `examples/common/example_browser_app.rs`
//! over the catalog model in `examples/common/example_browser_core.rs`; the
//! headless walkthrough `examples/mock_example_browser.rs` drives the same app
//! on the Mock backend.

#[path = "common/example_browser_app.rs"]
mod example_browser_app;
#[path = "common/example_browser_core.rs"]
mod example_browser_core;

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
#[path = "common/showcase_forms.rs"]
mod showcase_forms;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use example_browser_app::ExampleBrowser;
use native_gui::GuiResult;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::path::PathBuf;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tour = showcase_forms::example_browser_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsExampleBrowser",
            "native-gui Example Browser",
            showcase::Showcased::from_env(
                showcase_forms::ShowcaseExampleBrowserApp::new(root),
                tour,
            ),
        );
    }
    platform_backend::run_app(
        "NativeGuiRsExampleBrowser",
        "native-gui Example Browser",
        ExampleBrowser::new(root),
    )
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!(
        "gui_example_browser needs a native backend: Linux --features gtk-backend, \
         Windows --features windows-backend, or macOS --features cocoa-backend. \
         The headless walkthrough is `cargo run --example mock_example_browser`."
    );
    Ok(())
}
