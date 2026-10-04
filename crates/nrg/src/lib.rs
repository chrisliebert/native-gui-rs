//! `nrg` (Native Rust GUI, pronounced *"energy"*) provides a high-energy, cross-platform
//! GUI abstraction with direct native OS backends (Win32, GTK4, Cocoa).
//!
//! # Pure Native Power. Zero Webview Waste.
//!
//! - **Zero Nuclear Waste**: Pure native controls (16 MiB RAM vs 300+ MiB Electron process trees).
//! - **Instant Ignition**: Cold-starts in under 10 ms with sub-millisecond event dispatch.
//! - **True Native Voltage**: Direct Win32 `HWND`, GTK4 `GtkWidget`, and macOS `NSView` controls.

pub use nrg_core::*;

pub mod app;
pub mod prelude;

pub use app::{App, AppFlow};
pub use nrg_core::taffy;
#[cfg(feature = "mock")]
pub use nrg_mock::MockUiExt;

pub mod backend {
    #[cfg(feature = "mock")]
    pub use nrg_mock as mock;

    #[cfg(all(target_os = "windows", feature = "win32"))]
    pub use nrg_win32 as windows_win32;

    #[cfg(all(target_os = "linux", feature = "gtk"))]
    pub use nrg_gtk as linux_gtk;

    #[cfg(all(target_os = "macos", feature = "cocoa"))]
    pub use nrg_cocoa as macos_cocoa;
}

#[cfg(all(target_os = "windows", feature = "win32"))]
pub type NativeBackend = nrg_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk"))]
pub type NativeBackend = nrg_gtk::GtkBackend;

#[cfg(all(target_os = "macos", feature = "cocoa"))]
pub type NativeBackend = nrg_cocoa::MacosBackend;

#[cfg(not(any(
    all(target_os = "windows", feature = "win32"),
    all(target_os = "linux", feature = "gtk"),
    all(target_os = "macos", feature = "cocoa")
)))]
pub type NativeBackend = nrg_mock::MockBackend;

#[cfg(feature = "e2e")]
pub use nrg_mock::e2e;
