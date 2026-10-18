//! B-714 preview-only foundation; guarded mutation/recovery waits for B-739.
//! Set NATIVE_GUI_BATCH_RENAMER_FOLDER to an absolute private fixture directory to
//! opt into a bounded startup preview with a `preview-` prefix. Unset means
//! no startup selection or scan; this variable never enables mutation.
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
    let folder = std::env::var_os("NATIVE_GUI_BATCH_RENAMER_FOLDER").map(std::path::PathBuf::from);
    let sample = folder.is_none();
    platform_backend::run_app(
        "NativeGuiRsBatchRenamer",
        "Batch Renamer",
        batch_renamer::shell::RenamerApp::with_startup_folder(folder.as_deref())
            .with_sample_data(sample)
            .with_mutation(true),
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
        "Batch Renamer preview requires gtk-backend, windows-backend or cocoa-backend. Apply is blocked by B-739."
    );
    Ok(())
}
