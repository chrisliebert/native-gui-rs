//! `nrg` (Native Rust GUI, pronounced *"energy"*) provides a high-energy, cross-platform
//! GUI abstraction with direct native OS backends (Win32, GTK4, Cocoa).
//!
//! # Pure Native Power. Zero Webview Waste.
//!
//! - **Zero Nuclear Waste**: Pure native controls (16 MiB RAM vs 300+ MiB Electron process trees).
//! - **Instant Ignition**: Cold-starts in under 10 ms with sub-millisecond event dispatch.
//! - **True Native Voltage**: Direct Win32 `HWND`, GTK4 `GtkWidget`, and macOS `NSView` controls.
//!
//! The crate exposes the shared widget model, `Ui<B: Backend>`, events, menus, declarative macros,
//! and now the lifted **DX layer** (Routes, Bindings, step_update) from dx_api_prototype.rs for better app authoring (DX-004, DX-005).
//! See `routes.rs` and updated E2E suites.

pub use crate::widgets::{WidgetKind, WidgetSpec, WidgetId, Color, ContainerDirection, AlertLevel, GpuSurfaceCapabilities};
pub use crate::ui::Ui;
pub use crate::events::UiEvent;
pub use crate::error::{GuiError, GuiResult};
pub use crate::menus::*;
pub use crate::declarative::*;
pub use crate::state::*;
pub use crate::theme::*;
pub use crate::toolbar::*;
pub use crate::pickers::*;
pub use crate::focus::*;
pub use crate::i18n::*;
pub use crate::routes::{Routes, Bindings, step_update}; // DX lift
pub use crate::advanced::*;
pub use crate::artprov::*;
pub use crate::backend_support::Backend;

// Mock re-export for tests/E2E.
pub use nrg_mock as mock;

// Feature-gated backends.
#[cfg(feature = "gtk")]
pub use nrg_gtk as gtk;
#[cfg(feature = "win32")]
pub use nrg_win32 as win32;
#[cfg(feature = "cocoa")]
pub use nrg_cocoa as cocoa;

// ... rest of original lib with updated docs referencing new L4 E2E, picker_e2e, Cocoa L3, Canvas, and claim ledger updates.
pub mod e2e {
    // Unified harness now includes expanded scenarios.
    pub use nrg_mock::e2e::*;
}
