//! Real example scenes for the Web capture lane.
//!
//! The Web screenshot lane mounts a *named gallery example* through
//! `index.html?example=<id>&mode=bare`. Before this module the shell mounted a
//! one-control stand-in per name: the image showed a different UI than the
//! desktop `gui_*` example with the same id, so the lane was not comparable
//! with the Windows/macOS/Linux cells.
//!
//! This module is the Web-side registry for those scenes. Builders that have
//! moved to the backend-generic [`native_gui_showcase`] leaf crate are
//! delegated there; the desktop, Web, and TUI lanes therefore mount one
//! implementation instead of drifting copies. The remaining
//! builders are generic over [`Backend`] and mirror the corresponding
//! `apps/native-gui-examples/examples/gui_*.rs` construction (same window
//! title, same widget kinds, same labels, sizes, and initial properties), so
//! they can be exercised headlessly with `MockBackend` in unit tests.
//!
//! ## Why the remaining builders live here
//!
//! The desktop examples are standalone `examples/*.rs` binaries: the examples
//! package has no library target and each `main()` constructs its own backend,
//! so a wasm bundle cannot link them from this crate. The shared-builder
//! extraction is landing in dependency batches: a leaf crate that depends only
//! on `native-gui-core` (never the `native-gui` facade) is consumed by both
//! this crate and the TUI runner. The pilot batch covers three applications
//! and three demos; the follow-up batches move the rest, then this module
//! becomes a thin delegate.
//!
//! ## Settle contract
//!
//! `docs/design/tui-and-wasm-screenshot-contract.md` §5.1 fixes one page
//! global: `window.__NATIVE_GUI_CAPTURE_READY__ === true`. The shell resets it
//! to `false` before mounting; `start` additionally publishes
//! `window.__NATIVE_GUI_CAPTURE_INFO__` (example id plus the fixed
//! 1280 x 800 CSS px / DPR 1 viewport) before the mount, and
//! `window.__NATIVE_GUI_CAPTURE_READY_INFO__` at the moment the boolean turns
//! `true`. The boolean is set only after:
//!
//! 1. the real example has mounted into the bare root,
//! 2. the owned layout pass has applied final geometry (`ui.show`),
//! 3. `document.fonts.ready` has resolved (the shell awaits it and sets
//!    `window.__NATIVE_GUI_FONTS_READY__`; this module also checks
//!    `document.fonts.status`),
//! 4. two consecutive animation frames ran with no pending `UiEvent`.
//!
//! A page that fails to mount an example never sets the boolean; it publishes
//! `window.__NATIVE_GUI_CAPTURE_ERROR__` instead, so the capture harness fails
//! plainly instead of saving a fabricated image.

use native_gui_core::{Backend, ContainerDirection, GuiResult, Ui, WidgetId, WidgetKind};
// The failure scene still uses the shared container/attach helpers; every
// gallery builder itself now lives in `native-gui-showcase`.
use native_gui_showcase::{attach, container};

/// Example mounted when the URL carries no `example` query parameter.
pub const DEFAULT_EXAMPLE: &str = "gui_multi_widget";

/// Fixed capture viewport width in CSS pixels (contract §4).
pub const VIEWPORT_WIDTH: u32 = 1280;
/// Fixed capture viewport height in CSS pixels (contract §4).
pub const VIEWPORT_HEIGHT: u32 = 800;
/// Default capture device pixel ratio (contract §4). The gallery is always
/// captured at 1; scratch runs may ask the browser for another ratio, and the
/// page then reports the ratio it really got (see [`CaptureInfo::with_device_pixel_ratio`]).
pub const VIEWPORT_DEVICE_PIXEL_RATIO: u32 = 1;

/// Default DOM mount point used by `index.html`.
pub const DEFAULT_ROOT_ID: &str = "app-root";

/// Example ids this module can mount with a full-fidelity scene.
pub const SUPPORTED_EXAMPLES: &[&str] = &[
    "gui_access",
    "gui_artprov",
    "gui_background_tasks",
    "gui_calendar_planner",
    "gui_declarative_demo",
    "gui_dialog_confirm",
    "gui_download_manager",
    "gui_event_dispatch",
    "gui_folder_watcher",
    "gui_form_validation",
    "gui_gpu_paint",
    "gui_keyboard",
    "gui_menu_example",
    "gui_multi_state_tabs",
    "gui_multi_widget",
    "gui_process_monitor",
    "gui_socket_chat",
    "gui_spin_control",
    "gui_spreadsheet",
    "gui_taborder",
    "gui_tray_icon",
    "gui_batch_renamer",
    "gui_calculator",
    "gui_controls_lab",
    "gui_csv_editor",
    "gui_drawing_board",
    "gui_example_browser",
    "gui_file_manager",
    "gui_http_inspector",
    "gui_job_runner",
    "gui_log_viewer",
    "gui_markdown_editor",
    "gui_photo_gallery",
    "gui_preferences",
    "gui_sqlite_explorer",
    "gui_text_editor",
    "gui_todo_board",
    "gui_wizard",
    "gui_wysiwyg_editor",
    "gui_widget_alert_dialog",
    "gui_widget_background_colors",
    "gui_widget_button",
    "gui_widget_calendar",
    "gui_widget_canvas",
    "gui_widget_checkbox",
    "gui_widget_color_dialog",
    "gui_widget_combo_box",
    "gui_widget_container",
    "gui_widget_container_directions",
    "gui_widget_container_scroll",
    "gui_widget_data_grid",
    "gui_widget_data_list",
    "gui_widget_date_picker",
    "gui_widget_file_chooser_dialog",
    "gui_widget_font_dialog",
    "gui_widget_group_box",
    #[cfg(feature = "widgets-media")]
    "gui_widget_image",
    "gui_widget_label",
    "gui_widget_link_label",
    "gui_widget_list_view",
    "gui_widget_metal_canvas",
    "gui_widget_multi_select",
    "gui_widget_progress_bar",
    "gui_widget_radio_button",
    "gui_widget_rich_text",
    "gui_widget_separator",
    "gui_widget_slider",
    "gui_widget_spin_box",
    "gui_widget_split_pane",
    "gui_widget_tabs",
    "gui_widget_text_area",
    "gui_widget_text_input",
    "gui_widget_theme",
    "gui_widget_toolbar",
    "gui_widget_tree_view",
    "gui_widget_vulkan_canvas",
    "gui_widget_window",
];

/// Returns true when [`build_scene`] can mount `example` with full fidelity.
pub fn is_supported(example: &str) -> bool {
    native_gui_showcase::is_supported(example)
}

/// A mounted scene description shared by the Web mount and host-side tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowcaseScene {
    /// Root window widget created by the scene.
    pub window: WidgetId,
    /// Window title; identical to the desktop example's title.
    pub title: &'static str,
    /// Widgets created by the scene, including the window and root container.
    pub widget_count: usize,
}

/// Capture mode parsed from the `mode` query parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    /// Full shell: header, status bar, and instructions stay visible.
    Framed,
    /// Bare mode: only the example's own window is present in the image.
    Bare,
}

impl CaptureMode {
    /// Parses the `mode` query value. Anything other than `bare` keeps the frame.
    pub fn from_query(value: Option<&str>) -> Self {
        if value == Some("bare") {
            Self::Bare
        } else {
            Self::Framed
        }
    }
}

/// Query contract shared by `index.html` and the Rust mount.
///
/// `?example=<id>` selects the scene and `?mode=bare` strips the gallery
/// frame. Unknown parameters are ignored; an empty query keeps the defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    /// Requested example id, or an empty string when the query has none.
    pub example: String,
    /// Requested capture mode.
    pub mode: CaptureMode,
}

impl CaptureRequest {
    /// Parses the URL query string (`?a=b&c=d`, with or without the `?`).
    pub fn parse(query: &str) -> Self {
        let query = query.strip_prefix('?').unwrap_or(query);
        let mut example = String::new();
        let mut mode = CaptureMode::Framed;
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_key, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
            let key = decode_component(raw_key);
            let value = decode_component(raw_value);
            match key.as_str() {
                "example" => example = value,
                "mode" => mode = CaptureMode::from_query(Some(&value)),
                _ => {}
            }
        }
        Self { example, mode }
    }

    /// Resolves the query against the fallback name passed by the shell.
    pub fn resolve(query: &str, fallback_example: &str) -> Self {
        let mut request = Self::parse(query);
        if request.example.is_empty() {
            request.example = if fallback_example.is_empty() {
                DEFAULT_EXAMPLE.to_owned()
            } else {
                fallback_example.to_owned()
            };
        }
        request
    }
}

/// Minimal percent-decoding for query values (`%20`, `+`).
fn decode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = &raw[index + 1..index + 3];
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte as char);
                        index += 3;
                    }
                    Err(_) => {
                        out.push('%');
                        index += 1;
                    }
                }
            }
            byte => {
                out.push(byte as char);
                index += 1;
            }
        }
    }
    out
}

/// Identity and viewport of one capture, published to the page.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureInfo {
    /// Example id exactly as read from the manifest/query.
    pub example: String,
    /// Viewport width in CSS pixels.
    pub width: u32,
    /// Viewport height in CSS pixels.
    pub height: u32,
    /// Device pixel ratio used by the capture (`window.devicePixelRatio`).
    pub device_pixel_ratio: f64,
}

impl CaptureInfo {
    /// Builds the fixed contract viewport for `example`.
    pub fn new(example: &str) -> Self {
        Self {
            example: example.to_owned(),
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
            device_pixel_ratio: f64::from(VIEWPORT_DEVICE_PIXEL_RATIO),
        }
    }

    /// Same viewport, reporting the page's real device pixel ratio. A ratio
    /// that is not a positive finite number falls back to the contract's 1.
    pub fn with_device_pixel_ratio(example: &str, device_pixel_ratio: f64) -> Self {
        let mut info = Self::new(example);
        if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
            info.device_pixel_ratio = device_pixel_ratio;
        }
        info
    }

    /// Stable JSON published as `window.__NATIVE_GUI_CAPTURE_INFO__`.
    ///
    /// The shape is asserted by the host tests so the shell, the capture
    /// script, and the Rust mount cannot drift apart silently.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"example\":\"{}\",\"width\":{},\"height\":{},\"devicePixelRatio\":{}}}",
            json_escape(&self.example),
            self.width,
            self.height,
            self.device_pixel_ratio
        )
    }

    /// JSON published as `window.__NATIVE_GUI_CAPTURE_READY_INFO__` when the
    /// boolean becomes true.
    pub fn ready_json(&self) -> String {
        format!(
            "{{\"example\":\"{}\",\"width\":{},\"height\":{},\"devicePixelRatio\":{},\"emptyFrames\":2,\"fontsReady\":true}}",
            json_escape(&self.example),
            self.width,
            self.height,
            self.device_pixel_ratio
        )
    }
}

/// Escapes a JSON string value. Example ids are `[a-z0-9_]`, but the query is
/// caller-controlled, so never interpolate it raw.
fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

/// Two-empty-frame settle detector for contract §5.1.
///
/// A frame counts only when the frame is not busy (no pending or dispatched
/// `UiEvent`) **and** the document fonts are ready. Two consecutive counting
/// frames arm the hook.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SettleTracker {
    empty_frames: u8,
    ready: bool,
}

impl SettleTracker {
    /// Creates a tracker waiting for the first frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one animation frame. Returns true once the hook should fire.
    pub fn observe(&mut self, fonts_ready: bool, busy: bool) -> bool {
        if self.ready {
            return true;
        }
        if !fonts_ready || busy {
            self.empty_frames = 0;
            return false;
        }
        self.empty_frames = self.empty_frames.saturating_add(1);
        if self.empty_frames >= 2 {
            self.ready = true;
        }
        self.ready
    }

    /// Number of consecutive empty frames observed so far.
    pub fn empty_frames(&self) -> u8 {
        self.empty_frames
    }
}

// ---------------------------------------------------------------------------
// Scene builders
//
// The shared helpers and every gallery builder live in
// `native_gui_showcase`; this module is now a thin delegate.
// ---------------------------------------------------------------------------

/// Builds the full-fidelity scene for `example` into `ui`.
///
/// The returned window is not shown; callers call [`Ui::show`] and then mount
/// its DOM element into the bare root. Unknown ids return a typed error so the
/// Web mount can render a clear failure instead of a one-control stand-in.
pub fn build_scene<B: Backend>(ui: &mut Ui<B>, example: &str) -> GuiResult<ShowcaseScene> {
    // Every builder is shared with the TUI runner (and the desktop side of the
    // extraction), so the Web lane cannot drift from the shared implementation.
    let shared = native_gui_showcase::build_scene(ui, example)?;
    Ok(ShowcaseScene {
        window: shared.window,
        title: shared.title,
        widget_count: shared.widget_count,
    })
}

/// Desktop-example window titles, keyed by gallery id.
pub fn title_for(example: &str) -> Option<&'static str> {
    native_gui_showcase::title_for(example)
}

// ---------------------------------------------------------------------------
// Web mount and settle hook
// ---------------------------------------------------------------------------

/// Builds a labeled, non-interactive failure scene for an unknown example.
///
/// This is deliberately *not* a stand-in for the requested example: the label
/// names the missing builder, `window.__NATIVE_GUI_CAPTURE_ERROR__` is set, and
/// `__NATIVE_GUI_CAPTURE_READY__` stays `false`, so the capture harness fails
/// instead of writing a fabricated frame.
pub fn build_failure_scene<B: Backend>(
    ui: &mut Ui<B>,
    example: &str,
    message: &str,
) -> GuiResult<WidgetId> {
    let window = ui.create(
        WidgetKind::Window,
        Some("Native GUI Web — example unavailable"),
    )?;
    let container = container(ui, ContainerDirection::Vertical)?;
    let heading = ui.create(WidgetKind::Label, Some("Web showcase builder unavailable"))?;
    let detail = ui.create(
        WidgetKind::Label,
        Some(&format!(
            "Example `{example}` has no full-fidelity Web scene yet. {message}"
        )),
    )?;
    attach(ui, window, container)?;
    attach(ui, container, heading)?;
    attach(ui, container, detail)?;
    ui.set_layout_root(window)?;
    Ok(window)
}

/// Starts a named example on the Web lane.
///
/// The URL query (`example`, `mode`) wins over `fallback_example`, which keeps
/// the `index.html` contract working even when the shell passes a stale name.
#[cfg(target_arch = "wasm32")]
pub fn start(fallback_example: &str, root_element_id: Option<String>) -> Result<(), String> {
    let query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let request = CaptureRequest::resolve(&query, fallback_example);
    let device_pixel_ratio = web_sys::window()
        .map(|window| window.device_pixel_ratio())
        .unwrap_or(1.0);
    let info = CaptureInfo::with_device_pixel_ratio(&request.example, device_pixel_ratio);

    reset_capture_state(&info);
    apply_mode(request.mode);

    let mut ui = Ui::new(crate::WebBackend::new());
    // The Web lane has no GPU surface. Opt into the shared diagnostic
    // placeholder policy so VulkanCanvas/MetalCanvas scenes mount the labeled
    // `Web lane` placeholder instead of failing with `UnsupportedCapability`
    // (degradation policy, wired for the showcase).
    ui.set_gpu_degradation_policy(native_gui_core::GpuDegradationPolicy::DiagnosticPlaceholder);
    match build_scene(&mut ui, &request.example) {
        Ok(scene) => {
            ui.show(scene.window)
                .map_err(|error| format!("show `{}`: {error}", request.example))?;
            mount_into_root(&ui, scene.window, root_element_id.as_deref());
            if request.mode == CaptureMode::Bare {
                configure_bare_root(root_element_id.as_deref().unwrap_or(DEFAULT_ROOT_ID), &info);
            }
            run_scene(ui, info);
            Ok(())
        }
        Err(error) => {
            let message = format!("{error}");
            if let Ok(window) = build_failure_scene(&mut ui, &request.example, &message) {
                let _ = ui.show(window);
                mount_into_root(&ui, window, root_element_id.as_deref());
                // Retain the failure-scene Ui for the lifetime of the page so
                // window lifecycle listeners (`beforeunload`, `pagehide`) stay
                // alive when the browser navigates away.
                retain_failure_ui(ui);
            }
            publish_capture_error(&format!(
                "example `{}` is not available on the Web showcase: {message}",
                request.example
            ));
            // Leave READY false: a capture must fail rather than record this
            // failure scene as the example.
            Ok(())
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn retain_failure_ui(ui: Ui<crate::WebBackend>) {
    use std::cell::RefCell;
    thread_local! {
        static FAILURE_UI: RefCell<Option<Ui<crate::WebBackend>>> = const { RefCell::new(None) };
    }
    FAILURE_UI.with(|slot| {
        *slot.borrow_mut() = Some(ui);
    });
}

#[cfg(target_arch = "wasm32")]
fn run_scene(mut ui: Ui<crate::WebBackend>, info: CaptureInfo) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    type RafCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;
    let callback: RafCallback = Rc::new(RefCell::new(None));
    let schedule = Rc::clone(&callback);
    let mut tracker = SettleTracker::new();

    *callback.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        let pending_before = ui.backend().pending_event_count();
        let dispatched = ui.dispatch_events(|_| {}).unwrap_or(0);
        let pending_after = ui.backend().pending_event_count();
        let busy = pending_before > 0 || pending_after > 0 || dispatched > 0;
        if tracker.observe(fonts_ready(), busy) {
            publish_capture_ready(&info);
        }

        if let Some(window) = web_sys::window() {
            if let Some(next) = schedule.borrow().as_ref() {
                let _ = window.request_animation_frame(next.as_ref().unchecked_ref());
            }
        }
    }) as Box<dyn FnMut()>));

    if let Some(window) = web_sys::window() {
        if let Some(first) = callback.borrow().as_ref() {
            let _ = window.request_animation_frame(first.as_ref().unchecked_ref());
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn mount_into_root(ui: &Ui<crate::WebBackend>, window: WidgetId, root_element_id: Option<&str>) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let root_id = root_element_id.unwrap_or(DEFAULT_ROOT_ID);
    let Some(target) = document.get_element_by_id(root_id) else {
        return;
    };
    if let Some(element) = ui.backend().element(window) {
        let _ = target.append_child(element);
        let _ = element.set_attribute("data-native-gui-example", "true");
    }
}

#[cfg(target_arch = "wasm32")]
fn configure_bare_root(root_id: &str, info: &CaptureInfo) {
    use wasm_bindgen::JsCast;
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(root) = document
        .get_element_by_id(root_id)
        .and_then(|root| root.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let style = root.style();
        let _ = style.set_property("width", &format!("{}px", info.width));
        let _ = style.set_property("height", &format!("{}px", info.height));
        let _ = style.set_property("overflow", "hidden");
        let _ = style.set_property("box-sizing", "border-box");
    }
    if let Some(body) = document.body() {
        let _ = body.class_list().add_1("bare-mode");
        let style = body.style();
        let _ = style.set_property("margin", "0");
        let _ = style.set_property("padding", "0");
        let _ = style.set_property("background", "#ffffff");
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_mode(mode: CaptureMode) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(body) = document.body() {
        match mode {
            CaptureMode::Bare => {
                let _ = body.class_list().add_1("bare-mode");
            }
            CaptureMode::Framed => {
                let _ = body.class_list().remove_1("bare-mode");
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn reset_capture_state(info: &CaptureInfo) {
    use wasm_bindgen::JsValue;
    let Some(window) = web_sys::window() else {
        return;
    };
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_READY__"),
        &JsValue::FALSE,
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_READY_INFO__"),
        &JsValue::UNDEFINED,
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_ERROR__"),
        &JsValue::UNDEFINED,
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_INFO__"),
        &capture_info_object(info, false),
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_VIEWPORT__"),
        &JsValue::from_str(&format!(
            "{}x{}@{}",
            info.width, info.height, info.device_pixel_ratio
        )),
    );
}

#[cfg(target_arch = "wasm32")]
fn publish_capture_ready(info: &CaptureInfo) {
    use wasm_bindgen::JsValue;
    let Some(window) = web_sys::window() else {
        return;
    };
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_READY_INFO__"),
        &capture_info_object(info, true),
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_READY__"),
        &JsValue::TRUE,
    );
}

#[cfg(target_arch = "wasm32")]
fn publish_capture_error(message: &str) {
    use wasm_bindgen::JsValue;
    let Some(window) = web_sys::window() else {
        return;
    };
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_CAPTURE_ERROR__"),
        &JsValue::from_str(message),
    );
}

#[cfg(target_arch = "wasm32")]
fn capture_info_object(info: &CaptureInfo, ready: bool) -> wasm_bindgen::JsValue {
    use wasm_bindgen::JsValue;
    let object = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("example"),
        &JsValue::from_str(&info.example),
    );
    if ready {
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("emptyFrames"),
            &JsValue::from_f64(2.0),
        );
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("fontsReady"), &JsValue::TRUE);
    }
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("width"),
        &JsValue::from_f64(info.width as f64),
    );
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("height"),
        &JsValue::from_f64(info.height as f64),
    );
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("devicePixelRatio"),
        &JsValue::from_f64(info.device_pixel_ratio),
    );
    object.into()
}

#[cfg(target_arch = "wasm32")]
fn fonts_ready() -> bool {
    use wasm_bindgen::JsValue;
    let Some(window) = web_sys::window() else {
        return true;
    };
    if let Ok(flag) = js_sys::Reflect::get(
        window.as_ref(),
        &JsValue::from_str("__NATIVE_GUI_FONTS_READY__"),
    ) {
        if flag.as_bool() == Some(true) {
            return true;
        }
    }
    let Some(document) = window.document() else {
        return true;
    };
    let Ok(fonts) = js_sys::Reflect::get(document.as_ref(), &JsValue::from_str("fonts")) else {
        return true;
    };
    if fonts.is_undefined() || fonts.is_null() {
        return true;
    }
    match js_sys::Reflect::get(&fonts, &JsValue::from_str("status")) {
        Ok(status) => status.as_string().is_none_or(|status| status == "loaded"),
        Err(_) => true,
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;

    #[test]
    fn capture_info_matches_the_fixed_contract_viewport() {
        let info = CaptureInfo::new("gui_widget_button");
        assert_eq!(
            info.to_json(),
            "{\"example\":\"gui_widget_button\",\"width\":1280,\"height\":800,\"devicePixelRatio\":1}"
        );
        assert!(info.ready_json().contains("\"emptyFrames\":2"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_core::ThemeMode;
    #[cfg(feature = "widgets-pickers")]
    use native_gui_core::{CalendarDate, CalendarFirstDayOfWeek};
    use native_gui_mock::MockBackend;

    #[test]
    fn query_contract_parses_example_and_bare_mode() {
        let bare = CaptureRequest::parse("?mode=bare&example=gui_widget_button");
        assert_eq!(bare.example, "gui_widget_button");
        assert_eq!(bare.mode, CaptureMode::Bare);

        let default = CaptureRequest::resolve("", "gui_multi_widget");
        assert_eq!(default.example, "gui_multi_widget");
        assert_eq!(default.mode, CaptureMode::Framed);

        let nested = CaptureRequest::parse("?example=gui_widget_tabs&mode=bare&extra=1");
        assert_eq!(nested.example, "gui_widget_tabs");
        assert_eq!(nested.mode, CaptureMode::Bare);
    }

    #[test]
    fn capture_info_serializes_id_and_viewport() {
        let info = CaptureInfo::new("gui_multi_widget");
        assert_eq!(
            info.to_json(),
            "{\"example\":\"gui_multi_widget\",\"width\":1280,\"height\":800,\"devicePixelRatio\":1}"
        );
        let ready = info.ready_json();
        assert!(ready.contains("\"example\":\"gui_multi_widget\""));
        assert!(ready.contains("\"width\":1280"));
        assert!(ready.contains("\"height\":800"));
        assert!(ready.contains("\"fontsReady\":true"));
    }

    #[test]
    fn capture_info_reports_a_scaled_device_pixel_ratio() {
        let info = CaptureInfo::with_device_pixel_ratio("gui_widget_button", 1.5);
        assert_eq!(
            info.to_json(),
            "{\"example\":\"gui_widget_button\",\"width\":1280,\"height\":800,\"devicePixelRatio\":1.5}"
        );
        let doubled = CaptureInfo::with_device_pixel_ratio("gui_widget_button", 2.0);
        assert!(doubled.to_json().ends_with("\"devicePixelRatio\":2}"));
        let bogus = CaptureInfo::with_device_pixel_ratio("gui_widget_button", f64::NAN);
        assert_eq!(bogus, CaptureInfo::new("gui_widget_button"));
    }

    #[test]
    fn capture_info_escapes_hostile_example_ids() {
        let info = CaptureInfo::new("bad\"id\\");
        assert!(info.to_json().contains("bad\\\"id\\\\"));
    }

    #[test]
    fn settle_requires_fonts_and_two_empty_frames() {
        let mut tracker = SettleTracker::new();
        assert!(!tracker.observe(false, false));
        assert!(!tracker.observe(true, true));
        assert!(!tracker.observe(true, false));
        assert!(!tracker.observe(true, true));
        assert_eq!(tracker.empty_frames(), 0);
        assert!(!tracker.observe(true, false));
        assert_eq!(tracker.empty_frames(), 1);
        assert!(tracker.observe(true, false));
        assert_eq!(tracker.empty_frames(), 2);
        assert!(tracker.observe(false, true), "once ready stays ready");
    }

    #[test]
    fn every_supported_example_has_a_builder_and_title() {
        for example in SUPPORTED_EXAMPLES {
            assert!(is_supported(example), "{example}");
            assert!(title_for(example).is_some(), "{example}");
        }
    }

    #[test]
    fn unknown_example_is_not_supported() {
        assert!(!is_supported("gui_not_an_example"));
        let mut ui = Ui::new(MockBackend::default());
        let error = build_scene(&mut ui, "gui_not_an_example")
            .expect_err("unknown examples must not get a stand-in scene");
        assert!(error.to_string().contains("gui_not_an_example"));
    }

    #[test]
    fn failure_scene_is_labeled_and_does_not_impersonate_the_example() {
        let mut ui = Ui::new(MockBackend::default());
        let window = build_failure_scene(&mut ui, "gui_missing", "no builder").expect("scene");
        assert_eq!(
            ui.widget(window).and_then(|spec| spec.text.clone()),
            Some("Native GUI Web — example unavailable".to_owned())
        );
        assert!(ui.widget_count() >= 4);
    }

    fn build(example: &str) -> (Ui<MockBackend>, ShowcaseScene) {
        let mut ui = Ui::new(MockBackend::default());
        let scene = build_scene(&mut ui, example).expect("supported example must build");
        (ui, scene)
    }

    fn children(ui: &Ui<MockBackend>, parent: WidgetId) -> Vec<WidgetId> {
        let mut ids: Vec<WidgetId> = ui
            .backend()
            .created
            .values()
            .filter(|spec| spec.parent == Some(parent))
            .map(|spec| spec.id)
            .collect();
        ids.sort_by_key(|id| id.0);
        ids
    }

    fn find_kind(ui: &Ui<MockBackend>, kind: WidgetKind) -> Option<WidgetId> {
        ui.backend()
            .created
            .values()
            .find(|spec| spec.kind == kind)
            .map(|spec| spec.id)
    }

    #[test]
    fn widget_scenes_match_desktop_titles_and_shape() {
        for example in SUPPORTED_EXAMPLES {
            let (ui, scene) = build(example);
            assert_eq!(
                ui.widget(scene.window)
                    .and_then(|spec| spec.text.as_deref()),
                Some(scene.title),
                "{example} window title"
            );
            assert!(
                scene.widget_count >= 3,
                "{example} should mount a real tree"
            );
        }
    }

    #[test]
    fn simple_widget_scenes_match_the_desktop_examples() {
        let (ui, scene) = build("gui_widget_button");
        assert_eq!(scene.title, "Button widget example");
        assert_eq!(scene.widget_count, 3, "window + container + button");
        assert_eq!(
            ui.widget(scene.window).and_then(|spec| spec.size),
            Some((360, 140))
        );

        #[cfg(feature = "widgets-range")]
        {
            let (ui, _) = build("gui_widget_slider");
            let slider = find_kind(&ui, WidgetKind::Slider).expect("slider");
            assert_eq!(ui.widget(slider).and_then(|spec| spec.value), Some(35));
            assert_eq!(
                ui.widget(slider).map(|spec| spec.kind),
                Some(WidgetKind::Slider)
            );
        }
    }

    #[test]
    fn multi_widget_scene_contains_all_desktop_controls() {
        let (ui, scene) = build("gui_multi_widget");
        assert_eq!(scene.title, "Multi-widget example");
        let container = children(&ui, scene.window)
            .into_iter()
            .next()
            .expect("container");
        let kinds: Vec<WidgetKind> = children(&ui, container)
            .iter()
            .filter_map(|id| ui.widget(*id).map(|spec| spec.kind))
            .collect();
        #[allow(unused_mut)]
        let mut expected = vec![WidgetKind::Label, WidgetKind::Button];
        #[cfg(feature = "widgets-text")]
        expected.push(WidgetKind::TextArea);
        #[cfg(not(feature = "widgets-text"))]
        expected.push(WidgetKind::Label);
        #[cfg(feature = "widgets-choice")]
        {
            expected.push(WidgetKind::Checkbox);
            expected.push(WidgetKind::ComboBox);
        }
        #[cfg(feature = "widgets-range")]
        expected.push(WidgetKind::ProgressBar);
        assert_eq!(kinds, expected);
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn data_grid_scene_mounts_rows_and_toolbar() {
        let (ui, _) = build("gui_widget_data_grid");
        let grid = find_kind(&ui, WidgetKind::DataGrid).expect("grid");
        let rows = ui
            .widget(grid)
            .map(|spec| spec.data_grid_rows.clone())
            .expect("grid rows");
        // A header row plus the desktop example's five tasks.
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0], ["ID", "Task", "Owner", "Status", "Priority"]);
        assert_eq!(rows[1][2], "Mina");
        assert!(find_kind(&ui, WidgetKind::Toolbar).is_some());
        #[cfg(feature = "widgets-text")]
        assert!(find_kind(&ui, WidgetKind::TextInput).is_some());
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_input_scene_has_the_completion_corpus_and_event_log() {
        let (ui, scene) = build("gui_widget_text_input");
        assert_eq!(scene.title, "TextInput completion");
        let input = find_kind(&ui, WidgetKind::TextInput).expect("input");
        assert_eq!(
            ui.widget(input).map(|spec| spec.completion_items.len()),
            Some(30)
        );
        assert!(find_kind(&ui, WidgetKind::TextArea).is_some());
    }

    #[test]
    fn capture_failure_scene_is_never_signaled_as_ready() {
        // SettleTracker never arms for a scene that was not built: the mount
        // path leaves READY false and publishes __NATIVE_GUI_CAPTURE_ERROR__.
        // This host-side test pins the error string contract used by the shell.
        let mut ui = Ui::new(MockBackend::default());
        let error = build_scene(&mut ui, "gui_widget_unknown").expect_err("unsupported");
        let message =
            format!("example `gui_widget_unknown` is not available on the Web showcase: {error}");
        assert!(message.contains("gui_widget_unknown"));
        assert!(message.contains("not available"));
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn tree_view_scene_populates_hierarchical_items() {
        // An empty `tree_items` renders an empty `<ul>`; the capture was blank
        // before the scene described the real Root/Child hierarchy.
        let (ui, _) = build("gui_widget_tree_view");
        let tree = find_kind(&ui, WidgetKind::TreeView).expect("tree");
        let items = ui.widget(tree).map(|spec| spec.tree_items.clone()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "Root");
        assert_eq!(
            items[0]
                .children
                .iter()
                .map(|child| child.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Child A", "Child B"]
        );
    }

    #[cfg(feature = "widgets-media")]
    #[test]
    fn image_scene_uses_a_self_contained_data_uri() {
        let (ui, _) = build("gui_widget_image");
        let image = find_kind(&ui, WidgetKind::Image).expect("image");
        let source = ui
            .widget(image)
            .and_then(|spec| spec.image_source.as_deref())
            .expect("image source");
        // The scene embeds the desktop example's own picture
        // (examples/assets/image.png) as a data URI, because the Web shell
        // cannot serve that path; the old stand-in SVG showed a different
        // image from every other lane.
        assert!(
            source.starts_with("data:image/png;base64,iVBORw0KGgo"),
            "expected the embedded desktop PNG: {}",
            &source[..source.len().min(48)]
        );
    }

    #[test]
    fn menu_scene_attaches_its_menu_bar_to_the_window() {
        // The Web lane drew no menu bar; the scene must hand both
        // menus to the backend so the bar can be rendered.
        let (ui, scene) = build("gui_menu_example");
        let submenus = ui.backend().menu_submenu_slots.len();
        assert!(
            submenus >= 2,
            "Help and File menus expected, got {submenus}"
        );
        let window = ui.widget(scene.window).expect("window");
        assert_eq!(window.size, Some((540, 320)));
    }

    #[test]
    fn calendar_and_theme_scenes_exercise_the_dom_setters() {
        #[cfg(feature = "widgets-pickers")]
        {
            let (ui, _) = build("gui_widget_calendar");
            let calendar = find_kind(&ui, WidgetKind::Calendar).expect("calendar");
            let spec = ui.widget(calendar).expect("calendar spec");
            assert_eq!(
                spec.calendar_selected_dates,
                vec![CalendarDate::new(2026, 10, 3)]
            );
            assert_eq!(
                spec.calendar_first_day_of_week,
                CalendarFirstDayOfWeek::Monday
            );
        }

        let (ui, _) = build("gui_widget_theme");
        let override_count: usize = ui
            .backend()
            .created
            .values()
            .map(|spec| ui.theme_overrides(spec.id).len())
            .sum();
        assert_eq!(override_count, 3);
        assert_eq!(ui.theme_mode(), ThemeMode::Dark);
    }

    #[test]
    fn every_demo_manifest_id_has_a_builder() {
        for example in [
            "gui_access",
            "gui_artprov",
            "gui_background_tasks",
            "gui_calendar_planner",
            "gui_declarative_demo",
            "gui_download_manager",
            "gui_event_dispatch",
            "gui_folder_watcher",
            "gui_form_validation",
            "gui_gpu_paint",
            "gui_keyboard",
            "gui_menu_example",
            "gui_multi_state_tabs",
            "gui_process_monitor",
            "gui_socket_chat",
            "gui_spin_control",
            "gui_spreadsheet",
            "gui_taborder",
            "gui_tray_icon",
        ] {
            assert!(is_supported(example), "missing builder for {example}");
            let (ui, scene) = build(example);
            assert!(
                scene.widget_count >= 4,
                "{example} mounted only {} widgets",
                scene.widget_count
            );
            assert!(ui.widget(scene.window).is_some(), "{example} window");
        }
    }

    #[test]
    fn demo_scenes_mount_the_desktop_sample_data() {
        #[cfg(feature = "widgets-data")]
        {
            let (ui, _) = build("gui_access");
            let lists: Vec<_> = ui
                .backend()
                .created
                .values()
                .filter(|spec| spec.kind == WidgetKind::DataList)
                .collect();
            assert!(
                lists.iter().any(|spec| spec.data_list_items.len() == 9
                    && spec.data_list_items[0].contains("role=window")),
                "the accessibility inspector readout should be populated"
            );

            let (ui, _) = build("gui_spreadsheet");
            let grid = find_kind(&ui, WidgetKind::DataGrid).expect("grid");
            let rows = ui
                .widget(grid)
                .map(|spec| spec.data_grid_rows.clone())
                .unwrap();
            assert_eq!(rows.len(), 6);
            assert_eq!(rows[0][0], "Item");
            assert_eq!(rows[5][0], "TOTAL");
        }

        #[cfg(feature = "widgets-pickers")]
        {
            let (ui, _) = build("gui_calendar_planner");
            let picker = find_kind(&ui, WidgetKind::DatePicker).expect("date picker");
            assert_eq!(
                ui.widget(picker)
                    .and_then(|spec| spec.date_value.as_deref()),
                Some("2026-09-15")
            );
        }

        #[cfg(feature = "widgets-canvas")]
        {
            let (ui, _) = build("gui_gpu_paint");
            assert!(find_kind(&ui, WidgetKind::VulkanCanvas).is_some());
        }

        let (ui, _) = build("gui_tray_icon");
        assert!(ui.widget_count() >= 8);
    }

    #[test]
    fn every_application_manifest_id_has_a_builder() {
        for example in [
            "gui_batch_renamer",
            "gui_calculator",
            "gui_controls_lab",
            "gui_csv_editor",
            "gui_drawing_board",
            "gui_example_browser",
            "gui_file_manager",
            "gui_http_inspector",
            "gui_job_runner",
            "gui_log_viewer",
            "gui_markdown_editor",
            "gui_photo_gallery",
            "gui_preferences",
            "gui_sqlite_explorer",
            "gui_text_editor",
            "gui_todo_board",
            "gui_wizard",
            "gui_wysiwyg_editor",
        ] {
            assert!(is_supported(example), "missing builder for {example}");
            let (ui, scene) = build(example);
            assert!(
                scene.widget_count >= 6,
                "{example} mounted only {} widgets",
                scene.widget_count
            );
            assert!(ui.widget(scene.window).is_some(), "{example} window");
        }
    }

    #[test]
    fn application_scenes_mount_the_bundled_sample_data() {
        #[cfg(feature = "widgets-data")]
        {
            let (ui, _) = build("gui_csv_editor");
            let grid = find_kind(&ui, WidgetKind::DataGrid).expect("csv grid");
            let rows = ui
                .widget(grid)
                .map(|spec| spec.data_grid_rows.clone())
                .unwrap();
            assert_eq!(rows.len(), 10);
            assert_eq!(rows[0][0], "deal_id");
            assert_eq!(rows[1][1], "Vandelay Imports");

            let (ui, _) = build("gui_sqlite_explorer");
            let grid = find_kind(&ui, WidgetKind::DataGrid).expect("sqlite grid");
            let rows = ui
                .widget(grid)
                .map(|spec| spec.data_grid_rows.clone())
                .unwrap();
            // Header plus the first page of the Northwind Outfitters users
            // table, as the desktop lanes show it (r6b review finding 8).
            assert_eq!(rows.len(), 11);
            assert_eq!(rows[0][0], "id");
            assert_eq!(rows[3][1], "田中 太郎");

            let (ui, _) = build("gui_job_runner");
            let lists: Vec<_> = ui
                .backend()
                .created
                .values()
                .filter(|spec| spec.kind == WidgetKind::DataList)
                .collect();
            assert!(
                lists.iter().any(|spec| spec.data_list_items.len() == 6
                    && spec.data_list_items[0].contains("cargo-check")),
                "job runner should list the six demo jobs"
            );
        }

        let (ui, _) = build("gui_calculator");
        assert!(find_kind(&ui, WidgetKind::Button).is_some());
        assert_eq!(ui.theme_mode(), ThemeMode::Dark);

        #[cfg(feature = "widgets-data")]
        {
            let (ui, _) = build("gui_todo_board");
            let done_lists: Vec<_> = ui
                .backend()
                .created
                .values()
                .filter(|spec| {
                    spec.kind == WidgetKind::DataList
                        && spec
                            .data_list_items
                            .iter()
                            .any(|row| row == "Add the mock counterpart")
                })
                .collect();
            assert_eq!(done_lists.len(), 1, "the Done column keeps its task");
        }

        #[cfg(feature = "widgets-canvas")]
        {
            let (ui, _) = build("gui_wysiwyg_editor");
            let canvas = find_kind(&ui, WidgetKind::Canvas).expect("design canvas");
            assert_eq!(
                ui.widget(canvas).map(|spec| spec
                    .canvas_scene
                    .as_ref()
                    .map(|scene| scene.primitives.len())),
                Some(Some(5))
            );
        }
    }
}
