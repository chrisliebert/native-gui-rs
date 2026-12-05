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
#[path = "common/property_grid_demo.rs"]
mod property_grid_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    format_property_value, Backend, ContainerDirection, GuiResult, IconRole, LoopFlow,
    ProjectionMode, PropertyId, ToolId, ToolSpec, ToolbarItem, Ui, UiEvent, WidgetId, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_RESET: ToolId = ToolId(1);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_EXPAND: ToolId = ToolId(2);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_COLLAPSE: ToolId = ToolId(3);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_CATEGORIZED: ToolId = ToolId(10);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_FLAT: ToolId = ToolId(11);

/// Inspector tools with art-provider icons; the two views are a radio pair.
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
            ToolSpec::new(TOOL_RESET, "Reset")
                .with_icon(IconRole::Undo)
                .with_tooltip("Restore every value"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_EXPAND, "Expand")
                .with_icon(IconRole::ListBulleted)
                .with_tooltip("Expand every group"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_COLLAPSE, "Collapse")
                .with_icon(IconRole::NavigateUp)
                .with_tooltip("Collapse every group"),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_CATEGORIZED, "Categorized")
                .with_icon(IconRole::Folder)
                .with_radio_group(TOOL_CATEGORIZED)
                .with_checked(true)
                .with_tooltip("Group properties by category"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_FLAT, "Flat")
                .with_icon(IconRole::ListNumbered)
                .with_radio_group(TOOL_CATEGORIZED)
                .with_tooltip("One flat list"),
        ),
    ]
}

/// Expands or collapses every node that has children.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn expand_all<B: Backend>(ui: &mut Ui<B>, grid: WidgetId, expanded: bool) -> GuiResult<usize> {
    let model = ui.property_grid_model(grid)?;
    let mut pending: Vec<PropertyId> = model.roots().to_vec();
    let mut groups = Vec::new();
    while let Some(id) = pending.pop() {
        if let Some(node) = model.get(id) {
            if !node.children.is_empty() {
                groups.push(id);
                pending.extend(node.children.iter().copied());
            }
        }
    }
    for id in &groups {
        ui.set_property_expanded(grid, *id, expanded)?;
    }
    Ok(groups.len())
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
        platform_backend::make_backend("NativeGuiRsPropertyGrid").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("PropertyGrid widget example"))
        .expect("window should be created");
    let column = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .expect("vertical column");
    ui.set_container_gap(column, 8).expect("column gap");
    ui.set_container_padding(column, 12)
        .expect("column padding");

    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.text = Some("Inspector".to_owned());
            spec.toolbar_items = toolbar_items();
        })
        .expect("toolbar should be created");

    let (model, _ids) = property_grid_demo::inspector_model();
    let grid = ui
        .create_property_grid(model)
        .expect("property grid should be created");
    ui.set_flex_grow(grid, 1.0).expect("grid grows");

    let status = ui
        .create(
            WidgetKind::Label,
            Some("Edit a value to see the change here."),
        )
        .expect("status label should be created");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(column, grid).expect("attach grid");
    ui.attach(column, status).expect("attach status");
    native_gui::menu! { ui => window:
        _file "File" {
            reset "Reset Values" @ "Ctrl+R",
            quit "Quit" @ "Ctrl+Q",
        },
        _view "View" {
            categorized "Categorized",
            flat "Flat List",
            expand "Expand All" @ "Ctrl+E",
            collapse "Collapse All" @ "Ctrl+Shift+E",
        },
    }

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 520, 800).expect("window size");
    ui.show(window).expect("show window");

    // A capture or smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_PROPERTY_GRID_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            enum Action {
                Reset,
                Expand(bool),
                View(ProjectionMode),
                Quit,
            }
            let action = match &event {
                UiEvent::ToolActivated { widget_id, tool_id } if *widget_id == toolbar => {
                    match *tool_id {
                        TOOL_RESET => Some(Action::Reset),
                        TOOL_EXPAND => Some(Action::Expand(true)),
                        TOOL_COLLAPSE => Some(Action::Expand(false)),
                        _ => None,
                    }
                }
                UiEvent::ToolToggled {
                    widget_id,
                    tool_id,
                    checked: true,
                } if *widget_id == toolbar => match *tool_id {
                    TOOL_CATEGORIZED => Some(Action::View(ProjectionMode::Categorized)),
                    TOOL_FLAT => Some(Action::View(ProjectionMode::CategoryFree)),
                    _ => None,
                },
                UiEvent::MenuItemSelected { item_id, .. } => {
                    let item = *item_id;
                    if item == reset {
                        Some(Action::Reset)
                    } else if item == expand {
                        Some(Action::Expand(true))
                    } else if item == collapse {
                        Some(Action::Expand(false))
                    } else if item == categorized {
                        Some(Action::View(ProjectionMode::Categorized))
                    } else if item == flat {
                        Some(Action::View(ProjectionMode::CategoryFree))
                    } else if item == quit {
                        Some(Action::Quit)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            match action {
                Some(Action::Reset) => {
                    let (model, _) = property_grid_demo::inspector_model();
                    ui.set_property_grid_model(grid, model)?;
                    ui.set_text(status, "Every value is back to its default.")?;
                }
                Some(Action::Expand(expanded)) => {
                    let groups = expand_all(ui, grid, expanded)?;
                    let verb = if expanded { "Expanded" } else { "Collapsed" };
                    ui.set_text(status, &format!("{verb} {groups} groups."))?;
                }
                Some(Action::View(mode)) => {
                    ui.set_property_grid_projection(grid, mode)?;
                    let tool = if mode == ProjectionMode::Categorized {
                        TOOL_CATEGORIZED
                    } else {
                        TOOL_FLAT
                    };
                    // A backend without programmatic tool state keeps the
                    // radio pair as the user last clicked it.
                    let _ = ui.set_tool_state(toolbar, tool, true);
                }
                Some(Action::Quit) => return Ok(LoopFlow::Exit),
                None => {}
            }
            match event {
                UiEvent::PropertyChanged {
                    widget_id,
                    property,
                    value,
                    ..
                } if widget_id == grid => {
                    let label = ui
                        .property_grid_model(grid)?
                        .get(property)
                        .map(|node| node.label.clone())
                        .unwrap_or_default();
                    let text = format!("{label} = {}", format_property_value(&value));
                    println!("{text}");
                    ui.set_text(status, &text)?;
                }
                UiEvent::PropertyEditRejected {
                    widget_id, reason, ..
                } if widget_id == grid => {
                    ui.set_text(status, &format!("Not applied: {reason}"))?;
                }
                _ => {}
            }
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
    eprintln!("This example requires a supported backend: --features gtk-backend, windows-backend, cocoa-backend, web-backend, or tui-backend.");
}
