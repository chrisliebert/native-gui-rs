//! Headless twin of `gui_multi_select_dropdown.rs`.

use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, Ui, UiEvent, WidgetId, WidgetKind};

pub struct MultiSelectDropdown {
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
    ) -> Result<Self, native_gui::GuiError> {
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

        Ok(Self {
            button,
            popup,
            items,
            is_open: true,
        })
    }

    pub fn handle_event<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Result<Option<Vec<String>>, native_gui::GuiError> {
        match event {
            UiEvent::Clicked { widget_id } if *widget_id == self.button => {
                self.is_open = !self.is_open;
                if self.is_open {
                    ui.show(self.popup)?;
                } else {
                    ui.hide(self.popup)?;
                }
                Ok(None)
            }
            UiEvent::Toggled {
                widget_id,
                checked: _,
            } => {
                if self.items.iter().any(|(id, _)| id == widget_id) {
                    let selected = self.selected_items(ui);
                    let label = format!("Select options... ({} selected)  ▼", selected.len());
                    ui.set_text(self.button, &label)?;
                    return Ok(Some(selected));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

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

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.attach(window, container).expect("attach container");

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let mut multi_select =
        MultiSelectDropdown::new(&mut ui, container, options).expect("multi select dropdown");

    assert_eq!(multi_select.items.len(), 6);
    assert_eq!(multi_select.selected_items(&ui).len(), 0);

    // Simulate checking Rust and Go
    let rust_id = multi_select.items[0].0;
    let go_id = multi_select.items[3].0;
    ui.set_checked(rust_id, true).expect("check rust");
    ui.set_checked(go_id, true).expect("check go");

    let selected = multi_select.selected_items(&ui);
    assert_eq!(selected, vec!["Rust".to_string(), "Go".to_string()]);

    let event = UiEvent::Toggled {
        widget_id: rust_id,
        checked: true,
    };
    let res = multi_select
        .handle_event(&mut ui, &event)
        .expect("handle event");
    assert_eq!(res, Some(vec!["Rust".to_string(), "Go".to_string()]));

    ui.show(window).expect("show window");
    println!(
        "Mock MultiSelectDropdown OK: created {} widgets, {} selected",
        ui.widget_count(),
        selected.len()
    );
}
