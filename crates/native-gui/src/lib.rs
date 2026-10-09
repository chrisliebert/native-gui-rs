//! `native-gui` provides a cross-platform native GUI library for Rust desktop applications provides a high-energy, cross-platform
//! GUI abstraction with direct native OS backends (Win32, GTK4, Cocoa).
//!
//! # Pure Native Power. Zero Webview Waste.
//!
//! - **Zero Nuclear Waste**: Pure native controls (16 MiB RAM vs 300+ MiB Electron process trees).
//! - **Instant Ignition**: Cold-starts in under 10 ms with sub-millisecond event dispatch.
//! - **True Native Voltage**: Direct Win32 `HWND`, GTK4 `GtkWidget`, and macOS `NSView` controls.
//!
//! # Consumer features
//!
//! Defaults enable `full`: the existing module API, serialization, and Mock
//! fallback remain available. With `default-features = false`, only the shared
//! widget/UI/backend contract is selected. Opt into `i18n`, `window-state`,
//! `bindings`, `routes`, `async`, `displays`, or `declarative` as needed.
//! `window-state` also enables display enumeration.
//!
//! `mock` enables the headless backend and its prelude/extension exports;
//! `e2e` also enables Mock. `gtk`, `win32`, and `cocoa` select the native backend
//! on their respective hosts without requiring Mock (the compatibility
//! `gtk-backend` alias also enables `e2e`). All supplied backends implement
//! display enumeration and consequently enable the core's `displays` feature.
//! Without any backend, `NativeBackend` and `app::run` are absent; use the
//! backend-generic [`app::run_with`] with a consumer-supplied implementation.

pub use native_gui_core::*;

pub mod app;
pub mod prelude;

pub use app::{App, AppFlow};
#[deprecated(
    since = "1.1.0",
    note = "use native_gui::layout::* instead of direct native_gui::taffy; scheduled for removal in 2.0.0 (B-1100)"
)]
pub use native_gui_core::taffy;
#[cfg(feature = "mock")]
pub use native_gui_mock::MockUiExt;

pub mod backend {
    #[cfg(feature = "mock")]
    pub use native_gui_mock as mock;

    #[cfg(all(target_os = "windows", feature = "win32"))]
    pub use native_gui_win32 as windows_win32;

    #[cfg(all(target_os = "linux", feature = "gtk"))]
    pub use native_gui_gtk as linux_gtk;

    #[cfg(all(target_os = "macos", feature = "cocoa"))]
    pub use native_gui_cocoa as macos_cocoa;
}

#[cfg(all(target_os = "windows", feature = "win32"))]
pub type NativeBackend = native_gui_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk"))]
pub type NativeBackend = native_gui_gtk::GtkBackend;

#[cfg(all(target_os = "macos", feature = "cocoa"))]
pub type NativeBackend = native_gui_cocoa::MacosBackend;

#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "windows", feature = "win32"),
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "macos", feature = "cocoa")
    ))
))]
pub type NativeBackend = native_gui_mock::MockBackend;

#[cfg(feature = "e2e")]
pub use native_gui_mock::e2e;
