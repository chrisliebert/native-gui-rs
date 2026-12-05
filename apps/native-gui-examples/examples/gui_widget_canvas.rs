//! Canvas widget example: a retained diagram with a menu bar and an
//! art-provider toolbar. Clicking the canvas drops a marker.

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
#[path = "common/canvas_demo.rs"]
mod canvas_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
mod app {
    use super::{canvas_demo, platform_backend};
    use native_gui::{
        ContainerDirection, GuiResult, IconRole, LoopFlow, ToolId, ToolSpec, ToolbarItem, Ui,
        UiEvent, WidgetKind,
    };

    const TOOL_CLEAR: ToolId = ToolId(1);
    const TOOL_UNDO: ToolId = ToolId(2);
    const TOOL_RESET: ToolId = ToolId(10);

    fn toolbar_items() -> Vec<ToolbarItem> {
        vec![
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_CLEAR, "Clear")
                    .with_icon(IconRole::New)
                    .with_tooltip("Remove every marker"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_UNDO, "Undo")
                    .with_icon(IconRole::Undo)
                    .with_tooltip("Remove the last marker"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_RESET, "Redraw")
                    .with_icon(IconRole::Refresh)
                    .with_tooltip("Draw the diagram again"),
            ),
        ]
    }

    enum Action {
        Clear,
        Undo,
        Reset,
        Quit,
    }

    pub fn run() {
        let backend =
            platform_backend::make_backend("NativeGuiRsCanvasWidget").expect("create backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Canvas widget example"))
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
                spec.text = Some("Drawing".to_owned());
                spec.toolbar_items = toolbar_items();
            })
            .expect("toolbar should be created");
        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        ui.set_accessible_name(canvas, "Pipeline diagram")
            .expect("name canvas");
        ui.set_min_size(canvas, 600, 320).expect("canvas size");
        ui.set_flex_grow(canvas, 1.0).expect("canvas grows");
        let status = ui
            .create(WidgetKind::Label, Some("No markers yet."))
            .expect("status label should be created");

        ui.attach(window, column).expect("attach column");
        ui.attach(column, toolbar).expect("attach toolbar");
        ui.attach(column, canvas).expect("attach canvas");
        ui.attach(column, status).expect("attach status");

        let base = canvas_demo::diagram();
        let mut markers: Vec<(i32, i32)> = Vec::new();
        ui.set_canvas_scene(canvas, &base).expect("draw diagram");

        native_gui::menu! { ui => window:
            _file "File" {
                clear "Clear Markers" @ "Ctrl+N",
                quit "Quit" @ "Ctrl+Q",
            },
            _edit "Edit" {
                undo "Undo Marker" @ "Ctrl+Z",
                reset "Redraw Diagram",
            },
        }

        ui.set_layout_root(window).expect("layout root");
        ui.set_size(window, 640, 470).expect("window size");
        ui.show(window).expect("show window");

        // A capture or smoke runner can bound this run with
        // NATIVE_GUI_WIDGET_CANVAS_AUTOCLOSE_MS (or the shared
        // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
        let autoclose = platform_backend::Autoclose::from_env();
        platform_backend::run_until_closed_with(
            &mut ui,
            &autoclose,
            |ui, event| -> GuiResult<LoopFlow> {
                let action = match &event {
                    UiEvent::ToolActivated { widget_id, tool_id } if *widget_id == toolbar => {
                        match *tool_id {
                            TOOL_CLEAR => Some(Action::Clear),
                            TOOL_UNDO => Some(Action::Undo),
                            TOOL_RESET => Some(Action::Reset),
                            _ => None,
                        }
                    }
                    UiEvent::MenuItemSelected { item_id, .. } => {
                        let item = *item_id;
                        if item == clear {
                            Some(Action::Clear)
                        } else if item == undo {
                            Some(Action::Undo)
                        } else if item == reset {
                            Some(Action::Reset)
                        } else if item == quit {
                            Some(Action::Quit)
                        } else {
                            None
                        }
                    }
                    UiEvent::PointerDown { widget_id, x, y, .. } if *widget_id == canvas => {
                        markers.push((*x as i32, *y as i32));
                        None
                    }
                    _ => None,
                };
                let changed = match action {
                    Some(Action::Clear) | Some(Action::Reset) => {
                        markers.clear();
                        true
                    }
                    Some(Action::Undo) => markers.pop().is_some(),
                    Some(Action::Quit) => return Ok(LoopFlow::Exit),
                    None => matches!(event, UiEvent::PointerDown { widget_id, .. } if widget_id == canvas),
                };
                if changed {
                    let mut scene = base.clone();
                    scene
                        .primitives
                        .extend(markers.iter().map(|&(x, y)| canvas_demo::marker(x, y)));
                    ui.set_canvas_scene(canvas, &scene)?;
                    let text = match markers.last() {
                        Some((x, y)) => format!("{} markers, last at {x}, {y}.", markers.len()),
                        None => "No markers yet.".to_owned(),
                    };
                    ui.set_text(status, &text)?;
                }
                Ok(LoopFlow::Continue)
            },
        )
        .expect("event loop should run");
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    app::run();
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
