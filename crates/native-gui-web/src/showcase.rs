//! Real example scenes for the Web capture lane (B-1187).
//!
//! The Web screenshot lane mounts a *named gallery example* through
//! `index.html?example=<id>&mode=bare`. Before this module the shell mounted a
//! one-control stand-in per name: the image showed a different UI than the
//! desktop `gui_*` example with the same id, so the lane was not comparable
//! with the Windows/macOS/Linux cells.
//!
//! This module is the Web-side registry for those scenes. Every builder below
//! mirrors the corresponding `apps/native-gui-examples/examples/gui_*.rs`
//! construction (same window title, same widget kinds, same labels, sizes,
//! and initial properties) and is generic over [`Backend`], so the exact same
//! builder can be exercised headlessly with `MockBackend` in unit tests.
//!
//! ## Why the builders live here
//!
//! The desktop examples are standalone `examples/*.rs` binaries: the examples
//! package has no library target and each `main()` constructs its own backend,
//! so a wasm bundle cannot link them from this crate. Extractible app-state
//! builders (`common/showcase_editors.rs`, `common/keyboard_core.rs`, …) use
//! the `native_gui` facade, which depends on this crate — importing them here
//! would form a package cycle. The shared-builder extraction that would let
//! desktop and Web call one function is therefore an `apps/**` change and is
//! recorded as a follow-up rather than silently duplicated. Until then this
//! module is the thinnest possible Web mount: one builder per example id,
//! byte-for-byte matching the desktop example's widget tree.
//!
//! ## Settle contract
//!
//! [`docs/design/tui-and-wasm-screenshot-contract.md`] §5.1 fixes one page
//! global: `window.__NATIVE_GUI_CAPTURE_READY__ === true`. The shell resets it
//! to `false` before mounting; [`start`] additionally publishes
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
//! honestly instead of saving a fabricated image.

use native_gui_core::{
    Backend, CalendarDate, CalendarFirstDayOfWeek, CanvasPrimitive, CanvasRect, CanvasScene, Color,
    ColorDialogData, ContainerDirection, FontDescriptor, FontDialogData, GuiError, GuiResult,
    IconRole, Rgba, Theme, ThemeMode, ThemeOverride, ToolDisplay, ToolId, ToolSpec, ToolbarItem,
    ToolbarOrientation, TreeItem, Ui, WidgetId, WidgetKind,
};

/// Example mounted when the URL carries no `example` query parameter.
pub const DEFAULT_EXAMPLE: &str = "gui_multi_widget";

/// Fixed capture viewport width in CSS pixels (contract §4).
pub const VIEWPORT_WIDTH: u32 = 1280;
/// Fixed capture viewport height in CSS pixels (contract §4).
pub const VIEWPORT_HEIGHT: u32 = 800;
/// Fixed capture device pixel ratio (contract §4).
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
    "gui_widget_progress_bar",
    "gui_widget_radio_button",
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
    SUPPORTED_EXAMPLES.contains(&example)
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
    Chrome,
    /// Bare mode: only the example's own window is present in the image.
    Bare,
}

impl CaptureMode {
    /// Parses the `mode` query value. Anything other than `bare` keeps chrome.
    pub fn from_query(value: Option<&str>) -> Self {
        if value == Some("bare") {
            Self::Bare
        } else {
            Self::Chrome
        }
    }
}

/// Query contract shared by `index.html` and the Rust mount.
///
/// `?example=<id>` selects the scene and `?mode=bare` strips the gallery
/// chrome. Unknown parameters are ignored; an empty query keeps the defaults.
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
        let mut mode = CaptureMode::Chrome;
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureInfo {
    /// Example id exactly as read from the manifest/query.
    pub example: String,
    /// Viewport width in CSS pixels.
    pub width: u32,
    /// Viewport height in CSS pixels.
    pub height: u32,
    /// Device pixel ratio used by the capture.
    pub device_pixel_ratio: u32,
}

impl CaptureInfo {
    /// Builds the fixed contract viewport for `example`.
    pub fn new(example: &str) -> Self {
        Self {
            example: example.to_owned(),
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
            device_pixel_ratio: VIEWPORT_DEVICE_PIXEL_RATIO,
        }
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
// ---------------------------------------------------------------------------

fn window<B: Backend>(ui: &mut Ui<B>, title: &str) -> GuiResult<WidgetId> {
    ui.create(WidgetKind::Window, Some(title))
}

fn container<B: Backend>(ui: &mut Ui<B>, direction: ContainerDirection) -> GuiResult<WidgetId> {
    let id = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(id, direction)?;
    Ok(id)
}

fn attach<B: Backend>(ui: &mut Ui<B>, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
    ui.attach(parent, child)
}

/// Creates a window with one vertical root container.
fn frame<B: Backend>(
    ui: &mut Ui<B>,
    title: &str,
    size: Option<(i32, i32)>,
) -> GuiResult<(WidgetId, WidgetId)> {
    let window_id = window(ui, title)?;
    if let Some((width, height)) = size {
        ui.set_size(window_id, width, height)?;
    }
    let root = container(ui, ContainerDirection::Vertical)?;
    attach(ui, window_id, root)?;
    Ok((window_id, root))
}

/// Creates `kind` under `parent` with optional text.
fn child<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    kind: WidgetKind,
    text: Option<&str>,
) -> GuiResult<WidgetId> {
    let id = ui.create(kind, text)?;
    attach(ui, parent, id)?;
    Ok(id)
}

/// Creates a horizontal container under `parent`.
fn row<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId> {
    let id = container(ui, ContainerDirection::Horizontal)?;
    attach(ui, parent, id)?;
    Ok(id)
}

/// Creates a vertical container under `parent`.
fn column<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId> {
    let id = container(ui, ContainerDirection::Vertical)?;
    attach(ui, parent, id)?;
    Ok(id)
}

/// Creates a data list pre-populated with borrowed rows.
fn list<B: Backend>(ui: &mut Ui<B>, parent: WidgetId, rows: &[&str]) -> GuiResult<WidgetId> {
    let items = ui.create(WidgetKind::DataList, None)?;
    attach(ui, parent, items)?;
    let owned: Vec<String> = rows.iter().map(|row| (*row).to_owned()).collect();
    ui.set_data_list_items(items, &owned)?;
    Ok(items)
}

/// Creates a horizontal row with a checkbox and a visible text label. The Web
/// backend maps `Checkbox` to a bare `<input type="checkbox">`, so the scenes
/// pair it with the example's label to keep the control's text visible.
fn checkbox_row<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    text: &str,
    checked: bool,
) -> GuiResult<(WidgetId, WidgetId)> {
    let row_id = row(ui, parent)?;
    ui.set_container_gap(row_id, 6)?;
    let check = child(ui, row_id, WidgetKind::Checkbox, Some(text))?;
    ui.set_size(check, 22, 22)?;
    ui.set_checked(check, checked)?;
    let label = child(ui, row_id, WidgetKind::Label, Some(text))?;
    ui.set_min_size(label, 0, 20)?;
    Ok((row_id, check))
}

/// Builds the full-fidelity scene for `example` into `ui`.
///
/// The returned window is not shown; callers call [`Ui::show`] and then mount
/// its DOM element into the bare root. Unknown ids return a typed error so the
/// Web mount can render an honest failure instead of a one-control stand-in.
pub fn build_scene<B: Backend>(ui: &mut Ui<B>, example: &str) -> GuiResult<ShowcaseScene> {
    let title = title_for(example).ok_or_else(|| {
        GuiError::Backend(format!("no Web showcase builder for example `{example}`"))
    })?;
    let before = ui.widget_count();
    let window = match example {
        "gui_batch_renamer" => scene_batch_renamer(ui)?,
        "gui_calculator" => scene_calculator(ui)?,
        "gui_controls_lab" => scene_controls_lab(ui)?,
        "gui_csv_editor" => scene_csv_editor(ui)?,
        "gui_drawing_board" => scene_drawing_board(ui)?,
        "gui_example_browser" => scene_example_browser(ui)?,
        "gui_file_manager" => scene_file_manager(ui)?,
        "gui_http_inspector" => scene_http_inspector(ui)?,
        "gui_job_runner" => scene_job_runner(ui)?,
        "gui_log_viewer" => scene_log_viewer(ui)?,
        "gui_markdown_editor" => scene_markdown_editor(ui)?,
        "gui_photo_gallery" => scene_photo_gallery(ui)?,
        "gui_preferences" => scene_preferences(ui)?,
        "gui_sqlite_explorer" => scene_sqlite_explorer(ui)?,
        "gui_text_editor" => scene_text_editor(ui)?,
        "gui_todo_board" => scene_todo_board(ui)?,
        "gui_wizard" => scene_wizard(ui)?,
        "gui_wysiwyg_editor" => scene_wysiwyg_editor(ui)?,
        "gui_access" => scene_access(ui)?,
        "gui_artprov" => scene_artprov(ui)?,
        "gui_background_tasks" => scene_background_tasks(ui)?,
        "gui_calendar_planner" => scene_calendar_planner(ui)?,
        "gui_declarative_demo" => scene_declarative_demo(ui)?,
        "gui_dialog_confirm" => scene_dialog_confirm(ui)?,
        "gui_download_manager" => scene_download_manager(ui)?,
        "gui_event_dispatch" => scene_event_dispatch(ui)?,
        "gui_folder_watcher" => scene_folder_watcher(ui)?,
        "gui_form_validation" => scene_form_validation(ui)?,
        "gui_gpu_paint" => scene_gpu_paint(ui)?,
        "gui_keyboard" => scene_keyboard(ui)?,
        "gui_menu_example" => scene_menu_example(ui)?,
        "gui_multi_state_tabs" => scene_multi_state_tabs(ui)?,
        "gui_multi_widget" => scene_multi_widget(ui)?,
        "gui_process_monitor" => scene_process_monitor(ui)?,
        "gui_socket_chat" => scene_socket_chat(ui)?,
        "gui_spin_control" => scene_spin_control(ui)?,
        "gui_spreadsheet" => scene_spreadsheet(ui)?,
        "gui_taborder" => scene_taborder(ui)?,
        "gui_tray_icon" => scene_tray_icon(ui)?,
        "gui_widget_alert_dialog" => scene_alert_dialog(ui)?,
        "gui_widget_background_colors" => scene_background_colors(ui)?,
        "gui_widget_button" => scene_button(ui)?,
        "gui_widget_calendar" => scene_calendar(ui)?,
        "gui_widget_checkbox" => scene_checkbox(ui)?,
        "gui_widget_color_dialog" => scene_color_dialog(ui)?,
        "gui_widget_combo_box" => scene_combo_box(ui)?,
        "gui_widget_container" => scene_container(ui)?,
        "gui_widget_container_directions" => scene_container_directions(ui)?,
        "gui_widget_container_scroll" => scene_container_scroll(ui)?,
        "gui_widget_data_grid" => scene_data_grid(ui)?,
        "gui_widget_data_list" => scene_data_list(ui)?,
        "gui_widget_date_picker" => scene_date_picker(ui)?,
        "gui_widget_file_chooser_dialog" => scene_file_chooser_dialog(ui)?,
        "gui_widget_font_dialog" => scene_font_dialog(ui)?,
        "gui_widget_group_box" => scene_group_box(ui)?,
        #[cfg(feature = "widgets-media")]
        "gui_widget_image" => scene_image(ui)?,
        "gui_widget_label" => scene_label(ui)?,
        "gui_widget_link_label" => scene_link_label(ui)?,
        "gui_widget_list_view" => scene_list_view(ui)?,
        "gui_widget_metal_canvas" => scene_metal_canvas(ui)?,
        "gui_widget_progress_bar" => scene_progress_bar(ui)?,
        "gui_widget_radio_button" => scene_radio_button(ui)?,
        "gui_widget_separator" => scene_separator(ui)?,
        "gui_widget_slider" => scene_slider(ui)?,
        "gui_widget_spin_box" => scene_spin_box(ui)?,
        "gui_widget_split_pane" => scene_split_pane(ui)?,
        "gui_widget_tabs" => scene_tabs(ui)?,
        "gui_widget_text_area" => scene_text_area(ui)?,
        "gui_widget_text_input" => scene_text_input(ui)?,
        "gui_widget_theme" => scene_theme(ui)?,
        "gui_widget_toolbar" => scene_toolbar(ui)?,
        "gui_widget_tree_view" => scene_tree_view(ui)?,
        "gui_widget_vulkan_canvas" => scene_vulkan_canvas(ui)?,
        "gui_widget_window" => scene_window(ui)?,
        _ => unreachable!("title_for and build_scene registry disagree"),
    };
    ui.set_layout_root(window)?;
    Ok(ShowcaseScene {
        window,
        title,
        widget_count: ui.widget_count().saturating_sub(before),
    })
}

/// Desktop-example window titles, keyed by gallery id.
pub fn title_for(example: &str) -> Option<&'static str> {
    Some(match example {
        "gui_batch_renamer" => "Batch Renamer - Preview Only",
        "gui_calculator" => "Calculator",
        "gui_controls_lab" => "Controls Lab",
        "gui_csv_editor" => "CSV Workbench",
        "gui_drawing_board" => "Drawing Board",
        "gui_example_browser" => "native-gui Example Browser",
        "gui_file_manager" => "File Manager",
        "gui_http_inspector" => "HTTP Inspector",
        "gui_job_runner" => "Job Runner & Build Dashboard",
        "gui_log_viewer" => "Log Viewer",
        "gui_markdown_editor" => "Untitled.md — Markdown Editor",
        "gui_photo_gallery" => "Photo Gallery",
        "gui_preferences" => "Preferences",
        "gui_sqlite_explorer" => "SQLite Explorer (Read-Only)",
        "gui_text_editor" => "Text Editor",
        "gui_todo_board" => "Task Board — Native GUI",
        "gui_wizard" => "Setup Wizard",
        "gui_wysiwyg_editor" => "WYSIWYG Designer",
        "gui_access" => "Accessibility inspector — accessible names, roles, state (CAP-001)",
        "gui_artprov" => "Stock art & icon provider — role / DPI / theme resolution (CAP-004d)",
        "gui_background_tasks" => "Background tasks",
        "gui_calendar_planner" => "Calendar Planner",
        "gui_declarative_demo" => "Declarative Native UI",
        "gui_dialog_confirm" => "Confirm Dialog Example",
        "gui_download_manager" => "Download manager",
        "gui_event_dispatch" => "Event dispatch example",
        "gui_folder_watcher" => "Folder Watcher",
        "gui_form_validation" => "Form Validation Errors",
        "gui_gpu_paint" => "GPU Canvas Demo",
        "gui_keyboard" => "Keyboard & IME — key/char ordering (CAP-002c)",
        "gui_menu_example" => "Native menu example",
        "gui_multi_state_tabs" => "System Configuration - Advanced Settings",
        "gui_multi_widget" => "Multi-widget example",
        "gui_process_monitor" => "Process monitor",
        "gui_socket_chat" => "Socket chat",
        "gui_spin_control" => "Spin control example",
        "gui_spreadsheet" => "Spreadsheet",
        "gui_taborder" => "Tab order — focus traversal (CAP-002)",
        "gui_tray_icon" => "Native GUI System Tray & Daemon Service (CAP-006)",
        "gui_widget_alert_dialog" => "AlertDialog widget example",
        "gui_widget_background_colors" => "Widget background colors",
        "gui_widget_button" => "Button widget example",
        "gui_widget_calendar" => "Calendar widget example",
        "gui_widget_checkbox" => "Checkbox widget example",
        "gui_widget_color_dialog" => "ColorDialog widget example",
        "gui_widget_combo_box" => "ComboBox widget example",
        "gui_widget_container" => "Container widget example",
        "gui_widget_container_directions" => "Container directions example",
        "gui_widget_container_scroll" => "Container scroll example",
        "gui_widget_data_grid" => "DataGrid widget example",
        "gui_widget_data_list" => "DataList widget example",
        "gui_widget_date_picker" => "DatePicker widget example",
        "gui_widget_file_chooser_dialog" => "FileChooserDialog widget example",
        "gui_widget_font_dialog" => "FontDialog widget example",
        "gui_widget_group_box" => "GroupBox widget example",
        #[cfg(feature = "widgets-media")]
        "gui_widget_image" => "Image widget example",
        "gui_widget_label" => "Label widget example",
        "gui_widget_link_label" => "LinkLabel widget example",
        "gui_widget_list_view" => "ListView widget example",
        "gui_widget_metal_canvas" => "Metal canvas example",
        "gui_widget_progress_bar" => "ProgressBar widget example",
        "gui_widget_radio_button" => "RadioButton widget example",
        "gui_widget_separator" => "Separator widget example",
        "gui_widget_slider" => "Slider widget example",
        "gui_widget_spin_box" => "SpinBox widget example",
        "gui_widget_split_pane" => "SplitPane widget example",
        "gui_widget_tabs" => "Tabs widget example",
        "gui_widget_text_area" => "TextArea widget example",
        "gui_widget_text_input" => "TextInput completion",
        "gui_widget_theme" => "Widget theming",
        "gui_widget_toolbar" => "Toolbar widget example",
        "gui_widget_tree_view" => "TreeView widget example",
        "gui_widget_vulkan_canvas" => "Vulkan canvas example",
        "gui_widget_window" => "Window widget example",
        _ => return None,
    })
}

fn scene_button<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_button").unwrap(), None)?;
    let button = ui.create(WidgetKind::Button, Some("Press"))?;
    attach(ui, container, button)?;
    Ok(window)
}

fn scene_checkbox<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_checkbox").unwrap(), None)?;
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Enable option"))?;
    ui.set_checked(checkbox, true)?;
    attach(ui, container, checkbox)?;
    Ok(window)
}

fn scene_radio_button<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_radio_button").unwrap(), None)?;
    let radio = ui.create(WidgetKind::RadioButton, Some("Enable mode"))?;
    ui.set_checked(radio, true)?;
    attach(ui, container, radio)?;
    Ok(window)
}

fn scene_label<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_label").unwrap(), None)?;
    let label = ui.create(WidgetKind::Label, Some("Hello from Label"))?;
    attach(ui, container, label)?;
    Ok(window)
}

fn scene_link_label<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_link_label").unwrap(), None)?;
    let link = ui.create(WidgetKind::LinkLabel, Some("Open project docs"))?;
    ui.set_link_url(link, "https://example.com/docs")?;
    attach(ui, container, link)?;
    Ok(window)
}

fn scene_slider<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_slider").unwrap(), None)?;
    let slider = ui.create(WidgetKind::Slider, Some("Value"))?;
    ui.set_range(slider, 0, 100)?;
    ui.set_step(slider, 5)?;
    ui.set_value(slider, 35)?;
    attach(ui, container, slider)?;
    Ok(window)
}

fn scene_progress_bar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_progress_bar").unwrap(), None)?;
    let progress = ui.create(WidgetKind::ProgressBar, Some("80%"))?;
    attach(ui, container, progress)?;
    Ok(window)
}

fn scene_separator<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_separator").unwrap(), None)?;
    let top = ui.create(WidgetKind::Label, Some("Above"))?;
    let separator = ui.create(WidgetKind::Separator, None)?;
    let bottom = ui.create(WidgetKind::Label, Some("Below"))?;
    attach(ui, container, top)?;
    attach(ui, container, separator)?;
    attach(ui, container, bottom)?;
    Ok(window)
}

fn scene_group_box<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_group_box").unwrap())?;
    let group = ui.create(WidgetKind::GroupBox, Some("Settings"))?;
    ui.set_container_direction(group, ContainerDirection::Vertical)?;
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Enable feature"))?;
    ui.set_min_size(group, 320, 120)?;
    ui.set_flex_grow(group, 1.0)?;
    attach(ui, window, group)?;
    attach(ui, group, checkbox)?;
    Ok(window)
}

fn scene_text_area<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_text_area").unwrap())?;
    let container = ui.create(WidgetKind::Container, None)?;
    let text_area = ui.create(
        WidgetKind::TextArea,
        Some("Type multiple lines here...\nLine 2\nLine 3"),
    )?;
    ui.set_min_size(text_area, 480, 220)?;
    ui.set_flex_grow(text_area, 1.0)?;
    attach(ui, window, container)?;
    attach(ui, container, text_area)?;
    Ok(window)
}

fn scene_combo_box<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_combo_box").unwrap(), None)?;
    let combo = ui.create(WidgetKind::ComboBox, None)?;
    attach(ui, container, combo)?;
    Ok(window)
}

fn scene_list_view<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_list_view").unwrap(),
        Some((480, 280)),
    )?;
    let list = ui.create(WidgetKind::ListView, None)?;
    attach(ui, container, list)?;
    ui.set_min_size(list, 320, 180)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_flex_grow(list, 1.0)?;
    ui.set_data_list_items(
        list,
        &[
            "Alpha".to_owned(),
            "Beta".to_owned(),
            "Gamma".to_owned(),
            "Delta".to_owned(),
        ],
    )?;
    ui.set_selected_index(list, 1)?;
    Ok(window)
}

fn scene_data_list<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_data_list").unwrap(),
        Some((480, 280)),
    )?;
    let data_list = ui.create(WidgetKind::DataList, None)?;
    attach(ui, container, data_list)?;
    ui.set_min_size(data_list, 320, 180)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_flex_grow(data_list, 1.0)?;
    ui.set_data_list_items(
        data_list,
        &[
            "Alpha".to_owned(),
            "Beta".to_owned(),
            "Gamma".to_owned(),
            "Delta".to_owned(),
        ],
    )?;
    Ok(window)
}

fn scene_tabs<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_tabs").unwrap())?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let tabs = ui.create(WidgetKind::Tabs, None)?;
    let tab_one = ui.create(WidgetKind::Label, Some("Tab one content"))?;
    let tab_two = ui.create(WidgetKind::Label, Some("Tab two content"))?;
    attach(ui, window, container)?;
    attach(ui, container, tabs)?;
    ui.set_flex_grow(container, 1.0)?;
    attach(ui, tabs, tab_one)?;
    attach(ui, tabs, tab_two)?;
    ui.set_min_size(tabs, 480, 240)?;
    ui.set_flex_grow(tabs, 1.0)?;
    ui.set_background_color(tab_one, Color::rgb(232, 244, 255))?;
    ui.set_background_color(tab_two, Color::rgb(246, 239, 255))?;
    ui.set_tab_items(tabs, &["One".to_owned(), "Two".to_owned()])?;
    ui.set_selected_index(tabs, 0)?;
    Ok(window)
}

fn scene_split_pane<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_split_pane").unwrap(),
        Some((480, 280)),
    )?;
    let split = ui.create(WidgetKind::SplitPane, None)?;
    attach(ui, container, split)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_min_size(split, 480, 240)?;
    ui.set_flex_grow(split, 1.0)?;
    ui.set_container_direction(split, ContainerDirection::Horizontal)?;
    let left = ui.create(WidgetKind::Label, Some("Left pane"))?;
    let right = ui.create(WidgetKind::Label, Some("Right pane"))?;
    attach(ui, split, left)?;
    attach(ui, split, right)?;
    ui.set_flex_grow(left, 1.0)?;
    ui.set_flex_grow(right, 1.0)?;
    ui.set_background_color(left, Color::rgb(232, 244, 255))?;
    ui.set_background_color(right, Color::rgb(246, 239, 255))?;
    Ok(window)
}

fn scene_container<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_container").unwrap(),
        Some((480, 200)),
    )?;
    ui.set_container_direction(container, ContainerDirection::Horizontal)?;
    let label = ui.create(WidgetKind::Label, Some("Left"))?;
    let button = ui.create(WidgetKind::Button, Some("Right"))?;
    attach(ui, container, label)?;
    attach(ui, container, button)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_flex_grow(label, 1.0)?;
    Ok(window)
}

fn scene_window<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_window").unwrap())?;
    let container = ui.create(WidgetKind::Container, None)?;
    let label = ui.create(
        WidgetKind::Label,
        Some("Native Window widget host\nResizing and close guards enabled"),
    )?;
    attach(ui, window, container)?;
    attach(ui, container, label)?;
    Ok(window)
}

fn scene_multi_widget<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_multi_widget").unwrap())?;
    ui.set_size(window, 640, 420)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let label = ui.create(WidgetKind::Label, Some("All abstract widgets"))?;
    let button = ui.create(WidgetKind::Button, Some("Button"))?;
    let text_area = ui.create(WidgetKind::TextArea, Some("Text area\nmultiline"))?;
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    let combo_box = ui.create(WidgetKind::ComboBox, None)?;
    let progress_bar = ui.create(WidgetKind::ProgressBar, None)?;
    ui.set_min_size(text_area, 420, 180)?;
    ui.set_flex_grow(text_area, 1.0)?;
    attach(ui, window, container)?;
    attach(ui, container, label)?;
    attach(ui, container, button)?;
    attach(ui, container, text_area)?;
    attach(ui, container, checkbox)?;
    attach(ui, container, combo_box)?;
    attach(ui, container, progress_bar)?;
    ui.set_checked(checkbox, true)?;
    Ok(window)
}

fn scene_text_input<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    // Mirrors apps/native-gui-examples/examples/gui_widget_text_input.rs
    // (CompletionDemo::build): same title, sizes, labels, and event-log shell.
    const COMMANDS: [&str; 30] = [
        "add",
        "attach",
        "build",
        "cancel",
        "close",
        "copy",
        "create",
        "cut",
        "delete",
        "download",
        "duplicate",
        "edit",
        "find",
        "format",
        "help",
        "merge",
        "move",
        "open",
        "paste",
        "print",
        "redo",
        "rename",
        "replace",
        "save",
        "search",
        "select",
        "settings",
        "sort",
        "undo",
        "zoom",
    ];
    const GUARD_IDLE: &str =
        "IME guard: idle — while a composition starts, Enter/Escape stay with the composition.";
    let window = window(ui, title_for("gui_widget_text_input").unwrap())?;
    ui.set_size(window, 760, 600)?;
    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    attach(ui, window, root)?;
    let intro = ui.create(
        WidgetKind::Label,
        Some(
            "Type a command prefix — the field suggests matching commands. Up/Down selects, Enter commits, Escape dismisses.",
        ),
    )?;
    attach(ui, root, intro)?;
    ui.set_min_size(intro, 0, 44)?;
    let input = ui.create(WidgetKind::TextInput, Some(""))?;
    attach(ui, root, input)?;
    ui.set_min_size(input, 360, 28)?;
    let items: Vec<String> = COMMANDS
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    ui.set_text_completion_items(input, &items)?;
    let status = ui.create(
        WidgetKind::Label,
        Some("Value \"\" — 30 commands configured; type a prefix to filter"),
    )?;
    attach(ui, root, status)?;
    let contract = ui.create(
        WidgetKind::Label,
        Some(
            "A commit is a notification, not a model write: the accepted text is applied by the app through Ui::set_text.",
        ),
    )?;
    attach(ui, root, contract)?;
    let log_label = ui.create(WidgetKind::Label, Some("Event log:"))?;
    attach(ui, root, log_label)?;
    let log = ui.create(
        WidgetKind::TextArea,
        Some("ready     completion attached with 30 commands"),
    )?;
    attach(ui, root, log)?;
    ui.set_min_size(log, 480, 260)?;
    ui.set_flex_grow(log, 1.0)?;
    let row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(row, 10)?;
    attach(ui, root, row)?;
    let reset = ui.create(WidgetKind::Button, Some("Reset field"))?;
    attach(ui, row, reset)?;
    let focus = ui.create(WidgetKind::Button, Some("Focus input"))?;
    attach(ui, row, focus)?;
    let guard = ui.create(WidgetKind::Label, Some(GUARD_IDLE))?;
    attach(ui, root, guard)?;
    ui.set_min_size(guard, 0, 44)?;
    Ok(window)
}

fn scene_alert_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    use native_gui_core::AlertLevel;
    let (window, container) = frame(ui, title_for("gui_widget_alert_dialog").unwrap(), None)?;
    let info = ui.create(WidgetKind::AlertDialog, Some("This is an info message"))?;
    let warning = ui.create(WidgetKind::AlertDialog, Some("This is a warning message"))?;
    let error = ui.create(WidgetKind::AlertDialog, Some("This is an error message"))?;
    ui.set_alert_level(info, AlertLevel::Info)?;
    ui.set_alert_level(warning, AlertLevel::Warning)?;
    ui.set_alert_level(error, AlertLevel::Error)?;
    attach(ui, container, info)?;
    attach(ui, container, warning)?;
    attach(ui, container, error)?;
    Ok(window)
}

fn scene_background_colors<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_background_colors").unwrap(), None)?;
    let label = ui.create(WidgetKind::Label, Some("Label"))?;
    let button = ui.create(WidgetKind::Button, Some("Button"))?;
    let text_area = ui.create(WidgetKind::TextArea, Some("Text area\nmultiline"))?;
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    let combo = ui.create(WidgetKind::ComboBox, Some("Red|Green|Blue"))?;
    let progress = ui.create(WidgetKind::ProgressBar, Some("65"))?;
    ui.set_container_padding(container, 16)?;
    ui.set_container_gap(container, 8)?;
    attach(ui, container, label)?;
    attach(ui, container, button)?;
    attach(ui, container, text_area)?;
    attach(ui, container, checkbox)?;
    attach(ui, container, combo)?;
    attach(ui, container, progress)?;
    ui.set_min_size(text_area, 360, 140)?;
    ui.set_flex_grow(text_area, 1.0)?;
    ui.set_background_color(window, Color::rgb(28, 30, 36))?;
    ui.set_background_color(container, Color::rgb(40, 44, 52))?;
    ui.set_background_color(label, Color::rgb(54, 78, 111))?;
    ui.set_background_color(button, Color::rgb(60, 122, 91))?;
    ui.set_background_color(text_area, Color::rgb(92, 72, 145))?;
    ui.set_background_color(checkbox, Color::rgb(140, 88, 58))?;
    ui.set_background_color(combo, Color::rgb(99, 109, 125))?;
    ui.set_background_color(progress, Color::rgb(152, 97, 126))?;
    Ok(window)
}

fn scene_calendar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_calendar").unwrap())?;
    let calendar = ui.create_with(WidgetKind::Calendar, |spec| {
        spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 3)];
    })?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    attach(ui, window, container)?;
    attach(ui, container, calendar)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_min_size(calendar, 320, 260)?;
    ui.set_flex_grow(calendar, 1.0)?;
    ui.set_calendar_selected_dates(calendar, &[CalendarDate::new(2026, 10, 3)])?;
    let _ = ui.set_calendar_bounds(
        calendar,
        Some(CalendarDate::new(2026, 1, 1)),
        Some(CalendarDate::new(2026, 12, 31)),
    );
    let _ = ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday);
    Ok(window)
}

fn scene_color_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_color_dialog").unwrap())?;
    ui.set_size(window, 420, 220)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_gap(container, 12)?;
    ui.set_container_padding(container, 16)?;
    let dialog = ui.create(WidgetKind::ColorDialog, Some("Choose a color..."))?;
    let status = ui.create(WidgetKind::Label, Some("Selected color: #4169E1"))?;
    ui.set_color_dialog_data(dialog, ColorDialogData::new(Rgba::rgb(65, 105, 225)))?;
    attach(ui, window, container)?;
    attach(ui, container, dialog)?;
    attach(ui, container, status)?;
    Ok(window)
}

fn scene_font_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_font_dialog").unwrap())?;
    ui.set_size(window, 420, 220)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_gap(container, 12)?;
    ui.set_container_padding(container, 16)?;
    let dialog = ui.create(WidgetKind::FontDialog, Some("Choose a font..."))?;
    let status = ui.create(WidgetKind::Label, Some("Selected font: Helvetica 16 pt"))?;
    ui.set_font_dialog_data(
        dialog,
        FontDialogData::new(FontDescriptor::new("Helvetica", 16.0)),
    )?;
    attach(ui, window, container)?;
    attach(ui, container, dialog)?;
    attach(ui, container, status)?;
    Ok(window)
}

fn scene_file_chooser_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_file_chooser_dialog").unwrap(),
        None,
    )?;
    let chooser = ui.create(WidgetKind::FileChooserDialog, Some("Choose a file..."))?;
    attach(ui, container, chooser)?;
    Ok(window)
}

fn scene_date_picker<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_date_picker").unwrap(), None)?;
    let picker = ui.create(WidgetKind::DatePicker, None)?;
    attach(ui, container, picker)?;
    ui.set_min_size(picker, 240, 32)?;
    ui.set_flex_grow(picker, 1.0)?;
    ui.set_date_value(picker, "2026-03-06")?;
    Ok(window)
}

fn scene_spin_box<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_spin_box").unwrap(), None)?;
    let spin = ui.create(WidgetKind::SpinBox, None)?;
    attach(ui, container, spin)?;
    ui.set_range(spin, 1, 10)?;
    ui.set_step(spin, 1)?;
    ui.set_value(spin, 4)?;
    Ok(window)
}

fn scene_tree_view<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_tree_view").unwrap(),
        Some((480, 280)),
    )?;
    // The DOM mapping renders `tree_items`, not the spec text; passing only
    // text produced an empty `<ul>` and a blank capture (B-1213).
    let items = vec![TreeItem::new("Root")
        .with_child(TreeItem::new("Child A"))
        .with_child(TreeItem::new("Child B"))];
    let tree = ui.create_with(WidgetKind::TreeView, |spec| {
        spec.text = Some("Root\n  Child A\n  Child B".to_owned());
        spec.tree_items = items.clone();
    })?;
    ui.set_tree_items(tree, &items)?;
    attach(ui, container, tree)?;
    ui.set_min_size(tree, 320, 180)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_flex_grow(tree, 1.0)?;
    Ok(window)
}

fn scene_data_grid<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_data_grid").unwrap())?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let toolbar_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(toolbar_row, ContainerDirection::Horizontal)?;
    let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
        spec.toolbar_items = data_grid_toolbar_items();
    })?;
    let filter = ui.create(WidgetKind::TextInput, None)?;
    let grid = ui.create(WidgetKind::DataGrid, None)?;
    let status = ui.create(
        WidgetKind::Label,
        Some("Select a row or double-click to advance its status"),
    )?;
    attach(ui, window, container)?;
    attach(ui, container, toolbar_row)?;
    attach(ui, toolbar_row, filter)?;
    attach(ui, toolbar_row, toolbar)?;
    attach(ui, container, grid)?;
    attach(ui, container, status)?;
    ui.set_flex_grow(container, 1.0)?;
    ui.set_flex_grow(grid, 1.0)?;
    ui.set_size(window, 640, 320)?;
    let rows: Vec<Vec<String>> = [
        ("Write launch notes", "Ada", "High", "In progress"),
        ("Review API surface", "Grace", "Medium", "Blocked"),
        ("Update gallery", "Linus", "Low", "Done"),
        ("Triage bug reports", "Margaret", "High", "Todo"),
    ]
    .iter()
    .map(|cells| {
        [cells.0, cells.1, cells.2, cells.3]
            .iter()
            .map(|cell| (*cell).to_owned())
            .collect()
    })
    .collect();
    ui.set_data_grid_rows(grid, &rows)?;
    ui.set_data_grid_frozen_panes(grid, 1, 0)?;
    for (col, width) in [(0, 70), (1, 260), (2, 110), (3, 110)] {
        match ui.set_data_grid_col_width(grid, col, width) {
            Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(window)
}

fn data_grid_toolbar_items() -> Vec<ToolbarItem> {
    [(1, "Title"), (2, "Owner"), (3, "Priority"), (4, "Status")]
        .into_iter()
        .map(|(id, label)| ToolbarItem::Tool(ToolSpec::new(ToolId(id), label)))
        .collect()
}

fn scene_toolbar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, column) = frame(ui, title_for("gui_widget_toolbar").unwrap(), None)?;
    let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
        spec.text = Some("Main".to_owned());
        spec.toolbar_items = toolbar_items();
    })?;
    attach(ui, column, toolbar)?;
    let vertical = match ui.create_with(WidgetKind::Toolbar, |spec| {
        spec.text = Some("Vertical".to_owned());
        spec.toolbar_orientation = ToolbarOrientation::Vertical;
        spec.toolbar_items = toolbar_items();
    }) {
        Ok(toolbar) => Some(toolbar),
        Err(GuiError::UnsupportedCapability(_)) => None,
        Err(error) => return Err(error),
    };
    if let Some(vertical) = vertical {
        attach(ui, column, vertical)?;
    }
    let status = ui.create(
        WidgetKind::Label,
        Some("Toolbar: icons, text, radio and checkable tools, dropdown, disabled tool"),
    )?;
    attach(ui, column, status)?;
    Ok(window)
}

fn toolbar_items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(1), "New")
                .with_icon(IconRole::New)
                .with_tooltip("Start a new document (icon + text)"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(2), "Open")
                .with_icon(IconRole::Open)
                .with_display(ToolDisplay::IconOnly)
                .with_tooltip("Open a document (icon only; hover shows the label)"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(3), "Save")
                .with_icon(IconRole::Save)
                .with_display(ToolDisplay::TextOnly)
                .with_tooltip("Save a document (text only ignores the icon)"),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(11), "Center").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(12), "Right").with_radio_group(ToolId(10))),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(20), "Bold").with_checkable()),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(30), "Layout")
                .with_dropdown()
                .with_icon(IconRole::Preferences),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(40), "Off")
                .with_enabled(false)
                .with_icon(IconRole::Delete),
        ),
    ]
}

fn scene_container_directions<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_container_directions").unwrap())?;
    let root = container(ui, ContainerDirection::Horizontal)?;
    let vertical = container(ui, ContainerDirection::Vertical)?;
    let horizontal = container(ui, ContainerDirection::Horizontal)?;
    let v_title = ui.create(WidgetKind::Label, Some("Vertical"))?;
    let v_one = ui.create(WidgetKind::Button, Some("One"))?;
    let v_two = ui.create(WidgetKind::Button, Some("Two"))?;
    let h_title = ui.create(WidgetKind::Label, Some("Horizontal"))?;
    let h_one = ui.create(WidgetKind::Button, Some("One"))?;
    let h_two = ui.create(WidgetKind::Button, Some("Two"))?;
    attach(ui, window, root)?;
    attach(ui, root, vertical)?;
    attach(ui, root, horizontal)?;
    ui.set_flex_grow(vertical, 1.0)?;
    ui.set_flex_grow(horizontal, 1.0)?;
    attach(ui, vertical, v_title)?;
    attach(ui, vertical, v_one)?;
    attach(ui, vertical, v_two)?;
    ui.set_flex_grow(v_one, 1.0)?;
    ui.set_flex_grow(v_two, 1.0)?;
    attach(ui, horizontal, h_title)?;
    attach(ui, horizontal, h_one)?;
    attach(ui, horizontal, h_two)?;
    ui.set_flex_grow(h_one, 1.0)?;
    ui.set_flex_grow(h_two, 1.0)?;
    Ok(window)
}

fn scene_container_scroll<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_container_scroll").unwrap())?;
    ui.set_size(window, 700, 480)?;
    let root = container(ui, ContainerDirection::Vertical)?;
    let title = ui.create(
        WidgetKind::Label,
        Some("Scrollable container with large text entry"),
    )?;
    let scrollable = container(ui, ContainerDirection::Vertical)?;
    ui.set_size(scrollable, 640, 360)?;
    ui.set_container_scroll(scrollable, true, true)?;
    let large_entry = ui.create(
        WidgetKind::TextArea,
        Some("This oversized text area demonstrates vertical and horizontal scrolling inside the container.\n\nLine 2: more content\nLine 3: even more content\nLine 4: keep scrolling..."),
    )?;
    ui.set_size(large_entry, 1200, 900)?;
    attach(ui, window, root)?;
    attach(ui, root, title)?;
    attach(ui, root, scrollable)?;
    attach(ui, scrollable, large_entry)?;
    Ok(window)
}

fn scene_theme<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_theme").unwrap())?;
    let root = container(ui, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 8)?;
    let status = ui.create(WidgetKind::Label, Some("Theme mode: dark"))?;
    let heading = ui.create(WidgetKind::Label, Some("Theme tokens"))?;
    let body = ui.create(
        WidgetKind::Label,
        Some("Body text follows the theme foreground color."),
    )?;
    let input = ui.create(WidgetKind::TextInput, Some("Themed text input"))?;
    let area = ui.create(WidgetKind::TextArea, Some("Multiline themed text area"))?;
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    let combo = ui.create(WidgetKind::ComboBox, Some("Red|Green|Blue"))?;
    let progress = ui.create(WidgetKind::ProgressBar, Some("70"))?;
    let panel = ui.create(
        WidgetKind::Label,
        Some("Surface panel: Background(surface) theme override"),
    )?;
    let toggle = ui.create(WidgetKind::Button, Some("Switch to light"))?;
    attach(ui, window, root)?;
    attach(ui, root, status)?;
    attach(ui, root, heading)?;
    attach(ui, root, body)?;
    attach(ui, root, input)?;
    attach(ui, root, area)?;
    attach(ui, root, checkbox)?;
    attach(ui, root, combo)?;
    attach(ui, root, progress)?;
    attach(ui, root, panel)?;
    attach(ui, root, toggle)?;
    ui.set_min_size(input, 280, 32)?;
    ui.set_min_size(area, 280, 120)?;
    ui.set_flex_grow(area, 1.0)?;
    ui.set_min_size(panel, 0, 40)?;
    ui.set_theme_override(body, ThemeOverride::Foreground(Theme::dark().colors.accent))?;
    ui.set_theme_override(heading, ThemeOverride::FontSize(20.0))?;
    ui.set_theme_override(
        panel,
        ThemeOverride::Background(Theme::dark().colors.surface),
    )?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    Ok(window)
}

#[cfg(feature = "widgets-media")]
fn scene_image<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_image").unwrap(), None)?;
    // The desktop example reads `examples/assets/image.png` from disk. The Web
    // shell stages only the `web/` directory, so a relative filesystem path
    // cannot load. A self-contained SVG data URI gives the capture a real
    // image surface without borrowing a desktop asset (B-1213).
    const WEB_IMAGE_SOURCE: &str = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='480'%20height='300'%20viewBox='0%200%20480%20300'%3E%3Crect%20width='480'%20height='300'%20fill='%231f6feb'/%3E%3Crect%20x='40'%20y='40'%20width='400'%20height='220'%20rx='12'%20fill='%230d1117'/%3E%3Ccircle%20cx='140'%20cy='150'%20r='52'%20fill='%23ffd166'/%3E%3Cpath%20d='M120%20220%20L170%20170%20L210%20210%20L250%20160%20L330%20220%20Z'%20fill='%2358a6ff'/%3E%3Cpath%20d='M210%20190%20L270%20100%20L340%20190%20Z'%20fill='%233fb950'/%3E%3C/svg%3E";
    let image = ui.create(WidgetKind::Image, Some("Native GUI Web image"))?;
    attach(ui, container, image)?;
    match ui.set_image_source(image, WEB_IMAGE_SOURCE) {
        Ok(()) | Err(GuiError::UnsupportedWidget(_)) | Err(GuiError::UnsupportedCapability(_)) => {}
        Err(error) => return Err(error),
    }
    Ok(window)
}

fn scene_vulkan_canvas<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_vulkan_canvas").unwrap(), None)?;
    let canvas = ui.create(WidgetKind::VulkanCanvas, None)?;
    attach(ui, container, canvas)?;
    Ok(window)
}

fn scene_metal_canvas<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_metal_canvas").unwrap(), None)?;
    let canvas = ui.create(WidgetKind::MetalCanvas, None)?;
    attach(ui, container, canvas)?;
    Ok(window)
}

fn scene_dialog_confirm<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_dialog_confirm").unwrap())?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let prompt = ui.create(
        WidgetKind::Label,
        Some("Do you want to save changes to 'annual_report_2026.csv' before exiting?"),
    )?;
    let button_bar = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(button_bar, ContainerDirection::Horizontal)?;
    let save = ui.create(WidgetKind::Button, Some("Save"))?;
    let dont_save = ui.create(WidgetKind::Button, Some("Don't Save"))?;
    let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
    attach(ui, button_bar, save)?;
    attach(ui, button_bar, dont_save)?;
    attach(ui, button_bar, cancel)?;
    attach(ui, container, prompt)?;
    attach(ui, container, button_bar)?;
    attach(ui, window, container)?;
    Ok(window)
}

// ---------------------------------------------------------------------------
// Demo-category scenes (B-1218)
// ---------------------------------------------------------------------------

/// `gui_access` — the accessibility inspector form from
/// `examples/common/access_core.rs` with the sample readout populated.
fn scene_access<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_access").unwrap(), Some((900, 600)))?;
    let heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Every control below carries an accessible name; the inspector reads the shared role/state model."),
    )?;
    ui.set_position(heading, 20, 14)?;
    ui.set_min_size(heading, 840, 20)?;

    let name_label = child(ui, root, WidgetKind::Label, Some("User name"))?;
    ui.set_position(name_label, 20, 48)?;
    ui.set_min_size(name_label, 120, 20)?;
    let name_input = child(ui, root, WidgetKind::TextInput, Some("Ada Lovelace"))?;
    ui.set_position(name_input, 150, 46)?;
    ui.set_min_size(name_input, 320, 26)?;

    let (subscribe_row, subscribe) = checkbox_row(ui, root, "Send release notes", true)?;
    ui.set_position(subscribe_row, 150, 80)?;
    ui.set_size(subscribe_row, 320, 24)?;
    let _ = subscribe;

    let volume_label = child(ui, root, WidgetKind::Label, Some("Volume"))?;
    ui.set_position(volume_label, 20, 116)?;
    ui.set_min_size(volume_label, 120, 20)?;
    let volume = child(ui, root, WidgetKind::Slider, None)?;
    ui.set_position(volume, 150, 112)?;
    ui.set_min_size(volume, 320, 30)?;
    ui.set_range(volume, 0, 100)?;
    ui.set_value(volume, 40)?;

    let progress_label = child(ui, root, WidgetKind::Label, Some("Import progress"))?;
    ui.set_position(progress_label, 20, 152)?;
    ui.set_min_size(progress_label, 120, 20)?;
    let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
    ui.set_position(progress, 150, 150)?;
    ui.set_min_size(progress, 320, 22)?;
    ui.set_value(progress, 65)?;

    let plan_label = child(ui, root, WidgetKind::Label, Some("Plan"))?;
    ui.set_position(plan_label, 20, 186)?;
    ui.set_min_size(plan_label, 120, 20)?;
    let plan = list(ui, root, &["Starter", "Team", "Enterprise"])?;
    ui.set_position(plan, 150, 184)?;
    ui.set_min_size(plan, 320, 78)?;
    ui.set_selected_index(plan, 1)?;

    let save_button = child(ui, root, WidgetKind::Button, Some("Save"))?;
    ui.set_position(save_button, 150, 274)?;
    ui.set_min_size(save_button, 150, 30)?;
    let delete_button = child(ui, root, WidgetKind::Button, Some("Delete"))?;
    ui.set_position(delete_button, 320, 274)?;
    ui.set_min_size(delete_button, 150, 30)?;
    ui.set_enabled(delete_button, false)?;
    let (disable_row, disable_delete) = checkbox_row(ui, root, "Disable Delete button", true)?;
    ui.set_position(disable_row, 150, 312)?;
    ui.set_size(disable_row, 340, 24)?;
    let _ = disable_delete;

    let readout_heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Accessibility inspector (live)"),
    )?;
    ui.set_position(readout_heading, 20, 348)?;
    ui.set_min_size(readout_heading, 400, 20)?;
    let readout_rows = [
        "Window: role=window name=\"Accessibility inspector\" state={enabled:true, checked:none, selected:false} actions=[focus]",
        "Form root: role=container name=\"(control text)\" state={enabled:true, checked:none, selected:false} actions=[]",
        "User name field: role=textinput name=\"User name\" state={enabled:true, checked:none, selected:false} actions=[focus,set_text]",
        "Subscribe: role=checkbox name=\"Send release notes\" state={enabled:true, checked:true, selected:false} actions=[focus,toggle]",
        "Volume slider: role=slider name=\"Volume\" state={enabled:true, checked:none, selected:false} actions=[focus,increment,decrement]",
        "Import progress: role=progressbar name=\"Import progress\" state={enabled:true, checked:none, selected:false} actions=[]",
        "Plan list: role=list name=\"Plan\" state={enabled:true, checked:none, selected:true} actions=[focus,select]",
        "Save button: role=button name=\"Save document\" state={enabled:true, checked:none, selected:false} actions=[focus,press]",
        "Delete button: role=button name=\"Delete document\" state={enabled:false, checked:none, selected:false} actions=[focus,press]",
    ];
    let readout = list(ui, root, &readout_rows)?;
    ui.set_position(readout, 20, 372)?;
    ui.set_min_size(readout, 860, 160)?;
    ui.set_flex_grow(readout, 1.0)?;

    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("9 controls labelled · 8 with actions · 1 unavailable · state rows follow the live widgets"),
    )?;
    ui.set_position(status, 20, 552)?;
    ui.set_min_size(status, 840, 20)?;
    Ok(window)
}

/// `gui_artprov` — the stock-art provider demo. The Web lane has no OS
/// stock-art provider, so the preview rows name each role instead of drawing
/// an imitation of the native raster.
fn scene_artprov<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_artprov").unwrap(), Some((1120, 780)))?;
    let heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Portable stock art: 18 roles x 2 DPI variants x light/dark themes"),
    )?;
    ui.set_position(heading, 20, 16)?;
    ui.set_min_size(heading, 1080, 22)?;
    let subtitle = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Web lane: the browser exposes no OS stock-art provider; previews resolve from the portable icon vocabulary below."),
    )?;
    ui.set_position(subtitle, 20, 40)?;
    ui.set_min_size(subtitle, 1080, 20)?;

    let light_button = child(ui, root, WidgetKind::Button, Some("Light theme"))?;
    ui.set_position(light_button, 20, 68)?;
    ui.set_min_size(light_button, 120, 30)?;
    let dark_button = child(ui, root, WidgetKind::Button, Some("Dark theme"))?;
    ui.set_position(dark_button, 150, 68)?;
    ui.set_min_size(dark_button, 120, 30)?;
    let mode = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Mode: Dark · 10 preview roles · small 32 px / large 64 px"),
    )?;
    ui.set_position(mode, 290, 74)?;
    ui.set_min_size(mode, 810, 20)?;

    let preview_rows = [
        "New document  (new) — small 32 px · large 64 px",
        "Open  (open) — small 32 px · large 64 px",
        "Save  (save) — small 32 px · large 64 px",
        "Delete  (delete) — small 32 px · large 64 px",
        "Search  (search) — small 32 px · large 64 px",
        "Preferences  (preferences) — small 32 px · large 64 px",
        "Warning  (warning) — small 32 px · large 64 px",
        "Error  (error) — small 32 px · large 64 px",
        "Navigate back  (navigate_back) — small 32 px · large 64 px",
        "Navigate forward  (navigate_forward) — small 32 px · large 64 px",
    ];
    let previews = list(ui, root, &preview_rows)?;
    ui.set_position(previews, 20, 106)?;
    ui.set_size(previews, 1080, 360)?;

    let native_heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Native tier: OS stock art where the lane provides it, typed UnsupportedCapability otherwise"),
    )?;
    ui.set_position(native_heading, 20, 486)?;
    ui.set_min_size(native_heading, 1080, 18)?;
    let native_rows = [
        "application (large): Web lane — no OS stock art",
        "folder (large): Web lane — no OS stock art",
        "file (large): Web lane — no OS stock art",
        "delete (large): Web lane — no OS stock art",
        "information (large): Web lane — no OS stock art",
        "warning (large): Web lane — no OS stock art",
        "error (large): Web lane — no OS stock art",
        "question (large): Web lane — no OS stock art",
        "navigate_back (large): Web lane — no OS stock art",
        "navigate_forward (large): Web lane — no OS stock art",
    ];
    let native = list(ui, root, &native_rows)?;
    ui.set_position(native, 20, 510)?;
    ui.set_size(native, 1080, 190)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Resolved 10 preview roles for the dark theme · inline previews only on the Web lane"),
    )?;
    ui.set_position(status, 20, 714)?;
    ui.set_min_size(status, 1080, 20)?;
    Ok(window)
}

/// `gui_background_tasks` — worker jobs posted through `UiProxy`.
fn scene_background_tasks<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_background_tasks").unwrap(),
        Some((660, 470)),
    )?;
    let intro = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Workers post commands through UiProxy; the UI thread drains them while it waits for events."),
    )?;
    ui.set_position(intro, 16, 12)?;
    ui.set_min_size(intro, 620, 24)?;

    let jobs = list(
        ui,
        root,
        &[
            "Index 24,000 files",
            "Scan 120 MB archive",
            "Render 640 tiles",
        ],
    )?;
    ui.set_position(jobs, 16, 48)?;
    ui.set_size(jobs, 300, 260)?;
    ui.set_flex_grow(jobs, 1.0)?;
    ui.set_selected_index(jobs, 0)?;

    let status = child(ui, root, WidgetKind::Label, Some("idle"))?;
    ui.set_position(status, 332, 48)?;
    ui.set_min_size(status, 304, 24)?;
    let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
    ui.set_position(progress, 332, 80)?;
    ui.set_min_size(progress, 304, 24)?;
    ui.set_value(progress, 0)?;

    let start = child(ui, root, WidgetKind::Button, Some("Start"))?;
    ui.set_position(start, 332, 120)?;
    ui.set_min_size(start, 140, 32)?;
    let cancel = child(ui, root, WidgetKind::Button, Some("Cancel"))?;
    ui.set_position(cancel, 496, 120)?;
    ui.set_min_size(cancel, 140, 32)?;
    ui.set_enabled(cancel, false)?;

    let history = list(ui, root, &["Run history"])?;
    ui.set_position(history, 332, 164)?;
    ui.set_min_size(history, 304, 120)?;
    ui.set_flex_grow(history, 0.6)?;

    let log = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some("Select a job and press Start."),
    )?;
    ui.set_position(log, 16, 324)?;
    ui.set_min_size(log, 620, 122)?;
    ui.set_flex_grow(log, 1.0)?;
    Ok(window)
}

/// `gui_calendar_planner` — the empty planner for the default date.
fn scene_calendar_planner<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_calendar_planner").unwrap(),
        Some((640, 460)),
    )?;
    let date = child(ui, root, WidgetKind::DatePicker, None)?;
    ui.set_position(date, 20, 20)?;
    ui.set_min_size(date, 160, 28)?;
    ui.set_date_value(date, "2026-09-15")?;

    let title = child(ui, root, WidgetKind::TextInput, Some("Appointment title"))?;
    ui.set_position(title, 200, 20)?;
    ui.set_min_size(title, 400, 28)?;
    let notes = child(ui, root, WidgetKind::TextInput, Some("Notes"))?;
    ui.set_position(notes, 20, 60)?;
    ui.set_min_size(notes, 580, 28)?;
    let rows = list(ui, root, &[])?;
    ui.set_position(rows, 20, 105)?;
    ui.set_min_size(rows, 580, 220)?;
    ui.set_flex_grow(rows, 1.0)?;

    let add = child(ui, root, WidgetKind::Button, Some("Add or update"))?;
    ui.set_position(add, 20, 345)?;
    ui.set_min_size(add, 140, 32)?;
    let delete = child(ui, root, WidgetKind::Button, Some("Delete selected"))?;
    ui.set_position(delete, 170, 345)?;
    ui.set_min_size(delete, 140, 32)?;
    ui.set_enabled(delete, false)?;
    let save = child(ui, root, WidgetKind::Button, Some("Save"))?;
    ui.set_position(save, 320, 345)?;
    ui.set_min_size(save, 100, 32)?;
    let status = child(ui, root, WidgetKind::Label, Some("No appointments today"))?;
    ui.set_position(status, 20, 395)?;
    ui.set_min_size(status, 580, 32)?;
    Ok(window)
}

/// `gui_declarative_demo` — the declarative counter surface.
fn scene_declarative_demo<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_declarative_demo").unwrap(),
        Some((520, 160)),
    )?;
    ui.set_container_padding(root, 18)?;
    ui.set_container_gap(root, 10)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Welcome to the 10x declarative rewrite!"),
    )?;
    let button = child(ui, root, WidgetKind::Button, Some("Increment Counter"))?;
    ui.set_size(button, 200, 36)?;
    child(ui, root, WidgetKind::Label, Some("Counter: 0"))?;
    let area = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some(
            "Resizable declarative content area\nThe button and labels keep natural height; this pane grows with the window.",
        ),
    )?;
    ui.set_background_color(area, Color::rgb(245, 248, 252))?;
    ui.set_flex_grow(area, 1.0)?;
    Ok(window)
}

/// `gui_download_manager` — the idle download manager shell.
fn scene_download_manager<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_download_manager").unwrap(),
        Some((780, 640)),
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let url_row = row(ui, root)?;
    let url_label = child(ui, url_row, WidgetKind::Label, Some("URL:"))?;
    ui.set_size(url_label, 60, 22)?;
    let url_input = child(
        ui,
        url_row,
        WidgetKind::TextInput,
        Some("http://127.0.0.1:8080/payload-1.bin"),
    )?;
    ui.set_min_size(url_input, 320, 28)?;
    ui.set_flex_grow(url_input, 1.0)?;
    let start = child(ui, url_row, WidgetKind::Button, Some("Download"))?;
    ui.set_size(start, 100, 28)?;

    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Demo files: /payload-1.bin, /payload-2.bin, /notes.txt. Any http:// URL works (no TLS)."),
    )?;
    let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
    ui.set_min_size(progress, 0, 22)?;
    ui.set_value(progress, 0)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Idle — press Download to start."),
    )?;
    let buttons = row(ui, root)?;
    let cancel = child(ui, buttons, WidgetKind::Button, Some("Cancel"))?;
    ui.set_size(cancel, 100, 28)?;
    ui.set_enabled(cancel, false)?;
    let retry = child(ui, buttons, WidgetKind::Button, Some("Retry last"))?;
    ui.set_size(retry, 110, 28)?;
    ui.set_enabled(retry, false)?;

    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Completed downloads (persisted under the app data directory):"),
    )?;
    let completed = list(ui, root, &[])?;
    ui.set_min_size(completed, 480, 300)?;
    ui.set_flex_grow(completed, 1.0)?;
    let _ = status;
    Ok(window)
}

/// `gui_event_dispatch` — the event plumbing surface.
fn scene_event_dispatch<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_event_dispatch").unwrap(),
        Some((620, 280)),
    )?;
    ui.set_container_padding(root, 18)?;
    ui.set_container_gap(root, 12)?;
    let input = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some("type here\nsecond line"),
    )?;
    ui.set_flex_grow(input, 1.0)?;
    let controls = row(ui, root)?;
    let button = child(ui, controls, WidgetKind::Button, Some("Click me"))?;
    ui.set_size(button, 110, 32)?;
    let checkbox = child(ui, controls, WidgetKind::Checkbox, Some("Enable"))?;
    ui.set_size(checkbox, 140, 32)?;
    let combo = child(ui, controls, WidgetKind::ComboBox, Some("Alpha|Beta|Gamma"))?;
    ui.set_size(combo, 220, 32)?;
    Ok(window)
}

/// `gui_folder_watcher` — the watcher shell before its first poll.
fn scene_folder_watcher<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_folder_watcher").unwrap(),
        Some((720, 460)),
    )?;
    ui.set_flex_grow(root, 1.0)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Watching: target/folder-watcher-demo"),
    )?;
    let log = child(ui, root, WidgetKind::TextArea, None)?;
    ui.set_min_size(log, 480, 260)?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(245, 248, 252))?;
    let buttons = row(ui, root)?;
    let pause = child(ui, buttons, WidgetKind::Button, Some("Pause"))?;
    ui.set_size(pause, 100, 30)?;
    let clear = child(ui, buttons, WidgetKind::Button, Some("Clear"))?;
    ui.set_size(clear, 100, 30)?;
    let sample = child(ui, buttons, WidgetKind::Button, Some("Add sample file"))?;
    ui.set_size(sample, 150, 30)?;
    child(ui, root, WidgetKind::Label, Some("Starting watcher..."))?;
    Ok(window)
}

/// `gui_form_validation` — the two-error registration form.
fn scene_form_validation<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_form_validation").unwrap(), None)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("[!] Error: Please correct 2 highlighted issues before submitting."),
    )?;
    child(ui, root, WidgetKind::Label, Some("User Name: *"))?;
    child(ui, root, WidgetKind::TextInput, Some("usr"))?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("x Name must be at least 4 characters long"),
    )?;
    child(ui, root, WidgetKind::Label, Some("Email Address: *"))?;
    child(ui, root, WidgetKind::TextInput, Some("developer@"))?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("x Please enter a valid email address (e.g. dev@example.com)"),
    )?;
    child(ui, root, WidgetKind::Button, Some("Submit Registration"))?;
    Ok(window)
}

/// `gui_gpu_paint` — controls plus the Web lane's typed GPU placeholder.
fn scene_gpu_paint<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_gpu_paint").unwrap(), Some((960, 640)))?;
    ui.set_container_gap(root, 8)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Interactive 3D Hardware Accelerated GPU Viewport"),
    )?;
    let controls = row(ui, root)?;
    ui.set_container_gap(controls, 16)?;
    checkbox_row(ui, controls, "Spin cube", true)?;
    child(ui, controls, WidgetKind::Label, Some("Speed:"))?;
    let speed = child(ui, controls, WidgetKind::SpinBox, None)?;
    ui.set_range(speed, 1, 10)?;
    ui.set_step(speed, 1)?;
    ui.set_value(speed, 1)?;
    ui.set_size(speed, 70, 24)?;
    // The Web backend has no Vulkan/Metal surface; its diagnostic policy
    // mounts the shared labeled `VulkanCanvas — unsupported on Web lane`
    // placeholder (contract §8.3) rather than a fake viewport.
    let canvas = child(ui, root, WidgetKind::VulkanCanvas, None)?;
    ui.set_min_size(canvas, 900, 500)?;
    ui.set_flex_grow(canvas, 1.0)?;
    // Do not paint a dark surface behind the placeholder: the shared
    // placeholder owns its own light, labeled frame and the capability title
    // must stay legible against it (contract §8.1).
    Ok(window)
}

/// `gui_keyboard` — the key/IME inspector with its initial empty log.
fn scene_keyboard<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_keyboard").unwrap(), Some((800, 600)))?;
    let heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Type here: strokes arrive as KeyDown → Char → KeyUp; IME preedits as CompositionChanged."),
    )?;
    ui.set_position(heading, 20, 16)?;
    ui.set_size(heading, 760, 20)?;
    let message_label = child(ui, root, WidgetKind::Label, Some("Message"))?;
    ui.set_position(message_label, 20, 52)?;
    ui.set_size(message_label, 100, 20)?;
    let input = child(ui, root, WidgetKind::TextInput, Some(""))?;
    ui.set_position(input, 130, 50)?;
    ui.set_size(input, 440, 26)?;
    let clear = child(ui, root, WidgetKind::Button, Some("Clear log"))?;
    ui.set_position(clear, 600, 48)?;
    ui.set_size(clear, 170, 30)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Focused: none · 0 strokes"),
    )?;
    ui.set_position(status, 20, 90)?;
    ui.set_size(status, 760, 20)?;
    let preedit = child(ui, root, WidgetKind::Label, Some("Preedit: —"))?;
    ui.set_position(preedit, 20, 116)?;
    ui.set_size(preedit, 370, 20)?;
    let committed = child(ui, root, WidgetKind::Label, Some("Committed: —"))?;
    ui.set_position(committed, 410, 116)?;
    ui.set_size(committed, 370, 20)?;
    let counters = child(
        ui,
        root,
        WidgetKind::Label,
        Some("KeyDown 0 · Char 0 · KeyUp 0 · Composition 0"),
    )?;
    ui.set_position(counters, 20, 142)?;
    ui.set_size(counters, 760, 20)?;
    let log_heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Event log (oldest first)"),
    )?;
    ui.set_position(log_heading, 20, 174)?;
    ui.set_size(log_heading, 760, 20)?;
    let log = list(ui, root, &[])?;
    ui.set_position(log, 20, 198)?;
    ui.set_min_size(log, 480, 180)?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(245, 248, 252))?;
    let detail = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some(
            "Resizable event detail panel\nType in the message field: the compact list above keeps the newest events, while this flexible pane proves the keyboard demo owns the extra window space.",
        ),
    )?;
    ui.set_min_size(detail, 480, 120)?;
    ui.set_flex_grow(detail, 1.0)?;
    ui.set_background_color(detail, Color::rgb(245, 248, 252))?;
    for (y, text) in [
        (
            440,
            "Contract notes",
        ),
        (
            464,
            "Strokes: KeyDown → Char → KeyUp per text stroke; a Char may arrive without KeyDown (IME pick).",
        ),
        (
            488,
            "Accelerators: a claimed menu shortcut suppresses KeyDown/Char; the KeyUp still arrives.",
        ),
        (
            512,
            "Composition: Some(preedit) while composing, one None at the end; commits emit Char.",
        ),
    ] {
        let note = child(ui, root, WidgetKind::Label, Some(text))?;
        ui.set_position(note, 20, y)?;
        ui.set_size(note, 760, 20)?;
    }
    Ok(window)
}

/// `gui_menu_example` — the menu structure and last-activation line.
fn scene_menu_example<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_menu_example").unwrap(), Some((540, 270)))?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 6)?;
    let area = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some(
            "Menu structure\n\nHelp\n  About  (Ctrl+A)\n  Help Topics  (Ctrl+Shift+H)\n\nFile\n  Quit  (Ctrl+Q)",
        ),
    )?;
    ui.set_background_color(area, Color::rgb(245, 248, 252))?;
    ui.set_flex_grow(area, 1.0)?;
    let last = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Last activated: none yet"),
    )?;
    ui.set_size(last, 490, 24)?;
    Ok(window)
}

/// `gui_multi_state_tabs` — the advanced-diagnostics tab.
fn scene_multi_state_tabs<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_multi_state_tabs").unwrap(),
        Some((560, 320)),
    )?;
    let tabs = child(ui, root, WidgetKind::Tabs, None)?;
    ui.set_min_size(tabs, 520, 260)?;
    let general = column(ui, tabs)?;
    child(
        ui,
        general,
        WidgetKind::Label,
        Some("Profile-wide defaults apply to every network location."),
    )?;
    let network = column(ui, tabs)?;
    child(
        ui,
        network,
        WidgetKind::Label,
        Some("Auto-detect proxy settings (WPAD) for the active interface."),
    )?;
    let advanced = column(ui, tabs)?;
    child(
        ui,
        advanced,
        WidgetKind::Label,
        Some("Hardware Acceleration & Diagnostics Subsystem:"),
    )?;
    checkbox_row(ui, advanced, "Enable High-DPI Vulkan Compositor", true)?;
    checkbox_row(ui, advanced, "Verbose Ring Buffer Event Tracing", true)?;
    child(
        ui,
        advanced,
        WidgetKind::Label,
        Some("Memory Pool Size: 512 MB"),
    )?;
    let slider = child(ui, advanced, WidgetKind::Slider, None)?;
    ui.set_range(slider, 64, 2048)?;
    ui.set_value(slider, 512)?;
    ui.set_tab_items(
        tabs,
        &[
            "General".to_owned(),
            "Network & Proxy".to_owned(),
            "Advanced Diagnostics (Active)".to_owned(),
        ],
    )?;
    ui.set_selected_index(tabs, 2)?;
    Ok(window)
}

/// `gui_process_monitor` — the process dashboard with bundled sample output.
fn scene_process_monitor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_process_monitor").unwrap(),
        Some((680, 540)),
    )?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 10)?;
    let intro = child(
        ui,
        root,
        WidgetKind::Label,
        Some(
            "A worker streams the child's output through UiProxy; the UI thread drains the lines.",
        ),
    )?;
    ui.set_min_size(intro, 0, 24)?;
    let command_row = row(ui, root)?;
    ui.set_container_gap(command_row, 8)?;
    let command_label = child(ui, command_row, WidgetKind::Label, Some("Command:"))?;
    ui.set_size(command_label, 80, 24)?;
    let command = child(
        ui,
        command_row,
        WidgetKind::TextInput,
        Some("echo line one; sleep 1; echo line two; sleep 1; echo done; echo warning from stderr 1>&2"),
    )?;
    ui.set_min_size(command, 360, 28)?;
    ui.set_flex_grow(command, 1.0)?;
    let controls = row(ui, root)?;
    ui.set_container_gap(controls, 12)?;
    let start = child(ui, controls, WidgetKind::Button, Some("Start"))?;
    ui.set_size(start, 140, 32)?;
    let cancel = child(ui, controls, WidgetKind::Button, Some("Cancel"))?;
    ui.set_size(cancel, 140, 32)?;
    ui.set_enabled(cancel, false)?;
    let status = child(
        ui,
        controls,
        WidgetKind::Label,
        Some("exited 0 — 6 line(s)"),
    )?;
    ui.set_min_size(status, 0, 24)?;
    ui.set_flex_grow(status, 1.0)?;
    let output_label = child(ui, root, WidgetKind::Label, Some("Output:"))?;
    ui.set_min_size(output_label, 0, 24)?;
    let log_panel = column(ui, root)?;
    ui.set_min_size(log_panel, 648, 300)?;
    ui.set_flex_grow(log_panel, 1.0)?;
    ui.set_background_color(log_panel, Color::rgb(0xFF, 0xFF, 0xFF))?;
    let sample = "out | cargo check --workspace --all-targets\n\
out |    Compiling native-gui-core v1.0.0\n\
out |    Compiling native-gui-mock v1.0.0\n\
out |    Compiling Native GUI v1.0.0\n\
out |     Finished dev [unoptimized + debuginfo] target(s) in 1.24s\n\
out | build finished successfully";
    let log = child(ui, log_panel, WidgetKind::TextArea, Some(sample))?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(0xFF, 0xFF, 0xFF))?;
    Ok(window)
}

/// `gui_socket_chat` — the chat shell. The browser sandbox has no TCP
/// sockets, so the scene states that in the server line instead of pretending
/// a connection exists.
fn scene_socket_chat<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_socket_chat").unwrap(), Some((720, 600)))?;
    ui.set_flex_grow(root, 1.0)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Echo server: unavailable on the Web lane (browser sandbox has no TCP sockets)"),
    )?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Offline — bundled sample transcript"),
    )?;
    let transcript = list(
        ui,
        root,
        &[
            "sample | hello from the native socket demo",
            "echo   | hello from the native socket demo",
            "sample | the transcript survives reconnects",
        ],
    )?;
    ui.set_min_size(transcript, 480, 320)?;
    ui.set_flex_grow(transcript, 1.0)?;
    let input_row = row(ui, root)?;
    let input = child(ui, input_row, WidgetKind::TextInput, Some(""))?;
    ui.set_min_size(input, 320, 28)?;
    ui.set_flex_grow(input, 1.0)?;
    let send = child(ui, input_row, WidgetKind::Button, Some("Send"))?;
    ui.set_size(send, 74, 28)?;
    let actions = row(ui, root)?;
    let disconnect = child(ui, actions, WidgetKind::Button, Some("Disconnect"))?;
    ui.set_size(disconnect, 110, 28)?;
    ui.set_enabled(disconnect, false)?;
    let reconnect = child(ui, actions, WidgetKind::Button, Some("Reconnect"))?;
    ui.set_size(reconnect, 110, 28)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Every line is echoed back by an in-process std::net echo server; the transcript survives reconnects. Enter sends."),
    )?;
    Ok(window)
}

/// `gui_spin_control` — the spin checkbox, speed combo, and preview pane.
fn scene_spin_control<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_spin_control").unwrap(), Some((440, 220)))?;
    child(ui, root, WidgetKind::Label, Some("Basic spin controls"))?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Spinning: on | Speed: 1.0x"),
    )?;
    checkbox_row(ui, root, "Spin enabled", true)?;
    let speed = child(
        ui,
        root,
        WidgetKind::ComboBox,
        Some("1.0x|0.5x|0.25x|2.0x|4.0x"),
    )?;
    let preview = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some("Preview\n\nResize this window: controls keep their natural height while this preview pane grows."),
    )?;
    ui.set_min_size(preview, 320, 120)?;
    ui.set_flex_grow(preview, 1.0)?;
    ui.set_background_color(preview, Color::rgb(245, 248, 252))?;
    let _ = speed;
    Ok(window)
}

/// `gui_spreadsheet` — the sample invoice sheet from `spreadsheet_core`.
fn scene_spreadsheet<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_spreadsheet").unwrap(), Some((720, 420)))?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 10)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 12)?;
    let copy = child(ui, toolbar, WidgetKind::Button, Some("Copy cells"))?;
    ui.set_size(copy, 120, 30)?;
    let hint = child(
        ui,
        toolbar,
        WidgetKind::Label,
        Some("Drag or Shift-click to select; Ctrl-click toggles; Ctrl+C copies"),
    )?;
    ui.set_min_size(hint, 0, 30)?;
    let grid = child(ui, root, WidgetKind::DataGrid, None)?;
    ui.set_min_size(grid, 688, 286)?;
    ui.set_flex_grow(grid, 1.0)?;
    let rows: Vec<Vec<String>> = [
        ["Item", "Qty", "Price", "Taxable", "Total"],
        ["Standing desk", "2", "$449.00", "yes", "$969.84"],
        ["Monitor arm", "4", "$89.50", "no", "$358.00"],
        ["USB-C dock", "3", "$179.99", "yes", "$583.17"],
        ["Keyboard", "5", "$59.00", "no", "$295.00"],
        ["TOTAL", "", "", "", "$2,206.01"],
    ]
    .iter()
    .map(|cells| cells.iter().map(|cell| (*cell).to_owned()).collect())
    .collect();
    ui.set_data_grid_rows(grid, &rows)?;
    for (col, width) in [(0, 240), (1, 70), (2, 100), (3, 90), (4, 110)] {
        match ui.set_data_grid_col_width(grid, col, width) {
            Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
            Err(error) => return Err(error),
        }
    }
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("No cells selected (0 cells)"),
    )?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Double-click a cell to edit — Enter commits, Escape cancels"),
    )?;
    Ok(window)
}

/// `gui_taborder` — the focus-traversal form.
fn scene_taborder<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_taborder").unwrap(), Some((780, 580)))?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 8)?;
    ui.set_background_color(root, Color::rgb(0xFF, 0xFF, 0xFF))?;
    let heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Focus visits focusable, enabled widgets in creation order; disabled/non-focusable are skipped."),
    )?;
    ui.set_position(heading, 20, 16)?;
    ui.set_min_size(heading, 0, 20)?;
    let name_label = child(ui, root, WidgetKind::Label, Some("Full name"))?;
    ui.set_position(name_label, 20, 52)?;
    ui.set_min_size(name_label, 110, 20)?;
    let name = child(ui, root, WidgetKind::TextInput, Some("Ada Lovelace"))?;
    ui.set_position(name, 140, 50)?;
    ui.set_min_size(name, 280, 26)?;
    let email_label = child(ui, root, WidgetKind::Label, Some("Email"))?;
    ui.set_position(email_label, 20, 88)?;
    ui.set_min_size(email_label, 110, 20)?;
    let email = child(ui, root, WidgetKind::TextInput, Some("ada@example.com"))?;
    ui.set_position(email, 140, 86)?;
    ui.set_min_size(email, 280, 26)?;
    let (newsletter_row, _) = checkbox_row(ui, root, "Send release notes", true)?;
    ui.set_position(newsletter_row, 140, 122)?;
    ui.set_size(newsletter_row, 320, 24)?;
    let (legacy_row, legacy) = checkbox_row(ui, root, "Legacy renderer (disabled)", false)?;
    ui.set_position(legacy_row, 140, 152)?;
    ui.set_size(legacy_row, 360, 24)?;
    ui.set_enabled(legacy, false)?;
    let plan_label = child(ui, root, WidgetKind::Label, Some("Plan"))?;
    ui.set_position(plan_label, 20, 188)?;
    ui.set_min_size(plan_label, 110, 20)?;
    let plan = list(ui, root, &["Starter", "Team", "Enterprise"])?;
    ui.set_position(plan, 140, 186)?;
    ui.set_size(plan, 280, 86)?;
    ui.set_selected_index(plan, 1)?;
    let delete = child(ui, root, WidgetKind::Button, Some("Delete (non-focusable)"))?;
    ui.set_position(delete, 140, 286)?;
    ui.set_size(delete, 200, 30)?;
    // Focusability is semantic only; the Web lane has no focusable setter
    // (B-1218), so a typed refusal here must not fail the whole scene.
    let _ = ui.set_focusable(delete, false);
    let save = child(ui, root, WidgetKind::Button, Some("Save"))?;
    ui.set_position(save, 360, 286)?;
    ui.set_size(save, 200, 30)?;
    let notes = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Notes: labels are decorative · focus never lands here."),
    )?;
    ui.set_position(notes, 140, 326)?;
    ui.set_min_size(notes, 0, 20)?;
    let next = child(ui, root, WidgetKind::Button, Some("Focus next (Tab)"))?;
    ui.set_position(next, 140, 358)?;
    ui.set_size(next, 180, 32)?;
    // Focusability is semantic only; the Web lane has no focusable setter
    // (B-1218), so a typed refusal here must not fail the whole scene.
    let _ = ui.set_focusable(next, false);
    let prev = child(ui, root, WidgetKind::Button, Some("Focus previous"))?;
    ui.set_position(prev, 330, 358)?;
    ui.set_size(prev, 180, 32)?;
    // Focusability is semantic only; the Web lane has no focusable setter
    // (B-1218), so a typed refusal here must not fail the whole scene.
    let _ = ui.set_focusable(prev, false);
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Focused: none — press Tab or use the buttons below"),
    )?;
    ui.set_position(status, 20, 404)?;
    ui.set_min_size(status, 0, 20)?;
    let order = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Order: Full name → Email → Send release notes → Plan → Save"),
    )?;
    ui.set_position(order, 20, 428)?;
    ui.set_min_size(order, 0, 20)?;
    let log_heading = child(ui, root, WidgetKind::Label, Some("Focus event log"))?;
    ui.set_position(log_heading, 20, 458)?;
    ui.set_min_size(log_heading, 0, 20)?;
    let log = list(ui, root, &["(focus events appear here)"])?;
    ui.set_position(log, 20, 482)?;
    ui.set_size(log, 740, 76)?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(0xFF, 0xFF, 0xFF))?;
    // Focusability is semantic only; the Web lane has no focusable setter
    // (B-1218), so a typed refusal here must not fail the whole scene.
    let _ = ui.set_focusable(log, false);
    Ok(window)
}

/// `gui_tray_icon` — the tray lifecycle surface plus the Web lane's labeled
/// tray note (contract §8.2).
fn scene_tray_icon<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_tray_icon").unwrap(), Some((560, 320)))?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 12)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Native System Tray & Notification Area Service"),
    )?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Demonstrates portable tray icon lifecycle, tooltip dynamic updates, context menu activation, and minimize-to-tray window management."),
    )?;
    let status = child(ui, root, WidgetKind::Label, Some("Status: Initializing..."))?;
    let buttons = row(ui, root)?;
    ui.set_container_gap(buttons, 10)?;
    child(
        ui,
        buttons,
        WidgetKind::Button,
        Some("Update Tooltip (+1 Ping)"),
    )?;
    child(ui, buttons, WidgetKind::Button, Some("Toggle Visibility"))?;
    child(
        ui,
        buttons,
        WidgetKind::Button,
        Some("Hide Window (To Tray)"),
    )?;
    child(ui, buttons, WidgetKind::Button, Some("Exit"))?;

    match ui.create_tray_icon("Native GUI Background Service (Ready)") {
        Ok(_) => {
            let lane = ui.backend().backend_name();
            let text = if lane == "web" {
                "Status: Tray icon rendered as the labeled Web lane placeholder note (no browser notification area)."
            } else {
                "Status: Tray icon active. Right-click tray for context menu."
            };
            ui.set_text(status, text)?
        }
        Err(GuiError::UnsupportedCapability(cap)) => ui.set_text(
            status,
            &format!("Status: Tray unsupported on this host ({cap}). Running window-only."),
        )?,
        Err(err) => ui.set_text(status, &format!("Status: Tray registration failed: {err}"))?,
    }
    Ok(window)
}

// ---------------------------------------------------------------------------
// Application-category scenes (B-1219)
// ---------------------------------------------------------------------------

/// Self-contained gallery thumbnail 1 (the browser lane cannot read the
/// desktop asset directory, so app scenes embed small SVG data URIs).
const WEB_THUMB_BLUE: &str = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='200'%3E%3Crect%20width='320'%20height='200'%20fill='%232b6cb0'/%3E%3Ccircle%20cx='90'%20cy='100'%20r='48'%20fill='%23f6ad55'/%3E%3Cpath%20d='M0%20200%20L120%20100%20L200%20160%20L320%2060%20L320%20200Z'%20fill='%2348bb78'/%3E%3C/svg%3E";
/// Self-contained gallery thumbnail 2.
const WEB_THUMB_AMBER: &str = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='200'%3E%3Crect%20width='320'%20height='200'%20fill='%23783f1f'/%3E%3Crect%20x='24'%20y='24'%20width='272'%20height='152'%20rx='14'%20fill='%23f6e05e'/%3E%3Ccircle%20cx='238'%20cy='72'%20r='30'%20fill='%23dd6b20'/%3E%3Cpath%20d='M24%20152%20L120%2076%20L200%20136%20L296%2096%20L296%20176%20L24%20176Z'%20fill='%236b46c1'/%3E%3C/svg%3E";

/// Creates an image preview or, without the media feature, a labeled note.
fn image_widget<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    source: &str,
    width: i32,
    height: i32,
) -> GuiResult<WidgetId> {
    #[cfg(feature = "widgets-media")]
    {
        let image = child(ui, parent, WidgetKind::Image, None)?;
        ui.set_size(image, width, height)?;
        match ui.set_image_source(image, source) {
            Ok(())
            | Err(GuiError::UnsupportedWidget(_))
            | Err(GuiError::UnsupportedCapability(_)) => {}
            Err(error) => return Err(error),
        }
        Ok(image)
    }
    #[cfg(not(feature = "widgets-media"))]
    {
        let _ = source;
        let label = child(
            ui,
            parent,
            WidgetKind::Label,
            Some("[Image preview requires the widgets-media feature]"),
        )?;
        ui.set_size(label, width, height)?;
        Ok(label)
    }
}

/// `gui_batch_renamer` — the sample preview for six camera files.
fn scene_batch_renamer<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_batch_renamer").unwrap(),
        Some((800, 780)),
    )?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    ui.set_container_scroll(root, true, true)?;
    let folder = child(
        ui,
        root,
        WidgetKind::FileChooserDialog,
        Some("Choose one directory"),
    )?;
    ui.set_file_chooser_mode(folder, native_gui_core::FileChooserMode::PickFolder)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Selected basenames: one per line, numbering uses this order"),
    )?;
    let selection = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some(
            "DSC_4821_RAW.cr2\nDSC_4822_RAW.cr2\nDSC_4823_RAW.cr2\nDSC_4824_RAW.cr2\nDSC_4825_RAW.cr2\nDSC_4826_RAW.cr2",
        ),
    )?;
    ui.set_size(selection, 680, 100)?;
    for (label, value) in [
        ("Prefix", "2026_field_"),
        ("Suffix", ""),
        ("Literal search", "_RAW"),
        ("Literal replacement", ""),
        ("Number start (optional)", "1"),
        ("Number width (0-20)", "3"),
    ] {
        let field_row = row(ui, root)?;
        let name = child(ui, field_row, WidgetKind::Label, Some(label))?;
        ui.set_size(name, 150, 24)?;
        let input = child(ui, field_row, WidgetKind::TextInput, Some(value))?;
        ui.set_min_size(input, 520, 26)?;
        ui.set_flex_grow(input, 1.0)?;
    }
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Order: literal replace, prefix, whole filename, number, suffix"),
    )?;
    let actions = row(ui, root)?;
    ui.set_container_gap(actions, 8)?;
    for label in [
        "Preview",
        "Recheck metadata only",
        "Discard preview",
        "Apply (guarded)",
    ] {
        let button = child(ui, actions, WidgetKind::Button, Some(label))?;
        if label == "Apply (guarded)" {
            ui.set_enabled(button, false)?;
        }
    }
    let rows = list(
        ui,
        root,
        &[
            "DSC_4821_RAW.cr2 -> 2026_field_DSC_4821.cr2 | no conflicts",
            "DSC_4822_RAW.cr2 -> 2026_field_DSC_4822.cr2 | no conflicts",
            "DSC_4823_RAW.cr2 -> 2026_field_DSC_4823.cr2 | no conflicts",
            "DSC_4824_RAW.cr2 -> 2026_field_DSC_4824.cr2 | no conflicts",
            "DSC_4825_RAW.cr2 -> 2026_field_DSC_4825.cr2 | no conflicts",
            "DSC_4826_RAW.cr2 -> 2026_field_DSC_4826.cr2 | no conflicts",
        ],
    )?;
    ui.set_size(rows, 680, 160)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Sample preview: 6 files staged (prefix: '2026_field_', remove '_RAW', start #001). Ready."),
    )?;
    Ok(window)
}

/// `gui_calculator` — the dark scientific keypad.
fn scene_calculator<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_calculator").unwrap(), Some((318, 322)))?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    let display = child(ui, root, WidgetKind::Label, Some("0"))?;
    ui.set_size(display, 286, 48)?;
    ui.set_background_color(display, Theme::dark().colors.surface)?;
    ui.set_theme_override(display, ThemeOverride::FontSize(28.0))?;
    let status = child(ui, root, WidgetKind::Label, Some(""))?;
    ui.set_size(status, 286, 20)?;
    ui.set_background_color(status, Theme::dark().colors.surface)?;
    let keypad = column(ui, root)?;
    ui.set_flex_grow(keypad, 1.0)?;
    ui.set_container_gap(keypad, 6)?;
    let rows: [&[(&str, i32)]; 5] = [
        &[("7", 44), ("8", 44), ("9", 44), ("÷", 44)],
        &[
            ("4", 40),
            ("5", 40),
            ("6", 40),
            ("×", 40),
            ("(", 40),
            (")", 40),
        ],
        &[
            ("1", 40),
            ("2", 40),
            ("3", 40),
            ("−", 40),
            ("x²", 40),
            ("√", 40),
        ],
        &[("0", 40), (".", 40), ("%", 40), ("+", 40), ("＝", 84)],
        &[("Undo", 90), ("Clear", 90)],
    ];
    for keys in rows {
        let key_row = row(ui, keypad)?;
        ui.set_container_gap(key_row, 4)?;
        for &(label, width) in keys {
            let button = child(ui, key_row, WidgetKind::Button, Some(label))?;
            ui.set_size(button, width, 26)?;
        }
    }
    Ok(window)
}

/// `gui_controls_lab` — catalog, live preview, and inspector.
fn scene_controls_lab<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_controls_lab").unwrap(), Some((960, 680)))?;
    let search = child(ui, root, WidgetKind::TextInput, Some(""))?;
    ui.set_position(search, 20, 20)?;
    ui.set_size(search, 860, 28)?;
    let categories = list(
        ui,
        root,
        &[
            "All", "Text", "Input", "Choice", "Data", "Layout", "Feedback", "Drawing",
        ],
    )?;
    ui.set_position(categories, 20, 60)?;
    ui.set_size(categories, 210, 210)?;
    let entries = list(
        ui,
        root,
        &[
            "Window  ·  Top-level native window",
            "Container  ·  Groups and positions children",
            "Separator  ·  Horizontal or vertical rule",
            "GroupBox  ·  Titled border around content",
            "SplitPane  ·  Resizable two-pane divider",
            "Tabs  ·  Switches between attached pages",
            "Label  ·  Static text",
            "LinkLabel  ·  Clickable link that emits LinkActivated",
            "TextInput  ·  Single-line text entry",
            "TextArea  ·  Multi-line text editor",
            "Slider  ·  Numeric range control",
            "SpinBox  ·  Stepper for integer values",
            "DatePicker  ·  Calendar date entry",
            "Calendar  ·  Month view with selectable dates",
            "ComboBox  ·  Editable drop-down list",
            "Button  ·  Push button that emits Clicked",
            "Checkbox  ·  Two-state toggle",
            "RadioButton  ·  One-of-many option",
            "DataList  ·  Simple selection list",
            "ListView  ·  Multi-column row list",
            "DataGrid  ·  Virtual table with headers",
            "TreeView  ·  Hierarchical rows",
            "ProgressBar  ·  Determinate progress indicator",
            "AlertDialog  ·  Severity-styled message dialog",
            "FileChooserDialog  ·  Native open/save picker",
            "ColorDialog  ·  Portable RGBA colour picker (native mappings pending)",
            "FontDialog  ·  Portable font picker (native mappings pending)",
            "Toolbar  ·  Portable tool strip (Win32 and GTK native; Cocoa pending)",
            "Canvas  ·  Retained scene surface for custom drawing",
            "Image  ·  Raster image view",
            "VulkanCanvas  ·  GPU demo surface (GPU backends only)",
        ],
    )?;
    ui.set_position(entries, 250, 60)?;
    ui.set_size(entries, 390, 210)?;
    ui.set_selected_index(entries, 15)?;
    let preview = child(ui, root, WidgetKind::GroupBox, Some("Preview"))?;
    ui.set_position(preview, 20, 285)?;
    ui.set_size(preview, 620, 165)?;
    let preview_button = child(ui, preview, WidgetKind::Button, Some("Preview text"))?;
    ui.set_position(preview_button, 20, 30)?;
    ui.set_size(preview_button, 160, 34)?;

    let text_label = child(ui, root, WidgetKind::Label, Some("Preview text:"))?;
    ui.set_position(text_label, 660, 38)?;
    ui.set_size(text_label, 220, 18)?;
    let text_input = child(ui, root, WidgetKind::TextInput, Some("Preview text"))?;
    ui.set_position(text_input, 660, 60)?;
    ui.set_size(text_input, 220, 28)?;
    let slider = child(ui, root, WidgetKind::Slider, None)?;
    ui.set_position(slider, 660, 100)?;
    ui.set_size(slider, 220, 24)?;
    ui.set_range(slider, 0, 100)?;
    ui.set_value(slider, 35)?;
    let (enabled_row, _) = checkbox_row(ui, root, "Enabled", true)?;
    ui.set_position(enabled_row, 660, 140)?;
    ui.set_size(enabled_row, 220, 24)?;
    let (hidden_row, _) = checkbox_row(ui, root, "Hidden", false)?;
    ui.set_position(hidden_row, 660, 170)?;
    ui.set_size(hidden_row, 220, 24)?;
    let reset = child(ui, root, WidgetKind::Button, Some("Reset preview"))?;
    ui.set_position(reset, 660, 210)?;
    ui.set_size(reset, 220, 32)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Button · Choice · Push button that emits Clicked"),
    )?;
    ui.set_position(status, 20, 480)?;
    ui.set_size(status, 860, 20)?;
    let log = list(ui, root, &["Events: (none yet)"])?;
    ui.set_position(log, 20, 506)?;
    ui.set_size(log, 860, 98)?;
    Ok(window)
}

/// `gui_csv_editor` — the sales-pipeline workbench.
fn scene_csv_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_csv_editor").unwrap(), Some((1040, 720)))?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    let top = row(ui, root)?;
    ui.set_container_gap(top, 8)?;
    let open = child(ui, top, WidgetKind::FileChooserDialog, Some("Open CSV…"))?;
    ui.set_size(open, 150, 34)?;
    for (label, width) in [
        ("Confirm import", 150),
        ("Previous page", 125),
        ("Next / index", 140),
    ] {
        let button = child(ui, top, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 34)?;
    }
    let filters = row(ui, root)?;
    ui.set_container_gap(filters, 8)?;
    let filter_input = child(ui, filters, WidgetKind::TextInput, Some(""))?;
    ui.set_min_size(filter_input, 180, 32)?;
    ui.set_flex_grow(filter_input, 1.0)?;
    for (label, width) in [
        ("Filter", 75),
        ("Reset view", 95),
        ("Sort col", 85),
        ("Validate", 85),
    ] {
        let button = child(ui, filters, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 32)?;
    }
    let export = child(
        ui,
        filters,
        WidgetKind::FileChooserDialog,
        Some("Export visible…"),
    )?;
    ui.set_size(export, 150, 32)?;

    let grid = child(ui, root, WidgetKind::DataGrid, None)?;
    ui.set_min_size(grid, 700, 420)?;
    ui.set_flex_grow(grid, 1.0)?;
    let rows: Vec<Vec<String>> = [
        [
            "deal_id",
            "company",
            "contact",
            "country",
            "stage",
            "amount_usd",
            "close_date",
            "owner",
        ],
        [
            "D-2401",
            "Vandelay Imports",
            "Elif Dubois",
            "India",
            "Prospecting",
            "5500.00",
            "2026-08-02",
            "K. Watanabe",
        ],
        [
            "D-2402",
            "Sterling Cooper",
            "Elif Bauer",
            "Germany",
            "Closed Lost",
            "30750.00",
            "2026-10-10",
            "S. Rossi",
        ],
        [
            "D-2403",
            "Initech",
            "Nils Varga",
            "Netherlands",
            "Prospecting",
            "36500.00",
            "2026-09-22",
            "K. Watanabe",
        ],
        [
            "D-2404",
            "Dunder Mifflin",
            "Paz Kowalski",
            "United States",
            "Proposal",
            "26000.00",
            "2026-03-20",
            "K. Watanabe",
        ],
        [
            "D-2405",
            "Massive Dynamic",
            "Hana Haddad",
            "United Kingdom",
            "Qualified",
            "12250.00",
            "2026-12-25",
            "S. Rossi",
        ],
        [
            "D-2406",
            "Acme, Inc.",
            "Ivan Patel",
            "Brazil",
            "Prospecting",
            "7500.00",
            "2026-09-21",
            "S. Rossi",
        ],
        [
            "D-2407",
            "Aperture Labs",
            "Hana Yilmaz",
            "Germany",
            "Qualified",
            "18500.00",
            "2026-05-13",
            "L. Silva",
        ],
        [
            "D-2408",
            "Globex",
            "Noah Kim",
            "Japan",
            "Negotiation",
            "41000.00",
            "2026-11-04",
            "M. Chen",
        ],
        [
            "D-2409",
            "Soylent Corp",
            "Ana Souza",
            "Portugal",
            "Proposal",
            "9800.00",
            "2026-07-19",
            "S. Rossi",
        ],
    ]
    .iter()
    .map(|cells| cells.iter().map(|cell| (*cell).to_owned()).collect())
    .collect();
    ui.set_data_grid_rows(grid, &rows)?;
    match ui.set_data_grid_frozen_panes(grid, 1, 1) {
        Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
        Err(error) => return Err(error),
    }
    match ui.set_data_grid_col_width(grid, 0, 260) {
        Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
        Err(error) => return Err(error),
    }

    let inspector_row = row(ui, root)?;
    ui.set_container_gap(inspector_row, 8)?;
    let inspector = child(ui, inspector_row, WidgetKind::TextInput, Some(""))?;
    ui.set_min_size(inspector, 200, 32)?;
    ui.set_flex_grow(inspector, 1.0)?;
    for (label, width) in [
        ("Apply cell", 105),
        ("Undo", 70),
        ("Redo", 70),
        ("Copy", 70),
        ("Paste", 70),
    ] {
        let button = child(ui, inspector_row, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 32)?;
    }
    child(
        ui,
        root,
        WidgetKind::Label,
        Some(
            "Imported 120 deals from assets/showcase/sales_pipeline.csv · page 1 of 12 · 8 columns",
        ),
    )?;
    Ok(window)
}

/// `gui_drawing_board` — toolbar, palette, and representative artwork.
fn scene_drawing_board<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_drawing_board").unwrap(),
        Some((1120, 780)),
    )?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 4)?;
    ui.set_min_size(toolbar, 0, 40)?;
    for label in ["New", "Save", "Undo", "Redo", "Clear"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 60, 30)?;
    }
    for label in ["✏", "⌫", "╱", "▭", "◯", "▽", "⌗", "⬚", "𝐣"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 40, 30)?;
    }
    let size_label = child(ui, toolbar, WidgetKind::Label, Some("Size"))?;
    ui.set_size(size_label, 40, 30)?;
    let size = child(ui, toolbar, WidgetKind::SpinBox, None)?;
    ui.set_range(size, 1, 32)?;
    ui.set_value(size, 3)?;
    ui.set_size(size, 64, 30)?;
    let chooser = child(
        ui,
        toolbar,
        WidgetKind::FileChooserDialog,
        Some("Open Image"),
    )?;
    ui.set_size(chooser, 130, 30)?;

    let palette = row(ui, root)?;
    ui.set_min_size(palette, 0, 32)?;
    for rgb in [
        [0, 0, 0],
        [255, 255, 255],
        [128, 128, 128],
        [120, 20, 20],
        [220, 30, 30],
        [245, 130, 32],
        [250, 220, 60],
        [60, 170, 70],
        [30, 150, 150],
        [170, 200, 240],
        [40, 80, 200],
        [20, 40, 90],
        [120, 60, 180],
        [240, 130, 180],
        [150, 90, 50],
        [180, 230, 180],
    ] {
        let swatch = child(ui, palette, WidgetKind::Button, Some(""))?;
        ui.set_size(swatch, 26, 26)?;
        ui.set_background_color(swatch, Color::rgb(rgb[0], rgb[1], rgb[2]))?;
    }

    let scroll = child(ui, root, WidgetKind::Container, None)?;
    ui.set_container_scroll(scroll, true, true)?;
    ui.set_background_color(scroll, Color::rgb(0xEE, 0xEE, 0xEE))?;
    ui.set_min_size(scroll, 800, 500)?;
    ui.set_flex_grow(scroll, 1.0)?;
    let canvas = ui.create_with(WidgetKind::Canvas, |spec| {
        spec.size = Some((800, 600));
    })?;
    attach(ui, scroll, canvas)?;
    ui.set_min_size(canvas, 800, 600)?;
    ui.set_flex_grow(canvas, 1.0)?;
    // Representative starter artwork, mirroring the example's seeded scene
    // without depending on a native raster surface.
    let mut scene = CanvasScene::new(800.0, 600.0);
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 40,
            y: 40,
            width: 220,
            height: 140,
        },
        fill: Some(Color::rgb(40, 80, 200)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 300,
            y: 70,
            width: 160,
            height: 90,
        },
        fill: Some(Color::rgb(250, 220, 60)),
        stroke: Some(Color::rgb(120, 20, 20)),
        stroke_width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (60, 260),
        to: (520, 300),
        color: Color::rgb(220, 30, 30),
        width: 6,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (560, 80),
        to: (720, 240),
        color: Color::rgb(60, 170, 70),
        width: 4,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (60, 360),
        text: "Drawing Board — representative starter artwork".to_owned(),
        color: Color::rgb(20, 40, 90),
        size: 18,
    });
    ui.set_canvas_scene(canvas, &scene)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Ready — Pencil · size 3 · 800 × 600 document"),
    )?;
    ui.set_size(status, 1100, 24)?;
    Ok(window)
}

/// `gui_example_browser` — the branded catalog browser.
fn scene_example_browser<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_example_browser").unwrap(),
        Some((1220, 800)),
    )?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    ui.set_background_color(root, Color::rgb(13, 17, 23))?;
    let header = row(ui, root)?;
    ui.set_min_size(header, 1220, 88)?;
    ui.set_container_padding(header, 14)?;
    ui.set_container_gap(header, 14)?;
    ui.set_background_color(header, Color::rgb(22, 27, 34))?;
    let mark = image_widget(ui, header, WEB_THUMB_BLUE, 60, 60)?;
    let _ = mark;
    let titles = column(ui, header)?;
    ui.set_size(titles, 720, 60)?;
    let title = child(
        ui,
        titles,
        WidgetKind::Label,
        Some("native-gui  Example Browser"),
    )?;
    ui.set_size(title, 720, 34)?;
    ui.set_theme_override(title, ThemeOverride::FontSize(24.0))?;
    let subtitle = child(
        ui,
        titles,
        WidgetKind::Label,
        Some("74 examples   ·   one shared Rust API   ·   native Win32 · GTK4 · Cocoa controls"),
    )?;
    ui.set_size(subtitle, 720, 24)?;
    let badge = child(ui, header, WidgetKind::Label, Some("  Web · WASM DOM  "))?;
    ui.set_size(badge, 170, 34)?;
    ui.set_background_color(badge, Color::rgb(247, 120, 48))?;

    let rule = child(ui, root, WidgetKind::Container, None)?;
    ui.set_size(rule, 1220, 3)?;
    ui.set_background_color(rule, Color::rgb(247, 120, 48))?;

    let body = row(ui, root)?;
    ui.set_flex_grow(body, 1.0)?;
    ui.set_container_gap(body, 16)?;
    ui.set_container_padding(body, 16)?;
    ui.set_background_color(body, Color::rgb(13, 17, 23))?;
    let sidebar = column(ui, body)?;
    ui.set_size(sidebar, 360, 620)?;
    ui.set_container_padding(sidebar, 12)?;
    ui.set_container_gap(sidebar, 10)?;
    ui.set_background_color(sidebar, Color::rgb(22, 27, 34))?;
    child(ui, sidebar, WidgetKind::Label, Some("Search"))?;
    let search = child(ui, sidebar, WidgetKind::TextInput, Some(""))?;
    ui.set_size(search, 336, 32)?;
    let chips = row(ui, sidebar)?;
    ui.set_container_gap(chips, 6)?;
    for label in ["All", "Apps", "Demos", "Widgets"] {
        let chip = child(ui, chips, WidgetKind::Button, Some(label))?;
        ui.set_size(chip, 78, 32)?;
    }
    let catalog = list(
        ui,
        sidebar,
        &[
            "gui_calculator · application",
            "gui_todo_board · application",
            "gui_csv_editor · application",
            "gui_file_manager · application",
            "gui_access · demo",
            "gui_keyboard · demo",
            "gui_tray_icon · demo",
            "gui_widget_button · widget",
            "gui_widget_data_grid · widget",
            "gui_widget_tabs · widget",
            "gui_widget_tree_view · widget",
        ],
    )?;
    ui.set_size(catalog, 336, 420)?;
    ui.set_flex_grow(catalog, 1.0)?;
    child(ui, sidebar, WidgetKind::Label, Some("11 of 74 examples"))?;

    let card = column(ui, body)?;
    ui.set_flex_grow(card, 1.0)?;
    ui.set_container_padding(card, 16)?;
    ui.set_container_gap(card, 8)?;
    ui.set_background_color(card, Color::rgb(22, 27, 34))?;
    let detail_title = child(ui, card, WidgetKind::Label, Some("gui_calculator"))?;
    ui.set_size(detail_title, 780, 34)?;
    ui.set_theme_override(detail_title, ThemeOverride::FontSize(24.0))?;
    child(
        ui,
        card,
        WidgetKind::Label,
        Some("Application · 318 × 322 · native controls"),
    )?;
    child(
        ui,
        card,
        WidgetKind::Label,
        Some("A dark scientific calculator with a portable keypad, copy/paste, and standard/scientific views."),
    )?;
    let preview_frame = child(ui, card, WidgetKind::Container, None)?;
    ui.set_size(preview_frame, 780, 320)?;
    ui.set_container_padding(preview_frame, 8)?;
    ui.set_background_color(preview_frame, Color::rgb(13, 17, 23))?;
    let preview = image_widget(ui, preview_frame, WEB_THUMB_BLUE, 760, 300)?;
    ui.set_flex_grow(preview, 1.0)?;
    child(
        ui,
        card,
        WidgetKind::Label,
        Some("Preview: Web lane capture · 1280 × 800 viewport"),
    )?;
    child(
        ui,
        card,
        WidgetKind::Label,
        Some("About: the same example source runs on Win32, GTK4, Cocoa, the Web DOM lane, and the TUI cell grid."),
    )?;
    child(
        ui,
        card,
        WidgetKind::Label,
        Some("Widgets: Window · Container · Label · Button · ComboBox · Menu"),
    )?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Ready · select an example to inspect it · launch commands are disabled on the Web lane"),
    )?;
    ui.set_min_size(status, 1220, 24)?;
    Ok(window)
}

/// `gui_file_manager` — synthetic two-pane browser data (no live user files).
fn scene_file_manager<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_file_manager").unwrap(), Some((960, 600)))?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    let tabs = row(ui, root)?;
    ui.set_min_size(tabs, 0, 32)?;
    let tab = child(ui, tabs, WidgetKind::Button, Some("Home"))?;
    ui.set_size(tab, 120, 30)?;
    let new_tab = child(ui, tabs, WidgetKind::Button, Some("+"))?;
    ui.set_size(new_tab, 32, 30)?;

    let toolbar = row(ui, root)?;
    ui.set_min_size(toolbar, 0, 32)?;
    ui.set_container_gap(toolbar, 6)?;
    for label in ["Back", "Forward", "Up", "Refresh"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 76, 30)?;
    }
    let path = child(ui, toolbar, WidgetKind::TextInput, Some("/home/demo"))?;
    ui.set_min_size(path, 300, 30)?;
    ui.set_flex_grow(path, 0.8)?;
    let filter = child(ui, toolbar, WidgetKind::TextInput, Some("Filter…"))?;
    ui.set_min_size(filter, 120, 30)?;
    ui.set_flex_grow(filter, 0.2)?;

    let crumbs = row(ui, root)?;
    ui.set_min_size(crumbs, 0, 28)?;
    for crumb in ["Home", "›", "Documents"] {
        child(ui, crumbs, WidgetKind::Label, Some(crumb))?;
    }

    let split = row(ui, root)?;
    ui.set_size(split, 930, 460)?;
    ui.set_flex_grow(split, 1.0)?;
    ui.set_container_gap(split, 8)?;
    let left = column(ui, split)?;
    ui.set_size(left, 240, 460)?;
    ui.set_flex_grow(left, 0.28)?;
    ui.set_container_gap(left, 8)?;
    let places = list(
        ui,
        left,
        &[
            "Home",
            "Documents",
            "Downloads",
            "Pictures",
            "Music",
            "Videos",
        ],
    )?;
    ui.set_min_size(places, 220, 170)?;
    ui.set_flex_grow(places, 0.35)?;
    let tree = child(ui, left, WidgetKind::TreeView, None)?;
    ui.set_min_size(tree, 220, 300)?;
    ui.set_flex_grow(tree, 0.65)?;
    ui.set_tree_items(
        tree,
        &[
            TreeItem::new("Home")
                .with_child(TreeItem::new("Documents").with_child(TreeItem::new("Projects")))
                .with_child(TreeItem::new("Downloads"))
                .with_child(TreeItem::new("Pictures")),
            TreeItem::new("Archive"),
        ],
    )?;
    let grid = child(ui, split, WidgetKind::ListView, None)?;
    ui.set_size(grid, 680, 460)?;
    ui.set_flex_grow(grid, 1.0)?;
    ui.set_data_list_items(
        grid,
        &[
            "📁 Documents".to_owned(),
            "📁 Downloads".to_owned(),
            "📁 Pictures".to_owned(),
            "📁 Projects".to_owned(),
            "📄 notes.txt".to_owned(),
            "📄 report.pdf".to_owned(),
            "🖼 photo.png".to_owned(),
            "📄 budget.csv".to_owned(),
        ],
    )?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Ready · Home · 8 items · synthetic preview data (the Web lane does not read live folders)"),
    )?;
    ui.set_min_size(status, 0, 24)?;
    Ok(window)
}

/// `gui_http_inspector` — request and response tabs with the default request.
fn scene_http_inspector<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_http_inspector").unwrap(),
        Some((880, 680)),
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let bar = row(ui, root)?;
    let method = child(
        ui,
        bar,
        WidgetKind::ComboBox,
        Some("GET|POST|PUT|DELETE|PATCH|HEAD|OPTIONS"),
    )?;
    ui.set_min_size(method, 100, 32)?;
    ui.set_selected_index(method, 0)?;
    let url = child(
        ui,
        bar,
        WidgetKind::TextInput,
        Some("http://127.0.0.1:8080/get"),
    )?;
    ui.set_flex_grow(url, 1.0)?;
    ui.set_min_size(url, 380, 32)?;
    for label in ["Send", "Cancel", "Save"] {
        let button = child(ui, bar, WidgetKind::Button, Some(label))?;
        ui.set_min_size(button, 72, 32)?;
        if label == "Cancel" {
            ui.set_enabled(button, false)?;
        }
    }
    let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
    ui.set_min_size(progress, 860, 6)?;
    ui.set_value(progress, 0)?;
    let status_row = row(ui, root)?;
    ui.set_container_gap(status_row, 12)?;
    for (text, width) in [("Status: Idle", 260), ("Time: -", 140), ("Size: -", 140)] {
        let label = child(ui, status_row, WidgetKind::Label, Some(text))?;
        ui.set_min_size(label, width, 24)?;
    }

    child(
        ui,
        root,
        WidgetKind::Label,
        Some("REQUEST — Headers (active tab)"),
    )?;
    let header_row = row(ui, root)?;
    let name = child(ui, header_row, WidgetKind::TextInput, Some(""))?;
    ui.set_min_size(name, 180, 28)?;
    let value = child(ui, header_row, WidgetKind::TextInput, Some(""))?;
    ui.set_min_size(value, 280, 28)?;
    ui.set_flex_grow(value, 1.0)?;
    for label in ["Add Header", "Clear"] {
        let button = child(ui, header_row, WidgetKind::Button, Some(label))?;
        ui.set_min_size(button, 100, 28)?;
    }
    let headers = list(ui, root, &["Accept: application/json"])?;
    ui.set_min_size(headers, 840, 110)?;
    child(ui, root, WidgetKind::Label, Some("Request body"))?;
    let body = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some("{\"name\": \"test\", \"active\": true}"),
    )?;
    ui.set_size(body, 856, 80)?;
    child(ui, root, WidgetKind::Label, Some("Collections"))?;
    let collections = list(
        ui,
        root,
        &[
            "GET http://127.0.0.1:8080/get",
            "POST http://127.0.0.1:8080/post",
        ],
    )?;
    ui.set_size(collections, 856, 70)?;

    child(ui, root, WidgetKind::Label, Some("RESPONSE — Pretty"))?;
    let response = child(ui, root, WidgetKind::TextArea, Some("(No response yet)"))?;
    ui.set_flex_grow(response, 1.0)?;
    ui.set_min_size(response, 856, 120)?;
    Ok(window)
}

/// `gui_job_runner` — the build dashboard with six pending demo jobs.
fn scene_job_runner<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_job_runner").unwrap(), Some((1040, 680)))?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    ui.set_flex_grow(root, 1.0)?;
    let header = row(ui, root)?;
    ui.set_container_gap(header, 12)?;
    let title = child(
        ui,
        header,
        WidgetKind::Label,
        Some("native-gui Job Runner & Build Dashboard"),
    )?;
    ui.set_size(title, 280, 24)?;
    let stats = child(
        ui,
        header,
        WidgetKind::Label,
        Some("Total: 6 | Active: 0/4 | Done: 0 | Failed: 0 | Pending: 6"),
    )?;
    ui.set_flex_grow(stats, 1.0)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 8)?;
    for (label, width) in [
        ("▶ Run All", 100),
        ("⏹ Stop All", 100),
        ("🗑 Clear / Reset", 145),
        ("[-]", 36),
        ("[+]", 36),
    ] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 28)?;
    }
    let concurrency = child(ui, toolbar, WidgetKind::Label, Some("Concurrency: 4"))?;
    ui.set_size(concurrency, 130, 28)?;

    let split = row(ui, root)?;
    ui.set_flex_grow(split, 1.0)?;
    ui.set_container_gap(split, 12)?;
    let left = column(ui, split)?;
    ui.set_flex_grow(left, 1.0)?;
    ui.set_container_gap(left, 4)?;
    child(ui, left, WidgetKind::Label, Some("Configured Jobs:"))?;
    for (label, value) in [
        ("Name:", "cargo-check"),
        ("Command:", "cargo"),
        ("Args (space-separated):", "check --lib"),
    ] {
        let field_row = row(ui, left)?;
        ui.set_container_gap(field_row, 6)?;
        let name = child(ui, field_row, WidgetKind::Label, Some(label))?;
        ui.set_size(name, 150, 26)?;
        let input = child(ui, field_row, WidgetKind::TextInput, Some(value))?;
        ui.set_flex_grow(input, 1.0)?;
    }
    let editor = row(ui, left)?;
    ui.set_container_gap(editor, 6)?;
    for label in ["New", "Add Job", "Save Changes"] {
        child(ui, editor, WidgetKind::Button, Some(label))?;
    }
    let jobs = list(
        ui,
        left,
        &[
            "#1  cargo-check   [⏳ PENDING]   0.0s  cargo check --lib",
            "#2  cargo-test    [⏳ PENDING]   0.0s  cargo test --lib -- widget",
            "#3  clippy-lint   [⏳ PENDING]   0.0s  cargo clippy --lib",
            "#4  code-format   [⏳ PENDING]   0.0s  cargo fmt -- --check",
            "#5  doc-build     [⏳ PENDING]   0.0s  cargo doc --no-deps",
            "#6  backlog-check [⏳ PENDING]   0.0s  python3 scripts/check_backlog.py",
        ],
    )?;
    ui.set_min_size(jobs, 420, 300)?;
    ui.set_flex_grow(jobs, 1.0)?;
    ui.set_selected_index(jobs, 0)?;

    let right = column(ui, split)?;
    ui.set_flex_grow(right, 1.0)?;
    ui.set_container_gap(right, 4)?;
    child(ui, right, WidgetKind::Label, Some("Log Output:"))?;
    child(
        ui,
        right,
        WidgetKind::Label,
        Some("Status: [⏳ PENDING] | Elapsed: 0.0s"),
    )?;
    let log = child(ui, right, WidgetKind::TextArea, Some(""))?;
    ui.set_min_size(log, 380, 370)?;
    ui.set_flex_grow(log, 1.0)?;
    child(ui, root, WidgetKind::Label, Some("Ready."))?;
    Ok(window)
}

/// `gui_log_viewer` — the seeded cluster log and selected entry detail.
fn scene_log_viewer<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_log_viewer").unwrap(), Some((960, 780)))?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    let heading = row(ui, root)?;
    ui.set_container_gap(heading, 12)?;
    child(ui, heading, WidgetKind::Label, Some("LOG VIEWER"))?;
    child(
        ui,
        heading,
        WidgetKind::Label,
        Some("Follow a live file, filter events, and inspect details"),
    )?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 8)?;
    let chooser = child(
        ui,
        toolbar,
        WidgetKind::FileChooserDialog,
        Some("Open Log File"),
    )?;
    ui.set_size(chooser, 180, 32)?;
    let pause = child(ui, toolbar, WidgetKind::Button, Some("Pause"))?;
    ui.set_size(pause, 104, 32)?;
    let filters = row(ui, root)?;
    ui.set_container_gap(filters, 8)?;
    child(ui, filters, WidgetKind::Label, Some("SEVERITY"))?;
    for label in ["All", "Info", "Warn", "Error"] {
        let button = child(ui, filters, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 76, 32)?;
    }
    let filter_input = child(ui, filters, WidgetKind::TextInput, Some(""))?;
    ui.set_size(filter_input, 260, 32)?;
    child(ui, root, WidgetKind::Label, Some("LIVE LOG"))?;
    let rows = list(
        ui,
        root,
        &[
            "[INFO] Cluster manager initialized on leader node 10.0.1.15:9090",
            "[INFO] Discovered 4 worker nodes in region us-east-2a",
            "[INFO] Ingress controller listening on 0.0.0.0:443 (TLS enabled)",
            "[INFO] HTTP GET /api/v1/health from 10.0.2.14 returned 200 OK (2ms)",
            "[WARN] Slow query detected on orders_idx table: duration 342ms > threshold 250ms",
            "[INFO] Connection pool idle count: 18/20 connections active",
            "[INFO] JWT session token refreshed for user usr_498194",
            "[WARN] Memory utilization on worker-node-03 reached 78% (soft limit 75%)",
            "[ERROR] Database connection pool timed out after 5000ms",
            "[WARN] Rate limit approaching threshold for client 192.168.1.104 (82/100 req/min)",
        ],
    )?;
    ui.set_size(rows, 936, 400)?;
    ui.set_selected_index(rows, 0)?;
    let detail_header = row(ui, root)?;
    ui.set_container_gap(detail_header, 8)?;
    child(ui, detail_header, WidgetKind::Label, Some("ENTRY DETAILS"))?;
    let copy = child(ui, detail_header, WidgetKind::Button, Some("Copy"))?;
    ui.set_size(copy, 104, 30)?;
    let detail = child(
        ui,
        root,
        WidgetKind::TextArea,
        Some("seq=1  epoch=1  level=INFO\n[INFO] Cluster manager initialized on leader node 10.0.1.15:9090"),
    )?;
    ui.set_size(detail, 936, 140)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Tailing /var/log/native-gui-cluster-api.log · 26 entries · 1 selected"),
    )?;
    Ok(window)
}

/// `gui_markdown_editor` — the sample document with live word/position stats.
fn scene_markdown_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_markdown_editor").unwrap(),
        Some((960, 640)),
    )?;
    let toolbar = row(ui, root)?;
    ui.set_min_size(toolbar, 0, 34)?;
    for label in [
        "Bold", "Italic", "Heading", "List", "Quote", "Code", "Link", "Undo", "Redo",
    ] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 78, 30)?;
    }
    let sample = "# Release Notes — Native GUI 1.0\n\n\
Welcome to **Native GUI**, the modern cross-platform GUI framework for Rust.\n\n\
## Live WYSIWYG Word Processor\n\n\
Markdown Editor renders your Markdown *live while you type* with real native controls:\n\
- **Win32** controls on Windows\n\
- **GTK4** widgets on Linux\n\
- **Cocoa / AppKit** on macOS\n\n\
### Supported Formatting\n\n\
- **Bold text**, *italic text*, and ~~strikethrough~~\n\
- Inline `code` and multi-line syntax blocks\n\
- Task lists with `- [x]` completion markers\n\n\
> \"Cross-platform without compromise: native widgets, zero webview emulation.\"";
    let editor = child(ui, root, WidgetKind::RichText, Some(sample))?;
    ui.set_flex_grow(editor, 1.0)?;
    ui.set_min_size(editor, 200, 200)?;
    let status_bar = row(ui, root)?;
    ui.set_container_padding(status_bar, 4)?;
    ui.set_container_gap(status_bar, 16)?;
    ui.set_min_size(status_bar, 0, 26)?;
    child(
        ui,
        status_bar,
        WidgetKind::Label,
        Some("89 words · 646 chars"),
    )?;
    child(ui, status_bar, WidgetKind::Label, Some("Ln 19, Col 1"))?;
    child(ui, status_bar, WidgetKind::Label, Some("Saved"))?;
    child(
        ui,
        status_bar,
        WidgetKind::Label,
        Some("Sample document loaded — 89 words"),
    )?;
    Ok(window)
}

/// `gui_photo_gallery` — the three-pane gallery with sample tiles.
fn scene_photo_gallery<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_photo_gallery").unwrap(),
        Some((1100, 740)),
    )?;
    ui.set_container_padding(root, 10)?;
    ui.set_container_gap(root, 8)?;
    let main = row(ui, root)?;
    ui.set_flex_grow(main, 1.0)?;
    ui.set_container_gap(main, 10)?;
    let left = column(ui, main)?;
    ui.set_min_size(left, 210, 0)?;
    ui.set_container_gap(left, 8)?;
    let places = list(
        ui,
        left,
        &[
            "All Photos",
            "Favorites",
            "Recent",
            "Pictures",
            "Camera Roll",
        ],
    )?;
    ui.set_size(places, 210, 170)?;
    let collections = child(ui, left, WidgetKind::TreeView, None)?;
    ui.set_size(collections, 210, 330)?;
    ui.set_flex_grow(collections, 1.0)?;
    ui.set_tree_items(
        collections,
        &[
            TreeItem::new("2026")
                .with_child(TreeItem::new("Spring"))
                .with_child(TreeItem::new("Summer")),
            TreeItem::new("2025").with_child(TreeItem::new("Archive")),
        ],
    )?;

    let content = row(ui, main)?;
    ui.set_flex_grow(content, 1.0)?;
    ui.set_container_gap(content, 12)?;
    let right = column(ui, content)?;
    ui.set_flex_grow(right, 1.0)?;
    ui.set_container_gap(right, 10)?;
    let toolbar = row(ui, right)?;
    ui.set_container_gap(toolbar, 8)?;
    for label in ["Scan folder", "Refresh", "Slideshow"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 120, 36)?;
    }
    let controls = row(ui, right)?;
    ui.set_container_gap(controls, 8)?;
    let search = child(ui, controls, WidgetKind::TextInput, Some("Search photos"))?;
    ui.set_min_size(search, 260, 32)?;
    ui.set_flex_grow(search, 1.0)?;
    let filter = child(
        ui,
        controls,
        WidgetKind::ComboBox,
        Some("All photos|Favorites|Rated 4+|Recent"),
    )?;
    ui.set_size(filter, 160, 32)?;
    ui.set_selected_index(filter, 0)?;
    let sort = child(
        ui,
        controls,
        WidgetKind::ComboBox,
        Some("Name|Date|Rating|Size"),
    )?;
    ui.set_size(sort, 140, 32)?;
    ui.set_selected_index(sort, 0)?;
    let grid = column(ui, right)?;
    ui.set_container_scroll(grid, false, true)?;
    ui.set_flex_grow(grid, 1.0)?;
    ui.set_container_gap(grid, 8)?;
    for row_index in 0..2 {
        let tile_row = row(ui, grid)?;
        ui.set_container_gap(tile_row, 8)?;
        for col in 0..4 {
            let source = if (row_index + col) % 2 == 0 {
                WEB_THUMB_BLUE
            } else {
                WEB_THUMB_AMBER
            };
            image_widget(ui, tile_row, source, 148, 96)?;
        }
    }
    let status = child(
        ui,
        right,
        WidgetKind::Label,
        Some("Ready · 8 sample photos (the Web lane does not scan live folders)"),
    )?;
    ui.set_min_size(status, 0, 24)?;

    let inspector = column(ui, content)?;
    ui.set_size(inspector, 226, 620)?;
    ui.set_container_gap(inspector, 8)?;
    child(ui, inspector, WidgetKind::Label, Some("Inspector"))?;
    image_widget(ui, inspector, WEB_THUMB_BLUE, 200, 150)?;
    child(ui, inspector, WidgetKind::Label, Some("beach_sunset.jpg"))?;
    child(
        ui,
        inspector,
        WidgetKind::Label,
        Some("2026-07-14 · 4032 × 3024 · 3.2 MB"),
    )?;
    child(ui, inspector, WidgetKind::Label, Some("Rating"))?;
    let rating = row(ui, inspector)?;
    for label in ["★", "★", "★", "☆", "☆"] {
        child(ui, rating, WidgetKind::Button, Some(label))?;
    }
    checkbox_row(ui, inspector, "Favorite", true)?;
    child(
        ui,
        inspector,
        WidgetKind::Label,
        Some("8 photos · 2 favorites · 0 hidden"),
    )?;
    let interval = child(
        ui,
        inspector,
        WidgetKind::ComboBox,
        Some("3 seconds|5 seconds|10 seconds"),
    )?;
    ui.set_size(interval, 200, 28)?;
    ui.set_selected_index(interval, 0)?;
    checkbox_row(ui, inspector, "Loop slideshow", true)?;
    let viewer_controls = row(ui, inspector)?;
    ui.set_container_gap(viewer_controls, 6)?;
    for label in ["←", "Play", "→", "Fit"] {
        child(ui, viewer_controls, WidgetKind::Button, Some(label))?;
    }
    Ok(window)
}

/// `gui_preferences` — the General tab with defaults.
fn scene_preferences<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_preferences").unwrap(), Some((640, 540)))?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 10)?;
    let tabs = child(ui, root, WidgetKind::Tabs, None)?;
    ui.set_min_size(tabs, 600, 300)?;
    ui.set_flex_grow(tabs, 1.0)?;
    let general = column(ui, tabs)?;
    ui.set_container_padding(general, 10)?;
    ui.set_container_gap(general, 10)?;
    child(ui, general, WidgetKind::Label, Some("General preferences"))?;
    checkbox_row(ui, general, "Restore last session", true)?;
    checkbox_row(ui, general, "Check for updates", true)?;
    let theme_label = child(ui, general, WidgetKind::Label, Some("Theme"))?;
    ui.set_size(theme_label, 200, 20)?;
    let themes = list(ui, general, &["System", "Light", "Dark"])?;
    ui.set_size(themes, 220, 90)?;
    ui.set_selected_index(themes, 0)?;
    let editor = column(ui, tabs)?;
    ui.set_container_padding(editor, 10)?;
    ui.set_container_gap(editor, 10)?;
    child(ui, editor, WidgetKind::Label, Some("Font size (pt)"))?;
    let font = child(ui, editor, WidgetKind::SpinBox, None)?;
    ui.set_range(font, 8, 32)?;
    ui.set_step(font, 1)?;
    ui.set_value(font, 14)?;
    checkbox_row(ui, editor, "Wrap long lines", true)?;
    let advanced = column(ui, tabs)?;
    ui.set_container_padding(advanced, 10)?;
    ui.set_container_gap(advanced, 10)?;
    checkbox_row(ui, advanced, "Show advanced settings", false)?;
    ui.set_tab_items(
        tabs,
        &[
            "General".to_owned(),
            "Editor".to_owned(),
            "Advanced".to_owned(),
        ],
    )?;
    ui.set_selected_index(tabs, 0)?;
    let footer = row(ui, root)?;
    ui.set_container_gap(footer, 10)?;
    for (label, width) in [("Save", 120), ("Reset defaults", 150), ("Revert", 120)] {
        let button = child(ui, footer, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 32)?;
    }
    let status = child(ui, root, WidgetKind::Label, Some("Defaults loaded"))?;
    ui.set_size(status, 600, 20)?;
    child(ui, root, WidgetKind::Label, Some(""))?;
    Ok(window)
}

/// `gui_sqlite_explorer` — the read-only browser with the users result set.
fn scene_sqlite_explorer<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_sqlite_explorer").unwrap(),
        Some((1024, 700)),
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 6)?;
    for label in ["Open Sample DB", "Refresh", "Schema", "Export"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 120, 30)?;
    }
    let header = row(ui, root)?;
    ui.set_min_size(header, 0, 36)?;
    child(
        ui,
        header,
        WidgetKind::Label,
        Some("  SQLite Explorer — Read-Only Database Browser  |  "),
    )?;
    child(
        ui,
        header,
        WidgetKind::Label,
        Some("DB: 'eCommerce Sample DB' (4 tables, 46 total rows)"),
    )?;
    let split = row(ui, root)?;
    ui.set_flex_grow(split, 1.0)?;
    let left = column(ui, split)?;
    ui.set_size(left, 250, 540)?;
    ui.set_min_size(left, 250, 0)?;
    ui.set_flex_grow(left, 0.28)?;
    ui.set_container_gap(left, 6)?;
    let schema_title = child(ui, left, WidgetKind::Label, Some("Tables in Database:"))?;
    ui.set_position(schema_title, 0, 0)?;
    ui.set_size(schema_title, 240, 20)?;
    let tables = child(ui, left, WidgetKind::ListView, None)?;
    ui.set_data_list_items(
        tables,
        &[
            "users".to_owned(),
            "products".to_owned(),
            "orders".to_owned(),
            "order_items".to_owned(),
        ],
    )?;
    ui.set_position(tables, 0, 24)?;
    ui.set_size(tables, 240, 140)?;
    ui.set_selected_index(tables, 0)?;
    let modes = row(ui, left)?;
    ui.set_position(modes, 0, 170)?;
    ui.set_size(modes, 240, 28)?;
    ui.set_container_gap(modes, 6)?;
    for label in ["Schema Details", "ER Diagram"] {
        let button = child(ui, modes, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 115, 28)?;
    }
    let schema = child(
        ui,
        left,
        WidgetKind::TextArea,
        Some("CREATE TABLE users (\n  id INTEGER PRIMARY KEY,\n  username TEXT NOT NULL,\n  email TEXT,\n  role TEXT DEFAULT 'customer',\n  avatar BLOB,\n  created_at TEXT\n);"),
    )?;
    let _ = ui.set_monospace(schema, true);
    ui.set_position(schema, 0, 204)?;
    ui.set_size(schema, 240, 300)?;
    let quick = row(ui, left)?;
    ui.set_position(quick, 0, 510)?;
    ui.set_size(quick, 240, 28)?;
    ui.set_container_gap(quick, 6)?;
    for label in ["SELECT *", "PRAGMA info"] {
        let button = child(ui, quick, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 115, 28)?;
    }

    let right = column(ui, split)?;
    ui.set_min_size(right, 640, 0)?;
    ui.set_flex_grow(right, 0.72)?;
    ui.set_container_gap(right, 6)?;
    child(ui, right, WidgetKind::Label, Some("SQL Query (Read-Only):"))?;
    let query = child(
        ui,
        right,
        WidgetKind::TextArea,
        Some("SELECT * FROM users;"),
    )?;
    let _ = ui.set_monospace(query, true);
    ui.set_min_size(query, 520, 70)?;
    let query_bar = row(ui, right)?;
    ui.set_container_gap(query_bar, 6)?;
    for (label, width) in [
        ("Run Query", 100),
        ("Cancel", 80),
        ("Clear", 80),
        ("Sample: Join", 110),
        ("Tricky IDs", 100),
    ] {
        let button = child(ui, query_bar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 28)?;
    }
    let page_bar = row(ui, right)?;
    ui.set_container_gap(page_bar, 6)?;
    for (label, width) in [("<<", 40), ("< Prev", 70)] {
        let button = child(ui, page_bar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 26)?;
    }
    child(
        ui,
        page_bar,
        WidgetKind::Label,
        Some("Page 1 of 1 (5 rows)"),
    )?;
    for (label, width) in [("Next >", 70), (">>", 40), ("Size: 10", 85)] {
        let button = child(ui, page_bar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, width, 26)?;
    }
    let grid = child(ui, right, WidgetKind::DataGrid, None)?;
    ui.set_min_size(grid, 640, 300)?;
    ui.set_flex_grow(grid, 1.0)?;
    let rows: Vec<Vec<String>> = [
        ["id", "username", "email", "role", "avatar", "created_at"],
        [
            "1",
            "alice_wonderland",
            "alice@example.com",
            "admin",
            "BLOB(4)",
            "2026-01-10 09:30:00",
        ],
        [
            "2",
            "bob_builder",
            "bob@construction.org",
            "member",
            "NULL",
            "2026-01-12 11:15:00",
        ],
        [
            "3",
            "田中太郎 (Tanaka)",
            "tanaka@tokyo.jp",
            "member",
            "BLOB(3)",
            "2026-01-15 14:00:00",
        ],
        [
            "4",
            "Marie Curie ⚛️",
            "NULL",
            "vip",
            "NULL",
            "2026-02-01 08:00:00",
        ],
        [
            "5",
            "José García",
            "jose@empresa.es",
            "member",
            "BLOB(4)",
            "2026-02-14 16:45:00",
        ],
    ]
    .iter()
    .map(|cells| cells.iter().map(|cell| (*cell).to_owned()).collect())
    .collect();
    ui.set_data_grid_rows(grid, &rows)?;
    match ui.set_data_grid_frozen_panes(grid, 1, 0) {
        Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
        Err(error) => return Err(error),
    }
    child(
        ui,
        right,
        WidgetKind::Label,
        Some("Ready · Read-only database browser · 5 rows returned"),
    )?;
    Ok(window)
}

/// `gui_text_editor` — the README excerpt with the toolbar and status line.
fn scene_text_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_text_editor").unwrap(), Some((600, 480)))?;
    ui.set_background_color(root, Color::rgb(240, 240, 240))?;
    let toolbar_row = row(ui, root)?;
    ui.set_container_padding(toolbar_row, 8)?;
    ui.set_container_gap(toolbar_row, 8)?;
    ui.set_background_color(toolbar_row, Color::rgb(220, 220, 220))?;
    for label in [
        "New", "Open", "Save", "Save As", "Undo", "Redo", "Cut", "Copy", "Paste", "Find",
    ] {
        let button = child(ui, toolbar_row, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 58, 28)?;
    }
    let readme = "# Native GUI\n\n\
<img align=\"right\" src=\"docs/screenshots/brand/mark.svg\" width=\"96\" alt=\"Native GUI mark\">\n\n\
**Write once. Ship native. Test anywhere.**\n\n\
If you are building a desktop app in Rust, you should not have to choose between a webview shell and a custom-drawn imitation of the operating system. `native-gui` gives you a shared widget model while leaving rendering and interaction to the native backend.\n\n\
It provides one shared desktop widget API backed by each platform's native controls:\n\n\
- **Windows** — real Win32 controls via `windows-rs`\n\
- **Linux** — real GTK4 controls via `gtk4-rs`\n\
- **macOS** — real Cocoa controls via the AppKit bridge";
    let area = child(ui, root, WidgetKind::TextArea, Some(readme))?;
    ui.set_size(area, 584, 360)?;
    ui.set_flex_grow(area, 1.0)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("README.md — 16 lines, 885 bytes"),
    )?;
    ui.set_size(status, 600, 24)?;
    Ok(window)
}

/// `gui_todo_board` — the seeded kanban board.
fn scene_todo_board<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_todo_board").unwrap(), Some((980, 640)))?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 12)?;
    let header = row(ui, root)?;
    ui.set_min_size(header, 0, 36)?;
    ui.set_container_gap(header, 12)?;
    let title = child(ui, header, WidgetKind::Label, Some("Task Board"))?;
    ui.set_flex_grow(title, 1.0)?;
    ui.set_theme_override(title, ThemeOverride::FontSize(20.0))?;
    let progress = child(ui, header, WidgetKind::ProgressBar, None)?;
    ui.set_flex_grow(progress, 2.0)?;
    ui.set_value(progress, 25)?;
    child(ui, header, WidgetKind::Label, Some("25%"))?;
    let add_row = row(ui, root)?;
    ui.set_min_size(add_row, 0, 36)?;
    ui.set_container_gap(add_row, 12)?;
    let input = child(ui, add_row, WidgetKind::TextInput, Some(""))?;
    ui.set_flex_grow(input, 1.0)?;
    let add = child(ui, add_row, WidgetKind::Button, Some("Add Task"))?;
    ui.set_size(add, 110, 32)?;
    let clear_done = child(ui, add_row, WidgetKind::Button, Some("Clear Done"))?;
    ui.set_size(clear_done, 120, 32)?;
    let board = row(ui, root)?;
    ui.set_flex_grow(board, 1.0)?;
    ui.set_container_gap(board, 12)?;
    for (heading, tasks, tint) in [
        (
            "To Do",
            vec!["Draft the example plan", "Write the shared app core"],
            Color::rgb(40, 60, 90),
        ),
        (
            "In Progress",
            vec!["Ship the backend parity patch"],
            Color::rgb(90, 70, 30),
        ),
        (
            "Done",
            vec!["Add the mock counterpart"],
            Color::rgb(30, 80, 50),
        ),
    ] {
        let column = column(ui, board)?;
        ui.set_flex_grow(column, 1.0)?;
        ui.set_container_padding(column, 12)?;
        ui.set_container_gap(column, 8)?;
        ui.set_background_color(column, tint)?;
        let label = child(ui, column, WidgetKind::Label, Some(heading))?;
        ui.set_theme_override(label, ThemeOverride::FontSize(16.0))?;
        let actions = row(ui, column)?;
        ui.set_min_size(actions, 0, 32)?;
        ui.set_container_gap(actions, 8)?;
        for action in ["←", "→", "✕"] {
            let button = child(ui, actions, WidgetKind::Button, Some(action))?;
            ui.set_size(button, 44, 30)?;
        }
        let tasks = list(ui, column, &tasks)?;
        ui.set_flex_grow(tasks, 1.0)?;
        let note = child(ui, column, WidgetKind::Label, Some(""))?;
        ui.set_min_size(note, 0, 20)?;
    }
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("4 tasks · 1 in progress · 1 done"),
    )?;
    Ok(window)
}

/// `gui_wizard` — the seeded Details page and navigation footer.
fn scene_wizard<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_wizard").unwrap(), Some((720, 520)))?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    ui.set_container_padding(root, 24)?;
    ui.set_container_gap(root, 12)?;
    let title = child(ui, root, WidgetKind::Label, Some("Your details"))?;
    ui.set_min_size(title, 0, 34)?;
    ui.set_theme_override(title, ThemeOverride::FontSize(20.0))?;
    let details = column(ui, root)?;
    ui.set_container_padding(details, 12)?;
    ui.set_container_gap(details, 12)?;
    ui.set_min_size(details, 0, 300)?;
    ui.set_flex_grow(details, 1.0)?;
    child(ui, details, WidgetKind::Label, Some("Name"))?;
    let name = child(ui, details, WidgetKind::TextInput, Some("Jane Doe"))?;
    ui.set_min_size(name, 320, 28)?;
    child(ui, details, WidgetKind::Label, Some("Email"))?;
    let email = child(
        ui,
        details,
        WidgetKind::TextInput,
        Some("jane.doe@example.com"),
    )?;
    ui.set_min_size(email, 320, 28)?;
    let nav = row(ui, root)?;
    ui.set_container_gap(nav, 12)?;
    let back = child(ui, nav, WidgetKind::Button, Some("Back"))?;
    ui.set_size(back, 100, 32)?;
    ui.set_enabled(back, false)?;
    let next = child(ui, nav, WidgetKind::Button, Some("Next"))?;
    ui.set_size(next, 100, 32)?;
    let cancel = child(ui, nav, WidgetKind::Button, Some("Cancel"))?;
    ui.set_size(cancel, 100, 32)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Enter your name and email, then choose Next."),
    )?;
    Ok(window)
}

/// `gui_wysiwyg_editor` — palette, widget tree, design canvas, and inspector.
fn scene_wysiwyg_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_wysiwyg_editor").unwrap(),
        Some((960, 600)),
    )?;
    let toolbar = row(ui, root)?;
    ui.set_min_size(toolbar, 0, 34)?;
    for label in ["New Tab", "Open", "Close Tab", "Undo", "Redo"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 92, 30)?;
    }
    let tabs = child(ui, root, WidgetKind::Tabs, None)?;
    ui.set_min_size(tabs, 0, 120)?;
    let design_page = column(ui, tabs)?;
    let split = row(ui, design_page)?;
    ui.set_flex_grow(split, 1.0)?;
    ui.set_container_gap(split, 8)?;
    let left = column(ui, split)?;
    ui.set_size(left, 200, 440)?;
    ui.set_container_gap(left, 6)?;
    let palette = list(
        ui,
        left,
        &[
            "Label",
            "Button",
            "TextInput",
            "TextArea",
            "Checkbox",
            "ComboBox",
            "Slider",
            "ProgressBar",
            "Container",
            "Tabs",
            "SplitPane",
            "TreeView",
        ],
    )?;
    ui.set_min_size(palette, 200, 180)?;
    ui.set_flex_grow(palette, 1.0)?;
    child(ui, left, WidgetKind::Label, Some("Widget tree"))?;
    let tree = list(
        ui,
        left,
        &[
            "Window \"Hello\"",
            "  Container",
            "    Label \"Welcome\"",
            "    Button \"Continue\"",
            "    TextInput",
        ],
    )?;
    ui.set_min_size(tree, 200, 140)?;
    ui.set_flex_grow(tree, 1.0)?;
    child(ui, left, WidgetKind::Label, Some("Recent designs"))?;
    list(ui, left, &["(no recent designs)"])?;

    let center = column(ui, split)?;
    ui.set_flex_grow(center, 1.0)?;
    ui.set_container_gap(center, 6)?;
    let viewport = child(ui, center, WidgetKind::Container, None)?;
    ui.set_container_scroll(viewport, true, true)?;
    ui.set_min_size(viewport, 500, 360)?;
    ui.set_flex_grow(viewport, 1.0)?;
    ui.set_background_color(viewport, Color::rgb(245, 248, 252))?;
    let canvas = ui.create_with(WidgetKind::Canvas, |spec| {
        spec.size = Some((480, 340));
    })?;
    attach(ui, viewport, canvas)?;
    ui.set_min_size(canvas, 480, 340)?;
    ui.set_flex_grow(canvas, 1.0)?;
    let mut scene = CanvasScene::new(480.0, 340.0);
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 24,
            y: 24,
            width: 432,
            height: 292,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: Some(Color::rgb(91, 112, 140)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 48,
            y: 56,
            width: 384,
            height: 48,
        },
        fill: Some(Color::rgb(230, 236, 245)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (72, 86),
        text: "Welcome".to_owned(),
        color: Color::rgb(20, 40, 90),
        size: 22,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 72,
            y: 136,
            width: 160,
            height: 40,
        },
        fill: Some(Color::rgb(43, 108, 176)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (104, 162),
        text: "Continue".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 16,
    });
    ui.set_canvas_scene(canvas, &scene)?;
    child(
        ui,
        center,
        WidgetKind::Label,
        Some("Select a node in the widget tree"),
    )?;
    let inspector_input = child(ui, center, WidgetKind::TextInput, Some(""))?;
    ui.set_min_size(inspector_input, 300, 28)?;
    let inspector_actions = row(ui, center)?;
    ui.set_container_gap(inspector_actions, 8)?;
    child(
        ui,
        inspector_actions,
        WidgetKind::Button,
        Some("Apply Text"),
    )?;
    child(
        ui,
        inspector_actions,
        WidgetKind::Button,
        Some("Toggle Checked"),
    )?;
    ui.set_tab_items(tabs, &["design.native-gui-design.json".to_owned()])?;
    let status = child(ui, root, WidgetKind::Label, Some("Ready"))?;
    ui.set_min_size(status, 0, 22)?;
    Ok(window)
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
    let info = CaptureInfo::new(&request.example);

    reset_capture_state(&info);
    apply_mode(request.mode);

    let mut ui = Ui::new(crate::WebBackend::new());
    // The Web lane has no GPU surface. Opt into the shared diagnostic
    // placeholder policy so VulkanCanvas/MetalCanvas scenes mount the labeled
    // `Web lane` placeholder instead of failing with `UnsupportedCapability`
    // (B-1192 degradation policy, wired for the showcase by B-1213).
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
fn run_scene(mut ui: Ui<crate::WebBackend>, info: CaptureInfo) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let callback: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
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
            CaptureMode::Chrome => {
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
        &JsValue::from_f64(info.device_pixel_ratio as f64),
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
    use native_gui_mock::MockBackend;

    #[test]
    fn query_contract_parses_example_and_bare_mode() {
        let bare = CaptureRequest::parse("?mode=bare&example=gui_widget_button");
        assert_eq!(bare.example, "gui_widget_button");
        assert_eq!(bare.mode, CaptureMode::Bare);

        let default = CaptureRequest::resolve("", "gui_multi_widget");
        assert_eq!(default.example, "gui_multi_widget");
        assert_eq!(default.mode, CaptureMode::Chrome);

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
        assert_eq!(ui.widget(scene.window).and_then(|spec| spec.size), None);

        let (ui, _) = build("gui_widget_slider");
        let slider = find_kind(&ui, WidgetKind::Slider).expect("slider");
        assert_eq!(ui.widget(slider).and_then(|spec| spec.value), Some(35));
        assert_eq!(
            ui.widget(slider).map(|spec| spec.kind),
            Some(WidgetKind::Slider)
        );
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
        assert_eq!(
            kinds,
            vec![
                WidgetKind::Label,
                WidgetKind::Button,
                WidgetKind::TextArea,
                WidgetKind::Checkbox,
                WidgetKind::ComboBox,
                WidgetKind::ProgressBar,
            ]
        );
    }

    #[test]
    fn data_grid_scene_mounts_rows_and_toolbar() {
        let (ui, _) = build("gui_widget_data_grid");
        let grid = find_kind(&ui, WidgetKind::DataGrid).expect("grid");
        assert_eq!(
            ui.widget(grid).map(|spec| spec.data_grid_rows.len()),
            Some(4)
        );
        assert!(find_kind(&ui, WidgetKind::Toolbar).is_some());
        assert!(find_kind(&ui, WidgetKind::TextInput).is_some());
    }

    #[test]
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
    fn tree_view_scene_populates_hierarchical_items() {
        // An empty `tree_items` renders an empty `<ul>`; the capture was blank
        // before the scene described the real Root/Child hierarchy (B-1213).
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
        assert!(
            source.starts_with("data:image/svg+xml"),
            "the Web shell cannot serve examples/assets/image.png: {source}"
        );
    }

    #[test]
    fn calendar_and_theme_scenes_exercise_the_dom_setters() {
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

        let (ui, _) = build("gui_calendar_planner");
        let picker = find_kind(&ui, WidgetKind::DatePicker).expect("date picker");
        assert_eq!(
            ui.widget(picker)
                .and_then(|spec| spec.date_value.as_deref()),
            Some("2026-09-15")
        );

        let (ui, _) = build("gui_gpu_paint");
        assert!(find_kind(&ui, WidgetKind::VulkanCanvas).is_some());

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
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0][0], "id");
        assert_eq!(rows[3][1], "田中太郎 (Tanaka)");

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

        let (ui, _) = build("gui_calculator");
        assert!(find_kind(&ui, WidgetKind::Button).is_some());
        assert_eq!(ui.theme_mode(), ThemeMode::Dark);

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
