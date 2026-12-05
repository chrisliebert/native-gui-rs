//! Backend-generic example scene builders shared by every rendering lane.
//!
//! The desktop `gui_*` examples, the Web screenshot showcase, and the TUI
//! capture runner need to mount the same widget tree for a gallery id. This
//! crate is that single source of truth: it depends only on
//! [`native_gui_core`] — never on the `native-gui` facade — so the Web backend
//! can consume it without the package cycle that previously forced a
//! duplicated registry into `crates/native-gui-web/src/showcase.rs`.
//!
//! [`build_scene`] is generic over [`Backend`] and returns a
//! [`ShowcaseScene`] describing the root window and the exact window title.
//! Callers mount the returned window: the Web shell calls [`Ui::show`] and
//! attaches the DOM element, while the TUI runner renders the resulting cell
//! grid into a PNG.
//!
//! # Extracted batches
//!
//! The pilot covered three applications (`gui_batch_renamer`,
//! `gui_calculator`, `gui_controls_lab`) and three demos
//! (`gui_process_monitor`, `gui_socket_chat`, `gui_spin_control`). Later
//! batches moved the remaining 15 application builders, the remaining
//! 17 demo builders, and the widget builders. Every
//! gallery id now lives here; the Web showcase is a thin delegate and the TUI
//! runner mounts the same builders in-process. [`SUPPORTED_EXAMPLES`] lists
//! the feature-independent ids; `gui_widget_image` is media-gated and reported
//! by [`is_supported`] when `widgets-media` is active.

#[cfg(any(feature = "property-grid", feature = "styled-text"))]
mod advanced;
mod rich_canvas;

use native_gui_core::artprov::{render_stock_icon, IconSize};
#[cfg(feature = "widgets-media")]
use native_gui_core::ImageFit;
#[cfg(feature = "widgets-data")]
use native_gui_core::TreeItem;
use native_gui_core::{
    Backend, Color, ContainerDirection, GuiError, GuiResult, IconRole, TextRun, TextStyle, Theme,
    ThemeMode, ThemeOverride, ToolDisplay, ToolId, ToolSpec, ToolbarItem, ToolbarOrientation, Ui,
    WidgetId, WidgetKind,
};
#[cfg(feature = "widgets-pickers")]
use native_gui_core::{
    CalendarDate, CalendarFirstDayOfWeek, ColorDialogData, FileChooserMode, FontDescriptor,
    FontDialogData, Rgba,
};
#[cfg(feature = "widgets-canvas")]
use native_gui_core::{CanvasPrimitive, CanvasRect, CanvasScene};

/// Window title for `gui_batch_renamer`.
const TITLE_BATCH_RENAMER: &str = "Batch Renamer - Preview Only";
/// Window title for `gui_calculator`.
const TITLE_CALCULATOR: &str = "Calculator";
/// Window title for `gui_controls_lab`.
const TITLE_CONTROLS_LAB: &str = "Controls Lab";
/// Window title for `gui_process_monitor`.
const TITLE_PROCESS_MONITOR: &str = "Process monitor";
/// Window title for `gui_socket_chat`.
const TITLE_SOCKET_CHAT: &str = "Socket chat";
/// Window title for `gui_spin_control`.
const TITLE_SPIN_CONTROL: &str = "Spin control example";

/// Application-category gallery ids extracted so far.
pub const APPLICATION_EXAMPLES: &[&str] = &[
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
];

/// Demo-category gallery ids extracted so far.
pub const DEMO_EXAMPLES: &[&str] = &[
    "gui_process_monitor",
    "gui_socket_chat",
    "gui_spin_control",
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
    "gui_multi_select_dropdown",
    "gui_multi_state_tabs",
    "gui_multi_widget",
    "gui_spreadsheet",
    "gui_taborder",
    "gui_tray_icon",
];

/// Widget-category gallery ids (batches A and B).
pub const WIDGET_EXAMPLES: &[&str] = &[
    "gui_dialog_confirm",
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
    "gui_widget_image",
    "gui_widget_label",
    "gui_widget_link_label",
    "gui_widget_list_view",
    "gui_widget_metal_canvas",
    "gui_widget_multi_select",
    "gui_widget_progress_bar",
    "gui_widget_property_grid",
    "gui_widget_radio_button",
    "gui_widget_rich_text",
    "gui_widget_separator",
    "gui_widget_slider",
    "gui_widget_spin_box",
    "gui_widget_split_pane",
    "gui_widget_styled_text",
    "gui_widget_tabs",
    "gui_widget_text_area",
    "gui_widget_text_input",
    "gui_widget_theme",
    "gui_widget_toolbar",
    "gui_widget_tree_view",
    "gui_widget_vulkan_canvas",
    "gui_widget_webview",
    "gui_widget_window",
];

/// Entries in `docs/screenshots/manifest.json`, the catalog the desktop
/// Example Browser reads (it lists every entry except itself). Held to the
/// manifest by `apps/native-gui-examples/tests/showcase_sqlite_scene_parity.rs`.
pub const CATALOG_EXAMPLES: usize = 81;

/// Every gallery id [`build_scene`] can mount.
///
/// Keep this additive: follow-up batches append ids here as their builders
/// move out of the Web registry.
pub const SUPPORTED_EXAMPLES: &[&str] = &[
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
    "gui_process_monitor",
    "gui_socket_chat",
    "gui_spin_control",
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
    "gui_multi_select_dropdown",
    "gui_multi_state_tabs",
    "gui_multi_widget",
    "gui_spreadsheet",
    "gui_taborder",
    "gui_tray_icon",
    "gui_dialog_confirm",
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

/// Returns true when [`build_scene`] can build `example`.
///
/// `gui_widget_image` is media-gated: it is buildable only when this crate's
/// `widgets-media` feature is active, so it is reported here rather than in
/// [`SUPPORTED_EXAMPLES`] (which stays feature-independent).
pub fn is_supported(example: &str) -> bool {
    SUPPORTED_EXAMPLES.contains(&example)
        || example == "gui_sqlite_explorer/er-diagram"
        || (cfg!(feature = "widgets-media") && example == "gui_widget_image")
        || (cfg!(feature = "property-grid") && example == "gui_widget_property_grid")
        || (cfg!(feature = "styled-text") && example == "gui_widget_styled_text")
}

/// Returns the gallery category (`application`, `demo`, or `widget`).
pub fn category_for(example: &str) -> Option<&'static str> {
    if APPLICATION_EXAMPLES.contains(&example) || example == "gui_sqlite_explorer/er-diagram" {
        Some("application")
    } else if DEMO_EXAMPLES.contains(&example) {
        Some("demo")
    } else if WIDGET_EXAMPLES.contains(&example) {
        Some("widget")
    } else {
        None
    }
}

/// A mounted scene description shared by every lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowcaseScene {
    /// Root window widget created by the scene.
    pub window: WidgetId,
    /// Window title; identical to the desktop example's title.
    pub title: &'static str,
    /// Widgets created by the scene, including the window and root container.
    pub widget_count: usize,
}

/// Builds the shared scene for `example` into `ui`.
///
/// The returned window is not shown. Callers call [`Ui::show`] and then mount
/// or rasterize it with their own backend. Unknown ids return a typed error so
/// a lane can report an honest fallback instead of rendering a stand-in.
pub fn build_scene<B: Backend>(ui: &mut Ui<B>, example: &str) -> GuiResult<ShowcaseScene> {
    let title = title_for(example).ok_or_else(|| {
        GuiError::Backend(format!(
            "no shared showcase builder for example `{example}`"
        ))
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
        "gui_sqlite_explorer/er-diagram" => scene_sqlite_explorer_er(ui)?,
        "gui_text_editor" => scene_text_editor(ui)?,
        "gui_todo_board" => scene_todo_board(ui)?,
        "gui_wizard" => scene_wizard(ui)?,
        "gui_wysiwyg_editor" => scene_wysiwyg_editor(ui)?,
        "gui_process_monitor" => scene_process_monitor(ui)?,
        "gui_socket_chat" => scene_socket_chat(ui)?,
        "gui_spin_control" => scene_spin_control(ui)?,
        "gui_access" => scene_access(ui)?,
        "gui_artprov" => scene_artprov(ui)?,
        "gui_background_tasks" => scene_background_tasks(ui)?,
        "gui_calendar_planner" => scene_calendar_planner(ui)?,
        "gui_declarative_demo" => scene_declarative_demo(ui)?,
        "gui_download_manager" => scene_download_manager(ui)?,
        "gui_event_dispatch" => scene_event_dispatch(ui)?,
        "gui_folder_watcher" => scene_folder_watcher(ui)?,
        "gui_form_validation" => scene_form_validation(ui)?,
        "gui_gpu_paint" => scene_gpu_paint(ui)?,
        "gui_keyboard" => scene_keyboard(ui)?,
        "gui_menu_example" => scene_menu_example(ui)?,
        "gui_multi_select_dropdown" => scene_multi_select_dropdown(ui)?,
        "gui_multi_state_tabs" => scene_multi_state_tabs(ui)?,
        "gui_multi_widget" => scene_multi_widget(ui)?,
        "gui_spreadsheet" => scene_spreadsheet(ui)?,
        "gui_taborder" => scene_taborder(ui)?,
        "gui_tray_icon" => scene_tray_icon(ui)?,
        "gui_dialog_confirm" => scene_dialog_confirm(ui)?,
        "gui_widget_alert_dialog" => scene_alert_dialog(ui)?,
        "gui_widget_background_colors" => scene_background_colors(ui)?,
        "gui_widget_button" => scene_button(ui)?,
        "gui_widget_calendar" => scene_calendar(ui)?,
        "gui_widget_canvas" => rich_canvas::scene_canvas(ui)?,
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
        #[cfg(not(feature = "widgets-media"))]
        "gui_widget_image" => {
            return Err(GuiError::Backend(
                "gui_widget_image requires the widgets-media feature".to_owned(),
            ))
        }
        "gui_widget_label" => scene_label(ui)?,
        "gui_widget_link_label" => scene_link_label(ui)?,
        "gui_widget_list_view" => scene_list_view(ui)?,
        "gui_widget_metal_canvas" => scene_metal_canvas(ui)?,
        "gui_widget_multi_select" => scene_multi_select(ui)?,
        "gui_widget_progress_bar" => scene_progress_bar(ui)?,
        #[cfg(feature = "property-grid")]
        "gui_widget_property_grid" => advanced::scene_property_grid(ui)?,
        #[cfg(not(feature = "property-grid"))]
        "gui_widget_property_grid" => {
            return Err(GuiError::Backend(
                "gui_widget_property_grid requires the property-grid feature".to_owned(),
            ))
        }
        #[cfg(feature = "styled-text")]
        "gui_widget_styled_text" => advanced::scene_styled_text(ui)?,
        #[cfg(not(feature = "styled-text"))]
        "gui_widget_styled_text" => {
            return Err(GuiError::Backend(
                "gui_widget_styled_text requires the styled-text feature".to_owned(),
            ))
        }
        "gui_widget_webview" => {
            return Err(GuiError::UnsupportedCapability(
                "gui_widget_webview needs a system browser engine, which the Web and TUI lanes do not host"
                    .to_owned(),
            ))
        }
        "gui_widget_radio_button" => scene_radio_button(ui)?,
        "gui_widget_rich_text" => rich_canvas::scene_rich_text(ui)?,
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

/// Desktop-example window titles for the ids this crate builds.
pub fn title_for(example: &str) -> Option<&'static str> {
    Some(match example {
        "gui_batch_renamer" => TITLE_BATCH_RENAMER,
        "gui_calculator" => TITLE_CALCULATOR,
        "gui_controls_lab" => TITLE_CONTROLS_LAB,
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
        "gui_sqlite_explorer/er-diagram" => "SQLite Explorer (Read-Only)",
        "gui_text_editor" => "Text Editor",
        "gui_todo_board" => "Task Board — Native GUI",
        "gui_wizard" => "Setup Wizard",
        "gui_wysiwyg_editor" => "WYSIWYG Designer",
        "gui_process_monitor" => TITLE_PROCESS_MONITOR,
        "gui_socket_chat" => TITLE_SOCKET_CHAT,
        "gui_spin_control" => TITLE_SPIN_CONTROL,
        "gui_access" => "Accessibility inspector — accessible names, roles, state",
        "gui_artprov" => "Stock art & icon provider — role / DPI / theme resolution",
        "gui_background_tasks" => "Background tasks",
        "gui_calendar_planner" => "Calendar Planner",
        "gui_declarative_demo" => "Declarative Native UI",
        "gui_download_manager" => "Download manager",
        "gui_event_dispatch" => "Event dispatch example",
        "gui_folder_watcher" => "Folder Watcher",
        "gui_form_validation" => "Form Validation Errors",
        "gui_gpu_paint" => "GPU Canvas Demo",
        "gui_keyboard" => "Keyboard & IME — key/char ordering",
        "gui_menu_example" => "Native menu example",
        "gui_multi_select_dropdown" => "Composite MultiSelectDropdown",
        "gui_multi_state_tabs" => "System Configuration - Advanced Settings",
        "gui_multi_widget" => "Multi-widget example",
        "gui_spreadsheet" => "Spreadsheet",
        "gui_taborder" => "Tab order — focus traversal",
        "gui_tray_icon" => "Native GUI System Tray & Daemon Service",
        "gui_dialog_confirm" => "Confirm Dialog Example",
        "gui_widget_alert_dialog" => "AlertDialog widget example",
        "gui_widget_background_colors" => "Widget background colors",
        "gui_widget_button" => "Button widget example",
        "gui_widget_calendar" => "Calendar widget example",
        "gui_widget_canvas" => "Canvas widget example",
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
        "gui_widget_image" => "Image widget example",
        "gui_widget_label" => "Label widget example",
        "gui_widget_link_label" => "LinkLabel widget example",
        "gui_widget_list_view" => "ListView widget example",
        "gui_widget_metal_canvas" => "Metal canvas example",
        "gui_widget_multi_select" => "MultiSelect widget example",
        "gui_widget_progress_bar" => "ProgressBar widget example",
        "gui_widget_property_grid" => "PropertyGrid widget example",
        "gui_widget_styled_text" => "StyledText widget example",
        "gui_widget_webview" => "WebView widget example",
        "gui_widget_radio_button" => "RadioButton widget example",
        "gui_widget_rich_text" => "RichText widget example",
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

// ---------------------------------------------------------------------------
// Shared scene helpers
//
// These are public so the Web failure scene and future lanes can compose the
// same primitives. Every gallery builder now lives in this crate, so the Web
// registry is a thin delegate and these helpers stay the one implementation.
// ---------------------------------------------------------------------------

/// Creates a top-level window widget with `title`.
pub fn window<B: Backend>(ui: &mut Ui<B>, title: &str) -> GuiResult<WidgetId> {
    ui.create(WidgetKind::Window, Some(title))
}

/// Creates an unattached container with `direction`.
pub fn container<B: Backend>(ui: &mut Ui<B>, direction: ContainerDirection) -> GuiResult<WidgetId> {
    let id = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(id, direction)?;
    Ok(id)
}

/// Attaches `child` to `parent`.
pub fn attach<B: Backend>(ui: &mut Ui<B>, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
    ui.attach(parent, child)
}

/// Human-readable lane name for captions that used to say "Web lane" on every backend.
fn lane_name<B: Backend>(ui: &Ui<B>) -> &'static str {
    match ui.backend().backend_name() {
        "tui" => "TUI",
        "web" => "Web",
        "win32" => "Win32",
        "gtk" => "GTK",
        "cocoa" => "Cocoa",
        other => other,
    }
}

/// Creates a window with one vertical root container.
pub fn frame<B: Backend>(
    ui: &mut Ui<B>,
    title: &str,
    size: Option<(i32, i32)>,
) -> GuiResult<(WidgetId, WidgetId)> {
    let window_id = window(ui, title)?;
    if let Some((width, height)) = size {
        ui.set_size(window_id, width, height)?;
    }
    let root = container(ui, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 16)?;
    ui.set_flex_grow(root, 1.0)?;
    attach(ui, window_id, root)?;
    Ok((window_id, root))
}

/// One top-level menu of a scene's menu bar: its title and its items as
/// `(label, shortcut)`.
pub type MenuSpec<'a> = (&'a str, &'a [(&'a str, Option<&'a str>)]);

/// Attaches a menu bar with the desktop example's top-level menus to
/// `window`.
///
/// The shared scenes are still captures, so most pass only the desktop
/// example's top-level titles (including any `&` mnemonic) with no items:
/// neither shared lane opens a menu in a frame, and the TUI lane prints the
/// bar's titles. Before this helper the shared scenes attached no menu at
/// all, so every TUI capture of an app with a desktop menu bar lost it (r6b
/// review).
pub fn menu_bar<B: Backend>(
    ui: &mut Ui<B>,
    window: WidgetId,
    menus: &[MenuSpec<'_>],
) -> GuiResult<()> {
    let bar = ui.create_menu()?;
    for (title, items) in menus {
        let menu = ui.add_submenu(bar, title)?;
        for (label, shortcut) in *items {
            ui.add_menu_item_with_shortcut(menu, label, *shortcut)?;
        }
    }
    ui.attach_menu_to_window(window, bar)
}

/// Creates `kind` under `parent` with optional text.
pub fn child<B: Backend>(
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
pub fn row<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId> {
    let id = container(ui, ContainerDirection::Horizontal)?;
    attach(ui, parent, id)?;
    Ok(id)
}

/// Creates a vertical container under `parent`.
pub fn column<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId> {
    let id = container(ui, ContainerDirection::Vertical)?;
    attach(ui, parent, id)?;
    Ok(id)
}

/// Creates a data list pre-populated with borrowed rows.
pub fn list<B: Backend>(ui: &mut Ui<B>, parent: WidgetId, rows: &[&str]) -> GuiResult<WidgetId> {
    #[cfg(feature = "widgets-data")]
    {
        let items = ui.create(WidgetKind::DataList, None)?;
        attach(ui, parent, items)?;
        let owned: Vec<String> = rows.iter().map(|row| (*row).to_owned()).collect();
        ui.set_data_list_items(items, &owned)?;
        Ok(items)
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let summary = rows.join(", ");
        let label = child(ui, parent, WidgetKind::Label, Some(&summary))?;
        Ok(label)
    }
}

/// Creates a horizontal row holding one checkbox that carries its own text.
///
/// Every lane draws a `Checkbox`'s text next to its box (the Web backend
/// renders `<label><input><span>text</span></label>`, the TUI lane paints
/// `[x] text`), so the row must not add a second `Label` with the same text.
/// Previously, this helper pinned the checkbox to 22x22 and appended a
/// sibling label, which wrapped the checkbox's own text inside the 22 px box
/// and drew it a second time over the sibling on the Web lane.
pub fn checkbox_row<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    text: &str,
    checked: bool,
) -> GuiResult<(WidgetId, WidgetId)> {
    let row_id = row(ui, parent)?;
    ui.set_container_gap(row_id, 6)?;
    // A crowded column shrinks rows before leaves; without a floor the row
    // collapsed to a few pixels and its checkbox overprinted the next widget.
    ui.set_min_size(row_id, 0, 22)?;
    #[cfg(feature = "widgets-choice")]
    let check = {
        let check = child(ui, row_id, WidgetKind::Checkbox, Some(text))?;
        ui.set_min_size(check, 0, 22)?;
        ui.set_checked(check, checked)?;
        check
    };
    #[cfg(not(feature = "widgets-choice"))]
    let check = {
        let mark = if checked { "[x]" } else { "[ ]" };
        let check = child(
            ui,
            row_id,
            WidgetKind::Label,
            Some(&format!("{mark} {text}")),
        )?;
        ui.set_min_size(check, 0, 22)?;
        check
    };
    Ok((row_id, check))
}

/// Creates an unattached TextInput or degrades to a Label when `widgets-text` is disabled.
pub fn create_text_input<B: Backend>(ui: &mut Ui<B>, text: Option<&str>) -> GuiResult<WidgetId> {
    #[cfg(feature = "widgets-text")]
    {
        ui.create(WidgetKind::TextInput, text)
    }
    #[cfg(not(feature = "widgets-text"))]
    {
        ui.create(WidgetKind::Label, text)
    }
}

/// Creates an unattached TextArea or degrades to a Label when `widgets-text` is disabled.
pub fn create_text_area<B: Backend>(ui: &mut Ui<B>, text: Option<&str>) -> GuiResult<WidgetId> {
    #[cfg(feature = "widgets-text")]
    {
        ui.create(WidgetKind::TextArea, text)
    }
    #[cfg(not(feature = "widgets-text"))]
    {
        ui.create(WidgetKind::Label, text)
    }
}

/// Creates a text input under `parent`, or degrades to a label when `widgets-text` is disabled.
pub fn text_input<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    text: Option<&str>,
) -> GuiResult<WidgetId> {
    let id = create_text_input(ui, text)?;
    attach(ui, parent, id)?;
    Ok(id)
}

/// Creates a multi-line text area under `parent`, or degrades to a label when `widgets-text` is disabled.
pub fn text_area<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    text: Option<&str>,
) -> GuiResult<WidgetId> {
    let id = create_text_area(ui, text)?;
    attach(ui, parent, id)?;
    Ok(id)
}

// ---------------------------------------------------------------------------
// Application builders
// ---------------------------------------------------------------------------

/// `gui_batch_renamer` — the sample preview for six camera files.
fn scene_batch_renamer<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, TITLE_BATCH_RENAMER, Some((800, 780)))?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    ui.set_container_scroll(root, true, true)?;
    #[cfg(feature = "widgets-pickers")]
    let folder = child(
        ui,
        root,
        WidgetKind::FileChooserDialog,
        Some("Choose one directory"),
    )?;
    #[cfg(feature = "widgets-pickers")]
    ui.set_file_chooser_mode(folder, FileChooserMode::PickFolder)?;
    #[cfg(not(feature = "widgets-pickers"))]
    let _folder = child(ui, root, WidgetKind::Button, Some("Choose one directory"))?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Selected basenames: one per line, numbering uses this order"),
    )?;
    let selection = text_area(
        ui,
        root,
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
        ui.set_size(name, 220, 24)?;
        let input = text_input(ui, field_row, Some(value))?;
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
    // Mirrors `gui_calculator.rs`: the 420x520 window, Undo/Clear on
    // the first key row, the memory row and the history tape. The old scene
    // was 318x322 with no memory row or tape. Keys use one fixed pitch (56 px
    // keys, 10 px gaps; the wide `＝` spans two keys) so the columns line up
    // in every lane; 56 px is a whole number of 8 px TUI cells, so the
    // 80x24 capture keeps the same grid instead of rounding each key
    // differently.
    const KEY: i32 = 56;
    const GAP: i32 = 10;
    let (window, root) = frame(ui, TITLE_CALCULATOR, Some((420, 520)))?;
    menu_bar(ui, window, &[("View", &[]), ("Edit", &[]), ("Help", &[])])?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    let display = child(ui, root, WidgetKind::Label, Some("0"))?;
    ui.set_min_size(display, 0, 48)?;
    ui.set_background_color(display, Theme::dark().colors.surface)?;
    ui.set_theme_override(display, ThemeOverride::FontSize(28.0))?;
    let status = child(ui, root, WidgetKind::Label, Some(""))?;
    ui.set_min_size(status, 0, 20)?;
    ui.set_background_color(status, Theme::dark().colors.surface)?;
    let keypad = column(ui, root)?;
    ui.set_flex_grow(keypad, 1.0)?;
    ui.set_container_gap(keypad, 6)?;
    let wide = 2 * KEY + GAP - 2;
    let memory = (6 * KEY + 5 * GAP - 3 * GAP) / 4 - 1;
    let rows: [&[(&str, i32)]; 5] = [
        &[
            ("7", KEY),
            ("8", KEY),
            ("9", KEY),
            ("÷", KEY),
            ("Undo", KEY),
            ("Clear", KEY),
        ],
        &[
            ("4", KEY),
            ("5", KEY),
            ("6", KEY),
            ("×", KEY),
            ("(", KEY),
            (")", KEY),
        ],
        &[
            ("1", KEY),
            ("2", KEY),
            ("3", KEY),
            ("−", KEY),
            ("x²", KEY),
            ("√", KEY),
        ],
        &[("0", KEY), (".", KEY), ("%", KEY), ("+", KEY), ("＝", wide)],
        &[
            ("M+", memory),
            ("M−", memory),
            ("MR", memory),
            ("MC", memory),
        ],
    ];
    for keys in rows {
        let key_row = row(ui, keypad)?;
        ui.set_container_gap(key_row, GAP)?;
        for &(label, width) in keys {
            let button = child(ui, key_row, WidgetKind::Button, Some(label))?;
            ui.set_size(button, width, 32)?;
            if label == "＝" {
                ui.set_background_color(button, Color::rgb(0x1F, 0x6F, 0xEB))?;
            }
        }
    }
    let tape = text_area(ui, keypad, Some(""))?;
    ui.set_min_size(tape, 0, 48)?;
    ui.set_flex_grow(tape, 1.0)?;
    Ok(window)
}

/// `gui_controls_lab` — catalog, live preview, and inspector.
fn scene_controls_lab<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, TITLE_CONTROLS_LAB, Some((960, 680)))?;
    menu_bar(
        ui,
        window,
        &[("File", &[]), ("Edit", &[]), ("View", &[]), ("Help", &[])],
    )?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    let search = text_input(ui, root, Some(""))?;
    #[cfg(feature = "widgets-text")]
    ui.set_placeholder_text(search, "Filter widgets...")?;
    ui.set_tooltip(
        search,
        "Type to filter the catalog (name, category, or description)",
    )?;
    ui.set_min_size(search, 0, 28)?;
    let body = row(ui, root)?;
    ui.set_flex_grow(body, 1.0)?;
    ui.set_container_gap(body, 12)?;
    let categories = list(
        ui,
        body,
        &[
            "All", "Text", "Input", "Choice", "Data", "Layout", "Feedback", "Drawing",
        ],
    )?;
    ui.set_size(categories, 210, 210)?;
    ui.set_min_size(categories, 180, 180)?;
    let entries = list(
        ui,
        body,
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
    ui.set_size(entries, 400, 210)?;
    ui.set_flex_grow(entries, 1.0)?;
    #[cfg(feature = "widgets-data")]
    {
        ui.set_selected_index(entries, 15)?;
        // set_selected_index would otherwise scroll Button into view and
        // hide Window at the top of the catalog.
        let _ = ui.scroll_to_row(entries, 0);
        let _ = ui.scroll_to_row(categories, 0);
    }

    let inspector = column(ui, body)?;
    ui.set_min_size(inspector, 200, 180)?;
    ui.set_flex_grow(inspector, 0.0)?;
    ui.set_container_gap(inspector, 8)?;
    child(ui, inspector, WidgetKind::Label, Some("Preview text:"))?;
    let text_field = text_input(ui, inspector, Some("Preview text"))?;
    ui.set_min_size(text_field, 200, 28)?;
    #[cfg(feature = "widgets-range")]
    {
        let slider = child(ui, inspector, WidgetKind::Slider, None)?;
        ui.set_min_size(slider, 200, 24)?;
        ui.set_range(slider, 0, 100)?;
        ui.set_value(slider, 35)?;
    }
    let (enabled_row, _) = checkbox_row(ui, inspector, "Enabled", true)?;
    ui.set_min_size(enabled_row, 200, 24)?;
    let (hidden_row, _) = checkbox_row(ui, inspector, "Hidden", false)?;
    ui.set_min_size(hidden_row, 200, 24)?;
    let reset = child(ui, inspector, WidgetKind::Button, Some("Reset preview"))?;
    ui.set_min_size(reset, 200, 32)?;

    #[cfg(feature = "widgets-containers")]
    let preview = child(ui, root, WidgetKind::GroupBox, Some("Preview"))?;
    #[cfg(not(feature = "widgets-containers"))]
    let preview = child(ui, root, WidgetKind::Container, Some("Preview"))?;
    ui.set_min_size(preview, 0, 80)?;
    let preview_button = child(ui, preview, WidgetKind::Button, Some("Preview text"))?;
    ui.set_min_size(preview_button, 160, 34)?;

    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Button · Choice · Push button that emits Clicked"),
    )?;
    ui.set_min_size(status, 0, 20)?;
    let log = list(ui, root, &["Events: (none yet)"])?;
    ui.set_min_size(log, 0, 80)?;
    Ok(window)
}

// ---------------------------------------------------------------------------
// Demo builders
// ---------------------------------------------------------------------------

/// `gui_process_monitor` — the process dashboard with bundled sample output.
fn scene_process_monitor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, TITLE_PROCESS_MONITOR, Some((760, 580)))?;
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
    ui.set_min_size(command_row, 0, 32)?;
    ui.set_container_gap(command_row, 8)?;
    let command_label = child(ui, command_row, WidgetKind::Label, Some("Command:"))?;
    ui.set_min_size(command_label, 90, 24)?;
    ui.set_size(command_label, 90, 24)?;
    let command = text_input(ui, command_row, Some("echo line one; sleep 1; echo line two; sleep 1; echo done; echo warning from stderr 1>&2"),
    )?;
    ui.set_min_size(command, 360, 28)?;
    ui.set_flex_grow(command, 1.0)?;
    let controls = row(ui, root)?;
    ui.set_min_size(controls, 0, 36)?;
    ui.set_container_gap(controls, 12)?;
    let start = child(ui, controls, WidgetKind::Button, Some("Start"))?;
    ui.set_size(start, 140, 32)?;
    let cancel = child(ui, controls, WidgetKind::Button, Some("Cancel"))?;
    ui.set_size(cancel, 100, 32)?;
    ui.set_enabled(cancel, false)?;
    let kill = child(ui, controls, WidgetKind::Button, Some("Kill"))?;
    ui.set_size(kill, 80, 32)?;
    ui.set_enabled(kill, false)?;
    let kill_tree = child(ui, controls, WidgetKind::Button, Some("Kill tree"))?;
    ui.set_size(kill_tree, 100, 32)?;
    ui.set_enabled(kill_tree, false)?;
    let status = child(
        ui,
        controls,
        WidgetKind::Label,
        Some("exited 0 — 4 line(s)"),
    )?;
    ui.set_min_size(status, 0, 24)?;
    ui.set_flex_grow(status, 1.0)?;
    let output_label = child(ui, root, WidgetKind::Label, Some("Output:"))?;
    ui.set_min_size(output_label, 0, 24)?;
    let log_panel = column(ui, root)?;
    ui.set_min_size(log_panel, 648, 300)?;
    ui.set_flex_grow(log_panel, 1.0)?;
    ui.set_background_color(log_panel, Color::rgb(0xFF, 0xFF, 0xFF))?;
    let sample = "out | line one\n\
out | line two\n\
out | done\n\
err | warning from stderr";
    let log = text_area(ui, log_panel, Some(sample))?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(0xFF, 0xFF, 0xFF))?;
    let tree_label = child(ui, root, WidgetKind::Label, Some("Process tree:"))?;
    ui.set_min_size(tree_label, 0, 20)?;
    let tree = list(
        ui,
        root,
        &["4242  sh  (ppid 1)", "  4243  sleep  (ppid 4242)"],
    )?;
    ui.set_min_size(tree, 0, 80)?;
    Ok(window)
}

/// `gui_socket_chat` — the offline chat shell with a bundled transcript.
fn scene_socket_chat<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, TITLE_SOCKET_CHAT, Some((720, 600)))?;
    ui.set_flex_grow(root, 1.0)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some(&format!(
            "Echo server: sample transcript on the {} lane (no live TCP sockets in this capture)",
            lane_name(ui)
        )),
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
    let input = text_input(ui, input_row, Some(""))?;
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

/// `gui_spin_control` — the spin checkbox, speed spin box, and preview pane.
fn scene_spin_control<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, TITLE_SPIN_CONTROL, Some((460, 320)))?;
    child(ui, root, WidgetKind::Label, Some("Basic spin controls"))?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Spinning: on | Speed: 1.0x"),
    )?;
    checkbox_row(ui, root, "Spin enabled", true)?;
    #[cfg(feature = "widgets-range")]
    let speed = {
        let speed = child(ui, root, WidgetKind::SpinBox, None)?;
        ui.set_range(speed, 1, 10)?;
        ui.set_step(speed, 1)?;
        ui.set_value(speed, 1)?;
        ui.set_size(speed, 120, 28)?;
        speed
    };
    #[cfg(all(not(feature = "widgets-range"), feature = "widgets-choice"))]
    let speed = {
        let speed = child(
            ui,
            root,
            WidgetKind::ComboBox,
            Some("1.0x|0.5x|0.25x|2.0x|4.0x"),
        )?;
        ui.set_selected_index(speed, 0)?;
        ui.set_size(speed, 120, 28)?;
        speed
    };
    #[cfg(all(not(feature = "widgets-range"), not(feature = "widgets-choice")))]
    let speed = {
        let speed = child(ui, root, WidgetKind::Label, Some("Speed: 1.0x"))?;
        ui.set_size(speed, 120, 28)?;
        speed
    };
    let preview = text_area(ui, root, Some("Preview\n\nResize this window: controls keep their natural height while this preview pane grows."),
    )?;
    ui.set_min_size(preview, 320, 120)?;
    ui.set_flex_grow(preview, 1.0)?;
    ui.set_background_color(preview, Color::rgb(245, 248, 252))?;
    let _ = speed;
    Ok(window)
}

// ---------------------------------------------------------------------------
// Application-category scenes
// ---------------------------------------------------------------------------

/// Canonical Native GUI brand mark (embedded 96px raster data URI matching the
/// desktop `examples/assets/native_gui_mark.png` for browser/showcase lanes).
#[cfg(feature = "widgets-media")]
const WEB_BRAND_MARK: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAGAAAABgCAYAAADimHc4AAAAIGNIUk0AAHomAACAhAAA+gAAAIDoAAB1MAAA6mAAADqYAAAXcJy6UTwAAAAGYktHRAAAAAAAAPlDu38AABFOSURBVHja7Z1pkFxXdcd/575+vc2MZtNoNFrGkm3Jli3JGMtYgG3MEgwpGyjsMgmkbCfkS6pSqewVKPhAIKkKBU6KAAWBqmzFElIGAhYG41Vgyxjvsq3NGm0jz0iafe1+yz358Lpn0XTP9PSMumfk+Ve96pnu+9699/zPPefcc+/thhWsYAUrWMEKVlAVyHwKt7TvwFor8Xh8VcyN1RljCt6vqgyN+2T8kIaaOImYU+1+XlCoKmEQZgI/6DeOCbo6Xij53pIIWL/lOlDSxph3iJHbgLcCG0VkhmQVMAKbVtdRn05w9Mwgg+MeRubF9XKDquoA8IqqPqJWH2y/rL3r+JHjvHH0+VlvnFUqbZdeSyqdwvO8q40xnxaR24G64q2AmCN8ZNdm7njbZuqSLvtP9fHNRw5w7NzQxU5CHoGqvqSq/xQEwY+NGP/0688VLVzUNmzYsot4Ik4QBDcZY/5dRN4LJIqVVyLh37X7Mj55yxU01SSJxwyXtNSxZW09B04P0DeaRS5+EoyIrBORW40xoao+U9+8Phzqe6Ng4aIE1K9ej7X26pzwt89WowIxEwn/npu3knQdVHOfKbQ2pN9sJAAkROQdwLnOw88+u/7y6xju65pRqCAB6y+/jjAMU7FY7Isi8r7Zasmbnbt2X8a95wl/apnWhjSXt9az/1Qfg2Pem4UEF9he19T2hDGme6h35igoSEDjmo0YMbcYYz5LiWbnniLCnyir0NaQRhGe7TiH8uaAiDQIku092/uL5nWXMNLfPe1zc/4NrZuuYfWa1eSinVXFHjyb2ZkNm1bX4jqCqqKz3aAKdsq1nBkT3t/U0tTmxtwZH8XOf8NxHLo6u+rduHvtbLKZanYSJQo/tMqB7lFiiRS1CQjDkGw2W5iI5hTUuJHgFejPwKg/z5nL0oCIbACuBGbYoJkERJOmOqC90MPONzulCl+AF7qzdGTT7Nh+NSIQBAEdx47T09M76ROswtYm+Pg2qJ9i/V7rhe8dWK4k1Bkx7YXaPYMAY0xeXgUnWeWYHYDHDp5hbxd4OMRyM2M3FqOxsZHe3r7phbc0wrraiAxyzbmqGRqTMOLBMnTgYqSgvzWlPkB1Uvj3zlP4D718iq8//BrDmWBahUoRZTYyaXo0X5LlqPlzomQC3DLMDsBD+zv56kOvMjDmIUZK96VS4nvLHDMIKBSdWFVu3raOu2+ap+bv7+RrD73K4LiHWks2E03C8peqkslkZjrh3nHwLDgSjQYjMJhdrva/qFyhgA/wsh4AbtzN+wNcx/D2La3UJGKEtjTp54U/MJbFiOQc7jEaGxqQ3HN9z6Ont3f6pMwIvHAm+rs5Fb1ahSP90JdZlvZfVQmCACmgPTMIyIeFxjETBFirDI55JVd4vvDzGB4eYXh4ZFrZgjPibAhPnZ75vll+woeIAN/zC/Z1pgmyig0tgRdM+D6ryp4XTvDa6f45M5rFhA9MMz/5qyiMzLyWKcIgJPADfN+f2c1CN4gIvu8ThMHE/0fPDvHlPS9z8I2BoiTMJvw3K1QVz/NQq2gB812UAFUlm5mcpRoRDnUN8OU9L00jQSTyiyvCLwzP8wj8oGjwMGsYGvgBmfHMNBIOdg3wpT0vsf9UH4FVxrIhe148uSL8AvB9n+x4dtYysbke4mU9VJVkMhk5ZhEOdw3wuR8+x7Z1DQxnfA6c7scLLK5T8rRiGqxCaO1FQ17e7GTHs7MnHCmBAADf8wnDkHg8TsyNYYzh7OAYXQNjtDfXcs/NV7B5TV1ZIboAQ+M+j756mqePnsXOGeYqqGVmelQAU7UwNR/nh0E4aXZKQEkEANjQkhnPIBnBOAYRQ2Ntkj//wHZ2b2ldUOMF2HVpC5/9/tM8fbgLUyziUcWJpzGN28ia6UvTMUKckQ78kW4qPltTsNZOXPNByQRMyiBiObQ+7e1N7GhvxlpdcLq+uTbJDZe3sHf/icIEqBJL1SM7/4rxtlvxTYrJKblgxJIYOYzz/D+S7X4epDxzWGmU3UoFkq6D65jFWSsRqE3GZ7EgFmfDuxjf8BF8pw7EARPLXQ5WXMbrd8AVd2NiifnUXFUsSE0We5FqdoelZJIbCY1bvGaFsWQ71iQuQOsuDJbHOM3BqswpV11m2boFEZCLO6a9Luh5F0kYOh/M2wnnIQgDYcj9cY9jtYatnuFdGUOTlcl1lHlAFQZHs8UXaS5SlE2AY4RjO5v5+mqLb5R4KuTRlOGOUYfdWYc0pSfQVJVTvcM8uv9kteVRcZRHgFWcy5tw3rMZNYaYKhZ4MW455FremQm55vURbEd/NM2dhQcRoX80w2P7T/HKiZ6LZjZcKsojIOGQ+OAWTHN6ysJ55AcyAg+nLL/cIPjHR/AePUp4ZjTioNj8Kn9/CcK3AlrMdQkYZFmZsfkTYJW6XRswu9ZRaG1S8p1vSuN86Arca9vwHnodf18nOpwtaJZmE5YlqsZFWGWHaRo/RJN/hjX+GRqCfhwNGXFqOee20uu20uf3MCBKNr+OL0ubjHkRoKps39ZGcOd2upIuMtfONsBpryd177W4b9tA9meHCV45C144p3+wRCNqnQvX1AjXpl0u1Z/S2vEAcZvBVZ8YAaJKKA6+uAQSp58kp9o89o8anh+FjowybqPqliIRJROgqrx9axsfu+t6vro2lUuIlQCrYITYzlacy5rwf9uJ9/PXCY8PRCSdZ3Y0J/itSeH99cLb64S2OLgCqoNoOBnrW8yEVF31iatHDSNsrBV21xgGQ9g/pvxiQHluVBm1S2/iM4MAO0WrBUEkeu+aTS186o4bqFtdR0Pg0e3Oc/hYRdIx4rdsJnZ1K/4Tx/AePYbtHZsgwQKtLny40XBrg9CSq8ACoUYtmg2as/95p1LvwM2rhOtrhWdHlP/pVV4ZiwKGpTIaYh3f+QJAEmgGTF0qbr+y54V19+874oyMewyOZXGM4fbrL2Pz2nqCwPLHwzG+VefzuqvMLZZpEgJVzOo0iY9eReyatYz/14sEh6OdETfUCn/YIlyZivYPzC+vWLi6UCEucNMqYVtK+GGf5Ud9ysgSGQ0x4C3A3wK7gdjwuMfdt1zl3Lbr0tbu/lG+96uDPPzyyWixJadZu7OGTUGcB9IhP0+FnHV00vmWJJmcf7hiNfEPbsUcf4bb65RPrDasdiOhLXYmJ1RoisG9LYbNCeVbZy1dfvVJiAH3Ae+e+qZjhDX1adoaa2htSPN61wC/fPEE796+kYaaBFaVtlD45HCMGzOG+2tCfp0MGZX5dUitkqhP8LG1MX6/JiRu8qbmwkCJ9nq9r0FoiBnu67J0etUlwQA3FmysKkFoWVOf5soNTfzqwGn++afPMZhb982bh22+4a8HXT4zEOetnsFQuulwAstHT3RPCL9S+UursKtG+Is2w1p34aZuITBEx2iKQkSIOQaryv89c5T7fjJJAkSNTyjcmDF8rt/lT4dcNgdz54NU4MZXO7nz5eMVFX4eFri+RvijNYaaKtSfR8mjL2/fC5GguQ7VW+GOUYd/6I9z12iMJhuNlPM7Z0W4rGuAjz9xgHTWr1rnLfDeVcLtjVK1qKgs81eIBJgkYmMg/MlQjL/vd3l3xiGhk8NcBdJZnzuePExb3wi2yrkfV+DOJsOVKamKKSrb/xQjAZiIs3d6hr8bcPnUgMuOnH8IEN52qIvrD3ehS2C7oQVa43Bnk5CsQnPKTkdDRALAX37oOurTiWmTuHznUgrvyThc4xn2pZQj/QPcsPcQiSCsuvZPtFNhd52wIy38dkQrug11QQTA3CTknXGTFW4bNRx5oYtVvcPYJaD9U9tY58Dv1AsvjukFDYXPx6KEwLOZowmI8OSBTk6/cpi4WZweGhZnKRSiUXBtjbAhXtmwdNHmILORYETY+1on3/7JM6zOjrOQmCO//pyxcMqDjqwyEC68Mwq0uLAjLSWfAFoMLNgETcVUc9RQk4g6IrD31U6+8L+/YUs4RmuzU7aGCTBi4fFB5fEh5ZSneBbWuMJbauB3GwyXJMqP6R2JCPhZv1ZsFCwqAQA/eeYo2SDk7nddRVNdkn2HuvjGL16iq3+UD611cKW8IS5AXwBfO2N5fEjx7eSSQl+gHMzAb0ZC/myt4a018zgMOAWqsDkR+YOBsDIZ00UnQIEHnzvOb490U5Nw6RoYJeuHxI3Q5uYyz2VIJ1D4bo/l4cEo8edMkU7e4nVk4Gvdyuc3CuviZezMAJpiwioH+itEwAXJQ4lAz9A4x88N4QcWESFpoLFMug1wNKs8MjR71tWRqNzDQ+Ub8YSJSKiUH7hgiUARmeaMF9QxgVfGoD+YWyutwkujypidvwYrkJTyFaUczEnAYg3DmECyTLpV4VRWKeWErAh0+9HyY7ntTFUwOWeA8dkKWFW8IFxwRVYjO14OBKiPlX72otYI8TI1xxK1s1LTRAM8SAHCjYnS0CfPDfPaqd7ihyZKhKcwFJbXMxHYliotV6MKW1JRJDNfvoXogP7gwvWtZMSAvwFOADfl/lc/sPGTPUNbTp4bjv/gqcMcP7uwbzwUoolTbwk2vBCswtUpYXsuV+MUeYgSjZT3rBIcygt3M5prZ4WGQAzoICIhDcglLavsx+/7WftTh954KOMH67N+uCjbBT2N4vhyoMAqB+5pEbp95VR25j4fq5Gjv6vZsDNdXmpZgNEwGqmVMkGxSz/xGYAQGAaoX3slub+tUNp2wVJgFQ6PK4GWl4iwwM608On1hu/2KC/l9vlYICGwMSl8uFH4QIMQm/sYQUGIwImsMljmSC0HMwKuC1WxAEezMBxG+3XKmqkC21PCZ9YLRzPKkUxkMtrjsDU1uY+o3AhGFQ5nlIxWbqG+YhGvSBRKdmSU62ql7JSvJQoTd6SFnTVT3l/gVpZ8nunFUSZyWJVAxXZk5Du4b2Th+fb80meok9dC43YjkYk8kqnsgkzFt8Q8Nax0VXkvTiH4Co8NRTvmKrlUVFE5GOC0B48MLfxc8aK2S+DIuPLkcOWP+FVcES3wYL+lI6tLYhTk5yg/6lN6Khj95FFxGRjgtA/f74mijWqvDIvAr4eUJ6qg/Xl5VL7TwONDygP91TVFedPznz2W8Qrb/ok2VKPjQjQz/k6P5Tcj1TFFBujx4d/OKiey1QsKqmaGhSjn8pVuy3OjFQ79JKr7X7stz1RJASbaUsW6J6KiL3VZnhya52GPBdT5hgf/0mV5Yqj6X2xQ9UAkT8IX37D8oDd3oO4C1JMX9POjyuc7LXuHl0YgXMHFt+IwRLsQvn3WcmBc+L1m4YqUzOusQTFECcXI3u8ZUH7cZ+kJloDm5bAkCIBIUEFuNvrqmPK+huiUZHtCoq0s80g35IWuuRT4vpEo4jo4rhPHX5cKlgwBeRjgXADf61EeGVR21URHVbcmhcZYlHrOZ8inEpI3Mb5GOf2TnvLsCOwbVo5mFV8XbxvjYmLJEQCTQjrrwwP9ysODSqsLmxLCpUlojgktLjQ4kaaPhtATQK8PnZ5yNAunPWU4nDx3vJS0fiqWJAF55Ddg+QonvWixZO8QOKK4Eu1ggMhP+Bpd+bPf+f1DS03jz0cxAizgz+dBFxoTv+tBpNWeMvF9EPmPppZZgigoz2IjcwQ4zRLHctFyZpFnMQKGgEPVbvVFhB6izQ8zMIOAge6DEI3yXwKzf/HxCkrFk8xzBAA8Cjxd7ZZfBBgE/hvwcso9DbMR0AN8EThX7R4sYyjwH8BjxQoU/G2rzEgPydrVENmtDPBOZvlNyRUUhAI/Aj4NDBbSfpjl52xzJCjwPHAcuJroK22WQdBRdQwB3wQ+BZyBSJ6FMKcwG6KdcgJsBf4AuI3oZw5XscQnchWEAqNEZvtJIpv/OJAtpvl5lKzNU4hoATYBm4Haavd8icAninI6cq8eTESUK1jBClawghWsYCni/wFMX5kBKTeoSAAAACV0RVh0ZGF0ZTpjcmVhdGUAMjAyNi0xMC0wM1QyMDozMzoyMSswMDowMEUrpqAAAAAldEVYdGRhdGU6bW9kaWZ5ADIwMjYtMTAtMDNUMjA6MzM6MjErMDA6MDA0dh4cAAAAKHRFWHRkYXRlOnRpbWVzdGFtcAAyMDI2LTEwLTAzVDIwOjMzOjIxKzAwOjAwY2M/wwAAAJV6VFh0c3ZnOmNvbW1lbnQAAAiZXc4xC8IwEAXg3V/xxhSc1MlNETqIW8E5SU8TEpOSXGh/fhNEUJfj7sH7OFxkcphtGOOMR5IvwgaDZU9QMtX9LLWjMEIbO+Uj7jbsdxDKF+q26IfrASJ7ye26Re0gnokodLXZUwWYiA1EKplbdtKaAr/Tf+y7/kt/MFNUM5b6nIl1rNqrOeSfLNCZAAAAAElFTkSuQmCC";
/// Self-contained gallery thumbnail 1 (the browser lane cannot read the
/// desktop asset directory, so app scenes embed small SVG data URIs).
#[allow(dead_code)]
const WEB_THUMB_BLUE: &str = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='200'%3E%3Crect%20width='320'%20height='200'%20fill='%232b6cb0'/%3E%3Ccircle%20cx='90'%20cy='100'%20r='48'%20fill='%23f6ad55'/%3E%3Cpath%20d='M0%20200%20L120%20100%20L200%20160%20L320%2060%20L320%20200Z'%20fill='%2348bb78'/%3E%3C/svg%3E";
/// Self-contained gallery thumbnail 2.
#[allow(dead_code)]
const WEB_THUMB_AMBER: &str = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='200'%3E%3Crect%20width='320'%20height='200'%20fill='%23783f1f'/%3E%3Crect%20x='24'%20y='24'%20width='272'%20height='152'%20rx='14'%20fill='%23f6e05e'/%3E%3Ccircle%20cx='238'%20cy='72'%20r='30'%20fill='%23dd6b20'/%3E%3Cpath%20d='M24%20152%20L120%2076%20L200%20136%20L296%2096%20L296%20176%20L24%20176Z'%20fill='%236b46c1'/%3E%3C/svg%3E";

/// 12 deterministic photo gallery thumbnails matching `scripts/make_gallery_samples.py`
/// across desktop lanes (c0392b..d35400).
const GALLERY_SAMPLE_THUMBS: [&str; 12] = [
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%23c0392b'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%201%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%23e67e22'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%202%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%23f1c40f'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%203%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%232ecc71'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%204%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%231abc9c'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%205%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%233498db'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%206%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%239b59b6'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%207%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%2334495e'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%208%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%23e74c3c'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%209%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%2316a085'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%2010%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%238e44ad'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%2011%3C/text%3E%3C/svg%3E",
    "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='320'%20height='220'%3E%3Crect%20width='320'%20height='220'%20fill='%23d35400'/%3E%3Ctext%20x='160'%20y='128'%20font-family='sans-serif'%20font-size='42'%20font-weight='bold'%20fill='white'%20text-anchor='middle'%3ESample%2012%3C/text%3E%3C/svg%3E",
];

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

/// `gui_csv_editor` — the sales-pipeline workbench.
fn scene_csv_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_csv_editor").unwrap(), Some((1040, 720)))?;
    menu_bar(
        ui,
        window,
        &[("&File", &[]), ("&Edit", &[]), ("&View", &[])],
    )?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    let top = row(ui, root)?;
    ui.set_container_gap(top, 8)?;
    #[cfg(feature = "widgets-pickers")]
    let open = child(ui, top, WidgetKind::FileChooserDialog, Some("Open CSV…"))?;
    #[cfg(not(feature = "widgets-pickers"))]
    let open = child(ui, top, WidgetKind::Button, Some("Open CSV…"))?;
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
    let filter_input = text_input(ui, filters, Some(""))?;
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
    #[cfg(feature = "widgets-pickers")]
    let export = child(
        ui,
        filters,
        WidgetKind::FileChooserDialog,
        Some("Export visible…"),
    )?;
    #[cfg(not(feature = "widgets-pickers"))]
    let export = child(ui, filters, WidgetKind::Button, Some("Export visible…"))?;
    ui.set_size(export, 150, 32)?;

    #[cfg(feature = "widgets-data")]
    {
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
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            root,
            WidgetKind::Label,
            Some("[DataGrid widget requires the widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 700, 420)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }

    let inspector_row = row(ui, root)?;
    ui.set_container_gap(inspector_row, 8)?;
    let inspector = text_input(ui, inspector_row, Some(""))?;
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
        Some((1280, 830)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            ("File", &[]),
            ("Edit", &[]),
            ("Tools", &[]),
            ("Image", &[]),
            ("Help", &[]),
        ],
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 4)?;
    ui.set_min_size(toolbar, 0, 40)?;
    for label in ["New", "Save", "Undo", "Redo", "Clear"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 60, 30)?;
    }
    for label in ["✏", "⌫", "╱", "▭", "◯", "▽", "⌗", "⬚", "𝐓"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 40, 30)?;
    }
    let size_label = child(ui, toolbar, WidgetKind::Label, Some("Size"))?;
    ui.set_size(size_label, 40, 30)?;
    #[cfg(feature = "widgets-range")]
    {
        let size = child(ui, toolbar, WidgetKind::SpinBox, None)?;
        ui.set_range(size, 1, 32)?;
        ui.set_value(size, 3)?;
        ui.set_size(size, 64, 30)?;
    }
    #[cfg(feature = "widgets-pickers")]
    let chooser = child(
        ui,
        toolbar,
        WidgetKind::FileChooserDialog,
        Some("Open Image"),
    )?;
    #[cfg(not(feature = "widgets-pickers"))]
    let chooser = child(ui, toolbar, WidgetKind::Button, Some("Open Image"))?;
    ui.set_size(chooser, 130, 30)?;

    let palette = row(ui, root)?;
    ui.set_min_size(palette, 0, 32)?;
    ui.set_container_gap(palette, 6)?;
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
    let current_swatch = child(ui, palette, WidgetKind::Button, Some(""))?;
    ui.set_size(current_swatch, 28, 28)?;
    ui.set_background_color(current_swatch, Color::rgb(0, 0, 0))?;
    let color_picker = child(ui, palette, WidgetKind::Button, Some("More Colors…"))?;
    ui.set_size(color_picker, 130, 28)?;
    ui.set_min_size(color_picker, 130, 28)?;

    let scroll = child(ui, root, WidgetKind::Container, None)?;
    ui.set_container_scroll(scroll, true, true)?;
    ui.set_background_color(scroll, Color::rgb(0xEE, 0xEE, 0xEE))?;
    ui.set_min_size(scroll, 800, 500)?;
    ui.set_flex_grow(scroll, 1.0)?;
    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = ui.create_with(WidgetKind::Canvas, |spec| {
            spec.size = Some((800, 600));
        })?;
        attach(ui, scroll, canvas)?;
        ui.set_size(canvas, 800, 600)?;
        ui.set_min_size(canvas, 800, 600)?;
        ui.set_background_color(canvas, Color::rgb(255, 255, 255))?;

        // Seed artwork mirroring seed_representative_artwork() in gui_drawing_board.rs:
        // 1. Blue outer rectangle representing a window / card: (60, 60) to (360, 260), fill [36, 114, 200]
        // 2. Inner light-blue rectangle: (80, 80) to (340, 240), fill [200, 230, 255]
        // 3. Golden/yellow filled circle: (440, 70) to (560, 190), fill [245, 200, 40]
        // 4. Red wavy/zigzag stroke: (100, 320) -> (180, 300) -> (260, 330) -> (340, 290), stroke [220, 40, 40], width 4
        // 5. Green landscape ground line: (40, 380) to (760, 380), stroke [35, 170, 70], width 6

        // Provide pixel-perfect CanvasSurface raster for backends that support it
        let mut pixels = vec![255u8; 800 * 600 * 4];
        let put_pixel = |buf: &mut [u8], x: usize, y: usize, r: u8, g: u8, b: u8| {
            if x < 800 && y < 600 {
                let idx = (y * 800 + x) * 4;
                buf[idx] = r;
                buf[idx + 1] = g;
                buf[idx + 2] = b;
                buf[idx + 3] = 255;
            }
        };
        for y in 60..=260 {
            for x in 60..=360 {
                put_pixel(&mut pixels, x, y, 36, 114, 200);
            }
        }
        for y in 80..=240 {
            for x in 80..=340 {
                put_pixel(&mut pixels, x, y, 200, 230, 255);
            }
        }
        for y in 70..=190 {
            let dy = y as f64 - 130.0;
            let dx = (60.0 * 60.0 - dy * dy).max(0.0).sqrt();
            let x1 = (500.0 - dx).round() as usize;
            let x2 = (500.0 + dx).round() as usize;
            for x in x1..=x2 {
                put_pixel(&mut pixels, x, y, 245, 200, 40);
            }
        }
        let draw_thick_line =
            |buf: &mut [u8], from: (i32, i32), to: (i32, i32), size: i32, r: u8, g: u8, b: u8| {
                let dx = (to.0 - from.0).abs();
                let dy = -(to.1 - from.1).abs();
                let sx = if from.0 < to.0 { 1 } else { -1 };
                let sy = if from.1 < to.1 { 1 } else { -1 };
                let mut err = dx + dy;
                let mut x = from.0;
                let mut y = from.1;
                let half = size / 2;
                loop {
                    for py in (y - half)..=(y + half) {
                        for px in (x - half)..=(x + half) {
                            if px >= 0 && py >= 0 {
                                put_pixel(buf, px as usize, py as usize, r, g, b);
                            }
                        }
                    }
                    if x == to.0 && y == to.1 {
                        break;
                    }
                    let e2 = 2 * err;
                    if e2 >= dy {
                        err += dy;
                        x += sx;
                    }
                    if e2 <= dx {
                        err += dx;
                        y += sy;
                    }
                }
            };
        draw_thick_line(&mut pixels, (100, 320), (180, 300), 4, 220, 40, 40);
        draw_thick_line(&mut pixels, (180, 300), (260, 330), 4, 220, 40, 40);
        draw_thick_line(&mut pixels, (260, 330), (340, 290), 4, 220, 40, 40);
        draw_thick_line(&mut pixels, (40, 380), (760, 380), 6, 35, 170, 70);

        if let Ok(surface) = native_gui_core::CanvasSurface::from_rgba(800, 600, pixels) {
            let _ = ui.set_canvas_surface(canvas, &surface);
        }

        // Also populate CanvasScene for vector/scene-driven backends (TUI, etc.)
        let mut scene = CanvasScene::new(800.0, 600.0);
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 0,
                y: 0,
                width: 800,
                height: 600,
            },
            fill: Some(Color::rgb(255, 255, 255)),
            stroke: None,
            stroke_width: 0,
        });
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 60,
                y: 60,
                width: 300,
                height: 200,
            },
            fill: Some(Color::rgb(36, 114, 200)),
            stroke: None,
            stroke_width: 0,
        });
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 80,
                y: 80,
                width: 260,
                height: 160,
            },
            fill: Some(Color::rgb(200, 230, 255)),
            stroke: None,
            stroke_width: 0,
        });
        let center_x = 500.0f64;
        let center_y = 130.0f64;
        let radius = 60.0f64;
        for y in 70..=190 {
            let dy = y as f64 - center_y;
            let dx = (radius * radius - dy * dy).max(0.0).sqrt();
            let x1 = (center_x - dx).round() as i32;
            let x2 = (center_x + dx).round() as i32;
            scene.primitives.push(CanvasPrimitive::Line {
                from: (x1, y),
                to: (x2, y),
                color: Color::rgb(245, 200, 40),
                width: 1,
            });
        }
        scene.primitives.push(CanvasPrimitive::Line {
            from: (100, 320),
            to: (180, 300),
            color: Color::rgb(220, 40, 40),
            width: 4,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (180, 300),
            to: (260, 330),
            color: Color::rgb(220, 40, 40),
            width: 4,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (260, 330),
            to: (340, 290),
            color: Color::rgb(220, 40, 40),
            width: 4,
        });
        scene.primitives.push(CanvasPrimitive::Line {
            from: (40, 380),
            to: (760, 380),
            color: Color::rgb(35, 170, 70),
            width: 6,
        });
        ui.set_canvas_scene(canvas, &scene)?;
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let placeholder = child(
            ui,
            scroll,
            WidgetKind::Label,
            Some("[Canvas drawing board requires the widgets-canvas feature]"),
        )?;
        ui.set_min_size(placeholder, 800, 600)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("800×600 · Line · Untitled · modified"),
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
    #[cfg(feature = "widgets-media")]
    let mark = ui.create_with(WidgetKind::Image, |spec| {
        spec.size = Some((60, 60));
        spec.image_source = Some(WEB_BRAND_MARK.to_owned());
        spec.image_fit = ImageFit::Contain;
        spec.accessibility.name = Some("Native GUI logo".to_owned());
    })?;
    #[cfg(not(feature = "widgets-media"))]
    let mark = child(ui, header, WidgetKind::Label, Some("[Logo]"))?;
    #[cfg(feature = "widgets-media")]
    {
        attach(ui, header, mark)?;
        ui.set_size(mark, 60, 60)?;
        let _ = ui.set_image_source(mark, WEB_BRAND_MARK);
        let _ = ui.set_background_color(mark, Color::rgb(22, 27, 34));
    }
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
    let subtitle = child(ui, titles, WidgetKind::Label, None)?;
    // The desktop browser lists every catalog example except itself.
    ui.set_text(
        subtitle,
        &format!(
            "{} examples   ·   one shared Rust API   ·   native Win32 · GTK4 · Cocoa controls",
            CATALOG_EXAMPLES - 1
        ),
    )?;
    ui.set_size(subtitle, 720, 24)?;
    // Name the lane that is actually rendering (r7: the TUI capture said Web).
    let badge_text = match ui.backend().backend_name() {
        "tui" => "  TUI · Cell Grid  ",
        _ => "  Web · WASM DOM  ",
    };
    let badge = child(ui, header, WidgetKind::Label, Some(badge_text))?;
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
    let search = text_input(ui, sidebar, Some(""))?;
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
    child(
        ui,
        sidebar,
        WidgetKind::Label,
        Some(&format!("11 of {} examples", CATALOG_EXAMPLES - 1)),
    )?;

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
    // A compact calculator keypad stands in for the selected example's
    // preview, instead of a generic stock picture that looked nothing like
    // the desktop browser.
    let preview = column(ui, preview_frame)?;
    ui.set_flex_grow(preview, 1.0)?;
    ui.set_container_padding(preview, 8)?;
    ui.set_container_gap(preview, 4)?;
    ui.set_background_color(preview, Color::rgb(20, 24, 32))?;
    let display = child(ui, preview, WidgetKind::Label, Some("318 × 322"))?;
    ui.set_min_size(display, 200, 28)?;
    for keys in [
        ["7", "8", "9", "/"],
        ["4", "5", "6", "*"],
        ["1", "2", "3", "-"],
        ["0", ".", "=", "+"],
    ] {
        let keys_row = row(ui, preview)?;
        ui.set_container_gap(keys_row, 4)?;
        for key in keys {
            let button = child(ui, keys_row, WidgetKind::Button, Some(key))?;
            ui.set_size(button, 48, 28)?;
        }
    }
    child(
        ui,
        card,
        WidgetKind::Label,
        Some(&format!(
            "Preview: {} lane capture · selected example gui_calculator",
            lane_name(ui)
        )),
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
        Some(&format!(
            "Ready · select an example to inspect it · launch commands are disabled on the {} lane",
            lane_name(ui)
        )),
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
    // Path + filter sit under the toolbar so the path is readable at the
    // default size on Web and TUI as well as the desktop lanes.
    let path_row = row(ui, root)?;
    ui.set_min_size(path_row, 0, 32)?;
    ui.set_container_gap(path_row, 6)?;
    let path = text_input(ui, path_row, Some("/home/demo"))?;
    ui.set_min_size(path, 240, 30)?;
    ui.set_flex_grow(path, 1.0)?;
    let filter = text_input(ui, path_row, Some("Filter…"))?;
    ui.set_min_size(filter, 120, 30)?;

    let crumbs = row(ui, root)?;
    ui.set_min_size(crumbs, 0, 28)?;
    // Path is /home/demo (Home). A "Home › Documents" trail disagreed with
    // the path and clipped to "Home>Docume…" on the Web lane (round 11).
    let home_crumb = child(ui, crumbs, WidgetKind::Label, Some("Home"))?;
    ui.set_min_size(home_crumb, 80, 24)?;

    let split = row(ui, root)?;
    ui.set_min_size(split, 0, 280)?;
    ui.set_flex_grow(split, 1.0)?;
    ui.set_container_gap(split, 8)?;
    let left = column(ui, split)?;
    ui.set_min_size(left, 220, 240)?;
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
    ui.set_row_icons(
        places,
        &[
            Some(IconRole::Home),
            Some(IconRole::Folder),
            Some(IconRole::Folder),
            Some(IconRole::Folder),
            Some(IconRole::Folder),
            Some(IconRole::Folder),
        ],
    )?;
    ui.set_min_size(places, 220, 170)?;
    ui.set_flex_grow(places, 0.35)?;
    #[cfg(feature = "widgets-data")]
    {
        let tree = child(ui, left, WidgetKind::TreeView, None)?;
        ui.set_min_size(tree, 220, 120)?;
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
        ui.set_min_size(grid, 400, 240)?;
        ui.set_flex_grow(grid, 1.0)?;
        ui.set_data_list_items(
            grid,
            &[
                "Documents".to_owned(),
                "Downloads".to_owned(),
                "Pictures".to_owned(),
                "Projects".to_owned(),
                "notes.txt".to_owned(),
                "report.pdf".to_owned(),
                "photo.png".to_owned(),
                "budget.csv".to_owned(),
            ],
        )?;
        ui.set_row_icons(
            grid,
            &[
                Some(IconRole::Folder),
                Some(IconRole::Folder),
                Some(IconRole::Folder),
                Some(IconRole::Folder),
                Some(IconRole::File),
                Some(IconRole::File),
                Some(IconRole::File),
                Some(IconRole::File),
            ],
        )?;
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let tree_label = child(
            ui,
            left,
            WidgetKind::Label,
            Some("[TreeView requires widgets-data feature]"),
        )?;
        ui.set_min_size(tree_label, 220, 300)?;
        let grid_label = child(
            ui,
            split,
            WidgetKind::Label,
            Some("[ListView requires widgets-data feature]"),
        )?;
        ui.set_size(grid_label, 680, 460)?;
    }
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some(&format!(
            "Ready · Home · 8 items · synthetic preview data (the {} lane does not read live folders)",
            lane_name(ui)
        )),
    )?;
    ui.set_min_size(status, 0, 24)?;
    Ok(window)
}

/// `gui_http_inspector` — request and response tabs with the default request.
fn scene_http_inspector<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_http_inspector").unwrap(),
        Some((880, 780)),
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let bar = row(ui, root)?;
    #[cfg(feature = "widgets-choice")]
    let _method = {
        let method = child(
            ui,
            bar,
            WidgetKind::ComboBox,
            Some("GET|POST|PUT|DELETE|PATCH|HEAD|OPTIONS"),
        )?;
        ui.set_min_size(method, 100, 32)?;
        ui.set_selected_index(method, 0)?;
        method
    };
    #[cfg(not(feature = "widgets-choice"))]
    let _method = {
        let method = child(ui, bar, WidgetKind::Label, Some("GET"))?;
        ui.set_min_size(method, 100, 32)?;
        method
    };
    let url = text_input(ui, bar, Some("http://127.0.0.1:8080/get"))?;
    ui.set_flex_grow(url, 1.0)?;
    ui.set_min_size(url, 380, 32)?;
    for label in ["Send", "Cancel", "Save"] {
        let button = child(ui, bar, WidgetKind::Button, Some(label))?;
        ui.set_min_size(button, 72, 32)?;
        if label == "Cancel" {
            ui.set_enabled(button, false)?;
        }
    }
    #[cfg(feature = "widgets-range")]
    {
        let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
        ui.set_min_size(progress, 860, 6)?;
        ui.set_value(progress, 100)?;
    }
    let status_row = row(ui, root)?;
    ui.set_container_gap(status_row, 12)?;
    for (text, width) in [
        ("Status: 200 OK", 260),
        ("Time: 14 ms", 140),
        ("Size: 84 B", 140),
    ] {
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
    let name = text_input(ui, header_row, Some(""))?;
    ui.set_min_size(name, 180, 28)?;
    let value = text_input(ui, header_row, Some(""))?;
    ui.set_min_size(value, 280, 28)?;
    ui.set_flex_grow(value, 1.0)?;
    for label in ["Add Header", "Clear"] {
        let button = child(ui, header_row, WidgetKind::Button, Some(label))?;
        ui.set_min_size(button, 100, 28)?;
    }
    let headers = list(ui, root, &["Accept: application/json"])?;
    ui.set_min_size(headers, 840, 110)?;
    child(ui, root, WidgetKind::Label, Some("Request body"))?;
    let body = text_area(ui, root, Some("{\"name\": \"test\", \"active\": true}"))?;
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
    let response = text_area(ui, root, Some("{\n  \"args\": {},\n  \"headers\": {\n    \"Accept\": \"application/json\"\n  },\n  \"url\": \"http://127.0.0.1:8080/get\"\n}"))?;
    ui.set_flex_grow(response, 1.0)?;
    ui.set_min_size(response, 856, 120)?;
    Ok(window)
}

/// `gui_job_runner` — the build dashboard with six pending demo jobs.
fn scene_job_runner<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_job_runner").unwrap(), Some((1040, 680)))?;
    menu_bar(ui, window, &[("File", &[]), ("Run", &[]), ("Help", &[])])?;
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
        let input = text_input(ui, field_row, Some(value))?;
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
    #[cfg(feature = "widgets-data")]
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
    let log = text_area(ui, right, Some(""))?;
    ui.set_min_size(log, 380, 370)?;
    ui.set_flex_grow(log, 1.0)?;
    child(ui, root, WidgetKind::Label, Some("Ready."))?;
    Ok(window)
}

/// `gui_log_viewer` — the seeded cluster log and selected entry detail.
fn scene_log_viewer<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_log_viewer").unwrap(), Some((960, 820)))?;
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
    #[cfg(feature = "widgets-pickers")]
    let chooser = child(
        ui,
        toolbar,
        WidgetKind::FileChooserDialog,
        Some("Open Log File"),
    )?;
    #[cfg(not(feature = "widgets-pickers"))]
    let chooser = child(ui, toolbar, WidgetKind::Button, Some("Open Log File"))?;
    ui.set_size(chooser, 180, 32)?;
    let pause = child(ui, toolbar, WidgetKind::Button, Some("Pause"))?;
    ui.set_size(pause, 80, 32)?;
    for label in ["Start", "Older", "Newer", "Tail", "Reveal"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 80, 32)?;
    }
    let filters = row(ui, root)?;
    ui.set_container_gap(filters, 8)?;
    child(ui, filters, WidgetKind::Label, Some("SEVERITY"))?;
    for label in ["All", "Info", "Warn", "Error"] {
        let button = child(ui, filters, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 76, 32)?;
    }
    let filter_input = text_input(ui, filters, Some(""))?;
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
    #[cfg(feature = "widgets-data")]
    ui.set_selected_index(rows, 0)?;
    let detail_header = row(ui, root)?;
    ui.set_container_gap(detail_header, 8)?;
    child(ui, detail_header, WidgetKind::Label, Some("ENTRY DETAILS"))?;
    let copy = child(ui, detail_header, WidgetKind::Button, Some("Copy"))?;
    ui.set_size(copy, 104, 30)?;
    let detail = text_area(ui, root, Some("seq=1  epoch=1  level=INFO\n[INFO] Cluster manager initialized on leader node 10.0.1.15:9090"),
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

fn markdown_editor_sample_runs() -> Vec<TextRun> {
    let text_color = Color::rgb(31, 31, 31);
    let marker_color = Color::rgb(130, 138, 148);
    let quote_color = Color::rgb(107, 107, 107);
    let link_color = Color::rgb(11, 92, 171);
    let code_bg = Color::rgb(240, 240, 240);

    let marker_style = TextStyle::new()
        .dimmed(true)
        .scale(0.85)
        .fg_color(marker_color);

    vec![
        // Headings & Blocks
        TextRun::new(
            0..35,
            TextStyle::new().bold(true).scale(1.75).fg_color(text_color),
        ),
        TextRun::new(
            114..145,
            TextStyle::new().bold(true).scale(1.4).fg_color(text_color),
        ),
        TextRun::new(
            324..349,
            TextStyle::new().bold(true).scale(1.2).fg_color(text_color),
        ),
        TextRun::new(
            583..661,
            TextStyle::new().paragraph_indent(1).fg_color(quote_color),
        ),
        // Inline formatting
        TextRun::new(47..61, TextStyle::new().bold(true)),
        TextRun::new(184..205, TextStyle::new().italic(true)),
        TextRun::new(235..244, TextStyle::new().bold(true)),
        TextRun::new(267..275, TextStyle::new().bold(true)),
        TextRun::new(295..313, TextStyle::new().bold(true)),
        TextRun::new(352..365, TextStyle::new().bold(true)),
        TextRun::new(367..380, TextStyle::new().italic(true)),
        TextRun::new(386..403, TextStyle::new().strikethrough(true)),
        TextRun::new(413..419, TextStyle::new().monospace(true).bg_color(code_bg)),
        TextRun::new(467..474, TextStyle::new().monospace(true).bg_color(code_bg)),
        TextRun::new(
            496..564,
            TextStyle::new()
                .underline(true)
                .fg_color(link_color)
                .link("https://github.com/chrisliebert/native-gui-rs"),
        ),
        // Markers
        TextRun::new(0..1, marker_style.clone()),
        TextRun::new(47..49, marker_style.clone()),
        TextRun::new(59..61, marker_style.clone()),
        TextRun::new(114..116, marker_style.clone()),
        TextRun::new(184..185, marker_style.clone()),
        TextRun::new(204..205, marker_style.clone()),
        TextRun::new(233..234, marker_style.clone()),
        TextRun::new(235..237, marker_style.clone()),
        TextRun::new(242..244, marker_style.clone()),
        TextRun::new(265..266, marker_style.clone()),
        TextRun::new(267..269, marker_style.clone()),
        TextRun::new(273..275, marker_style.clone()),
        TextRun::new(293..294, marker_style.clone()),
        TextRun::new(295..297, marker_style.clone()),
        TextRun::new(311..313, marker_style.clone()),
        TextRun::new(324..327, marker_style.clone()),
        TextRun::new(350..351, marker_style.clone()),
        TextRun::new(352..354, marker_style.clone()),
        TextRun::new(363..365, marker_style.clone()),
        TextRun::new(367..368, marker_style.clone()),
        TextRun::new(379..380, marker_style.clone()),
        TextRun::new(386..388, marker_style.clone()),
        TextRun::new(401..403, marker_style.clone()),
        TextRun::new(404..405, marker_style.clone()),
        TextRun::new(413..414, marker_style.clone()),
        TextRun::new(418..419, marker_style.clone()),
        TextRun::new(449..450, marker_style.clone()),
        TextRun::new(467..468, marker_style.clone()),
        TextRun::new(473..474, marker_style.clone()),
        TextRun::new(494..495, marker_style.clone()),
        TextRun::new(496..497, marker_style.clone()),
        TextRun::new(516..564, marker_style.clone()),
        TextRun::new(583..584, marker_style),
    ]
}

/// `gui_markdown_editor` — the sample document with live word/position stats.
fn scene_markdown_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_markdown_editor").unwrap(),
        Some((960, 640)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            ("File", &[]),
            ("Edit", &[]),
            ("Format", &[]),
            ("Insert", &[]),
            ("View", &[]),
            ("Help", &[]),
        ],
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
- Task lists with `- [x]` completion markers\n\
- [Documentation Links](https://github.com/chrisliebert/native-gui-rs) and image syntax\n\n\
> \"Cross-platform without compromise: native widgets, zero webview emulation.\"";
    let runs = markdown_editor_sample_runs();
    #[cfg(feature = "widgets-text")]
    let editor = ui.create_with(WidgetKind::RichText, |spec| {
        spec.text = Some(sample.to_owned());
        spec.rich_text_runs = runs.clone();
    })?;
    #[cfg(not(feature = "widgets-text"))]
    let editor = ui.create(WidgetKind::Label, Some(sample))?;
    ui.attach(root, editor)?;
    ui.set_flex_grow(editor, 1.0)?;
    ui.set_min_size(editor, 200, 200)?;
    let _ = ui.set_rich_text_runs(editor, &runs);
    let status_bar = row(ui, root)?;
    ui.set_container_padding(status_bar, 4)?;
    ui.set_container_gap(status_bar, 16)?;
    ui.set_min_size(status_bar, 0, 26)?;
    child(
        ui,
        status_bar,
        WidgetKind::Label,
        Some("89 words · 661 chars"),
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
    menu_bar(
        ui,
        window,
        &[("File", &[]), ("View", &[]), ("Go", &[]), ("Help", &[])],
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
    #[cfg(feature = "widgets-data")]
    {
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
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            left,
            WidgetKind::Label,
            Some("[TreeView requires widgets-data feature]"),
        )?;
        ui.set_size(placeholder, 210, 330)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }

    let content = row(ui, main)?;
    ui.set_flex_grow(content, 1.0)?;
    ui.set_container_gap(content, 12)?;
    let right = column(ui, content)?;
    ui.set_flex_grow(right, 1.0)?;
    ui.set_container_gap(right, 10)?;
    let toolbar = row(ui, right)?;
    ui.set_container_gap(toolbar, 8)?;
    // "Open Folder…" is the live example's label. The TUI 80x24 pane cannot
    // fit three long captions beside the inspector, so that lane uses short
    // whole words; other lanes get the full label at a width that does not
    // mid-word-cut it (macOS was clipping it to "Open Fold…").
    let buttons: &[(&str, i32)] = if lane_name(ui) == "TUI" {
        &[("Open", 48), ("Refresh", 72), ("Show", 48)]
    } else {
        &[("Open Folder…", 180), ("Refresh", 120), ("Slideshow", 120)]
    };
    for (label, width) in buttons {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, *width, 36)?;
        ui.set_min_size(button, *width, 36)?;
    }
    let controls = row(ui, right)?;
    ui.set_container_gap(controls, 8)?;
    let search = text_input(ui, controls, Some("Search photos"))?;
    ui.set_min_size(search, 260, 32)?;
    ui.set_flex_grow(search, 1.0)?;
    #[cfg(feature = "widgets-choice")]
    {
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
    }
    #[cfg(not(feature = "widgets-choice"))]
    {
        let filter = child(ui, controls, WidgetKind::Label, Some("All photos"))?;
        ui.set_size(filter, 160, 32)?;
        let sort = child(ui, controls, WidgetKind::Label, Some("Name"))?;
        ui.set_size(sort, 140, 32)?;
    }
    let grid = column(ui, right)?;
    ui.set_container_scroll(grid, false, true)?;
    ui.set_flex_grow(grid, 1.0)?;
    ui.set_container_gap(grid, 8)?;
    for row_index in 0..3 {
        let tile_row = row(ui, grid)?;
        ui.set_container_gap(tile_row, 8)?;
        for col in 0..4 {
            let idx = row_index * 4 + col;
            let source = GALLERY_SAMPLE_THUMBS[idx];
            image_widget(ui, tile_row, source, 148, 96)?;
        }
    }
    let status = child(
        ui,
        right,
        WidgetKind::Label,
        Some("Ready · 12 sample photos (matching standardized cross-platform gallery fixture)"),
    )?;
    ui.set_min_size(status, 0, 24)?;

    let inspector = column(ui, content)?;
    ui.set_size(inspector, 226, 620)?;
    ui.set_container_gap(inspector, 8)?;
    child(ui, inspector, WidgetKind::Label, Some("Inspector"))?;
    image_widget(ui, inspector, GALLERY_SAMPLE_THUMBS[0], 200, 150)?;
    child(ui, inspector, WidgetKind::Label, Some("sample-01.png"))?;
    child(
        ui,
        inspector,
        WidgetKind::Label,
        Some("2026-07-14 · 320 × 220 · 4.8 KB"),
    )?;
    child(ui, inspector, WidgetKind::Label, Some("Rating"))?;
    let rating = row(ui, inspector)?;
    ui.set_container_gap(rating, 4)?;
    ui.set_container_padding(inspector, 8)?;
    for label in ["★", "★", "★", "☆", "☆"] {
        let star = child(ui, rating, WidgetKind::Button, Some(label))?;
        ui.set_size(star, 32, 28)?;
    }
    checkbox_row(ui, inspector, "Favorite", true)?;
    child(
        ui,
        inspector,
        WidgetKind::Label,
        Some("12 photos · 3 favorites · 0 hidden"),
    )?;
    #[cfg(feature = "widgets-choice")]
    {
        let interval = child(
            ui,
            inspector,
            WidgetKind::ComboBox,
            Some("3 seconds|5 seconds|10 seconds"),
        )?;
        ui.set_size(interval, 200, 28)?;
        ui.set_selected_index(interval, 0)?;
    }
    #[cfg(not(feature = "widgets-choice"))]
    {
        let interval = child(ui, inspector, WidgetKind::Label, Some("3 seconds"))?;
        ui.set_size(interval, 200, 28)?;
    }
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
    #[cfg(feature = "widgets-containers")]
    let tabs = child(ui, root, WidgetKind::Tabs, None)?;
    #[cfg(not(feature = "widgets-containers"))]
    let tabs = child(ui, root, WidgetKind::Container, None)?;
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
    #[cfg(feature = "widgets-data")]
    ui.set_selected_index(themes, 0)?;
    let editor = column(ui, tabs)?;
    ui.set_container_padding(editor, 10)?;
    ui.set_container_gap(editor, 10)?;
    child(ui, editor, WidgetKind::Label, Some("Font size (pt)"))?;
    #[cfg(feature = "widgets-range")]
    {
        let font = child(ui, editor, WidgetKind::SpinBox, None)?;
        ui.set_range(font, 8, 32)?;
        ui.set_step(font, 1)?;
        ui.set_value(font, 14)?;
    }
    checkbox_row(ui, editor, "Wrap long lines", true)?;
    let advanced = column(ui, tabs)?;
    ui.set_container_padding(advanced, 10)?;
    ui.set_container_gap(advanced, 10)?;
    checkbox_row(ui, advanced, "Show advanced settings", false)?;
    #[cfg(feature = "widgets-containers")]
    {
        ui.set_tab_items(
            tabs,
            &[
                "General".to_owned(),
                "Editor".to_owned(),
                "Advanced".to_owned(),
            ],
        )?;
        ui.set_selected_index(tabs, 0)?;
    }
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

fn sqlite_is_tui<B: Backend>(ui: &Ui<B>) -> bool {
    lane_name(ui) == "TUI"
}

/// Header over the explorer body. The TUI 80×24 grid cannot fit the
/// desktop's two long labels, so that lane uses one compact line that
/// names the sample database in full.
fn sqlite_explorer_header<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<()> {
    let header = row(ui, parent)?;
    ui.set_min_size(header, 0, 36)?;
    if sqlite_is_tui(ui) {
        child(
            ui,
            header,
            WidgetKind::Label,
            Some("Northwind Outfitters (sample) · 6 tables, 168 rows"),
        )?;
    } else {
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
            Some("DB: 'Northwind Outfitters (sample)' (6 tables, 168 total rows)"),
        )?;
    }
    Ok(())
}

/// SQL pane chrome (label, editor, query buttons, page bar).
///
/// On the TUI lane the buttons wrap onto short rows and the labels are
/// abbreviated so a squeezed pane never mid-word-cuts a control (`CA`).
fn sqlite_sql_chrome<B: Backend>(
    ui: &mut Ui<B>,
    right: WidgetId,
    query_min_width: i32,
    show_page_bar: bool,
) -> GuiResult<()> {
    let compact = sqlite_is_tui(ui);
    child(
        ui,
        right,
        WidgetKind::Label,
        Some(if compact {
            "SQL (read-only):"
        } else {
            "SQL Query (Read-Only):"
        }),
    )?;
    let query = text_area(ui, right, Some("SELECT * FROM users;"))?;
    let _ = ui.set_monospace(query, true);
    ui.set_min_size(
        query,
        if compact { 160 } else { query_min_width },
        if compact { 16 } else { 70 },
    )?;

    if compact {
        // Two buttons per row, plus a lone IDs / page-label row, so a
        // ~18-cell ER-side pane still shows every control in full.
        let query_bar = row(ui, right)?;
        ui.set_container_gap(query_bar, 6)?;
        for (label, width) in [("Run", 40), ("Cancel", 64)] {
            let button = child(ui, query_bar, WidgetKind::Button, Some(label))?;
            ui.set_size(button, width, 16)?;
        }
        let sample_bar = row(ui, right)?;
        ui.set_container_gap(sample_bar, 6)?;
        for (label, width) in [("Clear", 56), ("Join", 48)] {
            let button = child(ui, sample_bar, WidgetKind::Button, Some(label))?;
            ui.set_size(button, width, 16)?;
        }
        let ids_bar = row(ui, right)?;
        ui.set_container_gap(ids_bar, 6)?;
        let ids = child(ui, ids_bar, WidgetKind::Button, Some("IDs"))?;
        ui.set_size(ids, 40, 16)?;
        // The ER view's 80x24 pane cannot also fit First/Prev/page/Next/Last
        // without burying the result rows under the chrome; hide the page
        // bar there so at least a couple of data rows stay visible.
        if show_page_bar {
            let page_bar = row(ui, right)?;
            ui.set_container_gap(page_bar, 6)?;
            for (label, width) in [("First", 56), ("Prev", 48)] {
                let button = child(ui, page_bar, WidgetKind::Button, Some(label))?;
                ui.set_size(button, width, 16)?;
            }
            let page_lbl = row(ui, right)?;
            child(ui, page_lbl, WidgetKind::Label, Some("1/3 (24)"))?;
            let page_bar2 = row(ui, right)?;
            ui.set_container_gap(page_bar2, 6)?;
            for (label, width) in [("Next", 48), ("Last", 48)] {
                let button = child(ui, page_bar2, WidgetKind::Button, Some(label))?;
                ui.set_size(button, width, 16)?;
            }
            let size_bar = row(ui, right)?;
            let size = child(ui, size_bar, WidgetKind::Button, Some("10"))?;
            ui.set_size(size, 32, 16)?;
        }
    } else {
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
        for (label, width) in [("First", 55), ("Prev", 65)] {
            let button = child(ui, page_bar, WidgetKind::Button, Some(label))?;
            ui.set_size(button, width, 26)?;
        }
        child(
            ui,
            page_bar,
            WidgetKind::Label,
            Some("Page 1 of 3 (24 rows)"),
        )?;
        for (label, width) in [("Next", 65), ("Last", 55), ("Size: 10", 85)] {
            let button = child(ui, page_bar, WidgetKind::Button, Some(label))?;
            ui.set_size(button, width, 26)?;
        }
    }
    Ok(())
}

/// `gui_sqlite_explorer` — the read-only browser with the users result set.
fn scene_sqlite_explorer<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_sqlite_explorer").unwrap(),
        Some((1100, 760)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            ("File", &[]),
            ("View", &[]),
            ("Query", &[]),
            ("Navigate", &[]),
            ("Help", &[]),
        ],
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 6)?;
    for label in ["Open Sample DB", "Refresh", "Schema", "Export"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 120, 30)?;
    }
    sqlite_explorer_header(ui, root)?;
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
    #[cfg(feature = "widgets-data")]
    {
        let tables = child(ui, left, WidgetKind::ListView, None)?;
        ui.set_data_list_items(
            tables,
            &[
                "users".to_owned(),
                "categories".to_owned(),
                "products".to_owned(),
                "orders".to_owned(),
                "order_items".to_owned(),
                "[tricky identifiers & logs]".to_owned(),
            ],
        )?;
        ui.set_position(tables, 0, 24)?;
        ui.set_size(tables, 240, 140)?;
        ui.set_selected_index(tables, 0)?;
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            left,
            WidgetKind::Label,
            Some("[ListView requires widgets-data feature]"),
        )?;
        ui.set_position(placeholder, 0, 24)?;
        ui.set_size(placeholder, 240, 140)?;
    }
    let modes = row(ui, left)?;
    ui.set_position(modes, 0, 170)?;
    ui.set_size(modes, 240, 28)?;
    ui.set_container_gap(modes, 6)?;
    for label in ["Schema Details", "ER Diagram"] {
        let button = child(ui, modes, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 115, 28)?;
    }
    let schema = text_area(ui, left, Some("Table: users\nColumns (6):\n  [0] id : INTEGER (PRIMARY KEY, NOT NULL)\n  [1] username : TEXT (NOT NULL)\n  [2] email : TEXT\n  [3] role : TEXT (customer)\n  [4] avatar : BLOB\n  [5] created_at : TEXT\nReferenced By:\n  orders.user_id -> id\nRow count: 24"),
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
    sqlite_sql_chrome(ui, right, 520, true)?;
    #[cfg(feature = "widgets-data")]
    {
        let grid = child(ui, right, WidgetKind::DataGrid, None)?;
        ui.set_min_size(grid, 640, 300)?;
        ui.set_flex_grow(grid, 1.0)?;
        // First result page of the desktop showcase database (Northwind
        // Outfitters, `examples/common/showcase_sqlite.rs`); the examples test
        // `showcase_sqlite_scene_parity` holds these literals to that dataset.
        let rows: Vec<Vec<String>> = [
            ["id", "username", "email", "role", "avatar", "created_at"],
            [
                "1",
                "Alice Johnson",
                "alice.johnson@example.com",
                "admin",
                "X'89504E4701'",
                "2026-01-01 08:00:00",
            ],
            [
                "2",
                "Bob Martinez",
                "bob.martinez@example.com",
                "member",
                "NULL",
                "2026-01-04 09:07:00",
            ],
            [
                "3",
                "田中 太郎",
                "taro.tanaka@example.jp",
                "member",
                "NULL",
                "2026-01-07 10:14:00",
            ],
            [
                "4",
                "Marie Curie",
                "NULL",
                "vip",
                "X'89504E4704'",
                "2026-01-10 11:21:00",
            ],
            [
                "5",
                "José García",
                "jose.garcia@example.es",
                "member",
                "NULL",
                "2026-01-13 12:28:00",
            ],
            [
                "6",
                "Priya Natarajan",
                "priya.n@example.in",
                "vip",
                "NULL",
                "2026-01-16 13:35:00",
            ],
            [
                "7",
                "Liam O'Connor",
                "liam.oconnor@example.ie",
                "member",
                "X'89504E4707'",
                "2026-01-19 14:42:00",
            ],
            [
                "8",
                "Sofia Rossi",
                "sofia.rossi@example.it",
                "member",
                "NULL",
                "2026-01-22 15:49:00",
            ],
            [
                "9",
                "Chen Wei",
                "chen.wei@example.cn",
                "support",
                "NULL",
                "2026-02-25 16:56:00",
            ],
            [
                "10",
                "Fatima Al-Sayed",
                "fatima.alsayed@example.ae",
                "member",
                "X'89504E470A'",
                "2026-02-28 17:03:00",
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
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            right,
            WidgetKind::Label,
            Some("[DataGrid requires widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 640, 300)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    child(
        ui,
        right,
        WidgetKind::Label,
        Some("24 rows returned · Read-only active"),
    )?;
    Ok(window)
}

/// Builds the pre-computed canvas scene for the Northwind showcase database ER diagram.
#[cfg(feature = "widgets-canvas")]
pub fn build_northwind_er_scene() -> CanvasScene {
    let mut scene = CanvasScene::new(457.0, 590.0);
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 0,
            y: 0,
            width: 457,
            height: 590,
        },
        fill: Some(Color::rgb(241, 244, 248)),
        stroke: Some(Color::rgb(213, 220, 229)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (28, 10),
        text: "ER Diagram".to_owned(),
        color: Color::rgb(31, 42, 55),
        size: 16,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (28, 32),
        text: "Northwind Outfitters (sample) · 6 tables · 4 relationships".to_owned(),
        color: Color::rgb(91, 103, 120),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (429, 348),
        to: (437, 348),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (437, 348),
        to: (437, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (437, 110),
        to: (429, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (180, 308),
        to: (198, 308),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (198, 308),
        to: (198, 239),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (198, 239),
        to: (20, 239),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 239),
        to: (20, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 110),
        to: (28, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (28, 486),
        to: (20, 486),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 486),
        to: (20, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 288),
        to: (28, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (180, 506),
        to: (204, 506),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (204, 506),
        to: (204, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (204, 288),
        to: (228, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 31,
            y: 79,
            width: 152,
            height: 148,
        },
        fill: Some(Color::rgb(217, 223, 231)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 76,
            width: 152,
            height: 148,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 76,
            width: 152,
            height: 24,
        },
        fill: Some(Color::rgb(62, 106, 158)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 76,
            width: 152,
            height: 148,
        },
        fill: None,
        stroke: Some(Color::rgb(184, 194, 207)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 82),
        text: "users".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 11,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 104),
        text: "PK".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 104),
        text: "id".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 104),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 120,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 124),
        text: "username".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 124),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 144),
        text: "email".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 144),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 160,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 164),
        text: "role".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 164),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 184),
        text: "avatar".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 184),
        text: "BLOB".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 200,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 204),
        text: "created_at".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 204),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 231,
            y: 79,
            width: 201,
            height: 88,
        },
        fill: Some(Color::rgb(217, 223, 231)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 76,
            width: 201,
            height: 88,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 76,
            width: 201,
            height: 24,
        },
        fill: Some(Color::rgb(60, 140, 124)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 76,
            width: 201,
            height: 88,
        },
        fill: None,
        stroke: Some(Color::rgb(184, 194, 207)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 82),
        text: "categories".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 11,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 104),
        text: "PK".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 104),
        text: "id".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (381, 104),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 229,
            y: 120,
            width: 199,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 124),
        text: "name".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 124),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 144),
        text: "description".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 144),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 231,
            y: 257,
            width: 201,
            height: 148,
        },
        fill: Some(Color::rgb(217, 223, 231)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 254,
            width: 201,
            height: 148,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 254,
            width: 201,
            height: 24,
        },
        fill: Some(Color::rgb(138, 92, 158)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 254,
            width: 201,
            height: 148,
        },
        fill: None,
        stroke: Some(Color::rgb(184, 194, 207)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 260),
        text: "products".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 11,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 282),
        text: "PK".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 282),
        text: "id".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (381, 282),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 229,
            y: 298,
            width: 199,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 302),
        text: "name".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 302),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 322),
        text: "sku".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 322),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 229,
            y: 338,
            width: 199,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 342),
        text: "FK".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 342),
        text: "category_id".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (381, 342),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 362),
        text: "price".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 362),
        text: "REAL".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 229,
            y: 378,
            width: 199,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 382),
        text: "stock_qty".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (381, 382),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 31,
            y: 257,
            width: 152,
            height: 128,
        },
        fill: Some(Color::rgb(217, 223, 231)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 254,
            width: 152,
            height: 128,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 254,
            width: 152,
            height: 24,
        },
        fill: Some(Color::rgb(176, 106, 59)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 254,
            width: 152,
            height: 128,
        },
        fill: None,
        stroke: Some(Color::rgb(184, 194, 207)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 260),
        text: "orders".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 11,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 282),
        text: "PK".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 282),
        text: "id".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 282),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 298,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 302),
        text: "FK".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 302),
        text: "user_id".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 302),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 322),
        text: "order_date".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 322),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 338,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 342),
        text: "total_amount".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 342),
        text: "REAL".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 362),
        text: "status".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 362),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 31,
            y: 435,
            width: 152,
            height: 128,
        },
        fill: Some(Color::rgb(217, 223, 231)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 432,
            width: 152,
            height: 128,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 432,
            width: 152,
            height: 24,
        },
        fill: Some(Color::rgb(90, 125, 58)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 28,
            y: 432,
            width: 152,
            height: 128,
        },
        fill: None,
        stroke: Some(Color::rgb(184, 194, 207)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 438),
        text: "order_items".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 11,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 460),
        text: "PK".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 460),
        text: "id".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 460),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 476,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 480),
        text: "FK".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 480),
        text: "order_id".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 480),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (36, 500),
        text: "FK".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 500),
        text: "product_id".to_owned(),
        color: Color::rgb(46, 111, 181),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 500),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 29,
            y: 516,
            width: 150,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 520),
        text: "quantity".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (132, 520),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (56, 540),
        text: "unit_price".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (149, 540),
        text: "REAL".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 231,
            y: 435,
            width: 201,
            height: 108,
        },
        fill: Some(Color::rgb(217, 223, 231)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 432,
            width: 201,
            height: 108,
        },
        fill: Some(Color::rgb(255, 255, 255)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 432,
            width: 201,
            height: 24,
        },
        fill: Some(Color::rgb(158, 75, 94)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 228,
            y: 432,
            width: 201,
            height: 108,
        },
        fill: None,
        stroke: Some(Color::rgb(184, 194, 207)),
        stroke_width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 438),
        text: "[tricky identifiers & logs]".to_owned(),
        color: Color::rgb(255, 255, 255),
        size: 11,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (236, 460),
        text: "PK".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 8,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 460),
        text: "id".to_owned(),
        color: Color::rgb(183, 121, 31),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (381, 460),
        text: "INTEGER".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 229,
            y: 476,
            width: 199,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 480),
        text: "[order tag]".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 480),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 500),
        text: "\"log message\"".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 500),
        text: "TEXT".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: 229,
            y: 516,
            width: 199,
            height: 20,
        },
        fill: Some(Color::rgb(246, 248, 251)),
        stroke: None,
        stroke_width: 0,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (256, 520),
        text: "`price (€)`".to_owned(),
        color: Color::rgb(43, 51, 64),
        size: 10,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (398, 520),
        text: "REAL".to_owned(),
        color: Color::rgb(138, 148, 163),
        size: 9,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (437, 105),
        to: (429, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (437, 115),
        to: (429, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (437, 348),
        to: (429, 343),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (437, 348),
        to: (429, 353),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 105),
        to: (28, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 115),
        to: (28, 110),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (188, 308),
        to: (180, 303),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (188, 308),
        to: (180, 313),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 283),
        to: (28, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 293),
        to: (28, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 486),
        to: (28, 481),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 486),
        to: (28, 491),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (220, 283),
        to: (228, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (220, 293),
        to: (228, 288),
        color: Color::rgb(92, 124, 163),
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (188, 506),
        to: (180, 501),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (188, 506),
        to: (180, 511),
        color: Color::rgb(92, 124, 163),
        width: 1,
    });
    scene
}

/// `gui_sqlite_explorer/er-diagram` — the SQLite database schema ER diagram scene.
fn scene_sqlite_explorer_er<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_sqlite_explorer/er-diagram").unwrap(),
        Some((1024, 700)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            ("File", &[]),
            ("View", &[]),
            ("Query", &[]),
            ("Navigate", &[]),
            ("Help", &[]),
        ],
    )?;
    ui.set_flex_grow(root, 1.0)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 6)?;
    for label in ["Open Sample DB", "Refresh", "Schema", "Export"] {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, 120, 30)?;
    }
    sqlite_explorer_header(ui, root)?;
    let split = row(ui, root)?;
    ui.set_flex_grow(split, 1.0)?;
    let left = column(ui, split)?;
    ui.set_size(left, 500, 540)?;
    ui.set_min_size(left, 460, 0)?;
    ui.set_flex_grow(left, 0.55)?;
    ui.set_container_gap(left, 6)?;

    let modes = row(ui, left)?;
    ui.set_size(modes, 280, 28)?;
    ui.set_container_gap(modes, 6)?;
    let btn_details = child(ui, modes, WidgetKind::Button, Some("Schema Details"))?;
    ui.set_size(btn_details, 135, 28)?;
    let btn_diagram = child(ui, modes, WidgetKind::Button, Some("● ER Diagram"))?;
    ui.set_size(btn_diagram, 135, 28)?;

    let er_scroll = child(ui, left, WidgetKind::Container, None)?;
    ui.set_container_scroll(er_scroll, true, true)?;
    ui.set_background_color(er_scroll, Color::rgb(241, 244, 248))?;
    ui.set_flex_grow(er_scroll, 1.0)?;
    ui.set_min_size(er_scroll, 460, 480)?;

    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = ui.create_with(WidgetKind::Canvas, |spec| {
            spec.size = Some((457, 590));
        })?;
        attach(ui, er_scroll, canvas)?;
        ui.set_min_size(canvas, 457, 590)?;
        ui.set_size(canvas, 457, 590)?;
        let scene = build_northwind_er_scene();
        ui.set_canvas_scene(canvas, &scene)?;
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let placeholder = child(
            ui,
            er_scroll,
            WidgetKind::Label,
            Some("[ER Diagram requires the widgets-canvas feature]"),
        )?;
        ui.set_min_size(placeholder, 457, 590)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }

    let right = column(ui, split)?;
    ui.set_min_size(right, if sqlite_is_tui(ui) { 168 } else { 480 }, 0)?;
    ui.set_flex_grow(right, 0.45)?;
    ui.set_container_gap(right, 6)?;
    sqlite_sql_chrome(ui, right, 480, !sqlite_is_tui(ui))?;
    #[cfg(feature = "widgets-data")]
    {
        let grid = child(ui, right, WidgetKind::DataGrid, None)?;
        ui.set_min_size(
            grid,
            if sqlite_is_tui(ui) { 168 } else { 480 },
            if sqlite_is_tui(ui) { 104 } else { 300 },
        )?;
        ui.set_flex_grow(grid, 1.0)?;
        let rows: Vec<Vec<String>> = [
            ["id", "username", "email", "role", "avatar", "created_at"],
            [
                "1",
                "Alice Johnson",
                "alice.johnson@example.com",
                "admin",
                "X'89504E4701'",
                "2026-01-01 08:00:00",
            ],
            [
                "2",
                "Bob Martinez",
                "bob.martinez@example.com",
                "member",
                "NULL",
                "2026-01-04 09:07:00",
            ],
            [
                "3",
                "田中 太郎",
                "taro.tanaka@example.jp",
                "member",
                "NULL",
                "2026-01-07 10:14:00",
            ],
        ]
        .iter()
        .map(|cells| cells.iter().map(|cell| (*cell).to_owned()).collect())
        .collect();
        ui.set_data_grid_rows(grid, &rows)?;
        // The ER canvas draws a bottom border on the last row of the split.
        // A one-cell spacer keeps the last result row inside the pane so it
        // does not sit on that frame line.
        if sqlite_is_tui(ui) {
            let spacer = child(ui, right, WidgetKind::Label, Some(""))?;
            ui.set_min_size(spacer, 0, 8)?;
            ui.set_size(spacer, 8, 8)?;
        }
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            right,
            WidgetKind::Label,
            Some("[DataGrid requires widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 480, 300)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    let footer = row(ui, root)?;
    ui.set_min_size(footer, 0, if sqlite_is_tui(ui) { 8 } else { 24 })?;
    child(
        ui,
        footer,
        WidgetKind::Label,
        Some("Viewing whole-database ER diagram in schema pane (6 tables, 4 relations)"),
    )?;
    Ok(window)
}

/// `gui_text_editor` — the README excerpt with the toolbar and status line.
fn scene_text_editor<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_text_editor").unwrap(), Some((960, 600)))?;
    menu_bar(ui, window, &[("File", &[]), ("Edit", &[])])?;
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
    let area = text_area(ui, root, Some(readme))?;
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
    menu_bar(ui, window, &[("File", &[])])?;
    ui.set_theme_mode(ThemeMode::Dark)?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 12)?;
    let header = row(ui, root)?;
    ui.set_min_size(header, 0, 36)?;
    ui.set_container_gap(header, 12)?;
    let title = child(ui, header, WidgetKind::Label, Some("Task Board"))?;
    ui.set_flex_grow(title, 1.0)?;
    ui.set_theme_override(title, ThemeOverride::FontSize(20.0))?;
    #[cfg(feature = "widgets-range")]
    {
        let progress = child(ui, header, WidgetKind::ProgressBar, None)?;
        ui.set_flex_grow(progress, 2.0)?;
        ui.set_value(progress, 25)?;
    }
    child(ui, header, WidgetKind::Label, Some("25%"))?;
    let add_row = row(ui, root)?;
    ui.set_min_size(add_row, 0, 36)?;
    ui.set_container_gap(add_row, 12)?;
    let input = text_input(ui, add_row, Some(""))?;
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
        // The desktop board titles each column with its task count
        // ("To Do · 2"); the shared scene matches it.
        let title = format!("{heading} · {}", tasks.len());
        let label = child(ui, column, WidgetKind::Label, Some(&title))?;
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
    let name = text_input(ui, details, Some("Jane Doe"))?;
    ui.set_min_size(name, 320, 28)?;
    child(ui, details, WidgetKind::Label, Some("Email"))?;
    let email = text_input(ui, details, Some("jane.doe@example.com"))?;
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
    #[cfg(feature = "widgets-containers")]
    let tabs = child(ui, root, WidgetKind::Tabs, None)?;
    #[cfg(not(feature = "widgets-containers"))]
    let tabs = child(ui, root, WidgetKind::Container, None)?;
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
    #[cfg(feature = "widgets-canvas")]
    {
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
        // pos is the top-left of the text. Centre "Welcome" in the 48 px
        // band (y=56..104) and "Continue" in the 40 px button (y=136..176).
        scene.primitives.push(CanvasPrimitive::Text {
            pos: (72, 69),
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
            pos: (104, 148),
            text: "Continue".to_owned(),
            color: Color::rgb(255, 255, 255),
            size: 16,
        });
        ui.set_canvas_scene(canvas, &scene)?;
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let placeholder = child(
            ui,
            viewport,
            WidgetKind::Label,
            Some("[WYSIWYG design canvas requires the widgets-canvas feature]"),
        )?;
        ui.set_min_size(placeholder, 480, 340)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    child(
        ui,
        center,
        WidgetKind::Label,
        Some("Select a node in the widget tree"),
    )?;
    let inspector_input = text_input(ui, center, Some(""))?;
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
    #[cfg(feature = "widgets-containers")]
    ui.set_tab_items(tabs, &["design.native-gui-design.json".to_owned()])?;
    let status = child(ui, root, WidgetKind::Label, Some("Ready"))?;
    ui.set_min_size(status, 0, 22)?;
    Ok(window)
}

fn scene_multi_widget<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_multi_widget").unwrap())?;
    ui.set_size(window, 640, 420)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let label = ui.create(WidgetKind::Label, Some("All abstract widgets"))?;
    let button = ui.create(WidgetKind::Button, Some("Button"))?;
    let text_area = create_text_area(ui, Some("Text area\nmultiline"))?;
    #[cfg(feature = "widgets-choice")]
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    #[cfg(feature = "widgets-choice")]
    let combo_box = ui.create(WidgetKind::ComboBox, None)?;
    #[cfg(feature = "widgets-range")]
    let progress_bar = ui.create(WidgetKind::ProgressBar, None)?;
    #[cfg(feature = "widgets-range")]
    ui.set_value(progress_bar, 50)?;
    ui.set_min_size(text_area, 420, 180)?;
    ui.set_flex_grow(text_area, 1.0)?;
    attach(ui, window, container)?;
    attach(ui, container, label)?;
    attach(ui, container, button)?;
    attach(ui, container, text_area)?;
    #[cfg(feature = "widgets-choice")]
    attach(ui, container, checkbox)?;
    #[cfg(feature = "widgets-choice")]
    attach(ui, container, combo_box)?;
    #[cfg(feature = "widgets-range")]
    attach(ui, container, progress_bar)?;
    #[cfg(feature = "widgets-choice")]
    ui.set_checked(checkbox, true)?;
    Ok(window)
}

// ---------------------------------------------------------------------------
// Demo-category scenes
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
    let name_input = text_input(ui, root, Some("Ada Lovelace"))?;
    ui.set_position(name_input, 150, 46)?;
    ui.set_min_size(name_input, 320, 26)?;

    let (subscribe_row, subscribe) = checkbox_row(ui, root, "Send release notes", true)?;
    ui.set_position(subscribe_row, 150, 80)?;
    ui.set_size(subscribe_row, 320, 24)?;
    let _ = subscribe;

    let volume_label = child(ui, root, WidgetKind::Label, Some("Volume"))?;
    ui.set_position(volume_label, 20, 116)?;
    ui.set_min_size(volume_label, 120, 20)?;
    #[cfg(feature = "widgets-range")]
    {
        let volume = child(ui, root, WidgetKind::Slider, None)?;
        ui.set_position(volume, 150, 112)?;
        ui.set_min_size(volume, 320, 30)?;
        ui.set_range(volume, 0, 100)?;
        ui.set_value(volume, 40)?;
    }

    let progress_label = child(ui, root, WidgetKind::Label, Some("Import progress"))?;
    ui.set_position(progress_label, 20, 152)?;
    ui.set_min_size(progress_label, 120, 20)?;
    #[cfg(feature = "widgets-range")]
    {
        let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
        ui.set_position(progress, 150, 150)?;
        ui.set_min_size(progress, 320, 22)?;
        ui.set_value(progress, 65)?;
    }

    let plan_label = child(ui, root, WidgetKind::Label, Some("Plan"))?;
    ui.set_position(plan_label, 20, 186)?;
    ui.set_min_size(plan_label, 120, 20)?;
    let plan = list(ui, root, &["Starter", "Team", "Enterprise"])?;
    ui.set_position(plan, 150, 184)?;
    ui.set_min_size(plan, 320, 78)?;
    #[cfg(feature = "widgets-data")]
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
    ui.set_min_size(readout, 860, 140)?;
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
fn artprov_tui_glyph(role: IconRole) -> char {
    let idx = IconRole::ALL
        .iter()
        .position(|item| *item == role)
        .expect("IconRole::ALL is exhaustive");
    char::from_u32(0xE000 + idx as u32).expect("U+E000..=U+E027 is a valid char")
}

/// Short whole labels that fit a 5-column TUI artprov grid at 80x24.
fn artprov_tui_label(role: IconRole) -> &'static str {
    match role {
        IconRole::New => "New",
        IconRole::Open => "Open",
        IconRole::Save => "Save",
        IconRole::Close => "Close",
        IconRole::Delete => "Delete",
        IconRole::Copy => "Copy",
        IconRole::Paste => "Paste",
        IconRole::Undo => "Undo",
        IconRole::Redo => "Redo",
        IconRole::Refresh => "Refresh",
        IconRole::Search => "Search",
        IconRole::Preferences => "Prefs",
        IconRole::Home => "Home",
        IconRole::Folder => "Folder",
        IconRole::File => "File",
        IconRole::Information => "Info",
        IconRole::Warning => "Warning",
        IconRole::Error => "Error",
        IconRole::Question => "Question",
        IconRole::Help => "Help",
        IconRole::Play => "Play",
        IconRole::Stop => "Stop",
        IconRole::NavigateBack => "Back",
        IconRole::NavigateForward => "Forward",
        IconRole::NavigateUp => "Up",
        IconRole::Application => "App",
        IconRole::FormatBold => "Bold",
        IconRole::FormatItalic => "Italic",
        IconRole::FormatStrikethrough => "Strike",
        IconRole::FormatCode => "Code",
        IconRole::FormatHeading => "Heading",
        IconRole::ListBulleted => "Bullets",
        IconRole::ListNumbered => "Numbers",
        IconRole::ListTask => "Tasks",
        IconRole::Quote => "Quote",
        IconRole::InsertLink => "Link",
        IconRole::InsertImage => "Image",
        IconRole::InsertTable => "Table",
        IconRole::InsertRule => "Rule",
        IconRole::ThemeToggle => "Theme",
    }
}

fn artprov_role_label(role: IconRole) -> &'static str {
    match role {
        IconRole::New => "New",
        IconRole::Open => "Open",
        IconRole::Save => "Save",
        IconRole::Close => "Close",
        IconRole::Delete => "Delete",
        IconRole::Copy => "Copy",
        IconRole::Paste => "Paste",
        IconRole::Undo => "Undo",
        IconRole::Redo => "Redo",
        IconRole::Refresh => "Refresh",
        IconRole::Search => "Search",
        IconRole::Preferences => "Preferences",
        IconRole::Home => "Home",
        IconRole::Folder => "Folder",
        IconRole::File => "File",
        IconRole::Information => "Information",
        IconRole::Warning => "Warning",
        IconRole::Error => "Error",
        IconRole::Question => "Question",
        IconRole::Help => "Help",
        IconRole::Play => "Play",
        IconRole::Stop => "Stop",
        IconRole::NavigateBack => "Navigate back",
        IconRole::NavigateForward => "Navigate forward",
        IconRole::NavigateUp => "Navigate up",
        IconRole::Application => "Application",
        IconRole::FormatBold => "Bold",
        IconRole::FormatItalic => "Italic",
        IconRole::FormatStrikethrough => "Strikethrough",
        IconRole::FormatCode => "Code",
        IconRole::FormatHeading => "Heading",
        IconRole::ListBulleted => "Bulleted list",
        IconRole::ListNumbered => "Numbered list",
        IconRole::ListTask => "Task list",
        IconRole::Quote => "Quote",
        IconRole::InsertLink => "Insert link",
        IconRole::InsertImage => "Insert image",
        IconRole::InsertTable => "Insert table",
        IconRole::InsertRule => "Insert rule",
        IconRole::ThemeToggle => "Theme toggle",
    }
}

fn scene_artprov<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    // 740 px tall so the window, including the status line, fits in the
    // 1280x800 Web capture viewport (the previous 880 px frame was clipped).
    let (window, root) = frame(ui, title_for("gui_artprov").unwrap(), Some((1120, 740)))?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    let is_tui = lane_name(ui) == "TUI";
    let heading = child(
        ui,
        root,
        WidgetKind::Label,
        Some(if is_tui {
            "Portable stock art: 40 roles, light theme"
        } else {
            "Portable stock art: 40 roles x 2 DPI variants x light/dark themes"
        }),
    )?;
    ui.set_min_size(heading, if is_tui { 0 } else { 1080 }, 22)?;
    let subtitle = child(
        ui,
        root,
        WidgetKind::Label,
        Some(&if is_tui {
            "TUI lane: font glyphs for each role (no OS stock-art provider).".to_owned()
        } else {
            format!(
                "{} lane: previews resolve from the portable icon vocabulary below (no OS stock-art provider on this lane).",
                lane_name(ui)
            )
        }),
    )?;
    ui.set_min_size(subtitle, if is_tui { 0 } else { 1080 }, 20)?;

    let theme_row = row(ui, root)?;
    ui.set_container_gap(theme_row, 10)?;
    let light_button = child(ui, theme_row, WidgetKind::Button, Some("Light theme"))?;
    ui.set_min_size(light_button, 120, 30)?;
    let dark_button = child(ui, theme_row, WidgetKind::Button, Some("Dark theme"))?;
    ui.set_min_size(dark_button, 120, 30)?;
    let mode = child(
        ui,
        theme_row,
        WidgetKind::Label,
        Some(if is_tui {
            "Mode: Light · 40 roles"
        } else {
            "Mode: Light · 40 preview roles · small 32 px / large 64 px"
        }),
    )?;
    ui.set_min_size(mode, if is_tui { 0 } else { 810 }, 20)?;

    let roles: &[&str] = &[
        "New",
        "Open",
        "Save",
        "Close",
        "Delete",
        "Copy",
        "Paste",
        "Undo",
        "Redo",
        "Refresh",
        "Search",
        "Preferences",
        "Home",
        "Folder",
        "File",
        "Information",
        "Warning",
        "Error",
        "Question",
        "Help",
        "Play",
        "Stop",
        "Navigate back",
        "Navigate forward",
        "Navigate up",
        "Application",
        "Bold",
        "Italic",
        "Strikethrough",
        "Code",
        "Heading",
        "Bulleted list",
        "Numbered list",
        "Task list",
        "Quote",
        "Insert link",
        "Insert image",
        "Insert table",
        "Insert rule",
        "Theme toggle",
    ];
    let glyphs: &[&str] = &[
        "N", "O", "S", "X", "D", "C", "P", "U", "R", "Y", "Q", ",", "H", "F", "I", "i", "!", "!",
        "?", "?", ">", "[]", "<", ">", "^", "A", "B", "I", "S", "</>", "H", "*", "1.", "[x]", "\"",
        "🔗", "🖼", "▦", "—", "☼",
    ];
    let grid = column(ui, root)?;
    ui.set_flex_grow(grid, 1.0)?;
    ui.set_container_gap(grid, 8)?;
    let use_portable_rasters = lane_name(ui) == "Web";
    if use_portable_rasters {
        // Letter stand-ins looked like missing icons (N, O, S, …). The Web
        // lane cannot read the BMP files the live example writes, so embed
        // the portable provider's rasters as data URIs.
        let background = Color::rgb(255, 255, 255);
        // Six columns give ~170 px cells, enough for "Navigate forward"
        // to render in full (the previous 8-column 126 px cells truncated it).
        for chunk in IconRole::ALL.chunks(6) {
            let line = row(ui, grid)?;
            ui.set_container_gap(line, 8)?;
            ui.set_min_size(line, 0, 58)?;
            for role in chunk {
                let name = artprov_role_label(*role);
                let cell = column(ui, line)?;
                ui.set_size(cell, 170, 58)?;
                ui.set_container_gap(cell, 2)?;
                let icon = render_stock_icon(*role, IconSize::Small, ThemeMode::Light, 2);
                let source = format!(
                    "data:image/bmp;base64,{}",
                    base64_encode(&icon.to_bmp(background))
                );
                let image = image_widget(ui, cell, &source, 32, 32)?;
                let _ = ui.set_accessible_name(image, name);
                let label = child(ui, cell, WidgetKind::Label, Some(name))?;
                ui.set_min_size(label, 164, 18)?;
            }
        }
    } else if lane_name(ui) == "TUI" {
        // Letter stand-ins (N, O, S, …) and emoji that the 5x7 font cannot
        // paint looked like missing icons. Use pictograms the TUI font
        // defines (U+E000..) plus short whole labels in five columns so the
        // 80x24 capture stays readable.
        // One text cell per role (glyph + short label) so all 40 roles
        // fit in 80x24: five columns by eight rows, plus the chrome.
        for chunk in IconRole::ALL.chunks(5) {
            let line = row(ui, grid)?;
            ui.set_container_gap(line, 2)?;
            ui.set_min_size(line, 0, 16)?;
            for role in chunk {
                let cell_text =
                    format!("{} {}", artprov_tui_glyph(*role), artprov_tui_label(*role));
                let cell = child(ui, line, WidgetKind::Label, Some(&cell_text))?;
                ui.set_min_size(cell, 120, 16)?;
                ui.set_flex_grow(cell, 1.0)?;
            }
        }
    } else {
        for chunk in roles.chunks(8).zip(glyphs.chunks(8)) {
            let (names, icons) = chunk;
            let line = row(ui, grid)?;
            ui.set_container_gap(line, 8)?;
            ui.set_min_size(line, 0, 48)?;
            for (name, icon) in names.iter().zip(icons.iter()) {
                let cell = column(ui, line)?;
                ui.set_size(cell, 126, 48)?;
                ui.set_container_gap(cell, 2)?;
                let glyph = child(ui, cell, WidgetKind::Label, Some(icon))?;
                ui.set_min_size(glyph, 24, 22)?;
                let label = child(ui, cell, WidgetKind::Label, Some(name))?;
                ui.set_min_size(label, 120, 18)?;
            }
        }
    }

    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some(&if is_tui {
            "Resolved 40 preview roles · TUI font glyphs".to_owned()
        } else {
            format!(
                "Resolved 40 preview roles for the light theme · inline previews on the {} lane",
                lane_name(ui)
            )
        }),
    )?;
    ui.set_min_size(status, if is_tui { 0 } else { 1080 }, 20)?;
    Ok(window)
}

/// `gui_background_tasks` — worker jobs posted through `UiProxy`.
fn scene_background_tasks<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_background_tasks").unwrap(),
        Some((760, 470)),
    )?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    let intro = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Workers post commands through UiProxy; the UI thread drains them while it waits for events."),
    )?;
    ui.set_min_size(intro, 0, 40)?;

    let body = row(ui, root)?;
    ui.set_flex_grow(body, 1.0)?;
    ui.set_container_gap(body, 16)?;
    let jobs = list(
        ui,
        body,
        &[
            "Index 24,000 files",
            "Scan 120 MB archive",
            "Render 640 tiles",
        ],
    )?;
    ui.set_min_size(jobs, 280, 200)?;
    ui.set_flex_grow(jobs, 1.0)?;
    #[cfg(feature = "widgets-data")]
    ui.set_selected_index(jobs, 0)?;

    let side = column(ui, body)?;
    ui.set_min_size(side, 280, 200)?;
    ui.set_container_gap(side, 8)?;
    let status = child(ui, side, WidgetKind::Label, Some("idle"))?;
    ui.set_min_size(status, 0, 24)?;
    #[cfg(feature = "widgets-range")]
    {
        let progress = child(ui, side, WidgetKind::ProgressBar, None)?;
        ui.set_min_size(progress, 0, 24)?;
        ui.set_value(progress, 0)?;
    }

    let actions = row(ui, side)?;
    ui.set_container_gap(actions, 8)?;
    let start = child(ui, actions, WidgetKind::Button, Some("Start"))?;
    ui.set_min_size(start, 120, 32)?;
    let cancel = child(ui, actions, WidgetKind::Button, Some("Cancel"))?;
    ui.set_min_size(cancel, 120, 32)?;
    ui.set_enabled(cancel, false)?;

    let history = list(ui, side, &["Run history"])?;
    ui.set_min_size(history, 0, 80)?;
    ui.set_flex_grow(history, 1.0)?;

    let log = text_area(ui, root, Some("Select a job and press Start."))?;
    ui.set_min_size(log, 0, 80)?;
    ui.set_flex_grow(log, 0.4)?;
    Ok(window)
}

/// `gui_calendar_planner` — the empty planner for the default date.
fn scene_calendar_planner<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_calendar_planner").unwrap(),
        Some((640, 520)),
    )?;
    menu_bar(ui, window, &[("File", &[]), ("Edit", &[]), ("Help", &[])])?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;

    let top = row(ui, root)?;
    ui.set_container_gap(top, 8)?;
    #[cfg(feature = "widgets-pickers")]
    {
        let date = child(ui, top, WidgetKind::DatePicker, None)?;
        ui.set_size(date, 160, 28)?;
        ui.set_min_size(date, 160, 28)?;
        ui.set_date_value(date, "2026-09-15")?;
    }
    #[cfg(not(feature = "widgets-pickers"))]
    {
        let date = text_input(ui, top, Some("2026-09-15"))?;
        ui.set_size(date, 160, 28)?;
        ui.set_min_size(date, 160, 28)?;
    }
    let title = text_input(ui, top, Some("Appointment title"))?;
    ui.set_min_size(title, 280, 28)?;
    ui.set_flex_grow(title, 1.0)?;

    let notes = text_input(ui, root, Some("Notes"))?;
    ui.set_min_size(notes, 0, 28)?;

    let rows = list(ui, root, &[])?;
    ui.set_min_size(rows, 0, 160)?;
    ui.set_flex_grow(rows, 1.0)?;

    let actions = row(ui, root)?;
    ui.set_container_gap(actions, 8)?;
    let add = child(ui, actions, WidgetKind::Button, Some("Add or update"))?;
    ui.set_size(add, 140, 32)?;
    let delete = child(ui, actions, WidgetKind::Button, Some("Delete selected"))?;
    ui.set_size(delete, 140, 32)?;
    ui.set_enabled(delete, false)?;
    let save = child(ui, actions, WidgetKind::Button, Some("Save"))?;
    ui.set_size(save, 80, 32)?;
    let import = child(ui, actions, WidgetKind::Button, Some("Import ICS"))?;
    ui.set_size(import, 110, 32)?;
    let export = child(ui, actions, WidgetKind::Button, Some("Export ICS"))?;
    ui.set_size(export, 110, 32)?;

    let footer = row(ui, root)?;
    ui.set_container_gap(footer, 8)?;
    let time = text_input(ui, footer, Some("09:30"))?;
    ui.set_size(time, 160, 28)?;
    ui.set_min_size(time, 160, 28)?;
    let _ = ui.set_placeholder_text(time, "HH:MM or all day");
    let status = child(ui, footer, WidgetKind::Label, Some("No appointments today"))?;
    ui.set_min_size(status, 200, 28)?;
    ui.set_flex_grow(status, 1.0)?;
    Ok(window)
}

/// `gui_declarative_demo` — the declarative counter surface.
fn scene_declarative_demo<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_declarative_demo").unwrap(),
        Some((600, 300)),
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
    let area = text_area(ui, root, Some(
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
    let url_input = text_input(ui, url_row, Some("http://127.0.0.1:8080/payload-1.bin"))?;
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
    #[cfg(feature = "widgets-range")]
    {
        let progress = child(ui, root, WidgetKind::ProgressBar, None)?;
        ui.set_min_size(progress, 0, 22)?;
        ui.set_value(progress, 0)?;
    }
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
    let paste = child(ui, buttons, WidgetKind::Button, Some("Paste URL"))?;
    ui.set_size(paste, 110, 28)?;
    let open = child(ui, buttons, WidgetKind::Button, Some("Open completed"))?;
    ui.set_size(open, 140, 28)?;
    let reveal = child(ui, buttons, WidgetKind::Button, Some("Reveal completed"))?;
    ui.set_size(reveal, 150, 28)?;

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
        Some((620, 340)),
    )?;
    ui.set_container_padding(root, 18)?;
    ui.set_container_gap(root, 12)?;
    let input = text_area(ui, root, Some("type here\nsecond line"))?;
    ui.set_flex_grow(input, 1.0)?;
    let controls = row(ui, root)?;
    let button = child(ui, controls, WidgetKind::Button, Some("Click me"))?;
    ui.set_size(button, 110, 32)?;
    #[cfg(feature = "widgets-choice")]
    {
        let checkbox = child(ui, controls, WidgetKind::Checkbox, Some("Enable"))?;
        ui.set_size(checkbox, 140, 32)?;
        let combo = child(ui, controls, WidgetKind::ComboBox, Some("Alpha|Beta|Gamma"))?;
        ui.set_size(combo, 220, 32)?;
    }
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
    let log = text_area(ui, root, Some("12:01:04  created  notes.txt\n12:01:06  modified  notes.txt\n12:01:09  created  draft.md"))?;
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
    let reveal = child(ui, buttons, WidgetKind::Button, Some("Reveal folder"))?;
    ui.set_size(reveal, 140, 30)?;
    child(ui, root, WidgetKind::Label, Some("Watching · 3 events"))?;
    Ok(window)
}

/// `gui_form_validation` — the two-error registration form.
fn scene_form_validation<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_form_validation").unwrap(),
        Some((640, 360)),
    )?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("[!] Error: Please correct 2 highlighted issues before submitting."),
    )?;
    child(ui, root, WidgetKind::Label, Some("User Name: *"))?;
    text_input(ui, root, Some("usr"))?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("x Name must be at least 4 characters long"),
    )?;
    child(ui, root, WidgetKind::Label, Some("Email Address: *"))?;
    text_input(ui, root, Some("developer@"))?;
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
    let speed_label = child(ui, controls, WidgetKind::Label, Some("Speed:"))?;
    ui.set_min_size(speed_label, 56, 24)?;
    #[cfg(feature = "widgets-range")]
    {
        let speed = child(ui, controls, WidgetKind::SpinBox, None)?;
        ui.set_range(speed, 1, 10)?;
        ui.set_step(speed, 1)?;
        ui.set_value(speed, 1)?;
        ui.set_size(speed, 70, 24)?;
    }
    // The Web backend has no Vulkan/Metal surface; its diagnostic policy
    // mounts the shared labeled `VulkanCanvas — unsupported on Web lane`
    // placeholder (contract §8.3) rather than a fake viewport.
    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = child(ui, root, WidgetKind::VulkanCanvas, None)?;
        ui.set_min_size(canvas, 900, 500)?;
        ui.set_flex_grow(canvas, 1.0)?;
        let _ = ui.draw_demo_cube(canvas);
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let placeholder = child(
            ui,
            root,
            WidgetKind::Label,
            Some("[GPU canvas requires the widgets-canvas feature]"),
        )?;
        ui.set_min_size(placeholder, 900, 500)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    // Do not paint a dark surface behind the placeholder: the shared
    // placeholder owns its own light, labeled frame and the capability title
    // must stay legible against it (contract §8.1).
    Ok(window)
}

/// `gui_keyboard` — the key/IME inspector with its initial empty log.
fn scene_keyboard<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_keyboard").unwrap(), Some((1180, 800)))?;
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
    let input = text_input(ui, root, Some(""))?;
    ui.set_position(input, 130, 50)?;
    ui.set_size(input, 440, 26)?;
    #[cfg(feature = "widgets-text")]
    ui.set_placeholder_text(input, "Type message here...")?;
    let clear = child(ui, root, WidgetKind::Button, Some("Clear log"))?;
    ui.set_position(clear, 600, 48)?;
    ui.set_size(clear, 170, 30)?;
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Focused: Message · 1 stroke"),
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
        Some("KeyDown 1 · Char 1 · KeyUp 1 · Composition 0"),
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
    let log = list(
        ui,
        root,
        &[
            "Focus       Message (focused)",
            "KeyDown     key=KeyH",
            "Char        \"h\"",
            "KeyUp       key=KeyH",
        ],
    )?;
    ui.set_position(log, 20, 198)?;
    ui.set_size(log, 760, 110)?;
    ui.set_min_size(log, 760, 110)?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(245, 248, 252))?;
    let detail = text_area(ui, root, Some(
            "Resizable event detail panel\nType in the message field: the compact list above keeps the newest events, while this flexible pane proves the keyboard demo owns the extra window space.",
        ),
    )?;
    ui.set_position(detail, 20, 318)?;
    ui.set_size(detail, 760, 100)?;
    ui.set_min_size(detail, 760, 100)?;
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
    let (window, root) = frame(ui, title_for("gui_menu_example").unwrap(), Some((540, 320)))?;
    menu_bar(
        ui,
        window,
        &[
            (
                "Help",
                &[
                    ("About", Some("Ctrl+A")),
                    ("Help Topics", Some("Ctrl+Shift+H")),
                ],
            ),
            ("File", &[("Quit", Some("Ctrl+Q"))]),
        ],
    )?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 6)?;
    let area = text_area(ui, root, Some(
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

/// `gui_multi_select_dropdown` — composite search-and-select multi-select dropdown.
fn scene_multi_select_dropdown<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_multi_select_dropdown").unwrap(),
        Some((440, 480)),
    )?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;

    let title = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Select Programming Languages:"),
    )?;
    ui.set_size(title, 400, 20)?;

    // 1. Primary input row
    let input_row = row(ui, root)?;
    ui.set_container_gap(input_row, 4)?;
    let search_input = text_input(ui, input_row, Some(""))?;
    #[cfg(feature = "widgets-text")]
    ui.set_placeholder_text(search_input, "Type options (e.g. Zig, Go)...")?;
    ui.set_size(search_input, 280, 28)?;
    ui.set_flex_grow(search_input, 1.0)?;

    let button = child(ui, input_row, WidgetKind::Button, Some(" (2 selected)  ▼ "))?;
    ui.set_size(button, 120, 28)?;

    // 2. Options popover panel
    let popup = column(ui, root)?;
    ui.set_container_padding(popup, 6)?;
    ui.set_container_gap(popup, 4)?;
    ui.set_background_color(popup, Color::rgb(248, 249, 250))?;

    // 2a. Header
    let header_lbl = child(
        ui,
        popup,
        WidgetKind::Label,
        Some("Search and Select: Options"),
    )?;
    ui.set_size(header_lbl, 380, 18)?;

    // 2b. Search row
    let search_row = row(ui, popup)?;
    ui.set_container_gap(search_row, 4)?;
    let find_lbl = child(ui, search_row, WidgetKind::Label, Some("Find:"))?;
    ui.set_size(find_lbl, 40, 24)?;
    let filter_input = text_input(ui, search_row, Some(""))?;
    #[cfg(feature = "widgets-text")]
    ui.set_placeholder_text(filter_input, "Type to filter list...")?;
    ui.set_size(filter_input, 260, 24)?;
    ui.set_flex_grow(filter_input, 1.0)?;
    let reset_btn = child(ui, search_row, WidgetKind::Button, Some("Reset"))?;
    ui.set_size(reset_btn, 60, 24)?;

    // 2c. Actions row
    let actions_row = row(ui, popup)?;
    ui.set_container_gap(actions_row, 6)?;
    let select_all = child(ui, actions_row, WidgetKind::Button, Some("Select All"))?;
    ui.set_size(select_all, 85, 24)?;
    let select_none = child(ui, actions_row, WidgetKind::Button, Some("Select None"))?;
    ui.set_size(select_none, 95, 24)?;
    let count_lbl = child(
        ui,
        actions_row,
        WidgetKind::Label,
        Some("(2 of 6 selected)"),
    )?;
    ui.set_size(count_lbl, 140, 20)?;

    // 2d. Options list
    let options = [
        ("Rust", true),
        ("TypeScript", false),
        ("Python", true),
        ("Go", false),
        ("C++", false),
        ("Zig", false),
    ];
    let options_box = column(ui, popup)?;
    ui.set_container_gap(options_box, 2)?;
    for (name, checked) in options {
        let (_, cb) = checkbox_row(ui, options_box, name, checked)?;
        let _ = cb;
    }

    // 2e. Footer
    let footer_row = row(ui, popup)?;
    ui.set_container_gap(footer_row, 6)?;
    let apply_btn = child(ui, footer_row, WidgetKind::Button, Some("Apply"))?;
    ui.set_size(apply_btn, 70, 26)?;
    let cancel_btn = child(ui, footer_row, WidgetKind::Button, Some("Cancel"))?;
    ui.set_size(cancel_btn, 70, 26)?;

    // 3. Status
    let status_label = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Current selection: Rust, Python"),
    )?;
    ui.set_size(status_label, 400, 20)?;

    Ok(window)
}

/// `gui_multi_state_tabs` — the advanced-diagnostics tab.
fn scene_multi_state_tabs<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(
        ui,
        title_for("gui_multi_state_tabs").unwrap(),
        Some((560, 340)),
    )?;
    #[cfg(feature = "widgets-containers")]
    let tabs = child(ui, root, WidgetKind::Tabs, None)?;
    #[cfg(not(feature = "widgets-containers"))]
    let tabs = child(ui, root, WidgetKind::Container, None)?;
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
    #[cfg(feature = "widgets-range")]
    {
        let slider = child(ui, advanced, WidgetKind::Slider, None)?;
        ui.set_range(slider, 64, 2048)?;
        ui.set_value(slider, 512)?;
    }
    #[cfg(feature = "widgets-containers")]
    {
        ui.set_tab_items(
            tabs,
            &[
                "General".to_owned(),
                "Network & Proxy".to_owned(),
                "Advanced Diagnostics (Active)".to_owned(),
            ],
        )?;
        ui.set_selected_index(tabs, 2)?;
    }
    Ok(window)
}

/// `gui_spreadsheet` — the sample invoice sheet from `spreadsheet_core`.
fn scene_spreadsheet<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    // Web needs a little more than the 720 px live-example width: three
    // 120 px toolbar buttons plus gaps left the hint clipped to
    // "Ctrl+C …" in the 720 px window box. TUI is constrained to 80x24
    // regardless of this size.
    let size = if lane_name(ui) == "Web" {
        (840, 420)
    } else {
        (720, 420)
    };
    let (window, root) = frame(ui, title_for("gui_spreadsheet").unwrap(), Some(size))?;
    menu_bar(ui, window, &[("File", &[]), ("Edit", &[]), ("Help", &[])])?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 10)?;
    let toolbar = row(ui, root)?;
    ui.set_container_gap(toolbar, 12)?;
    // Match the live example: Open/Save/Copy share a 120x30 size so the
    // shorter hint can flex-grow into the leftover toolbar space. The TUI
    // 80x24 pane cannot fit three 120 px labels beside the hint, so that
    // lane uses short whole words at a width that still reads in full.
    let buttons: &[(&str, i32)] = if lane_name(ui) == "TUI" {
        &[("Open", 48), ("Save", 48), ("Copy", 48)]
    } else {
        &[("Open CSV", 120), ("Save CSV", 120), ("Copy cells", 120)]
    };
    for (label, width) in buttons {
        let button = child(ui, toolbar, WidgetKind::Button, Some(label))?;
        ui.set_size(button, *width, 30)?;
        ui.set_min_size(button, *width, 30)?;
    }
    let hint = child(
        ui,
        toolbar,
        WidgetKind::Label,
        Some("Drag or Shift-click to select; Ctrl+C copies"),
    )?;
    ui.set_min_size(hint, 0, 30)?;
    ui.set_flex_grow(hint, 1.0)?;
    #[cfg(feature = "widgets-data")]
    {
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
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            root,
            WidgetKind::Label,
            Some("[DataGrid requires widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 688, 286)?;
        ui.set_flex_grow(placeholder, 1.0)?;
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
    // The desktop example places its form on a 140 px label column with the
    // button pairs side by side. The shared scenes lay out as a flex column,
    // so stacking every control (the old scene) overflowed the 580 px window
    // and the crowded column overprinted the Plan list. Rows keep the
    // desktop arrangement and fit.
    const INDENT: i32 = 120;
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
    ui.set_min_size(heading, 0, 20)?;
    let labelled = |ui: &mut Ui<B>, text: &str| -> GuiResult<WidgetId> {
        let line = row(ui, root)?;
        ui.set_container_gap(line, 20)?;
        let label = child(ui, line, WidgetKind::Label, Some(text))?;
        ui.set_size(label, INDENT - 20, 20)?;
        Ok(line)
    };
    let indented = |ui: &mut Ui<B>| -> GuiResult<WidgetId> {
        let line = row(ui, root)?;
        ui.set_container_gap(line, 8)?;
        let spacer = child(ui, line, WidgetKind::Container, None)?;
        ui.set_size(spacer, INDENT - 8, 1)?;
        Ok(line)
    };
    let name_row = labelled(ui, "Full name")?;
    let name = text_input(ui, name_row, Some("Ada Lovelace"))?;
    ui.set_size(name, 280, 26)?;
    let email_row = labelled(ui, "Email")?;
    let email = text_input(ui, email_row, Some("ada@example.com"))?;
    ui.set_size(email, 280, 26)?;
    let notes_row = indented(ui)?;
    checkbox_row(ui, notes_row, "Send release notes", true)?;
    let legacy_line = indented(ui)?;
    let (_, legacy) = checkbox_row(ui, legacy_line, "Legacy renderer (disabled)", false)?;
    ui.set_enabled(legacy, false)?;
    let plan_row = labelled(ui, "Plan")?;
    // Three rows stay visible when the 80x24 TUI frame compresses the form.
    ui.set_min_size(plan_row, 0, 52)?;
    let plan = list(ui, plan_row, &["Starter", "Team", "Enterprise"])?;
    ui.set_size(plan, 280, 76)?;
    ui.set_min_size(plan, 280, 52)?;
    #[cfg(feature = "widgets-data")]
    ui.set_selected_index(plan, 1)?;
    let actions = indented(ui)?;
    let delete = child(
        ui,
        actions,
        WidgetKind::Button,
        Some("Delete (non-focusable)"),
    )?;
    ui.set_size(delete, 200, 30)?;
    // Focusability is semantic only; the Web lane has no focusable setter,
    // so a typed refusal here must not fail the whole scene.
    let _ = ui.set_focusable(delete, false);
    let save = child(ui, actions, WidgetKind::Button, Some("Save"))?;
    ui.set_size(save, 200, 30)?;
    let notes_line = indented(ui)?;
    let notes = child(
        ui,
        notes_line,
        WidgetKind::Label,
        Some("Notes: labels are decorative · focus never lands here."),
    )?;
    ui.set_min_size(notes, 0, 20)?;
    let nav = indented(ui)?;
    let next = child(ui, nav, WidgetKind::Button, Some("Focus next (Tab)"))?;
    ui.set_size(next, 180, 30)?;
    let _ = ui.set_focusable(next, false);
    let prev = child(ui, nav, WidgetKind::Button, Some("Focus previous"))?;
    ui.set_size(prev, 180, 30)?;
    let _ = ui.set_focusable(prev, false);
    let status = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Focused: none — press Tab or use the buttons below"),
    )?;
    ui.set_min_size(status, 0, 20)?;
    let order = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Order: Full name → Email → Send release notes → Plan → Save"),
    )?;
    ui.set_min_size(order, 0, 20)?;
    let log_heading = child(ui, root, WidgetKind::Label, Some("Focus event log"))?;
    ui.set_min_size(log_heading, 0, 20)?;
    let log = list(ui, root, &["(focus events appear here)"])?;
    ui.set_min_size(log, 0, 44)?;
    ui.set_flex_grow(log, 1.0)?;
    ui.set_background_color(log, Color::rgb(0xFF, 0xFF, 0xFF))?;
    // Focusability is semantic only; the Web lane has no focusable setter,
    // so a typed refusal here must not fail the whole scene.
    let _ = ui.set_focusable(log, false);
    Ok(window)
}

/// `gui_tray_icon` — the tray lifecycle surface plus the Web lane's labeled
/// tray note (contract §8.2).
fn scene_tray_icon<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, root) = frame(ui, title_for("gui_tray_icon").unwrap(), Some((1080, 400)))?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 12)?;
    child(
        ui,
        root,
        WidgetKind::Label,
        Some("Native System Tray & Notification Area Service"),
    )?;
    let tray_desc = child(
        ui,
        root,
        WidgetKind::Label,
        Some("Demonstrates portable tray icon lifecycle, tooltip dynamic updates, context menu activation, and minimize-to-tray window management."),
    )?;
    ui.set_min_size(tray_desc, 1040, 24)?;
    let status = child(ui, root, WidgetKind::Label, Some("Status: Initializing..."))?;
    ui.set_min_size(status, 1040, 24)?;
    let buttons = row(ui, root)?;
    ui.set_container_gap(buttons, 10)?;
    let tip = child(ui, buttons, WidgetKind::Button, Some("Update Tooltip (+1)"))?;
    ui.set_size(tip, 200, 32)?;
    let vis = child(ui, buttons, WidgetKind::Button, Some("Toggle Visibility"))?;
    ui.set_size(vis, 180, 32)?;
    let buttons2 = row(ui, root)?;
    ui.set_container_gap(buttons2, 10)?;
    let hide = child(
        ui,
        buttons2,
        WidgetKind::Button,
        Some("Hide Window (To Tray)"),
    )?;
    ui.set_size(hide, 220, 32)?;
    let exit = child(ui, buttons2, WidgetKind::Button, Some("Exit"))?;
    ui.set_size(exit, 100, 32)?;

    match ui.create_tray_icon("Native GUI Background Service (Ready)") {
        Ok(_) => {
            let lane = lane_name(ui);
            let text = if ui.backend().backend_name() == "web" {
                format!("Status: Tray icon rendered as the labeled {lane} lane placeholder note (no browser notification area).")
            } else if ui.backend().backend_name() == "tui" {
                format!("Status: Tray icon requested; the {lane} lane shows a labeled placeholder (no OS notification area).")
            } else {
                "Status: Tray icon active. Right-click tray for context menu.".to_owned()
            };
            ui.set_text(status, &text)?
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
// Widget-category scenes (batch A)
// ---------------------------------------------------------------------------

fn scene_dialog_confirm<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_dialog_confirm").unwrap())?;
    ui.set_size(window, 640, 160)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_padding(container, 16)?;
    ui.set_container_gap(container, 16)?;
    ui.set_flex_grow(container, 1.0)?;
    let prompt = ui.create(
        WidgetKind::Label,
        Some("Do you want to save changes to 'annual_report_2026.csv' before exiting?"),
    )?;
    let button_bar = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(button_bar, ContainerDirection::Horizontal)?;
    ui.set_container_gap(button_bar, 8)?;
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

fn scene_alert_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    #[cfg(feature = "widgets-containers")]
    use native_gui_core::AlertLevel;
    let (window, container) = frame(
        ui,
        title_for("gui_widget_alert_dialog").unwrap(),
        // Same window size as the desktop example.
        Some((480, 240)),
    )?;
    ui.set_container_gap(container, 10)?;
    #[cfg(feature = "widgets-containers")]
    {
        let info = ui.create(WidgetKind::AlertDialog, Some("This is an info message"))?;
        let warning = ui.create(WidgetKind::AlertDialog, Some("This is a warning message"))?;
        let error = ui.create(WidgetKind::AlertDialog, Some("This is an error message"))?;
        ui.set_alert_level(info, AlertLevel::Info)?;
        ui.set_alert_level(warning, AlertLevel::Warning)?;
        ui.set_alert_level(error, AlertLevel::Error)?;
        attach(ui, container, info)?;
        attach(ui, container, warning)?;
        attach(ui, container, error)?;
    }
    #[cfg(not(feature = "widgets-containers"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[AlertDialog widget requires the widgets-containers feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_background_colors<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_background_colors").unwrap(),
        Some((420, 380)),
    )?;
    let label = ui.create(WidgetKind::Label, Some("Label"))?;
    let button = ui.create(WidgetKind::Button, Some("Button"))?;
    let text_area = create_text_area(ui, Some("Text area\nmultiline"))?;
    #[cfg(feature = "widgets-choice")]
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    #[cfg(feature = "widgets-choice")]
    let combo = ui.create(WidgetKind::ComboBox, Some("Red|Green|Blue"))?;
    #[cfg(feature = "widgets-range")]
    let progress = ui.create(WidgetKind::ProgressBar, Some("65"))?;
    #[cfg(feature = "widgets-range")]
    ui.set_value(progress, 65)?;
    ui.set_container_padding(container, 16)?;
    ui.set_container_gap(container, 8)?;
    attach(ui, container, label)?;
    attach(ui, container, button)?;
    attach(ui, container, text_area)?;
    #[cfg(feature = "widgets-choice")]
    attach(ui, container, checkbox)?;
    #[cfg(feature = "widgets-choice")]
    attach(ui, container, combo)?;
    #[cfg(feature = "widgets-range")]
    attach(ui, container, progress)?;
    ui.set_min_size(text_area, 360, 140)?;
    ui.set_flex_grow(text_area, 1.0)?;
    ui.set_background_color(window, Color::rgb(28, 30, 36))?;
    ui.set_background_color(container, Color::rgb(40, 44, 52))?;
    ui.set_background_color(label, Color::rgb(54, 78, 111))?;
    ui.set_background_color(button, Color::rgb(60, 122, 91))?;
    ui.set_background_color(text_area, Color::rgb(92, 72, 145))?;
    #[cfg(feature = "widgets-choice")]
    ui.set_background_color(checkbox, Color::rgb(140, 88, 58))?;
    #[cfg(feature = "widgets-choice")]
    ui.set_background_color(combo, Color::rgb(99, 109, 125))?;
    #[cfg(feature = "widgets-range")]
    ui.set_background_color(progress, Color::rgb(152, 97, 126))?;
    Ok(window)
}

fn scene_button<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_button").unwrap(),
        Some((360, 140)),
    )?;
    let button = ui.create(WidgetKind::Button, Some("Press"))?;
    attach(ui, container, button)?;
    Ok(window)
}

fn scene_calendar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_calendar").unwrap())?;
    ui.set_size(window, 340, 280)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_gap(container, 12)?;
    ui.set_container_padding(container, 16)?;
    #[cfg(feature = "widgets-pickers")]
    {
        let calendar = ui.create_with(WidgetKind::Calendar, |spec| {
            spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 3)];
        })?;
        let status_label = ui.create(WidgetKind::Label, Some("Selected date: 2026-10-03"))?;
        attach(ui, window, container)?;
        attach(ui, container, calendar)?;
        attach(ui, container, status_label)?;
        ui.set_calendar_selected_dates(calendar, &[CalendarDate::new(2026, 10, 3)])?;
        let _ = ui.set_calendar_bounds(
            calendar,
            Some(CalendarDate::new(2026, 1, 1)),
            Some(CalendarDate::new(2026, 12, 31)),
        );
        let _ = ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday);
    }
    #[cfg(not(feature = "widgets-pickers"))]
    {
        attach(ui, window, container)?;
        child(
            ui,
            container,
            WidgetKind::Label,
            Some("[Calendar widget requires the widgets-pickers feature]"),
        )?;
    }
    Ok(window)
}

fn scene_checkbox<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_checkbox").unwrap(),
        Some((360, 140)),
    )?;
    #[cfg(feature = "widgets-choice")]
    {
        let checkbox = ui.create(WidgetKind::Checkbox, Some("Enable option"))?;
        ui.set_checked(checkbox, true)?;
        attach(ui, container, checkbox)?;
    }
    #[cfg(not(feature = "widgets-choice"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[Checkbox widget requires the widgets-choice feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_color_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_color_dialog").unwrap())?;
    ui.set_size(window, 420, 220)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_gap(container, 12)?;
    ui.set_container_padding(container, 16)?;
    #[cfg(feature = "widgets-pickers")]
    {
        let dialog = ui.create(WidgetKind::ColorDialog, Some("Choose a color..."))?;

        let preview_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(preview_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(preview_row, 12)?;

        let initial_color = Color::rgb(65, 105, 225);
        let color_swatch = ui.create(WidgetKind::Button, Some(""))?;
        ui.set_size(color_swatch, 48, 28)?;
        ui.set_min_size(color_swatch, 48, 28)?;
        ui.set_background_color(color_swatch, initial_color)?;
        let _ = ui.set_tooltip(color_swatch, "Current selected color (click to change)");
        let _ = ui.set_accessible_name(color_swatch, "Current selected color swatch");

        let status = ui.create(WidgetKind::Label, Some("Selected color: #4169E1"))?;
        ui.set_theme_override(status, ThemeOverride::Foreground(initial_color))?;

        ui.set_color_dialog_data(dialog, ColorDialogData::new(Rgba::rgb(65, 105, 225)))?;
        attach(ui, window, container)?;
        attach(ui, container, dialog)?;
        attach(ui, preview_row, color_swatch)?;
        attach(ui, preview_row, status)?;
        attach(ui, container, preview_row)?;
    }
    #[cfg(not(feature = "widgets-pickers"))]
    {
        attach(ui, window, container)?;
        child(
            ui,
            container,
            WidgetKind::Label,
            Some("[ColorDialog widget requires the widgets-pickers feature]"),
        )?;
    }
    Ok(window)
}

fn scene_combo_box<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_combo_box").unwrap(),
        Some((360, 140)),
    )?;
    #[cfg(feature = "widgets-choice")]
    {
        let combo = ui.create(WidgetKind::ComboBox, Some("Option A|Option B|Option C"))?;
        ui.set_selected_index(combo, 0)?;
        attach(ui, container, combo)?;
    }
    #[cfg(not(feature = "widgets-choice"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[ComboBox widget requires the widgets-choice feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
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

fn scene_container_directions<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_container_directions").unwrap())?;
    ui.set_size(window, 620, 360)?;
    let root = container(ui, ContainerDirection::Horizontal)?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 16)?;
    ui.set_flex_grow(root, 1.0)?;

    let vertical = container(ui, ContainerDirection::Vertical)?;
    ui.set_container_gap(vertical, 10)?;
    let horizontal = container(ui, ContainerDirection::Horizontal)?;
    ui.set_container_gap(horizontal, 10)?;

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

    // Web was shrinking "Horizontal" to "Horizon…" beside the buttons.
    ui.set_min_size(h_title, 90, 24)?;
    attach(ui, horizontal, h_title)?;
    attach(ui, horizontal, h_one)?;
    attach(ui, horizontal, h_two)?;

    Ok(window)
}

fn scene_container_scroll<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_container_scroll").unwrap())?;
    ui.set_size(window, 700, 480)?;
    let root = container(ui, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 12)?;
    ui.set_flex_grow(root, 1.0)?;
    let title = ui.create(
        WidgetKind::Label,
        Some("Scrollable container with large text entry"),
    )?;
    let scrollable = container(ui, ContainerDirection::Vertical)?;
    ui.set_size(scrollable, 640, 360)?;
    ui.set_flex_grow(scrollable, 1.0)?;
    ui.set_container_scroll(scrollable, true, true)?;
    let large_entry = create_text_area(ui, Some("This oversized text area demonstrates vertical and horizontal scrolling inside the container.\n\nLine 2: more content\nLine 3: even more content\nLine 4: keep scrolling..."),
    )?;
    ui.set_size(large_entry, 1200, 900)?;
    attach(ui, window, root)?;
    attach(ui, root, title)?;
    attach(ui, root, scrollable)?;
    attach(ui, scrollable, large_entry)?;
    Ok(window)
}

fn data_grid_toolbar_items() -> Vec<ToolbarItem> {
    [(1, "Title"), (2, "Owner"), (3, "Priority"), (4, "Status")]
        .into_iter()
        .map(|(id, label)| ToolbarItem::Tool(ToolSpec::new(ToolId(id), label)))
        .collect()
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
    let filter = create_text_input(ui, None)?;
    #[cfg(feature = "widgets-text")]
    ui.set_placeholder_text(filter, "Filter rows…")?;
    ui.set_min_size(filter, 220, 32)?;
    ui.set_min_size(toolbar_row, 0, 40)?;
    ui.set_container_padding(container, 8)?;
    ui.set_container_gap(container, 8)?;
    attach(ui, window, container)?;
    attach(ui, container, toolbar_row)?;
    attach(ui, toolbar_row, filter)?;
    attach(ui, toolbar_row, toolbar)?;
    #[cfg(feature = "widgets-data")]
    {
        let grid = ui.create(WidgetKind::DataGrid, None)?;
        let status = ui.create(
            WidgetKind::Label,
            Some("Select a row or double-click to advance its status"),
        )?;
        attach(ui, container, grid)?;
        attach(ui, container, status)?;
        ui.set_flex_grow(container, 1.0)?;
        ui.set_flex_grow(grid, 1.0)?;
        ui.set_size(window, 860, 420)?;
        // Same header row and task dataset as the desktop example
        // (`examples/common/data_grid_demo.rs`, `TaskTable::sample`). The scene
        // used to ship four header-less rows with different names, so the frozen
        // first row was a data row and Web/TUI pictured another table.
        let rows: Vec<Vec<String>> = [
            ["ID", "Task", "Owner", "Status", "Priority"],
            ["101", "Ship native menus", "Mina", "In progress", "High"],
            ["102", "Polish keyboard flow", "Jon", "Ready", "Medium"],
            ["103", "Add screenshot gallery", "Priya", "Review", "Low"],
            ["104", "Test clipboard parity", "Mina", "Done", "High"],
            ["105", "Document Canvas events", "Alex", "Ready", "Medium"],
        ]
        .iter()
        .map(|cells| cells.iter().map(|cell| (*cell).to_owned()).collect())
        .collect();
        ui.set_data_grid_rows(grid, &rows)?;
        ui.set_data_grid_frozen_panes(grid, 1, 0)?;
        for (col, width) in [(0, 60), (1, 230), (2, 90), (3, 120), (4, 90)] {
            match ui.set_data_grid_col_width(grid, col, width) {
                Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
                Err(error) => return Err(error),
            }
        }
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[DataGrid widget requires the widgets-data feature]"),
        )?;
        ui.set_size(window, 860, 420)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    Ok(window)
}

fn scene_data_list<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_data_list").unwrap(),
        Some((480, 280)),
    )?;
    #[cfg(feature = "widgets-data")]
    {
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
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[DataList widget requires the widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 320, 180)?;
        ui.set_flex_grow(container, 1.0)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    Ok(window)
}

fn scene_date_picker<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_date_picker").unwrap(),
        Some((360, 140)),
    )?;
    #[cfg(feature = "widgets-pickers")]
    {
        let picker = ui.create(WidgetKind::DatePicker, None)?;
        attach(ui, container, picker)?;
        ui.set_min_size(picker, 240, 32)?;
        ui.set_flex_grow(picker, 1.0)?;
        ui.set_date_value(picker, "2026-03-06")?;
    }
    #[cfg(not(feature = "widgets-pickers"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[DatePicker widget requires the widgets-pickers feature]"),
        )?;
        ui.set_min_size(placeholder, 240, 32)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    Ok(window)
}

fn scene_file_chooser_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_file_chooser_dialog").unwrap(),
        Some((360, 140)),
    )?;
    #[cfg(feature = "widgets-pickers")]
    {
        let chooser = ui.create(WidgetKind::FileChooserDialog, Some("Choose a file..."))?;
        attach(ui, container, chooser)?;
    }
    #[cfg(not(feature = "widgets-pickers"))]
    {
        child(
            ui,
            container,
            WidgetKind::Label,
            Some("[FileChooserDialog widget requires the widgets-pickers feature]"),
        )?;
    }
    Ok(window)
}

fn scene_font_dialog<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_font_dialog").unwrap())?;
    ui.set_size(window, 420, 220)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.set_container_gap(container, 12)?;
    ui.set_container_padding(container, 16)?;
    #[cfg(feature = "widgets-pickers")]
    {
        let initial_font = FontDescriptor::new("Helvetica", 16.0);
        let dialog = ui.create(WidgetKind::FontDialog, Some("Choose a font..."))?;
        let status = ui.create(WidgetKind::Label, Some("Selected font: Helvetica 16 pt"))?;
        ui.set_font_dialog_data(dialog, FontDialogData::new(initial_font.clone()))?;
        ui.set_font(status, Some(&initial_font))?;
        attach(ui, window, container)?;
        attach(ui, container, dialog)?;
        attach(ui, container, status)?;
    }
    #[cfg(not(feature = "widgets-pickers"))]
    {
        attach(ui, window, container)?;
        child(
            ui,
            container,
            WidgetKind::Label,
            Some("[FontDialog widget requires the widgets-pickers feature]"),
        )?;
    }
    Ok(window)
}

fn scene_group_box<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_group_box").unwrap())?;
    ui.set_size(window, 420, 220)?;
    #[cfg(feature = "widgets-containers")]
    let group = ui.create(WidgetKind::GroupBox, Some("Settings"))?;
    #[cfg(not(feature = "widgets-containers"))]
    let group = ui.create(WidgetKind::Container, Some("Settings"))?;
    ui.set_container_direction(group, ContainerDirection::Vertical)?;
    #[cfg(feature = "widgets-choice")]
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Enable feature"))?;
    #[cfg(not(feature = "widgets-choice"))]
    let checkbox = ui.create(WidgetKind::Label, Some("Feature enabled"))?;
    ui.set_min_size(group, 320, 120)?;
    ui.set_flex_grow(group, 1.0)?;
    attach(ui, window, group)?;
    attach(ui, group, checkbox)?;
    Ok(window)
}

/// The desktop `gui_widget_image` example's picture, compiled in.
#[cfg(feature = "widgets-media")]
const WIDGET_IMAGE_PNG: &[u8] = include_bytes!("../assets/image.png");

/// `data:image/png;base64,...` for the desktop `gui_widget_image` picture.
#[cfg(feature = "widgets-media")]
pub fn widget_image_data_uri() -> String {
    format!("data:image/png;base64,{}", base64_encode(WIDGET_IMAGE_PNG))
}

/// Standard (RFC 4648) base64 with padding.
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(feature = "widgets-media")]
fn scene_image<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_image").unwrap(), Some((380, 260)))?;
    // The desktop example reads `examples/assets/image.png` from disk. The Web
    // shell stages only the `web/` directory, so a relative filesystem path
    // cannot load. The same PNG is compiled in and handed over as a data URI,
    // so every lane shows the desktop example's picture (the old
    // stand-in SVG was a different image).
    let source = widget_image_data_uri();
    let image = ui.create(WidgetKind::Image, Some("Native GUI Web image"))?;
    attach(ui, container, image)?;
    ui.set_min_size(image, 320, 200)?;
    match ui.set_image_source(image, &source) {
        Ok(()) | Err(GuiError::UnsupportedWidget(_)) | Err(GuiError::UnsupportedCapability(_)) => {}
        Err(error) => return Err(error),
    }
    Ok(window)
}

// ---------------------------------------------------------------------------
// Widget-category scenes (batch B)
// ---------------------------------------------------------------------------

fn scene_label<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(ui, title_for("gui_widget_label").unwrap(), Some((360, 140)))?;
    let label = ui.create(WidgetKind::Label, Some("Hello from Label"))?;
    attach(ui, container, label)?;
    Ok(window)
}

fn scene_link_label<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_link_label").unwrap(),
        Some((360, 140)),
    )?;
    #[cfg(feature = "widgets-text")]
    {
        let link = ui.create(WidgetKind::LinkLabel, Some("Open project docs"))?;
        ui.set_link_url(link, "https://example.com/docs")?;
        attach(ui, container, link)?;
    }
    #[cfg(not(feature = "widgets-text"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[LinkLabel widget requires the widgets-text feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_list_view<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_list_view").unwrap(),
        Some((480, 280)),
    )?;
    #[cfg(feature = "widgets-data")]
    {
        let list = ui.create(WidgetKind::ListView, None)?;
        attach(ui, container, list)?;
        ui.set_min_size(list, 320, 180)?;
        ui.set_flex_grow(container, 1.0)?;
        ui.set_flex_grow(list, 1.0)?;
        ui.set_data_list_items(
            list,
            &["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
        )?;
        ui.set_selected_index(list, 1)?;
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[ListView widget requires the widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 320, 180)?;
        ui.set_flex_grow(container, 1.0)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    Ok(window)
}

fn scene_metal_canvas<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    // Same window size as the desktop example. Without one the Web
    // window spread across the whole page and captured as a 1280x118 strip.
    let (window, container) = frame(
        ui,
        title_for("gui_widget_metal_canvas").unwrap(),
        Some((960, 640)),
    )?;
    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = ui.create(WidgetKind::MetalCanvas, None)?;
        attach(ui, container, canvas)?;
        ui.set_flex_grow(canvas, 1.0)?;
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[MetalCanvas widget requires the widgets-canvas feature]"),
        )?;
        ui.set_min_size(placeholder, 200, 100)?;
    }
    Ok(window)
}

fn scene_multi_select<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_multi_select").unwrap())?;
    let container = container(ui, ContainerDirection::Vertical)?;
    ui.set_container_padding(container, 16)?;
    ui.set_container_gap(container, 12)?;
    #[cfg(feature = "widgets-choice")]
    {
        let options = vec![
            "Option A".to_string(),
            "Option B".to_string(),
            "Option C".to_string(),
            "Option D".to_string(),
        ];
        let multi_select = ui.create_with(WidgetKind::MultiSelect, |spec| {
            spec.text = Some("Option A|Option B|Option C|Option D".to_string());
            spec.data_list_items = options;
            spec.selected_indices = vec![0, 2];
        })?;
        ui.set_min_size(multi_select, 300, 130)?;
        ui.set_flex_grow(multi_select, 1.0)?;
        let status_label = ui.create(WidgetKind::Label, Some("Selected: Option A, Option C"))?;
        attach(ui, window, container)?;
        attach(ui, container, multi_select)?;
        attach(ui, container, status_label)?;
    }
    #[cfg(not(feature = "widgets-choice"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[MultiSelect widget requires the widgets-choice feature]"),
        )?;
        attach(ui, window, container)?;
        attach(ui, container, placeholder)?;
    }
    ui.set_size(window, 380, 240)?;
    Ok(window)
}

fn scene_progress_bar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_progress_bar").unwrap(),
        Some((440, 220)),
    )?;
    #[cfg(feature = "widgets-range")]
    {
        let progress = ui.create(WidgetKind::ProgressBar, Some("80%"))?;
        ui.set_value(progress, 80)?;
        attach(ui, container, progress)?;
    }
    #[cfg(not(feature = "widgets-range"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[ProgressBar widget requires the widgets-range feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_radio_button<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_radio_button").unwrap(),
        Some((360, 180)),
    )?;
    #[cfg(feature = "widgets-choice")]
    {
        ui.set_container_gap(container, 8)?;
        let radio1 = ui.create(WidgetKind::RadioButton, Some("Option A"))?;
        let radio2 = ui.create(WidgetKind::RadioButton, Some("Option B"))?;
        let radio3 = ui.create(WidgetKind::RadioButton, Some("Option C"))?;
        ui.set_checked(radio1, true)?;
        attach(ui, container, radio1)?;
        attach(ui, container, radio2)?;
        attach(ui, container, radio3)?;
    }
    #[cfg(not(feature = "widgets-choice"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[RadioButton widget requires the widgets-choice feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_separator<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_separator").unwrap(),
        Some((400, 160)),
    )?;
    let top = ui.create(WidgetKind::Label, Some("Above"))?;
    attach(ui, container, top)?;
    #[cfg(feature = "widgets-containers")]
    {
        let separator = ui.create(WidgetKind::Separator, None)?;
        attach(ui, container, separator)?;
    }
    let bottom = ui.create(WidgetKind::Label, Some("Below"))?;
    attach(ui, container, bottom)?;
    Ok(window)
}

fn scene_slider<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_slider").unwrap(),
        Some((400, 160)),
    )?;
    #[cfg(feature = "widgets-range")]
    {
        let slider = ui.create(WidgetKind::Slider, Some("Value"))?;
        ui.set_range(slider, 0, 100)?;
        ui.set_step(slider, 5)?;
        ui.set_value(slider, 35)?;
        attach(ui, container, slider)?;
    }
    #[cfg(not(feature = "widgets-range"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[Slider widget requires the widgets-range feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_spin_box<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_spin_box").unwrap(),
        Some((360, 140)),
    )?;
    #[cfg(feature = "widgets-range")]
    {
        let spin = ui.create(WidgetKind::SpinBox, None)?;
        attach(ui, container, spin)?;
        ui.set_range(spin, 1, 10)?;
        ui.set_step(spin, 1)?;
        ui.set_value(spin, 4)?;
    }
    #[cfg(not(feature = "widgets-range"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[SpinBox widget requires the widgets-range feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_split_pane<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_split_pane").unwrap(),
        Some((480, 280)),
    )?;
    #[cfg(feature = "widgets-containers")]
    {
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
    }
    #[cfg(not(feature = "widgets-containers"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[SplitPane widget requires the widgets-containers feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_tabs<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_tabs").unwrap())?;
    ui.set_size(window, 520, 300)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_padding(container, 16)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    attach(ui, window, container)?;
    ui.set_flex_grow(container, 1.0)?;
    #[cfg(feature = "widgets-containers")]
    {
        let tabs = ui.create(WidgetKind::Tabs, None)?;
        let tab_one = ui.create(WidgetKind::Label, Some("Tab one content"))?;
        let tab_two = ui.create(WidgetKind::Label, Some("Tab two content"))?;
        attach(ui, container, tabs)?;
        attach(ui, tabs, tab_one)?;
        attach(ui, tabs, tab_two)?;
        ui.set_min_size(tabs, 480, 240)?;
        ui.set_flex_grow(tabs, 1.0)?;
        ui.set_background_color(tab_one, Color::rgb(232, 244, 255))?;
        ui.set_background_color(tab_two, Color::rgb(246, 239, 255))?;
        ui.set_tab_items(tabs, &["One".to_owned(), "Two".to_owned()])?;
        ui.set_selected_index(tabs, 0)?;
    }
    #[cfg(not(feature = "widgets-containers"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[Tabs widget requires the widgets-containers feature]"),
        )?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_text_area<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_text_area").unwrap())?;
    ui.set_size(window, 520, 300)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_padding(container, 16)?;
    ui.set_flex_grow(container, 1.0)?;
    attach(ui, window, container)?;
    #[cfg(feature = "widgets-text")]
    {
        let text_area = ui.create(
            WidgetKind::TextArea,
            Some("Type multiple lines here...\nLine 2\nLine 3"),
        )?;
        ui.set_min_size(text_area, 480, 220)?;
        ui.set_flex_grow(text_area, 1.0)?;
        attach(ui, container, text_area)?;
    }
    #[cfg(not(feature = "widgets-text"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[TextArea widget requires the widgets-text feature]"),
        )?;
        ui.set_min_size(placeholder, 480, 220)?;
        ui.set_flex_grow(placeholder, 1.0)?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_text_input<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    // Mirrors apps/native-gui-examples/examples/gui_widget_text_input.rs
    // (CompletionDemo::build): same title, sizes, labels, and event-log shell.
    #[cfg(feature = "widgets-text")]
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
    #[cfg(feature = "widgets-text")]
    const GUARD_IDLE: &str =
        "IME guard: idle — while a composition starts, Enter/Escape stay with the composition.";
    let window = window(ui, title_for("gui_widget_text_input").unwrap())?;
    ui.set_size(window, 760, 600)?;
    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 16)?;
    ui.set_container_gap(root, 8)?;
    attach(ui, window, root)?;
    #[cfg(feature = "widgets-text")]
    {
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
        let completion_available = match ui.set_text_completion_items(input, &items) {
            Ok(()) => true,
            Err(native_gui_core::GuiError::UnsupportedCapability(ref cap))
                if cap == "text_completion" =>
            {
                false
            }
            Err(error) => return Err(error),
        };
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
        let log_msg = if completion_available {
            "ready     completion attached with 30 commands"
        } else {
            "ready     completion popup unavailable on this backend; the field stays usable"
        };
        let log = ui.create(WidgetKind::TextArea, Some(log_msg))?;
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
    }
    #[cfg(not(feature = "widgets-text"))]
    {
        let placeholder = child(
            ui,
            root,
            WidgetKind::Label,
            Some("[TextInput widget requires the widgets-text feature]"),
        )?;
        attach(ui, root, placeholder)?;
    }
    Ok(window)
}

fn scene_theme<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_theme").unwrap())?;
    ui.set_size(window, 480, 650)?;
    let root = container(ui, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 20)?;
    ui.set_container_gap(root, 8)?;
    let status = ui.create(WidgetKind::Label, Some("Theme mode: dark"))?;
    let heading = ui.create(WidgetKind::Label, Some("Theme tokens"))?;
    let body = ui.create(
        WidgetKind::Label,
        Some("Body text follows the theme foreground color."),
    )?;
    #[cfg(feature = "widgets-text")]
    let input = ui.create(WidgetKind::TextInput, Some("Themed text input"))?;
    #[cfg(feature = "widgets-text")]
    let area = ui.create(WidgetKind::TextArea, Some("Multiline themed text area"))?;
    #[cfg(feature = "widgets-choice")]
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Checkbox"))?;
    #[cfg(feature = "widgets-choice")]
    let combo = ui.create(WidgetKind::ComboBox, Some("Red|Green|Blue"))?;
    #[cfg(feature = "widgets-range")]
    let progress = ui.create(WidgetKind::ProgressBar, Some("70"))?;
    #[cfg(feature = "widgets-range")]
    ui.set_value(progress, 70)?;
    let panel = ui.create(
        WidgetKind::Label,
        Some("Surface panel: Background(surface) theme override"),
    )?;
    let toggle = ui.create(WidgetKind::Button, Some("Switch to light"))?;
    attach(ui, window, root)?;
    attach(ui, root, status)?;
    attach(ui, root, heading)?;
    attach(ui, root, body)?;
    #[cfg(feature = "widgets-text")]
    attach(ui, root, input)?;
    #[cfg(feature = "widgets-text")]
    attach(ui, root, area)?;
    #[cfg(feature = "widgets-choice")]
    attach(ui, root, checkbox)?;
    #[cfg(feature = "widgets-choice")]
    attach(ui, root, combo)?;
    #[cfg(feature = "widgets-range")]
    attach(ui, root, progress)?;
    attach(ui, root, panel)?;
    attach(ui, root, toggle)?;
    #[cfg(feature = "widgets-text")]
    {
        ui.set_min_size(input, 280, 32)?;
        ui.set_min_size(area, 280, 120)?;
        ui.set_flex_grow(area, 1.0)?;
    }
    ui.set_min_size(panel, 0, 40)?;
    ui.set_theme_override(body, ThemeOverride::Foreground(Theme::dark().colors.text))?;
    ui.set_theme_override(heading, ThemeOverride::FontSize(20.0))?;
    ui.set_theme_override(
        panel,
        ThemeOverride::Background(Theme::dark().colors.surface),
    )?;
    ui.set_theme_mode(ThemeMode::Dark)?;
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

fn scene_toolbar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, column) = frame(
        ui,
        title_for("gui_widget_toolbar").unwrap(),
        Some((780, 220)),
    )?;
    ui.set_container_gap(column, 12)?;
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
        ui.hide(vertical)?;
    }
    let status = ui.create(
        WidgetKind::Label,
        Some("Toolbar: icons, text, radio and checkable tools, dropdown, disabled tool"),
    )?;
    attach(ui, column, status)?;
    Ok(window)
}

fn scene_tree_view<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_tree_view").unwrap(),
        Some((480, 280)),
    )?;
    #[cfg(feature = "widgets-data")]
    {
        // The DOM mapping renders `tree_items`, not the spec text; passing only
        // text produced an empty `<ul>` and a blank capture.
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
    }
    #[cfg(not(feature = "widgets-data"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[TreeView widget requires the widgets-data feature]"),
        )?;
        ui.set_min_size(placeholder, 320, 180)?;
        ui.set_flex_grow(container, 1.0)?;
        ui.set_flex_grow(placeholder, 1.0)?;
    }
    Ok(window)
}

fn scene_vulkan_canvas<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, container) = frame(
        ui,
        title_for("gui_widget_vulkan_canvas").unwrap(),
        Some((960, 640)),
    )?;
    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = ui.create(WidgetKind::VulkanCanvas, None)?;
        ui.set_flex_grow(canvas, 1.0)?;
        attach(ui, container, canvas)?;
        let _ = ui.draw_demo_cube(canvas);
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let placeholder = child(
            ui,
            container,
            WidgetKind::Label,
            Some("[VulkanCanvas widget requires the widgets-canvas feature]"),
        )?;
        ui.set_flex_grow(placeholder, 1.0)?;
        attach(ui, container, placeholder)?;
    }
    Ok(window)
}

fn scene_window<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = window(ui, title_for("gui_widget_window").unwrap())?;
    ui.set_size(window, 640, 480)?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_padding(container, 16)?;
    ui.set_flex_grow(container, 1.0)?;
    let label = ui.create(
        WidgetKind::Label,
        Some("Native Window widget host\nResizing and close guards enabled"),
    )?;
    attach(ui, window, container)?;
    attach(ui, container, label)?;
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_mock::MockBackend;

    fn build(example: &str) -> (Ui<MockBackend>, ShowcaseScene) {
        let mut ui = Ui::new(MockBackend::default());
        let scene = build_scene(&mut ui, example).expect("pilot scene must build");
        (ui, scene)
    }

    #[test]
    fn every_supported_builder_matches_its_window_title() {
        assert_eq!(SUPPORTED_EXAMPLES.len(), 77);
        for example in SUPPORTED_EXAMPLES {
            let (ui, scene) = build(example);
            assert_eq!(
                ui.widget(scene.window)
                    .and_then(|spec| spec.text.as_deref()),
                Some(scene.title),
                "{example} window title"
            );
            assert_eq!(title_for(example), Some(scene.title), "{example}");
            assert!(
                scene.widget_count >= 3,
                "{example} should mount a real tree"
            );
        }
    }

    #[cfg(all(feature = "property-grid", feature = "styled-text"))]
    #[test]
    fn advanced_control_scenes_mount_with_their_features() {
        for example in ["gui_widget_property_grid", "gui_widget_styled_text"] {
            assert!(is_supported(example), "{example}");
            let (ui, scene) = build(example);
            assert_eq!(title_for(example), Some(scene.title), "{example}");
            assert!(ui.widget(scene.window).is_some(), "{example} window");
            assert!(scene.widget_count >= 5, "{example} mounted a real tree");
        }
    }

    #[test]
    fn webview_scene_refuses_with_a_reason() {
        assert!(!is_supported("gui_widget_webview"));
        assert_eq!(category_for("gui_widget_webview"), Some("widget"));
        let mut ui = Ui::new(MockBackend::default());
        let error = build_scene(&mut ui, "gui_widget_webview").expect_err("no browser engine");
        assert!(error.to_string().contains("browser engine"));
    }

    #[test]
    fn categories_cover_all_three_gallery_kinds() {
        for example in APPLICATION_EXAMPLES {
            assert_eq!(category_for(example), Some("application"));
        }
        for example in DEMO_EXAMPLES {
            assert_eq!(category_for(example), Some("demo"));
        }
        for example in WIDGET_EXAMPLES {
            assert_eq!(category_for(example), Some("widget"));
        }
        assert_eq!(APPLICATION_EXAMPLES.len(), 18);
        assert_eq!(DEMO_EXAMPLES.len(), 21);
        assert_eq!(WIDGET_EXAMPLES.len(), 42);
    }

    #[cfg(feature = "widgets-media")]
    #[test]
    fn image_builder_is_available_with_the_media_feature() {
        assert!(is_supported("gui_widget_image"));
        let (ui, scene) = build("gui_widget_image");
        assert_eq!(scene.title, "Image widget example");
        assert_eq!(
            ui.widget(scene.window)
                .and_then(|spec| spec.text.as_deref()),
            Some("Image widget example")
        );
    }

    #[cfg(not(feature = "widgets-media"))]
    #[test]
    fn image_builder_refuses_without_the_media_feature() {
        assert!(!is_supported("gui_widget_image"));
        let mut ui = Ui::new(MockBackend::default());
        let error = build_scene(&mut ui, "gui_widget_image")
            .expect_err("media-gated image scene must refuse without the feature");
        assert!(error.to_string().contains("widgets-media"));
    }

    #[cfg(not(feature = "widgets-pickers"))]
    #[test]
    fn picker_builders_mount_placeholders_without_the_pickers_feature() {
        for (example, placeholder) in [
            (
                "gui_widget_calendar",
                "[Calendar widget requires the widgets-pickers feature]",
            ),
            (
                "gui_widget_color_dialog",
                "[ColorDialog widget requires the widgets-pickers feature]",
            ),
            (
                "gui_widget_date_picker",
                "[DatePicker widget requires the widgets-pickers feature]",
            ),
            (
                "gui_widget_file_chooser_dialog",
                "[FileChooserDialog widget requires the widgets-pickers feature]",
            ),
            (
                "gui_widget_font_dialog",
                "[FontDialog widget requires the widgets-pickers feature]",
            ),
        ] {
            assert!(is_supported(example), "{example} must remain supported");
            let (ui, scene) = build(example);
            assert_eq!(title_for(example), Some(scene.title), "{example}");
            assert!(
                scene.widget_count >= 3,
                "{example} placeholder should mount window, container, and label"
            );
            assert!(
                ui.backend().created.values().any(|spec| {
                    spec.kind == WidgetKind::Label && spec.text.as_deref() == Some(placeholder)
                }),
                "{example} should mount labeled placeholder `{placeholder}`"
            );
        }
    }

    #[cfg(feature = "widgets-pickers")]
    #[test]
    fn picker_builders_mount_native_widgets_with_the_pickers_feature() {
        for (example, expected_kind) in [
            ("gui_widget_calendar", WidgetKind::Calendar),
            ("gui_widget_color_dialog", WidgetKind::ColorDialog),
            ("gui_widget_date_picker", WidgetKind::DatePicker),
            (
                "gui_widget_file_chooser_dialog",
                WidgetKind::FileChooserDialog,
            ),
            ("gui_widget_font_dialog", WidgetKind::FontDialog),
        ] {
            assert!(is_supported(example), "{example} must remain supported");
            let (ui, scene) = build(example);
            assert_eq!(title_for(example), Some(scene.title), "{example}");
            assert!(
                ui.backend()
                    .created
                    .values()
                    .any(|spec| spec.kind == expected_kind),
                "{example} should mount {expected_kind:?} when widgets-pickers is enabled"
            );
        }
    }

    #[test]
    fn er_diagram_builder_is_always_supported() {
        assert!(is_supported("gui_sqlite_explorer/er-diagram"));
        let (ui, scene) = build("gui_sqlite_explorer/er-diagram");
        assert_eq!(
            title_for("gui_sqlite_explorer/er-diagram"),
            Some(scene.title)
        );
        assert_eq!(
            ui.widget(scene.window)
                .and_then(|spec| spec.text.as_deref()),
            Some(scene.title)
        );
        assert!(scene.widget_count >= 3);
    }

    #[test]
    fn unknown_examples_are_typed_errors() {
        assert!(!is_supported("gui_not_an_example"));
        assert_eq!(category_for("gui_not_an_example"), None);
        let mut ui = Ui::new(MockBackend::default());
        let error = build_scene(&mut ui, "gui_not_an_example")
            .expect_err("unknown examples must not get a stand-in scene");
        assert!(error.to_string().contains("gui_not_an_example"));
    }

    #[test]
    fn calculator_scene_keeps_the_dark_keypad() {
        let (ui, scene) = build("gui_calculator");
        assert_eq!(scene.title, "Calculator");
        let buttons = ui
            .backend()
            .created
            .values()
            .filter(|spec| spec.kind == WidgetKind::Button)
            .count();
        assert_eq!(buttons, 27, "6 + 6 + 6 + 5 keys plus the 4-key memory row");
    }

    #[test]
    fn container_directions_scene_has_contract_size_and_padding() {
        let (ui, scene) = build("gui_widget_container_directions");
        assert_eq!(scene.title, "Container directions example");
        let window_spec = ui
            .backend()
            .created
            .get(&scene.window)
            .expect("window spec");
        assert_eq!(
            window_spec.size,
            Some((620, 360)),
            "window must have contract size 620x360"
        );
        let root_container = ui
            .backend()
            .created
            .values()
            .find(|spec| spec.kind == WidgetKind::Container && spec.container_padding == Some(16))
            .expect("root container with padding 16");
        assert_eq!(
            root_container.container_direction,
            Some(ContainerDirection::Horizontal)
        );
    }

    #[test]
    fn toolbar_scene_hides_vertical_toolbar_by_default() {
        let (ui, scene) = build("gui_widget_toolbar");
        assert_eq!(scene.title, "Toolbar widget example");

        let toolbars: Vec<_> = ui
            .backend()
            .created
            .values()
            .filter(|spec| spec.kind == WidgetKind::Toolbar)
            .collect();
        assert_eq!(toolbars.len(), 2, "must create main and vertical toolbars");

        let main_toolbar = toolbars
            .iter()
            .find(|spec| spec.text.as_deref() == Some("Main"))
            .expect("main toolbar spec");
        let vertical_toolbar = toolbars
            .iter()
            .find(|spec| spec.text.as_deref() == Some("Vertical"))
            .expect("vertical toolbar spec");

        assert!(
            ui.is_visible(main_toolbar.id),
            "main toolbar should be visible"
        );
        assert!(
            !ui.is_visible(vertical_toolbar.id),
            "vertical toolbar should be hidden by default"
        );
    }

    #[test]
    fn controls_lab_scene_sets_search_placeholder_b1757() {
        let (ui, _scene) = build("gui_controls_lab");
        #[cfg(feature = "widgets-text")]
        {
            let search = ui
                .backend()
                .created
                .values()
                .find(|spec| spec.kind == WidgetKind::TextInput && spec.text.as_deref() == Some(""))
                .expect("top search TextInput in gui_controls_lab");
            assert_eq!(
                search.placeholder_text.as_deref(),
                Some("Filter widgets...")
            );
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            assert!(
                !ui.backend().created.is_empty(),
                "gui_controls_lab builds cleanly without widgets-text"
            );
        }
    }
}
