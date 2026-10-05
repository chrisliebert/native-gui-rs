//! Routes and binding support for improved DX (lifted from dx_api_prototype.rs per plan).
//! DX-004/DX-005: ergonomic app authoring with Routes for navigation and Bindings for sync.
//! Now public in core; used by E2E scenarios and builder.

use std::collections::HashMap;
use crate::{GuiResult, Ui, WidgetId};

/// Lifted Routes for declarative navigation (from prototype).
#[derive(Default)]
pub struct Routes {
    routes: HashMap<String, Box<dyn Fn(&mut Ui<crate::MockBackend>)>>,
}

impl Routes {
    pub fn new() -> Self { Self::default() }
    pub fn add(&mut self, path: &str, handler: impl Fn(&mut Ui<crate::MockBackend>) + 'static) {
        self.routes.insert(path.to_string(), Box::new(handler));
    }
    pub fn navigate(&self, path: &str, ui: &mut Ui<crate::MockBackend>) -> GuiResult<()> {
        if let Some(handler) = self.routes.get(path) {
            handler(ui);
        }
        Ok(())
    }
}

/// Bindings for model-view sync (step update pattern lifted).
pub struct Bindings<T> {
    model: T,
    render: Box<dyn Fn(&T, &mut Ui<crate::MockBackend>)>,
}

impl<T: Clone> Bindings<T> {
    pub fn new(model: T, render: impl Fn(&T, &mut Ui<crate::MockBackend>) + 'static) -> Self {
        Self { model, render: Box::new(render) }
    }
    pub fn update(&mut self, ui: &mut Ui<crate::MockBackend>, msg: impl FnOnce(&mut T)) -> GuiResult<()> {
        msg(&mut self.model); // step update
        (self.render)(&self.model, ui);
        Ok(())
    }
}

/// Public step helper for E2E and apps (new from DX lift).
pub fn step_update<T, F>(ui: &mut Ui<crate::MockBackend>, state: &mut T, update: F)
where
    F: FnOnce(&mut T),
    T: Clone,
{
    // Simple sync step used in expanded e2e_reference_suites.rs and new scenarios.
    update(state);
}

/// Re-export for nrg facade.
pub use crate::bindings::Bindings as CoreBindings; // if in bindings.rs too
