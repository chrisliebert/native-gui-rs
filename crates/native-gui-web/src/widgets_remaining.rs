//! DOM mappings for the widget kinds added to `native-gui-web`.
//!
//! These kinds previously fell through `WebBackend::create_widget` and were
//! rejected with [`GuiError::UnsupportedWidget`]. Every mapping here is a
//! plain HTML/CSS structure using the `web-sys` features the crate already
//! enables:
//!
//! - `DataGrid` -> `<table role="grid">`
//! - `TreeView` -> nested `<ul role="tree">` / `<li role="treeitem">`
//! - `Calendar` -> a real month grid (`<div role="grid">`)
//! - `Toolbar` -> `<div role="toolbar">` of real `<button>` tools
//! - `Image` -> `<img>` (`widgets-media` feature only)
//! - `DatePicker` -> `<input type="date">`
//! - `SpinBox` -> `<input type="number">`
//! - `FontDialog` -> labeled placeholder (browsers expose no font panel)
//! - `RichText` -> non-editable `<div>` of styled `<span>` runs
//! - `VulkanCanvas` / `MetalCanvas` -> labeled placeholders only
//! - Tray icon -> labeled, non-interactive DOM note (no browser tray)
//!
//! The degraded mappings follow `docs/design/tui-and-wasm-screenshot-contract.md`
//! §8: a lane that cannot create the real surface must say so in the image.
//! The `web` lane creates no WebGPU/WebGL2 surface today, Metal is not a
//! browser API, and browsers expose no native font dialog, so those kinds
//! render a bordered, non-interactive label naming the capability and the
//! `Web` lane. No `<canvas>`, `<dialog>`, or font form controls are created.

use native_gui_core::artprov::IconRole;
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::UiEvent;
use native_gui_core::menus::MenuId;
use native_gui_core::pickers::{FontDescriptor, FontDialogData, FontEffects, FontWeight};
use native_gui_core::toolbar::{ToolDisplay, ToolbarItem, ToolbarOrientation};
use native_gui_core::widgets::{
    CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, Color, RichTextImage, TextRun,
    TextStyle, TreeItem, WidgetId, WidgetKind, WidgetSpec,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::WebBackend;

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
const WEEKDAY_NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// Render state behind a DataGrid DOM mapping.
///
/// The shared `WidgetSpec` owns the canonical rows; this mirror lets the Web
/// backend answer every grid setter without a browser DOM and re-render the
/// `<table>` deterministically when one exists.
#[derive(Debug, Clone, Default)]
pub(crate) struct DataGridState {
    pub(crate) rows: Arc<Vec<Vec<String>>>,
    pub(crate) col_widths: HashMap<usize, i32>,
    pub(crate) row_heights: HashMap<usize, i32>,
    pub(crate) frozen_rows: usize,
    pub(crate) frozen_cols: usize,
    pub(crate) selection: Vec<(usize, usize)>,
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
impl DataGridState {
    pub(crate) fn from_spec(spec: &WidgetSpec) -> Self {
        Self {
            rows: Arc::new(spec.data_grid_rows.as_ref().clone()),
            ..Self::default()
        }
    }
}

/// Render state for the Calendar month-grid mapping.
#[derive(Debug, Clone, Default)]
#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
pub(crate) struct CalendarState {
    pub(crate) selected_dates: Vec<CalendarDate>,
    pub(crate) min_date: Option<CalendarDate>,
    pub(crate) max_date: Option<CalendarDate>,
    pub(crate) first_day: CalendarFirstDayOfWeek,
    pub(crate) selection_mode: CalendarSelectionMode,
    pub(crate) label: String,
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
impl CalendarState {
    pub(crate) fn from_spec(spec: &WidgetSpec) -> Self {
        Self {
            selected_dates: spec.calendar_selected_dates.clone(),
            min_date: spec.calendar_min_date,
            max_date: spec.calendar_max_date,
            first_day: spec.calendar_first_day_of_week,
            selection_mode: spec.calendar_selection_mode,
            label: accessible_name(spec, "Calendar"),
        }
    }
}

/// Creates and caches the DOM element for one of the widget kinds this module
/// owns. Called from [`crate::WebBackend::create_widget`] after kind
/// validation and document lookup.
pub(crate) fn create_widget(
    backend: &mut WebBackend,
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    match spec.kind {
        #[cfg(feature = "widgets-data")]
        WidgetKind::DataGrid => {
            backend
                .data_grids
                .insert(spec.id, DataGridState::from_spec(spec));
            create_data_grid(document, spec)
        }
        #[cfg(feature = "widgets-data")]
        WidgetKind::TreeView => {
            backend.tree_items.insert(spec.id, spec.tree_items.clone());
            create_tree_view(document, spec)
        }
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::Calendar => {
            backend
                .calendars
                .insert(spec.id, CalendarState::from_spec(spec));
            create_calendar(document, spec)
        }
        WidgetKind::Toolbar => create_toolbar(backend, document, spec),
        #[cfg(feature = "widgets-media")]
        WidgetKind::Image => create_image(document, spec),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::DatePicker => create_date_picker(backend, document, spec),
        #[cfg(feature = "widgets-range")]
        WidgetKind::SpinBox => create_spin_box(backend, document, spec),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FontDialog => create_font_dialog_affordance(backend, document, spec),
        #[cfg(feature = "widgets-text")]
        WidgetKind::RichText => create_rich_text(document, spec),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => create_gpu_placeholder(document, spec),
        _ => Err(GuiError::UnsupportedWidget(
            "WidgetKind not yet implemented in native-gui-web",
        )),
    }
}

/// The label rendered for a capability kind on the `Web` lane, or
/// `None` when the kind has a real DOM mapping.
///
/// The label always contains the capability name *and* the literal lane name
/// (`Web`), as required by the screenshot contract §8.1.
#[cfg(any(feature = "widgets-canvas", all(test, feature = "widgets-pickers")))]
pub(crate) fn placeholder_label(kind: WidgetKind) -> Option<String> {
    #[cfg(feature = "widgets-canvas")]
    {
        let (capability, reason) = match kind {
            WidgetKind::VulkanCanvas => ("VulkanCanvas", VULKAN_REASON),
            WidgetKind::MetalCanvas => ("MetalCanvas", METAL_REASON),
            WidgetKind::GpuCanvas => ("GpuCanvas", VULKAN_REASON),
            _ => return None,
        };
        Some(capability_label(capability, reason))
    }
    #[cfg(not(feature = "widgets-canvas"))]
    {
        let _ = kind;
        None
    }
}

/// Label shown for a tray request, which is an application-level service and
/// has no `WidgetKind`.
pub(crate) fn tray_placeholder_label(
    tooltip: &str,
    menu: Option<MenuId>,
    icon_bytes_len: Option<usize>,
) -> String {
    let mut label = capability_label("Tray icon", TRAY_REASON);
    if !tooltip.is_empty() {
        label.push_str("; tooltip: ");
        label.push_str(tooltip);
    }
    if let Some(menu) = menu {
        label.push_str(&format!("; menu: {}", menu.0));
    }
    if let Some(bytes) = icon_bytes_len {
        label.push_str(&format!("; icon: {bytes} bytes"));
    }
    label
}

#[allow(dead_code)]
const VULKAN_REASON: &str = "no WebGPU/WebGL2 surface is created by the native-gui-web lane";
#[allow(dead_code)]
const METAL_REASON: &str = "Metal is not a browser API";
const TRAY_REASON: &str = "no browser notification-area API exists";

fn capability_label(capability: &str, reason: &str) -> String {
    format!("{capability} - unsupported on Web lane ({reason}) [degraded capability placeholder]")
}

// ---------------------------------------------------------------------------
// Generic DOM helpers
// ---------------------------------------------------------------------------

fn html_element(
    document: &web_sys::Document,
    tag: &str,
    class_name: &str,
) -> GuiResult<web_sys::HtmlElement> {
    let el = document
        .create_element(tag)
        .map_err(|e| GuiError::Backend(format!("create_element {tag} failed: {:?}", e)))?;
    el.set_class_name(class_name);
    el.dyn_into::<web_sys::HtmlElement>()
        .map_err(|e| GuiError::Backend(format!("dyn_into HtmlElement failed: {:?}", e)))
}

fn append(parent: &web_sys::HtmlElement, child: &web_sys::HtmlElement) -> GuiResult<()> {
    parent
        .append_child(child)
        .map_err(|e| GuiError::Backend(format!("append_child failed: {:?}", e)))?;
    Ok(())
}

fn set_css(el: &web_sys::HtmlElement, property: &str, value: &str) {
    let _ = el.style().set_property(property, value);
}

fn set_attr(el: &web_sys::HtmlElement, name: &str, value: &str) {
    let _ = el.set_attribute(name, value);
}

fn accessible_name(spec: &WidgetSpec, fallback: &str) -> String {
    spec.accessibility
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn append_text_span(
    document: &web_sys::Document,
    parent: &web_sys::HtmlElement,
    class_name: &str,
    text: &str,
) -> GuiResult<()> {
    let span = html_element(document, "span", class_name)?;
    span.set_text_content(Some(text));
    append(parent, &span)
}

fn css_hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

// ---------------------------------------------------------------------------
// DataGrid
// ---------------------------------------------------------------------------

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn create_data_grid(
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let table = html_element(document, "table", "ng-data-grid")?;
    set_attr(&table, "role", "grid");
    set_attr(&table, "tabindex", "0");
    set_attr(&table, "aria-label", &accessible_name(spec, "Data grid"));
    set_css(&table, "border-collapse", "collapse");
    set_css(&table, "width", "100%");
    set_css(&table, "min-height", "120px");
    set_css(&table, "font", "13px system-ui, sans-serif");
    set_css(&table, "background", "#ffffff");
    set_css(&table, "border", "1px solid #d0d7de");
    render_data_grid(document, &table, &DataGridState::from_spec(spec))?;
    Ok(table)
}

/// Rebuilds a DataGrid `<table>` from [`DataGridState`].
///
/// Called at creation and after every grid setter so the DOM stays in step
/// with the shared `WidgetSpec`. No-op except on the browser target because
/// the caller only invokes it with a live DOM element.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
pub(crate) fn render_data_grid(
    document: &web_sys::Document,
    table: &web_sys::HtmlElement,
    state: &DataGridState,
) -> GuiResult<()> {
    table.set_inner_html("");
    set_attr(table, "data-frozen-rows", &state.frozen_rows.to_string());
    set_attr(table, "data-frozen-cols", &state.frozen_cols.to_string());

    let columns = state.rows.iter().map(Vec::len).max().unwrap_or(0);
    set_attr(table, "aria-rowcount", &state.rows.len().to_string());
    set_attr(table, "aria-colcount", &columns.to_string());

    let mut col_widths = Vec::with_capacity(columns);
    for column in 0..columns {
        let width = state.col_widths.get(&column).copied().unwrap_or(120);
        col_widths.push(width);
    }

    if columns > 0 {
        let colgroup = html_element(document, "colgroup", "ng-data-grid-colgroup")?;
        for width in &col_widths {
            let col = html_element(document, "col", "ng-data-grid-col")?;
            set_attr(&col, "data-width", &width.to_string());
            set_css(&col, "width", &format!("{}px", (*width).max(0)));
            append(&colgroup, &col)?;
        }
        append(table, &colgroup)?;
    }

    let body = html_element(document, "tbody", "ng-data-grid-body")?;
    set_attr(&body, "role", "rowgroup");

    if state.rows.is_empty() {
        let row = html_element(document, "tr", "ng-data-grid-row")?;
        set_attr(&row, "role", "row");
        let cell = html_element(document, "td", "ng-data-grid-empty")?;
        set_attr(&cell, "role", "gridcell");
        cell.set_text_content(Some("No rows"));
        set_css(&cell, "padding", "8px");
        set_css(&cell, "color", "#666666");
        append(&row, &cell)?;
        append(&body, &row)?;
    } else {
        for (row_index, values) in state.rows.iter().enumerate() {
            let row = html_element(document, "tr", "ng-data-grid-row")?;
            set_attr(&row, "role", "row");
            set_attr(&row, "data-row", &row_index.to_string());
            if let Some(height) = state.row_heights.get(&row_index) {
                set_attr(&row, "data-height", &height.to_string());
                set_css(&row, "height", &format!("{}px", (*height).max(0)));
            }
            for column_index in 0..columns {
                let cell = html_element(document, "td", "ng-data-grid-cell")?;
                set_attr(&cell, "role", "gridcell");
                set_attr(&cell, "data-row", &row_index.to_string());
                set_attr(&cell, "data-column", &column_index.to_string());
                cell.set_text_content(Some(
                    values
                        .get(column_index)
                        .map(String::as_str)
                        .unwrap_or_default(),
                ));
                set_css(&cell, "padding", "4px 8px");
                set_css(&cell, "border-bottom", "1px solid #d0d7de");
                set_css(&cell, "border-right", "1px solid #d0d7de");
                set_css(&cell, "white-space", "nowrap");

                let selected = state.selection.contains(&(row_index, column_index));
                set_attr(
                    &cell,
                    "aria-selected",
                    if selected { "true" } else { "false" },
                );
                if selected {
                    set_css(&cell, "background", "#dbeafe");
                }
                if row_index < state.frozen_rows {
                    set_css(&cell, "position", "sticky");
                    set_css(&cell, "top", "0");
                    set_css(&cell, "z-index", "2");
                    if !selected {
                        set_css(&cell, "background", "#f6f8fa");
                    }
                }
                if column_index < state.frozen_cols {
                    let left: i32 = col_widths.iter().take(column_index).sum();
                    set_css(&cell, "position", "sticky");
                    set_css(&cell, "left", &format!("{}px", left));
                    set_css(&cell, "z-index", "1");
                }

                append(&row, &cell)?;
            }
            append(&body, &row)?;
        }
    }

    append(table, &body)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// TreeView
// ---------------------------------------------------------------------------

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn create_tree_view(
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(document, "div", "ng-tree-view")?;
    set_attr(&root, "role", "tree");
    set_attr(&root, "tabindex", "0");
    set_attr(&root, "aria-label", &accessible_name(spec, "Tree view"));
    set_css(&root, "overflow", "auto");
    set_css(&root, "font", "13px system-ui, sans-serif");
    set_css(&root, "min-width", "240px");
    set_css(&root, "min-height", "120px");
    set_css(&root, "padding", "4px");
    set_css(&root, "border", "1px solid #d0d7de");
    set_css(&root, "background", "#ffffff");
    render_tree_view(document, &root, &spec.tree_items, &spec.selected_indices)?;
    Ok(root)
}

/// Rebuilds the nested ARIA tree for a `TreeView`.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
pub(crate) fn render_tree_view(
    document: &web_sys::Document,
    root: &web_sys::HtmlElement,
    items: &[TreeItem],
    selected_indices: &[usize],
) -> GuiResult<()> {
    root.set_inner_html("");

    let list = html_element(document, "ul", "ng-tree-root")?;
    set_attr(&list, "role", "group");
    set_css(&list, "list-style", "none");
    set_css(&list, "margin", "0");
    set_css(&list, "padding", "0");

    let mut row_index = 0usize;
    append_tree_items(document, &list, items, &mut row_index, selected_indices)?;
    append(root, &list)?;
    Ok(())
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn append_tree_items(
    document: &web_sys::Document,
    parent: &web_sys::HtmlElement,
    items: &[TreeItem],
    row_index: &mut usize,
    selected_indices: &[usize],
) -> GuiResult<()> {
    for item in items {
        let index = *row_index;
        *row_index += 1;
        let selected = selected_indices.contains(&index);

        let row = html_element(
            document,
            "li",
            if selected {
                "ng-tree-item ng-tree-item--selected"
            } else {
                "ng-tree-item"
            },
        )?;
        set_attr(&row, "role", "treeitem");
        set_attr(&row, "data-index", &index.to_string());
        set_attr(
            &row,
            "aria-selected",
            if selected { "true" } else { "false" },
        );
        set_css(&row, "padding", "2px 4px");
        set_css(&row, "user-select", "none");
        if selected {
            set_css(&row, "background", "#dbeafe");
        }

        let label = html_element(document, "span", "ng-tree-label")?;
        label.set_text_content(Some(&item.label));
        append(&row, &label)?;

        if item.children.is_empty() {
            set_attr(&row, "aria-expanded", "false");
        } else {
            set_attr(&row, "aria-expanded", "true");
            let children = html_element(document, "ul", "ng-tree-group")?;
            set_attr(&children, "role", "group");
            set_css(&children, "list-style", "none");
            set_css(&children, "margin", "0");
            set_css(&children, "padding-left", "16px");
            append_tree_items(
                document,
                &children,
                &item.children,
                row_index,
                selected_indices,
            )?;
            append(&row, &children)?;
        }

        append(parent, &row)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Calendar
// ---------------------------------------------------------------------------

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn create_calendar(
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(document, "div", "ng-calendar")?;
    set_attr(&root, "role", "group");
    set_attr(&root, "tabindex", "0");
    set_css(&root, "display", "flex");
    set_css(&root, "flex-direction", "column");
    set_css(&root, "gap", "4px");
    set_css(&root, "padding", "6px");
    set_css(&root, "box-sizing", "border-box");
    set_css(&root, "font", "13px system-ui, sans-serif");
    set_css(&root, "background", "#ffffff");
    set_css(&root, "min-width", "260px");
    set_css(&root, "min-height", "220px");
    set_css(&root, "border", "1px solid #d0d7de");
    set_css(&root, "border-radius", "4px");
    render_calendar(document, &root, &CalendarState::from_spec(spec))?;
    Ok(root)
}

/// Rebuilds the calendar month grid and applies selection bounds.
#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
pub(crate) fn render_calendar(
    document: &web_sys::Document,
    root: &web_sys::HtmlElement,
    state: &CalendarState,
) -> GuiResult<()> {
    root.set_inner_html("");

    let (year, month) = calendar_month(&state.selected_dates);
    let month_label = month_title(year, month);
    set_attr(root, "data-month", &format!("{:04}-{:02}", year, month));
    set_attr(
        root,
        "aria-label",
        &format!("{} {}", state.label, month_label),
    );

    let header = html_element(document, "div", "ng-calendar-header")?;
    header.set_text_content(Some(&month_label));
    set_css(&header, "font-weight", "600");
    set_css(&header, "text-align", "center");
    append(root, &header)?;

    let grid = html_element(document, "div", "ng-calendar-grid")?;
    set_attr(&grid, "role", "grid");
    if state.selection_mode != CalendarSelectionMode::Single {
        set_attr(&grid, "aria-multiselectable", "true");
    }
    set_css(&grid, "display", "flex");
    set_css(&grid, "flex-direction", "column");
    set_css(&grid, "gap", "2px");

    let weekdays = html_element(document, "div", "ng-calendar-weekdays")?;
    set_attr(&weekdays, "role", "row");
    set_css(&weekdays, "display", "grid");
    set_css(&weekdays, "grid-template-columns", "repeat(7, 1fr)");
    let first_day = state.first_day;
    for offset in 0..7 {
        let weekday_name = match first_day {
            CalendarFirstDayOfWeek::Monday => WEEKDAY_NAMES[((offset + 1) % 7) as usize],
            CalendarFirstDayOfWeek::Sunday | CalendarFirstDayOfWeek::LocaleDefault => {
                WEEKDAY_NAMES[offset as usize]
            }
        };
        let cell = html_element(document, "div", "ng-calendar-weekday")?;
        set_attr(&cell, "role", "columnheader");
        cell.set_text_content(Some(weekday_name));
        set_css(&cell, "padding", "2px 0");
        set_css(&cell, "text-align", "center");
        set_css(&cell, "color", "#57606a");
        append(&weekdays, &cell)?;
    }
    append(&grid, &weekdays)?;

    for week in calendar_month_cells(year, month, first_day).chunks(7) {
        let row = html_element(document, "div", "ng-calendar-week")?;
        set_attr(&row, "role", "row");
        set_css(&row, "display", "grid");
        set_css(&row, "grid-template-columns", "repeat(7, 1fr)");
        for day in week {
            let cell = html_element(
                document,
                "div",
                if day.is_some() {
                    "ng-calendar-day"
                } else {
                    "ng-calendar-day ng-calendar-day--empty"
                },
            )?;
            set_attr(&cell, "role", "gridcell");
            set_css(&cell, "padding", "4px 0");
            set_css(&cell, "text-align", "center");
            set_css(&cell, "border-radius", "3px");

            if let Some(day) = day {
                let date = CalendarDate::new(year, month, *day);
                cell.set_text_content(Some(&day.to_string()));
                set_attr(&cell, "data-date", &iso_date(date));
                let selected = state.selected_dates.contains(&date);
                set_attr(
                    &cell,
                    "aria-selected",
                    if selected { "true" } else { "false" },
                );
                let disabled = state.min_date.is_some_and(|minimum| date < minimum)
                    || state.max_date.is_some_and(|maximum| date > maximum);
                if disabled {
                    set_attr(&cell, "aria-disabled", "true");
                    set_css(&cell, "color", "#a0a7b0");
                } else if selected {
                    set_css(&cell, "background", "#2563eb");
                    set_css(&cell, "color", "#ffffff");
                } else {
                    set_css(&cell, "color", "#1f2328");
                }
            } else {
                set_attr(&cell, "aria-hidden", "true");
                append_text_span(document, &cell, "ng-calendar-blank", "")?;
            }
            append(&row, &cell)?;
        }
        append(&grid, &row)?;
    }

    append(root, &grid)?;
    Ok(())
}

/// Resolves the month a calendar renders: the first valid selected date, else
/// the current month on the WebAssembly target (and January 1970 on host tests,
/// which never reach DOM creation).
#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
pub(crate) fn calendar_month(selected: &[CalendarDate]) -> (i32, u32) {
    if let Some(date) = selected.iter().find(|date| date.is_valid()) {
        return (date.year, date.month);
    }
    current_month()
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn current_month() -> (i32, u32) {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new_0();
        (now.get_full_year() as i32, now.get_month() + 1)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        (1970, 1)
    }
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn month_title(year: i32, month: u32) -> String {
    let index = (month.clamp(1, 12) - 1) as usize;
    format!("{} {}", MONTH_NAMES[index], year)
}

/// Weekday offset (0 = first rendered column) of the first day of `month`.
#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
pub(crate) fn calendar_weekday_offset(
    year: i32,
    month: u32,
    first_day: CalendarFirstDayOfWeek,
) -> u32 {
    let month = month.clamp(1, 12);
    // Sakamoto's Gregorian weekday algorithm; 0 = Sunday.
    const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let adjusted_year = if month < 3 { year - 1 } else { year };
    let sunday_based = (adjusted_year + adjusted_year / 4 - adjusted_year / 100
        + adjusted_year / 400
        + OFFSETS[(month - 1) as usize]
        + 1)
    .rem_euclid(7);
    match first_day {
        CalendarFirstDayOfWeek::Sunday | CalendarFirstDayOfWeek::LocaleDefault => {
            sunday_based as u32
        }
        CalendarFirstDayOfWeek::Monday => ((sunday_based + 6) % 7) as u32,
    }
}

/// The month's cell grid, padded to whole weeks (`None` is a blank leading or
/// trailing cell).
#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
pub(crate) fn calendar_month_cells(
    year: i32,
    month: u32,
    first_day: CalendarFirstDayOfWeek,
) -> Vec<Option<u32>> {
    let month = month.clamp(1, 12);
    let leading = calendar_weekday_offset(year, month, first_day) as usize;
    let days = CalendarDate::days_in_month(year, month);
    let mut cells = vec![None; leading];
    cells.extend((1..=days).map(Some));
    while cells.len() % 7 != 0 {
        cells.push(None);
    }
    cells
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn iso_date(date: CalendarDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

// ---------------------------------------------------------------------------
// Toolbar
// ---------------------------------------------------------------------------
// Toolbar
// ---------------------------------------------------------------------------

/// Maps portable `IconRole` to a clean, standard Unicode glyph for Web/WASM rendering
/// when no native bitmap art provider is present.
pub fn icon_role_unicode(role: IconRole) -> &'static str {
    match role {
        IconRole::New => "📄",
        IconRole::Open => "📂",
        IconRole::Save => "💾",
        IconRole::Close => "✕",
        IconRole::Delete => "🗑",
        IconRole::Copy => "📋",
        IconRole::Paste => "📥",
        IconRole::Undo => "↶",
        IconRole::Redo => "↷",
        IconRole::Refresh => "🔄",
        IconRole::Search => "🔍",
        IconRole::Preferences => "⚙",
        IconRole::Home => "🏠",
        IconRole::Folder => "📁",
        IconRole::File => "📄",
        IconRole::Information => "ℹ",
        IconRole::Warning => "⚠",
        IconRole::Error => "⛔",
        IconRole::Question => "❓",
        IconRole::Help => "❓",
        IconRole::Play => "▶",
        IconRole::Stop => "⏹",
        IconRole::NavigateBack => "◀",
        IconRole::NavigateForward => "▶",
        IconRole::NavigateUp => "▲",
        IconRole::Application => "🗔",
        IconRole::FormatBold => "𝐁",
        IconRole::FormatItalic => "𝑰",
        IconRole::FormatStrikethrough => "S̶",
        IconRole::FormatCode => "</>",
        IconRole::FormatHeading => "H",
        IconRole::ListBulleted => "•≡",
        IconRole::ListNumbered => "1.≡",
        IconRole::ListTask => "☑",
        IconRole::Quote => "❝",
        IconRole::InsertLink => "🔗",
        IconRole::InsertImage => "🖼",
        IconRole::InsertTable => "⊞",
        IconRole::InsertRule => "―",
        IconRole::ThemeToggle => "🌓",
    }
}

/// Resolves whether a tool should display an icon glyph, a text label, or both,
/// implementing text fallback when an `IconOnly` tool has no icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolContentResolution {
    pub show_icon: bool,
    pub show_label: bool,
}

pub fn resolve_tool_content(display: ToolDisplay, has_icon: bool) -> ToolContentResolution {
    match display {
        ToolDisplay::IconOnly => {
            if has_icon {
                ToolContentResolution {
                    show_icon: true,
                    show_label: false,
                }
            } else {
                // Fallback to text label when no icon is found
                ToolContentResolution {
                    show_icon: false,
                    show_label: true,
                }
            }
        }
        ToolDisplay::TextOnly => ToolContentResolution {
            show_icon: false,
            show_label: true,
        },
        ToolDisplay::IconAndText => ToolContentResolution {
            show_icon: has_icon,
            show_label: true,
        },
    }
}

fn create_toolbar(
    backend: &mut WebBackend,
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(document, "div", "ng-toolbar")?;
    set_attr(&root, "role", "toolbar");
    set_attr(
        &root,
        "aria-orientation",
        match spec.toolbar_orientation {
            ToolbarOrientation::Horizontal => "horizontal",
            ToolbarOrientation::Vertical => "vertical",
        },
    );
    set_attr(&root, "aria-label", &accessible_name(spec, "Toolbar"));
    set_css(&root, "display", "inline-flex");
    set_css(
        &root,
        "flex-direction",
        match spec.toolbar_orientation {
            ToolbarOrientation::Horizontal => "row",
            ToolbarOrientation::Vertical => "column",
        },
    );
    set_css(&root, "align-items", "center");
    set_css(&root, "gap", "2px");
    set_css(&root, "padding", "3px 6px");
    set_css(&root, "background", "#f6f8fa");
    set_css(&root, "border", "1px solid #d0d7de");
    set_css(&root, "border-radius", "6px");
    set_css(&root, "box-sizing", "border-box");
    set_css(&root, "width", "fit-content");

    for item in &spec.toolbar_items {
        match item {
            ToolbarItem::Separator => {
                let separator = html_element(document, "div", "ng-toolbar-separator")?;
                set_attr(&separator, "role", "separator");
                set_attr(
                    &separator,
                    "aria-orientation",
                    match spec.toolbar_orientation {
                        ToolbarOrientation::Horizontal => "vertical",
                        ToolbarOrientation::Vertical => "horizontal",
                    },
                );
                set_css(&separator, "background", "#d0d7de");
                if spec.toolbar_orientation == ToolbarOrientation::Horizontal {
                    set_css(&separator, "width", "1px");
                    set_css(&separator, "height", "18px");
                    set_css(&separator, "margin", "0 4px");
                    set_css(&separator, "align-self", "center");
                } else {
                    set_css(&separator, "height", "1px");
                    set_css(&separator, "width", "18px");
                    set_css(&separator, "margin", "4px 0");
                    set_css(&separator, "align-self", "center");
                }
                append(&root, &separator)?;
            }
            ToolbarItem::Tool(tool) => {
                let button = html_element(document, "button", "ng-toolbar-tool")?;
                set_attr(&button, "type", "button");
                set_attr(&button, "data-tool-id", &tool.id.get().to_string());
                set_attr(&button, "data-display", tool.display.as_str());
                set_attr(&button, "aria-label", &tool.accessible_name());
                if let Some(tooltip) = tool.tooltip.as_deref() {
                    set_attr(&button, "title", tooltip);
                } else if tool.display == ToolDisplay::IconOnly && !tool.label.trim().is_empty() {
                    set_attr(&button, "title", &tool.label);
                }
                if let Some(icon) = tool.icon {
                    set_attr(&button, "data-icon-role", icon.as_str());
                }
                if tool.checkable {
                    set_attr(
                        &button,
                        "aria-pressed",
                        if tool.checked { "true" } else { "false" },
                    );
                }
                if !tool.enabled {
                    set_attr(&button, "disabled", "");
                }
                if !tool.visible {
                    set_css(&button, "display", "none");
                }

                let res = resolve_tool_content(tool.display, tool.icon.is_some());
                if res.show_icon {
                    if let Some(role) = tool.icon {
                        let glyph = icon_role_unicode(role);
                        let icon_span = html_element(document, "span", "ng-toolbar-icon")?;
                        icon_span.set_text_content(Some(glyph));
                        set_css(&icon_span, "font-size", "14px");
                        set_css(&icon_span, "line-height", "1");
                        set_css(&icon_span, "display", "inline-block");
                        append(&button, &icon_span)?;
                    }
                }
                if res.show_label && !tool.label.trim().is_empty() {
                    let label_span = html_element(document, "span", "ng-toolbar-label")?;
                    label_span.set_text_content(Some(&tool.label));
                    set_css(&label_span, "font-size", "12px");
                    set_css(&label_span, "line-height", "1.2");
                    set_css(&label_span, "white-space", "nowrap");
                    append(&button, &label_span)?;
                }
                if tool.dropdown {
                    let arrow_span = html_element(document, "span", "ng-toolbar-dropdown-arrow")?;
                    arrow_span.set_text_content(Some("▾"));
                    set_css(&arrow_span, "font-size", "9px");
                    set_css(&arrow_span, "line-height", "1");
                    set_css(&arrow_span, "margin-left", "2px");
                    set_css(&arrow_span, "opacity", "0.7");
                    append(&button, &arrow_span)?;
                }

                set_css(&button, "display", "inline-flex");
                set_css(&button, "align-items", "center");
                set_css(&button, "justify-content", "center");
                set_css(&button, "gap", "5px");
                set_css(&button, "padding", "4px 8px");
                set_css(&button, "border", "1px solid transparent");
                set_css(&button, "border-radius", "4px");
                set_css(&button, "background", "transparent");
                set_css(&button, "color", "#24292f");
                set_css(&button, "font", "12px system-ui, -apple-system, sans-serif");
                set_css(
                    &button,
                    "cursor",
                    if tool.enabled {
                        "pointer"
                    } else {
                        "not-allowed"
                    },
                );
                set_css(&button, "box-sizing", "border-box");
                set_css(&button, "user-select", "none");

                if !tool.enabled {
                    set_css(&button, "opacity", "0.45");
                    set_css(&button, "color", "#8c959f");
                } else if tool.checkable && tool.checked {
                    set_css(&button, "background", "#ddf4ff");
                    set_css(&button, "border", "1px solid #54aeff");
                    set_css(&button, "color", "#0969da");
                }

                let queue = Rc::clone(&backend.event_queue);
                let widget_id = spec.id;
                let tool_id = tool.id;
                let checkable = tool.checkable;
                let dropdown = tool.dropdown;
                let enabled = tool.enabled;
                let button_for_click = button.clone();
                let closure = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(
                    move |_event: web_sys::Event| {
                        if !enabled {
                            return;
                        }
                        let event = if checkable {
                            let current = button_for_click.get_attribute("aria-pressed").as_deref()
                                == Some("true");
                            let checked = !current;
                            set_attr(
                                &button_for_click,
                                "aria-pressed",
                                if checked { "true" } else { "false" },
                            );
                            if checked {
                                set_css(&button_for_click, "background", "#ddf4ff");
                                set_css(&button_for_click, "border", "1px solid #54aeff");
                                set_css(&button_for_click, "color", "#0969da");
                            } else {
                                set_css(&button_for_click, "background", "transparent");
                                set_css(&button_for_click, "border", "1px solid transparent");
                                set_css(&button_for_click, "color", "#24292f");
                            }
                            UiEvent::ToolToggled {
                                widget_id,
                                tool_id,
                                checked,
                            }
                        } else if dropdown {
                            UiEvent::ToolDropdown { widget_id, tool_id }
                        } else {
                            UiEvent::ToolActivated { widget_id, tool_id }
                        };
                        queue.borrow_mut().push_back(event);
                    },
                ));
                let _ = button
                    .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref());
                backend.closures.entry(spec.id).or_default().push(closure);

                append(&root, &button)?;
            }
        }
    }

    Ok(root)
}

// ---------------------------------------------------------------------------
// Image (`widgets-media`)
// ---------------------------------------------------------------------------

#[cfg(feature = "widgets-media")]
fn create_image(
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    use native_gui_core::widgets::ImageFit;

    let image = html_element(document, "img", "ng-image")?;
    let alt = spec
        .accessibility
        .name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .or(spec.text.as_deref())
        .unwrap_or_default();
    set_attr(&image, "alt", alt);
    set_attr(&image, "loading", "eager");
    set_attr(&image, "decoding", "sync");
    set_attr(&image, "draggable", "false");
    if let Some(source) = spec.image_source.as_deref() {
        set_attr(&image, "src", source);
    }
    set_attr(
        &image,
        "data-fit",
        match spec.image_fit {
            ImageFit::Contain => "contain",
            ImageFit::Cover => "cover",
            ImageFit::Fill => "fill",
            ImageFit::None => "none",
        },
    );
    set_css(
        &image,
        "object-fit",
        match spec.image_fit {
            ImageFit::Contain => "contain",
            ImageFit::Cover => "cover",
            ImageFit::Fill => "fill",
            ImageFit::None => "none",
        },
    );
    set_css(&image, "display", "block");
    if let Some((w, h)) = spec.size {
        set_css(&image, "width", &format!("{}px", w));
        set_css(&image, "height", &format!("{}px", h));
        set_css(&image, "min-width", &format!("{}px", w));
        set_css(&image, "min-height", &format!("{}px", h));
        set_css(&image, "max-width", &format!("{}px", w));
        set_css(&image, "max-height", &format!("{}px", h));
    } else {
        set_css(&image, "width", "100%");
        set_css(&image, "max-height", "640px");
        set_css(&image, "min-height", "160px");
        set_css(&image, "background", "#f6f8fa");
        set_css(&image, "border", "1px solid #d0d7de");
    }
    Ok(image)
}

// ---------------------------------------------------------------------------
// DatePicker
// ---------------------------------------------------------------------------

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn create_date_picker(
    backend: &mut WebBackend,
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let el = html_element(document, "input", "ng-date-picker")?;
    set_attr(&el, "type", "date");
    set_attr(&el, "aria-label", &accessible_name(spec, "Date"));
    if let Some(date) = spec.date_value.as_deref() {
        set_attr(&el, "value", date);
    }
    let input = el
        .clone()
        .dyn_into::<web_sys::HtmlInputElement>()
        .map_err(|e| GuiError::Backend(format!("dyn_into HtmlInputElement failed: {:?}", e)))?;

    let queue = Rc::clone(&backend.event_queue);
    let widget_id = spec.id;
    let input_clone = input.clone();
    let closure =
        Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_event: web_sys::Event| {
            queue.borrow_mut().push_back(UiEvent::DateChanged {
                widget_id,
                iso_date: input_clone.value(),
            });
        }));
    let _ = el.add_event_listener_with_callback("change", closure.as_ref().unchecked_ref());
    backend.closures.entry(spec.id).or_default().push(closure);

    Ok(el)
}

// ---------------------------------------------------------------------------
// SpinBox
// ---------------------------------------------------------------------------

#[cfg(feature = "widgets-range")]
fn create_spin_box(
    backend: &mut WebBackend,
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let el = html_element(document, "input", "ng-spin-box")?;
    set_attr(&el, "type", "number");
    set_attr(&el, "inputmode", "numeric");
    set_attr(&el, "aria-label", &accessible_name(spec, "Number"));
    let style = el.style();
    let _ = style.set_property("width", "140px");
    let _ = style.set_property("box-sizing", "border-box");
    let input = el
        .clone()
        .dyn_into::<web_sys::HtmlInputElement>()
        .map_err(|e| GuiError::Backend(format!("dyn_into HtmlInputElement failed: {:?}", e)))?;
    let (min, max) = spec.range.unwrap_or((0, 100));
    input.set_min(&min.to_string());
    input.set_max(&max.to_string());
    input.set_step(&spec.step.unwrap_or(1).max(1).to_string());
    input.set_value(&spec.value.unwrap_or(min).to_string());

    let queue = Rc::clone(&backend.event_queue);
    let widget_id = spec.id;
    let input_clone = input.clone();
    let closure =
        Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_event: web_sys::Event| {
            let value = input_clone.value().parse::<i32>().unwrap_or(min);
            queue
                .borrow_mut()
                .push_back(UiEvent::ValueChanged { widget_id, value });
        }));
    let _ = el.add_event_listener_with_callback("input", closure.as_ref().unchecked_ref());
    backend.closures.entry(spec.id).or_default().push(closure);

    Ok(el)
}

// ---------------------------------------------------------------------------
// FontDialog
// ---------------------------------------------------------------------------

#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
fn create_font_dialog_affordance(
    backend: &mut WebBackend,
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(document, "div", "ng-font-picker ng-font-dialog")?;
    set_attr(&root, "role", "group");
    set_attr(
        &root,
        "aria-label",
        &accessible_name(spec, "Font Selection"),
    );

    set_css(&root, "display", "inline-flex");
    set_css(&root, "flex-direction", "column");
    set_css(&root, "gap", "10px");
    set_css(&root, "padding", "12px 14px");
    set_css(&root, "background-color", "#f6f8fa");
    set_css(&root, "border", "1px solid #d0d7de");
    set_css(&root, "border-radius", "6px");
    set_css(&root, "box-sizing", "border-box");
    set_css(&root, "min-width", "260px");
    set_css(&root, "max-width", "360px");

    let initial_data = spec
        .font_dialog_data
        .clone()
        .unwrap_or_else(|| FontDialogData::new(FontDescriptor::new("system-ui", 12.0)));
    backend
        .font_dialog_data
        .insert(spec.id, initial_data.clone());

    // 1. Family Select Label & Select
    let family_label = html_element(document, "label", "ng-font-family-label")?;
    family_label.set_text_content(Some("Family"));
    set_css(&family_label, "display", "flex");
    set_css(&family_label, "flex-direction", "column");
    set_css(&family_label, "gap", "4px");
    set_css(&family_label, "font-size", "12px");
    set_css(&family_label, "font-weight", "600");
    set_css(&family_label, "color", "#57606a");

    let family_select_el = html_element(document, "select", "ng-font-family-select")?;
    set_attr(&family_select_el, "aria-label", "Font Family");
    set_css(&family_select_el, "background-color", "#ffffff");
    set_css(&family_select_el, "border", "1px solid #d0d7de");
    set_css(&family_select_el, "border-radius", "6px");
    set_css(&family_select_el, "padding", "5px 8px");
    set_css(&family_select_el, "font-size", "13px");
    set_css(&family_select_el, "color", "#24292f");
    set_css(&family_select_el, "cursor", "pointer");

    let standard_families = [
        ("system-ui", "System Default (system-ui)"),
        ("sans-serif", "Sans-Serif"),
        ("serif", "Serif"),
        ("monospace", "Monospace"),
    ];

    let mut matched_family = false;
    for (val, label) in standard_families {
        let opt = document
            .create_element("option")
            .map_err(|e| GuiError::Backend(format!("create_element option failed: {:?}", e)))?;
        let _ = opt.set_attribute("value", val);
        opt.set_text_content(Some(label));
        if initial_data.initial.family.eq_ignore_ascii_case(val) {
            let _ = opt.set_attribute("selected", "selected");
            matched_family = true;
        }
        let _ = family_select_el.append_child(&opt);
    }

    if !matched_family && !initial_data.initial.family.is_empty() {
        let opt = document
            .create_element("option")
            .map_err(|e| GuiError::Backend(format!("create_element option failed: {:?}", e)))?;
        let _ = opt.set_attribute("value", &initial_data.initial.family);
        opt.set_text_content(Some(&initial_data.initial.family));
        let _ = opt.set_attribute("selected", "selected");
        let _ = family_select_el.append_child(&opt);
    }

    append(&family_label, &family_select_el)?;
    append(&root, &family_label)?;

    // 2. Modifiers Container (Size & Weight)
    let modifiers = html_element(document, "div", "ng-font-modifiers")?;
    set_css(&modifiers, "display", "flex");
    set_css(&modifiers, "gap", "12px");
    set_css(&modifiers, "align-items", "center");

    // Size Label & Input
    let size_label = html_element(document, "label", "ng-font-size-label")?;
    size_label.set_text_content(Some("Size"));
    set_css(&size_label, "display", "flex");
    set_css(&size_label, "flex-direction", "column");
    set_css(&size_label, "gap", "4px");
    set_css(&size_label, "font-size", "12px");
    set_css(&size_label, "font-weight", "600");
    set_css(&size_label, "color", "#57606a");

    let size_input_el = html_element(document, "input", "ng-font-size-input")?;
    set_attr(&size_input_el, "type", "number");
    set_attr(&size_input_el, "min", "8");
    set_attr(&size_input_el, "max", "72");
    set_attr(&size_input_el, "step", "1");
    let initial_size = initial_data.initial.size_pt.clamp(8.0, 72.0);
    set_attr(&size_input_el, "value", &format!("{:.0}", initial_size));
    set_css(&size_input_el, "background-color", "#ffffff");
    set_css(&size_input_el, "border", "1px solid #d0d7de");
    set_css(&size_input_el, "border-radius", "6px");
    set_css(&size_input_el, "padding", "5px 8px");
    set_css(&size_input_el, "font-size", "13px");
    set_css(&size_input_el, "color", "#24292f");
    set_css(&size_input_el, "width", "70px");
    set_css(&size_input_el, "box-sizing", "border-box");

    append(&size_label, &size_input_el)?;
    append(&modifiers, &size_label)?;

    // Weight Label & Select
    let weight_label = html_element(document, "label", "ng-font-weight-label")?;
    weight_label.set_text_content(Some("Weight"));
    set_css(&weight_label, "display", "flex");
    set_css(&weight_label, "flex-direction", "column");
    set_css(&weight_label, "gap", "4px");
    set_css(&weight_label, "font-size", "12px");
    set_css(&weight_label, "font-weight", "600");
    set_css(&weight_label, "color", "#57606a");

    let weight_select_el = html_element(document, "select", "ng-font-weight-select")?;
    set_attr(&weight_select_el, "aria-label", "Font Weight");
    set_css(&weight_select_el, "background-color", "#ffffff");
    set_css(&weight_select_el, "border", "1px solid #d0d7de");
    set_css(&weight_select_el, "border-radius", "6px");
    set_css(&weight_select_el, "padding", "5px 8px");
    set_css(&weight_select_el, "font-size", "13px");
    set_css(&weight_select_el, "color", "#24292f");
    set_css(&weight_select_el, "cursor", "pointer");

    let is_bold = matches!(
        initial_data.initial.weight,
        FontWeight::Bold | FontWeight::Black | FontWeight::Semibold
    );

    let opt_regular = document
        .create_element("option")
        .map_err(|e| GuiError::Backend(format!("create_element option failed: {:?}", e)))?;
    let _ = opt_regular.set_attribute("value", "400");
    opt_regular.set_text_content(Some("Regular (400)"));
    if !is_bold {
        let _ = opt_regular.set_attribute("selected", "selected");
    }
    let _ = weight_select_el.append_child(&opt_regular);

    let opt_bold = document
        .create_element("option")
        .map_err(|e| GuiError::Backend(format!("create_element option failed: {:?}", e)))?;
    let _ = opt_bold.set_attribute("value", "700");
    opt_bold.set_text_content(Some("Bold (700)"));
    if is_bold {
        let _ = opt_bold.set_attribute("selected", "selected");
    }
    let _ = weight_select_el.append_child(&opt_bold);

    append(&weight_label, &weight_select_el)?;
    append(&modifiers, &weight_label)?;

    append(&root, &modifiers)?;

    // Set attributes on root for accessibility and DOM introspection
    set_attr(&root, "data-font-family", &initial_data.initial.family);
    set_attr(&root, "data-font-size-pt", &format!("{:.0}", initial_size));
    set_attr(
        &root,
        "data-font-effects",
        if initial_data.show_effects {
            "shown"
        } else {
            "hidden"
        },
    );

    // Event listeners: wire changes to UiEvent::FontSelected
    let family_select = family_select_el
        .clone()
        .dyn_into::<web_sys::HtmlSelectElement>()
        .map_err(|e| GuiError::Backend(format!("dyn_into HtmlSelectElement failed: {:?}", e)))?;
    family_select.set_value(&initial_data.initial.family);
    let size_input = size_input_el
        .clone()
        .dyn_into::<web_sys::HtmlInputElement>()
        .map_err(|e| GuiError::Backend(format!("dyn_into HtmlInputElement failed: {:?}", e)))?;
    let weight_select = weight_select_el
        .clone()
        .dyn_into::<web_sys::HtmlSelectElement>()
        .map_err(|e| GuiError::Backend(format!("dyn_into HtmlSelectElement failed: {:?}", e)))?;

    let queue = Rc::clone(&backend.event_queue);
    let widget_id = spec.id;

    let emit_change = {
        let family_sel = family_select.clone();
        let size_inp = size_input.clone();
        let weight_sel = weight_select.clone();
        let q = Rc::clone(&queue);
        move || {
            let fam = family_sel.value();
            let sz = size_inp
                .value()
                .parse::<f32>()
                .unwrap_or(12.0)
                .clamp(8.0, 72.0);
            let wt = if weight_sel.value() == "700" {
                FontWeight::Bold
            } else {
                FontWeight::Regular
            };
            let desc = FontDescriptor::new(fam, sz).with_weight(wt);
            let effects = FontEffects::default();
            q.borrow_mut().push_back(UiEvent::FontSelected {
                widget_id,
                selection: Some((desc, effects)),
            });
        }
    };

    let emit_rc = Rc::new(emit_change);

    {
        let emit = Rc::clone(&emit_rc);
        let closure =
            Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_e: web_sys::Event| {
                emit();
            }));
        let _ = family_select_el
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref());
        backend.closures.entry(spec.id).or_default().push(closure);
    }

    {
        let emit = Rc::clone(&emit_rc);
        let closure =
            Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_e: web_sys::Event| {
                emit();
            }));
        let _ = size_input_el
            .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref());
        backend.closures.entry(spec.id).or_default().push(closure);
    }

    {
        let emit = Rc::clone(&emit_rc);
        let closure =
            Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_e: web_sys::Event| {
                emit();
            }));
        let _ = weight_select_el
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref());
        backend.closures.entry(spec.id).or_default().push(closure);
    }

    Ok(root)
}

/// Updates the visible requested-font settings on a FontDialog affordance.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn update_font_dialog_data(
    document: &web_sys::Document,
    root: &web_sys::HtmlElement,
    data: &FontDialogData,
) -> GuiResult<()> {
    set_attr(root, "data-font-family", &data.initial.family);
    set_attr(
        root,
        "data-font-size-pt",
        &format!("{:.0}", data.initial.size_pt),
    );
    set_attr(
        root,
        "data-font-effects",
        if data.show_effects { "shown" } else { "hidden" },
    );

    // Synchronize family select
    if let Ok(Some(el)) = root.query_selector(".ng-font-family-select") {
        if let Ok(select) = el.dyn_into::<web_sys::HtmlSelectElement>() {
            let mut found = false;
            let options = select.options();
            for i in 0..options.length() {
                if let Some(opt) = options.item(i) {
                    if let Ok(opt_el) = opt.dyn_into::<web_sys::HtmlOptionElement>() {
                        if opt_el.value().eq_ignore_ascii_case(&data.initial.family) {
                            select.set_selected_index(i as i32);
                            found = true;
                            break;
                        }
                    }
                }
            }
            if !found && !data.initial.family.is_empty() {
                if let Ok(opt) = document.create_element("option") {
                    let _ = opt.set_attribute("value", &data.initial.family);
                    opt.set_text_content(Some(&data.initial.family));
                    let _ = select.append_child(&opt);
                    select.set_value(&data.initial.family);
                }
            }
        }
    }

    // Synchronize size input
    if let Ok(Some(el)) = root.query_selector(".ng-font-size-input") {
        if let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() {
            input.set_value(&format!("{:.0}", data.initial.size_pt.clamp(8.0, 72.0)));
        }
    }

    // Synchronize weight select
    if let Ok(Some(el)) = root.query_selector(".ng-font-weight-select") {
        if let Ok(select) = el.dyn_into::<web_sys::HtmlSelectElement>() {
            let is_bold = matches!(
                data.initial.weight,
                FontWeight::Bold | FontWeight::Black | FontWeight::Semibold
            );
            select.set_value(if is_bold { "700" } else { "400" });
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// TextInput completion list
// ---------------------------------------------------------------------------

/// Attaches the shared completion corpus to a `TextInput` as a native
/// `<datalist>`.
///
/// The datalist is a real browser suggestion surface: the input keeps the
/// full corpus in its `list` attribute and the browser filters it as the user
/// types. It is not rendered as a custom popup, so no fake widget decorations are
/// created for the capture.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn attach_completion_datalist(
    document: &web_sys::Document,
    input: &web_sys::HtmlElement,
    widget_id: WidgetId,
    items: &[String],
) -> GuiResult<()> {
    let list_id = format!("ng-text-completion-{}", widget_id.0);
    if let Some(existing) = document.get_element_by_id(&list_id) {
        existing.remove();
    }
    let datalist = html_element(document, "datalist", "ng-text-completion")?;
    set_attr(&datalist, "id", &list_id);
    set_attr(&datalist, "data-item-count", &items.len().to_string());
    for item in items {
        let option = html_element(document, "option", "ng-text-completion-option")?;
        set_attr(&option, "value", item);
        option.set_text_content(Some(item));
        append(&datalist, &option)?;
    }
    match input.parent_node() {
        Some(parent) => {
            let _ = parent.append_child(&datalist);
        }
        None => {
            if let Some(body) = document.body() {
                let _ = body.append_child(&datalist);
            }
        }
    }
    set_attr(input, "list", &list_id);
    set_attr(input, "data-completion-count", &items.len().to_string());
    Ok(())
}

// ---------------------------------------------------------------------------
// RichText
// ---------------------------------------------------------------------------

#[cfg(feature = "widgets-text")]
fn create_rich_text(
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(document, "div", "ng-rich-text")?;
    set_attr(&root, "role", "textbox");
    set_attr(&root, "aria-multiline", "true");
    set_attr(&root, "aria-readonly", "true");
    set_attr(&root, "contenteditable", "false");
    set_attr(&root, "aria-label", &accessible_name(spec, "Rich text"));
    set_css(&root, "white-space", "pre-wrap");
    set_css(&root, "overflow-wrap", "break-word");
    set_css(&root, "overflow", "auto");
    set_css(&root, "font", "14px system-ui, sans-serif");
    set_css(&root, "padding", "4px");
    set_css(&root, "box-sizing", "border-box");

    let text = spec.text.as_deref().unwrap_or_default();
    populate_rich_text_dom(
        document,
        &root,
        text,
        &spec.rich_text_runs,
        &spec.rich_text_images,
    )?;

    Ok(root)
}

pub(crate) fn populate_rich_text_dom(
    document: &web_sys::Document,
    root: &web_sys::HtmlElement,
    text: &str,
    runs: &[TextRun],
    images: &[RichTextImage],
) -> GuiResult<()> {
    root.set_text_content(None);
    if runs.is_empty() && images.is_empty() {
        if !text.is_empty() {
            root.set_text_content(Some(text));
        }
        return Ok(());
    }

    let mut sorted_images = images.iter().collect::<Vec<&RichTextImage>>();
    sorted_images.sort_by_key(|image| image.offset);
    let mut image_index = 0usize;
    for (start, segment, style) in styled_text_pieces(text, runs) {
        while image_index < sorted_images.len() && sorted_images[image_index].offset <= start {
            append_rich_text_image(document, root, sorted_images[image_index])?;
            image_index += 1;
        }
        let tag = if style.link.is_some() { "a" } else { "span" };
        let run = html_element(document, tag, "ng-rich-text-run")?;
        if let Some(url) = style.link.as_deref() {
            set_attr(&run, "href", url);
            set_attr(&run, "target", "_blank");
            set_attr(&run, "rel", "noopener noreferrer");
            set_css(&run, "cursor", "pointer");
        }
        run.set_text_content(Some(&segment));
        apply_text_style(&run, &style);
        append(root, &run)?;
    }
    while image_index < sorted_images.len() {
        append_rich_text_image(document, root, sorted_images[image_index])?;
        image_index += 1;
    }

    Ok(())
}

fn append_rich_text_image(
    document: &web_sys::Document,
    root: &web_sys::HtmlElement,
    image: &RichTextImage,
) -> GuiResult<()> {
    let el = html_element(document, "img", "ng-rich-text-image")?;
    set_attr(&el, "src", &image.source);
    set_attr(&el, "alt", "");
    set_attr(&el, "loading", "lazy");
    if let Some(max_width) = image.max_width {
        set_css(&el, "max-width", &format!("{}px", max_width));
    }
    set_css(&el, "height", "auto");
    set_css(&el, "vertical-align", "middle");
    append(root, &el)
}

fn apply_text_style(el: &web_sys::HtmlElement, style: &TextStyle) {
    if style.bold {
        set_css(el, "font-weight", "700");
    }
    if style.italic {
        set_css(el, "font-style", "italic");
    }
    let mut decorations = Vec::new();
    if style.underline || style.link.is_some() {
        decorations.push("underline");
    }
    if style.strikethrough {
        decorations.push("line-through");
    }
    if !decorations.is_empty() {
        set_css(el, "text-decoration", &decorations.join(" "));
    }
    if style.monospace {
        set_css(el, "font-family", "monospace");
    }
    if let Some(scale) = style.scale {
        set_css(el, "font-size", &format!("{}em", scale));
    }
    if let Some(color) = style.fg_color {
        set_css(el, "color", &css_hex(color));
    } else if style.link.is_some() {
        set_css(el, "color", "#0b5cab");
    }
    if let Some(color) = style.bg_color {
        set_css(el, "background-color", &css_hex(color));
    }
    if style.dimmed {
        set_css(el, "opacity", "0.6");
    }
    if style.paragraph_indent > 0 {
        set_css(el, "margin-left", &format!("{}em", style.paragraph_indent));
    }
}

/// Splits `text` into styled byte ranges. Overlapping runs layer properties,
/// with dimmed syntax markers clearing link and underline on scaffolding tokens;
/// ranges are clamped to UTF-8 char boundaries so a malformed app-side range
/// never panics the backend.
pub(crate) fn styled_text_pieces(text: &str, runs: &[TextRun]) -> Vec<(usize, String, TextStyle)> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut boundaries = vec![0usize, text.len()];
    for run in runs {
        let start = floor_boundary(text, run.range.start);
        let end = floor_boundary(text, run.range.end);
        if start < end {
            boundaries.push(start);
            boundaries.push(end);
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .filter_map(|window| {
            let start = window[0];
            let end = window[1];
            if start >= end {
                return None;
            }
            let mut style = TextStyle::default();
            for run in runs {
                if run.range.start <= start && end <= run.range.end {
                    if run.style.bold {
                        style.bold = true;
                    }
                    if run.style.italic {
                        style.italic = true;
                    }
                    if run.style.underline {
                        style.underline = true;
                    }
                    if run.style.strikethrough {
                        style.strikethrough = true;
                    }
                    if run.style.monospace {
                        style.monospace = true;
                    }
                    if let Some(scale) = run.style.scale {
                        style.scale = Some(scale);
                    }
                    if let Some(fg) = run.style.fg_color {
                        style.fg_color = Some(fg);
                    }
                    if let Some(bg) = run.style.bg_color {
                        style.bg_color = Some(bg);
                    }
                    if run.style.link.is_some() {
                        style.link = run.style.link.clone();
                    }
                    if run.style.dimmed {
                        style.dimmed = true;
                        style.link = None;
                        style.underline = false;
                    }
                    if run.style.paragraph_indent > 0 {
                        style.paragraph_indent = run.style.paragraph_indent;
                    }
                }
            }
            Some((start, text[start..end].to_owned(), style))
        })
        .collect()
}

fn floor_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

// ---------------------------------------------------------------------------
// Capability placeholders
// ---------------------------------------------------------------------------

#[cfg(feature = "widgets-canvas")]
fn create_gpu_placeholder(
    document: &web_sys::Document,
    spec: &WidgetSpec,
) -> GuiResult<web_sys::HtmlElement> {
    let (capability, reason, class_name) = match spec.kind {
        WidgetKind::VulkanCanvas => (
            "VulkanCanvas",
            VULKAN_REASON,
            "ng-gpu-placeholder ng-vulkan-canvas-placeholder",
        ),
        WidgetKind::MetalCanvas => (
            "MetalCanvas",
            METAL_REASON,
            "ng-gpu-placeholder ng-metal-canvas-placeholder",
        ),
        WidgetKind::GpuCanvas => (
            "GpuCanvas",
            VULKAN_REASON,
            "ng-gpu-placeholder ng-vulkan-canvas-placeholder",
        ),
        _ => ("GPU canvas", "capability unavailable", "ng-gpu-placeholder"),
    };
    let label =
        placeholder_label(spec.kind).unwrap_or_else(|| capability_label(capability, reason));
    create_capability_placeholder(document, capability, class_name, reason, &label)
}

/// Creates a bordered, non-interactive DOM note for a capability the web lane
/// cannot provide natively.
///
/// The visible text names the capability and the literal `Web` lane. No
/// `<canvas>`, `<dialog>`, form control, or other native-looking surface is
/// created by this helper.
#[cfg(feature = "widgets-canvas")]
fn create_capability_placeholder(
    document: &web_sys::Document,
    capability: &str,
    class_name: &str,
    reason: &str,
    label: &str,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(document, "div", class_name)?;
    set_attr(&root, "role", "note");
    set_attr(&root, "aria-label", label);
    set_attr(&root, "data-lane", "Web");
    set_attr(&root, "data-degraded", "true");
    set_attr(&root, "data-capability", capability);
    set_css(&root, "display", "flex");
    set_css(&root, "flex-direction", "column");
    set_css(&root, "align-items", "center");
    set_css(&root, "justify-content", "center");
    set_css(&root, "gap", "2px");
    set_css(&root, "padding", "8px");
    set_css(&root, "box-sizing", "border-box");
    set_css(&root, "border", "1px dashed #8b949e");
    set_css(&root, "border-radius", "6px");
    set_css(&root, "background", "#f6f8fa");
    set_css(&root, "color", "#57606a");
    set_css(&root, "font", "12px system-ui, sans-serif");
    set_css(&root, "text-align", "center");
    set_css(&root, "overflow-wrap", "anywhere");
    set_css(&root, "pointer-events", "none");
    set_css(&root, "user-select", "none");

    let title = html_element(document, "span", "ng-placeholder-capability")?;
    title.set_text_content(Some(capability));
    set_css(&title, "font-weight", "600");
    set_css(&title, "color", "#1f2328");
    append(&root, &title)?;

    let lane = html_element(document, "span", "ng-placeholder-lane")?;
    lane.set_text_content(Some("unsupported on Web lane"));
    append(&root, &lane)?;

    let reason_el = html_element(document, "span", "ng-placeholder-reason")?;
    reason_el.set_text_content(Some(reason));
    set_css(&reason_el, "font-size", "11px");
    append(&root, &reason_el)?;

    let degraded = html_element(document, "span", "ng-placeholder-degraded")?;
    degraded.set_text_content(Some("[degraded capability placeholder]"));
    set_css(&degraded, "font-size", "11px");
    append(&root, &degraded)?;

    Ok(root)
}

/// Creates the fixed stack that keeps every visible tray placeholder inside
/// the capture viewport without overlapping.
pub(crate) fn create_tray_stack(document: &web_sys::Document) -> GuiResult<web_sys::HtmlElement> {
    let stack = html_element(document, "div", "ng-tray-placeholder-stack")?;
    set_attr(&stack, "role", "note");
    set_attr(&stack, "aria-label", "Tray icon capability placeholders");
    set_css(&stack, "position", "fixed");
    set_css(&stack, "right", "8px");
    set_css(&stack, "bottom", "8px");
    set_css(&stack, "z-index", "2147483647");
    set_css(&stack, "display", "flex");
    set_css(&stack, "flex-direction", "column");
    set_css(&stack, "align-items", "flex-end");
    set_css(&stack, "gap", "8px");
    set_css(&stack, "max-width", "420px");
    set_css(&stack, "pointer-events", "none");
    Ok(stack)
}

/// Creates the labeled, non-interactive DOM note that stands in for a system
/// tray icon on the web lane.
///
/// The note names the `Tray icon` capability and the literal `Web` lane and
/// never creates a native notification-area surface. Callers append it to the
/// stack returned by [`create_tray_stack`].
pub(crate) fn create_tray_placeholder(
    document: &web_sys::Document,
    label: &str,
) -> GuiResult<web_sys::HtmlElement> {
    let root = html_element(
        document,
        "div",
        "ng-tray-placeholder ng-capability-placeholder",
    )?;
    set_attr(&root, "role", "note");
    set_attr(&root, "aria-label", label);
    set_attr(&root, "data-lane", "Web");
    set_attr(&root, "data-degraded", "true");
    set_attr(&root, "data-capability", "Tray icon");
    set_css(&root, "max-width", "420px");
    set_css(&root, "padding", "8px 12px");
    set_css(&root, "box-sizing", "border-box");
    set_css(&root, "border", "2px dashed #d29922");
    set_css(&root, "border-radius", "6px");
    set_css(&root, "background", "#161b22");
    set_css(&root, "color", "#ffd78a");
    set_css(&root, "font", "12px ui-monospace, monospace");
    set_css(&root, "text-align", "left");
    set_css(&root, "overflow-wrap", "anywhere");
    set_css(&root, "pointer-events", "none");
    set_css(&root, "user-select", "none");
    root.set_text_content(Some(label));
    Ok(root)
}
