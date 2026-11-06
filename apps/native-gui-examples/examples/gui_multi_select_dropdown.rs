//! Composite `MultiSelectDropdown` example.
//!
//! Demonstrates a desktop composite multi-select drop-down component
//! built with native controls: a summary trigger button, an expandable popover
//! container of checkboxes, and live selection tracking.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{ContainerDirection, Ui, UiEvent, WidgetId, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
pub struct MultiSelectDropdown {
    pub button: WidgetId,
    pub popup: WidgetId,
    pub items: Vec<(WidgetId, String)>,
    pub is_open: bool,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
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

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsMultiSelectDropdown").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("vertical direction");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_container_gap(container, 12).expect("container gap");

    let title = ui
        .create(WidgetKind::Label, Some("Select Programming Languages:"))
        .expect("label should be created");
    ui.attach(container, title).expect("attach title");

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let multi_select =
        MultiSelectDropdown::new(&mut ui, container, options).expect("multi select dropdown");

    let status_label = ui
        .create(WidgetKind::Label, Some("Current selection: None"))
        .expect("status label");
    ui.attach(container, status_label).expect("attach status");

    ui.attach(window, container).expect("attach container");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 400, 320).expect("set window size");
    ui.show(window).expect("show window");

    // Pre-select Rust and Python
    if let Some(&(rust_cb, _)) = multi_select.items.first() {
        ui.set_checked(rust_cb, true).expect("check rust");
    }
    if multi_select.items.len() > 2 {
        let py_cb = multi_select.items[2].0;
        ui.set_checked(py_cb, true).expect("check python");
    }
    let initial = multi_select.selected_items(&ui);
    ui.set_text(
        status_label,
        &format!("Current selection: {}", initial.join(", ")),
    )
    .expect("set initial status");
    ui.set_text(
        multi_select.button,
        &format!("Select options... ({} selected)  ▼", initial.len()),
    )
    .expect("set initial button text");

    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend");
}
