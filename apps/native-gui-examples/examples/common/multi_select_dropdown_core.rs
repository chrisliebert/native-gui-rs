//! Composite `MultiSelectDropdown` implementation.
//!
//! Provides a composite drop-down control using portable native widgets:
//! a summary trigger button, an expandable container with checkboxes,
//! and live selection tracking.

use native_gui::{ContainerDirection, GuiError, Ui, UiEvent, WidgetId, WidgetKind};

pub struct MultiSelectDropdown {
    #[allow(dead_code)]
    pub wrapper: WidgetId,
    pub button: WidgetId,
    pub popup: WidgetId,
    pub items: Vec<(WidgetId, String)>,
    pub is_open: bool,
}

impl MultiSelectDropdown {
    pub fn new<B: native_gui::Backend>(
        ui: &mut Ui<B>,
        parent: WidgetId,
        options: &[&str],
    ) -> Result<Self, GuiError> {
        let wrapper = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(wrapper, ContainerDirection::Vertical)?;
        ui.attach(parent, wrapper)?;

        let button = ui.create(
            WidgetKind::Button,
            Some("Select options... (0 selected)  ▼"),
        )?;
        ui.attach(wrapper, button)?;

        let popup = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(popup, ContainerDirection::Vertical)?;
        ui.set_container_padding(popup, 6)?;
        ui.set_container_gap(popup, 4)?;
        ui.attach(wrapper, popup)?;

        let mut items = Vec::new();
        for opt in options {
            let cb = ui.create(WidgetKind::Checkbox, Some(opt))?;
            ui.attach(popup, cb)?;
            items.push((cb, opt.to_string()));
        }

        let is_open = std::env::var("NATIVE_GUI_DROPDOWN_OPEN")
            .map(|v| v == "1")
            .unwrap_or(false);

        if !is_open {
            ui.hide(popup)?;
        }

        Ok(Self {
            wrapper,
            button,
            popup,
            items,
            is_open,
        })
    }

    /// Handles events for the composite multi-select dropdown.
    ///
    /// - `Clicked` on the button toggles the dropdown open/closed state, updates the arrow
    ///   (`▲` when open, `▼` when closed), and shows or hides the popup container.
    /// - `Toggled` on a checkbox syncs the checked state, updates the button summary text,
    ///   and returns `Some(selected)` with the newly selected option labels.
    pub fn handle_event<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Result<Option<Vec<String>>, GuiError> {
        match event {
            UiEvent::Clicked { widget_id } if *widget_id == self.button => {
                self.is_open = !self.is_open;
                let arrow = if self.is_open { "▲" } else { "▼" };
                let selected = self.selected_items(ui);
                let label = format!("Select options... ({} selected)  {}", selected.len(), arrow);
                ui.set_text(self.button, &label)?;
                if self.is_open {
                    ui.show(self.popup)?;
                } else {
                    ui.hide(self.popup)?;
                }
                Ok(None)
            }
            UiEvent::Toggled {
                widget_id,
                checked,
            } => {
                if self.items.iter().any(|(id, _)| id == widget_id) {
                    ui.set_checked(*widget_id, *checked)?;
                    let selected = self.selected_items(ui);
                    let arrow = if self.is_open { "▲" } else { "▼" };
                    let label = format!("Select options... ({} selected)  {}", selected.len(), arrow);
                    ui.set_text(self.button, &label)?;
                    return Ok(Some(selected));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Returns the labels of all currently checked options.
    pub fn selected_items<B: native_gui::Backend>(&self, ui: &Ui<B>) -> Vec<String> {
        let mut selected = Vec::new();
        for (id, text) in &self.items {
            if let Some(spec) = ui.widget(*id) {
                if spec.checked.unwrap_or(false) {
                    selected.push(text.clone());
                }
            }
        }
        selected
    }
}
