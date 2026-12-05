//! `native-gui` is a cross-platform GUI library for Rust desktop applications
//! that drives the operating system's own controls through direct native
//! backends (Win32 on Windows, GTK4 on Linux, Cocoa on macOS), with a
//! headless Mock backend for tests.
//!
//! - **Native controls**: real Win32 `HWND`, GTK4 `GtkWidget`, and AppKit
//!   `NSView` widgets. There is no embedded browser engine unless you enable the opt-in `webview` feature, which hosts the system engine (WebView2, WKWebView, or WebKitGTK).
//! - **One API**: an [`App`] built against [`ui::Ui`] runs unchanged on every
//!   backend, including the headless Mock used in unit and e2e tests.
//!
//! Start with the tutorial (`docs/guides/tutorial.md`) and the cookbook
//! (`docs/guides/cookbook.md`) in the repository.
//!
//! # Consumer features
//!
//! Defaults enable `full`: the existing module API and Mock fallback remain
//! available (`serde` serialization is opt-in via `--features serde`). With `default-features = false`, only the shared
//! widget/UI/backend contract is selected. Opt into `i18n`, `window-state`,
//! `bindings`, `routes`, `async`, `displays`, or `declarative` as needed.
//! `window-state` also enables display enumeration.
//!
//! `mock` enables the headless backend and its prelude/extension exports;
//! `e2e` also enables Mock. `gtk`, `win32`, and `cocoa` select the native backend
//! on their respective hosts without requiring Mock; the `gtk-backend`,
//! `windows-backend`, and `cocoa-backend` aliases do the same (add `e2e`
//! explicitly to drive a native backend from tests). On `wasm32-unknown-unknown`, `web`
//! (or its `web-backend` alias) selects `native-gui-web`'s DOM backend and is
//! inert on desktop hosts. `tui` (or `tui-backend`, which also enables the
//! deterministic e2e adapter) selects the headless cell-grid backend on
//! non-wasm hosts; a desktop backend keeps precedence when both are enabled.
//! All supplied backends implement display enumeration
//! and consequently enable the core's `displays` feature. Without any backend,
//! `NativeBackend` and `app::run` are absent; use the backend-generic
//! [`app::run_with`] with a consumer-supplied implementation.

#![deny(rustdoc::broken_intra_doc_links)]
// `criterion` is optional and only used by the benches behind the `bench`
// feature; naming it here keeps cargo's unused-dependency check accurate
// without moving it to a non-optional dev-dependency.
#[cfg(feature = "bench")]
use criterion as _;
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

    // The DOM path the wasm examples/capture shell expect.
    // Desktop hosts have no wasm32 dependency, so this module is only
    // present in a wasm32 build with `web` selected.
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    pub use native_gui_web as web;

    // The headless cell-grid backend. Non-wasm only; the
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

/// Compiles (and runs) the Rust snippets in the user-facing guides as
/// doctests, so the documentation cannot drift from the API (dogfood report
/// item 2). Only active under `cargo test --doc`; the guides live outside the
/// package, so this never affects normal or published builds.
#[cfg(all(doctest, feature = "full"))]
mod guide_doctests {
    #[doc = include_str!("../../../README.md")]
    struct Readme;

    #[doc = include_str!("../../../docs/guides/tutorial.md")]
    struct Tutorial;

    #[doc = include_str!("../../../docs/guides/cookbook.md")]
    struct Cookbook;

    #[doc = include_str!("../../../docs/reference/widget-reference.md")]
    struct WidgetReference;

    #[cfg(feature = "e2e")]
    #[doc = include_str!("../../../docs/guides/e2e-guide.md")]
    struct E2eGuide;
}
