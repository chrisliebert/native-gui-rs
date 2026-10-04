//! `nrg` (Native Rust GUI, pronounced *"energy"*) provides a high-energy, cross-platform
//! GUI abstraction with direct native OS backends (Win32, GTK4, Cocoa).
//!
//! # Pure Native Power. Zero Webview Waste.
//!
//! - **Zero Nuclear Waste**: Pure native controls (16 MiB RAM vs 300+ MiB Electron process trees).
//! - **Instant Ignition**: Cold-starts in under 10 ms with sub-millisecond event dispatch.
//! - **True Native Voltage**: Direct Win32 `HWND`, GTK4 `GtkWidget`, and macOS `NSView` controls.
//!
//! The crate exposes:
//! - a shared widget model (`WidgetKind`, `WidgetSpec`, including `TextArea`, `FileChooserDialog`, `AlertDialog`, and `VulkanCanvas`)
//! - a backend-agnostic UI manager (`Ui`)
//! - event and callback dispatch (`UiEvent`, `dispatch_events`)
//! - menu APIs (`create_menu`, `add_menu_item`, `attach_menu_to_window`)
//! - container orientation control (`ContainerDirection`)
//! - data list/grid and clipboard operations (`set_data_list_items`, `set_data_grid_rows`, `copy_to_clipboard`, `paste_from_clipboard`)
//! - portable accessibility metadata (`AccessibilitySpec`, `AccessibleRole`, `AccessibilityState`)
//! - focus and tab-order model (`Ui::focus`, `Ui::focus_next`, `Ui::set_focusable`)
//! - theme tokens and light/dark modes (`Theme`, `Ui::set_theme`, `Ui::set_theme_override`)
//! - application bootstrap (`app::run`, `app::App`)
//! - a developer-experience prelude (`nrg::prelude`)
//!
//! # Quick start (mock backend)
//!
//! ```rust
//! use nrg::backend::mock::MockBackend;
//! use nrg::{ContainerDirection, Ui, WidgetKind};
//!
//! # fn main() -> nrg::GuiResult<()> {
//! let backend = MockBackend::default();
//! let mut ui = Ui::new(backend);
//!
//! let window = ui.create(WidgetKind::Window, Some("NRG Demo"))?;
//! let container = ui.create(WidgetKind::Container, None)?;
//! let label = ui.create(WidgetKind::Label, Some("Hello from NRG!"))?;
//!
//! ui.set_container_direction(container, ContainerDirection::Vertical)?;
//! ui.attach(window, container)?;
//! ui.attach(container, label)?;
//! ui.show(window)?;
//! # Ok(())
//! # }
//! ```
//!
//! For full platform examples, see the `examples/` directory and `docs/guides/tutorial.md`.

pub mod access;
pub mod advanced;
pub mod artprov;
pub mod async_ui;
#[doc(hidden)]
pub mod backend_support;
pub mod bindings;
pub mod declarative;
pub mod displays;
pub mod error;
pub mod events;

pub mod focus;
pub mod i18n;
pub mod menus;
pub mod pickers;
pub mod properties;
pub mod routes;
pub mod state;
pub mod theme;
pub mod toolbar;
pub mod ui;
pub mod widgets;
pub mod window_state;

pub use access::{AccessibilitySpec, AccessibilityState, AccessibleAction, AccessibleRole};
pub use advanced::{
    AdvancedFamily, AdvancedHostCapabilities, DecisionCounters, DecisionOutcome, DecisionToken,
    EngineInfo, OperationId,
};
#[cfg(feature = "property-grid")]
pub use advanced::{BatchReport, BatchScope, PropertyGridBackend, PropertyGridCapabilities};
pub use artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
pub use async_ui::{
    TaskClass, TaskCommand, TaskDrainReport, TaskEvent, TaskId, TaskSendError, TaskToken, UiProxy,
    DEFAULT_TASK_QUEUE_CAPACITY,
};
pub use bindings::Bindings;
pub use displays::{logical_pointer_projection, DisplayCapabilities, DisplayInfo, DisplayRect};
pub use error::{GuiError, GuiResult};
pub use events::{AccessibleNotification, UiEvent};
pub use focus::{default_focusable, is_focusable};
pub use menus::{MenuId, MenuItemId};
pub use pickers::{
    ColorDialogData, FontDescriptor, FontDialogData, FontEffects, FontWeight, PickerError,
    PickerResult, Rgba, MAX_CUSTOM_COLORS,
};
pub use properties::{
    ChangeToken, DenialReason, PendingChange, ProjectionMode, PropertyEditor, PropertyError,
    PropertyEvent, PropertyId, PropertyModel, PropertyNode, PropertyNodeKind, PropertyResult,
    PropertyRow, PropertyValue,
};
pub use routes::Routes;
pub use taffy;
pub use theme::{
    HighContrastPreset, Theme, ThemeCapabilities, ThemeColors, ThemeMode, ThemeOverride, ThemeSpacing,
    ThemeTypography,
};
pub use toolbar::{
    ToolDisplay, ToolId, ToolInteraction, ToolSpec, ToolUpdate, ToolbarError, ToolbarItem,
    ToolbarOrientation,
};
pub use ui::{Backend, Capability, InputMode, LoopFlow, Operation, Ui, VulkanCanvasHandle};
pub use widgets::{
    abstractable_widget_types, AlertLevel, CalendarDate, CalendarFirstDayOfWeek,
    CalendarSelectionMode, CanvasPrimitive, CanvasRect, CanvasScene, CanvasSurface, Color,
    ColumnSpec, ContainerDirection, FileChooserMode, GpuDegradationPolicy, GpuSurfaceCapabilities,
    ImageFit, LabelAlignment, LabelWrap, LabelWrapMode, RichTextImage, RowDelta, RowKey, RowSet,
    TextRun, TextStyle, TreeItem, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};
pub use window_state::{
    clamp_to_displays, get_window_state_path, load_window_geometry_from_path,
    save_window_geometry_to_path, RectGeometry, WindowGeometry, WindowShowState,
};

// ---------------------------------------------------------------------------
// Test-only Mock backend (B-880)
// ---------------------------------------------------------------------------
//
// The unit tests in `ui.rs`, `declarative.rs`, `bindings.rs`, and `advanced.rs`
// drive the shared Mock backend to assert the `Ui` contract. They cannot use
// the `nrg-mock` crate directly: a crate's unit tests are compiled into a
// *distinct* crate identity from the rlib that `nrg-mock` was built against, so
// `nrg-mock`'s `impl Backend for MockBackend` satisfies the rlib's `Backend`,
// not the test build's (`E0277`: "the trait `ui::Backend` is not implemented
// for `MockBackend`"). A dev-dependency on `nrg-mock` cannot fix that.
//
// Compiling the Mock backend's own source into this test build, under this
// crate's identity, makes its `impl Backend for MockBackend` target exactly the
// `Backend` these unit tests use. `extern crate self as nrg_core` lets the
// included source's `use nrg_core::…` paths resolve back to this crate. All of
// it is `#[cfg(test)]`-gated: the library, its examples, and a packaged release
// never compile or reference it.
#[cfg(test)]
extern crate self as nrg_core;

#[cfg(test)]
#[doc(hidden)]
#[path = "../../nrg-mock/src/lib.rs"]
pub mod test_support;
