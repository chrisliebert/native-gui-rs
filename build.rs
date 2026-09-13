//! Build script for `native-gui-rs`.
//!
//! On MSVC Windows targets this embeds an execution-level `asInvoker` manifest
//! into the package's example, bench, and bin executables via linker options
//! (`cargo:rustc-link-arg-examples` / `-benches` / `-bins`).
//!
//! Why: Windows UAC "installer detection" (`EnableInstallerDetection`) uses
//! heuristics - an executable whose file name contains installer keywords such
//! as `patch`, `setup`, `update`, or `install` *and* that has no manifest
//! declaring `requestedExecutionLevel` - to treat it as an installer. The
//! example `gui_event_dispatch` contains `patch`, so shells could refuse an
//! unelevated launch with an elevation prompt/error, which hangs the Windows
//! screenshot-capture lane (backlog B-220/B-222). Declaring
//! `requestedExecutionLevel level='asInvoker'` removes the heuristic's
//! manifest condition: the example simply runs in the caller's (unelevated)
//! context. Nothing is elevated and no security setting is changed.
//! The same keyword hazard applies to benchmark binaries (the Criterion target
//! `event_dispatch` carries `patch`), so benches get the manifest too.
//!
//! Scope and safety:
//! * Only for `target_os = "windows"` with `target_env = "msvc"`, because
//!   `/MANIFEST*` are MSVC `link.exe` options; MinGW/GNU and non-Windows
//!   targets are untouched, as are check-only commands (`cargo check`,
//!   `cargo clippy`), which never invoke the linker.
//! * Only for this package's own bin, bench, and example targets. Cargo attaches
//!   build-script link arguments to the emitting package's units, so a
//!   dependent that links its own binary never inherits these flags; only this
//!   crate's examples (the binaries documented in `examples/` and captured by
//!   `scripts/capture_windows_screenshots.ps1`), its benches, and its bins are
//!   affected.
//! * The build script is dependency-free and does nothing on any other target.
//!
//! See `docs/backlog.md` B-222 for the investigation and verification.

fn main() {
    // Re-run only when this script changes.
    println!("cargo:rerun-if-changed=build.rs");

    // `/MANIFEST*` are MSVC link.exe options.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }

    // `/MANIFESTUAC` makes link.exe generate the UAC trust-info fragment with
    // `requestedExecutionLevel level='asInvoker'`; `/MANIFEST:EMBED` embeds
    // the resulting manifest as the executable's RT_MANIFEST resource.
    for flag in ["/MANIFEST:EMBED", "/MANIFESTUAC:level='asInvoker'"] {
        println!("cargo:rustc-link-arg-examples={flag}");
        println!("cargo:rustc-link-arg-benches={flag}");
        println!("cargo:rustc-link-arg-bins={flag}");
    }
}
