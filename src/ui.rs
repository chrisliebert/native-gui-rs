use std::collections::HashMap;

use crate::error::{GuiError, GuiResult};
use crate::events::UiEvent;
use crate::menus::{MenuId, MenuItemId};
use crate::widgets::{Color, ContainerDirection, WidgetId, WidgetKind, WidgetSpec};

/// Backend contract implemented by platform-specific renderers.
pub trait Backend {
    /// Creates a native widget from a shared specification.
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()>;
    /// Creates a native menu container.
    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()>;
    /// Creates a native menu item under an existing menu.
    fn create_menu_item(&mut self, menu_id: MenuId, item_id: MenuItemId, text: &str) -> GuiResult<()>;
    /// Attaches a menu to a window.
    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()>;
    /// Sets text/value-like content for a widget.
    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()>;
    /// Sets checked state for check-capable widgets.
    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()>;
    /// Sets preferred dimensions for widgets.
    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()>;
    /// Sets preferred position for widgets.
    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()>;
    /// Sets background color for a widget.
    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()>;
    /// Sets stacking direction for container widgets.
    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()>;
    /// Adds a child widget to a parent widget.
    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()>;
    /// Makes a widget visible.
    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    /// Polls the next pending UI event.
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;
}

/// Cross-platform UI manager over a concrete backend implementation.
pub struct Ui<B: Backend> {
    backend: B,
    widgets: HashMap<WidgetId, WidgetSpec>,
    menus: HashMap<MenuId, Vec<MenuItemId>>,
    menu_item_to_menu: HashMap<MenuItemId, MenuId>,
    next_id: u64,
    next_menu_id: u64,
    next_menu_item_id: u64,
    on_window_close: HashMap<WidgetId, Vec<Box<dyn FnMut()>>>,
    on_window_resize: HashMap<WidgetId, Vec<Box<dyn FnMut(i32, i32)>>>,
    on_menu_item_selected: HashMap<MenuItemId, Vec<Box<dyn FnMut()>>>,
}

impl<B: Backend> Ui<B> {
    /// Creates a new UI manager using the given backend.
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            widgets: HashMap::new(),
            menus: HashMap::new(),
            menu_item_to_menu: HashMap::new(),
            next_id: 1,
            next_menu_id: 1,
            next_menu_item_id: 1,
            on_window_close: HashMap::new(),
            on_window_resize: HashMap::new(),
            on_menu_item_selected: HashMap::new(),
        }
    }

    /// Returns an immutable reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Consumes `Ui` and returns the owned backend.
    pub fn into_backend(self) -> B {
        self.backend
    }

    /// Creates a widget and returns its identifier.
    ///
    /// `text` is optional and interpreted by each widget/backend.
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

    /// Creates a new menu and returns its identifier.
    pub fn create_menu(&mut self) -> GuiResult<MenuId> {
        let menu_id = MenuId(self.next_menu_id);
        self.next_menu_id += 1;

        self.backend.create_menu(menu_id)?;
        self.menus.insert(menu_id, Vec::new());
        Ok(menu_id)
    }

    /// Adds an item to an existing menu.
    pub fn add_menu_item(&mut self, menu_id: MenuId, text: &str) -> GuiResult<MenuItemId> {
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }

        let item_id = MenuItemId(self.next_menu_item_id);
        self.next_menu_item_id += 1;

        self.backend.create_menu_item(menu_id, item_id, text)?;

        if let Some(items) = self.menus.get_mut(&menu_id) {
            items.push(item_id);
        }
        self.menu_item_to_menu.insert(item_id, menu_id);
        Ok(item_id)
    }

    /// Attaches a menu to a window widget.
    pub fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        self.ensure_window(window_id)?;
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        self.backend.attach_menu_to_window(window_id, menu_id)
    }

    /// Updates text content for a widget.
    pub fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.text = Some(text.to_owned());
        self.backend.set_text(widget_id, text)
    }

    /// Updates checked state for a widget that supports it.
    pub fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.set_checked(widget_id, checked)
    }

    /// Sets preferred dimensions for a widget.
    pub fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if width <= 0 || height <= 0 {
            return Err(GuiError::Backend("Widget size must be positive".to_owned()));
        }

        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        spec.size = Some((width, height));
        self.backend.set_size(widget_id, width, height)
    }

    /// Sets preferred position for a widget.
    pub fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        spec.position = Some((x, y));
        self.backend.set_position(widget_id, x, y)
    }

    /// Sets background color for a widget.
    pub fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        spec.background_color = Some(color);
        self.backend.set_background_color(widget_id, color)
    }

    /// Sets stacking direction for a container widget.
    pub fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Container {
            return Err(GuiError::UnsupportedWidget("set_container_direction"));
        }

        spec.container_direction = Some(direction);
        self.backend.set_container_direction(widget_id, direction)
    }

    /// Attaches `child` beneath `parent` in the UI tree.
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

    /// Shows a widget, typically a top-level window.
    pub fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.show(widget_id)
    }

    /// Polls one event from the backend.
    pub fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.backend.poll_event()
    }

    /// Drains queued events, running registered callbacks and invoking `handler`.
    ///
    /// Returns the number of dispatched events.
    pub fn dispatch_events<F>(&mut self, mut handler: F) -> GuiResult<usize>
    where
        F: FnMut(UiEvent),
    {
        let mut dispatched = 0;
        while let Some(event) = self.backend.poll_event()? {
            self.dispatch_registered_callbacks(&event);
            handler(event);
            dispatched += 1;
        }
        Ok(dispatched)
    }

    /// Registers a callback triggered when the given window closes.
    pub fn on_window_close<F>(&mut self, window_id: WidgetId, callback: F) -> GuiResult<()>
    where
        F: FnMut() + 'static,
    {
        self.ensure_window(window_id)?;
        self.on_window_close
            .entry(window_id)
            .or_default()
            .push(Box::new(callback));
        Ok(())
    }

    /// Registers a callback triggered when the given window is resized.
    pub fn on_window_resize<F>(&mut self, window_id: WidgetId, callback: F) -> GuiResult<()>
    where
        F: FnMut(i32, i32) + 'static,
    {
        self.ensure_window(window_id)?;
        self.on_window_resize
            .entry(window_id)
            .or_default()
            .push(Box::new(callback));
        Ok(())
    }

    /// Registers a callback triggered when a menu item is selected.
    pub fn on_menu_item_selected<F>(&mut self, item_id: MenuItemId, callback: F) -> GuiResult<()>
    where
        F: FnMut() + 'static,
    {
        if !self.menu_item_to_menu.contains_key(&item_id) {
            return Err(GuiError::Backend(format!("Menu item not found: {}", item_id.0)));
        }

        self.on_menu_item_selected
            .entry(item_id)
            .or_default()
            .push(Box::new(callback));
        Ok(())
    }

    fn ensure_window(&self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(spec) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("window_callback"));
        }
        Ok(())
    }

    fn dispatch_registered_callbacks(&mut self, event: &UiEvent) {
        match event {
            UiEvent::WindowClosed { widget_id } => {
                if let Some(callbacks) = self.on_window_close.get_mut(widget_id) {
                    for callback in callbacks.iter_mut() {
                        callback();
                    }
                }
            }
            UiEvent::WindowResized {
                widget_id,
                width,
                height,
            } => {
                if let Some(callbacks) = self.on_window_resize.get_mut(widget_id) {
                    for callback in callbacks.iter_mut() {
                        callback(*width, *height);
                    }
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if let Some(callbacks) = self.on_menu_item_selected.get_mut(item_id) {
                    for callback in callbacks.iter_mut() {
                        callback();
                    }
                }
            }
            _ => {}
        }
    }

    /// Returns a widget specification by identifier.
    pub fn widget(&self, widget_id: WidgetId) -> Option<&WidgetSpec> {
        self.widgets.get(&widget_id)
    }

    /// Returns the number of known widgets.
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

    #[test]
    fn register_window_callback_requires_window_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("not a window"))
            .expect("button should be created");

        let err = ui
            .on_window_close(button, || {})
            .expect_err("non-window should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("window_callback"));
    }

    #[test]
    fn menu_item_callback_requires_existing_item() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let err = ui
            .on_menu_item_selected(MenuItemId(999), || {})
            .expect_err("unknown menu item should be rejected");

        assert_eq!(err, GuiError::Backend("Menu item not found: 999".to_owned()));
    }

    #[test]
    fn set_container_direction_rejects_non_container() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("button"))
            .expect("button should be created");

        let err = ui
            .set_container_direction(button, ContainerDirection::Horizontal)
            .expect_err("non-container should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("set_container_direction"));
    }

    #[test]
    fn set_size_accepts_non_button_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        ui.set_size(label, 120, 40)
            .expect("set size should support non-button widgets");
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.size),
            Some((120, 40))
        );
    }

    #[test]
    fn set_size_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        ui.set_size(button, 140, 44)
            .expect("set size should succeed");

        assert_eq!(
            ui.widget(button).and_then(|spec| spec.size),
            Some((140, 44))
        );
        assert_eq!(
            ui.backend().created.get(&button).and_then(|spec| spec.size),
            Some((140, 44))
        );
    }

    #[test]
    fn set_size_rejects_non_positive_dimensions() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        let err = ui
            .set_size(button, 0, 44)
            .expect_err("non-positive size should be rejected");

        assert_eq!(err, GuiError::Backend("Widget size must be positive".to_owned()));
    }

    #[test]
    fn set_position_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Move"))
            .expect("button should be created");

        ui.set_position(button, 18, 26)
            .expect("set position should succeed");

        assert_eq!(
            ui.widget(button).and_then(|spec| spec.position),
            Some((18, 26))
        );
        assert_eq!(
            ui.backend().created.get(&button).and_then(|spec| spec.position),
            Some((18, 26))
        );
    }

    #[test]
    fn set_background_color_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        let color = Color::rgb(12, 34, 56);

        ui.set_background_color(label, color)
            .expect("set background color should succeed");

        assert_eq!(
            ui.widget(label).and_then(|spec| spec.background_color),
            Some(color)
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&label)
                .and_then(|spec| spec.background_color),
            Some(color)
        );
    }
}
