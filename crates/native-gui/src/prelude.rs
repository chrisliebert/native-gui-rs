//! Convenience re-exports for application code (DX-008).
//!
//! `use native_gui::prelude::*;` pulls in the names a typical app refers
//! to in every file: the [`Ui`] manager and its [`Backend`] contract, the
//! widget vocabulary, [`UiEvent`]s, [`GuiResult`], the [`app`] bootstrap
//! (`App`, `AppFlow`, `run`), plus typed `Routes`, retained `Bindings`, and
//! the headless `MockBackend` when their features are selected.
//!
//! The prelude is deliberately small. Specialized models stay explicit
//! imports — for example [`Theme`](crate::Theme) and
//! [`ThemeMode`](crate::ThemeMode) for theming, [`AccessibleRole`](crate::AccessibleRole)
//! for accessibility metadata, [`ImageFit`](crate::ImageFit) for image
//! scaling, [`LabelAlignment`] and
//! [`LabelWrap`] for label presentation, and the `ui!` macro
//! for static widget trees.
//!
//! ```rust
//! use native_gui::prelude::*;
//!
//! # fn main() -> GuiResult<()> {
//! # #[cfg(feature = "mock")]
//! # {
//! let mut ui = Ui::new(MockBackend::default());
//! let window = ui.create(WidgetKind::Window, Some("Demo"))?;
//! let label = ui.create(WidgetKind::Label, Some("Hello"))?;
//! ui.attach(window, label)?;
//! ui.show(window)?;
//! # }
//! # Ok(())
//! # }
//! ```

pub use crate::app::{self, backend_name, has_native_backend, App, AppFlow};
#[cfg(feature = "mock")]
pub use crate::backend::mock::MockBackend;
#[cfg(feature = "bindings")]
pub use crate::bindings::Bindings;
#[cfg(feature = "async")]
pub use crate::async_ui::TaskHandle;
pub use crate::error::{GuiError, GuiResult};
pub use crate::events::UiEvent;
pub use crate::menus::{MenuId, MenuItemId};
#[cfg(feature = "routes")]
pub use crate::routes::Routes;
pub use crate::state::Signal;
pub use crate::ui::{Backend, LoopFlow, Ui};
pub use crate::widgets::{
    AlertLevel, Color, ContainerDirection, ContainerWrap, GpuDegradationPolicy, GpuSurfaceCapabilities,
    LabelAlignment, LabelWrap, WidgetId, WidgetKind,
};
