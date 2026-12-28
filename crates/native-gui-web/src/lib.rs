use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::UiEvent;
use native_gui_core::menus::{MenuId, MenuItemId};
#[allow(unused_imports)]
use native_gui_core::pickers::{ColorDialogData, FontDescriptor, FontDialogData, FontWeight, Rgba};
use native_gui_core::ui::TextMeasure;
#[cfg(all(feature = "widgets-canvas", any(target_arch = "wasm32", test)))]
use native_gui_core::widgets::CanvasPrimitive;
#[cfg(all(feature = "widgets-canvas", any(target_arch = "wasm32", test)))]
use native_gui_core::widgets::CanvasRect;
use native_gui_core::widgets::{
    AlertLevel, CalendarDate, CanvasScene, CanvasSurface, Color, ContainerDirection, DataGridModel,
    FileChooserMode, GpuDegradationPolicy, GpuSurfaceCapabilities, LabelWrap, RichTextImage,
    TextRun, TreeItem, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};
use native_gui_core::{Backend, Theme, ThemeOverride, TrayIconId, TrayIconSpec};
#[allow(unused_imports)]
use native_gui_core::{IconRole, IconSize, ThemeMode};
use native_gui_core::{LoopFlow, Ui};
use wasm_bindgen::closure::Closure;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsCast;

pub mod showcase;
mod widgets_remaining;

#[cfg(feature = "host")]
pub mod host;

#[cfg(feature = "host")]
pub use host::{
    js_host, run_web_with_host, HostCommand, HostContext, HostQueue, HostResponse, JsHost,
    LocalHost, MockHost,
};

/// Computed CSS geometry properties for absolute layout positioning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CssGeometry {
    pub position: &'static str,
    pub left: String,
    pub top: String,
    pub width: String,
    pub height: String,
    pub box_sizing: &'static str,
}

impl CssGeometry {
    /// Constructs CSS geometry from pixel coordinates and dimensions.
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            position: "absolute",
            left: format!("{}px", x),
            top: format!("{}px", y),
            width: format!("{}px", width),
            height: format!("{}px", height),
            box_sizing: "border-box",
        }
    }
}

/// Window lifecycle DOM events mapped to `UiEvent::WindowClosed`.
///
/// `pagehide` covers navigation, tab close, and bfcache entry; `beforeunload`
/// covers a hard unload where `pagehide` may not fire first. Both are
/// registered once per Window widget.
pub const WINDOW_LIFECYCLE_EVENTS: &[&str] = &["pagehide", "beforeunload"];

/// Canvas pointer phase for one DOM pointer event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    /// `pointerdown`.
    Down,
    /// `pointermove`.
    Move,
    /// `pointerup` (and `pointercancel`).
    Up,
}

/// Maps a DOM pointer event name to its phase, or `None` for other events.
pub fn pointer_phase_for_event(event_name: &str) -> Option<PointerPhase> {
    match event_name {
        "pointerdown" => Some(PointerPhase::Down),
        "pointermove" => Some(PointerPhase::Move),
        "pointerup" | "pointercancel" => Some(PointerPhase::Up),
        _ => None,
    }
}

/// Normalizes a DOM `WheelEvent` delta tuple to logical line/notch units.
/// Positive `delta_y` scrolls up (zoom in), positive `delta_x` scrolls right.
/// DOM `deltaY` is positive when scrolling down, so it is negated.
pub fn web_scroll_deltas(delta_x: f64, delta_y: f64, delta_mode: u32) -> (f32, f32) {
    let divisor = match delta_mode {
        // DOM_DELTA_LINE: Firefox reports ~3 lines per mouse-wheel notch.
        1 => 3.0,
        // DOM_DELTA_PAGE: treat one page as 10 notches.
        2 => 0.1,
        // DOM_DELTA_PIXEL (0) and any unknown mode: Chrome/Edge report ~100px per notch.
        _ => 100.0,
    };
    ((delta_x / divisor) as f32, -(delta_y / divisor) as f32)
}

/// Maps a DOM `KeyboardEvent.key` (with `code` as a fallback) to the logical
/// key name carried by `UiEvent::KeyDown` / `UiEvent::KeyUp`.
///
/// The mapping keeps the names applications already accept (`Return`,
/// `Escape`, `Up`/`Down`/`Left`/`Right`, `BackSpace`, `space`) instead of
/// leaking DOM spellings into app code. Printable keys are lowercased.
pub fn logical_key_name(key: &str, code: &str) -> String {
    if key == " " {
        return "space".to_owned();
    }
    let key = match key {
        "" | "Unidentified" => {
            let stripped = code
                .strip_prefix("Key")
                .or_else(|| code.strip_prefix("Digit"))
                .or_else(|| code.strip_prefix("Numpad"))
                .unwrap_or(code);
            return stripped.to_ascii_lowercase();
        }
        "Enter" => "Return",
        "Esc" | "Escape" => "Escape",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Backspace" => "BackSpace",
        "Spacebar" => "space",
        other => other,
    };
    if key.chars().count() == 1 {
        key.to_lowercase()
    } else {
        key.to_owned()
    }
}

/// Resolves the widget that should receive a keyboard event: the focused DOM
/// element when it belongs to a widget, otherwise the primary window.
#[cfg(target_arch = "wasm32")]
fn keyboard_target(
    targets: &Rc<RefCell<Vec<(WidgetId, web_sys::HtmlElement)>>>,
    primary: &Rc<RefCell<Option<WidgetId>>>,
) -> Option<WidgetId> {
    if let Some(active) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.active_element())
    {
        if let Some((widget_id, _)) = targets
            .borrow()
            .iter()
            .find(|(_, element)| element.is_same_node(Some(&active)))
        {
            return Some(*widget_id);
        }
    }
    *primary.borrow()
}

/// Container layout configuration covering direction, gap, padding, and scrolling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerConfig {
    pub direction: ContainerDirection,
    pub gap: i32,
    pub padding: [i32; 4],
    pub scroll_vertical: bool,
    pub scroll_horizontal: bool,
}

impl Default for ContainerConfig {
    fn default() -> Self {
        Self {
            direction: ContainerDirection::Vertical,
            gap: 0,
            padding: [0, 0, 0, 0],
            scroll_vertical: false,
            scroll_horizontal: false,
        }
    }
}

/// A tray icon request retained as a labeled, non-interactive DOM
/// placeholder.
///
/// The web lane has no browser notification-area API. Instead of pretending
/// to create a tray, the backend records the request and renders a labeled
/// element naming the capability and the `Web` lane. No native tray and no
/// canvas/GPU surface is created.
struct WebTrayPlaceholder {
    element: web_sys::HtmlElement,
    tooltip: String,
    menu: Option<MenuId>,
    visible: bool,
    icon_bytes_len: Option<usize>,
}

impl WebTrayPlaceholder {
    fn label(&self) -> String {
        widgets_remaining::tray_placeholder_label(&self.tooltip, self.menu, self.icon_bytes_len)
    }

    fn refresh(&self) {
        let label = self.label();
        self.element.set_text_content(Some(&label));
        let _ = self.element.set_attribute("aria-label", &label);
    }

    fn apply_visibility(&self) {
        let style = self.element.style();
        if self.visible {
            let _ = style.remove_property("display");
        } else {
            let _ = style.set_property("display", "none");
        }
    }
}

/// Upper bound for the text-measurement cache.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
const TEXT_MEASURE_CACHE_CAPACITY: usize = 512;

/// Height in CSS pixels of the menu bar a window draws above its content
/// when the app attaches a menu.
pub const MENU_BAR_HEIGHT: i32 = 28;

/// Width or height in CSS pixels of the visible divider sash rendered inside a
/// [`WidgetKind::SplitPane`] container (matching Win32, GTK4, and Cocoa 8 px sash).
#[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
pub const SPLIT_SASH_PX: i32 = 8;

/// Canonical UI font stack shared across `.ng-window`, labels, lists, and the
/// off-screen DOM measurement probe so layout sizing and Gecko rendering agree.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const WEB_UI_FONT_FAMILY: &str =
    "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Helvetica, Arial, sans-serif";
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const WEB_DEFAULT_FONT_SIZE_CSS: &str = "13px";
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const WEB_DEFAULT_LINE_HEIGHT: &str = "1.35";

/// Removes Win32/GTK-style `&` mnemonic markers from a menu title (`&File`
/// becomes `File`; `&&` keeps one literal `&`).
pub fn strip_mnemonic(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut chars = title.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if chars.peek() == Some(&'&') {
                out.push('&');
                chars.next();
            }
            continue;
        }
        out.push(ch);
    }
    out
}

/// Cache key for one DOM text measurement: the string plus the wrapping
/// constraint. Fonts are fixed by the measurement element's styles.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TextMeasureKey {
    text: String,
    max_width_bits: Option<u32>,
    font_size_bits: Option<u32>,
}

#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
impl TextMeasureKey {
    #[cfg(test)]
    fn new(text: &str, max_width: Option<f32>) -> Self {
        Self::for_font(text, max_width, None)
    }

    fn for_font(text: &str, max_width: Option<f32>, font_size_pt: Option<f32>) -> Self {
        Self {
            text: text.to_owned(),
            max_width_bits: max_width.map(f32::to_bits),
            font_size_bits: font_size_pt.map(f32::to_bits),
        }
    }
}

/// LRU cache of measured `(width, height)` pairs.
///
/// `get` refreshes recency; `insert` evicts the least recently used entry once
/// the cache is full. This keeps repeated layout passes over the same strings
/// from touching the DOM at all.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
#[derive(Debug, Default)]
struct TextMeasureCache {
    entries: HashMap<TextMeasureKey, (f32, f32)>,
    order: VecDeque<TextMeasureKey>,
}

#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
impl TextMeasureCache {
    fn get(&mut self, key: &TextMeasureKey) -> Option<(f32, f32)> {
        let value = self.entries.get(key).copied()?;
        if let Some(position) = self.order.iter().position(|entry| entry == key) {
            if let Some(entry) = self.order.remove(position) {
                self.order.push_back(entry);
            }
        }
        Some(value)
    }

    fn insert(&mut self, key: TextMeasureKey, value: (f32, f32)) {
        if self.entries.contains_key(&key) {
            self.entries.insert(key.clone(), value);
            if let Some(position) = self.order.iter().position(|entry| entry == &key) {
                if let Some(entry) = self.order.remove(position) {
                    self.order.push_back(entry);
                }
            }
            return;
        }
        while self.entries.len() >= TEXT_MEASURE_CACHE_CAPACITY {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        self.entries.insert(key.clone(), value);
        self.order.push_back(key);
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

type EventClosures = HashMap<WidgetId, Vec<Closure<dyn FnMut(web_sys::Event)>>>;

/// WebAssembly and HTML5 DOM backend for Native GUI.
pub struct WebBackend {
    elements: HashMap<WidgetId, web_sys::HtmlElement>,
    widget_kinds: HashMap<WidgetId, WidgetKind>,
    texts: HashMap<WidgetId, String>,
    label_wraps: HashMap<WidgetId, LabelWrap>,
    layout_bounds: HashMap<WidgetId, (i32, i32, i32, i32)>,
    containers: HashMap<WidgetId, ContainerConfig>,
    event_queue: Rc<RefCell<VecDeque<UiEvent>>>,
    menus: HashMap<MenuId, Vec<MenuItemId>>,
    menu_items: HashMap<MenuItemId, String>,
    /// Top-level menu titles, keyed by the submenu's slot in its parent menu.
    /// The menu bar renders these titles.
    submenu_titles: HashMap<MenuItemId, String>,
    /// Menu bar titles attached to each window.
    window_menu_titles: HashMap<WidgetId, Vec<String>>,
    /// Content host below a window's menu bar. Children of a window
    /// with a menu bar mount here, so the layout's `top: 0` lands under the
    /// bar instead of behind it.
    window_bodies: HashMap<WidgetId, web_sys::HtmlElement>,
    closures: EventClosures,
    /// Per-widget closures for recreated list-row children so replacing rows
    /// never drops listeners attached directly to the list container.
    row_closures: EventClosures,
    list_items: HashMap<WidgetId, Vec<String>>,
    row_icons: HashMap<WidgetId, Vec<Option<IconRole>>>,
    /// Last `scroll_to_row` index for list widgets.
    list_scroll_anchors: HashMap<WidgetId, usize>,
    tab_items: HashMap<WidgetId, Vec<String>>,
    selected_indices: HashMap<WidgetId, usize>,
    multi_selected_indices: HashMap<WidgetId, Vec<usize>>,
    alert_levels: HashMap<WidgetId, AlertLevel>,
    link_urls: HashMap<WidgetId, String>,
    canvas_scenes: HashMap<WidgetId, CanvasScene>,
    canvas_surfaces: HashMap<WidgetId, CanvasSurface>,
    color_dialog_data: HashMap<WidgetId, ColorDialogData>,
    file_chooser_modes: HashMap<WidgetId, FileChooserMode>,
    /// DataGrid render state (rows, frozen panes, widths, selection).
    data_grids: HashMap<WidgetId, widgets_remaining::DataGridState>,
    /// Calendar render state (selected dates, bounds, week start).
    calendars: HashMap<WidgetId, widgets_remaining::CalendarState>,
    /// Hierarchical TreeView items mirrored for re-rendering.
    tree_items: HashMap<WidgetId, Vec<TreeItem>>,
    /// DatePicker values last applied.
    date_values: HashMap<WidgetId, String>,
    /// Image sources last applied.
    image_sources: HashMap<WidgetId, String>,
    /// FontDialog placeholder preferences.
    font_dialog_data: HashMap<WidgetId, FontDialogData>,
    /// TextInput completion corpus exposed as a `<datalist>`.
    text_completion: HashMap<WidgetId, Vec<String>>,
    /// Per-widget theme overrides applied to the DOM.
    widget_theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>,
    widget_fonts: HashMap<WidgetId, FontDescriptor>,
    /// Last theme applied through `set_theme`/`set_theme_mode`.
    theme: Option<Theme>,
    /// Widgets displaying the built-in demo cube (VulkanCanvas).
    #[allow(dead_code)]
    demo_cubes: HashSet<WidgetId>,
    /// Checked state tracking for Checkbox and RadioButton.
    checked_states: HashMap<WidgetId, bool>,
    /// Radio button group name per widget.
    radio_groups: HashMap<WidgetId, String>,
    /// Member widgets per radio group name.
    group_members: HashMap<String, Vec<WidgetId>>,
    /// Placeholder text per widget.
    placeholder_texts: HashMap<WidgetId, String>,
    /// Integer value per widget (Slider, ProgressBar, SpinBox).
    values: HashMap<WidgetId, i32>,
    /// Range (min, max) per widget (Slider, ProgressBar, SpinBox).
    ranges: HashMap<WidgetId, (i32, i32)>,
    /// Step per widget (SpinBox).
    steps: HashMap<WidgetId, i32>,
    rich_text_runs: HashMap<WidgetId, Vec<TextRun>>,
    rich_text_images: HashMap<WidgetId, Vec<RichTextImage>>,
    tabs_children: HashMap<WidgetId, Vec<WidgetId>>,
    tabs_headers: HashMap<WidgetId, web_sys::HtmlElement>,
    tabs_contents: HashMap<WidgetId, web_sys::HtmlElement>,
    tray_placeholders: HashMap<TrayIconId, WebTrayPlaceholder>,
    tray_stack: Option<web_sys::HtmlElement>,
    text_measure_cache: RefCell<TextMeasureCache>,
    /// Persistent, hidden span reused for every DOM measurement.
    /// Created and attached once; measuring only changes its text/style.
    #[cfg(target_arch = "wasm32")]
    text_measure_probe: RefCell<Option<web_sys::HtmlElement>>,
    /// Retained window-level listeners (keyboard + lifecycle).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    global_closures: Vec<Closure<dyn FnMut(web_sys::Event)>>,
    /// DOM elements mapped back to widget ids so keyboard events target the
    /// focused widget, falling back to the primary window.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    dom_targets: Rc<RefCell<Vec<(WidgetId, web_sys::HtmlElement)>>>,
    /// First created Window; keyboard events with no focused widget use it.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    primary_window: Rc<RefCell<Option<WidgetId>>>,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    keyboard_listeners_registered: bool,
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    split_ratios: HashMap<WidgetId, u8>,
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    split_children: HashMap<WidgetId, Vec<WidgetId>>,
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    split_parents: HashMap<WidgetId, WidgetId>,
    #[cfg_attr(
        not(all(target_arch = "wasm32", feature = "widgets-containers")),
        allow(dead_code)
    )]
    split_sashes: HashMap<WidgetId, web_sys::HtmlElement>,
}

impl WebBackend {
    /// Creates a new `WebBackend` instance.
    pub fn new() -> Self {
        Self {
            elements: HashMap::new(),
            widget_kinds: HashMap::new(),
            texts: HashMap::new(),
            label_wraps: HashMap::new(),
            layout_bounds: HashMap::new(),
            containers: HashMap::new(),
            event_queue: Rc::new(RefCell::new(VecDeque::new())),
            menus: HashMap::new(),
            menu_items: HashMap::new(),
            submenu_titles: HashMap::new(),
            window_menu_titles: HashMap::new(),
            window_bodies: HashMap::new(),
            closures: HashMap::new(),
            row_closures: HashMap::new(),
            list_items: HashMap::new(),
            row_icons: HashMap::new(),
            list_scroll_anchors: HashMap::new(),
            tab_items: HashMap::new(),
            selected_indices: HashMap::new(),
            multi_selected_indices: HashMap::new(),
            alert_levels: HashMap::new(),
            link_urls: HashMap::new(),
            canvas_scenes: HashMap::new(),
            canvas_surfaces: HashMap::new(),
            color_dialog_data: HashMap::new(),
            file_chooser_modes: HashMap::new(),
            data_grids: HashMap::new(),
            calendars: HashMap::new(),
            tree_items: HashMap::new(),
            date_values: HashMap::new(),
            image_sources: HashMap::new(),
            font_dialog_data: HashMap::new(),
            text_completion: HashMap::new(),
            widget_theme_overrides: HashMap::new(),
            widget_fonts: HashMap::new(),
            theme: None,
            demo_cubes: HashSet::new(),
            checked_states: HashMap::new(),
            radio_groups: HashMap::new(),
            group_members: HashMap::new(),
            placeholder_texts: HashMap::new(),
            values: HashMap::new(),
            ranges: HashMap::new(),
            steps: HashMap::new(),
            rich_text_runs: HashMap::new(),
            rich_text_images: HashMap::new(),
            tabs_children: HashMap::new(),
            tabs_headers: HashMap::new(),
            tabs_contents: HashMap::new(),
            tray_placeholders: HashMap::new(),
            tray_stack: None,
            text_measure_cache: RefCell::new(TextMeasureCache::default()),
            #[cfg(target_arch = "wasm32")]
            text_measure_probe: RefCell::new(None),
            global_closures: Vec::new(),
            dom_targets: Rc::new(RefCell::new(Vec::new())),
            primary_window: Rc::new(RefCell::new(None)),
            keyboard_listeners_registered: false,
            split_ratios: HashMap::new(),
            split_children: HashMap::new(),
            split_parents: HashMap::new(),
            split_sashes: HashMap::new(),
        }
    }

    /// Pushes an event to the backend's internal event queue.
    pub fn push_event(&mut self, event: UiEvent) {
        self.event_queue.borrow_mut().push_back(event);
    }

    /// Pops the next queued event, if any.
    pub fn pump_events(&mut self) -> Option<UiEvent> {
        self.event_queue.borrow_mut().pop_front()
    }

    /// Number of DOM events waiting to be dispatched.
    ///
    /// The capture settle hook (see [`showcase`]) counts a frame as empty only
    /// when this is zero before and after the frame's event drain.
    pub fn pending_event_count(&self) -> usize {
        self.event_queue.borrow().len()
    }

    /// Returns a reference to the HTML element for a given widget, if it exists.
    pub fn element(&self, id: WidgetId) -> Option<&web_sys::HtmlElement> {
        self.elements.get(&id)
    }

    /// Returns the number of registered widget elements.
    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    /// Returns the retained labeled tray placeholder element for `id`, when
    /// present.
    ///
    /// The element is a non-interactive DOM note, never a native tray
    /// surface.
    pub fn tray_placeholder_element(&self, id: TrayIconId) -> Option<&web_sys::HtmlElement> {
        self.tray_placeholders
            .get(&id)
            .map(|placeholder| &placeholder.element)
    }

    fn tray_placeholder_mut(&mut self, id: TrayIconId) -> GuiResult<&mut WebTrayPlaceholder> {
        self.tray_placeholders
            .get_mut(&id)
            .ok_or_else(|| GuiError::Backend(format!("tray icon {} placeholder not found", id.0)))
    }

    /// Stores text associated with a widget for intrinsic measurement or headless testing.
    pub fn set_measured_text(&mut self, widget_id: WidgetId, text: &str) {
        self.texts.insert(widget_id, text.to_string());
    }

    /// Returns text associated with a widget, if any.
    pub fn widget_text(&self, widget_id: WidgetId) -> Option<&str> {
        self.texts.get(&widget_id).map(|s| s.as_str())
    }

    /// Returns the live or recorded checked state of a checkbox or radio button.
    pub fn is_checked(&self, widget_id: WidgetId) -> Option<bool> {
        self.checked_states.get(&widget_id).copied()
    }

    /// Returns the radio group name associated with a radio button, if any.
    pub fn radio_group(&self, widget_id: WidgetId) -> Option<&str> {
        self.radio_groups.get(&widget_id).map(String::as_str)
    }

    /// Returns the member widget IDs belonging to a named radio group, if any.
    pub fn radio_group_members(&self, group_name: &str) -> Option<&[WidgetId]> {
        self.group_members.get(group_name).map(|v| v.as_slice())
    }

    /// Resolves the effective HTML/DOM radio group name from a widget specification or metadata.
    #[cfg(feature = "widgets-choice")]
    pub fn resolve_radio_group_name(
        widget_id: WidgetId,
        parent_id: Option<WidgetId>,
        group_name: Option<&str>,
    ) -> String {
        if let Some(g) = group_name {
            g.to_string()
        } else if let Some(parent) = parent_id {
            format!("ng-radio-group-{}", parent.0)
        } else {
            format!("ng-radio-group-{}", widget_id.0)
        }
    }

    /// Returns the placeholder text configured for a widget, if any.
    pub fn placeholder_text(&self, widget_id: WidgetId) -> Option<&str> {
        self.placeholder_texts.get(&widget_id).map(String::as_str)
    }

    /// Returns the integer value configured for a widget, if any.
    pub fn widget_value(&self, widget_id: WidgetId) -> Option<i32> {
        self.values.get(&widget_id).copied()
    }

    /// Returns the range (min, max) configured for a widget, if any.
    pub fn widget_range(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        self.ranges.get(&widget_id).copied()
    }

    /// Returns the step increment configured for a widget, if any.
    pub fn widget_step(&self, widget_id: WidgetId) -> Option<i32> {
        self.steps.get(&widget_id).copied()
    }

    /// Registers a radio button widget for simulated test execution without browser DOM.
    #[cfg(feature = "widgets-choice")]
    pub fn register_test_radio(&mut self, widget_id: WidgetId, group_name: Option<&str>) {
        self.register_test_radio_scoped(widget_id, None, group_name);
    }

    /// Registers a radio button widget with optional container parent scoping for simulated test
    /// execution.
    #[cfg(feature = "widgets-choice")]
    pub fn register_test_radio_scoped(
        &mut self,
        widget_id: WidgetId,
        parent_id: Option<WidgetId>,
        group_name: Option<&str>,
    ) {
        self.register_test_widget(widget_id, WidgetKind::RadioButton);
        let name = Self::resolve_radio_group_name(widget_id, parent_id, group_name);
        self.radio_groups.insert(widget_id, name.clone());
        self.group_members.entry(name).or_default().push(widget_id);
    }

    /// Returns the recorded layout bounds `(x, y, width, height)` for a widget.
    pub fn layout_bounds(&self, widget_id: WidgetId) -> Option<(i32, i32, i32, i32)> {
        self.layout_bounds.get(&widget_id).copied()
    }

    /// Returns the container configuration for a container widget.
    pub fn container_config(&self, widget_id: WidgetId) -> Option<&ContainerConfig> {
        self.containers.get(&widget_id)
    }

    /// Registers a widget kind for simulated test execution without browser DOM.
    pub fn register_test_widget(&mut self, widget_id: WidgetId, kind: WidgetKind) {
        self.widget_kinds.insert(widget_id, kind);
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::SplitPane {
            self.split_ratios.entry(widget_id).or_insert(50);
            self.split_children.entry(widget_id).or_default();
        }
    }

    /// Attaches a window resize event listener to the browser window,
    /// forwarding `UiEvent::WindowResized { widget_id, width, height }` to the event queue.
    pub fn attach_window_resize_listener(&mut self, widget_id: WidgetId) {
        #[cfg(target_arch = "wasm32")]
        if let Some(win) = web_sys::window() {
            let win_clone = win.clone();
            let queue = Rc::clone(&self.event_queue);
            let closure =
                Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_e: web_sys::Event| {
                    let width = win_clone
                        .inner_width()
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as i32;
                    let height = win_clone
                        .inner_height()
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as i32;
                    queue.borrow_mut().push_back(UiEvent::WindowResized {
                        widget_id,
                        width,
                        height,
                    });
                }));
            let _ =
                win.add_event_listener_with_callback("resize", closure.as_ref().unchecked_ref());
            self.closures.entry(widget_id).or_default().push(closure);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = widget_id;
        }
    }

    /// Registers `pagehide` and `beforeunload` listeners that forward
    /// `UiEvent::WindowClosed` for this window.
    ///
    /// The listeners live on `window`, so they survive the DOM window element
    /// being reparented or removed; each closure is retained by the backend.
    pub fn attach_window_lifecycle_listeners(&mut self, widget_id: WidgetId) {
        #[cfg(target_arch = "wasm32")]
        if let Some(win) = web_sys::window() {
            for event_name in WINDOW_LIFECYCLE_EVENTS {
                let queue = Rc::clone(&self.event_queue);
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_e: web_sys::Event| {
                        queue
                            .borrow_mut()
                            .push_back(UiEvent::WindowClosed { widget_id });
                    },
                ));
                let _ = win
                    .add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref());
                self.closures.entry(widget_id).or_default().push(closure);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = widget_id;
        }
    }

    /// Registers one window-level keydown/keyup pair.
    ///
    /// Events target the widget whose DOM element currently has focus, with
    /// the primary Window as the fallback for global shortcuts. One listener
    /// pair is registered per backend, so multiple windows do not duplicate
    /// key strokes.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn ensure_keyboard_listeners(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            if self.keyboard_listeners_registered {
                return;
            }
            let Some(win) = web_sys::window() else {
                return;
            };
            for event_name in ["keydown", "keyup"] {
                let queue = Rc::clone(&self.event_queue);
                let targets = Rc::clone(&self.dom_targets);
                let primary = Rc::clone(&self.primary_window);
                let is_down = event_name == "keydown";
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |event: web_sys::Event| {
                        let Ok(keyboard) = event.dyn_into::<web_sys::KeyboardEvent>() else {
                            return;
                        };
                        let Some(widget_id) = keyboard_target(&targets, &primary) else {
                            return;
                        };
                        let key = logical_key_name(&keyboard.key(), &keyboard.code());
                        let ctrl = keyboard.ctrl_key() || keyboard.meta_key();
                        let shift = keyboard.shift_key();
                        let alt = keyboard.alt_key();
                        queue.borrow_mut().push_back(if is_down {
                            UiEvent::KeyDown {
                                widget_id,
                                key,
                                ctrl,
                                shift,
                                alt,
                            }
                        } else {
                            UiEvent::KeyUp {
                                widget_id,
                                key,
                                ctrl,
                                shift,
                                alt,
                            }
                        });
                    },
                ));
                let _ = win
                    .add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref());
                self.global_closures.push(closure);
            }
            self.keyboard_listeners_registered = true;
        }
    }

    /// Registers pointerdown/pointermove/pointerup on one canvas.
    ///
    /// Coordinates are canvas-relative CSS pixels, which are logical 96-DPI
    /// units in the browser, matching the `UiEvent::Pointer*` contract.
    #[cfg(feature = "widgets-canvas")]
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn attach_canvas_pointer_listeners(
        &mut self,
        widget_id: WidgetId,
        canvas: &web_sys::HtmlCanvasElement,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = canvas.set_attribute("tabindex", "0");
            let _ = canvas.style().set_property("touch-action", "none");
            for event_name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
                let Some(phase) = pointer_phase_for_event(event_name) else {
                    continue;
                };
                let queue = Rc::clone(&self.event_queue);
                let canvas_for_event = canvas.clone();
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |event: web_sys::Event| {
                        let Ok(pointer) = event.dyn_into::<web_sys::PointerEvent>() else {
                            return;
                        };
                        let rect = canvas_for_event.get_bounding_client_rect();
                        let x = (pointer.client_x() as f64 - rect.left()) as f32;
                        let y = (pointer.client_y() as f64 - rect.top()) as f32;
                        let button = pointer.button().max(0) as u8;
                        match phase {
                            PointerPhase::Down => {
                                let _ = canvas_for_event.set_pointer_capture(pointer.pointer_id());
                                queue.borrow_mut().push_back(UiEvent::PointerDown {
                                    widget_id,
                                    x,
                                    y,
                                    button,
                                });
                            }
                            PointerPhase::Move => {
                                queue.borrow_mut().push_back(UiEvent::PointerMove {
                                    widget_id,
                                    x,
                                    y,
                                });
                            }
                            PointerPhase::Up => {
                                let _ =
                                    canvas_for_event.release_pointer_capture(pointer.pointer_id());
                                queue.borrow_mut().push_back(UiEvent::PointerUp {
                                    widget_id,
                                    x,
                                    y,
                                    button,
                                });
                            }
                        }
                    },
                ));
                let _ = canvas
                    .add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref());
                self.closures.entry(widget_id).or_default().push(closure);
            }
            {
                let queue = Rc::clone(&self.event_queue);
                let canvas_for_event = canvas.clone();
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |event: web_sys::Event| {
                        let Ok(wheel) = event.dyn_into::<web_sys::WheelEvent>() else {
                            return;
                        };
                        wheel.prevent_default();
                        let rect = canvas_for_event.get_bounding_client_rect();
                        let x = (wheel.client_x() as f64 - rect.left()) as f32;
                        let y = (wheel.client_y() as f64 - rect.top()) as f32;
                        let (delta_x, delta_y) = web_scroll_deltas(
                            wheel.delta_x(),
                            wheel.delta_y(),
                            wheel.delta_mode(),
                        );
                        queue.borrow_mut().push_back(UiEvent::PointerScroll {
                            widget_id,
                            x,
                            y,
                            delta_x,
                            delta_y,
                            ctrl: wheel.ctrl_key(),
                            shift: wheel.shift_key(),
                            alt: wheel.alt_key(),
                        });
                    },
                ));
                let _ = canvas
                    .add_event_listener_with_callback("wheel", closure.as_ref().unchecked_ref());
                self.closures.entry(widget_id).or_default().push(closure);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (widget_id, canvas);
        }
    }

    /// Emits a window resized event to the event queue.
    pub fn emit_window_resize(&mut self, widget_id: WidgetId, width: i32, height: i32) {
        self.event_queue
            .borrow_mut()
            .push_back(UiEvent::WindowResized {
                widget_id,
                width,
                height,
            });
    }

    /// Sets the range of a slider widget.
    pub fn set_slider_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        self.set_range(widget_id, min, max)
    }

    /// Sets the value of a slider widget.
    pub fn set_slider_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        self.set_value(widget_id, value)
    }

    /// Sets the progress value of a progress bar widget.
    pub fn set_progress_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        self.set_value(widget_id, value)
    }

    /// Sets placeholder / hint text on a text input or text area.
    pub fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        <Self as Backend>::set_placeholder_text(self, widget_id, text)
    }

    /// Sets items for a ComboBox or ListView/DataList widget.
    pub fn set_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        self.set_data_list_items(widget_id, items)
    }

    /// Sets tab labels for a Tabs widget.
    pub fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        <Self as Backend>::set_tab_items(self, widget_id, items)
    }

    /// Sets the selected index for a selection-capable widget (Tabs, ComboBox, ListView, DataList).
    pub fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        <Self as Backend>::set_selected_index(self, widget_id, index)
    }

    /// Sets the alert severity level on an alert dialog widget.
    pub fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        <Self as Backend>::set_alert_level(self, widget_id, level)
    }

    /// Sets the destination URL on a LinkLabel widget.
    pub fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        <Self as Backend>::set_link_url(self, widget_id, url)
    }

    /// Sets the canvas drawing scene on a Canvas widget.
    pub fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: &CanvasScene) -> GuiResult<()> {
        <Self as Backend>::set_canvas_scene(self, widget_id, scene)
    }

    /// Returns the items associated with a ComboBox or ListView/DataList, if any.
    pub fn list_items(&self, widget_id: WidgetId) -> Option<&[String]> {
        self.list_items.get(&widget_id).map(|v| v.as_slice())
    }

    /// Returns the tab labels associated with a Tabs widget, if any.
    pub fn tab_items(&self, widget_id: WidgetId) -> Option<&[String]> {
        self.tab_items.get(&widget_id).map(|v| v.as_slice())
    }

    /// Returns the selected index for a selection-capable widget, if any.
    pub fn selected_index(&self, widget_id: WidgetId) -> Option<usize> {
        self.selected_indices.get(&widget_id).copied()
    }

    /// Returns the selected indices for a multi-selection widget, if any.
    pub fn multi_selected_indices(&self, widget_id: WidgetId) -> Option<Vec<usize>> {
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = self.elements.get(&widget_id) {
            if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                let options = select.options();
                let mut indices = Vec::new();
                for i in 0..options.length() {
                    if let Some(opt_node) = options.item(i) {
                        if let Ok(opt) = opt_node.dyn_into::<web_sys::HtmlOptionElement>() {
                            if opt.selected() {
                                indices.push(i as usize);
                            }
                        }
                    }
                }
                return Some(indices);
            }
        }
        self.multi_selected_indices.get(&widget_id).cloned()
    }

    /// Returns the alert level of an AlertDialog, if set.
    pub fn alert_level(&self, widget_id: WidgetId) -> Option<AlertLevel> {
        self.alert_levels.get(&widget_id).copied()
    }

    /// Returns the link URL of a LinkLabel, if set.
    pub fn link_url(&self, widget_id: WidgetId) -> Option<&str> {
        self.link_urls.get(&widget_id).map(|s| s.as_str())
    }

    /// Returns the canvas scene associated with a Canvas widget, if any.
    pub fn canvas_scene(&self, widget_id: WidgetId) -> Option<&CanvasScene> {
        self.canvas_scenes.get(&widget_id)
    }

    /// Returns the canvas surface associated with a Canvas widget, if any.
    pub fn canvas_surface(&self, widget_id: WidgetId) -> Option<&CanvasSurface> {
        self.canvas_surfaces.get(&widget_id)
    }

    /// Returns the color dialog configuration data, if set.
    pub fn color_dialog_data(&self, widget_id: WidgetId) -> Option<&ColorDialogData> {
        self.color_dialog_data.get(&widget_id)
    }

    /// Returns the file chooser pick mode, if set.
    pub fn file_chooser_mode(&self, widget_id: WidgetId) -> Option<FileChooserMode> {
        self.file_chooser_modes.get(&widget_id).copied()
    }

    /// Returns the last row values applied to a DataGrid.
    pub fn data_grid_rows(&self, widget_id: WidgetId) -> Option<&[Vec<String>]> {
        self.data_grids
            .get(&widget_id)
            .map(|state| state.rows.as_slice())
    }

    /// Returns the frozen-pane configuration applied to a DataGrid.
    pub fn data_grid_frozen_panes(&self, widget_id: WidgetId) -> Option<(usize, usize)> {
        self.data_grids
            .get(&widget_id)
            .map(|state| (state.frozen_rows, state.frozen_cols))
    }

    /// Returns the selected cell coordinates applied to a DataGrid.
    pub fn data_grid_selection(&self, widget_id: WidgetId) -> Option<&[(usize, usize)]> {
        self.data_grids
            .get(&widget_id)
            .map(|state| state.selection.as_slice())
    }

    /// Returns the hierarchical items applied to a TreeView.
    pub fn tree_items(&self, widget_id: WidgetId) -> Option<&[TreeItem]> {
        self.tree_items
            .get(&widget_id)
            .map(|items| items.as_slice())
    }

    /// Returns the selected dates of a Calendar, if any.
    pub fn calendar_selected_dates(&self, widget_id: WidgetId) -> Option<&[CalendarDate]> {
        self.calendars
            .get(&widget_id)
            .map(|state| state.selected_dates.as_slice())
    }

    /// Returns the DatePicker value last applied, if any.
    pub fn date_value(&self, widget_id: WidgetId) -> Option<&str> {
        self.date_values.get(&widget_id).map(String::as_str)
    }

    /// Returns the Image source last applied, if any.
    pub fn image_source(&self, widget_id: WidgetId) -> Option<&str> {
        self.image_sources.get(&widget_id).map(String::as_str)
    }

    /// Returns the FontDialog placeholder preferences.
    pub fn font_dialog_data(&self, widget_id: WidgetId) -> Option<&FontDialogData> {
        self.font_dialog_data.get(&widget_id)
    }

    /// Returns the TextInput completion corpus.
    pub fn text_completion_items(&self, widget_id: WidgetId) -> Option<&[String]> {
        self.text_completion
            .get(&widget_id)
            .map(|items| items.as_slice())
    }

    /// Returns the per-widget theme overrides applied by the backend.
    pub fn theme_overrides(&self, widget_id: WidgetId) -> Option<&[ThemeOverride]> {
        self.widget_theme_overrides
            .get(&widget_id)
            .map(|overrides| overrides.as_slice())
    }

    /// Returns the last theme applied through `set_theme`, if any.
    pub fn active_theme(&self) -> Option<&Theme> {
        self.theme.as_ref()
    }

    /// Computes intrinsic text dimensions based on character metrics and available space constraints.
    pub fn measure_text_intrinsic(
        text: &str,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> native_gui_core::layout::Size<f32> {
        const FONT_SIZE: f32 = 14.0;
        const CHAR_WIDTH: f32 = FONT_SIZE * 0.6; // ~8.4px per character
        const LINE_HEIGHT: f32 = 20.0;

        let char_count = text.chars().count();
        let natural_width = if char_count == 0 {
            0.0
        } else {
            char_count as f32 * CHAR_WIDTH
        };

        let max_w = known_dimensions
            .width
            .or_else(|| available_space.width.into_option());

        let (measured_w, measured_h) = if char_count == 0 {
            (0.0, LINE_HEIGHT)
        } else {
            match max_w {
                Some(w) if w < natural_width && w > 0.0 => {
                    let chars_per_line = ((w / CHAR_WIDTH).floor() as usize).max(1);
                    let lines = char_count.div_ceil(chars_per_line);
                    (w, lines as f32 * LINE_HEIGHT)
                }
                _ => (natural_width, LINE_HEIGHT),
            }
        };

        let final_w = known_dimensions.width.unwrap_or(measured_w);
        let final_h = known_dimensions.height.unwrap_or(measured_h);
        native_gui_core::layout::Size::new(final_w, final_h)
    }

    /// Returns the number of cached text measurements.
    ///
    /// A browser test uses this to prove repeated layout passes hit the
    /// (text, constraint) cache instead of creating DOM probes.
    pub fn cached_text_measurements(&self) -> usize {
        self.text_measure_cache.borrow().len()
    }

    /// Returns the persistent hidden measurement span, creating it once.
    ///
    /// The element stays attached to `document.body` for the life of the
    /// backend. Measuring changes only its text and wrapping styles, so no
    /// nodes are appended or removed per call and the document tree is
    /// untouched after the first measurement.
    #[cfg(target_arch = "wasm32")]
    fn text_measurement_probe(&self, document: &web_sys::Document) -> Option<web_sys::HtmlElement> {
        if let Some(probe) = self.text_measure_probe.borrow().as_ref() {
            return Some(probe.clone());
        }
        let body = document.body()?;
        let span = document.create_element("span").ok()?;
        let html_span: web_sys::HtmlElement = span.dyn_into().ok()?;
        html_span.set_class_name("ng-text-measure");
        let style = html_span.style();
        let _ = style.set_property("position", "absolute");
        let _ = style.set_property("visibility", "hidden");
        let _ = style.set_property("left", "-9999px");
        let _ = style.set_property("top", "-9999px");
        let _ = style.set_property("pointer-events", "none");
        let _ = style.set_property("font-family", WEB_UI_FONT_FAMILY);
        let _ = style.set_property("font-size", WEB_DEFAULT_FONT_SIZE_CSS);
        let _ = style.set_property("line-height", WEB_DEFAULT_LINE_HEIGHT);
        let _ = style.set_property("margin", "0");
        let _ = style.set_property("padding", "0");
        let _ = style.set_property("border", "none");
        let _ = body.append_child(&html_span);
        *self.text_measure_probe.borrow_mut() = Some(html_span.clone());
        Some(html_span)
    }

    /// Width of the box and gap a checkbox or radio button draws before its
    /// text; zero for every other kind.
    fn choice_chrome_width(&self, widget_id: WidgetId) -> f32 {
        #[cfg(feature = "widgets-choice")]
        if matches!(
            self.widget_kinds.get(&widget_id),
            Some(WidgetKind::Checkbox | WidgetKind::RadioButton)
        ) {
            return 21.0;
        }
        let _ = widget_id;
        0.0
    }

    /// Measures text with the persistent off-screen probe and an LRU cache.
    ///
    /// A cache miss is the only path that reads geometry from the browser
    /// (`getBoundingClientRect`); repeat measurements of the same string under
    /// the same wrapping constraint never force a synchronous layout.
    #[cfg(target_arch = "wasm32")]
    pub fn measure_dom_text(
        &self,
        text: &str,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        self.measure_dom_text_with_font(text, known_dimensions, available_space, None)
    }

    #[cfg(target_arch = "wasm32")]
    fn measure_dom_text_with_font(
        &self,
        text: &str,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
        font_size_pt: Option<f32>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        let max_width = known_dimensions
            .width
            .or_else(|| available_space.width.into_option());
        let key = TextMeasureKey::for_font(text, max_width, font_size_pt);
        let cached = self.text_measure_cache.borrow_mut().get(&key);
        let (width, height) = match cached {
            Some(measured) => measured,
            None => {
                let document = web_sys::window()?.document()?;
                let probe = self.text_measurement_probe(&document)?;
                let style = probe.style();
                if let Some(pt) = font_size_pt.filter(|s| *s > 0.0) {
                    let _ = style.set_property("font-size", &format!("{}pt", pt));
                    let _ = style.set_property("line-height", line_height_for_font_size_pt(pt));
                } else {
                    let _ = style.set_property("font-size", WEB_DEFAULT_FONT_SIZE_CSS);
                    let _ = style.set_property("line-height", WEB_DEFAULT_LINE_HEIGHT);
                }
                if let Some(w) = max_width {
                    let _ = style.set_property("max-width", &format!("{}px", w));
                    let _ = style.set_property("white-space", "pre-wrap");
                    let _ = style.set_property("word-break", "break-word");
                } else {
                    let _ = style.remove_property("max-width");
                    // `pre` keeps explicit line breaks without wrapping, so a
                    // multi-line label measures every line.
                    let _ = style.set_property("white-space", "pre");
                }
                probe.set_text_content(Some(text));
                let rect = probe.get_bounding_client_rect();
                let raw_w = rect.width() as f32;
                let w = if raw_w > 0.0 { raw_w.ceil() + 1.0 } else { 0.0 };
                let h = (rect.height() as f32).ceil();
                let measured = (w, h);
                self.text_measure_cache.borrow_mut().insert(key, measured);
                measured
            }
        };

        let final_w = known_dimensions.width.unwrap_or(width);
        let final_h = known_dimensions.height.unwrap_or(height);
        Some(native_gui_core::layout::Size::new(final_w, final_h))
    }

    fn widget_text_or_fallback(&self, widget_id: WidgetId) -> Option<String> {
        if let Some(t) = self.texts.get(&widget_id) {
            return Some(t.clone());
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(el) = self.elements.get(&widget_id) {
                if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                    return Some(input.value());
                } else if let Ok(ta) = el.clone().dyn_into::<web_sys::HtmlTextAreaElement>() {
                    return Some(ta.value());
                } else {
                    return Some(el.text_content().unwrap_or_default());
                }
            }
        }
        if self.widget_kinds.contains_key(&widget_id) || self.elements.contains_key(&widget_id) {
            return Some(String::new());
        }
        None
    }

    fn element_or_test_guard(
        &self,
        widget_id: WidgetId,
    ) -> GuiResult<Option<&web_sys::HtmlElement>> {
        let el = self.elements.get(&widget_id);
        #[cfg(target_arch = "wasm32")]
        {
            let el = el.ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            Ok(Some(el))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if el.is_none() && !self.widget_kinds.contains_key(&widget_id) {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            }
            Ok(el)
        }
    }

    /// Helper to get the browser DOM document.
    fn document() -> GuiResult<web_sys::Document> {
        #[cfg(target_arch = "wasm32")]
        {
            web_sys::window().and_then(|w| w.document()).ok_or_else(|| {
                GuiError::Backend("No DOM document available in current environment".to_string())
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Err(GuiError::Backend(
                "DOM document is only available on WebAssembly (wasm32) targets".to_string(),
            ))
        }
    }

    /// Rejects a setter whose shared `WidgetProperty` does not apply to the
    /// registered kind, matching the shared `Ui` validation vocabulary.
    fn widget_property_guard(
        &self,
        widget_id: WidgetId,
        property: WidgetProperty,
        error_name: &'static str,
    ) -> GuiResult<()> {
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !property.supports(*kind) {
                return Err(GuiError::UnsupportedWidget(error_name));
            }
        }
        Ok(())
    }

    /// Re-renders a DataGrid `<table>` from the backend's grid state.
    fn refresh_data_grid(
        &self,
        widget_id: WidgetId,
        element: Option<web_sys::HtmlElement>,
    ) -> GuiResult<()> {
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let document = Self::document()?;
            let state = self
                .data_grids
                .get(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            widgets_remaining::render_data_grid(&document, &el, state)?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (widget_id, element);
        Ok(())
    }

    /// Re-renders a TreeView / Calendar element from stored state.
    fn refresh_tree_view(
        &self,
        widget_id: WidgetId,
        element: Option<web_sys::HtmlElement>,
    ) -> GuiResult<()> {
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let document = Self::document()?;
            let items = self
                .tree_items
                .get(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            widgets_remaining::render_tree_view(&document, &el, items, &[])?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (widget_id, element);
        Ok(())
    }

    fn refresh_calendar(
        &self,
        widget_id: WidgetId,
        element: Option<web_sys::HtmlElement>,
    ) -> GuiResult<()> {
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let document = Self::document()?;
            let state = self
                .calendars
                .get(&widget_id)
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            widgets_remaining::render_calendar(&document, &el, state)?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (widget_id, element);
        Ok(())
    }

    /// True when `widget_id` is a page of a `Tabs` widget.
    fn is_tab_page(&self, widget_id: WidgetId) -> bool {
        #[cfg(feature = "widgets-containers")]
        {
            self.tabs_children
                .values()
                .any(|pages| pages.contains(&widget_id))
        }
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = widget_id;
            false
        }
    }

    /// Menu bar titles attached to `window_id` with mnemonics removed.
    /// Empty when the window has no menu bar.
    pub fn menu_bar_titles(&self, window_id: WidgetId) -> &[String] {
        self.window_menu_titles
            .get(&window_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Draws the window's menu bar above a content host.
    #[cfg(target_arch = "wasm32")]
    fn render_menu_bar(&mut self, window_id: WidgetId, titles: &[String]) -> GuiResult<()> {
        let Some(window_el) = self.elements.get(&window_id).cloned() else {
            return Ok(());
        };
        let document = Self::document()?;
        let body = match self.window_bodies.get(&window_id) {
            Some(body) => body.clone(),
            None => {
                let body: web_sys::HtmlElement = document
                    .create_element("div")
                    .map_err(|e| GuiError::Backend(format!("create_element div failed: {:?}", e)))?
                    .dyn_into()
                    .map_err(|e| {
                        GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                    })?;
                body.set_class_name("ng-window-body");
                let style = body.style();
                let _ = style.set_property("position", "absolute");
                let _ = style.set_property("left", "0");
                let _ = style.set_property("right", "0");
                let _ = style.set_property("bottom", "0");
                let _ = style.set_property("top", &format!("{}px", MENU_BAR_HEIGHT));
                // Move every child the window already holds into the host.
                while let Some(child) = window_el.first_child() {
                    let _ = body.append_child(&child);
                }
                let _ = window_el.append_child(&body);
                self.window_bodies.insert(window_id, body.clone());
                body
            }
        };
        let _ = body;
        let bar = match window_el
            .query_selector(":scope > .ng-menubar")
            .ok()
            .flatten()
        {
            Some(bar) => bar,
            None => {
                let bar = document.create_element("nav").map_err(|e| {
                    GuiError::Backend(format!("create_element nav failed: {:?}", e))
                })?;
                bar.set_class_name("ng-menubar");
                let _ = bar.set_attribute("role", "menubar");
                let _ = window_el.prepend_with_node_1(&bar);
                bar
            }
        };
        bar.set_inner_html("");
        for title in titles {
            let item = document
                .create_element("span")
                .map_err(|e| GuiError::Backend(format!("create_element span failed: {:?}", e)))?;
            item.set_class_name("ng-menubar-item");
            let _ = item.set_attribute("role", "menuitem");
            let _ = item.set_attribute("aria-haspopup", "true");
            item.set_text_content(Some(title));
            let _ = bar.append_child(&item);
        }
        // Grow the window by the bar so the layout keeps its full content box.
        if let Some(&(_, _, w, h)) = self.layout_bounds.get(&window_id) {
            if w > 0 && h > 0 {
                let style = window_el.style();
                let _ = style.set_property("height", &format!("{}px", h + MENU_BAR_HEIGHT));
            }
        }
        Ok(())
    }

    fn css_rgb(color: Color) -> String {
        format!("rgb({}, {}, {})", color.r, color.g, color.b)
    }

    /// Applies one themed property to a live DOM element.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn apply_theme_override(element: &web_sys::HtmlElement, theme_override: &ThemeOverride) {
        let style = element.style();
        match theme_override {
            ThemeOverride::Background(color) => {
                let _ = style.set_property("background-color", &Self::css_rgb(*color));
            }
            ThemeOverride::Foreground(color) => {
                let _ = style.set_property("color", &Self::css_rgb(*color));
            }
            ThemeOverride::Padding(padding) => {
                let _ = style.set_property("padding", &format!("{}px", (*padding).max(0)));
            }
            ThemeOverride::FontSize(size) => {
                let clamped = size.max(0.0);
                let _ = style.set_property("font-size", &format!("{}pt", clamped));
                let _ = style.set_property("line-height", line_height_for_font_size_pt(clamped));
            }
        }
    }

    #[allow(dead_code)]
    fn render_tab_buttons(
        document: &web_sys::Document,
        header: &web_sys::HtmlElement,
        widget_id: WidgetId,
        items: &[String],
        selected_index: usize,
        event_queue: &Rc<RefCell<VecDeque<UiEvent>>>,
        closures: &mut EventClosures,
    ) -> GuiResult<()> {
        header.set_inner_html("");
        for (i, label) in items.iter().enumerate() {
            let btn = document
                .create_element("button")
                .map_err(|e| GuiError::Backend(format!("create_element button failed: {:?}", e)))?;
            btn.set_class_name("ng-tab-button");
            let _ = btn.set_attribute("type", "button");
            let _ = btn.set_attribute("role", "tab");
            let _ = btn.set_attribute("data-tab-index", &i.to_string());
            btn.set_text_content(Some(label));
            let html_btn: web_sys::HtmlElement = btn
                .dyn_into()
                .map_err(|e| GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e)))?;
            let style = html_btn.style();
            let _ = style.set_property("padding", "6px 12px");
            let _ = style.set_property("cursor", "pointer");
            let _ = style.set_property("border", "1px solid #ccc");
            let _ = style.set_property("border-bottom", "none");
            let _ = style.set_property(
                "background",
                if i == selected_index { "#fff" } else { "#eee" },
            );
            if i == selected_index {
                let _ = html_btn.set_attribute("aria-selected", "true");
            } else {
                let _ = html_btn.set_attribute("aria-selected", "false");
            }
            let queue = Rc::clone(event_queue);
            let item_label = label.clone();
            let closure =
                Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_e: web_sys::Event| {
                    queue.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected: Some(item_label.clone()),
                        index: Some(i),
                    });
                }));
            let _ = html_btn
                .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref());
            closures.entry(widget_id).or_default().push(closure);
            let _ = header.append_child(&html_btn);
        }
        Ok(())
    }

    #[cfg(all(feature = "widgets-canvas", target_arch = "wasm32"))]
    fn render_canvas_scene(ctx: &web_sys::CanvasRenderingContext2d, scene: &CanvasScene) {
        ctx.clear_rect(
            0.0,
            0.0,
            scene.logical_width as f64,
            scene.logical_height as f64,
        );
        for prim in &scene.primitives {
            match prim {
                CanvasPrimitive::Rect {
                    rect,
                    fill,
                    stroke,
                    stroke_width,
                } => {
                    if let Some(f) = fill {
                        ctx.set_fill_style_str(&format!("rgb({}, {}, {})", f.r, f.g, f.b));
                        ctx.fill_rect(
                            rect.x as f64,
                            rect.y as f64,
                            rect.width as f64,
                            rect.height as f64,
                        );
                    }
                    if let Some(s) = stroke {
                        ctx.set_stroke_style_str(&format!("rgb({}, {}, {})", s.r, s.g, s.b));
                        ctx.set_line_width(*stroke_width as f64);
                        ctx.stroke_rect(
                            rect.x as f64,
                            rect.y as f64,
                            rect.width as f64,
                            rect.height as f64,
                        );
                    }
                }
                CanvasPrimitive::Line {
                    from,
                    to,
                    color,
                    width,
                } => {
                    ctx.begin_path();
                    ctx.set_stroke_style_str(&format!(
                        "rgb({}, {}, {})",
                        color.r, color.g, color.b
                    ));
                    ctx.set_line_width(*width as f64);
                    ctx.move_to(from.0 as f64, from.1 as f64);
                    ctx.line_to(to.0 as f64, to.1 as f64);
                    ctx.stroke();
                }
                CanvasPrimitive::Text {
                    pos,
                    text,
                    color,
                    size,
                } => {
                    ctx.set_fill_style_str(&format!("rgb({}, {}, {})", color.r, color.g, color.b));
                    ctx.set_font(&format!("{}px sans-serif", size));
                    // `pos` is the text box's top-left, as on Win32, Cocoa
                    // and the TUI. Canvas `textBaseline = "top"` uses the em
                    // square, whose extra leading sat the glyphs too low in
                    // the WYSIWYG Welcome/Continue boxes. Draw from
                    // the alphabetic baseline, offset by the tight ink ascent,
                    // so the visible letters start at `pos.y`.
                    ctx.set_text_baseline("alphabetic");
                    // Same 0.8 em fallback GTK uses when font extents are
                    // unavailable; avoids the extra leading of baseline "top".
                    let ascent = *size as f64 * 0.8;
                    let _ = ctx.fill_text(text, pos.0 as f64, pos.1 as f64 + ascent);
                }
                CanvasPrimitive::Image { .. } => {}
            }
        }
    }

    #[cfg(all(feature = "widgets-canvas", target_arch = "wasm32"))]
    fn paint_demo_cube_to_canvas(canvas: &web_sys::HtmlCanvasElement) -> GuiResult<()> {
        let width = f64::from(canvas.width()).max(1.0);
        let height = f64::from(canvas.height()).max(1.0);

        let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
            return Ok(());
        };
        let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
            return Ok(());
        };
        // The cube is laid out from the backing-store size, so it already
        // fills every device pixel; drop any scene scale left on the context.
        let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);

        // Fill canvas surface background with white (matching Win32/Web canvas presentation),
        // eliminating transparent gutters where the window background shows through unpainted.
        ctx.set_fill_style_str("#ffffff");
        ctx.fill_rect(0.0, 0.0, width, height);

        // Shared far-to-near painter. Keep this on
        // `native_gui_core::project_demo_cube` so the Web, Win32, and GTK
        // fallback cubes stay aligned.
        for face in native_gui_core::project_demo_cube(width, height) {
            let (r, g, b) = face.color;
            ctx.set_fill_style_str(&format!("rgb({r}, {g}, {b})"));
            ctx.begin_path();
            ctx.move_to(face.points[0][0], face.points[0][1]);
            for point in &face.points[1..] {
                ctx.line_to(point[0], point[1]);
            }
            ctx.close_path();
            ctx.fill();
        }

        Ok(())
    }
}

/// Backing-store pixels for `css` CSS pixels on a display with `ratio`
/// device pixels per CSS pixel. A `<canvas>` whose backing store only
/// matches its CSS size is stretched by the browser on a high-DPI screen,
/// which blurs every line and letter drawn on it.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn canvas_backing_extent(css: u32, ratio: f64) -> u32 {
    let ratio = if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    };
    ((f64::from(css) * ratio).round() as u32).max(css.min(1))
}

/// The page's current device pixel ratio (1 when it cannot be read).
#[cfg(all(feature = "widgets-canvas", target_arch = "wasm32"))]
fn page_device_pixel_ratio() -> f64 {
    web_sys::window()
        .map(|window| window.device_pixel_ratio())
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .unwrap_or(1.0)
}

/// Sizes a scene canvas: `css_w` x `css_h` CSS pixels on the page, backed
/// by enough device pixels to stay sharp at the current device pixel ratio.
/// The ratio is remembered on the element so scene painting can scale its
/// logical coordinates to match.
#[cfg(all(feature = "widgets-canvas", target_arch = "wasm32"))]
fn size_canvas_backing(canvas: &web_sys::HtmlCanvasElement, css_w: u32, css_h: u32) {
    let ratio = page_device_pixel_ratio();
    canvas.set_width(canvas_backing_extent(css_w, ratio));
    canvas.set_height(canvas_backing_extent(css_h, ratio));
    let style = canvas.style();
    let _ = style.set_property("width", &format!("{css_w}px"));
    let _ = style.set_property("height", &format!("{css_h}px"));
    let _ = canvas.set_attribute("data-ng-pixel-ratio", &ratio.to_string());
}

/// Marks a canvas whose backing store holds pixels 1:1 (a `CanvasSurface`).
#[cfg(all(feature = "widgets-canvas", target_arch = "wasm32"))]
fn mark_canvas_unscaled(canvas: &web_sys::HtmlCanvasElement) {
    let _ = canvas.set_attribute("data-ng-pixel-ratio", "1");
}

/// The 2D context of a scene canvas with its transform set so scene
/// primitives, which are in logical (CSS) pixels, land on device pixels.
#[cfg(all(feature = "widgets-canvas", target_arch = "wasm32"))]
fn scene_context(canvas: &web_sys::HtmlCanvasElement) -> Option<web_sys::CanvasRenderingContext2d> {
    let ctx = canvas
        .get_context("2d")
        .ok()
        .flatten()?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .ok()?;
    let ratio = canvas
        .get_attribute("data-ng-pixel-ratio")
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .unwrap_or(1.0);
    let _ = ctx.set_transform(ratio, 0.0, 0.0, ratio, 0.0, 0.0);
    Some(ctx)
}

/// CSS `line-height` for a widget font override in points. Large headings
/// (`>= 18 pt`, such as `gui_example_browser`'s `24 pt` title in a `34 px` row)
/// use tight `1.05` leading so `'g'`/`'p'` descenders stay inside the box.
fn line_height_for_font_size_pt(size_pt: f32) -> &'static str {
    if size_pt >= 18.0 {
        "1.0"
    } else {
        "1.25"
    }
}

/// Applies the shared canonical Web UI typography inline so DOM rendering matches
/// CSS rules even in minimal harnesses without `web/index.html` (e.g. `wasm-pack test`).
#[cfg(target_arch = "wasm32")]
fn apply_base_typography(element: &web_sys::HtmlElement) {
    let style = element.style();
    let _ = style.set_property("font-family", WEB_UI_FONT_FAMILY);
    let _ = style.set_property("font-size", WEB_DEFAULT_FONT_SIZE_CSS);
    let _ = style.set_property("line-height", WEB_DEFAULT_LINE_HEIGHT);
}

/// Applies label wrapping CSS properties individually without clobbering existing
/// inline geometry or theme overrides (`font-size`, `line-height`, `color`, `width`).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn apply_label_wrap_styles(element: &web_sys::HtmlElement, wrap: LabelWrap) {
    let style = element.style();
    let current_class = element.class_name();
    let is_link = current_class.contains("ng-link-label");
    if wrap.is_wrapping() {
        let _ = style.set_property("white-space", "pre-wrap");
        let _ = style.set_property("overflow-wrap", "anywhere");
        let _ = style.set_property("flex-shrink", "1");
        let _ = style.set_property("overflow-x", "visible");
        let _ = style.set_property("overflow-y", "visible");
        let _ = style.remove_property("text-overflow");
        if is_link {
            element.set_class_name("ng-link-label ng-label-wrap");
        } else {
            element.set_class_name("ng-label ng-label-wrap");
        }
    } else {
        let _ = style.set_property("white-space", "pre");
        let _ = style.remove_property("overflow-wrap");
        let _ = style.set_property("flex-shrink", "0");
        let _ = style.set_property("overflow-x", "clip");
        let _ = style.set_property("overflow-y", "visible");
        let _ = style.remove_property("text-overflow");
        if is_link {
            element.set_class_name("ng-link-label");
        } else {
            element.set_class_name("ng-label");
        }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(any(target_arch = "wasm32", test))]
fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

#[cfg(any(target_arch = "wasm32", test))]
fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

#[cfg(any(target_arch = "wasm32", test))]
fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width as usize * 4 + 1) * height as usize);
    let row_bytes = width as usize * 4;
    for y in 0..height as usize {
        raw.push(0); // filter 0 (None)
        let start = y * row_bytes;
        let end = (start + row_bytes).min(rgba.len());
        raw.extend_from_slice(&rgba[start..end]);
        if end - start < row_bytes {
            raw.resize(raw.len() + row_bytes - (end - start), 0);
        }
    }
    let mut zlib = Vec::with_capacity(raw.len() + 16);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut offset = 0usize;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65535);
        let is_last = offset + len >= raw.len();
        zlib.push(u8::from(is_last));
        let n = len as u16;
        zlib.extend_from_slice(&n.to_le_bytes());
        zlib.extend_from_slice(&(!n).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &zlib);
    push_png_chunk(&mut png, b"IEND", &[]);
    png
}

#[cfg(any(target_arch = "wasm32", test))]
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn sync_listbox_row_selection(el: &web_sys::HtmlElement, selected: Option<usize>) {
    let children = el.children();
    for i in 0..children.length() {
        let Some(node) = children.item(i) else {
            continue;
        };
        let Ok(row) = node.dyn_into::<web_sys::HtmlElement>() else {
            continue;
        };
        let is_selected = selected == Some(i as usize);
        let _ = row.set_attribute("aria-selected", if is_selected { "true" } else { "false" });
        let style = row.style();
        if is_selected {
            let _ = style.set_property("background-color", "#0969da");
            let _ = style.set_property("color", "#ffffff");
        } else {
            let _ = style.remove_property("background-color");
            let _ = style.remove_property("color");
        }
    }
}

/// Populates `<option>` items inside a `DataList`, `ListView`, or `MultiSelect` `<select>`
/// with explicit 20 px row metrics so 210 px viewports show 10 integer rows cleanly.
#[cfg(target_arch = "wasm32")]
fn populate_select_options(
    document: &web_sys::Document,
    target: &web_sys::HtmlElement,
    items: &[String],
) -> GuiResult<()> {
    for item in items {
        let opt = document
            .create_element("option")
            .map_err(|e| GuiError::Backend(format!("create_element option failed: {:?}", e)))?;
        let _ = opt.set_attribute("value", item);
        opt.set_text_content(Some(item));
        if let Ok(opt_html) = opt.clone().dyn_into::<web_sys::HtmlElement>() {
            let opt_style = opt_html.style();
            let _ = opt_style.set_property("box-sizing", "border-box");
            let _ = opt_style.set_property("height", "20px");
            let _ = opt_style.set_property("line-height", "20px");
            let _ = opt_style.set_property("padding", "0 6px");
            let _ = opt_style.set_property("font-size", WEB_DEFAULT_FONT_SIZE_CSS);
        }
        let _ = target.append_child(&opt);
    }
    Ok(())
}

/// Computed pixel rectangle `(x, y, width, height)` for a pane or sash.
#[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
pub(crate) type SplitRect = (i32, i32, i32, i32);

/// Computed pane and divider sash rectangles for a [`WidgetKind::SplitPane`].
#[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SplitPaneGeometry {
    pub(crate) first: SplitRect,
    pub(crate) sash: SplitRect,
    pub(crate) second: SplitRect,
}

/// Computes `(first, sash, second)` `(x, y, width, height)` rectangles relative
/// to a [`WidgetKind::SplitPane`] container, reserving `sash_px` between panes.
#[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
pub(crate) fn compute_split_pane_geometry(
    width: i32,
    height: i32,
    direction: ContainerDirection,
    ratio: u8,
    sash_px: i32,
) -> SplitPaneGeometry {
    let w = width.max(2);
    let h = height.max(2);
    let pct = i32::from(ratio.min(100));
    match direction {
        ContainerDirection::Horizontal => {
            let sash_w = sash_px.max(0).min((w - 2).max(0));
            let avail = (w - sash_w).max(2);
            let first_w = ((avail * pct) / 100).clamp(1, (avail - 1).max(1));
            let second_w = (w - sash_w - first_w).max(1);
            SplitPaneGeometry {
                first: (0, 0, first_w, h),
                sash: (first_w, 0, sash_w, h),
                second: (first_w + sash_w, 0, second_w, h),
            }
        }
        ContainerDirection::Vertical => {
            let sash_h = sash_px.max(0).min((h - 2).max(0));
            let avail = (h - sash_h).max(2);
            let first_h = ((avail * pct) / 100).clamp(1, (avail - 1).max(1));
            let second_h = (h - sash_h - first_h).max(1);
            SplitPaneGeometry {
                first: (0, 0, w, first_h),
                sash: (0, first_h, w, sash_h),
                second: (0, first_h + sash_h, w, second_h),
            }
        }
    }
}

impl WebBackend {
    fn widget_font_size_pt(&self, widget_id: WidgetId) -> Option<f32> {
        if let Some(font) = self.widget_fonts.get(&widget_id) {
            if font.size_pt > 0.0 {
                return Some(font.size_pt);
            }
        }
        self.widget_theme_overrides
            .get(&widget_id)?
            .iter()
            .rev()
            .find_map(|item| match item {
                ThemeOverride::FontSize(size) if *size > 0.0 => Some(*size),
                _ => None,
            })
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn stock_icon_png_data_url(role: IconRole, mode: ThemeMode) -> String {
        let icon = native_gui_core::artprov::render_stock_icon(role, IconSize::Small, mode, 1);
        let png = encode_rgba_png(icon.width, icon.height, &icon.pixels);
        format!("data:image/png;base64,{}", encode_base64(&png))
    }

    #[cfg(target_arch = "wasm32")]
    fn apply_font_descriptor_to_element(el: &web_sys::HtmlElement, descriptor: &FontDescriptor) {
        let style = el.style();
        let escaped = descriptor.family.replace('"', "");
        let lower = descriptor.family.to_ascii_lowercase();
        let family_css = if descriptor.family.eq_ignore_ascii_case("monospace")
            || lower.contains("mono")
            || lower.contains("courier")
            || lower.contains("consolas")
        {
            format!(r#""{escaped}", monospace"#)
        } else {
            format!(r#""{escaped}", "Liberation Sans", Arial, sans-serif"#)
        };
        let weight = match descriptor.weight {
            FontWeight::Thin => "100",
            FontWeight::Light => "300",
            FontWeight::Regular => "400",
            FontWeight::Medium => "500",
            FontWeight::Semibold => "600",
            FontWeight::Bold => "700",
            FontWeight::Black => "900",
        };
        let slant = if descriptor.italic {
            "italic"
        } else {
            "normal"
        };
        let _ = style.set_property("font-family", &family_css);
        let _ = style.set_property("font-size", &format!("{}pt", descriptor.size_pt));
        let _ = style.set_property(
            "line-height",
            line_height_for_font_size_pt(descriptor.size_pt),
        );
        let _ = style.set_property("font-weight", weight);
        let _ = style.set_property("font-style", slant);
    }

    fn scale_measured_size_for_font(
        size: native_gui_core::layout::Size<f32>,
        font_size_pt: Option<f32>,
    ) -> native_gui_core::layout::Size<f32> {
        let Some(pt) = font_size_pt.filter(|s| *s > 0.0) else {
            return size;
        };
        let px = pt * (96.0 / 72.0);
        let scale = px / 14.0;
        let line_factor: f32 = line_height_for_font_size_pt(pt).parse().unwrap_or(1.25);
        let min_line_h = (px * line_factor).ceil().max(20.0);
        let scaled_h = if size.height <= 22.0 {
            min_line_h
        } else {
            (size.height * scale * (line_factor / 1.42857)).max(min_line_h)
        };
        native_gui_core::layout::Size::new(size.width * scale, scaled_h)
    }

    #[cfg(target_arch = "wasm32")]
    fn sync_web_list_dom(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(kind) = self.widget_kinds.get(&widget_id).copied() else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let Some(current_el) = self.elements.get(&widget_id).cloned() else {
            return Ok(());
        };
        let document = Self::document()?;
        let items = self.list_items.get(&widget_id).cloned().unwrap_or_default();
        let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
        let has_icons = icons.iter().any(Option::is_some);
        let selected = self.selected_indices.get(&widget_id).copied();
        let mode = self
            .theme
            .as_ref()
            .map(|t| t.mode)
            .unwrap_or(ThemeMode::Light);

        if has_icons {
            let list_el = if current_el.dyn_ref::<web_sys::HtmlSelectElement>().is_some() {
                let div = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                div.set_class_name(&current_el.class_name());
                let _ = div.set_attribute("role", "listbox");
                let _ = div.set_attribute("tabindex", "0");
                let div_html: web_sys::HtmlElement = div.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                div_html
                    .style()
                    .set_css_text(&current_el.style().css_text());
                if let Some(parent) = current_el.parent_node() {
                    let _ = parent.replace_child(&div_html, &current_el);
                }
                self.elements.insert(widget_id, div_html.clone());
                div_html
            } else {
                let _ = current_el.set_attribute("role", "listbox");
                current_el
            };

            self.row_closures.remove(&widget_id);
            list_el.set_inner_html("");
            for (idx, item) in items.iter().enumerate() {
                let row = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element option row failed: {:?}", e))
                })?;
                let _ = row.set_attribute("role", "option");
                let _ = row.set_attribute("data-value", item);
                let row_html: web_sys::HtmlElement = row.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let row_style = row_html.style();
                let _ = row_style.set_property("display", "flex");
                let _ = row_style.set_property("align-items", "center");
                let _ = row_style.set_property("gap", "6px");
                let _ = row_style.set_property("height", "20px");
                let _ = row_style.set_property("line-height", "20px");
                let _ = row_style.set_property("padding", "0 6px");
                let _ = row_style.set_property("box-sizing", "border-box");
                let _ = row_style.set_property("cursor", "default");
                let _ = row_style.set_property("white-space", "nowrap");

                if let Some(role) = icons.get(idx).copied().flatten() {
                    let img = document.create_element("img").map_err(|e| {
                        GuiError::Backend(format!("create_element img failed: {:?}", e))
                    })?;
                    let _ = img.set_attribute("width", "16");
                    let _ = img.set_attribute("height", "16");
                    let _ = img.set_attribute("alt", "");
                    let _ = img.set_attribute("src", &Self::stock_icon_png_data_url(role, mode));
                    if let Ok(img_html) = img.clone().dyn_into::<web_sys::HtmlElement>() {
                        let s = img_html.style();
                        let _ = s.set_property("width", "16px");
                        let _ = s.set_property("height", "16px");
                        let _ = s.set_property("flex", "0 0 16px");
                        let _ = s.set_property("display", "block");
                    }
                    let _ = row_html.append_child(&img);
                }

                let span = document.create_element("span").map_err(|e| {
                    GuiError::Backend(format!("create_element span failed: {:?}", e))
                })?;
                span.set_text_content(Some(item));
                if let Ok(span_html) = span.clone().dyn_into::<web_sys::HtmlElement>() {
                    let s = span_html.style();
                    let _ = s.set_property("overflow", "hidden");
                    let _ = s.set_property("text-overflow", "ellipsis");
                }
                let _ = row_html.append_child(&span);

                let queue = Rc::clone(&self.event_queue);
                let list_clone = list_el.clone();
                let item_text = item.clone();
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_e: web_sys::Event| {
                        sync_listbox_row_selection(&list_clone, Some(idx));
                        queue.borrow_mut().push_back(UiEvent::SelectionChanged {
                            widget_id,
                            selected: Some(item_text.clone()),
                            index: Some(idx),
                        });
                    },
                ));
                let _ = row_html
                    .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref());
                self.row_closures.entry(widget_id).or_default().push(closure);
                let _ = list_el.append_child(&row_html);
            }
            sync_listbox_row_selection(&list_el, selected);
            return Ok(());
        }

        let select_el = if current_el.dyn_ref::<web_sys::HtmlSelectElement>().is_none() {
            let sel = document
                .create_element("select")
                .map_err(|e| GuiError::Backend(format!("create_element select failed: {:?}", e)))?;
            let class_name = if kind == WidgetKind::ListView {
                "ng-list-view"
            } else {
                "ng-data-list"
            };
            sel.set_class_name(class_name);
            let _ = sel.set_attribute("size", "8");
            let sel_html: web_sys::HtmlElement = sel
                .dyn_into()
                .map_err(|e| GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e)))?;
            sel_html
                .style()
                .set_css_text(&current_el.style().css_text());
            if let Some(parent) = current_el.parent_node() {
                let _ = parent.replace_child(&sel_html, &current_el);
            }
            self.closures.remove(&widget_id);
            if let Ok(select_node) = sel_html.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                let queue = Rc::clone(&self.event_queue);
                let select_clone = select_node.clone();
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_e: web_sys::Event| {
                        let idx = select_clone.selected_index();
                        let (index, selected) = if idx >= 0 {
                            (Some(idx as usize), Some(select_clone.value()))
                        } else {
                            (None, None)
                        };
                        queue.borrow_mut().push_back(UiEvent::SelectionChanged {
                            widget_id,
                            selected,
                            index,
                        });
                    },
                ));
                let _ = sel_html
                    .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref());
                self.closures.entry(widget_id).or_default().push(closure);
            }
            self.elements.insert(widget_id, sel_html.clone());
            sel_html
        } else {
            current_el
        };

        select_el.set_inner_html("");
        populate_select_options(&document, &select_el, &items)?;
        if let Some(idx) = selected {
            if let Ok(select_node) = select_el.dyn_into::<web_sys::HtmlSelectElement>() {
                select_node.set_selected_index(idx as i32);
            }
        }
        Ok(())
    }

    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    fn is_split_pane_child(&self, widget_id: WidgetId) -> bool {
        self.split_parents.contains_key(&widget_id)
    }

    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    fn record_split_child(&mut self, parent: WidgetId, child: WidgetId) {
        self.split_parents.insert(child, parent);
        let children = self.split_children.entry(parent).or_default();
        if !children.contains(&child) {
            children.push(child);
        }
    }

    /// Recomputes pane and sash bounds for `split_id` when two panes and
    /// positive container bounds are available.
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    fn reflow_split_pane(&mut self, split_id: WidgetId) {
        let Some((c1, c2)) = self
            .split_children
            .get(&split_id)
            .filter(|children| children.len() >= 2)
            .map(|children| (children[0], children[1]))
        else {
            #[cfg(all(target_arch = "wasm32", feature = "widgets-containers"))]
            if let Some(sash) = self.split_sashes.get(&split_id) {
                let _ = sash.style().set_property("display", "none");
            }
            return;
        };
        let Some((_, _, split_w, split_h)) = self.layout_bounds.get(&split_id).copied() else {
            return;
        };
        if split_w <= 0 || split_h <= 0 {
            #[cfg(all(target_arch = "wasm32", feature = "widgets-containers"))]
            if let Some(sash) = self.split_sashes.get(&split_id) {
                let _ = sash.style().set_property("display", "none");
            }
            return;
        }
        let dir = self
            .containers
            .get(&split_id)
            .map(|c| c.direction)
            .unwrap_or(ContainerDirection::Horizontal);
        let ratio = self.split_ratios.get(&split_id).copied().unwrap_or(50);
        let SplitPaneGeometry {
            first: (x1, y1, w1, h1),
            sash: (sx, sy, sw, sh),
            second: (x2, y2, w2, h2),
        } = compute_split_pane_geometry(split_w, split_h, dir, ratio, SPLIT_SASH_PX);
        if c1 != split_id && c2 != split_id {
            let _ = self.set_position(c1, x1, y1);
            let _ = self.set_size(c1, w1, h1);
            let _ = self.set_position(c2, x2, y2);
            let _ = self.set_size(c2, w2, h2);
        }
        #[cfg(all(target_arch = "wasm32", feature = "widgets-containers"))]
        if let Some(sash) = self.split_sashes.get(&split_id) {
            let sash_style = sash.style();
            let orientation = match dir {
                ContainerDirection::Horizontal => "vertical",
                ContainerDirection::Vertical => "horizontal",
            };
            let _ = sash.set_attribute("aria-orientation", orientation);
            let _ = sash.remove_attribute("aria-hidden");
            let _ = sash_style.set_property("display", "flex");
            let _ = sash_style.set_property("position", "absolute");
            let _ = sash_style.set_property("left", &format!("{}px", sx));
            let _ = sash_style.set_property("top", &format!("{}px", sy));
            let _ = sash_style.set_property("width", &format!("{}px", sw));
            let _ = sash_style.set_property("height", &format!("{}px", sh));
            let _ = sash_style.remove_property("border");
            match dir {
                ContainerDirection::Horizontal => {
                    let _ = sash_style.set_property("border-left", "1px solid #d0d7de");
                    let _ = sash_style.set_property("border-right", "1px solid #d0d7de");
                    let _ = sash_style.remove_property("border-top");
                    let _ = sash_style.remove_property("border-bottom");
                }
                ContainerDirection::Vertical => {
                    let _ = sash_style.set_property("border-top", "1px solid #d0d7de");
                    let _ = sash_style.set_property("border-bottom", "1px solid #d0d7de");
                    let _ = sash_style.remove_property("border-left");
                    let _ = sash_style.remove_property("border-right");
                }
            }
        }
        #[cfg(not(all(target_arch = "wasm32", feature = "widgets-containers")))]
        let _ = (sx, sy, sw, sh);
    }
}

/// Picks a black or white CSS color that stays readable on `background`.
fn readable_css_foreground(background: Color) -> &'static str {
    let lum =
        0.299 * background.r as f32 + 0.587 * background.g as f32 + 0.114 * background.b as f32;
    if lum > 150.0 {
        "#1a1a1a"
    } else {
        "#f0f0f0"
    }
}

/// Parses a hex color string like `"#ff8000"` or `"ff8000"` into RGB channels.
pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some((r, g, b))
    } else {
        None
    }
}

impl Default for WebBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl TextMeasure for WebBackend {
    fn measure_text(
        &self,
        widget_id: WidgetId,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        let text = self.widget_text_or_fallback(widget_id)?;
        // A checkbox or radio button draws its 13 px box and a gap
        // left of the text. Measuring the text alone gave the layout a box
        // exactly as wide as the words, so the label wrapped its last word.
        let chrome = self.choice_chrome_width(widget_id);
        let font_size_pt = self.widget_font_size_pt(widget_id);
        let wrap = self
            .label_wraps
            .get(&widget_id)
            .copied()
            .unwrap_or(LabelWrap::None);
        let known_dimensions = native_gui_core::layout::Size::new(
            known_dimensions.width.map(|w| (w - chrome).max(0.0)),
            known_dimensions.height,
        );
        // Nowrap labels keep their natural width so a heading cannot wrap
        // its last word into the next row.
        let available_space = if wrap.is_wrapping() {
            native_gui_core::layout::Size::new(
                match available_space.width {
                    native_gui_core::layout::AvailableSpace::Definite(w) => {
                        native_gui_core::layout::AvailableSpace::Definite((w - chrome).max(0.0))
                    }
                    other => other,
                },
                available_space.height,
            )
        } else {
            native_gui_core::layout::Size::new(
                native_gui_core::layout::AvailableSpace::MaxContent,
                available_space.height,
            )
        };
        let with_chrome = |size: native_gui_core::layout::Size<f32>| {
            if chrome > 0.0 {
                native_gui_core::layout::Size::new(size.width + chrome, size.height.max(20.0))
            } else {
                size
            }
        };

        #[cfg(target_arch = "wasm32")]
        {
            if let Some(measured) = self.measure_dom_text_with_font(
                &text,
                known_dimensions,
                available_space,
                font_size_pt,
            ) {
                return Some(with_chrome(measured));
            }
        }

        let intrinsic = Self::measure_text_intrinsic(&text, known_dimensions, available_space);
        let scaled = Self::scale_measured_size_for_font(intrinsic, font_size_pt);
        Some(with_chrome(scaled))
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_list_scroll_top_now(el: &web_sys::HtmlElement, index: usize) {
    if index == 0 {
        el.set_scroll_top(0);
        return;
    }
    if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
        if let Some(node) = select.options().item(index as u32) {
            if let Ok(opt) = node.dyn_into::<web_sys::HtmlElement>() {
                el.set_scroll_top(opt.offset_top());
                return;
            }
        }
    } else if let Some(node) = el.children().item(index as u32) {
        if let Ok(row) = node.dyn_into::<web_sys::HtmlElement>() {
            el.set_scroll_top(row.offset_top());
            return;
        }
    }
    el.set_scroll_top(0);
}

/// `set_selected_index` and the first layout can snap a `<select size>` to the
/// selected option. Re-apply after this frame and the next so `scroll_to_row`
/// sticks once the list has a viewport.
#[cfg(target_arch = "wasm32")]
fn apply_list_scroll_top(el: &web_sys::HtmlElement, index: usize) {
    apply_list_scroll_top_now(el, index);
    let Some(window) = web_sys::window() else {
        return;
    };
    let el_frame = el.clone();
    let first = Closure::once_into_js(move || {
        apply_list_scroll_top_now(&el_frame, index);
        if let Some(window) = web_sys::window() {
            let el_next = el_frame.clone();
            let second = Closure::once_into_js(move || {
                apply_list_scroll_top_now(&el_next, index);
            });
            let _ = window.request_animation_frame(second.unchecked_ref());
        }
    });
    let _ = window.request_animation_frame(first.unchecked_ref());
}

#[cfg(target_arch = "wasm32")]
fn list_visible_anchor_index(el: &web_sys::HtmlElement) -> usize {
    let top = el.scroll_top().max(0);
    if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
        if let Some(node) = select.options().item(0) {
            if let Ok(opt) = node.dyn_into::<web_sys::HtmlElement>() {
                let height = opt.offset_height().max(1);
                return (top / height) as usize;
            }
        }
    } else if let Some(node) = el.children().item(0) {
        if let Ok(row) = node.dyn_into::<web_sys::HtmlElement>() {
            let height = row.offset_height().max(1);
            return (top / height) as usize;
        }
    }
    0
}

impl Backend for WebBackend {
    type NativeHandle = usize;

    fn backend_name(&self) -> &'static str {
        "web"
    }

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        match spec.kind {
            WidgetKind::Window
            | WidgetKind::Container
            | WidgetKind::Label
            | WidgetKind::Button
            | WidgetKind::Toolbar => {}
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput
            | WidgetKind::TextArea
            | WidgetKind::LinkLabel
            | WidgetKind::RichText => {}
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog
            | WidgetKind::ColorDialog
            | WidgetKind::Calendar
            | WidgetKind::DatePicker
            | WidgetKind::FontDialog => {}
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox
            | WidgetKind::Separator
            | WidgetKind::Tabs
            | WidgetKind::SplitPane
            | WidgetKind::AlertDialog => {}
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView
            | WidgetKind::DataList
            | WidgetKind::DataGrid
            | WidgetKind::TreeView => {}
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox
            | WidgetKind::RadioButton
            | WidgetKind::ComboBox
            | WidgetKind::MultiSelect => {}
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider | WidgetKind::ProgressBar | WidgetKind::SpinBox => {}
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas
            | WidgetKind::VulkanCanvas
            | WidgetKind::MetalCanvas
            | WidgetKind::GpuCanvas => {}
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => {}
            _ => {
                return Err(GuiError::UnsupportedWidget(
                    "WidgetKind not yet implemented in native-gui-web",
                ));
            }
        }

        let document = Self::document()?;
        let el = match spec.kind {
            WidgetKind::Window => {
                let el = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                el.set_class_name("ng-window");
                let _ = el.set_attribute("role", "application");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("position", "relative");
                let _ = style.set_property("box-sizing", "border-box");
                #[cfg(target_arch = "wasm32")]
                apply_base_typography(&html_el);
                if let Some((width, height)) = spec.size {
                    let _ = style.set_property("width", &format!("{}px", width));
                    let _ = style.set_property("height", &format!("{}px", height));
                }
                if let Some(body) = document.body() {
                    let _ = body.append_child(&html_el);
                }
                self.attach_window_resize_listener(spec.id);
                html_el
            }
            WidgetKind::Container => {
                let el = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                el.set_class_name("ng-container");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                // Owned layout writes absolute left/top for every
                // child, so each flow parent is its own containing block.
                // Without this, absolute children escape nested containers
                // and anchor to the root Window instead.
                let _ = style.set_property("position", "relative");
                let _ = style.set_property("display", "flex");
                let _ = style.set_property("box-sizing", "border-box");
                let dir = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                match dir {
                    ContainerDirection::Horizontal => {
                        let _ = style.set_property("flex-direction", "row");
                    }
                    ContainerDirection::Vertical => {
                        let _ = style.set_property("flex-direction", "column");
                    }
                }
                if let Some(gap) = spec.container_gap {
                    let _ = style.set_property("gap", &format!("{}px", gap));
                }
                if let Some(padding) = spec.container_padding {
                    let _ = style.set_property("padding", &format!("{}px", padding));
                }
                if spec.container_scroll_vertical || spec.container_scroll_horizontal {
                    let overflow_y = if spec.container_scroll_vertical {
                        "auto"
                    } else {
                        "hidden"
                    };
                    let overflow_x = if spec.container_scroll_horizontal {
                        "auto"
                    } else {
                        "hidden"
                    };
                    let _ = style.set_property("overflow-y", overflow_y);
                    let _ = style.set_property("overflow-x", overflow_x);
                }
                self.containers.insert(
                    spec.id,
                    ContainerConfig {
                        direction: dir,
                        gap: spec.container_gap.unwrap_or(0),
                        padding: [
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                        ],
                        scroll_vertical: spec.container_scroll_vertical,
                        scroll_horizontal: spec.container_scroll_horizontal,
                    },
                );
                html_el
            }
            WidgetKind::Label => {
                let el = document.create_element("span").map_err(|e| {
                    GuiError::Backend(format!("create_element span failed: {:?}", e))
                })?;
                el.set_class_name("ng-label");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                #[cfg(target_arch = "wasm32")]
                apply_base_typography(&html_el);
                // Default LabelWrap::None must not wrap into the next row.
                // `pre` keeps explicit line breaks without
                // wrapping long lines. Wrapping modes add .ng-label-wrap.
                apply_label_wrap_styles(&html_el, spec.label_wrap);
                self.label_wraps.insert(spec.id, spec.label_wrap);
                if let Some(text) = &spec.text {
                    html_el.set_text_content(Some(text));
                }
                html_el
            }
            WidgetKind::Button => {
                let el = document.create_element("button").map_err(|e| {
                    GuiError::Backend(format!("create_element button failed: {:?}", e))
                })?;
                el.set_class_name("ng-button");
                let _ = el.set_attribute("type", "button");
                let _ = el.set_attribute(
                    "style",
                    "white-space: nowrap; align-self: flex-start; box-sizing: border-box;",
                );
                if let Some(text) = &spec.text {
                    el.set_text_content(Some(text));
                }
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let queue = Rc::clone(&self.event_queue);
                let widget_id = spec.id;
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_e: web_sys::Event| {
                        queue.borrow_mut().push_back(UiEvent::Clicked { widget_id });
                    },
                ));
                let _ = html_el
                    .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref());
                self.closures.entry(spec.id).or_default().push(closure);
                html_el
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => {
                let el = document.create_element("input").map_err(|e| {
                    GuiError::Backend(format!("create_element input failed: {:?}", e))
                })?;
                el.set_class_name("ng-text-input");
                let _ = el.set_attribute("type", "text");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                if let Ok(input) = html_el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                    if let Some(text) = &spec.text {
                        input.set_value(text);
                    }
                    if let Some(placeholder) = &spec.placeholder_text {
                        input.set_placeholder(placeholder);
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let input_clone = input.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let text = input_clone.value();
                            queue
                                .borrow_mut()
                                .push_back(UiEvent::TextChanged { widget_id, text });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "input",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea => {
                let el = document.create_element("textarea").map_err(|e| {
                    GuiError::Backend(format!("create_element textarea failed: {:?}", e))
                })?;
                el.set_class_name("ng-text-area");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                if let Ok(area) = html_el.clone().dyn_into::<web_sys::HtmlTextAreaElement>() {
                    if let Some(text) = &spec.text {
                        area.set_value(text);
                    }
                    if let Some(placeholder) = &spec.placeholder_text {
                        area.set_placeholder(placeholder);
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let area_clone = area.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let text = area_clone.value();
                            queue
                                .borrow_mut()
                                .push_back(UiEvent::TextChanged { widget_id, text });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "input",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox => {
                let label_el = document.create_element("label").map_err(|e| {
                    GuiError::Backend(format!("create_element label failed: {:?}", e))
                })?;
                label_el.set_class_name("ng-checkbox");
                let input_el = document.create_element("input").map_err(|e| {
                    GuiError::Backend(format!("create_element input checkbox failed: {:?}", e))
                })?;
                input_el.set_class_name("ng-checkbox-input");
                let _ = input_el.set_attribute("type", "checkbox");

                let text_span = document.create_element("span").map_err(|e| {
                    GuiError::Backend(format!("create_element span failed: {:?}", e))
                })?;
                text_span.set_class_name("ng-checkbox-label");
                if let Some(text) = &spec.text {
                    text_span.set_text_content(Some(text));
                }

                let _ = label_el.append_child(&input_el);
                let _ = label_el.append_child(&text_span);

                let html_el: web_sys::HtmlElement = label_el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("display", "inline-flex");
                let _ = style.set_property("align-items", "center");
                let _ = style.set_property("gap", "6px");
                let _ = style.set_property("cursor", "pointer");
                let _ = style.set_property("user-select", "none");

                if let Ok(input) = input_el.dyn_into::<web_sys::HtmlInputElement>() {
                    if let Some(checked) = spec.checked {
                        input.set_checked(checked);
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let input_clone = input.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let checked = input_clone.checked();
                            queue
                                .borrow_mut()
                                .push_back(UiEvent::Toggled { widget_id, checked });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton => {
                let label_el = document.create_element("label").map_err(|e| {
                    GuiError::Backend(format!("create_element label failed: {:?}", e))
                })?;
                label_el.set_class_name("ng-radio-button");
                let input_el = document.create_element("input").map_err(|e| {
                    GuiError::Backend(format!("create_element input radio failed: {:?}", e))
                })?;
                input_el.set_class_name("ng-radio-input");
                let _ = input_el.set_attribute("type", "radio");
                let group_name = Self::resolve_radio_group_name(
                    spec.id,
                    spec.parent,
                    spec.group_name.as_deref(),
                );
                let _ = input_el.set_attribute("name", &group_name);
                self.radio_groups.insert(spec.id, group_name.clone());
                self.group_members
                    .entry(group_name)
                    .or_default()
                    .push(spec.id);

                let text_span = document.create_element("span").map_err(|e| {
                    GuiError::Backend(format!("create_element span failed: {:?}", e))
                })?;
                text_span.set_class_name("ng-radio-label");
                if let Some(text) = &spec.text {
                    text_span.set_text_content(Some(text));
                }

                let _ = label_el.append_child(&input_el);
                let _ = label_el.append_child(&text_span);

                let html_el: web_sys::HtmlElement = label_el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("display", "inline-flex");
                let _ = style.set_property("align-items", "center");
                let _ = style.set_property("gap", "6px");
                let _ = style.set_property("cursor", "pointer");
                let _ = style.set_property("user-select", "none");

                if let Ok(input) = input_el.dyn_into::<web_sys::HtmlInputElement>() {
                    if let Some(checked) = spec.checked {
                        input.set_checked(checked);
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let input_clone = input.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let checked = input_clone.checked();
                            queue
                                .borrow_mut()
                                .push_back(UiEvent::Toggled { widget_id, checked });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider => {
                let el = document.create_element("input").map_err(|e| {
                    GuiError::Backend(format!("create_element slider failed: {:?}", e))
                })?;
                el.set_class_name("ng-slider");
                let _ = el.set_attribute("type", "range");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                if let Ok(input) = html_el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                    if let Some((min, max)) = spec.range {
                        input.set_min(&min.to_string());
                        input.set_max(&max.to_string());
                    }
                    if let Some(step) = spec.step {
                        input.set_step(&step.to_string());
                    }
                    if let Some(val) = spec.value {
                        input.set_value(&val.to_string());
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let input_clone = input.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let value = input_clone.value().parse::<i32>().unwrap_or(0);
                            queue
                                .borrow_mut()
                                .push_back(UiEvent::ValueChanged { widget_id, value });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "input",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar => {
                let el = document.create_element("progress").map_err(|e| {
                    GuiError::Backend(format!("create_element progress failed: {:?}", e))
                })?;
                el.set_class_name("ng-progress-bar");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                if let Ok(progress) = html_el.clone().dyn_into::<web_sys::HtmlProgressElement>() {
                    if let Some((_, max)) = spec.range {
                        progress.set_max(max as f64);
                    } else {
                        progress.set_max(100.0);
                    }
                    if let Some(val) = spec.value {
                        progress.set_value(val as f64);
                    } else if let Some(text) = &spec.text {
                        if let Ok(val) = text.trim().trim_end_matches('%').parse::<f64>() {
                            progress.set_value(val);
                        }
                    }
                }
                html_el
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => {
                let el = document.create_element("fieldset").map_err(|e| {
                    GuiError::Backend(format!("create_element fieldset failed: {:?}", e))
                })?;
                el.set_class_name("ng-group-box");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                // GroupBox children are positioned by owned layout,
                // so the fieldset is an explicit containing block.
                let _ = style.set_property("position", "relative");
                let _ = style.set_property("display", "flex");
                let _ = style.set_property("box-sizing", "border-box");
                let dir = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                match dir {
                    ContainerDirection::Horizontal => {
                        let _ = style.set_property("flex-direction", "row");
                    }
                    ContainerDirection::Vertical => {
                        let _ = style.set_property("flex-direction", "column");
                    }
                }
                if let Some(gap) = spec.container_gap {
                    let _ = style.set_property("gap", &format!("{}px", gap));
                }
                if let Some(padding) = spec.container_padding {
                    let _ = style.set_property("padding", &format!("{}px", padding));
                }
                if let Some(text) = &spec.text {
                    let legend = document.create_element("legend").map_err(|e| {
                        GuiError::Backend(format!("create_element legend failed: {:?}", e))
                    })?;
                    legend.set_class_name("ng-group-box-legend");
                    legend.set_text_content(Some(text));
                    let _ = html_el.append_child(&legend);
                }
                self.containers.insert(
                    spec.id,
                    ContainerConfig {
                        direction: dir,
                        gap: spec.container_gap.unwrap_or(0),
                        padding: [
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                        ],
                        scroll_vertical: spec.container_scroll_vertical,
                        scroll_horizontal: spec.container_scroll_horizontal,
                    },
                );
                html_el
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => {
                let el = document
                    .create_element("hr")
                    .map_err(|e| GuiError::Backend(format!("create_element hr failed: {:?}", e)))?;
                el.set_class_name("ng-separator");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("margin", "0");
                let _ = style.set_property("border", "none");
                let _ = style.set_property("border-top", "1px solid #ccc");
                let _ = style.set_property("width", "100%");
                let _ = style.set_property("box-sizing", "border-box");
                html_el
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                let el = document
                    .create_element("a")
                    .map_err(|e| GuiError::Backend(format!("create_element a failed: {:?}", e)))?;
                el.set_class_name("ng-link-label");
                let _ = el.set_attribute("target", "_blank");
                if let Some(url) = &spec.link_url {
                    let _ = el.set_attribute("href", url);
                    self.link_urls.insert(spec.id, url.clone());
                } else {
                    let _ = el.set_attribute("href", "#");
                }
                if let Some(text) = &spec.text {
                    el.set_text_content(Some(text));
                }
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                #[cfg(target_arch = "wasm32")]
                apply_base_typography(&html_el);
                let _ = style.set_property("cursor", "pointer");
                let _ = style.set_property("text-decoration", "underline");
                let queue = Rc::clone(&self.event_queue);
                let widget_id = spec.id;
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_e: web_sys::Event| {
                        queue.borrow_mut().push_back(UiEvent::Clicked { widget_id });
                    },
                ));
                let _ = html_el
                    .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref());
                self.closures.entry(spec.id).or_default().push(closure);
                html_el
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => {
                let el = document.create_element("select").map_err(|e| {
                    GuiError::Backend(format!("create_element select failed: {:?}", e))
                })?;
                el.set_class_name("ng-combo-box");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let items: Vec<String> = if !spec.data_list_items.is_empty() {
                    spec.data_list_items.clone()
                } else if let Some(text) = &spec.text {
                    text.split('|')
                        .map(str::trim)
                        .filter(|item| !item.is_empty())
                        .map(ToOwned::to_owned)
                        .collect()
                } else {
                    Vec::new()
                };
                for item in &items {
                    let opt = document.create_element("option").map_err(|e| {
                        GuiError::Backend(format!("create_element option failed: {:?}", e))
                    })?;
                    let _ = opt.set_attribute("value", item);
                    opt.set_text_content(Some(item));
                    let _ = html_el.append_child(&opt);
                }
                self.list_items.insert(spec.id, items);
                if let Ok(select) = html_el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                    if let Some(idx) = spec.selected_index {
                        select.set_selected_index(idx as i32);
                        self.selected_indices.insert(spec.id, idx);
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let select_clone = select.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let idx = select_clone.selected_index();
                            let (index, selected) = if idx >= 0 {
                                (Some(idx as usize), Some(select_clone.value()))
                            } else {
                                (None, None)
                            };
                            queue.borrow_mut().push_back(UiEvent::SelectionChanged {
                                widget_id,
                                selected,
                                index,
                            });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => {
                let el = document.create_element("select").map_err(|e| {
                    GuiError::Backend(format!("create_element select failed: {:?}", e))
                })?;
                el.set_class_name("ng-multi-select");
                let _ = el.set_attribute("size", "8");
                let _ = el.set_attribute("multiple", "");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("box-sizing", "border-box");
                let _ = style.set_property("overflow-y", "auto");
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = style.set_property("font-family", WEB_UI_FONT_FAMILY);
                    let _ = style.set_property("font-size", WEB_DEFAULT_FONT_SIZE_CSS);
                    let _ = style.set_property("line-height", "20px");
                    let _ = style.set_property("padding", "4px");
                    let _ = style.set_property("border", "1px solid #d0d7de");
                }
                let items: Vec<String> = if !spec.data_list_items.is_empty() {
                    spec.data_list_items.clone()
                } else if let Some(ref text) = spec.text {
                    text.split('|')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                } else {
                    Vec::new()
                };
                #[cfg(target_arch = "wasm32")]
                populate_select_options(&document, &html_el, &items)?;
                #[cfg(not(target_arch = "wasm32"))]
                for item in &items {
                    let opt = document.create_element("option").map_err(|e| {
                        GuiError::Backend(format!("create_element option failed: {:?}", e))
                    })?;
                    let _ = opt.set_attribute("value", item);
                    opt.set_text_content(Some(item));
                    let _ = html_el.append_child(&opt);
                }
                self.list_items.insert(spec.id, items);
                if let Ok(select) = html_el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                    let options = select.options();
                    for i in 0..options.length() {
                        if let Some(opt_node) = options.item(i) {
                            if let Ok(opt) = opt_node.dyn_into::<web_sys::HtmlOptionElement>() {
                                opt.set_selected(spec.selected_indices.contains(&(i as usize)));
                            }
                        }
                    }
                    self.multi_selected_indices
                        .insert(spec.id, spec.selected_indices.clone());
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let select_clone = select.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let mut indices = Vec::new();
                            let options = select_clone.options();
                            for i in 0..options.length() {
                                if let Some(opt_node) = options.item(i) {
                                    if let Ok(opt) =
                                        opt_node.dyn_into::<web_sys::HtmlOptionElement>()
                                    {
                                        if opt.selected() {
                                            indices.push(i as usize);
                                        }
                                    }
                                }
                            }
                            queue
                                .borrow_mut()
                                .push_back(UiEvent::MultiSelectionChanged { widget_id, indices });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView | WidgetKind::DataList => {
                let el = document.create_element("select").map_err(|e| {
                    GuiError::Backend(format!("create_element select failed: {:?}", e))
                })?;
                let class_name = if spec.kind == WidgetKind::ListView {
                    "ng-list-view"
                } else {
                    "ng-data-list"
                };
                el.set_class_name(class_name);
                let _ = el.set_attribute("size", "8");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("box-sizing", "border-box");
                let _ = style.set_property("overflow-y", "auto");
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = style.set_property("font-family", WEB_UI_FONT_FAMILY);
                    let _ = style.set_property("font-size", WEB_DEFAULT_FONT_SIZE_CSS);
                    let _ = style.set_property("line-height", "20px");
                    let _ = style.set_property("padding", "4px");
                    let _ = style.set_property("border", "1px solid #d0d7de");
                }
                let items: Vec<String> = if !spec.data_list_items.is_empty() {
                    spec.data_list_items.clone()
                } else if let Some(ref text) = spec.text {
                    text.split('|')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                } else {
                    Vec::new()
                };
                #[cfg(target_arch = "wasm32")]
                populate_select_options(&document, &html_el, &items)?;
                #[cfg(not(target_arch = "wasm32"))]
                for item in &items {
                    let opt = document.create_element("option").map_err(|e| {
                        GuiError::Backend(format!("create_element option failed: {:?}", e))
                    })?;
                    let _ = opt.set_attribute("value", item);
                    opt.set_text_content(Some(item));
                    let _ = html_el.append_child(&opt);
                }
                self.list_items.insert(spec.id, items);
                if let Ok(select) = html_el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                    if let Some(idx) = spec.selected_index {
                        select.set_selected_index(idx as i32);
                        self.selected_indices.insert(spec.id, idx);
                    }
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let select_clone = select.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let idx = select_clone.selected_index();
                            let (index, selected) = if idx >= 0 {
                                (Some(idx as usize), Some(select_clone.value()))
                            } else {
                                (None, None)
                            };
                            queue.borrow_mut().push_back(UiEvent::SelectionChanged {
                                widget_id,
                                selected,
                                index,
                            });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                html_el
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs => {
                let el = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                el.set_class_name("ng-tabs");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                let _ = style.set_property("display", "flex");
                let _ = style.set_property("flex-direction", "column");
                let _ = style.set_property("box-sizing", "border-box");

                let header = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                header.set_class_name("ng-tabs-header");
                let _ = header.set_attribute("role", "tablist");
                let header_el: web_sys::HtmlElement = header.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let header_style = header_el.style();
                let _ = header_style.set_property("display", "flex");
                let _ = header_style.set_property("flex-direction", "row");
                let _ = header_style.set_property("border-bottom", "1px solid #ccc");
                let _ = header_style.set_property("gap", "4px");
                let _ = header_style.set_property("box-sizing", "border-box");
                let _ = html_el.append_child(&header_el);

                let content = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                content.set_class_name("ng-tabs-content");
                let content_el: web_sys::HtmlElement = content.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let content_style = content_el.style();
                let _ = content_style.set_property("flex", "1");
                let _ = content_style.set_property("display", "flex");
                let _ = content_style.set_property("position", "relative");
                let _ = content_style.set_property("box-sizing", "border-box");
                let _ = html_el.append_child(&content_el);

                self.tabs_headers.insert(spec.id, header_el.clone());
                self.tabs_contents.insert(spec.id, content_el);
                self.tab_items.insert(spec.id, spec.tab_items.clone());
                let initial_index = spec.selected_index.unwrap_or(0);
                self.selected_indices.insert(spec.id, initial_index);

                Self::render_tab_buttons(
                    &document,
                    &header_el,
                    spec.id,
                    &spec.tab_items,
                    initial_index,
                    &self.event_queue,
                    &mut self.closures,
                )?;

                html_el
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => {
                let el = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element div failed: {:?}", e))
                })?;
                el.set_class_name("ng-split-pane");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                // Each pane is a positioning context so owned-layout
                // children stay inside the pane that owns them.
                let _ = style.set_property("position", "relative");
                let _ = style.set_property("display", "flex");
                let _ = style.set_property("box-sizing", "border-box");
                let _ = style.set_property("overflow", "hidden");
                let _ = style.set_property("width", "100%");
                let _ = style.set_property("height", "100%");
                let dir = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Horizontal);
                match dir {
                    ContainerDirection::Horizontal => {
                        let _ = style.set_property("flex-direction", "row");
                    }
                    ContainerDirection::Vertical => {
                        let _ = style.set_property("flex-direction", "column");
                    }
                }
                self.containers.insert(
                    spec.id,
                    ContainerConfig {
                        direction: dir,
                        gap: spec.container_gap.unwrap_or(0),
                        padding: [
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                            spec.container_padding.unwrap_or(0),
                        ],
                        scroll_vertical: spec.container_scroll_vertical,
                        scroll_horizontal: spec.container_scroll_horizontal,
                    },
                );
                self.split_ratios
                    .insert(spec.id, spec.split_ratio.unwrap_or(50).min(100));
                self.split_children.entry(spec.id).or_default();
                let sash = document.create_element("div").map_err(|e| {
                    GuiError::Backend(format!("create_element split sash failed: {:?}", e))
                })?;
                sash.set_class_name("ng-split-sash");
                let _ = sash.set_attribute("role", "separator");
                let orientation = match dir {
                    ContainerDirection::Horizontal => "vertical",
                    ContainerDirection::Vertical => "horizontal",
                };
                let _ = sash.set_attribute("aria-orientation", orientation);
                let sash_el: web_sys::HtmlElement = sash.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let sash_style = sash_el.style();
                let _ = sash_style.set_property("display", "none");
                let _ = sash_style.set_property("box-sizing", "border-box");
                let _ = sash_style.set_property("background-color", "#e6e9ef");
                let _ = sash_style.set_property("z-index", "2");
                let _ = sash_style.set_property("align-items", "center");
                let _ = sash_style.set_property("justify-content", "center");
                let _ = sash_style.set_property("user-select", "none");
                let _ = html_el.append_child(&sash_el);
                self.split_sashes.insert(spec.id, sash_el);
                html_el
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => {
                let el = document.create_element("dialog").map_err(|e| {
                    GuiError::Backend(format!("create_element dialog failed: {:?}", e))
                })?;
                el.set_class_name("ng-alert-dialog");
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let style = html_el.style();
                // Bare-mode capture: a closed `<dialog>` renders
                // nothing, so the gallery frame was blank. The showcase mounts
                // the alert inline instead: `open` plus static positioning
                // makes the real alert content visible without a modal.
                let _ = html_el.set_attribute("open", "");
                let _ = style.set_property("position", "relative");
                // Message and OK share one row. The stacked layout
                // (message, then a 12 px gap, then OK) needed about 95 px per
                // alert, so three alerts in the example's window squeezed
                // each box and pushed its OK button under the next one.
                let _ = style.set_property("display", "flex");
                let _ = style.set_property("flex-direction", "row");
                let _ = style.set_property("align-items", "center");
                let _ = style.set_property("gap", "12px");
                let _ = style.set_property("margin", "0");
                let _ = style.set_property("box-sizing", "border-box");
                let _ = style.set_property("border", "1px solid #999");
                let _ = style.set_property("border-radius", "6px");
                let _ = style.set_property("padding", "6px 10px 6px 14px");
                let _ = style.set_property("box-shadow", "0 4px 12px rgba(0,0,0,0.15)");

                if let Some(level) = spec.alert_level {
                    let level_str = match level {
                        AlertLevel::Info => "info",
                        AlertLevel::Warning => "warning",
                        AlertLevel::Error => "error",
                    };
                    let _ = html_el.set_attribute("data-alert-level", level_str);
                    self.alert_levels.insert(spec.id, level);
                }

                if let Some(text) = &spec.text {
                    let msg = document.create_element("p").map_err(|e| {
                        GuiError::Backend(format!("create_element p failed: {:?}", e))
                    })?;
                    msg.set_class_name("ng-alert-message");
                    let _ = msg.set_attribute("style", "margin: 0; flex: 1 1 auto;");
                    msg.set_text_content(Some(text));
                    let _ = html_el.append_child(&msg);
                }

                let form = document.create_element("form").map_err(|e| {
                    GuiError::Backend(format!("create_element form failed: {:?}", e))
                })?;
                let _ = form.set_attribute("method", "dialog");
                let form_el: web_sys::HtmlElement = form.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let form_style = form_el.style();
                let _ = form_style.set_property("display", "flex");
                let _ = form_style.set_property("justify-content", "flex-end");
                let _ = form_style.set_property("margin", "0");
                let _ = form_style.set_property("flex", "0 0 auto");

                let btn = document.create_element("button").map_err(|e| {
                    GuiError::Backend(format!("create_element button failed: {:?}", e))
                })?;
                btn.set_class_name("ng-alert-dismiss");
                let _ = btn.set_attribute("type", "submit");
                btn.set_text_content(Some("OK"));
                let html_btn: web_sys::HtmlElement = btn.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let _ = form_el.append_child(&html_btn);
                let _ = html_el.append_child(&form_el);

                let queue = Rc::clone(&self.event_queue);
                let widget_id = spec.id;
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_e: web_sys::Event| {
                        queue.borrow_mut().push_back(UiEvent::Clicked { widget_id });
                    },
                ));
                let _ = html_btn
                    .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref());
                self.closures.entry(spec.id).or_default().push(closure);

                if let Some(body) = document.body() {
                    let _ = body.append_child(&html_el);
                }
                html_el
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog => {
                // A real `<input type=file>` stays behind a button-styled
                // label so the capture shows "Open Log File" instead of the
                // browser's raw "Browse… No file selected" chrome, while the
                // picker itself remains a native control (contract §8).
                let label = document.create_element("label").map_err(|e| {
                    GuiError::Backend(format!("create_element label failed: {:?}", e))
                })?;
                label.set_class_name("ng-file-chooser-button");
                let caption = spec
                    .text
                    .as_deref()
                    .filter(|text| !text.is_empty())
                    .unwrap_or("Browse…");
                let caption_span = document.create_element("span").map_err(|e| {
                    GuiError::Backend(format!("create_element span failed: {:?}", e))
                })?;
                caption_span.set_class_name("ng-file-chooser-caption");
                caption_span.set_text_content(Some(caption));
                let input = document.create_element("input").map_err(|e| {
                    GuiError::Backend(format!("create_element input failed: {:?}", e))
                })?;
                input.set_class_name("ng-file-chooser");
                let _ = input.set_attribute("type", "file");
                let _ = label.append_child(&caption_span);
                let _ = label.append_child(&input);
                let html_el: web_sys::HtmlElement = label.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let _ = html_el.set_attribute("aria-label", caption);
                let _ = html_el.set_attribute("title", caption);
                let input_el: web_sys::HtmlElement = input.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                if spec.file_chooser_mode == FileChooserMode::PickFolder {
                    let _ = input_el.set_attribute("webkitdirectory", "");
                }
                self.file_chooser_modes
                    .insert(spec.id, spec.file_chooser_mode);
                if let Ok(input) = input_el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let input_clone = input.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let file_name = input_clone
                                .files()
                                .and_then(|fl| fl.get(0))
                                .map(|f| f.name());
                            queue.borrow_mut().push_back(UiEvent::SelectionChanged {
                                widget_id,
                                selected: file_name,
                                index: None,
                            });
                        },
                    ));
                    let _ = html_el.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                if let Some(body) = document.body() {
                    let _ = body.append_child(&html_el);
                }
                html_el
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog => {
                let label = document.create_element("label").map_err(|e| {
                    GuiError::Backend(format!("create_element label failed: {:?}", e))
                })?;
                label.set_class_name("ng-button ng-color-dialog-button");
                let caption = spec
                    .text
                    .as_deref()
                    .filter(|text| !text.is_empty())
                    .unwrap_or("Choose a color...");
                let caption_span = document.create_element("span").map_err(|e| {
                    GuiError::Backend(format!("create_element span failed: {:?}", e))
                })?;
                caption_span.set_class_name("ng-color-dialog-caption");
                caption_span.set_text_content(Some(caption));
                let el = document.create_element("input").map_err(|e| {
                    GuiError::Backend(format!("create_element input failed: {:?}", e))
                })?;
                el.set_class_name("ng-color-dialog");
                let _ = el.set_attribute("type", "color");
                if let Some(ref data) = spec.color_dialog_data {
                    let hex = format!(
                        "#{:02x}{:02x}{:02x}",
                        data.initial.r, data.initial.g, data.initial.b
                    );
                    let _ = el.set_attribute("value", &hex);
                    self.color_dialog_data.insert(spec.id, data.clone());
                }
                let _ = label.append_child(&caption_span);
                let _ = label.append_child(&el);
                let html_el: web_sys::HtmlElement = label.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                let _ = html_el.set_attribute("aria-label", caption);
                let _ = html_el.set_attribute("title", caption);
                if let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() {
                    let queue = Rc::clone(&self.event_queue);
                    let widget_id = spec.id;
                    let input_clone = input.clone();
                    let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                        move |_e: web_sys::Event| {
                            let hex = input_clone.value();
                            let rgba = parse_hex_color(&hex).map(|(r, g, b)| Rgba::rgb(r, g, b));
                            queue.borrow_mut().push_back(UiEvent::ColorSelected {
                                widget_id,
                                color: rgba,
                            });
                        },
                    ));
                    let _ = input.add_event_listener_with_callback(
                        "change",
                        closure.as_ref().unchecked_ref(),
                    );
                    self.closures.entry(spec.id).or_default().push(closure);
                }
                if let Some(body) = document.body() {
                    let _ = body.append_child(&html_el);
                }
                html_el
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas | WidgetKind::VulkanCanvas => {
                let el = document.create_element("canvas").map_err(|e| {
                    GuiError::Backend(format!("create_element canvas failed: {:?}", e))
                })?;
                let is_vulkan = spec.kind == WidgetKind::VulkanCanvas;
                el.set_class_name(if is_vulkan {
                    "ng-canvas ng-vulkan-canvas"
                } else {
                    "ng-canvas"
                });
                if is_vulkan {
                    let _ = el.set_attribute("data-kind", "vulkan-canvas");
                }
                let html_el: web_sys::HtmlElement = el.dyn_into().map_err(|e| {
                    GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e))
                })?;
                if let Ok(canvas) = html_el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                    let (w, h) = spec.size.unwrap_or((300, 150));
                    #[cfg(target_arch = "wasm32")]
                    size_canvas_backing(&canvas, w.max(0) as u32, h.max(0) as u32);
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        canvas.set_width(w as u32);
                        canvas.set_height(h as u32);
                    }
                    let _ = canvas.get_context("2d");
                }
                if let Some(ref scene) = spec.canvas_scene {
                    self.canvas_scenes.insert(spec.id, scene.clone());
                    #[cfg(target_arch = "wasm32")]
                    if let Ok(canvas) = html_el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                        if let Some(ctx) = scene_context(&canvas) {
                            Self::render_canvas_scene(&ctx, scene);
                        }
                    }
                }
                if let Some(ref surface) = spec.canvas_surface {
                    self.canvas_surfaces.insert(spec.id, surface.clone());
                    #[cfg(target_arch = "wasm32")]
                    if let Ok(canvas) = html_el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                        canvas.set_width(surface.width());
                        canvas.set_height(surface.height());
                        mark_canvas_unscaled(&canvas);
                        if let Ok(Some(ctx_obj)) = canvas.get_context("2d") {
                            if let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>()
                            {
                                let clamped = wasm_bindgen::Clamped(surface.pixels());
                                if let Ok(image_data) =
                                    web_sys::ImageData::new_with_u8_clamped_array_and_sh(
                                        clamped,
                                        surface.width(),
                                        surface.height(),
                                    )
                                {
                                    let _ = ctx.put_image_data(&image_data, 0.0, 0.0);
                                }
                            }
                        }
                    }
                }
                html_el
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid | WidgetKind::TreeView => {
                widgets_remaining::create_widget(self, &document, spec)?
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => widgets_remaining::create_widget(self, &document, spec)?,
            WidgetKind::Toolbar => widgets_remaining::create_widget(self, &document, spec)?,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => widgets_remaining::create_widget(self, &document, spec)?,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog => widgets_remaining::create_widget(self, &document, spec)?,
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText => widgets_remaining::create_widget(self, &document, spec)?,
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => widgets_remaining::create_widget(self, &document, spec)?,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => {
                widgets_remaining::create_widget(self, &document, spec)?
            }
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => widgets_remaining::create_widget(self, &document, spec)?,
            _ => unreachable!(),
        };

        if let Some((x, y)) = spec.position {
            let style = el.style();
            let _ = style.set_property("position", "absolute");
            let _ = style.set_property("left", &format!("{}px", x));
            let _ = style.set_property("top", &format!("{}px", y));
            let _ = style.set_property("box-sizing", "border-box");
            let entry = self.layout_bounds.entry(spec.id).or_insert((0, 0, 0, 0));
            entry.0 = x;
            entry.1 = y;
        }
        if let Some((w, h)) = spec.size {
            if spec.kind != WidgetKind::Window {
                let style = el.style();
                let _ = style.set_property("width", &format!("{}px", w));
                let _ = style.set_property("height", &format!("{}px", h));
                let _ = style.set_property("box-sizing", "border-box");
            }
            let entry = self.layout_bounds.entry(spec.id).or_insert((0, 0, 0, 0));
            entry.2 = w;
            entry.3 = h;
        }
        if let Some(text) = &spec.text {
            self.texts.insert(spec.id, text.clone());
        }
        if let Some(font) = &spec.font {
            if WidgetProperty::Font.supports(spec.kind) {
                font.validate()
                    .map_err(|error| GuiError::Backend(error.to_string()))?;
                self.widget_fonts.insert(spec.id, font.clone());
                #[cfg(target_arch = "wasm32")]
                Self::apply_font_descriptor_to_element(&el, font);
            }
        }
        #[cfg(feature = "widgets-data")]
        if !spec.row_icons.is_empty() && WidgetProperty::RowIcons.supports(spec.kind) {
            self.row_icons.insert(spec.id, spec.row_icons.clone());
            #[cfg(target_arch = "wasm32")]
            let _ = self.sync_web_list_dom(spec.id);
        }
        #[cfg(feature = "widgets-text")]
        if spec.kind == WidgetKind::RichText {
            if !spec.rich_text_runs.is_empty() {
                self.rich_text_runs
                    .insert(spec.id, spec.rich_text_runs.clone());
            }
            if !spec.rich_text_images.is_empty() {
                self.rich_text_images
                    .insert(spec.id, spec.rich_text_images.clone());
            }
        }
        if let Some(checked) = spec.checked {
            #[cfg(feature = "widgets-choice")]
            if spec.kind == WidgetKind::RadioButton && checked {
                if let Some(group_name) = self.radio_groups.get(&spec.id).cloned() {
                    if let Some(siblings) = self.group_members.get(&group_name).cloned() {
                        for sibling_id in siblings {
                            if sibling_id != spec.id {
                                self.checked_states.insert(sibling_id, false);
                                if let Some(s_el) = self.elements.get(&sibling_id) {
                                    if let Ok(input) =
                                        s_el.clone().dyn_into::<web_sys::HtmlInputElement>()
                                    {
                                        input.set_checked(false);
                                    } else if let Ok(Some(input_el)) = s_el.query_selector("input")
                                    {
                                        if let Ok(input) =
                                            input_el.dyn_into::<web_sys::HtmlInputElement>()
                                        {
                                            input.set_checked(false);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            self.checked_states.insert(spec.id, checked);
        }

        self.widget_kinds.insert(spec.id, spec.kind);
        let element = self.elements.insert(spec.id, el);
        debug_assert!(element.is_none());
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(element) = self.elements.get(&spec.id).cloned() {
                self.dom_targets
                    .borrow_mut()
                    .push((spec.id, element.clone()));
                match spec.kind {
                    WidgetKind::Window => {
                        {
                            let mut primary = self.primary_window.borrow_mut();
                            if primary.is_none() {
                                *primary = Some(spec.id);
                            }
                        }
                        self.ensure_keyboard_listeners();
                        self.attach_window_lifecycle_listeners(spec.id);
                    }
                    #[cfg(feature = "widgets-canvas")]
                    WidgetKind::Canvas => {
                        if let Ok(canvas) = element.dyn_into::<web_sys::HtmlCanvasElement>() {
                            self.attach_canvas_pointer_listeners(spec.id, &canvas);
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let parent_kind = self.widget_kinds.get(&parent).copied();
        let _ = parent_kind;
        let parent_el = self
            .elements
            .get(&parent)
            .ok_or(GuiError::WidgetNotFound(parent.0))?;
        let child_el = self
            .elements
            .get(&child)
            .ok_or(GuiError::WidgetNotFound(child.0))?;

        #[cfg(feature = "widgets-containers")]
        if parent_kind == Some(WidgetKind::Tabs) {
            let children = self.tabs_children.entry(parent).or_default();
            let child_idx = children.len();
            children.push(child);
            let active_idx = self.selected_indices.get(&parent).copied().unwrap_or(0);
            if child_idx == active_idx {
                let _ = child_el.style().remove_property("display");
            } else {
                let _ = child_el.style().set_property("display", "none");
            }
            if let Some(content_el) = self.tabs_contents.get(&parent) {
                content_el
                    .append_child(child_el)
                    .map_err(|e| GuiError::Backend(format!("append_child failed: {:?}", e)))?;
                return Ok(());
            }
        }

        if let Some(body) = self.window_bodies.get(&parent) {
            body.append_child(child_el)
                .map_err(|e| GuiError::Backend(format!("append_child failed: {:?}", e)))?;
            return Ok(());
        }
        parent_el
            .append_child(child_el)
            .map_err(|e| GuiError::Backend(format!("append_child failed: {:?}", e)))?;
        #[cfg(feature = "widgets-containers")]
        if parent_kind == Some(WidgetKind::SplitPane) {
            self.record_split_child(parent, child);
            self.reflow_split_pane(parent);
        }
        Ok(())
    }

    fn reparent(&mut self, child: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        self.add_child(new_parent, child)
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let el = self
            .elements
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(target_arch = "wasm32")]
        if let Ok(dialog) = el.clone().dyn_into::<web_sys::HtmlDialogElement>() {
            let _ = dialog.show_modal();
            return Ok(());
        }
        let style = el.style();
        let _ = style.remove_property("display");
        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let el = self
            .elements
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(target_arch = "wasm32")]
        if let Ok(dialog) = el.clone().dyn_into::<web_sys::HtmlDialogElement>() {
            dialog.close();
            return Ok(());
        }
        let style = el.style();
        let _ = style.set_property("display", "none");
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let el = self.elements.remove(&widget_id);
        #[cfg(not(target_arch = "wasm32"))]
        if el.is_none() && !self.widget_kinds.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        #[cfg(target_arch = "wasm32")]
        let el = el.ok_or(GuiError::WidgetNotFound(widget_id.0))?;

        self.closures.remove(&widget_id);
        self.row_closures.remove(&widget_id);
        self.widget_kinds.remove(&widget_id);
        self.texts.remove(&widget_id);
        self.label_wraps.remove(&widget_id);
        self.widget_theme_overrides.remove(&widget_id);
        self.widget_fonts.remove(&widget_id);
        self.layout_bounds.remove(&widget_id);
        self.containers.remove(&widget_id);
        self.list_items.remove(&widget_id);
        self.row_icons.remove(&widget_id);
        self.tab_items.remove(&widget_id);
        self.selected_indices.remove(&widget_id);
        self.multi_selected_indices.remove(&widget_id);
        self.alert_levels.remove(&widget_id);
        self.link_urls.remove(&widget_id);
        self.canvas_scenes.remove(&widget_id);
        self.color_dialog_data.remove(&widget_id);
        self.file_chooser_modes.remove(&widget_id);
        self.placeholder_texts.remove(&widget_id);
        self.values.remove(&widget_id);
        self.ranges.remove(&widget_id);
        self.steps.remove(&widget_id);
        self.tabs_children.remove(&widget_id);
        self.tabs_headers.remove(&widget_id);
        self.tabs_contents.remove(&widget_id);
        #[cfg(feature = "widgets-containers")]
        if let Some(parent_id) = self.split_parents.remove(&widget_id) {
            if let Some(children) = self.split_children.get_mut(&parent_id) {
                children.retain(|&id| id != widget_id);
            }
            self.reflow_split_pane(parent_id);
        }
        #[cfg(feature = "widgets-containers")]
        {
            self.split_ratios.remove(&widget_id);
            if let Some(children) = self.split_children.remove(&widget_id) {
                for child in children {
                    self.split_parents.remove(&child);
                }
            }
        }
        #[cfg(all(target_arch = "wasm32", feature = "widgets-containers"))]
        if let Some(sash) = self.split_sashes.remove(&widget_id) {
            sash.remove();
        }
        self.checked_states.remove(&widget_id);
        if let Some(group_name) = self.radio_groups.remove(&widget_id) {
            if let Some(members) = self.group_members.get_mut(&group_name) {
                members.retain(|&id| id != widget_id);
                if members.is_empty() {
                    self.group_members.remove(&group_name);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        el.remove();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(el) = el {
            el.remove();
        }
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            #[cfg(feature = "widgets-choice")]
            let is_choice = matches!(
                self.widget_kinds.get(&widget_id),
                Some(WidgetKind::Checkbox | WidgetKind::RadioButton)
            );
            #[cfg(not(feature = "widgets-choice"))]
            let is_choice = false;

            #[cfg(feature = "widgets-pickers")]
            let is_color_dialog =
                self.widget_kinds.get(&widget_id) == Some(&WidgetKind::ColorDialog);
            #[cfg(not(feature = "widgets-pickers"))]
            let is_color_dialog = false;

            #[cfg(feature = "widgets-containers")]
            let is_group_box = self.widget_kinds.get(&widget_id) == Some(&WidgetKind::GroupBox);
            #[cfg(not(feature = "widgets-containers"))]
            let is_group_box = false;

            #[cfg(feature = "widgets-text")]
            let is_rich_text = self.widget_kinds.get(&widget_id) == Some(&WidgetKind::RichText);
            #[cfg(not(feature = "widgets-text"))]
            let is_rich_text = false;

            if is_choice || is_color_dialog {
                if let Ok(Some(span_el)) = el.query_selector("span") {
                    span_el.set_text_content(Some(text));
                } else {
                    el.set_text_content(Some(text));
                }
                if is_color_dialog {
                    let _ = el.set_attribute("aria-label", text);
                    let _ = el.set_attribute("title", text);
                }
            } else if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                input.set_value(text);
            } else if let Ok(textarea) = el.clone().dyn_into::<web_sys::HtmlTextAreaElement>() {
                textarea.set_value(text);
            } else if is_group_box {
                let first = el.first_element_child();
                if let Some(legend) = first {
                    if legend.tag_name().eq_ignore_ascii_case("legend") {
                        legend.set_text_content(Some(text));
                    } else {
                        el.set_text_content(Some(text));
                    }
                } else {
                    el.set_text_content(Some(text));
                }
            } else if is_rich_text {
                #[cfg(feature = "widgets-text")]
                {
                    let doc = el
                        .owner_document()
                        .or_else(|| web_sys::window().and_then(|w| w.document()));
                    if let Some(doc) = doc {
                        let runs = self
                            .rich_text_runs
                            .get(&widget_id)
                            .cloned()
                            .unwrap_or_default();
                        let images = self
                            .rich_text_images
                            .get(&widget_id)
                            .cloned()
                            .unwrap_or_default();
                        widgets_remaining::populate_rich_text_dom(&doc, el, text, &runs, &images)?;
                    } else {
                        el.set_text_content(Some(text));
                    }
                }
            } else {
                el.set_text_content(Some(text));
            }
        }
        self.texts.insert(widget_id, text.to_string());
        Ok(())
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::PlaceholderText.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_placeholder_text"));
            }
        }
        self.placeholder_texts.insert(widget_id, text.to_owned());
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = el {
            if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                input.set_placeholder(text);
                return Ok(());
            } else if let Ok(textarea) = el.clone().dyn_into::<web_sys::HtmlTextAreaElement>() {
                textarea.set_placeholder(text);
                return Ok(());
            } else {
                return Err(GuiError::UnsupportedWidget("set_placeholder_text"));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = el;
        }
        Ok(())
    }

    fn set_password_mode(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::PasswordMode.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_password_mode"));
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(ref el) = el {
            let input_type = if enabled { "password" } else { "text" };
            let _ = el.set_attribute("type", input_type);
        }
        let _ = (el, enabled);
        Ok(())
    }

    fn open_external_url(&self, url: &str) -> GuiResult<()> {
        native_gui_core::validate_external_url(url)?;
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(window) = web_sys::window() {
                let _ = window.open_with_url_and_target_and_features(
                    url.trim(),
                    "_blank",
                    "noopener,noreferrer",
                );
            }
        }
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        #[cfg(feature = "widgets-choice")]
        {
            let el = self.element_or_test_guard(widget_id)?.cloned();
            let kind = self
                .widget_kinds
                .get(&widget_id)
                .copied()
                .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
            if !matches!(kind, WidgetKind::Checkbox | WidgetKind::RadioButton) {
                return Err(GuiError::UnsupportedWidget("set_checked"));
            }
            if kind == WidgetKind::RadioButton && checked {
                if let Some(group_name) = self.radio_groups.get(&widget_id).cloned() {
                    let siblings = self
                        .group_members
                        .get(&group_name)
                        .cloned()
                        .unwrap_or_default();
                    for sibling_id in siblings {
                        if sibling_id != widget_id {
                            self.checked_states.insert(sibling_id, false);
                            if let Some(s_el) = self.elements.get(&sibling_id) {
                                if let Ok(input) =
                                    s_el.clone().dyn_into::<web_sys::HtmlInputElement>()
                                {
                                    input.set_checked(false);
                                } else if let Ok(Some(input_el)) = s_el.query_selector("input") {
                                    if let Ok(input) =
                                        input_el.dyn_into::<web_sys::HtmlInputElement>()
                                    {
                                        input.set_checked(false);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(ref el) = el {
                if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                    input.set_checked(checked);
                } else if let Ok(Some(input_el)) = el.query_selector("input") {
                    if let Ok(input) = input_el.dyn_into::<web_sys::HtmlInputElement>() {
                        input.set_checked(checked);
                    } else {
                        return Err(GuiError::UnsupportedWidget("set_checked"));
                    }
                } else {
                    return Err(GuiError::UnsupportedWidget("set_checked"));
                }
            }
            self.checked_states.insert(widget_id, checked);
            Ok(())
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = (widget_id, checked);
            Err(GuiError::UnsupportedWidget("set_checked"))
        }
    }

    fn native_read_checked(&self, widget_id: WidgetId) -> GuiResult<Option<bool>> {
        #[cfg(feature = "widgets-choice")]
        {
            let kind = self
                .widget_kinds
                .get(&widget_id)
                .copied()
                .or_else(|| self.elements.get(&widget_id).map(|_| WidgetKind::Checkbox));
            let Some(kind) = kind else {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            };
            if !matches!(kind, WidgetKind::Checkbox | WidgetKind::RadioButton) {
                return Ok(None);
            }
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(el) = self.elements.get(&widget_id) {
                    if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                        return Ok(Some(input.checked()));
                    } else if let Ok(Some(input_el)) = el.query_selector("input") {
                        if let Ok(input) = input_el.dyn_into::<web_sys::HtmlInputElement>() {
                            return Ok(Some(input.checked()));
                        }
                    }
                }
            }
            Ok(self.checked_states.get(&widget_id).copied())
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = widget_id;
            Ok(None)
        }
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::Value.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_value"));
            }
        }
        self.values.insert(widget_id, value);
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = el {
            if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                input.set_value(&value.to_string());
                return Ok(());
            } else if let Ok(progress) = el.clone().dyn_into::<web_sys::HtmlProgressElement>() {
                progress.set_value(value as f64);
                return Ok(());
            } else {
                return Err(GuiError::UnsupportedWidget("set_value"));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = el;
        }
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::Range.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_range"));
            }
        }
        self.ranges.insert(widget_id, (min, max));
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = el {
            if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                input.set_min(&min.to_string());
                input.set_max(&max.to_string());
                return Ok(());
            } else if let Ok(progress) = el.clone().dyn_into::<web_sys::HtmlProgressElement>() {
                progress.set_max(max as f64);
                return Ok(());
            } else {
                return Err(GuiError::UnsupportedWidget("set_range"));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = el;
        }
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::Step.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_step"));
            }
        }
        self.steps.insert(widget_id, step);
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = el {
            if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                input.set_step(&step.to_string());
                return Ok(());
            } else {
                return Err(GuiError::UnsupportedWidget("set_step"));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = el;
        }
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let el = self
            .elements
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if enabled {
            let _ = el.remove_attribute("disabled");
            let _ = el.set_attribute("aria-disabled", "false");
            if let Ok(Some(input_el)) = el.query_selector("input") {
                let _ = input_el.remove_attribute("disabled");
            }
        } else {
            let _ = el.set_attribute("disabled", "");
            let _ = el.set_attribute("aria-disabled", "true");
            if let Ok(Some(input_el)) = el.query_selector("input") {
                let _ = input_el.set_attribute("disabled", "");
            }
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let el = self
            .elements
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(target_arch = "wasm32")]
        if let Ok(dialog) = el.clone().dyn_into::<web_sys::HtmlDialogElement>() {
            let _ = dialog.show_modal();
            return Ok(());
        }
        if let Ok(Some(input_el)) = el.query_selector("input") {
            if let Ok(input_html) = input_el.dyn_into::<web_sys::HtmlElement>() {
                input_html.click();
                return Ok(());
            }
        }
        el.click();
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        // The shared layout keeps every Tabs page as a child of the
        // Tabs row and places pages after the first beyond the visible box
        // (see `Ui::style_tab_page`). Each page lives in the tab body, so it
        // always starts at the body's origin; otherwise the selected page of
        // a Tabs whose first tab is not selected was drawn off to the right.
        let (x, y) = if self.is_tab_page(widget_id) {
            (0, 0)
        } else {
            (x, y)
        };
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let _ = style.set_property("position", "absolute");
            let _ = style.set_property("left", &format!("{}px", x));
            let _ = style.set_property("top", &format!("{}px", y));
            let _ = style.set_property("box-sizing", "border-box");
        }

        let entry = self.layout_bounds.entry(widget_id).or_insert((0, 0, 0, 0));
        entry.0 = x;
        entry.1 = y;
        Ok(())
    }

    fn set_layout_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        #[cfg(feature = "widgets-containers")]
        if self.is_split_pane_child(widget_id) {
            let _ = (x, y);
            if let Some(&split_parent) = self.split_parents.get(&widget_id) {
                self.reflow_split_pane(split_parent);
            }
            return Ok(());
        }
        self.set_position(widget_id, x, y)
    }

    fn set_layout_size(
        &mut self,
        widget_id: WidgetId,
        width: i32,
        height: i32,
        expand_width: bool,
        expand_height: bool,
    ) -> GuiResult<()> {
        let _ = (expand_width, expand_height);
        #[cfg(feature = "widgets-containers")]
        if self.is_split_pane_child(widget_id) {
            let _ = (width, height);
            if let Some(&split_parent) = self.split_parents.get(&widget_id) {
                self.reflow_split_pane(split_parent);
            }
            return Ok(());
        }
        self.set_size(widget_id, width, height)
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let menu_bar_extra = if self.window_bodies.contains_key(&widget_id) {
            MENU_BAR_HEIGHT
        } else {
            0
        };
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let _ = style.set_property("width", &format!("{}px", width));
            let _ = style.set_property("height", &format!("{}px", height + menu_bar_extra));
            let _ = style.set_property("box-sizing", "border-box");
            // Buttons also carry CSS min/max-width rules; pin both so a
            // requested size (the wide calculator equals key, for example)
            // is not clipped back to the label's fit-content width.
            if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::Button) {
                let _ = style.set_property("min-width", &format!("{}px", width));
                let _ = style.set_property("max-width", &format!("{}px", width));
            }
            #[cfg(feature = "widgets-media")]
            if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::Image) {
                // Unsized images start at a 160 px min-height placeholder.
                // An explicit set_size must win, or a 32 px stock-art preview
                // stretches into a tall empty well.
                let _ = style.set_property("min-width", &format!("{}px", width));
                let _ = style.set_property("min-height", &format!("{}px", height));
                let _ = style.set_property("max-width", &format!("{}px", width));
                let _ = style.set_property("max-height", &format!("{}px", height));
                let _ = style.remove_property("background");
                let _ = style.remove_property("border");
            }
            #[cfg(target_arch = "wasm32")]
            if let Ok(canvas) = el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                let (new_w, new_h) = (width.max(0) as u32, height.max(0) as u32);
                // Scene and demo canvases get a backing store at the device
                // pixel ratio; a canvas showing a surface keeps 1:1 pixels.
                #[cfg(feature = "widgets-canvas")]
                let scaled = !self.canvas_surfaces.contains_key(&widget_id);
                #[cfg(not(feature = "widgets-canvas"))]
                let scaled = false;
                #[cfg(feature = "widgets-canvas")]
                let ratio = if scaled {
                    page_device_pixel_ratio()
                } else {
                    1.0
                };
                #[cfg(not(feature = "widgets-canvas"))]
                let ratio = 1.0;
                let (backing_w, backing_h) = (
                    canvas_backing_extent(new_w, ratio),
                    canvas_backing_extent(new_h, ratio),
                );
                if canvas.width() != backing_w || canvas.height() != backing_h {
                    #[cfg(feature = "widgets-canvas")]
                    if scaled {
                        size_canvas_backing(&canvas, new_w, new_h);
                    } else {
                        canvas.set_width(new_w);
                        canvas.set_height(new_h);
                        mark_canvas_unscaled(&canvas);
                    }
                    #[cfg(not(feature = "widgets-canvas"))]
                    {
                        let _ = scaled;
                        canvas.set_width(new_w);
                        canvas.set_height(new_h);
                    }
                    // Resizing a <canvas> clears it, and the layout
                    // pass resizes every canvas after it was painted, so the
                    // demo cube and retained scenes vanished from the frame.
                    #[cfg(feature = "widgets-canvas")]
                    {
                        if self.demo_cubes.contains(&widget_id) {
                            let _ = Self::paint_demo_cube_to_canvas(&canvas);
                        } else if let Some(scene) = self.canvas_scenes.get(&widget_id) {
                            if let Some(ctx) = scene_context(&canvas) {
                                Self::render_canvas_scene(&ctx, scene);
                            }
                        }
                    }
                }
            }
        }

        let entry = self.layout_bounds.entry(widget_id).or_insert((0, 0, 0, 0));
        entry.2 = width;
        entry.3 = height;
        #[cfg(feature = "widgets-containers")]
        if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::SplitPane) {
            self.reflow_split_pane(widget_id);
        }
        // scroll_to_row may have run before this list had a viewport; re-apply
        // the stored anchor now that Set size has taken effect.
        #[cfg(target_arch = "wasm32")]
        if let Some(&index) = self.list_scroll_anchors.get(&widget_id) {
            if let Some(el) = self.elements.get(&widget_id) {
                apply_list_scroll_top(el, index);
            }
        }
        Ok(())
    }

    fn set_min_size(
        &mut self,
        widget_id: WidgetId,
        min_width: i32,
        min_height: i32,
    ) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            if min_width > 0 {
                let _ = style.set_property("min-width", &format!("{}px", min_width));
            }
            if min_height > 0 {
                let _ = style.set_property("min-height", &format!("{}px", min_height));
            }
        }
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let el = self
            .elements
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let style = el.style();
        let _ = style.set_property(
            "background-color",
            &format!("rgb({}, {}, {})", color.r, color.g, color.b),
        );
        let fg = readable_css_foreground(color);
        let _ = style.set_property("color", fg);
        Ok(())
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let el = self
            .elements
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let _ = el.set_attribute("title", text);
        Ok(())
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        if !self.widget_kinds.contains_key(&widget_id) && !self.elements.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.label_wraps.insert(widget_id, wrap);
        if let Some(el) = self.elements.get(&widget_id) {
            apply_label_wrap_styles(el, wrap);
        }
        Ok(())
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let _ = style.set_property("display", "flex");
            let _ = style.set_property("box-sizing", "border-box");
            match direction {
                ContainerDirection::Horizontal => {
                    let _ = style.set_property("flex-direction", "row");
                }
                ContainerDirection::Vertical => {
                    let _ = style.set_property("flex-direction", "column");
                }
            }
        }
        self.containers.entry(widget_id).or_default().direction = direction;
        #[cfg(feature = "widgets-containers")]
        if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::SplitPane) {
            self.reflow_split_pane(widget_id);
        }
        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let overflow_y = if vertical { "auto" } else { "hidden" };
            let overflow_x = if horizontal { "auto" } else { "hidden" };
            let _ = style.set_property("overflow-y", overflow_y);
            let _ = style.set_property("overflow-x", overflow_x);
        }
        let config = self.containers.entry(widget_id).or_default();
        config.scroll_vertical = vertical;
        config.scroll_horizontal = horizontal;
        Ok(())
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let _ = style.set_property("gap", &format!("{}px", gap));
        }
        self.containers.entry(widget_id).or_default().gap = gap;
        Ok(())
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let _ = style.set_property("padding", &format!("{}px", padding));
        }
        self.containers.entry(widget_id).or_default().padding =
            [padding, padding, padding, padding];
        Ok(())
    }

    fn apply_flow_padding(&mut self, widget_id: WidgetId, padding: [i32; 4]) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(el) = el {
            let style = el.style();
            let _ = style.set_property(
                "padding",
                &format!(
                    "{}px {}px {}px {}px",
                    padding[0], padding[1], padding[2], padding[3]
                ),
            );
        }
        self.containers.entry(widget_id).or_default().padding = padding;
        Ok(())
    }

    fn min_compressed_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        // A one-line control squeezed below its text height draws
        // its text over the next row (Spin Control's "Spinning: on" over
        // "Basic spin controls", the checkbox over its label). Keep these
        // leaves at their natural height; long lists, text areas and
        // canvases still give space back to a small window.
        let kind = *self.widget_kinds.get(&widget_id)?;
        let one_line = matches!(
            kind,
            WidgetKind::Label | WidgetKind::Button | WidgetKind::Toolbar
        )
            || {
                #[cfg(feature = "widgets-choice")]
                {
                    matches!(
                        kind,
                        WidgetKind::Checkbox | WidgetKind::RadioButton | WidgetKind::ComboBox
                    )
                }
                #[cfg(not(feature = "widgets-choice"))]
                {
                    false
                }
            }
            || {
                #[cfg(feature = "widgets-text")]
                {
                    kind == WidgetKind::TextInput
                }
                #[cfg(not(feature = "widgets-text"))]
                {
                    false
                }
            }
            || {
                #[cfg(feature = "widgets-range")]
                {
                    kind == WidgetKind::SpinBox
                }
                #[cfg(not(feature = "widgets-range"))]
                {
                    false
                }
            };
        if !one_line {
            return None;
        }
        let (width, height) = self.natural_size(widget_id)?;
        // Labels may wrap, so only their height is floored.
        let width = if kind == WidgetKind::Label { 0 } else { width };
        Some((width, height))
    }

    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        // A checkbox's box is sized by the layout after the first
        // pass, so reading its bounding box fed the squeezed width back in
        // and its label wrapped by a word. Measure the element at
        // `max-content` (its own font, box and gap included) and restore the
        // layout width afterwards.
        #[cfg(all(target_arch = "wasm32", feature = "widgets-choice"))]
        if matches!(
            self.widget_kinds.get(&widget_id),
            Some(WidgetKind::Checkbox | WidgetKind::RadioButton)
        ) {
            if let Some(el) = self.elements.get(&widget_id) {
                if let Some(html) = el.dyn_ref::<web_sys::HtmlElement>() {
                    let style = html.style();
                    let old_width = style.get_property_value("width").unwrap_or_default();
                    let old_space = style.get_property_value("white-space").unwrap_or_default();
                    let _ = style.set_property("width", "max-content");
                    let _ = style.set_property("white-space", "nowrap");
                    let rect = html.get_bounding_client_rect();
                    let _ = style.set_property("width", &old_width);
                    let _ = style.set_property("white-space", &old_space);
                    let w = rect.width().ceil() as i32;
                    let h = rect.height().ceil() as i32;
                    if w > 0 && h > 0 {
                        return Some((w + 1, h.max(20)));
                    }
                }
            }
        }
        #[cfg(all(target_arch = "wasm32", feature = "widgets-text"))]
        let is_label_kind = matches!(
            self.widget_kinds.get(&widget_id),
            Some(WidgetKind::Label | WidgetKind::LinkLabel)
        );
        #[cfg(all(target_arch = "wasm32", not(feature = "widgets-text")))]
        let is_label_kind = self.widget_kinds.get(&widget_id) == Some(&WidgetKind::Label);
        #[cfg(target_arch = "wasm32")]
        if is_label_kind
            && !self
                .label_wraps
                .get(&widget_id)
                .is_some_and(|wrap| wrap.is_wrapping())
        {
            if let Some(el) = self.elements.get(&widget_id) {
                if el.is_connected() {
                    let style = el.style();
                    let old_width = style.get_property_value("width").unwrap_or_default();
                    let old_max_w = style.get_property_value("max-width").unwrap_or_default();
                    let old_space = style.get_property_value("white-space").unwrap_or_default();
                    let _ = style.set_property("width", "max-content");
                    let _ = style.set_property("max-width", "none");
                    let _ = style.set_property("white-space", "pre");
                    let rect = el.get_bounding_client_rect();
                    let _ = style.set_property("width", &old_width);
                    let _ = style.set_property("max-width", &old_max_w);
                    let _ = style.set_property("white-space", &old_space);
                    let w = rect.width().ceil() as i32;
                    let h = rect.height().ceil() as i32;
                    if w > 0 && h > 0 {
                        return Some((w + 1, h));
                    }
                }
            }
            if let Some(text) = self.texts.get(&widget_id) {
                if let Some(measured) = self.measure_dom_text_with_font(
                    text,
                    native_gui_core::layout::Size::new(None, None),
                    native_gui_core::layout::Size::new(
                        native_gui_core::layout::AvailableSpace::MaxContent,
                        native_gui_core::layout::AvailableSpace::MaxContent,
                    ),
                    self.widget_font_size_pt(widget_id),
                ) {
                    return Some((measured.width.ceil() as i32, measured.height.ceil() as i32));
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(el) = self.elements.get(&widget_id) {
                let rect = el.get_bounding_client_rect();
                let w = rect.width().ceil() as i32;
                let h = rect.height().ceil() as i32;
                if w > 0 && h > 0 {
                    return Some((w, h));
                }
            }
        }
        if let Some(text) = self.texts.get(&widget_id) {
            let intrinsic = Self::measure_text_intrinsic(
                text,
                native_gui_core::layout::Size::new(None, None),
                native_gui_core::layout::Size::new(
                    native_gui_core::layout::AvailableSpace::MaxContent,
                    native_gui_core::layout::AvailableSpace::MaxContent,
                ),
            );
            let size =
                Self::scale_measured_size_for_font(intrinsic, self.widget_font_size_pt(widget_id));
            let mut w = size.width.ceil() as i32;
            let mut h = size.height.ceil() as i32;
            if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::Button) {
                w = (w + 34).max(72);
                h = (h + 14).max(30);
            }
            #[cfg(feature = "widgets-choice")]
            if matches!(
                self.widget_kinds.get(&widget_id),
                Some(WidgetKind::Checkbox | WidgetKind::RadioButton)
            ) {
                // The box (13 px) plus the 6 px gap sit left of the text;
                // without them the label wrapped by one word.
                w += 20;
                h = h.max(20);
            }
            return Some((w, h));
        }
        if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::Button) {
            return Some((72, 30));
        }
        #[cfg(feature = "widgets-range")]
        if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::SpinBox) {
            return Some((140, 32));
        }
        None
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        if self.elements.contains_key(&widget_id) {
            Ok(widget_id.0 as usize)
        } else {
            Err(GuiError::WidgetNotFound(widget_id.0))
        }
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        Ok(PathBuf::from("/local-storage"))
    }

    fn create_tray_icon(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        let document = Self::document()?;
        let label = widgets_remaining::tray_placeholder_label(
            &spec.tooltip,
            spec.menu,
            spec.icon_bytes.as_ref().map(Vec::len),
        );
        let stack = match self.tray_stack.clone() {
            Some(stack) => stack,
            None => {
                let stack = widgets_remaining::create_tray_stack(&document)?;
                if let Some(body) = document.body() {
                    let _ = body.append_child(&stack);
                }
                self.tray_stack = Some(stack.clone());
                stack
            }
        };
        let element = widgets_remaining::create_tray_placeholder(&document, &label)?;
        let _ = stack.append_child(&element);
        let placeholder = WebTrayPlaceholder {
            element,
            tooltip: spec.tooltip.clone(),
            menu: spec.menu,
            visible: spec.visible,
            icon_bytes_len: spec.icon_bytes.as_ref().map(Vec::len),
        };
        placeholder.apply_visibility();
        self.tray_placeholders.insert(spec.id, placeholder);
        Ok(spec.id)
    }

    fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        let placeholder = self.tray_placeholders.remove(&id).ok_or_else(|| {
            GuiError::Backend(format!("tray icon {} placeholder not found", id.0))
        })?;
        placeholder.element.remove();
        if self.tray_placeholders.is_empty() {
            if let Some(stack) = self.tray_stack.take() {
                stack.remove();
            }
        }
        Ok(())
    }

    fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        let placeholder = self.tray_placeholder_mut(id)?;
        placeholder.tooltip = tooltip.to_owned();
        placeholder.refresh();
        Ok(())
    }

    fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        let placeholder = self.tray_placeholder_mut(id)?;
        placeholder.menu = menu;
        placeholder.refresh();
        Ok(())
    }

    fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        let placeholder = self.tray_placeholder_mut(id)?;
        placeholder.visible = visible;
        placeholder.apply_visibility();
        Ok(())
    }

    fn set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()> {
        let placeholder = self.tray_placeholder_mut(id)?;
        placeholder.icon_bytes_len = icon_bytes.as_ref().map(Vec::len);
        placeholder.refresh();
        Ok(())
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        Ok(self.event_queue.borrow_mut().pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        self.event_queue.borrow_mut().pop_front().ok_or_else(|| {
            GuiError::Backend(
                "wait_event cannot block synchronously on Web; use pump_events".to_string(),
            )
        })
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        #[cfg(target_arch = "wasm32")]
        let confirmed = if let Some(w) = web_sys::window() {
            w.confirm_with_message(&format!("{}\n\n{}", title, message))
                .unwrap_or(false)
        } else {
            false
        };
        #[cfg(not(target_arch = "wasm32"))]
        let confirmed = {
            let _ = (title, message);
            false
        };
        self.event_queue
            .borrow_mut()
            .push_back(UiEvent::DialogResponse { token, confirmed });
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        self.menus.entry(menu_id).or_default();
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        _submenu_id: MenuId,
        slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        self.menus.entry(parent_id).or_default().push(slot_id);
        self.submenu_titles.insert(slot_id, text.to_string());
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        _shortcut: Option<&str>,
    ) -> GuiResult<()> {
        self.menus.entry(menu_id).or_default().push(item_id);
        self.menu_items.insert(item_id, text.to_string());
        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.elements.contains_key(&window_id)
            && self.widget_kinds.get(&window_id) != Some(&WidgetKind::Window)
        {
            return Err(GuiError::WidgetNotFound(window_id.0));
        }
        // The Web lane used to accept the menu and draw nothing, so
        // every Web capture of an app with a desktop menu bar lost it.
        let titles: Vec<String> = self
            .menus
            .get(&menu_id)
            .map(|slots| {
                slots
                    .iter()
                    .filter_map(|slot| {
                        self.submenu_titles
                            .get(slot)
                            .or_else(|| self.menu_items.get(slot))
                            .map(|title| strip_mnemonic(title))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.window_menu_titles.insert(window_id, titles.clone());
        #[cfg(target_arch = "wasm32")]
        self.render_menu_bar(window_id, &titles)?;
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, _menu_id: MenuId) -> GuiResult<()> {
        if !self.elements.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::SelectedIndex.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_selected_index"));
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = _el {
            if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                select.set_selected_index(index as i32);
            } else if el.get_attribute("role").as_deref() == Some("listbox") {
                sync_listbox_row_selection(el, Some(index));
            }
            #[cfg(feature = "widgets-containers")]
            if let Some(kind) = self.widget_kinds.get(&widget_id) {
                if *kind == WidgetKind::Tabs {
                    if let Some(items) = self.tab_items.get(&widget_id).cloned() {
                        if let Some(header) = self.tabs_headers.get(&widget_id).cloned() {
                            if let Ok(document) = Self::document() {
                                let _ = Self::render_tab_buttons(
                                    &document,
                                    &header,
                                    widget_id,
                                    &items,
                                    index,
                                    &self.event_queue,
                                    &mut self.closures,
                                );
                            }
                        }
                    }
                    if let Some(children) = self.tabs_children.get(&widget_id) {
                        for (i, child_id) in children.iter().enumerate() {
                            if let Some(child_el) = self.elements.get(child_id) {
                                if i == index {
                                    let _ = child_el.style().remove_property("display");
                                } else {
                                    let _ = child_el.style().set_property("display", "none");
                                }
                            }
                        }
                    }
                }
            }
        }
        self.selected_indices.insert(widget_id, index);
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        #[cfg(feature = "widgets-containers")]
        {
            if let Some(kind) = self.widget_kinds.get(&widget_id) {
                if !WidgetProperty::TabItems.supports(*kind) {
                    return Err(GuiError::UnsupportedWidget("set_tab_items"));
                }
            }
            #[cfg(target_arch = "wasm32")]
            if let Some(header) = self.tabs_headers.get(&widget_id).cloned() {
                if let Ok(document) = Self::document() {
                    let active = self.selected_indices.get(&widget_id).copied().unwrap_or(0);
                    let _ = Self::render_tab_buttons(
                        &document,
                        &header,
                        widget_id,
                        items,
                        active,
                        &self.event_queue,
                        &mut self.closures,
                    );
                }
            }
            self.tab_items.insert(widget_id, items.to_vec());
            Ok(())
        }
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = items;
            Err(GuiError::UnsupportedWidget("set_tab_items"))
        }
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::SelectedIndices.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_selected_indices"));
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = _el {
            if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                let options = select.options();
                for i in 0..options.length() {
                    if let Some(opt_node) = options.item(i) {
                        if let Ok(opt) = opt_node.dyn_into::<web_sys::HtmlOptionElement>() {
                            opt.set_selected(indices.contains(&(i as usize)));
                        }
                    }
                }
            }
        }
        self.multi_selected_indices
            .insert(widget_id, indices.to_vec());
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, _source: bool, _target: bool) -> GuiResult<()> {
        if !self.elements.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Err(GuiError::UnsupportedWidget("set_row_drag"))
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::DataListItems.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_data_list_items"));
            }
        }
        self.list_items.insert(widget_id, items.to_vec());
        #[cfg(target_arch = "wasm32")]
        if self.elements.contains_key(&widget_id) {
            if let Some(kind) = self.widget_kinds.get(&widget_id).copied() {
                if matches!(kind, WidgetKind::DataList | WidgetKind::ListView) {
                    let _ = self.sync_web_list_dom(widget_id);
                    return Ok(());
                }
            }
            if let Some(el) = self.elements.get(&widget_id) {
                if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                    select.set_inner_html("");
                    if let Ok(document) = Self::document() {
                        let select_el: web_sys::HtmlElement = select.into();
                        let _ = populate_select_options(&document, &select_el, items);
                    }
                }
            }
        }
        Ok(())
    }

    fn set_row_icons(&mut self, widget_id: WidgetId, icons: &[Option<IconRole>]) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        self.widget_property_guard(widget_id, WidgetProperty::RowIcons, "set_row_icons")?;
        self.row_icons.insert(widget_id, icons.to_vec());
        #[cfg(target_arch = "wasm32")]
        if self.elements.contains_key(&widget_id) {
            self.sync_web_list_dom(widget_id)?;
        }
        Ok(())
    }

    fn set_font(&mut self, widget_id: WidgetId, font: Option<&FontDescriptor>) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        self.widget_property_guard(widget_id, WidgetProperty::Font, "set_font")?;
        if let Some(descriptor) = font {
            descriptor
                .validate()
                .map_err(|error| GuiError::Backend(error.to_string()))?;
            self.widget_fonts.insert(widget_id, descriptor.clone());
            #[cfg(target_arch = "wasm32")]
            if let Some(el) = el {
                Self::apply_font_descriptor_to_element(&el, descriptor);
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = el;
        } else {
            self.widget_fonts.remove(&widget_id);
            #[cfg(target_arch = "wasm32")]
            if let Some(el) = el {
                let style = el.style();
                for prop in [
                    "font-family",
                    "font-weight",
                    "font-style",
                    "font-size",
                    "line-height",
                ] {
                    let _ = style.remove_property(prop);
                }
                if self.widget_kinds.get(&widget_id) == Some(&WidgetKind::Label) {
                    apply_base_typography(&el);
                }
                if let Some(overrides) = self.widget_theme_overrides.get(&widget_id) {
                    for theme_override in overrides {
                        if matches!(theme_override, ThemeOverride::FontSize(_)) {
                            Self::apply_theme_override(&el, theme_override);
                        }
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = el;
        }
        Ok(())
    }

    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let _ = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::VisibleAnchor.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("scroll_to_row"));
            }
        } else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.list_scroll_anchors.insert(widget_id, index);
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = self.elements.get(&widget_id) {
            apply_list_scroll_top(el, index);
        }
        Ok(())
    }

    fn visible_anchor_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let _el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::VisibleAnchor.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("visible_anchor"));
            }
        } else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = _el {
            return Ok(Some(list_visible_anchor_index(el)));
        }
        Ok(self.list_scroll_anchors.get(&widget_id).copied())
    }

    fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let _el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::VisibleAnchor.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("visible_anchor"));
            }
        } else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = _el {
            let client = el.client_height();
            let scroll = el.scroll_height();
            return Ok(el.scroll_top() + client >= scroll - 1);
        }
        let items = self.list_items.get(&widget_id).map(Vec::len).unwrap_or(0);
        let anchor = self
            .list_scroll_anchors
            .get(&widget_id)
            .copied()
            .unwrap_or(0);
        Ok(items == 0 || anchor + 1 >= items)
    }

    fn set_combo_box_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = _el {
            if let Ok(select) = el.clone().dyn_into::<web_sys::HtmlSelectElement>() {
                select.set_inner_html("");
                if let Ok(document) = Self::document() {
                    let select_el: web_sys::HtmlElement = select.into();
                    let _ = populate_select_options(&document, &select_el, items);
                }
            }
        }
        self.list_items.insert(widget_id, items.to_vec());
        Ok(())
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::DataGridRows,
            "set_data_grid_rows",
        )?;
        self.data_grids.entry(widget_id).or_default().rows = rows;
        self.refresh_data_grid(widget_id, element)
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn DataGridModel>,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::DataGridModel,
            "set_data_grid_model",
        )?;
        // The DOM mapping materializes the model's visible cells. A lazy
        // model still reports `row_resident` through the shared spec; the
        // Web lane has no virtualized viewport to window against yet.
        let rows: Vec<Vec<String>> = (0..model.row_count())
            .map(|row| {
                (0..model.col_count())
                    .map(|column| model.value_at(row, column))
                    .collect()
            })
            .collect();
        self.data_grids.entry(widget_id).or_default().rows = Arc::new(rows);
        self.refresh_data_grid(widget_id, element)
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::DataGridRowHeight,
            "set_data_grid_row_height",
        )?;
        self.data_grids
            .entry(widget_id)
            .or_default()
            .row_heights
            .insert(row, height.max(0));
        self.refresh_data_grid(widget_id, element)
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::DataGridColWidth,
            "set_data_grid_col_width",
        )?;
        self.data_grids
            .entry(widget_id)
            .or_default()
            .col_widths
            .insert(col, width.max(0));
        self.refresh_data_grid(widget_id, element)
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        frozen_rows: usize,
        frozen_cols: usize,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::DataGridFrozenPanes,
            "set_data_grid_frozen_panes",
        )?;
        let state = self.data_grids.entry(widget_id).or_default();
        state.frozen_rows = frozen_rows;
        state.frozen_cols = frozen_cols;
        self.refresh_data_grid(widget_id, element)
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::DataGridSelection,
            "set_data_grid_selection",
        )?;
        self.data_grids.entry(widget_id).or_default().selection = selection.to_vec();
        self.refresh_data_grid(widget_id, element)
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(widget_id, WidgetProperty::TreeItems, "set_tree_items")?;
        self.tree_items.insert(widget_id, items.to_vec());
        self.refresh_tree_view(widget_id, element)
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        #[cfg(feature = "widgets-containers")]
        {
            if let Some(kind) = self.widget_kinds.get(&widget_id) {
                if !WidgetProperty::AlertLevel.supports(*kind) {
                    return Err(GuiError::UnsupportedWidget("set_alert_level"));
                }
            }
            if let Some(el) = el {
                let level_str = match level {
                    AlertLevel::Info => "info",
                    AlertLevel::Warning => "warning",
                    AlertLevel::Error => "error",
                };
                let _ = el.set_attribute("data-alert-level", level_str);
            }
            self.alert_levels.insert(widget_id, level);
            Ok(())
        }
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = (el, level);
            Err(GuiError::UnsupportedWidget("set_alert_level"))
        }
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(widget_id, WidgetProperty::ImageSource, "set_image_source")?;
        if let Some(el) = element {
            let _ = el.set_attribute("src", source);
            let _ = el.set_attribute(
                "data-source-kind",
                if source.starts_with("data:") {
                    "data-uri"
                } else {
                    "url"
                },
            );
        }
        self.image_sources.insert(widget_id, source.to_owned());
        Ok(())
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::FileChooserMode.supports(*kind) {
                return Err(GuiError::UnsupportedCapability(
                    "file_chooser_pick_folder".to_owned(),
                ));
            }
        }
        if let Some(el) = el {
            if mode == FileChooserMode::PickFolder {
                let _ = el.set_attribute("webkitdirectory", "");
            } else {
                let _ = el.remove_attribute("webkitdirectory");
            }
        }
        self.file_chooser_modes.insert(widget_id, mode);
        Ok(())
    }

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::ColorDialogData.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("color_dialog"));
            }
        }
        if let Some(el) = el {
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                data.initial.r, data.initial.g, data.initial.b
            );
            if let Ok(Some(input_el)) = el.query_selector("input.ng-color-dialog") {
                let _ = input_el.set_attribute("value", &hex);
                #[cfg(target_arch = "wasm32")]
                if let Ok(input) = input_el.dyn_into::<web_sys::HtmlInputElement>() {
                    input.set_value(&hex);
                }
            } else {
                let _ = el.set_attribute("value", &hex);
            }
        }
        self.color_dialog_data.insert(widget_id, data.clone());
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(widget_id, WidgetProperty::DateValue, "set_date_value")?;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let _ = el.set_attribute("value", iso_date);
            if let Ok(input) = el.clone().dyn_into::<web_sys::HtmlInputElement>() {
                input.set_value(iso_date);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = element;
        self.date_values.insert(widget_id, iso_date.to_owned());
        Ok(())
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::FontDialogData,
            "set_font_dialog_data",
        )?;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let document = Self::document()?;
            widgets_remaining::update_font_dialog_data(&document, &el, data)?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = element;
        self.font_dialog_data.insert(widget_id, data.clone());
        Ok(())
    }

    fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::TextCompletion,
            "set_text_completion_items",
        )?;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let document = Self::document()?;
            widgets_remaining::attach_completion_datalist(&document, &el, widget_id, items)?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = element;
        self.text_completion.insert(widget_id, items.to_vec());
        Ok(())
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::CalendarDates,
            "set_calendar_selected_dates",
        )?;
        self.calendars.entry(widget_id).or_default().selected_dates = dates.to_vec();
        self.refresh_calendar(widget_id, element)
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::CalendarBounds,
            "set_calendar_bounds",
        )?;
        let state = self.calendars.entry(widget_id).or_default();
        state.min_date = min_date;
        state.max_date = max_date;
        self.refresh_calendar(widget_id, element)
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: native_gui_core::widgets::CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::CalendarFirstDayOfWeek,
            "set_calendar_first_day_of_week",
        )?;
        self.calendars.entry(widget_id).or_default().first_day = first_day;
        self.refresh_calendar(widget_id, element)
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: native_gui_core::widgets::CalendarSelectionMode,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        self.widget_property_guard(
            widget_id,
            WidgetProperty::CalendarSelectionMode,
            "set_calendar_selection_mode",
        )?;
        let state = self.calendars.entry(widget_id).or_default();
        state.selection_mode = mode;
        // Mirrors `Ui::set_calendar_selection_mode`: a mode change clears the
        // selection because the old dates may not fit the new mode.
        state.selected_dates.clear();
        self.refresh_calendar(widget_id, element)
    }

    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());
        #[cfg(target_arch = "wasm32")]
        {
            if let Ok(document) = Self::document() {
                if let Some(body) = document.body() {
                    let _ = body.set_attribute("data-theme-mode", theme.mode.as_str());
                }
            }
            let windows: Vec<WidgetId> = self
                .widget_kinds
                .iter()
                .filter(|(_, kind)| **kind == WidgetKind::Window)
                .map(|(id, _)| *id)
                .collect();
            for window in windows {
                if let Some(el) = self.elements.get(&window) {
                    let style = el.style();
                    let _ = style
                        .set_property("background-color", &Self::css_rgb(theme.colors.background));
                    let _ = style.set_property("color", &Self::css_rgb(theme.colors.text));
                }
            }
            let icon_lists: Vec<WidgetId> = self
                .row_icons
                .iter()
                .filter(|(_, icons)| icons.iter().any(Option::is_some))
                .map(|(id, _)| *id)
                .collect();
            for list_id in icon_lists {
                let _ = self.sync_web_list_dom(list_id);
            }
        }
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            Self::apply_theme_override(&el, &theme_override);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = element;
        self.widget_theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let element = self
            .element_or_test_guard(widget_id)
            .map(|el| el.cloned())?;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = element {
            let style = el.style();
            for property in [
                "background-color",
                "color",
                "padding",
                "font-size",
                "line-height",
            ] {
                let _ = style.remove_property(property);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = element;
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = self.elements.get(&widget_id) {
            if let Some(font) = self.widget_fonts.get(&widget_id) {
                Self::apply_font_descriptor_to_element(el, font);
            }
        }
        self.widget_theme_overrides.remove(&widget_id);
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?;
        if let Some(kind) = self.widget_kinds.get(&widget_id) {
            if !WidgetProperty::LinkUrl.supports(*kind) {
                return Err(GuiError::UnsupportedWidget("set_link_url"));
            }
        }
        if let Some(el) = el {
            let _ = el.set_attribute("href", url);
        }
        self.link_urls.insert(widget_id, url.to_string());
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?.cloned();
        #[cfg(not(feature = "widgets-canvas"))]
        {
            Err(GuiError::UnsupportedWidget("draw_demo_cube"))
        }
        #[cfg(feature = "widgets-canvas")]
        {
            if let Some(kind) = self.widget_kinds.get(&widget_id) {
                if !matches!(kind, WidgetKind::Canvas | WidgetKind::VulkanCanvas) {
                    return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
                }
            }
            self.demo_cubes.insert(widget_id);
            #[cfg(target_arch = "wasm32")]
            if let Some(el) = _el {
                if let Ok(canvas) = el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                    Self::paint_demo_cube_to_canvas(&canvas)?;
                }
            }
            Ok(())
        }
    }

    fn create_gpu_fallback(
        &mut self,
        spec: &WidgetSpec,
        _policy: GpuDegradationPolicy,
    ) -> GuiResult<()> {
        // The web lane has no WebGPU/WebGL2 surface. A degradation fallback
        // is therefore the same labeled placeholder the direct create path
        // renders, never a fake native surface.
        #[cfg(feature = "widgets-canvas")]
        let is_gpu = matches!(
            spec.kind,
            WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas
        );
        #[cfg(not(feature = "widgets-canvas"))]
        let is_gpu = false;
        if !is_gpu {
            return Err(GuiError::UnsupportedCapability(
                "gpu_degradation_fallback".to_owned(),
            ));
        }
        self.create_widget(spec)
    }

    fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        GpuSurfaceCapabilities {
            vulkan_surface: false,
            metal_surface: false,
            directx_surface: false,
            raw_window_handle: false,
            diagnostic_placeholder: true,
            headless_emulation: true,
        }
    }

    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &native_gui_core::CanvasScene,
    ) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = scene;
            Err(GuiError::UnsupportedWidget("set_canvas_scene"))
        }
        #[cfg(feature = "widgets-canvas")]
        {
            if let Some(kind) = self.widget_kinds.get(&widget_id) {
                if !matches!(kind, WidgetKind::Canvas | WidgetKind::VulkanCanvas) {
                    return Err(GuiError::UnsupportedWidget("set_canvas_scene"));
                }
            }
            scene.validate()?;
            #[cfg(target_arch = "wasm32")]
            if let Some(el) = _el {
                if let Ok(canvas) = el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                    if let Some(ctx) = scene_context(&canvas) {
                        Self::render_canvas_scene(&ctx, scene);
                    }
                }
            }
            self.canvas_scenes.insert(widget_id, scene.clone());
            Ok(())
        }
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &native_gui_core::CanvasSurface,
    ) -> GuiResult<()> {
        let _el = self.element_or_test_guard(widget_id)?;
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = surface;
            Err(GuiError::UnsupportedWidget("set_canvas_surface"))
        }
        #[cfg(feature = "widgets-canvas")]
        {
            self.widget_property_guard(
                widget_id,
                WidgetProperty::CanvasSurface,
                "set_canvas_surface",
            )?;
            #[cfg(target_arch = "wasm32")]
            if let Some(el) = _el {
                if let Ok(canvas) = el.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
                    canvas.set_width(surface.width());
                    canvas.set_height(surface.height());
                    mark_canvas_unscaled(&canvas);
                    if let Ok(Some(ctx_obj)) = canvas.get_context("2d") {
                        if let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() {
                            let clamped = wasm_bindgen::Clamped(surface.pixels());
                            if let Ok(image_data) =
                                web_sys::ImageData::new_with_u8_clamped_array_and_sh(
                                    clamped,
                                    surface.width(),
                                    surface.height(),
                                )
                            {
                                let _ = ctx.put_image_data(&image_data, 0.0, 0.0);
                            }
                        }
                    }
                }
            }
            self.canvas_surfaces.insert(widget_id, surface.clone());
            Ok(())
        }
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        self.widget_property_guard(
            widget_id,
            WidgetProperty::RichTextRuns,
            "set_rich_text_runs",
        )?;
        self.rich_text_runs.insert(widget_id, runs.to_vec());
        if let Some(el) = el {
            let doc = el
                .owner_document()
                .or_else(|| web_sys::window().and_then(|w| w.document()));
            if let Some(doc) = doc {
                let text = self.texts.get(&widget_id).cloned().unwrap_or_default();
                let images = self
                    .rich_text_images
                    .get(&widget_id)
                    .cloned()
                    .unwrap_or_default();
                widgets_remaining::populate_rich_text_dom(&doc, &el, &text, runs, &images)?;
            }
        }
        Ok(())
    }

    fn set_rich_text_images(
        &mut self,
        widget_id: WidgetId,
        images: &[RichTextImage],
    ) -> GuiResult<()> {
        let el = self.element_or_test_guard(widget_id)?.cloned();
        self.widget_property_guard(
            widget_id,
            WidgetProperty::RichTextImages,
            "set_rich_text_images",
        )?;
        self.rich_text_images.insert(widget_id, images.to_vec());
        if let Some(el) = el {
            let doc = el
                .owner_document()
                .or_else(|| web_sys::window().and_then(|w| w.document()));
            if let Some(doc) = doc {
                let text = self.texts.get(&widget_id).cloned().unwrap_or_default();
                let runs = self
                    .rich_text_runs
                    .get(&widget_id)
                    .cloned()
                    .unwrap_or_default();
                widgets_remaining::populate_rich_text_dom(&doc, &el, &text, &runs, images)?;
            }
        }
        Ok(())
    }
}

/// Runs the Web application event loop using `request_animation_frame`.
///
/// On WebAssembly targets this registers a recursive animation-frame callback
/// that drains pending events and yields back to the browser. Events go through
/// [`Ui::dispatch_events_with`], so pre-dispatch layout/focus work, async
/// command draining, and registered callbacks run exactly as they do on the
/// other runners.
///
/// This entry point has no application-service dependency. Applications that
/// want a local JS host, a BFF, or an MCP-backed service layer enable the
/// opt-in `host` feature and use `run_web_with_host`.
pub fn run_web<F>(mut ui: Ui<WebBackend>, mut update_fn: F)
where
    F: FnMut(&mut Ui<WebBackend>, UiEvent) -> LoopFlow + 'static,
{
    #[cfg(target_arch = "wasm32")]
    {
        type RafCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;
        let f: RafCallback = Rc::new(RefCell::new(None));
        let g = f.clone();

        *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
            let mut exit = false;
            let result = ui.dispatch_events_with(|ui, event| {
                if update_fn(ui, event) == LoopFlow::Exit {
                    exit = true;
                    return Ok(LoopFlow::Exit);
                }
                Ok(LoopFlow::Continue)
            });

            if result.is_err() || exit {
                return;
            }

            if let Some(window) = web_sys::window() {
                if let Some(ref callback) = *f.borrow() {
                    let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
                }
            }
        }) as Box<dyn FnMut()>));

        if let Some(window) = web_sys::window() {
            if let Some(ref callback) = *g.borrow() {
                let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ui.dispatch_events_with(|ui, event| {
            update_fn(ui, event);
            Ok(LoopFlow::Continue)
        });
    }
}

/// Mounts and runs the interactive Native GUI web showcase demo in the browser DOM.
///
/// If `root_element_id` is provided, mounts the root window element inside that host element;
/// otherwise mounts directly into `document.body`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn start_web_demo(root_element_id: Option<String>) -> Result<(), wasm_bindgen::JsValue> {
    let backend = WebBackend::new();
    let mut ui = Ui::new(backend);

    let win_id = ui
        .create(WidgetKind::Window, Some("Native GUI Web Showcase"))
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;

    // Main layout container (vertical flow)
    let main_cont = ui
        .create(WidgetKind::Container, None)
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui
        .backend_mut()
        .set_container_direction(main_cont, ContainerDirection::Vertical);
    let _ = ui.backend_mut().set_container_gap(main_cont, 14);
    let _ = ui.backend_mut().set_container_padding(main_cont, 20);
    let _ = ui.attach(win_id, main_cont);

    // Title label
    let title = ui
        .create(WidgetKind::Label, Some("🚀 Native GUI — Web Showcase"))
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui.attach(main_cont, title);

    // Subtitle label
    let subtitle = ui
        .create(
            WidgetKind::Label,
            Some("Zero-dependency Rust GUI core running natively in the browser via semantic HTML5 DOM."),
        )
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui.attach(main_cont, subtitle);

    // Separator
    #[cfg(feature = "widgets-containers")]
    {
        let sep1 = ui
            .create(WidgetKind::Separator, None)
            .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
        let _ = ui.attach(main_cont, sep1);
    }

    // Counter row (horizontal)
    let counter_row = ui
        .create(WidgetKind::Container, None)
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui
        .backend_mut()
        .set_container_direction(counter_row, ContainerDirection::Horizontal);
    let _ = ui.backend_mut().set_container_gap(counter_row, 10);
    let _ = ui.attach(main_cont, counter_row);

    let btn = ui
        .create(WidgetKind::Button, Some("Click Me! (0)"))
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui.attach(counter_row, btn);

    let count_lbl = ui
        .create(WidgetKind::Label, Some("Counter: 0 clicks recorded"))
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui.attach(counter_row, count_lbl);

    // Text input row
    let input_row = ui
        .create(WidgetKind::Container, None)
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui
        .backend_mut()
        .set_container_direction(input_row, ContainerDirection::Horizontal);
    let _ = ui.backend_mut().set_container_gap(input_row, 10);
    let _ = ui.attach(main_cont, input_row);

    #[cfg(feature = "widgets-text")]
    let text_in = ui
        .create(
            WidgetKind::TextInput,
            Some("Type to test reactive two-way binding"),
        )
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    #[cfg(not(feature = "widgets-text"))]
    let text_in = ui
        .create(
            WidgetKind::Label,
            Some("Type to test reactive two-way binding"),
        )
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    #[cfg(feature = "widgets-text")]
    let _ = ui
        .backend_mut()
        .set_placeholder_text(text_in, "Type your query here...");
    let _ = ui.attach(input_row, text_in);

    let mirror_lbl = ui
        .create(
            WidgetKind::Label,
            Some("Live text: Type to test reactive two-way binding"),
        )
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    let _ = ui.attach(input_row, mirror_lbl);

    // Checkbox
    #[cfg(feature = "widgets-choice")]
    {
        let check = ui
            .create(WidgetKind::Checkbox, Some("Enable live canvas animation"))
            .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
        let _ = ui.attach(main_cont, check);
    }

    // Slider & Progress Bar
    #[cfg(feature = "widgets-range")]
    let (slider, progress) = {
        let slider_row = ui
            .create(WidgetKind::Container, None)
            .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
        let _ = ui
            .backend_mut()
            .set_container_direction(slider_row, ContainerDirection::Horizontal);
        let _ = ui.backend_mut().set_container_gap(slider_row, 10);
        let _ = ui.attach(main_cont, slider_row);

        let slider = ui
            .create(WidgetKind::Slider, None)
            .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
        let _ = ui.backend_mut().set_slider_range(slider, 0, 100);
        let _ = ui.backend_mut().set_slider_value(slider, 45);
        let _ = ui.attach(slider_row, slider);

        let progress = ui
            .create(WidgetKind::ProgressBar, None)
            .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
        let _ = ui.backend_mut().set_progress_value(progress, 45);
        let _ = ui.attach(slider_row, progress);
        (slider, progress)
    };

    // 2D HTML5 Canvas
    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
        let _ = ui.backend_mut().set_size(canvas, 400, 120);
        let mut scene = CanvasScene::new(400.0, 120.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 10,
                y: 10,
                width: 380,
                height: 100,
            },
            fill: Some(Color::rgb(240, 244, 248)),
            stroke: Some(Color::rgb(41, 128, 185)),
            stroke_width: 2,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (20, 60),
            to: (380, 60),
            color: Color::rgb(52, 152, 219),
            width: 2,
        });
        scene.primitives.push(CanvasPrimitive::Text {
            pos: (40, 40),
            text: "HTML5 2D Retained Canvas in Native GUI".to_string(),
            color: Color::rgb(44, 62, 80),
            size: 14,
        });
        let _ = ui.backend_mut().set_canvas_scene(canvas, &scene);
        let _ = ui.attach(main_cont, canvas);
    }

    // Show root window
    ui.show(win_id)
        .map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;

    // If root_element_id provided, reparent window DOM element into host container
    if let Some(ref root_id) = root_element_id {
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            if let Some(target) = doc.get_element_by_id(root_id) {
                if let Some(win_el) = ui.backend().element(win_id) {
                    let _ = target.append_child(win_el);
                }
            }
        }
    }

    let mut click_count = 0;
    run_web(ui, move |ui, event| {
        match event {
            UiEvent::Clicked { widget_id } if widget_id == btn => {
                click_count += 1;
                let _ = ui.set_text(btn, &format!("Click Me! ({})", click_count));
                let _ = ui.set_text(
                    count_lbl,
                    &format!("Counter: {} clicks recorded", click_count),
                );
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == text_in => {
                let _ = ui.set_text(mirror_lbl, &format!("Live text: {}", text));
            }
            #[cfg(feature = "widgets-range")]
            UiEvent::ValueChanged { widget_id, value } if widget_id == slider => {
                let _ = ui.backend_mut().set_progress_value(progress, value);
            }
            _ => {}
        }
        LoopFlow::Continue
    });

    Ok(())
}

/// Host-side stub for `start_web_demo` ensuring symbol parity on native platforms.
#[cfg(not(target_arch = "wasm32"))]
pub fn start_web_demo(_root_element_id: Option<String>) -> Result<(), String> {
    Ok(())
}

/// Mounts one named gallery example into the page.
///
/// The URL query is the capture contract (`index.html?example=<id>` and
/// `?mode=bare`); `name` is the shell's fallback when the query omits
/// `example`. The scene registry, bare-mode handling, and the
/// `window.__NATIVE_GUI_CAPTURE_READY__` settle hook live in
/// [`showcase`].
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn start_web_widget(
    name: &str,
    root_element_id: Option<String>,
) -> Result<(), wasm_bindgen::JsValue> {
    showcase::start(name, root_element_id).map_err(|error| wasm_bindgen::JsValue::from_str(&error))
}

/// Host-side stub for `start_web_widget` ensuring symbol parity on native platforms.
#[cfg(not(target_arch = "wasm32"))]
pub fn start_web_widget(_name: &str, _root_element_id: Option<String>) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn canvas_backing_store_follows_the_device_pixel_ratio() {
        use super::canvas_backing_extent;
        assert_eq!(canvas_backing_extent(800, 1.0), 800);
        assert_eq!(canvas_backing_extent(800, 2.0), 1600);
        assert_eq!(
            canvas_backing_extent(301, 1.5),
            452,
            "rounds to the nearest pixel"
        );
        assert_eq!(
            canvas_backing_extent(1, 0.5),
            1,
            "never collapses a visible canvas"
        );
        assert_eq!(canvas_backing_extent(0, 2.0), 0);
        assert_eq!(
            canvas_backing_extent(640, f64::NAN),
            640,
            "bad ratios fall back to 1"
        );
        assert_eq!(canvas_backing_extent(640, -2.0), 640);
    }

    use super::*;

    #[test]
    fn web_backend_creation() {
        let mut backend = WebBackend::new();
        assert_eq!(backend.backend_name(), "web");
        assert_eq!(backend.element_count(), 0);
        assert!(backend.pump_events().is_none());
        assert_eq!(backend.data_dir().unwrap(), PathBuf::from("/local-storage"));

        // Event queue check
        backend.push_event(UiEvent::WindowClosed {
            widget_id: WidgetId(1),
        });
        assert_eq!(
            backend.pump_events(),
            Some(UiEvent::WindowClosed {
                widget_id: WidgetId(1)
            })
        );
        assert!(backend.pump_events().is_none());
    }

    #[test]
    fn web_backend_missing_element_errors() {
        let mut backend = WebBackend::new();
        let missing = WidgetId(999);
        assert_eq!(backend.show(missing), Err(GuiError::WidgetNotFound(999)));
        assert_eq!(backend.hide(missing), Err(GuiError::WidgetNotFound(999)));
        assert_eq!(backend.remove(missing), Err(GuiError::WidgetNotFound(999)));
        assert_eq!(
            backend.set_text(missing, "hello"),
            Err(GuiError::WidgetNotFound(999))
        );
        #[cfg(feature = "widgets-choice")]
        assert_eq!(
            backend.set_checked(missing, true),
            Err(GuiError::WidgetNotFound(999))
        );
        #[cfg(not(feature = "widgets-choice"))]
        assert_eq!(
            backend.set_checked(missing, true),
            Err(GuiError::UnsupportedWidget("set_checked"))
        );
        assert_eq!(
            backend.set_value(missing, 50),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_range(missing, 0, 100),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_step(missing, 5),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_placeholder_text(missing, "hint"),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_slider_range(missing, 10, 20),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_slider_value(missing, 15),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_progress_value(missing, 75),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_position(missing, 10, 10),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_size(missing, 100, 50),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_container_direction(missing, ContainerDirection::Horizontal),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_container_gap(missing, 8),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_container_padding(missing, 12),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.set_container_scroll(missing, true, true),
            Err(GuiError::WidgetNotFound(999))
        );
        assert_eq!(
            backend.apply_flow_padding(missing, [1, 2, 3, 4]),
            Err(GuiError::WidgetNotFound(999))
        );
    }

    #[test]
    fn web_backend_text_measurement() {
        use native_gui_core::layout::{AvailableSpace, Size};

        // 1. Intrinsic measurement: empty string
        let empty_size = WebBackend::measure_text_intrinsic(
            "",
            Size::new(None, None),
            Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        );
        assert_eq!(empty_size.width, 0.0);
        assert_eq!(empty_size.height, 20.0);

        // 2. Intrinsic measurement: single-line text (10 chars * 8.4 = 84.0)
        let single_line = WebBackend::measure_text_intrinsic(
            "0123456789",
            Size::new(None, None),
            Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        );
        assert!((single_line.width - 84.0).abs() < 1e-4);
        assert_eq!(single_line.height, 20.0);

        // 3. Constrained line wrapping: width 40.0 allows floor(40 / 8.4) = 4 chars/line
        // 10 chars / 4 = 3 lines => height = 3 * 20.0 = 60.0
        let wrapped = WebBackend::measure_text_intrinsic(
            "0123456789",
            Size::new(None, None),
            Size::new(AvailableSpace::Definite(40.0), AvailableSpace::MaxContent),
        );
        assert_eq!(wrapped.width, 40.0);
        assert_eq!(wrapped.height, 60.0);

        // 4. Known dimensions override
        let overridden = WebBackend::measure_text_intrinsic(
            "0123456789",
            Size::new(Some(120.0), Some(45.0)),
            Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        );
        assert_eq!(overridden.width, 120.0);
        assert_eq!(overridden.height, 45.0);

        // 5. TextMeasure trait dispatch on WebBackend
        let mut backend = WebBackend::new();
        let widget_id = WidgetId(42);

        // Unknown widget returns None
        assert!(backend
            .measure_text(
                widget_id,
                Size::new(None, None),
                Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent)
            )
            .is_none());

        // Once text is registered, measure_text returns computed Size
        backend.set_measured_text(widget_id, "Save File");
        assert_eq!(backend.widget_text(widget_id), Some("Save File"));

        let measured = backend.measure_text(
            widget_id,
            Size::new(None, None),
            Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
        );
        assert!(measured.is_some());
        let size = measured.unwrap();
        // 9 chars * 8.4 = 75.6
        assert!((size.width - 75.6).abs() < 1e-4);
        assert_eq!(size.height, 20.0);

        // natural_size reflects measured dimensions
        assert_eq!(backend.natural_size(widget_id), Some((76, 20)));
    }

    #[test]
    fn text_measure_cache_hits_and_evicts_least_recently_used() {
        let mut cache = TextMeasureCache::default();
        let key = TextMeasureKey::new("Save File", None);

        assert!(cache.get(&key).is_none());
        cache.insert(key.clone(), (75.6, 20.0));
        assert_eq!(cache.get(&key), Some((75.6, 20.0)));
        assert_eq!(cache.len(), 1);

        // Same string under a different wrapping constraint is a distinct key.
        let constrained = TextMeasureKey::new("Save File", Some(40.0));
        assert!(cache.get(&constrained).is_none());
        cache.insert(constrained.clone(), (40.0, 60.0));
        assert_eq!(cache.get(&constrained), Some((40.0, 60.0)));
        assert_eq!(cache.len(), 2);

        // Fill to capacity; refreshing `key` makes its neighbour the LRU entry.
        let mut cache = TextMeasureCache::default();
        let keys: Vec<TextMeasureKey> = (0..TEXT_MEASURE_CACHE_CAPACITY)
            .map(|index| TextMeasureKey::new(&format!("text-{index}"), None))
            .collect();
        for (index, key) in keys.iter().enumerate() {
            cache.insert(key.clone(), (index as f32, 20.0));
        }
        assert_eq!(cache.len(), TEXT_MEASURE_CACHE_CAPACITY);
        assert_eq!(cache.get(&keys[0]), Some((0.0, 20.0)));

        let overflow = TextMeasureKey::new("overflow", None);
        cache.insert(overflow.clone(), (1.0, 20.0));
        assert_eq!(cache.len(), TEXT_MEASURE_CACHE_CAPACITY);
        assert_eq!(
            cache.get(&keys[0]),
            Some((0.0, 20.0)),
            "recently used entry survives eviction"
        );
        assert!(cache.get(&keys[1]).is_none(), "LRU entry was evicted");
        assert_eq!(cache.get(&overflow), Some((1.0, 20.0)));
    }

    #[test]
    fn logical_key_names_match_backend_conventions() {
        assert_eq!(logical_key_name("Enter", "Enter"), "Return");
        assert_eq!(logical_key_name("Escape", "Escape"), "Escape");
        assert_eq!(logical_key_name("ArrowUp", "ArrowUp"), "Up");
        assert_eq!(logical_key_name("ArrowDown", "ArrowDown"), "Down");
        assert_eq!(logical_key_name("ArrowLeft", "ArrowLeft"), "Left");
        assert_eq!(logical_key_name("ArrowRight", "ArrowRight"), "Right");
        assert_eq!(logical_key_name("Backspace", "Backspace"), "BackSpace");
        assert_eq!(logical_key_name(" ", "Space"), "space");
        assert_eq!(logical_key_name("A", "KeyA"), "a");
        assert_eq!(logical_key_name("!", "Digit1"), "!");
        assert_eq!(logical_key_name("Unidentified", "KeyQ"), "q");
        assert_eq!(logical_key_name("", "Numpad7"), "7");
        assert_eq!(logical_key_name("Tab", "Tab"), "Tab");
    }

    #[test]
    fn pointer_phases_and_lifecycle_events_are_stable() {
        assert_eq!(
            pointer_phase_for_event("pointerdown"),
            Some(PointerPhase::Down)
        );
        assert_eq!(
            pointer_phase_for_event("pointermove"),
            Some(PointerPhase::Move)
        );
        assert_eq!(pointer_phase_for_event("pointerup"), Some(PointerPhase::Up));
        assert_eq!(
            pointer_phase_for_event("pointercancel"),
            Some(PointerPhase::Up)
        );
        assert_eq!(pointer_phase_for_event("click"), None);
        assert_eq!(WINDOW_LIFECYCLE_EVENTS, &["pagehide", "beforeunload"]);
    }

    #[test]
    fn lifecycle_listener_on_a_host_without_dom_is_a_noop() {
        let mut backend = WebBackend::new();
        backend.attach_window_lifecycle_listeners(WidgetId(7));
        assert!(backend.pump_events().is_none());
    }

    #[test]
    fn text_measure_cache_key_distinguishes_constraints() {
        assert_eq!(
            TextMeasureKey::new("same", None),
            TextMeasureKey::new("same", None)
        );
        assert_ne!(
            TextMeasureKey::new("same", Some(10.0)),
            TextMeasureKey::new("same", Some(11.0))
        );
        assert_ne!(
            TextMeasureKey::new("same", Some(10.0)),
            TextMeasureKey::new("same", None)
        );
        assert_ne!(
            TextMeasureKey::new("one", None),
            TextMeasureKey::new("two", None)
        );
    }

    #[test]
    fn web_backend_layout_geometry_and_flex_flow() {
        // 1. CssGeometry helper formatting
        let geo = CssGeometry::new(25, 40, 200, 80);
        assert_eq!(geo.position, "absolute");
        assert_eq!(geo.left, "25px");
        assert_eq!(geo.top, "40px");
        assert_eq!(geo.width, "200px");
        assert_eq!(geo.height, "80px");
        assert_eq!(geo.box_sizing, "border-box");

        // 2. Position and size tracking on registered widgets
        let mut backend = WebBackend::new();
        let btn_id = WidgetId(101);
        backend.register_test_widget(btn_id, WidgetKind::Button);

        assert!(backend.layout_bounds(btn_id).is_none());
        backend.set_position(btn_id, 15, 30).unwrap();
        backend.set_size(btn_id, 140, 36).unwrap();
        assert_eq!(backend.layout_bounds(btn_id), Some((15, 30, 140, 36)));

        // 3. Container flex flow configuration
        let container_id = WidgetId(102);
        backend.register_test_widget(container_id, WidgetKind::Container);

        backend
            .set_container_direction(container_id, ContainerDirection::Horizontal)
            .unwrap();
        backend.set_container_gap(container_id, 12).unwrap();
        backend.set_container_padding(container_id, 16).unwrap();
        backend
            .set_container_scroll(container_id, true, false)
            .unwrap();

        let config = backend.container_config(container_id).unwrap();
        assert_eq!(config.direction, ContainerDirection::Horizontal);
        assert_eq!(config.gap, 12);
        assert_eq!(config.padding, [16, 16, 16, 16]);
        assert!(config.scroll_vertical);
        assert!(!config.scroll_horizontal);

        // Asymmetric flow padding
        backend
            .apply_flow_padding(container_id, [5, 10, 15, 20])
            .unwrap();
        assert_eq!(
            backend.container_config(container_id).unwrap().padding,
            [5, 10, 15, 20]
        );
    }

    #[test]
    fn web_backend_window_resize_event_queueing() {
        let mut backend = WebBackend::new();
        let win_id = WidgetId(1);

        // Queue resize event
        backend.emit_window_resize(win_id, 1280, 720);
        assert_eq!(
            backend.pump_events(),
            Some(UiEvent::WindowResized {
                widget_id: win_id,
                width: 1280,
                height: 720,
            })
        );
        assert!(backend.pump_events().is_none());

        // Integration with Ui dispatcher
        let mut ui = Ui::new(backend);
        let resize_log = Rc::new(RefCell::new(Vec::new()));
        let resize_log_clone = Rc::clone(&resize_log);

        ui.backend_mut().emit_window_resize(win_id, 1920, 1080);
        ui.backend_mut().emit_window_resize(win_id, 1024, 768);

        ui.dispatch_events(move |event| {
            if let UiEvent::WindowResized { width, height, .. } = event {
                resize_log_clone.borrow_mut().push((width, height));
            }
        })
        .unwrap();

        let recorded = resize_log.borrow();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], (1920, 1080));
        assert_eq!(recorded[1], (1024, 768));
    }

    #[test]
    fn web_backend_widget_kind_coverage_and_capability_placeholders() {
        let mut backend = WebBackend::new();

        // Every kind has a real DOM mapping or a labeled placeholder;
        // on native test hosts without a browser DOM each call fails with
        // GuiError::Backend (no document), NOT UnsupportedWidget.
        let supported_kinds = [
            WidgetKind::Window,
            WidgetKind::Container,
            WidgetKind::Button,
            WidgetKind::Label,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton,
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider,
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator,
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox,
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas,
            // Remaining kind mappings:
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid,
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar,
            WidgetKind::Toolbar,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker,
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog,
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText,
            // The GPU kinds are labeled placeholders, never fake
            // surfaces, but they are recognized kinds (not UnsupportedWidget).
            // FontDialog is likewise a labeled placeholder: browsers expose
            // no native font dialog.
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas,
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image,
        ];

        for kind in supported_kinds {
            let spec = WidgetSpec::new(WidgetId(1), kind);
            let res = backend.create_widget(&spec);
            assert!(
                matches!(res, Err(GuiError::Backend(_))),
                "Kind {:?} should be recognized as supported, got: {:?}",
                kind,
                res
            );
        }

        // The placeholder paths are named explicitly: each label includes the
        // capability and the literal `Web` lane.
        #[cfg(feature = "widgets-canvas")]
        for (kind, capability, reason) in [
            (WidgetKind::VulkanCanvas, "VulkanCanvas", "WebGPU"),
            (WidgetKind::MetalCanvas, "MetalCanvas", "Metal"),
        ] {
            let label = crate::widgets_remaining::placeholder_label(kind)
                .unwrap_or_else(|| panic!("{capability} must have a placeholder label"));
            assert!(
                label.contains(capability),
                "label missing capability: {label}"
            );
            assert!(
                label.contains("Web lane"),
                "label missing Web lane: {label}"
            );
            assert!(label.contains(reason), "label missing reason: {label}");
        }
        // FontDialog has graduated to a real semantic affordance mapping per the picker RFC.
        #[cfg(feature = "widgets-pickers")]
        assert!(
            crate::widgets_remaining::placeholder_label(WidgetKind::FontDialog).is_none(),
            "FontDialog is a real affordance mapping, not a placeholder"
        );
        #[cfg(feature = "widgets-canvas")]
        assert!(
            crate::widgets_remaining::placeholder_label(WidgetKind::Canvas).is_none(),
            "the 2D Canvas is a real mapping, not a placeholder"
        );

        // The GPU placeholders must never advertise a native surface. The
        // diagnostic fallback is a labeled placeholder, not WebGPU/WebGL2.
        let capabilities = backend.gpu_surface_capabilities();
        assert!(!capabilities.vulkan_surface);
        assert!(!capabilities.metal_surface);
        assert!(!capabilities.directx_surface);
        assert!(!capabilities.raw_window_handle);
        assert!(capabilities.diagnostic_placeholder);
        assert!(capabilities.headless_emulation);
    }

    #[test]
    fn tray_placeholder_label_names_capability_and_web_lane() {
        let label = crate::widgets_remaining::tray_placeholder_label(
            "Native GUI",
            Some(MenuId(3)),
            Some(64),
        );
        assert!(label.contains("Tray icon"), "label was: {label}");
        assert!(
            label.contains("unsupported on Web lane"),
            "label must name the Web lane: {label}"
        );
        assert!(
            label.contains("[degraded capability placeholder]"),
            "label must be visibly degraded: {label}"
        );
        assert!(label.contains("tooltip: Native GUI"), "label was: {label}");
        assert!(label.contains("menu: 3"), "label was: {label}");
        assert!(label.contains("icon: 64 bytes"), "label was: {label}");
    }

    #[cfg(feature = "widgets-canvas")]
    #[test]
    fn diagnostic_gpu_policy_reaches_the_placeholder_path_on_host() {
        let mut ui = Ui::new(WebBackend::new());
        ui.set_gpu_degradation_policy(GpuDegradationPolicy::DiagnosticPlaceholder);
        let result = ui.create(WidgetKind::VulkanCanvas, None);
        assert!(
            matches!(result, Err(GuiError::Backend(_))),
            "the diagnostic policy must mount the labeled placeholder path, got: {result:?}"
        );
    }

    #[test]
    fn tray_request_on_a_host_without_dom_is_a_typed_backend_error() {
        let mut backend = WebBackend::new();
        let result = backend.create_tray_icon(&TrayIconSpec::new(TrayIconId(1), "Native GUI"));
        assert!(
            matches!(result, Err(GuiError::Backend(_))),
            "a tray request must fail deterministically without a DOM, got: {result:?}"
        );
        assert!(backend.tray_placeholder_element(TrayIconId(1)).is_none());
    }

    #[test]
    fn web_backend_remaining_widget_pure_mappings() {
        use native_gui_core::widgets::{CalendarFirstDayOfWeek, TextRun, TextStyle};

        // February 2024 starts on a Thursday: four leading blanks under a
        // Sunday-first convention, three under Monday-first.
        let sunday_cells =
            crate::widgets_remaining::calendar_month_cells(2024, 2, CalendarFirstDayOfWeek::Sunday);
        assert_eq!(sunday_cells.len(), 35);
        assert_eq!(sunday_cells[4], Some(1));
        assert_eq!(sunday_cells[32], Some(29));
        assert_eq!(
            crate::widgets_remaining::calendar_weekday_offset(
                2024,
                2,
                CalendarFirstDayOfWeek::Monday
            ),
            3
        );

        // Styled runs split the text into styled pieces and leave unstyled
        // tails at the default style.
        let pieces = crate::widgets_remaining::styled_text_pieces(
            "hello world",
            &[TextRun::new(0..5, TextStyle::new().bold(true))],
        );
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].1, "hello");
        assert!(pieces[0].2.bold);
        assert_eq!(pieces[1].1, " world");
        assert!(!pieces[1].2.bold);

        // Overlapping link and marker runs: link covers [doc](url), markers cover [ and ](url)
        let link_text = "[doc](https://example.com)";
        let link_runs = [
            TextRun::new(
                0..link_text.len(),
                TextStyle::new()
                    .underline(true)
                    .fg_color(Color::rgb(11, 92, 171))
                    .link("https://example.com"),
            ),
            TextRun::new(0..1, TextStyle::new().dimmed(true)),
            TextRun::new(4..link_text.len(), TextStyle::new().dimmed(true)),
        ];
        let link_pieces = crate::widgets_remaining::styled_text_pieces(link_text, &link_runs);
        assert_eq!(link_pieces.len(), 3);
        assert_eq!(link_pieces[0].1, "[");
        assert!(link_pieces[0].2.dimmed);
        assert!(link_pieces[0].2.link.is_none());
        assert!(!link_pieces[0].2.underline);
        assert_eq!(link_pieces[1].1, "doc");
        assert_eq!(
            link_pieces[1].2.link.as_deref(),
            Some("https://example.com")
        );
        assert!(link_pieces[1].2.underline);
        assert_eq!(link_pieces[1].2.fg_color, Some(Color::rgb(11, 92, 171)));
        assert_eq!(link_pieces[2].1, "](https://example.com)");
        assert!(link_pieces[2].2.dimmed);
        assert!(link_pieces[2].2.link.is_none());
        assert!(!link_pieces[2].2.underline);

        // Toolbar: every IconRole has a non-empty Unicode glyph representation.
        for role in native_gui_core::IconRole::ALL {
            let glyph = crate::widgets_remaining::icon_role_unicode(role);
            assert!(!glyph.trim().is_empty(), "icon role {role:?} missing glyph");
        }

        // Toolbar: tool content resolution and text fallback rules.
        use native_gui_core::toolbar::ToolDisplay;
        // IconOnly with icon shows icon only.
        let res = crate::widgets_remaining::resolve_tool_content(ToolDisplay::IconOnly, true);
        assert!(res.show_icon);
        assert!(!res.show_label);
        // IconOnly without icon falls back to text label!
        let res = crate::widgets_remaining::resolve_tool_content(ToolDisplay::IconOnly, false);
        assert!(!res.show_icon);
        assert!(res.show_label);
        // TextOnly always shows label and never icon.
        let res = crate::widgets_remaining::resolve_tool_content(ToolDisplay::TextOnly, true);
        assert!(!res.show_icon);
        assert!(res.show_label);
        let res = crate::widgets_remaining::resolve_tool_content(ToolDisplay::TextOnly, false);
        assert!(!res.show_icon);
        assert!(res.show_label);
        // IconAndText shows both if icon present, label only if no icon.
        let res = crate::widgets_remaining::resolve_tool_content(ToolDisplay::IconAndText, true);
        assert!(res.show_icon);
        assert!(res.show_label);
        let res = crate::widgets_remaining::resolve_tool_content(ToolDisplay::IconAndText, false);
        assert!(!res.show_icon);
        assert!(res.show_label);
    }

    #[test]
    fn web_backend_event_pump_and_run_web() {
        let backend = WebBackend::new();
        let mut ui = Ui::new(backend);

        ui.backend_mut().push_event(UiEvent::Clicked {
            widget_id: WidgetId(10),
        });
        ui.backend_mut().push_event(UiEvent::TextChanged {
            widget_id: WidgetId(11),
            text: "Hello Web".to_string(),
        });
        ui.backend_mut().push_event(UiEvent::Toggled {
            widget_id: WidgetId(12),
            checked: true,
        });
        ui.backend_mut().push_event(UiEvent::ValueChanged {
            widget_id: WidgetId(13),
            value: 42,
        });

        let received = Rc::new(RefCell::new(Vec::new()));
        let received_clone = Rc::clone(&received);
        run_web(ui, move |_ui, event| {
            received_clone.borrow_mut().push(event);
            LoopFlow::Continue
        });

        let events = received.borrow();
        assert_eq!(events.len(), 4);
        assert_eq!(
            events[0],
            UiEvent::Clicked {
                widget_id: WidgetId(10)
            }
        );
        assert_eq!(
            events[1],
            UiEvent::TextChanged {
                widget_id: WidgetId(11),
                text: "Hello Web".to_string()
            }
        );
        assert_eq!(
            events[2],
            UiEvent::Toggled {
                widget_id: WidgetId(12),
                checked: true
            }
        );
        assert_eq!(
            events[3],
            UiEvent::ValueChanged {
                widget_id: WidgetId(13),
                value: 42
            }
        );
    }

    #[test]
    fn web_backend_composite_widgets_and_dialog_properties() {
        let mut backend = WebBackend::new();

        // 1. ComboBox
        let combo_id = WidgetId(201);
        backend.register_test_widget(combo_id, WidgetKind::ComboBox);
        backend.set_selected_index(combo_id, 1).unwrap();
        assert_eq!(backend.selected_index(combo_id), Some(1));

        // 2. Tabs
        #[cfg(feature = "widgets-containers")]
        {
            let tabs_id = WidgetId(202);
            backend.register_test_widget(tabs_id, WidgetKind::Tabs);
            backend
                .set_tab_items(
                    tabs_id,
                    &[
                        "General".to_string(),
                        "Network".to_string(),
                        "Security".to_string(),
                    ],
                )
                .unwrap();
            assert_eq!(
                backend.tab_items(tabs_id),
                Some(
                    &[
                        "General".to_string(),
                        "Network".to_string(),
                        "Security".to_string()
                    ][..]
                )
            );
            backend.set_selected_index(tabs_id, 2).unwrap();
            assert_eq!(backend.selected_index(tabs_id), Some(2));
        }

        // 3. LinkLabel
        #[cfg(feature = "widgets-text")]
        {
            let link_id = WidgetId(203);
            backend.register_test_widget(link_id, WidgetKind::LinkLabel);
            backend
                .set_link_url(link_id, "https://example.com")
                .unwrap();
            assert_eq!(backend.link_url(link_id), Some("https://example.com"));
        }

        // 4. AlertDialog
        #[cfg(feature = "widgets-containers")]
        {
            let alert_id = WidgetId(204);
            backend.register_test_widget(alert_id, WidgetKind::AlertDialog);
            backend
                .set_alert_level(alert_id, AlertLevel::Warning)
                .unwrap();
            assert_eq!(backend.alert_level(alert_id), Some(AlertLevel::Warning));
        }

        // 5. FileChooserDialog
        let file_id = WidgetId(205);
        backend.register_test_widget(file_id, WidgetKind::FileChooserDialog);
        backend
            .set_file_chooser_mode(file_id, FileChooserMode::PickFolder)
            .unwrap();
        assert_eq!(
            backend.file_chooser_mode(file_id),
            Some(FileChooserMode::PickFolder)
        );

        // 6. ColorDialog
        let color_id = WidgetId(206);
        backend.register_test_widget(color_id, WidgetKind::ColorDialog);
        let mut color_data = ColorDialogData::new(Rgba::rgb(255, 128, 0));
        color_data.custom = vec![Rgba::rgb(0, 255, 0)];
        backend
            .set_color_dialog_data(color_id, &color_data)
            .unwrap();
        assert_eq!(backend.color_dialog_data(color_id), Some(&color_data));

        // 7. ListView & DataList
        let list_id = WidgetId(207);
        backend.register_test_widget(list_id, WidgetKind::ListView);
        backend
            .set_list_items(list_id, &["Item 1".to_string(), "Item 2".to_string()])
            .unwrap();
        assert_eq!(
            backend.list_items(list_id),
            Some(&["Item 1".to_string(), "Item 2".to_string()][..])
        );
        backend.set_selected_indices(list_id, &[0, 1]).unwrap();
        backend.scroll_to_row(list_id, 0).unwrap();
        assert_eq!(
            backend.visible_anchor_index(list_id).unwrap(),
            Some(0),
            "scroll_to_row records the list's top row on the web backend"
        );

        // 8. SplitPane container direction
        #[cfg(feature = "widgets-containers")]
        {
            let split_id = WidgetId(208);
            backend.register_test_widget(split_id, WidgetKind::SplitPane);
            backend
                .set_container_direction(split_id, ContainerDirection::Horizontal)
                .unwrap();
            assert_eq!(
                backend.container_config(split_id).unwrap().direction,
                ContainerDirection::Horizontal
            );
        }
    }

    #[cfg(feature = "widgets-canvas")]
    #[test]
    fn web_backend_canvas_scene_setup_and_validation() {
        let mut backend = WebBackend::new();
        let canvas_id = WidgetId(301);
        backend.register_test_widget(canvas_id, WidgetKind::Canvas);

        let mut scene = CanvasScene::new(400.0, 300.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 10,
                y: 10,
                width: 100,
                height: 80,
            },
            fill: Some(Color::rgb(255, 0, 0)),
            stroke: Some(Color::rgb(0, 0, 0)),
            stroke_width: 2,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (0, 0),
            to: (200, 200),
            color: Color::rgb(0, 0, 255),
            width: 3,
        });
        scene.primitives.push(CanvasPrimitive::Text {
            pos: (50, 50),
            text: "Web Canvas".to_string(),
            color: Color::rgb(0, 128, 0),
            size: 16,
        });

        assert!(scene.validate().is_ok());
        backend.set_canvas_scene(canvas_id, &scene).unwrap();

        let retrieved = backend.canvas_scene(canvas_id).unwrap();
        assert_eq!(retrieved.logical_width, 400.0);
        assert_eq!(retrieved.logical_height, 300.0);
        assert_eq!(retrieved.primitives.len(), 3);

        // Invalid scene size rejection
        let invalid_scene = CanvasScene::new(-10.0, 100.0);
        assert!(invalid_scene.validate().is_err());
        assert!(backend.set_canvas_scene(canvas_id, &invalid_scene).is_err());

        // Surface support
        let surface = CanvasSurface::from_rgba(2, 2, vec![255; 16]).unwrap();
        backend.set_canvas_surface(canvas_id, &surface).unwrap();
        assert_eq!(backend.canvas_surface(canvas_id).unwrap().width(), 2);
        assert_eq!(backend.canvas_surface(canvas_id).unwrap().height(), 2);

        // Reject non-canvas widget for canvas surface
        let button_id = WidgetId(302);
        backend.register_test_widget(button_id, WidgetKind::Button);
        assert!(backend.set_canvas_surface(button_id, &surface).is_err());
    }

    #[test]
    fn web_backend_hex_color_parsing() {
        assert_eq!(parse_hex_color("#ff8000"), Some((255, 128, 0)));
        assert_eq!(parse_hex_color("00ffaa"), Some((0, 255, 170)));
        assert_eq!(parse_hex_color("#000000"), Some((0, 0, 0)));
        assert_eq!(parse_hex_color("#ffffff"), Some((255, 255, 255)));
        assert_eq!(parse_hex_color("invalid"), None);
        assert_eq!(parse_hex_color("#123"), None);
    }

    #[test]
    fn web_backend_dialog_and_composite_events_dispatch() {
        let backend = WebBackend::new();
        let mut ui = Ui::new(backend);

        let link_id = WidgetId(401);
        let combo_id = WidgetId(402);
        let color_id = WidgetId(403);
        let file_id = WidgetId(404);
        let alert_id = WidgetId(405);

        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: link_id });
        ui.backend_mut().push_event(UiEvent::SelectionChanged {
            widget_id: combo_id,
            selected: Some("Option B".to_string()),
            index: Some(1),
        });
        ui.backend_mut().push_event(UiEvent::ColorSelected {
            widget_id: color_id,
            color: Some(Rgba::rgb(100, 150, 200)),
        });
        ui.backend_mut().push_event(UiEvent::SelectionChanged {
            widget_id: file_id,
            selected: Some("document.pdf".to_string()),
            index: None,
        });
        ui.backend_mut().push_event(UiEvent::Clicked {
            widget_id: alert_id,
        });

        let events = Rc::new(RefCell::new(Vec::new()));
        let events_clone = Rc::clone(&events);
        ui.dispatch_events(move |event| {
            events_clone.borrow_mut().push(event);
        })
        .unwrap();

        let recorded = events.borrow();
        assert_eq!(recorded.len(), 5);
        assert_eq!(recorded[0], UiEvent::Clicked { widget_id: link_id });
        assert_eq!(
            recorded[1],
            UiEvent::SelectionChanged {
                widget_id: combo_id,
                selected: Some("Option B".to_string()),
                index: Some(1),
            }
        );
        assert_eq!(
            recorded[2],
            UiEvent::ColorSelected {
                widget_id: color_id,
                color: Some(Rgba::rgb(100, 150, 200)),
            }
        );
        assert_eq!(
            recorded[3],
            UiEvent::SelectionChanged {
                widget_id: file_id,
                selected: Some("document.pdf".to_string()),
                index: None,
            }
        );
        assert_eq!(
            recorded[4],
            UiEvent::Clicked {
                widget_id: alert_id
            }
        );
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn web_backend_checkbox_and_radio_button_contracts() {
        let mut backend = WebBackend::new();

        // 1. Checkbox text and checked state tracking
        let check_id = WidgetId(501);
        backend.register_test_widget(check_id, WidgetKind::Checkbox);

        assert!(backend.set_text(check_id, "Enable option").is_ok());
        assert_eq!(backend.widget_text(check_id), Some("Enable option"));

        assert_eq!(backend.is_checked(check_id), None);
        assert_eq!(backend.native_read_checked(check_id).unwrap(), None);

        assert!(backend.set_checked(check_id, true).is_ok());
        assert_eq!(backend.is_checked(check_id), Some(true));
        assert_eq!(backend.native_read_checked(check_id).unwrap(), Some(true));

        assert!(backend.set_checked(check_id, false).is_ok());
        assert_eq!(backend.is_checked(check_id), Some(false));
        assert_eq!(backend.native_read_checked(check_id).unwrap(), Some(false));

        // 2. RadioButton text and checked state tracking
        let radio_id = WidgetId(502);
        backend.register_test_widget(radio_id, WidgetKind::RadioButton);

        assert!(backend.set_text(radio_id, "Enable mode").is_ok());
        assert_eq!(backend.widget_text(radio_id), Some("Enable mode"));

        assert!(backend.set_checked(radio_id, true).is_ok());
        assert_eq!(backend.is_checked(radio_id), Some(true));
        assert_eq!(backend.native_read_checked(radio_id).unwrap(), Some(true));

        // 3. Rejection of set_checked on non-checkable widgets
        let button_id = WidgetId(503);
        backend.register_test_widget(button_id, WidgetKind::Button);
        assert_eq!(
            backend.set_checked(button_id, true),
            Err(GuiError::UnsupportedWidget("set_checked"))
        );
        assert_eq!(backend.native_read_checked(button_id).unwrap(), None);

        // 4. Missing widget lookup
        let missing = WidgetId(999);
        assert_eq!(
            backend.native_read_checked(missing),
            Err(GuiError::WidgetNotFound(999))
        );

        // 5. Cleanup removes checked state
        backend.remove(check_id).unwrap();
        assert_eq!(backend.is_checked(check_id), None);
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn web_backend_radio_button_mutual_exclusion_in_group() {
        let mut backend = WebBackend::new();

        let r1 = WidgetId(601);
        let r2 = WidgetId(602);
        let r3 = WidgetId(603);

        backend.register_test_radio(r1, Some("delivery-mode"));
        backend.register_test_radio(r2, Some("delivery-mode"));
        backend.register_test_radio(r3, Some("delivery-mode"));

        assert_eq!(backend.radio_group(r1), Some("delivery-mode"));
        assert_eq!(backend.radio_group(r2), Some("delivery-mode"));
        assert_eq!(backend.radio_group(r3), Some("delivery-mode"));
        assert_eq!(
            backend.radio_group_members("delivery-mode"),
            Some(&[r1, r2, r3][..])
        );

        // Initially none is checked
        assert_eq!(backend.is_checked(r1), None);
        assert_eq!(backend.is_checked(r2), None);
        assert_eq!(backend.is_checked(r3), None);

        // Check r1
        assert!(backend.set_checked(r1, true).is_ok());
        assert_eq!(backend.is_checked(r1), Some(true));
        assert_eq!(backend.is_checked(r2), Some(false));
        assert_eq!(backend.is_checked(r3), Some(false));

        // Check r2 -> r2 becomes true, r1 becomes false
        assert!(backend.set_checked(r2, true).is_ok());
        assert_eq!(backend.is_checked(r1), Some(false));
        assert_eq!(backend.is_checked(r2), Some(true));
        assert_eq!(backend.is_checked(r3), Some(false));

        // Check r3 -> r3 becomes true, r2 becomes false
        assert!(backend.set_checked(r3, true).is_ok());
        assert_eq!(backend.is_checked(r1), Some(false));
        assert_eq!(backend.is_checked(r2), Some(false));
        assert_eq!(backend.is_checked(r3), Some(true));
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn web_backend_radio_button_independent_groups() {
        let mut backend = WebBackend::new();

        let g1_r1 = WidgetId(611);
        let g1_r2 = WidgetId(612);
        let g2_r1 = WidgetId(621);
        let g2_r2 = WidgetId(622);

        backend.register_test_radio(g1_r1, Some("group-1"));
        backend.register_test_radio(g1_r2, Some("group-1"));
        backend.register_test_radio(g2_r1, Some("group-2"));
        backend.register_test_radio(g2_r2, Some("group-2"));

        // Check g1_r1
        assert!(backend.set_checked(g1_r1, true).is_ok());
        assert_eq!(backend.is_checked(g1_r1), Some(true));
        assert_eq!(backend.is_checked(g1_r2), Some(false));

        // Check g2_r1 -> does not affect group 1
        assert!(backend.set_checked(g2_r1, true).is_ok());
        assert_eq!(backend.is_checked(g2_r1), Some(true));
        assert_eq!(backend.is_checked(g2_r2), Some(false));
        assert_eq!(backend.is_checked(g1_r1), Some(true));

        // Check g2_r2 -> unchecks g2_r1, group 1 still unchanged
        assert!(backend.set_checked(g2_r2, true).is_ok());
        assert_eq!(backend.is_checked(g2_r2), Some(true));
        assert_eq!(backend.is_checked(g2_r1), Some(false));
        assert_eq!(backend.is_checked(g1_r1), Some(true));
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn web_backend_radio_button_container_scoping_and_removal() {
        let mut backend = WebBackend::new();

        let container_a = WidgetId(630);
        let container_b = WidgetId(640);

        let ra1 = WidgetId(631);
        let ra2 = WidgetId(632);
        let rb1 = WidgetId(641);
        let rb2 = WidgetId(642);

        // Register in different containers without explicit group name
        backend.register_test_radio_scoped(ra1, Some(container_a), None);
        backend.register_test_radio_scoped(ra2, Some(container_a), None);
        backend.register_test_radio_scoped(rb1, Some(container_b), None);
        backend.register_test_radio_scoped(rb2, Some(container_b), None);

        assert_eq!(backend.radio_group(ra1), Some("ng-radio-group-630"));
        assert_eq!(backend.radio_group(ra2), Some("ng-radio-group-630"));
        assert_eq!(backend.radio_group(rb1), Some("ng-radio-group-640"));
        assert_eq!(backend.radio_group(rb2), Some("ng-radio-group-640"));

        // Mutual exclusion within container A
        assert!(backend.set_checked(ra1, true).is_ok());
        assert_eq!(backend.is_checked(ra1), Some(true));
        assert_eq!(backend.is_checked(ra2), Some(false));

        // Checking rb1 in container B does not uncheck ra1 in container A
        assert!(backend.set_checked(rb1, true).is_ok());
        assert_eq!(backend.is_checked(rb1), Some(true));
        assert_eq!(backend.is_checked(rb2), Some(false));
        assert_eq!(backend.is_checked(ra1), Some(true));

        // Checking ra2 unchecks ra1, rb1 remains checked
        assert!(backend.set_checked(ra2, true).is_ok());
        assert_eq!(backend.is_checked(ra2), Some(true));
        assert_eq!(backend.is_checked(ra1), Some(false));
        assert_eq!(backend.is_checked(rb1), Some(true));

        // Removal cleanup
        assert!(backend.remove(ra1).is_ok());
        assert_eq!(backend.radio_group(ra1), None);
        assert_eq!(backend.is_checked(ra1), None);
        assert_eq!(
            backend.radio_group_members("ng-radio-group-630"),
            Some(&[ra2][..])
        );

        assert!(backend.remove(ra2).is_ok());
        assert_eq!(backend.radio_group(ra2), None);
        assert_eq!(backend.radio_group_members("ng-radio-group-630"), None);
    }

    #[test]
    fn menu_titles_drop_mnemonic_markers() {
        assert_eq!(strip_mnemonic("&File"), "File");
        assert_eq!(strip_mnemonic("Save && Quit"), "Save & Quit");
        assert_eq!(strip_mnemonic("Help"), "Help");
    }

    #[cfg(feature = "widgets-choice")]
    #[test]
    fn checkbox_measure_includes_its_box_and_gap() {
        // Measuring only the text let the label wrap its last word.
        use native_gui_core::layout::{AvailableSpace, Size};
        let mut backend = WebBackend::new();
        let (check, label) = (WidgetId(7), WidgetId(8));
        for id in [check, label] {
            backend.set_measured_text(id, "Restore last session");
        }
        backend.widget_kinds.insert(check, WidgetKind::Checkbox);
        backend.widget_kinds.insert(label, WidgetKind::Label);
        let unbounded = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let check_size = backend
            .measure_text(check, Size::new(None, None), unbounded)
            .unwrap();
        let label_size = backend
            .measure_text(label, Size::new(None, None), unbounded)
            .unwrap();
        assert!((check_size.width - label_size.width - 21.0).abs() < 1e-4);
        assert!(check_size.height >= 20.0);
        // A known width is shared with the box, so the text gets 21 px less.
        let fixed = backend
            .measure_text(check, Size::new(Some(100.0), None), unbounded)
            .unwrap();
        assert!((fixed.width - 100.0).abs() < 1e-4);
    }

    #[cfg(feature = "widgets-containers")]
    #[test]
    fn split_pane_geometry_and_layout_overrides_preserve_8px_sash_b1749() {
        let SplitPaneGeometry {
            first: c1,
            sash,
            second: c2,
        } = compute_split_pane_geometry(
            480,
            240,
            ContainerDirection::Horizontal,
            50,
            SPLIT_SASH_PX,
        );
        assert_eq!(c1, (0, 0, 236, 240));
        assert_eq!(sash, (236, 0, 8, 240));
        assert_eq!(c2, (244, 0, 236, 240));
        assert!(c1.0 + c1.2 == sash.0 && sash.0 + sash.2 == c2.0);

        let SplitPaneGeometry {
            first: vc1,
            sash: vsash,
            second: vc2,
        } = compute_split_pane_geometry(480, 240, ContainerDirection::Vertical, 25, SPLIT_SASH_PX);
        assert_eq!(vc1, (0, 0, 480, 58));
        assert_eq!(vsash, (0, 58, 480, 8));
        assert_eq!(vc2, (0, 66, 480, 174));

        // Layout updates from core compute_layout must never overwrite SplitPane's
        // 8 px sash channel on child panes.
        let mut backend = WebBackend::new();
        let (split, left, right) = (WidgetId(210), WidgetId(211), WidgetId(212));
        backend.register_test_widget(split, WidgetKind::SplitPane);
        backend.register_test_widget(left, WidgetKind::Label);
        backend.register_test_widget(right, WidgetKind::Label);
        backend.record_split_child(split, left);
        backend.record_split_child(split, right);
        backend.set_size(split, 480, 240).unwrap();
        assert_eq!(
            backend.layout_bounds.get(&left).copied(),
            Some((0, 0, 236, 240))
        );
        assert_eq!(
            backend.layout_bounds.get(&right).copied(),
            Some((244, 0, 236, 240))
        );

        backend.set_layout_size(left, 240, 240, true, true).unwrap();
        backend.set_layout_position(right, 240, 0).unwrap();
        assert_eq!(
            backend.layout_bounds.get(&left).copied(),
            Some((0, 0, 236, 240))
        );
        assert_eq!(
            backend.layout_bounds.get(&right).copied(),
            Some((244, 0, 236, 240))
        );
    }

    #[test]
    fn label_typography_and_font_size_override_prevent_clip_b1749() {
        use native_gui_core::layout::{AvailableSpace, Size};

        assert_eq!(line_height_for_font_size_pt(24.0), "1.0");
        assert_eq!(line_height_for_font_size_pt(14.0), "1.25");

        let mut backend = WebBackend::new();
        let heading = WidgetId(70);
        backend.register_test_widget(heading, WidgetKind::Label);
        backend.set_measured_text(heading, "All Native Widgets");
        backend
            .set_theme_override(heading, ThemeOverride::FontSize(24.0))
            .unwrap();
        let unbounded = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let measured = backend
            .measure_text(heading, Size::new(None, None), unbounded)
            .unwrap();
        // 24 pt = 32 px with 1.05 leading gives 34 px single-line height, fitting
        // cleanly inside gui_example_browser's 34 px title box without 'g' descender clip.
        assert!(
            (32.0..=34.0).contains(&measured.height),
            "24pt heading height ({}) should fit 34px row with full descender box",
            measured.height
        );
        assert!(measured.width > 120.0);
        let natural = backend.natural_size(heading).unwrap();
        assert!((32..=34).contains(&natural.1));
    }

    #[test]
    fn set_font_and_row_icons_and_stock_icon_png_encoding() {
        use native_gui_core::layout::{AvailableSpace, Size};

        let data_url = WebBackend::stock_icon_png_data_url(IconRole::Folder, ThemeMode::Light);
        assert!(data_url.starts_with("data:image/png;base64,"));
        let b64 = data_url.strip_prefix("data:image/png;base64,").unwrap();
        assert!(!b64.is_empty() && b64.len().is_multiple_of(4));

        let mut backend = WebBackend::new();
        let label = WidgetId(80);
        backend.register_test_widget(label, WidgetKind::Label);
        backend.set_measured_text(label, "Selected font: Helvetica 16 pt");
        let base = backend.natural_size(label).unwrap();
        let font = FontDescriptor::new("Helvetica", 16.0).with_weight(FontWeight::Bold);
        backend.set_font(label, Some(&font)).unwrap();
        assert_eq!(backend.widget_font_size_pt(label), Some(16.0));
        let unbounded = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let scaled = backend
            .measure_text(label, Size::new(None, None), unbounded)
            .unwrap();
        assert!(scaled.height > base.1 as f32);
        backend.set_font(label, None).unwrap();
        assert_eq!(backend.widget_font_size_pt(label), None);

        #[cfg(feature = "widgets-data")]
        {
            let list = WidgetId(81);
            backend.register_test_widget(list, WidgetKind::DataList);
            backend
                .set_row_icons(list, &[Some(IconRole::Folder), Some(IconRole::File)])
                .unwrap();
            assert_eq!(
                backend.row_icons.get(&list).map(Vec::as_slice),
                Some(&[Some(IconRole::Folder), Some(IconRole::File)][..])
            );
            assert_eq!(
                backend.set_row_icons(label, &[Some(IconRole::Folder)]),
                Err(GuiError::UnsupportedWidget("set_row_icons"))
            );
        }
    }

    #[test]
    fn web_scroll_deltas_normalize_modes_and_vertical_sign() {
        // DOM_DELTA_PIXEL (0): 100px per notch, negative DOM deltaY -> positive delta_y.
        assert_eq!(web_scroll_deltas(50.0, -100.0, 0), (0.5, 1.0));
        // DOM_DELTA_LINE (1): 3 lines per notch.
        assert_eq!(web_scroll_deltas(0.0, 3.0, 1), (0.0, -1.0));
        // DOM_DELTA_PAGE (2): 1 page -> 10 notches.
        assert_eq!(web_scroll_deltas(0.0, -1.0, 2), (0.0, 10.0));
    }
}
