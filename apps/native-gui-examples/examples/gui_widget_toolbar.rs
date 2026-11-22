//! Native toolbar demo (NPC-008d, backlog B-393).
//!
//! Composes the shared `WidgetKind::Toolbar` model with ordinary widgets: a
//! tool strip with separators, an exclusive radio group, a checkable tool, a
//! dropdown tool and a disabled tool, plus buttons that exercise the
//! programmatic paths (`set_tool_state`, `update_tool`) and a second toolbar
//! created vertical through `Ui::create_with` (B-400; Win32's `CCS_VERT` is
//! creation-time only). Tool icons come from the art provider (`IconRole`,
//! B-483): `New` shows icon and text, `Open` is icon-only, and `Save` stays
//! text-only even though it carries an icon. The status line reports every
//! toolbar event.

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
use native_gui::{
    ContainerDirection, GuiError, GuiResult, IconRole, LoopFlow, ToolDisplay, ToolId, ToolSpec,
    ToolUpdate, ToolbarItem, ToolbarOrientation, Ui, UiEvent, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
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
                .with_tooltip("Save the current document"),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(10), "Left")
                .with_icon(IconRole::NavigateBack)
                .with_radio_group(ToolId(10)),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(11), "Center")
                .with_icon(IconRole::NavigateUp)
                .with_radio_group(ToolId(10)),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(12), "Right")
                .with_icon(IconRole::NavigateForward)
                .with_radio_group(ToolId(10)),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(20), "Bold")
                .with_icon(IconRole::FormatBold)
                .with_checkable(),
        ),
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

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsToolbarWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Toolbar widget example"))
        .expect("window should be created");
    let column = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .expect("container should be vertical");
    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.text = Some("Main".to_owned());
            spec.toolbar_items = toolbar_items();
        })
        .expect("toolbar should be created");
    // Win32 applies `CCS_VERT` when the native control is created, so the
    // vertical variant is a second toolbar whose spec carries the orientation
    // from the start (B-400). Platforms that do not support vertical toolbars
    // return GuiError::UnsupportedCapability.
    let vertical_toolbar = match ui.create_with(WidgetKind::Toolbar, |spec| {
        spec.text = Some("Vertical".to_owned());
        spec.toolbar_orientation = ToolbarOrientation::Vertical;
        spec.toolbar_items = toolbar_items();
    }) {
        Ok(tb) => Some(tb),
        Err(GuiError::UnsupportedCapability(_)) => None,
        Err(err) => panic!("vertical toolbar should be created: {err}"),
    };
    let status = ui
        .create(WidgetKind::Label, Some("Click a tool"))
        .expect("status label should be created");
    let row = ui
        .create(WidgetKind::Container, None)
        .expect("button row should be created");
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .expect("button row should be horizontal");
    let check_left = ui
        .create(WidgetKind::Button, Some("Check Left"))
        .expect("check button should be created");
    let toggle_bold = ui
        .create(WidgetKind::Button, Some("Toggle Bold"))
        .expect("toggle button should be created");
    let disable_new = ui
        .create(WidgetKind::Button, Some("Disable New"))
        .expect("disable button should be created");
    let vertical = ui
        .create(WidgetKind::Button, Some("Try vertical"))
        .expect("orientation button should be created");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    if let Some(vt) = vertical_toolbar {
        ui.attach(column, vt).expect("attach vertical toolbar");
        ui.hide(vt).expect("hide vertical toolbar");
    }
    ui.attach(column, status).expect("attach status");
    ui.attach(column, row).expect("attach button row");
    for button in [check_left, toggle_bold, disable_new, vertical] {
        ui.attach(row, button).expect("attach button");
    }
    ui.set_container_padding(column, 16)
        .expect("container padding");
    ui.set_container_gap(column, 12).expect("column gap");
    ui.set_container_gap(row, 8).expect("row gap");
    ui.set_flex_grow(column, 1.0).expect("column grows");
    ui.set_size(window, 780, 220).expect("window size");

    ui.set_text(
        status,
        // ASCII-only on purpose: the Win32 label font renders some non-ASCII
        // punctuation as tofu boxes (same class as B-482's glyph fallback),
        // and this line lands in the committed screenshot.
        "Click a tool: New and Save show icon + text, Open is icon-only",
    )
    .expect("status should describe the demo");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    let mut bold_checked = false;
    let mut new_enabled = true;
    let mut vertical_shown = false;
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_TOOLBAR_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            let message = match event {
                UiEvent::ToolActivated { tool_id, .. } => format!("activated {tool_id}"),
                UiEvent::ToolToggled {
                    tool_id, checked, ..
                } => format!("{tool_id} toggled {checked}"),
                UiEvent::ToolDropdown { tool_id, .. } => {
                    format!("{tool_id} requested its menu")
                }
                UiEvent::ToolHovered { tool_id, .. } => match tool_id {
                    Some(tool_id) => format!("hovering {tool_id}"),
                    None => "pointer left the toolbar".to_owned(),
                },
                UiEvent::ToolContext { tool_id, .. } => format!("context menu for {tool_id}"),
                UiEvent::Clicked { widget_id } => {
                    if widget_id == check_left {
                        let changes = ui.set_tool_state(toolbar, ToolId(10), true)?;
                        format!("programmatic check changed {} tool(s)", changes.len())
                    } else if widget_id == toggle_bold {
                        bold_checked = !bold_checked;
                        let changes = ui.set_tool_state(toolbar, ToolId(20), bold_checked)?;
                        format!("Bold set to {bold_checked} ({})", changes.len())
                    } else if widget_id == disable_new {
                        new_enabled = !new_enabled;
                        ui.update_tool(
                            toolbar,
                            ToolId(1),
                            ToolUpdate::new().with_enabled(new_enabled),
                        )?;
                        format!("New {}", if new_enabled { "enabled" } else { "disabled" })
                    } else if widget_id == vertical {
                        if let Some(vertical_toolbar) = vertical_toolbar {
                            vertical_shown = !vertical_shown;
                            if vertical_shown {
                                ui.hide(toolbar)?;
                                ui.show(vertical_toolbar)?;
                                "vertical toolbar shown (created with the orientation set)"
                                    .to_owned()
                            } else {
                                ui.hide(vertical_toolbar)?;
                                ui.show(toolbar)?;
                                "horizontal toolbar restored".to_owned()
                            }
                        } else {
                            "vertical toolbar is unsupported on this platform".to_owned()
                        }
                    } else {
                        return Ok(LoopFlow::Continue);
                    }
                }
                _ => return Ok(LoopFlow::Continue),
            };
            ui.set_text(status, &message)?;
            Ok(LoopFlow::Continue)
        },
    )
    .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
