//! `native-gui-rs` provides a small cross-platform GUI abstraction with native backends.
//!
//! The crate exposes:
//! - a shared widget model (`WidgetKind`, `WidgetSpec`, including `TextArea`, `FileChooserDialog`, `AlertDialog`, and `VulkanCanvas`)
//! - a backend-agnostic UI manager (`Ui`)
//! - event and callback dispatch (`UiEvent`, `dispatch_events`)
//! - menu APIs (`create_menu`, `add_menu_item`, `attach_menu_to_window`)
//! - container orientation control (`ContainerDirection`)
//! - data list/grid and clipboard operations (`set_data_list_items`, `set_data_grid_rows`, `copy_to_clipboard`, `paste_from_clipboard`)
//! - portable accessibility metadata (`AccessibilitySpec`, `AccessibleRole`, `AccessibilityState`) — shared model only; native bridges land per backend (CAP-001)
//! - focus and tab-order model (`Ui::focus`, `Ui::focus_next`, `Ui::set_focusable`; CAP-002 — native mapping lands in B-224)
//! - theme tokens and light/dark modes (`Theme`, `Ui::set_theme`, `Ui::set_theme_override`; CAP-004), including native application and per-lane evidence (B-230)
//! - system light/dark detection with change events (`Ui::theme_capabilities`, `Ui::system_theme_mode`, `UiEvent::ThemeChanged`; CAP-004c)
//! - application bootstrap (`app::run`, `app::App`) that selects the compile-time backend,
//!   falls back to Mock when no backend feature is enabled, and owns the event loop (DX-002)
//! - a developer-experience prelude (`native_gui_rs::prelude`) with typed event routes
//!   (`Routes`) and retained widget bindings (`Bindings`) for app code (DX-004/DX-005/DX-008)
//!
//! # Quick start (mock backend)
//!
//! ```rust
//! use native_gui_rs::backend::mock::MockBackend;
//! use native_gui_rs::{ContainerDirection, Ui, WidgetKind};
//!
//! # fn main() -> native_gui_rs::GuiResult<()> {
//! let backend = MockBackend::default();
//! let mut ui = Ui::new(backend);
//!
//! let window = ui.create(WidgetKind::Window, Some("Demo"))?;
//! let container = ui.create(WidgetKind::Container, None)?;
//! let label = ui.create(WidgetKind::Label, Some("Hello"))?;
//!
//! ui.set_container_direction(container, ContainerDirection::Vertical)?;
//! ui.attach(window, container)?;
//! ui.attach(container, label)?;
//! ui.show(window)?;
//! # Ok(())
//! # }
//! ```
//!
//! For full platform examples, see the `examples/` directory and `docs/tutorial.md`.

pub mod access;
pub mod advanced;
pub mod app;
pub mod artprov;
pub mod async_ui;
pub mod backend;
pub mod bindings;
pub mod declarative;
pub mod design;
pub mod displays;
pub mod error;
pub mod events;
pub mod focus;
pub mod i18n;
pub mod menus;
pub mod pickers;
pub mod prelude;
pub mod properties;
pub mod routes;
pub mod rows;
pub mod state;
pub mod theme;
pub mod toolbar;
pub mod ui;
pub mod widgets;

pub use access::{AccessibilitySpec, AccessibilityState, AccessibleAction, AccessibleRole};
pub use advanced::{
    AdvancedFamily, AdvancedHostCapabilities, DecisionCounters, DecisionOutcome, DecisionToken,
    EngineInfo, OperationId,
};
#[cfg(feature = "property-grid")]
pub use advanced::{BatchReport, BatchScope, PropertyGridBackend, PropertyGridCapabilities};
pub use app::{App, AppFlow};
pub use artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
pub use async_ui::{
    TaskCommand, TaskDrainReport, TaskEvent, TaskId, TaskSendError, TaskToken, UiProxy,
    DEFAULT_TASK_QUEUE_CAPACITY,
};
pub use bindings::Bindings;
pub use displays::{DisplayCapabilities, DisplayInfo, DisplayRect};
pub use error::{GuiError, GuiResult};
pub use events::UiEvent;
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
pub use rows::{DiffError, KeyedRowCapabilities, RowDelta, RowKey, RowSet};
pub use taffy;
pub use theme::{
    Theme, ThemeCapabilities, ThemeColors, ThemeMode, ThemeOverride, ThemeSpacing, ThemeTypography,
};
pub use toolbar::{
    ToolDisplay, ToolId, ToolInteraction, ToolSpec, ToolUpdate, ToolbarError, ToolbarItem,
    ToolbarOrientation,
};
pub use ui::{Backend, LoopFlow, Ui, VulkanCanvasHandle};
pub use widgets::{
    abstractable_widget_types, AlertLevel, CanvasPrimitive, CanvasRect, CanvasScene, CanvasSurface,
    Color, ContainerDirection, FileChooserMode, ImageFit, TreeItem, WidgetId, WidgetKind,
    WidgetProperty, WidgetSpec,
};
