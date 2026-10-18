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
//! `gtk-backend` alias also enables `e2e`). On `wasm32-unknown-unknown`, `web`
//! (or its `web-backend` alias) selects `native-gui-web`'s DOM backend and is
//! inert on desktop hosts. `tui` (or `tui-backend`, which also enables the
//! deterministic e2e adapter) selects the headless cell-grid backend on
//! non-wasm hosts; a desktop backend keeps precedence when both are enabled.
//! All supplied backends implement display enumeration
//! and consequently enable the core's `displays` feature. Without any backend,
//! `NativeBackend` and `app::run` are absent; use the backend-generic
//! [`app::run_with`] with a consumer-supplied implementation.

pub use native_gui_core::*;

pub mod app;
pub mod prelude;

pub use app::{App, AppFlow};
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

    // B-1205: the DOM path the wasm examples/capture shell expect.
    // Desktop hosts have no wasm32 dependency, so this module is only
    // present in a wasm32 build with `web` selected.
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    pub use native_gui_web as web;

    // B-1202: the headless cell-grid backend. Non-wasm only; the
    // dependency is target-scoped above.
    #[cfg(all(not(target_arch = "wasm32"), feature = "tui"))]
    pub use native_gui_tui as tui;
}

#[cfg(all(target_os = "windows", feature = "win32"))]
pub type NativeBackend = native_gui_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk"))]
pub type NativeBackend = native_gui_gtk::GtkBackend;

#[cfg(all(target_os = "macos", feature = "cocoa"))]
pub type NativeBackend = native_gui_cocoa::MacosBackend;

#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub type NativeBackend = native_gui_web::WebBackend;

// Backend precedence for the headless lane: a desktop backend always wins so
// adding `tui-backend` to an existing native command cannot silently change
// what that command shows. Without a desktop backend, TUI wins over the Mock
// fallback.
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "tui",
    not(any(
        all(target_os = "windows", feature = "win32"),
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "macos", feature = "cocoa"),
    ))
))]
pub type NativeBackend = native_gui_tui::TuiBackend;

#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "windows", feature = "win32"),
        all(target_os = "linux", feature = "gtk"),
        all(target_os = "macos", feature = "cocoa"),
        all(target_arch = "wasm32", feature = "web"),
        all(not(target_arch = "wasm32"), feature = "tui")
    ))
))]
pub type NativeBackend = native_gui_mock::MockBackend;

#[cfg(feature = "e2e")]
pub use native_gui_mock::e2e;
