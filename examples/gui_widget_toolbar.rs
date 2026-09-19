//! Native toolbar demo (NPC-008d, backlog B-393).
//!
//! Composes the shared `WidgetKind::Toolbar` model with ordinary widgets: a
//! tool strip with separators, an exclusive radio group, a checkable tool, a
//! dropdown tool and a disabled tool, plus buttons that exercise the
//! programmatic paths (`set_tool_state`, `update_tool`,
//! `set_toolbar_orientation`) and a status line that reports the lane's
//! answer and every toolbar event.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{
    ContainerDirection, GuiResult, LoopFlow, ToolId, ToolSpec, ToolUpdate, ToolbarItem,
    ToolbarOrientation, Ui, UiEvent, WidgetId, WidgetKind, WidgetSpec,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn toolbar_items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New").with_tooltip("Start a new document")),
        ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Open").with_tooltip("Open a document")),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(11), "Center").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(12), "Right").with_radio_group(ToolId(10))),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(20), "Bold").with_checkable()),
        ToolbarItem::Tool(ToolSpec::new(ToolId(30), "Layout").with_dropdown()),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(40), "Off").with_enabled(false)),
    ]
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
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
    // B-400: the strip is created from a full `WidgetSpec`, so
    // creation-time-only state is reachable — Win32 applies `CCS_VERT` when
    // the control is created and cannot restyle it afterwards. The runtime
    // switch below still reports the lane's answer for a later restyle.
    let mut toolbar_spec = WidgetSpec::new(WidgetId(0), WidgetKind::Toolbar);
    toolbar_spec.text = Some("Main".to_owned());
    toolbar_spec.toolbar_items = toolbar_items();
    toolbar_spec.toolbar_orientation = ToolbarOrientation::Vertical;
    let toolbar = ui
        .create_with_spec(toolbar_spec)
        .expect("toolbar should be created from the spec");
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
    ui.attach(column, status).expect("attach status");
    ui.attach(column, row).expect("attach button row");
    for button in [check_left, toggle_bold, disable_new, vertical] {
        ui.attach(row, button).expect("attach button");
    }

    // Orientation is creation-time knowledge on Win32: the spec above asked
    // for a vertical strip (applied as `CCS_VERT` there), and a later runtime
    // switch reports the lane's answer instead of assuming every lane can
    // restyle the control.
    let orientation = match ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Vertical) {
        Ok(()) => "vertical toolbar applied".to_owned(),
        Err(error) => format!("created vertical; runtime restyle not honoured: {error}"),
    };
    ui.set_text(status, &orientation)
        .expect("status should describe the orientation result");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    let mut bold_checked = false;
    let mut new_enabled = true;
    ui.run_until_closed_with(|ui, event| -> GuiResult<LoopFlow> {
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
                    match ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Vertical) {
                        Ok(()) => "vertical toolbar applied".to_owned(),
                        Err(error) => format!("vertical toolbar not applied here: {error}"),
                    }
                } else {
                    return Ok(LoopFlow::Continue);
                }
            }
            _ => return Ok(LoopFlow::Continue),
        };
        ui.set_text(status, &message)?;
        Ok(LoopFlow::Continue)
    })
    .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
