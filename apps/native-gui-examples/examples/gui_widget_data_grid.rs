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
#[path = "common/data_grid_demo.rs"]
mod data_grid_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    Backend, GuiError, ToolDisplay, ToolId, ToolSpec, ToolbarItem, Ui, UiEvent, WidgetId,
    WidgetKind,
};

/// Stable sort-tool ids (NPC-008e, B-394): application-owned values shared by
/// the toolbar and the event loop.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_SORT_TITLE: ToolId = ToolId(1);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_SORT_OWNER: ToolId = ToolId(2);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_SORT_PRIORITY: ToolId = ToolId(3);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_SORT_STATUS: ToolId = ToolId(4);

/// Sort tools for the demo's `WidgetKind::Toolbar` (B-394); text-only labels
/// stay because no shipped icon role describes per-column sorting — the art
/// provider covers commands, not column identities (ARTPROV-UI-003 decision).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn sort_toolbar_items() -> Vec<ToolbarItem> {
    let tool = |id: ToolId, label: &str| {
        ToolbarItem::Tool(ToolSpec::new(id, label).with_display(ToolDisplay::TextOnly))
    };
    vec![
        tool(TOOL_SORT_TITLE, "Sort task"),
        tool(TOOL_SORT_OWNER, "Sort owner"),
        tool(TOOL_SORT_PRIORITY, "Sort priority"),
        tool(TOOL_SORT_STATUS, "Sort status"),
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
    use data_grid_demo::{SortColumn, TaskTable};

    let backend =
        platform_backend::make_backend("NativeGuiRsDataGridWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DataGrid widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, native_gui::ContainerDirection::Vertical)
        .expect("container should be vertical");
    // NPC-008e toolbar adoption (B-394): the sort controls are a real
    // `WidgetKind::Toolbar`; the filter input rides beside it in the same row
    // because the shared toolbar model carries tools and separators, not
    // embedded controls.
    let toolbar_row = ui
        .create(WidgetKind::Container, None)
        .expect("toolbar row should be created");
    ui.set_container_direction(toolbar_row, native_gui::ContainerDirection::Horizontal)
        .expect("toolbar row should be horizontal");
    // B-1336: Win32 clipped sort tool labels vertically; give the row a floor.
    ui.set_min_size(toolbar_row, 0, 36)
        .expect("toolbar row height");
    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = sort_toolbar_items();
        })
        .expect("toolbar should be created");
    let filter = ui
        .create(WidgetKind::TextInput, None)
        .expect("filter should be created");
    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("grid should be created");
    ui.set_accessible_name(grid, "Data grid")
        .expect("name grid");
    let status = ui
        .create(
            WidgetKind::Label,
            Some("Select a row or double-click to advance its status"),
        )
        .expect("status should be created");

    ui.attach(window, container).expect("attach container");
    ui.set_container_padding(container, 12)
        .expect("container padding");
    ui.set_container_gap(container, 8).expect("container gap");
    ui.attach(container, toolbar_row)
        .expect("attach toolbar row");
    ui.attach(toolbar_row, filter).expect("attach filter");
    ui.attach(toolbar_row, toolbar).expect("attach toolbar");
    ui.attach(container, grid).expect("attach grid");
    ui.attach(container, status).expect("attach status");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_flex_grow(grid, 1.0).expect("grid should grow");
    ui.set_layout_root(window).expect("set layout root");
    ui.set_size(window, 860, 420).expect("set window size");

    let mut table = TaskTable::sample();
    ui.set_data_grid_rows(grid, &table.rows())
        .expect("set task rows");
    ui.set_data_grid_frozen_panes(grid, 1, 0)
        .expect("freeze headers");
    // Fit each column to its content (GALLERY-012/B-362): the metric setters
    // feed both the painter and the scroll geometry, so long task titles no
    // longer clip at the default column width. A backend with uniform grid
    // metrics only (GTK, B-549) refuses with a typed UnsupportedCapability -
    // an honest degrade, not a failure - so keep the uniform grid usable and
    // surface the degrade in the status line (B-437 pattern).
    let mut metrics_note: Option<&str> = None;
    for (col, width) in [(0, 90), (1, 320), (2, 130), (3, 130), (4, 110)] {
        match ui.set_data_grid_col_width(grid, col, width) {
            Ok(()) => {}
            Err(GuiError::UnsupportedCapability(_)) => {
                metrics_note = Some("column widths not applied (uniform metrics on this backend)");
                break;
            }
            Err(error) => panic!("column width: {error}"),
        }
    }
    ui.set_text(status, &status_line(&table, metrics_note))
        .expect("set status");

    ui.show(window).expect("show window");

    fn status_line(table: &TaskTable, metrics_note: Option<&str>) -> String {
        match metrics_note {
            Some(note) => format!("{} · {note}", table.message()),
            None => table.message().to_string(),
        }
    }

    fn refresh<B: Backend>(
        ui: &mut Ui<B>,
        grid: WidgetId,
        status: WidgetId,
        table: &TaskTable,
        metrics_note: Option<&str>,
    ) {
        ui.set_data_grid_rows(grid, &table.rows())
            .expect("refresh task rows");
        ui.set_text(status, &status_line(table, metrics_note))
            .expect("refresh status");
    }

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_DATA_GRID_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    while let Ok(Some(event)) = platform_backend::wait_event_bounded(&mut ui, &autoclose) {
        match event {
            UiEvent::WindowClosed { widget_id } if widget_id == window => break,
            UiEvent::TextChanged { widget_id, text } if widget_id == filter => {
                table.set_filter(&text);
                refresh(&mut ui, grid, status, &table, metrics_note);
            }
            UiEvent::ToolActivated { widget_id, tool_id } if widget_id == toolbar => {
                if tool_id == TOOL_SORT_TITLE {
                    table.toggle_sort(SortColumn::Title);
                } else if tool_id == TOOL_SORT_OWNER {
                    table.toggle_sort(SortColumn::Owner);
                } else if tool_id == TOOL_SORT_PRIORITY {
                    table.toggle_sort(SortColumn::Priority);
                } else if tool_id == TOOL_SORT_STATUS {
                    table.toggle_sort(SortColumn::Status);
                }
                refresh(&mut ui, grid, status, &table, metrics_note);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == grid => {
                table.select(index.saturating_sub(1));
                let _ = ui.set_text(status, &status_line(&table, metrics_note));

                // Highlight the selected row across all columns
                let col_count = table.rows().first().map(|r| r.len()).unwrap_or(5);
                let selection: Vec<(usize, usize)> = (0..col_count).map(|c| (index, c)).collect();
                let _ = ui.set_data_grid_selection(grid, &selection);
            }
            UiEvent::GridCellClicked {
                widget_id,
                row,
                col: _,
            } if widget_id == grid => {
                table.select(row.saturating_sub(1));
                let _ = ui.set_text(status, &status_line(&table, metrics_note));

                // Highlight the selected row across all columns
                let col_count = table.rows().first().map(|r| r.len()).unwrap_or(5);
                let selection: Vec<(usize, usize)> = (0..col_count).map(|c| (row, c)).collect();
                let _ = ui.set_data_grid_selection(grid, &selection);
            }
            UiEvent::Activated {
                widget_id,
                index: Some(index),
            } if widget_id == grid => {
                table.activate(index.saturating_sub(1));
                refresh(&mut ui, grid, status, &table, metrics_note);
            }
            _ => {}
        }
    }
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
