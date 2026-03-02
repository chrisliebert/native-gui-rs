use std::collections::HashMap;

use crate::error::{GuiError, GuiResult};
use crate::events::UiEvent;
use crate::widgets::{WidgetId, WidgetKind, WidgetSpec};

pub trait Backend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()>;
    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()>;
    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()>;
    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()>;
    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;
}

pub struct Ui<B: Backend> {
    backend: B,
    widgets: HashMap<WidgetId, WidgetSpec>,
    next_id: u64,
}

impl<B: Backend> Ui<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            widgets: HashMap::new(),
            next_id: 1,
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    pub fn into_backend(self) -> B {
        self.backend
    }

    pub fn create(&mut self, kind: WidgetKind, text: Option<&str>) -> GuiResult<WidgetId> {
        let id = WidgetId(self.next_id);
        self.next_id += 1;

        let mut spec = WidgetSpec::new(id, kind);
        if let Some(value) = text {
            spec.text = Some(value.to_owned());
        }

        self.backend.create_widget(&spec)?;
        self.widgets.insert(id, spec);
        Ok(id)
    }

    pub fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.text = Some(text.to_owned());
        self.backend.set_text(widget_id, text)
    }

    pub fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.set_checked(widget_id, checked)
    }

    pub fn attach(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&parent) {
            return Err(GuiError::WidgetNotFound(parent.0));
        }

        let Some(child_spec) = self.widgets.get_mut(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };

        child_spec.parent = Some(parent);
        self.backend.add_child(parent, child)
    }

    pub fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.show(widget_id)
    }

    pub fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.backend.poll_event()
    }

    pub fn dispatch_events<F>(&mut self, mut handler: F) -> GuiResult<usize>
    where
        F: FnMut(UiEvent),
    {
        let mut dispatched = 0;
        while let Some(event) = self.backend.poll_event()? {
            handler(event);
            dispatched += 1;
        }
        Ok(dispatched)
    }

    pub fn widget(&self, widget_id: WidgetId) -> Option<&WidgetSpec> {
        self.widgets.get(&widget_id)
    }

    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }
}

#[cfg(test)]
mod tests {
    use crate::backend::mock::MockBackend;
    use crate::events::UiEvent;

    use super::*;

    #[test]
    fn create_attach_show_happy_path() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Main"))
            .expect("window should be created");
        let button = ui.create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        ui.attach(window, button)
            .expect("attach should succeed");
        ui.show(window).expect("window should show");

        assert_eq!(ui.widget_count(), 2);
        assert_eq!(ui.widget(button).and_then(|s| s.parent), Some(window));
        assert_eq!(ui.backend().shown, vec![window]);
    }

    #[test]
    fn set_text_for_unknown_widget_fails() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let err = ui
            .set_text(WidgetId(999), "Nope")
            .expect_err("unknown widget should return error");

        assert_eq!(err, GuiError::WidgetNotFound(999));
    }

    #[test]
    fn dispatch_events_processes_backend_queue() {
        let mut backend = MockBackend::default();
        backend.push_event(UiEvent::Clicked {
            widget_id: WidgetId(1),
        });
        backend.push_event(UiEvent::WindowClosed {
            widget_id: WidgetId(1),
        });

        let mut ui = Ui::new(backend);
        let mut seen = Vec::new();

        let count = ui
            .dispatch_events(|event| seen.push(event))
            .expect("dispatch should succeed");

        assert_eq!(count, 2);
        assert_eq!(
            seen,
            vec![
                UiEvent::Clicked {
                    widget_id: WidgetId(1),
                },
                UiEvent::WindowClosed {
                    widget_id: WidgetId(1),
                },
            ]
        );
    }
}
