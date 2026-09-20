use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::error::{GuiError, GuiResult};
use crate::menus::MenuItemStates;
use crate::pickers::{ColorDialogData, FontDescriptor, FontDialogData, FontEffects};
use crate::rows::KeyedRowCapabilities;
use crate::toolbar::{self, ToolId, ToolInteraction, ToolbarItem, ToolbarOrientation};
use crate::{
    AlertLevel, Backend, Color, ContainerDirection, FileChooserMode, ImageFit, MenuId, MenuItemId,
    UiEvent, VulkanCanvasHandle, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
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
    /// Colour-dialog outcomes injected by `inject_color_dialog_result`
    /// (NPC-003); an absent entry means "cancelled" so activation stays
    /// deterministic without a fixture.
    pub color_dialog_results: HashMap<WidgetId, Option<crate::Rgba>>,
    /// Font-dialog outcomes injected by `inject_font_dialog_result`
    /// (NPC-005); an absent entry means "cancelled".
    pub font_dialog_results: HashMap<WidgetId, Option<(FontDescriptor, FontEffects)>>,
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
    /// Live menu-item labels (MENU-002, B-395): set at creation, replaced by
    /// `set_menu_item_text`, dropped with the item.
    pub menu_item_text: HashMap<MenuItemId, String>,
    /// Shared checked/radio state recorded by `set_menu_item_checked` and
    /// `declare_menu_radio_group` (CAP-027, B-278); `toggle_menu_item` reuses
    /// the same rule to simulate a user.
    pub(crate) menu_item_states: MenuItemStates,
    /// Row slot minted for each submenu by the shared model, so submenu rows
    /// live in the same ordered list as items without sharing their id space.
    pub menu_submenu_slots: HashMap<MenuId, MenuItemId>,
    pub last_canvas_scene: Option<crate::CanvasScene>,
    /// Last surface recorded by `set_canvas_surface` (PA-101a).
    pub last_canvas_surface: Option<crate::CanvasSurface>,
    /// Per-row height overrides recorded by `set_data_grid_row_height`
    /// (GALLERY-012, B-362); absent rows keep the backend default.
    pub data_grid_row_heights: HashMap<(WidgetId, usize), i32>,
    /// Per-column width overrides recorded by `set_data_grid_col_width`.
    pub data_grid_col_widths: HashMap<(WidgetId, usize), i32>,
    /// Count of row/selection writes applied through the keyed-row path
    /// (DX-009 evidence, B-523): incremented by the data setters and the
    /// selection setters so tests can prove a no-op `set_rows_keyed` wrote
    /// nothing.
    pub row_writes: usize,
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

    /// Simulates the user toggling a checkable menu item (CAP-027, B-278).
    ///
    /// The shared rule runs first — flipping the item and unchecking radio
    /// peers — and one [`UiEvent::MenuItemToggled`] is pushed per changed item
    /// (owner first, then peers in declaration order), mirroring
    /// [`MockBackend::click_tool`]'s one-event-per-changed-tool rule.
    pub fn toggle_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let menu_id = self
            .menus
            .iter()
            .find_map(|(menu_id, items)| items.contains(&item_id).then_some(*menu_id));
        let Some(menu_id) = menu_id else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let next = !self.menu_item_states.is_checked(item_id);
        let changed = self.menu_item_states.set_checked(item_id, next);
        for changed_id in changed {
            let owner = self
                .menus
                .iter()
                .find_map(|(menu, items)| items.contains(&changed_id).then_some(*menu))
                .unwrap_or(menu_id);
            self.push_event(UiEvent::MenuItemToggled {
                menu_id: owner,
                item_id: changed_id,
                checked: self.menu_item_states.is_checked(changed_id),
            });
        }
        Ok(())
    }

    /// Checked state recorded for a menu item, or `None` when the id is
    /// unknown (CAP-027, B-278).
    pub fn menu_item_checked(&self, item_id: MenuItemId) -> Option<bool> {
        self.menus
            .values()
            .any(|items| items.contains(&item_id))
            .then(|| self.menu_item_states.is_checked(item_id))
    }

    /// Whether the item was declared part of a radio group (CAP-027).
    pub fn menu_item_radio(&self, item_id: MenuItemId) -> bool {
        self.menu_item_states.is_radio(item_id)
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

    /// Injects the outcome of an activated colour dialog (NPC-003).
    ///
    /// The Mock never opens a native chooser. Fixtures call this to script
    /// exactly what the user did: `Some(color)` accepts that colour (the
    /// activation emits a `ColorChanged` preview first, then
    /// `ColorSelected { color: Some(..) }`), and `None` models cancel (one
    /// `ColorSelected { color: None }`, with the stored initial colour
    /// untouched). An activation with no injected result is a cancel.
    pub fn inject_color_dialog_result(&mut self, widget_id: WidgetId, result: Option<crate::Rgba>) {
        self.color_dialog_results.insert(widget_id, result);
    }

    /// Injects the outcome of an activated font dialog (NPC-005).
    ///
    /// Same scripted contract as [`Self::inject_color_dialog_result`]: with
    /// `Some((descriptor, effects))` the activation emits a `FontChanged`
    /// preview (the descriptor's size clamped to the configured range) and
    /// then `FontSelected { selection: Some(..) }`; `None` models cancel with
    /// a single `FontSelected { selection: None }` and the stored initial
    /// descriptor untouched. An activation with no injected result cancels.
    pub fn inject_font_dialog_result(
        &mut self,
        widget_id: WidgetId,
        result: Option<(FontDescriptor, FontEffects)>,
    ) {
        self.font_dialog_results.insert(widget_id, result);
    }

    /// Simulates a user click on a toolbar tool (NPC-007).
    ///
    /// Applies the shared [`crate::toolbar::click_tool`] rules to the stored
    /// rows and queues the resulting event: a plain tool reports
    /// `ToolActivated`, a dropdown tool `ToolDropdown`, a checkable tool one
    /// `ToolToggled` per changed tool (radio exclusivity can uncheck one
    /// peer), and a disabled or hidden tool consumes the click silently —
    /// exactly like the native controls.
    pub fn click_tool(&mut self, widget_id: WidgetId, tool_id: ToolId) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        let interaction = toolbar::click_tool(&mut spec.toolbar_items, tool_id)
            .map_err(|error| GuiError::Backend(error.to_string()))?;

        match interaction {
            ToolInteraction::Activated(tool_id) => {
                self.push_event(UiEvent::ToolActivated { widget_id, tool_id });
            }
            ToolInteraction::Dropdown(tool_id) => {
                self.push_event(UiEvent::ToolDropdown { widget_id, tool_id });
            }
            ToolInteraction::Toggled(changes) => {
                for (tool_id, checked) in changes {
                    self.push_event(UiEvent::ToolToggled {
                        widget_id,
                        tool_id,
                        checked,
                    });
                }
            }
            ToolInteraction::Ignored(_) => {}
        }
        Ok(())
    }

    /// Simulates the pointer entering (`Some`) or leaving (`None`) a toolbar
    /// tool (NPC-007).
    pub fn hover_tool(&mut self, widget_id: WidgetId, tool_id: Option<ToolId>) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        if let Some(tool_id) = tool_id {
            if toolbar::find_tool(&spec.toolbar_items, tool_id).is_none() {
                return Err(GuiError::Backend(
                    crate::toolbar::ToolbarError::UnknownTool(tool_id).to_string(),
                ));
            }
        }
        self.push_event(UiEvent::ToolHovered { widget_id, tool_id });
        Ok(())
    }

    /// Simulates a right-click on a toolbar tool, asking for a context menu
    /// (NPC-007).
    pub fn context_tool(&mut self, widget_id: WidgetId, tool_id: ToolId) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        if toolbar::find_tool(&spec.toolbar_items, tool_id).is_none() {
            return Err(GuiError::Backend(
                crate::toolbar::ToolbarError::UnknownTool(tool_id).to_string(),
            ));
        }
        self.push_event(UiEvent::ToolContext { widget_id, tool_id });
        Ok(())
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

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        slot_id: MenuItemId,
        _text: &str,
    ) -> GuiResult<()> {
        self.menus.entry(submenu_id).or_default();
        if let Some(items) = self.menus.get_mut(&parent_id) {
            items.push(slot_id);
        }
        self.menu_submenu_slots.insert(submenu_id, slot_id);
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(items) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        items.push(item_id);
        self.menu_item_text.insert(item_id, text.to_owned());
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

    fn set_menu_item_checked(
        &mut self,
        item_id: MenuItemId,
        checked: bool,
        _radio: bool,
    ) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.menu_item_states.set_checked(item_id, checked);
        Ok(())
    }

    fn declare_menu_radio_group(&mut self, item_ids: &[MenuItemId]) -> GuiResult<()> {
        self.menu_item_states
            .declare_group(item_ids)
            .map_err(|error| GuiError::Backend(error.to_string()))
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.menu_item_text.insert(item_id, text.to_owned());
        Ok(())
    }

    fn insert_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        index: usize,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(items) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        let position = index.min(items.len());
        items.insert(position, item_id);
        self.menu_item_text.insert(item_id, text.to_owned());
        if let Some(value) = shortcut {
            self.menu_shortcuts.insert(item_id, value.to_owned());
        }
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        for items in self.menus.values_mut() {
            items.retain(|item| *item != item_id);
        }
        self.menu_item_text.remove(&item_id);
        self.menu_item_enabled.remove(&item_id);
        self.menu_item_states.forget(item_id);
        self.menu_shortcuts.remove(&item_id);
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        let Some(slot) = self.menu_submenu_slots.remove(&submenu_id) else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        let Some(items) = self.menus.get_mut(&submenu_id) else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        let orphaned = std::mem::take(items);
        for owner in self.menus.values_mut() {
            owner.retain(|item| *item != slot);
        }
        self.menus.remove(&submenu_id);
        for item in orphaned {
            self.menu_item_text.remove(&item);
            self.menu_item_enabled.remove(&item);
            self.menu_item_states.forget(item);
            self.menu_shortcuts.remove(&item);
        }
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.text = Some(text.to_owned());
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Checked)?;
        spec.checked = Some(checked);
        Ok(())
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Value)?;

        spec.value = Some(value);
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Range)?;

        spec.range = Some((min, max));
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Step)?;

        spec.step = Some(step);
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::SelectedIndex)?;

        spec.selected_index = Some(index);
        self.row_writes += 1;
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::SelectedIndices)?;

        spec.selected_indices = indices.to_vec();
        self.row_writes += 1;
        Ok(())
    }

    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::SelectedIndex)?;

        let had_selection = spec.selected_index.is_some() || !spec.selected_indices.is_empty();
        spec.selected_index = None;
        spec.selected_indices.clear();
        if had_selection {
            self.row_writes += 1;
        }
        Ok(())
    }

    fn visible_anchor(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        // Mock lists do not scroll, so there is never an anchor to preserve.
        Ok(None)
    }

    fn keyed_row_capabilities(&self, widget_id: WidgetId) -> KeyedRowCapabilities {
        if !self.created.contains_key(&widget_id) {
            return KeyedRowCapabilities::none();
        }
        // Mock owns the shared keyed semantics on the spec: there is no
        // native patch surface and lists do not scroll, but the selection
        // clear is real (it is what the whole-set setters rely on).
        KeyedRowCapabilities {
            keyed_apply: false,
            clear_selection: true,
            scroll_anchor: false,
        }
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::RowDrag)?;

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
        spec.ensure_property(WidgetProperty::DataListItems)?;

        spec.data_list_items = items.to_vec();
        self.row_writes += 1;
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::TabItems)?;

        spec.tab_items = items.to_vec();
        Ok(())
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridRows)?;

        spec.data_grid_rows = rows.to_vec();
        self.row_writes += 1;
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        _model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridModel)?;
        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridRowHeight)?;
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
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridColWidth)?;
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
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridFrozenPanes)?;
        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridSelection)?;
        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[crate::TreeItem]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::TreeItems)?;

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
        spec.ensure_property(WidgetProperty::AlertLevel)?;

        spec.alert_level = Some(level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ImageSource)?;

        spec.image_source = Some(source.to_owned());
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ImageFit)?;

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
        spec.ensure_property(WidgetProperty::FileChooserMode)?;

        spec.file_chooser_mode = mode;
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DateValue)?;

        spec.date_value = Some(iso_date.to_owned());
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::LinkUrl)?;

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
        spec.ensure_property(WidgetProperty::ContainerDirection)?;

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
        spec.ensure_property(WidgetProperty::ContainerScroll)?;

        spec.container_scroll_vertical = vertical;
        spec.container_scroll_horizontal = horizontal;
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DrawDemoCube)?;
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
        spec.ensure_property(WidgetProperty::CanvasScene)?;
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
        spec.ensure_property(WidgetProperty::CanvasSurface)?;
        spec.canvas_surface = Some(surface.clone());
        self.last_canvas_surface = Some(surface.clone());
        Ok(())
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::VulkanCanvasHandle)?;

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
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let kind = spec.kind;
        let dialog_data = spec.font_dialog_data.clone();
        if kind == WidgetKind::ColorDialog {
            // Scripted outcome; nothing injected means the user cancelled.
            let result = self.color_dialog_results.remove(&widget_id).unwrap_or(None);
            if let Some(color) = result {
                self.push_event(UiEvent::ColorChanged { widget_id, color });
            }
            self.push_event(UiEvent::ColorSelected {
                widget_id,
                color: result,
            });
            return Ok(());
        }
        if kind == WidgetKind::FontDialog {
            let result = self.font_dialog_results.remove(&widget_id).unwrap_or(None);
            if let Some((descriptor, effects)) = result {
                // The shared clamp runs where the answer is produced, so the
                // preview and the selection agree on the same size.
                let size = dialog_data
                    .as_ref()
                    .map(|data| data.clamp_size(descriptor.size_pt))
                    .unwrap_or(descriptor.size_pt);
                let descriptor = FontDescriptor {
                    size_pt: size,
                    ..descriptor
                };
                self.push_event(UiEvent::FontChanged {
                    widget_id,
                    descriptor: descriptor.clone(),
                });
                self.push_event(UiEvent::FontSelected {
                    widget_id,
                    selection: Some((descriptor, effects)),
                });
            } else {
                self.push_event(UiEvent::FontSelected {
                    widget_id,
                    selection: None,
                });
            }
            return Ok(());
        }
        if kind == WidgetKind::Toolbar {
            // Generic activation clicks the first enabled, visible tool; the
            // targeted injector below models a click on a specific tool.
            let first = spec.toolbar_items.iter().find_map(|item| {
                item.tool_spec()
                    .filter(|tool| tool.enabled && tool.visible)
                    .map(|tool| tool.id)
            });
            return match first {
                Some(tool_id) => self.click_tool(widget_id, tool_id),
                None => Ok(()),
            };
        }
        self.events.push_back(UiEvent::Clicked { widget_id });
        Ok(())
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::FontDialogData)?;
        spec.font_dialog_data = Some(data.clone());
        Ok(())
    }

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ColorDialogData)?;
        spec.color_dialog_data = Some(data.clone());
        Ok(())
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        spec.toolbar_items = items.to_vec();
        Ok(())
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarOrientation)?;
        spec.toolbar_orientation = orientation;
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
