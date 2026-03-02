use std::collections::{HashMap, VecDeque};

use crate::error::{GuiError, GuiResult};
use crate::{Backend, UiEvent, WidgetId, WidgetSpec};

#[derive(Debug, Default)]
pub struct MockBackend {
    pub created: HashMap<WidgetId, WidgetSpec>,
    pub shown: Vec<WidgetId>,
    pub events: VecDeque<UiEvent>,
}

impl MockBackend {
    pub fn push_event(&mut self, event: UiEvent) {
        self.events.push_back(event);
    }
}

impl Backend for MockBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        self.created.insert(spec.id, spec.clone());
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.text = Some(text.to_owned());
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, _checked: bool) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(())
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&parent) {
            return Err(GuiError::WidgetNotFound(parent.0));
        }
        let Some(spec) = self.created.get_mut(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };
        spec.parent = Some(parent);
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.shown.push(widget_id);
        Ok(())
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        Ok(self.events.pop_front())
    }
}
