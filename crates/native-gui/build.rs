//! Build script for `native-gui`.
//!
//! On MSVC Windows targets this embeds an execution-level manifest into the
//! package's example, bench, and bin executables via linker options
//! (`cargo:rustc-link-arg-examples` / `-benches` / `-bins`). The manifest
//! carries two things:
//!
//! 1. `requestedExecutionLevel level='asInvoker'` (via `/MANIFESTUAC`).
//!    Why: Windows UAC "installer detection" (`EnableInstallerDetection`) uses
//!    heuristics - an executable whose file name contains installer keywords
//!    such as `patch`, `setup`, `update`, or `install` *and* that has no
//!    manifest declaring `requestedExecutionLevel` - to treat it as an
//!    installer. The example `gui_event_dispatch` contains `patch`, so shells
//!    could refuse an unelevated launch with an elevation prompt/error, which
//!    hangs the Windows screenshot-capture lane.
//!    Declaring `requestedExecutionLevel level='asInvoker'` removes the
//!    heuristic's manifest condition: the example simply runs in the caller's
//!    (unelevated) context. Nothing is elevated and no security setting is
//!    changed. The same keyword hazard applies to benchmark binaries (the
//!    Criterion target `event_dispatch` carries `patch`), so benches get the
//!    manifest too.
//!
//! 2. A `Microsoft.Windows.Common-Controls` v6.0.0.0 dependency (via
//!    `/MANIFESTINPUT`), plus `supportedOS` entries. Why: without the v6
//!    activation context, every user32/comctl32 control renders in the classic
//!    (pre-XP) style - boxy borders, MS Sans Serif, no themed scrollbars or
//!    buttons - which makes the examples look like Windows 95.
//!    The v6 dependency turns on visual styles for buttons, edits, list
//!    boxes, progress bars, track bars, and friends, and restores the
//!    modern system font. It also registers the `SysLink` window class.
//!
//! 3. Per-Monitor v2 DPI awareness (`dpiAware` = `true/pm` plus
//!    `dpiAwareness` = `PerMonitorV2`, via `/MANIFESTINPUT`). Why: without a
//!    declaration Windows runs the process DPI-unaware, so `GetDpiForWindow`
//!    reports the virtualized 96, the lane's DPI-scaled metrics never scale,
//!    and scaled displays get a bitmap-stretched (blurry) app - the
//!    a gap is tracked. Test binaries and downstream
//!    apps carry no manifest, so `Win32Backend::new` also declares the same
//!    context at runtime.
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

use std::path::PathBuf;

/// Merged into the linker-generated manifest by `/MANIFESTINPUT`. Deliberately
/// has no root `<assemblyIdentity>`: `link.exe` generates one for the binary,
/// and a second one in an input manifest fails the merge.
const MANIFEST_INPUT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{e2011457-1546-43c5-a5fe-008deee3d3f0}" />
      <supportedOS Id="{35138b9a-5d96-4fbd-8e2d-a2440225f93a}" />
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}" />
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}" />
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" />
    </application>
  </compatibility>
</assembly>
"#;

fn main() {
    // Re-run only when this script changes.
    println!("cargo:rerun-if-changed=build.rs");

    // The repository's root README only exists in a checkout, not in the
    // published package; its snippets are doctested when it is present.
    println!("cargo:rustc-check-cfg=cfg(native_gui_repo_checkout)");
    if std::path::Path::new("../../README.md").is_file() {
        println!("cargo:rustc-cfg=native_gui_repo_checkout");
    }

    // `/MANIFEST*` are MSVC link.exe options.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }

    // The visual-styles fragment must exist on disk for `/MANIFESTINPUT`.
    let manifest_path = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR is set"))
        .join("native-gui-visual-styles.manifest");
    std::fs::write(&manifest_path, MANIFEST_INPUT).expect("write manifest input");
    let manifest_input = format!("/MANIFESTINPUT:{}", manifest_path.display());

    // `/MANIFESTUAC` makes link.exe generate the UAC trust-info fragment with
    // `requestedExecutionLevel level='asInvoker'`; `/MANIFEST:EMBED` embeds
    // the resulting manifest as the executable's RT_MANIFEST resource, and
    // `/MANIFESTINPUT` merges in the visual-styles dependency.
    for flag in [
        "/MANIFEST:EMBED",
        "/MANIFESTUAC:level='asInvoker'",
        manifest_input.as_str(),
    ] {
        println!("cargo:rustc-link-arg-benches={flag}");
        println!("cargo:rustc-link-arg-tests={flag}");
    }
}
