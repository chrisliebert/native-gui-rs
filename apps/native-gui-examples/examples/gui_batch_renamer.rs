//! Batch Renamer with optional guarded filesystem rename execution, transactional rollback,
//! atomic backup journal, and destination collision prevention (B-1477).
//!
//! - Set `NATIVE_GUI_BATCH_RENAMER_FOLDER` to an absolute directory to load it at startup.
//! - By default, guarded filesystem execution is enabled in writable directories with explicit confirmation dialogs.
//! - Set `NATIVE_GUI_BATCH_RENAMER_READONLY=1` or `NATIVE_GUI_BATCH_RENAMER_MUTATION=0` to run in preview-only mode.
#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/batch_renamer/mod.rs"]
mod batch_renamer;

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
#[path = "common/showcase_utils.rs"]
mod showcase_utils;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use showcase_utils::file_manager_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

use native_gui::GuiResult;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_utils::batch_renamer_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsBatchRenamer",
            "Batch Renamer",
            showcase::Showcased::from_env(showcase_utils::ShowcaseBatchRenamerApp::new(), tour),
        );
    }

    let folder = std::env::var_os("NATIVE_GUI_BATCH_RENAMER_FOLDER").map(std::path::PathBuf::from);
    let sample = folder.is_none();
    let readonly = std::env::var("NATIVE_GUI_BATCH_RENAMER_READONLY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || std::env::var("NATIVE_GUI_BATCH_RENAMER_MUTATION")
            .map(|v| v == "0" || v.eq_ignore_ascii_case("false"))
            .unwrap_or(false);
    let mutation = !readonly;
    platform_backend::run_app(
        "NativeGuiRsBatchRenamer",
        "Batch Renamer",
        batch_renamer::shell::RenamerApp::with_startup_folder(folder.as_deref())
            .with_sample_data(sample)
            .with_mutation(mutation),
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
        "Batch Renamer requires gtk-backend, windows-backend, cocoa-backend, or web-backend."
    );
    Ok(())
}
