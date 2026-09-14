use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::error::{GuiError, GuiResult};
use crate::{
    AlertLevel, Backend, Color, ContainerDirection, FileChooserMode, ImageFit, MenuId, MenuItemId,
    UiEvent, VulkanCanvasHandle, WidgetId, WidgetKind, WidgetSpec,
};

#[derive(Debug, Default)]
pub struct MockBackend {
    pub created: HashMap<WidgetId, WidgetSpec>,
    pub shown: Vec<WidgetId>,
    /// Widget that currently holds keyboard focus (CAP-002).
    pub focused: Option<WidgetId>,
    /// Active theme recorded by `set_theme` (CAP-004).
    pub theme: Option<crate::Theme>,
    /// Per-widget theme overrides recorded by `set_theme_override`.
    pub theme_overrides: HashMap<WidgetId, Vec<crate::ThemeOverride>>,
    /// System light/dark preference injected by `inject_system_theme_mode`
    /// (CAP-004c); `None` models "unknown / no detection".
    pub system_theme: Option<crate::ThemeMode>,
    /// Detection capability flags reported by `theme_capabilities`.
    pub theme_capabilities: crate::ThemeCapabilities,
    /// Display fixture reported by `displays` (CAP-005); empty until a
    /// fixture calls `set_displays`.
    pub displays: Vec<crate::DisplayInfo>,
    /// Display capability flags reported by `display_capabilities`.
    pub display_capabilities: crate::DisplayCapabilities,
    pub events: VecDeque<UiEvent>,
    pub menus: HashMap<MenuId, Vec<MenuItemId>>,
    pub menu_shortcuts: HashMap<MenuItemId, String>,
    pub clipboard: Option<String>,
    pub context_menus: HashMap<WidgetId, MenuId>,
    /// Requests recorded by `show_confirm_dialog`: `(token, title, message)`.
    pub confirm_requests: Vec<(u64, String, String)>,
    /// Per-window close-request interception flags (PA-101f); a guarded
    /// window reports `CloseRequested` instead of `WindowClosed`.
    pub close_guards: HashMap<WidgetId, bool>,
    /// Menu-item enable state recorded by `set_menu_item_enabled` (B-306).
    pub menu_item_enabled: HashMap<MenuItemId, bool>,
    pub last_canvas_scene: Option<crate::CanvasScene>,
    /// Last surface recorded by `set_canvas_surface` (PA-101a).
    pub last_canvas_surface: Option<crate::CanvasSurface>,
    /// Per-row height overrides recorded by `set_data_grid_row_height`
    /// (GALLERY-012, B-362); absent rows keep the backend default.
    pub data_grid_row_heights: HashMap<(WidgetId, usize), i32>,
    /// Per-column width overrides recorded by `set_data_grid_col_width`.
    pub data_grid_col_widths: HashMap<(WidgetId, usize), i32>,
    /// Advanced family hosts recorded by `host_advanced_control` (ADV-002b).
    #[cfg(feature = "property-grid")]
    pub advanced_hosts: std::collections::HashSet<WidgetId>,
    /// Diagnostic engine record injected by tests (`None` = engine-free Mock).
    #[cfg(feature = "property-grid")]
    pub advanced_engine: Option<crate::advanced::EngineInfo>,
    /// Bound PropertyGrid models per host.
    #[cfg(feature = "property-grid")]
    pub property_grid_models: HashMap<WidgetId, crate::PropertyModel>,
    /// Node ids applied through `set_property_value`, in call order.
    #[cfg(feature = "property-grid")]
    pub property_grid_applied: Vec<(WidgetId, crate::PropertyId)>,
    /// Coalesced refresh counts per host.
    #[cfg(feature = "property-grid")]
    pub property_grid_refreshes: HashMap<WidgetId, usize>,
    /// Set by `UiProxy` posts; `wait_event`/`poll_event` report the internal
    /// `UiEvent::TasksPending` once per set so `Ui` can drain the queue.
    wake_flag: Arc<AtomicBool>,
    /// Parking signal: `UiProxy` posts and `push_event` notify it so a
    /// blocked `wait_event` returns promptly instead of waiting for the
    /// 5 ms poll timeout.
    wake_signal: Arc<(Mutex<()>, Condvar)>,
}

impl MockBackend {
    pub fn push_event(&mut self, event: UiEvent) {
        self.events.push_back(event);
        // Wake a parked `wait_event` so fake events do not wait a full poll
        // interval.
        let (_, cvar) = &*self.wake_signal;
        cvar.notify_all();
    }

    pub fn last_canvas_scene(&self) -> Option<&crate::CanvasScene> {
        self.last_canvas_scene.as_ref()
    }

    /// Surface most recently recorded by `set_canvas_surface`.
    pub fn last_canvas_surface(&self) -> Option<&crate::CanvasSurface> {
        self.last_canvas_surface.as_ref()
    }

    /// Injects the reported OS light/dark preference (CAP-004c).
    ///
    /// The Mock never reads the operating system. Fixtures call this to model
    /// a system transition: the mode becomes readable through
    /// `system_theme_mode`, the detection capability flags switch to
    /// [`crate::ThemeCapabilities::all`], and the matching
    /// [`UiEvent::ThemeChanged`] is queued for the event loop.
    pub fn inject_system_theme_mode(&mut self, mode: crate::ThemeMode) {
        self.system_theme = Some(mode);
        self.theme_capabilities = crate::ThemeCapabilities::all();
        self.push_event(UiEvent::ThemeChanged { mode });
    }

    /// Installs the display fixture reported by `displays` (CAP-005).
    ///
    /// The Mock never reads the operating system. Fixtures call this with a
    /// deterministic multi-display set; the enumeration capability flag
    /// switches on so `display_capabilities` stays consistent with the data.
    pub fn set_displays(&mut self, displays: Vec<crate::DisplayInfo>) {
        self.displays = displays;
        self.display_capabilities.enumeration = true;
    }

    /// Sets the display capability flags directly (CAP-005).
    ///
    /// Lets fixtures model hostile lanes (data present but enumeration
    /// advertised as unsupported, or the reverse).
    pub fn set_display_capabilities(&mut self, capabilities: crate::DisplayCapabilities) {
        self.display_capabilities = capabilities;
    }

    /// Injects a DPI/monitor transition (CAP-005).
    ///
    /// Models the platform event behind a display change: the event support
    /// flag switches on and the matching [`UiEvent::DisplayChanged`] is
    /// queued for the event loop with `display` as the fresh payload.
    pub fn inject_display_change(&mut self, display: crate::DisplayInfo) {
        self.display_capabilities.dpi_change_events = true;
        self.push_event(UiEvent::DisplayChanged { display });
    }

    /// Injects an OS close request for a window (PA-101f).
    ///
    /// Models the platform message behind the X button/Alt+F4; guarded
    /// windows answer with `UiEvent::CloseRequested` through the event loop.
    pub fn inject_close_request(&mut self, widget_id: WidgetId) {
        self.push_event(UiEvent::CloseRequested { widget_id });
    }
}

impl Backend for MockBackend {
    #[cfg(feature = "property-grid")]
    fn host_advanced_control(
        &mut self,
        host: WidgetId,
        family: crate::advanced::AdvancedFamily,
    ) -> GuiResult<crate::advanced::AdvancedHostCapabilities> {
        if !self.created.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        match family {
            crate::advanced::AdvancedFamily::PropertyGrid => {
                self.advanced_hosts.insert(host);
                Ok(crate::advanced::AdvancedHostCapabilities {
                    supported: true,
                    portable: true,
                    engine: self.advanced_engine.clone(),
                    decisions: crate::advanced::DecisionCounters::new(),
                })
            }
            other => Err(GuiError::UnsupportedCapability(format!(
                "advanced_control_{}",
                other.as_str()
            ))),
        }
    }

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        self.created.insert(spec.id, spec.clone());
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        self.menus.entry(menu_id).or_default();
        Ok(())
    }

    fn add_submenu(&mut self, parent_id: MenuId, submenu_id: MenuId, _text: &str) -> GuiResult<()> {
        self.menus.entry(submenu_id).or_default();
        if let Some(items) = self.menus.get_mut(&parent_id) {
            items.push(MenuItemId(submenu_id.0));
        }
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        _text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(items) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        items.push(item_id);
        if let Some(value) = shortcut {
            self.menu_shortcuts.insert(item_id, value.to_owned());
        }
        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.created.contains_key(&window_id) {
            return Err(GuiError::WidgetNotFound(window_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        self.context_menus.insert(widget_id, menu_id);
        Ok(())
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        // Headless backend: record the request; tests push the matching
        // `UiEvent::DialogResponse` to simulate the user's answer.
        self.confirm_requests
            .push((token, title.to_owned(), message.to_owned()));
        Ok(())
    }

    fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.close_guards.insert(widget_id, guarded);
        Ok(())
    }

    fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.menu_item_enabled.insert(item_id, enabled);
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
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.checked = Some(_checked);
        Ok(())
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            spec.kind,
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar
        ) {
            return Err(GuiError::UnsupportedWidget("set_value"));
        }

        spec.value = Some(value);
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(spec.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_range"));
        }

        spec.range = Some((min, max));
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(spec.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_step"));
        }

        spec.step = Some(step);
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            spec.kind,
            WidgetKind::Tabs | WidgetKind::ComboBox | WidgetKind::DataList
        ) {
            return Err(GuiError::UnsupportedWidget("set_selected_index"));
        }

        spec.selected_index = Some(index);
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            spec.kind,
            WidgetKind::ListView | WidgetKind::DataList | WidgetKind::TreeView
        ) {
            return Err(GuiError::UnsupportedWidget("set_selected_indices"));
        }

        spec.selected_indices = indices.to_vec();
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            spec.kind,
            WidgetKind::ListView
                | WidgetKind::DataList
                | WidgetKind::DataGrid
                | WidgetKind::TreeView
        ) {
            return Err(GuiError::UnsupportedWidget("set_row_drag"));
        }

        spec.row_drag_source = source;
        spec.row_drop_target = target;
        Ok(())
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.file_drop_target = enabled;
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.size = Some((width, height));
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(spec.kind, WidgetKind::DataList | WidgetKind::ListView) {
            return Err(GuiError::UnsupportedWidget("set_data_list_items"));
        }

        spec.data_list_items = items.to_vec();
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Tabs {
            return Err(GuiError::UnsupportedWidget("set_tab_items"));
        }

        spec.tab_items = items.to_vec();
        Ok(())
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_rows"));
        }

        spec.data_grid_rows = rows.to_vec();
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        _model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if self.created[&widget_id].kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_model"));
        }
        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        match self.created.get(&widget_id) {
            Some(spec) if spec.kind == WidgetKind::DataGrid => {}
            Some(_) => {
                return Err(GuiError::UnsupportedWidget("set_data_grid_row_height"));
            }
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        }
        if height > 0 {
            self.data_grid_row_heights.insert((widget_id, row), height);
        } else {
            self.data_grid_row_heights.remove(&(widget_id, row));
        }
        Ok(())
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        match self.created.get(&widget_id) {
            Some(spec) if spec.kind == WidgetKind::DataGrid => {}
            Some(_) => {
                return Err(GuiError::UnsupportedWidget("set_data_grid_col_width"));
            }
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        }
        if width > 0 {
            self.data_grid_col_widths.insert((widget_id, col), width);
        } else {
            self.data_grid_col_widths.remove(&(widget_id, col));
        }
        Ok(())
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        _rows: usize,
        _cols: usize,
    ) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[crate::TreeItem]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::TreeView {
            return Err(GuiError::UnsupportedWidget("set_tree_items"));
        }

        spec.tree_items = items.to_vec();
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.position = Some((x, y));
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.background_color = Some(color);
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::AlertDialog {
            return Err(GuiError::UnsupportedWidget("set_alert_level"));
        }

        spec.alert_level = Some(level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Image {
            return Err(GuiError::UnsupportedWidget("set_image_source"));
        }

        spec.image_source = Some(source.to_owned());
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Image {
            return Err(GuiError::UnsupportedWidget("set_image_fit"));
        }

        spec.image_fit = fit;
        Ok(())
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::FileChooserDialog {
            return Err(GuiError::UnsupportedWidget("set_file_chooser_mode"));
        }

        spec.file_chooser_mode = mode;
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::DatePicker {
            return Err(GuiError::UnsupportedWidget("set_date_value"));
        }

        spec.date_value = Some(iso_date.to_owned());
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::LinkLabel {
            return Err(GuiError::UnsupportedWidget("set_link_url"));
        }

        spec.link_url = Some(url.to_owned());
        Ok(())
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            spec.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        ) {
            return Err(GuiError::UnsupportedWidget("set_container_direction"));
        }

        spec.container_direction = Some(direction);
        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(
            spec.kind,
            WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
        ) {
            return Err(GuiError::UnsupportedWidget("set_container_scroll"));
        }

        spec.container_scroll_vertical = vertical;
        spec.container_scroll_horizontal = horizontal;
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
        }
        Ok(())
    }

    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &crate::CanvasScene,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget("set_canvas_scene"));
        }
        spec.canvas_scene = Some(scene.clone());
        self.last_canvas_scene = Some(scene.clone());
        Ok(())
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &crate::CanvasSurface,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget("set_canvas_surface"));
        }
        spec.canvas_surface = Some(surface.clone());
        self.last_canvas_surface = Some(surface.clone());
        Ok(())
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("get_vulkan_canvas_handle"));
        }

        Ok(VulkanCanvasHandle::Mock {
            token: widget_id.0 as usize,
        })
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

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.shown.retain(|&id| id != widget_id);
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.created
            .remove(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        self.shown.retain(|&id| id != widget_id);
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.enabled = Some(enabled);
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.events.push_back(UiEvent::Clicked { widget_id });
        Ok(())
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        Ok(std::env::temp_dir())
    }

    fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()> {
        self.clipboard = Some(text.to_owned());
        Ok(())
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        Ok(self.clipboard.clone())
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.tooltip = Some(text.to_owned());
        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.accessibility.name = Some(name.to_owned());
        Ok(())
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.accessibility.description = Some(description.to_owned());
        Ok(())
    }

    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let previous = self.focused.replace(widget_id);
        if let Some(previous) = previous {
            if previous != widget_id {
                self.push_event(UiEvent::FocusChanged {
                    widget_id: previous,
                    focused: false,
                });
            }
        }
        self.push_event(UiEvent::FocusChanged {
            widget_id,
            focused: true,
        });
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.focusable = Some(focusable);
        Ok(())
    }

    fn set_theme(&mut self, theme: &crate::Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: crate::ThemeOverride,
    ) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.theme_overrides.remove(&widget_id);
        Ok(())
    }

    fn theme_capabilities(&self) -> crate::ThemeCapabilities {
        self.theme_capabilities
    }

    fn system_theme_mode(&self) -> Option<crate::ThemeMode> {
        self.system_theme
    }

    fn display_capabilities(&self) -> crate::DisplayCapabilities {
        self.display_capabilities
    }

    fn displays(&self) -> GuiResult<Vec<crate::DisplayInfo>> {
        // Honest default: with no fixture and no advertised enumeration the
        // Mock answers like a lane without display metrics; as soon as a
        // fixture installs data (or advertises the capability) the recorded
        // set is returned verbatim, even for hostile combinations.
        if self.displays.is_empty() && !self.display_capabilities.enumeration {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        Ok(self.displays.clone())
    }

    fn wake_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        let flag = Arc::clone(&self.wake_flag);
        let signal = Arc::clone(&self.wake_signal);
        Some(Arc::new(move || {
            flag.store(true, Ordering::SeqCst);
            let (_, cvar) = &*signal;
            cvar.notify_all();
        }))
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        if self.wake_flag.swap(false, Ordering::SeqCst) {
            return Ok(Some(UiEvent::TasksPending));
        }
        Ok(self.events.pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            if self.wake_flag.swap(false, Ordering::SeqCst) {
                return Ok(UiEvent::TasksPending);
            }
            if let Some(event) = self.events.pop_front() {
                return Ok(event);
            }
            // Park briefly instead of busy-sleeping: `UiProxy` posts and
            // `push_event` both notify this condvar, and the timeout keeps
            // direct-backend tests prompt without a notification.
            let (lock, cvar) = &*self.wake_signal;
            let guard = lock.lock().unwrap_or_else(|poison| poison.into_inner());
            let _ = cvar.wait_timeout(guard, std::time::Duration::from_millis(5));
        }
    }
}

#[cfg(feature = "property-grid")]
impl crate::advanced::PropertyGridBackend for MockBackend {
    fn property_grid_capabilities(&self) -> crate::advanced::PropertyGridCapabilities {
        crate::advanced::PropertyGridCapabilities {
            supported: true,
            portable: true,
            engine: self.advanced_engine.clone(),
            native_editors: false,
            virtualization: false,
        }
    }

    fn bind_property_model(
        &mut self,
        host: WidgetId,
        model: &crate::properties::PropertyModel,
    ) -> GuiResult<()> {
        self.property_grid_models.insert(host, model.clone());
        Ok(())
    }

    fn set_property_value(
        &mut self,
        host: WidgetId,
        id: crate::properties::PropertyId,
        value: &crate::properties::PropertyValue,
    ) -> GuiResult<()> {
        let Some(model) = self.property_grid_models.get_mut(&host) else {
            return Err(GuiError::UnsupportedCapability(
                "property_grid_unbound".to_owned(),
            ));
        };
        model
            .set_value(id, value.clone())
            .map_err(|error| GuiError::Backend(format!("property model: {error}")))?;
        self.property_grid_applied.push((host, id));
        Ok(())
    }

    fn refresh_property_grid(&mut self, host: WidgetId) -> GuiResult<()> {
        *self.property_grid_refreshes.entry(host).or_insert(0) += 1;
        Ok(())
    }
}
