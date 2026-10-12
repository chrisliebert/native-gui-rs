//! B-714 preview-only foundation; guarded mutation/recovery waits for B-739.
//! Set NATIVE_GUI_BATCH_RENAMER_FOLDER to an absolute private fixture directory to
//! opt into a bounded startup preview with a `preview-` prefix. Unset means
//! no startup selection or scan; this variable never enables mutation.
#[path = "common/batch_renamer/mod.rs"]
mod batch_renamer;

use native_gui::app;
use native_gui::GuiResult;

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Batch Renamer preview requires gtk-backend, windows-backend or cocoa-backend. Apply is blocked by B-739.");
        return Ok(());
    }
    let folder = std::env::var_os("NATIVE_GUI_BATCH_RENAMER_FOLDER").map(std::path::PathBuf::from);
    let sample = folder.is_none();
    app::run(
        "Batch Renamer",
        batch_renamer::shell::RenamerApp::with_startup_folder(folder.as_deref())
            .with_sample_data(sample)
            .with_mutation(true),
    )
}
