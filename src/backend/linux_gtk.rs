#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::os::raw::{c_int, c_uint, c_ulong, c_void};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gtk::glib::prelude::ToVariant;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
use crate::error::{GuiError, GuiResult};
use crate::rows::{KeyedRowCapabilities, RowDelta, RowKey, RowSet};
use crate::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use crate::toolbar::{self, ToolDisplay, ToolId, ToolbarItem, ToolbarOrientation};
use crate::{
    AlertLevel, Backend, CanvasPrimitive, CanvasRect, CanvasScene, CanvasSurface, Color,
    ContainerDirection, DisplayCapabilities, DisplayInfo, DisplayRect, FileChooserMode, ImageFit,
    MenuId, MenuItemId, UiEvent, VulkanCanvasHandle, WidgetId, WidgetKind, WidgetProperty,
    WidgetSpec,
};

/// Draws a `CanvasSurface` at the canvas origin (PA-101a), premultiplying
/// into cairo's native-endian `ARgb32` layout.
fn draw_canvas_surface(ctx: &gtk::cairo::Context, surface: &CanvasSurface) {
    let width = surface.width() as i32;
    let height = surface.height() as i32;
    let stride = gtk::cairo::Format::ARgb32
        .stride_for_width(surface.width())
        .unwrap_or(width * 4);
    let mut data = vec![0u8; stride as usize * height as usize];
    for (row, pixels) in surface
        .pixels()
        .chunks_exact(surface.width() as usize * 4)
        .enumerate()
    {
        for (column, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let alpha = f64::from(pixel[3]) / 255.0;
            let offset = row * stride as usize + column * 4;
            data[offset] = (f64::from(pixel[2]) * alpha) as u8;
            data[offset + 1] = (f64::from(pixel[1]) * alpha) as u8;
            data[offset + 2] = (f64::from(pixel[0]) * alpha) as u8;
            data[offset + 3] = pixel[3];
        }
    }
    if let Ok(image) = gtk::cairo::ImageSurface::create_for_data(
        data,
        gtk::cairo::Format::ARgb32,
        width,
        height,
        stride,
    ) {
        let _ = ctx.set_source_surface(&image, 0.0, 0.0);
        let _ = ctx.paint();
    }
}

/// Renders the canvas content through cairo using the shared scene model.
/// The backend does not invent a white background or editor grid; it only
/// paints the app-owned `CanvasSurface` and the stored `CanvasScene`.
fn draw_canvas_content(
    ctx: &gtk::cairo::Context,
    scene: &Option<CanvasScene>,
    surface: &Option<CanvasSurface>,
) {
    let channel = |value: u8| value as f64 / 255.0;

    if let Some(surface) = surface {
        draw_canvas_surface(ctx, surface);
    }

    let Some(scene) = scene else {
        return;
    };

    for primitive in &scene.primitives {
        match primitive {
            CanvasPrimitive::Rect {
                rect:
                    CanvasRect {
                        x,
                        y,
                        width,
                        height,
                    },
                fill,
                stroke,
                stroke_width,
            } => {
                let (x, y, width, height) = (*x as f64, *y as f64, *width as f64, *height as f64);
                if let Some(color) = fill {
                    ctx.set_source_rgb(channel(color.r), channel(color.g), channel(color.b));
                    ctx.rectangle(x, y, width, height);
                    let _ = ctx.fill();
                }
                if let Some(color) = stroke {
                    ctx.set_source_rgb(channel(color.r), channel(color.g), channel(color.b));
                    ctx.set_line_width(*stroke_width as f64);
                    ctx.rectangle(x, y, width, height);
                    let _ = ctx.stroke();
                }
            }
            CanvasPrimitive::Line {
                from,
                to,
                color,
                width,
            } => {
                ctx.set_source_rgb(channel(color.r), channel(color.g), channel(color.b));
                ctx.set_line_width(*width as f64);
                ctx.move_to(from.0 as f64, from.1 as f64);
                ctx.line_to(to.0 as f64, to.1 as f64);
                let _ = ctx.stroke();
            }
            CanvasPrimitive::Text {
                pos,
                text,
                color,
                size,
            } => {
                ctx.set_source_rgb(channel(color.r), channel(color.g), channel(color.b));
                ctx.set_font_size(*size as f64);
                ctx.move_to(pos.0 as f64, pos.1 as f64);
                let _ = ctx.show_text(text);
            }
            CanvasPrimitive::Image { .. } => {
                // Image primitives are rejected before `CanvasScene` is stored,
                // so they cannot silently disappear when the backend paints.
            }
        }
    }
}

fn gtk_orientation(direction: ContainerDirection) -> gtk::Orientation {
    match direction {
        ContainerDirection::Vertical => gtk::Orientation::Vertical,
        ContainerDirection::Horizontal => gtk::Orientation::Horizontal,
    }
}

fn gtk_toolbar_orientation(orientation: ToolbarOrientation) -> gtk::Orientation {
    match orientation {
        ToolbarOrientation::Horizontal => gtk::Orientation::Horizontal,
        ToolbarOrientation::Vertical => gtk::Orientation::Vertical,
    }
}

/// Separators run across the toolbar, so they take the cross-axis
/// orientation of the strip.
fn gtk_toolbar_separator(orientation: ToolbarOrientation) -> gtk::Orientation {
    match orientation {
        ToolbarOrientation::Horizontal => gtk::Orientation::Vertical,
        ToolbarOrientation::Vertical => gtk::Orientation::Horizontal,
    }
}

/// Applies a user click through the shared toolbar rules and queues the
/// resulting event(s). Radio exclusivity and the disabled/dropdown precedence
/// come from `toolbar::click_tool`, so GTK matches Mock and Win32.
fn emit_tool_click(
    widget_id: WidgetId,
    tool_id: ToolId,
    items: &Rc<RefCell<Vec<ToolbarItem>>>,
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
) {
    match toolbar::click_tool(&mut items.borrow_mut(), tool_id) {
        Ok(toolbar::ToolInteraction::Activated(id)) => {
            events.borrow_mut().push_back(UiEvent::ToolActivated {
                widget_id,
                tool_id: id,
            });
        }
        Ok(toolbar::ToolInteraction::Dropdown(id)) => {
            events.borrow_mut().push_back(UiEvent::ToolDropdown {
                widget_id,
                tool_id: id,
            });
        }
        Ok(toolbar::ToolInteraction::Toggled(changes)) => {
            for (id, checked) in changes {
                events.borrow_mut().push_back(UiEvent::ToolToggled {
                    widget_id,
                    tool_id: id,
                    checked,
                });
            }
        }
        Ok(toolbar::ToolInteraction::Ignored(_)) | Err(_) => {}
    }
}

/// Queues a toolbar hover transition (`None` reports leaving the strip),
/// mirroring the Win32 hot-item reporting (`NPC-008b`).
fn push_tool_hover(
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    widget_id: WidgetId,
    tool_id: Option<ToolId>,
) {
    events
        .borrow_mut()
        .push_back(UiEvent::ToolHovered { widget_id, tool_id });
}

/// Queues a right-click on one tool. The app composes the menu itself, exactly
/// like the Win32 `WM_CONTEXTMENU` path.
fn push_tool_context(
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    widget_id: WidgetId,
    tool_id: ToolId,
) {
    events
        .borrow_mut()
        .push_back(UiEvent::ToolContext { widget_id, tool_id });
}

/// Builds the native control for one toolbar row (NPC-008b, B-391).
///
/// Plain tools become a `gtk::Button`, checkable tools a `gtk::ToggleButton`
/// (radio exclusivity is applied by rewriting every toggle from the shared
/// model after a click). Dropdown tools keep the proven button click path and
/// add a chevron affordance: GTK 4.14's `GtkMenuButton` never emits `activate`
/// for a model-less or empty-model button (probe-verified against 4.14.5), and
/// the backend has no per-tool menu model to bind, so the app composes the
/// menu after `ToolDropdown` exactly as it does on Win32 with
/// `BTNS_DROPDOWN`.
///
/// Display modes pick the presentation: `TextOnly` never shows an icon,
/// `IconOnly` hides the label when the tool's stock-art role resolves through
/// the GTK icon theme, and every mode falls back to the label so a tool is
/// never an empty button. The label always stays the accessible name.
fn build_tool_button(tool: &toolbar::ToolSpec) -> gtk::Button {
    use gtk::prelude::*;

    let icon = match tool.display {
        ToolDisplay::TextOnly => None,
        ToolDisplay::IconAndText | ToolDisplay::IconOnly => {
            tool.icon.map(|role| role.xdg_name().to_owned())
        }
    };
    let show_label = match tool.display {
        ToolDisplay::TextOnly | ToolDisplay::IconAndText => true,
        ToolDisplay::IconOnly => icon.is_none(),
    };
    let show_icon = icon.is_some() && tool.display != ToolDisplay::TextOnly;

    let button: gtk::Button = if tool.checkable {
        gtk::ToggleButton::new().upcast()
    } else {
        gtk::Button::new().upcast()
    };
    if let Some(toggle) = button.downcast_ref::<gtk::ToggleButton>() {
        toggle.set_active(tool.checked);
    }

    // A tool that is just text keeps the native label property (so the
    // accessible name and `Button::label()` stay meaningful); icon and
    // chevron presentations compose a child row instead.
    if !show_icon && !tool.dropdown {
        button.set_label(&tool.label);
        return button;
    }
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    if show_icon {
        if let Some(icon) = &icon {
            row.append(&gtk::Image::from_icon_name(icon));
        }
    }
    if show_label {
        row.append(&gtk::Label::new(Some(&tool.label)));
    }
    if tool.dropdown {
        row.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
    }
    button.set_child(Some(&row));
    button
}

/// FNV-1a id for a display name, matching the Win32 lane's stable-id rule so
/// a re-enumeration (hotplug, monitor wake) keeps the same ids.
fn display_id_from_name(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Maps one GDK monitor onto the shared display vocabulary (CAP-005b, B-383).
///
/// GDK4 exposes no primary-monitor flag (the C API has no
/// `gdk_monitor_is_primary`), so `primary` stays `false` on this lane and
/// `Ui::primary_display()` honestly returns `None`. GDK4 also dropped the
/// monitor work area (GTK3's `gdk_monitor_get_workarea` is gone from the
/// headers and bindings), so `work_area` mirrors the full geometry on this
/// lane; an app that needs the panel-free rectangle has to subtract the
/// desktop's reserved space itself. The name prefers the connector (`eDP-1`,
/// `HDMI-1`), then the description, then the model, and finally a positional
/// fallback, and the scale reports GDK's integer `scale-factor` as the shared
/// `f64`.
fn gtk_display_info(monitor: &gtk::gdk::Monitor, index: usize) -> DisplayInfo {
    let geometry = monitor.geometry();
    let name = monitor
        .connector()
        .or_else(|| monitor.description())
        .or_else(|| monitor.model())
        .map(|value| value.to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| format!("Monitor {}", index + 1));
    let bounds = DisplayRect::new(
        geometry.x(),
        geometry.y(),
        geometry.width(),
        geometry.height(),
    );
    DisplayInfo::new(
        display_id_from_name(&name),
        &name,
        bounds,
        // No GDK work-area API exists in GDK4: report the geometry and let
        // the caller subtract reserved space (documented above).
        bounds,
        f64::from(monitor.scale_factor()),
        false,
    )
}

fn apply_accessibility(widget: &gtk::Widget, spec: &WidgetSpec) {
    // GTK drawing areas have no accessible implementation at all (B-499): a
    // `Label`/`Description` property write never surfaces in AT-SPI, so
    // creation skips the silent no-op. The live setters report the typed
    // capability error instead of pretending the name was applied.
    if is_drawing_area(widget) {
        return;
    }
    let mut properties = Vec::with_capacity(2);
    if let Some(name) = spec.accessibility.name.as_deref() {
        properties.push(gtk::accessible::Property::Label(name));
    }
    if let Some(description) = spec.accessibility.description.as_deref() {
        properties.push(gtk::accessible::Property::Description(description));
    }
    if !properties.is_empty() {
        widget.update_property(&properties);
    }
    if let Some(name) = spec.accessibility.name.as_deref() {
        apply_label_to_child_label(widget, name);
    }
}

/// Human-readable application name derived from the `GApplication` id (B-500).
///
/// AT-SPI announces the application node from `GApplication:application-name`;
/// when it is unset the node reports as "Unnamed" (`docs/accessibility/`
/// `gtk-atspi-2026-09-19.txt`). The id is the only name the backend receives,
/// so split camel-case boundaries and keep the result stable:
/// `NativeGuiRsAccess` becomes `Native Gui Rs Access`; ids that are already
/// words (reverse-DNS, lowercase) pass through unchanged.
fn application_display_name(app_id: &str) -> String {
    let mut out = String::with_capacity(app_id.len() + 4);
    let mut previous_was_lower = false;
    for ch in app_id.chars() {
        if ch.is_uppercase() && previous_was_lower {
            out.push(' ');
        }
        out.push(ch);
        previous_was_lower = ch.is_lowercase() || ch.is_ascii_digit();
    }
    out
}

/// True when the widget is a bare drawing area (Canvas / VulkanCanvas).
///
/// Upstream GTK gives `GtkDrawingArea` no accessible implementation, so
/// accessible names and descriptions set on it never reach AT-SPI (raw-GTK
/// 4.14 reproducers in `docs/accessibility/gtk-atspi-2026-09-19.txt`; B-499).
fn is_drawing_area(widget: &gtk::Widget) -> bool {
    widget.downcast_ref::<gtk::DrawingArea>().is_some()
}

/// Mirrors an accessible name onto a button's child label (B-205 evidence).
///
/// GTK computes a button's accessible name from its child label and ignores
/// the button's own `Label` property, so an empty-text button (colour swatch,
/// icon button) stays unnamed for AT-SPI even though `update_property` reports
/// success. Raw-GTK 4.14 reproducers captured in the B-205 evidence run show
/// the property applied to the child label wins for both empty and non-empty
/// labels, so setting it here makes the announced name follow
/// `set_accessible_name` without touching the visible text.
fn apply_label_to_child_label(widget: &gtk::Widget, name: &str) {
    let Some(button) = widget.downcast_ref::<gtk::Button>() else {
        return;
    };
    let Some(child) = button.child() else {
        return;
    };
    let Ok(label) = child.downcast::<gtk::Label>() else {
        return;
    };
    label.update_property(&[gtk::accessible::Property::Label(name)]);
}

/// Applies a tool's accessible name to its composed toolbar button
/// (DEFENSE2-003, B-412).
///
/// GTK derives a button's AT-SPI name from its child label and ignores the
/// button's own `Label` property (the B-205 reproducers in
/// `docs/accessibility/gtk-atspi-2026-09-19.txt`), so the name is mirrored
/// onto the composed label. An icon-only presentation composes no label at
/// all: an empty one holds the name there - empty text costs no visible
/// pixels beyond the row's own spacing, while AT-SPI still reads the
/// property.
fn apply_tool_accessible_name(button: &gtk::Button, tool: &toolbar::ToolSpec) {
    use gtk::prelude::*;

    let name = tool.accessible_name();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    if let Some(label) = tool_button_label(button) {
        label.update_property(&[gtk::accessible::Property::Label(name)]);
        return;
    }
    let Some(row) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Box>().ok())
    else {
        return;
    };
    let label = gtk::Label::new(None);
    label.update_property(&[gtk::accessible::Property::Label(name)]);
    row.append(&label);
}

/// The label a composed toolbar button presents: its own label for text-only
/// tools, or the first label inside the composed icon/text row.
fn tool_button_label(button: &gtk::Button) -> Option<gtk::Label> {
    use gtk::prelude::*;

    let child = button.child()?;
    if let Ok(label) = child.clone().downcast::<gtk::Label>() {
        return Some(label);
    }
    let row = child.downcast::<gtk::Box>().ok()?;
    let mut node = row.first_child();
    while let Some(current) = node {
        if let Ok(label) = current.clone().downcast::<gtk::Label>() {
            return Some(label);
        }
        node = current.next_sibling();
    }
    None
}

fn parse_progress_fraction(spec: &WidgetSpec) -> f64 {
    let Some(text) = &spec.text else {
        return 0.0;
    };

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }

    if let Some(percent) = trimmed.strip_suffix('%') {
        if let Ok(value) = percent.trim().parse::<f64>() {
            return (value / 100.0).clamp(0.0, 1.0);
        }
        return 0.0;
    }

    if let Ok(value) = trimmed.parse::<f64>() {
        if value > 1.0 {
            return (value / 100.0).clamp(0.0, 1.0);
        }
        return value.clamp(0.0, 1.0);
    }

    0.0
}

/// Action name behind a menu row (MENU-002b, B-466); kept in one place so the
/// rebuild path and the action registry cannot drift.
fn menu_action_id(menu_id: MenuId, item_id: MenuItemId) -> String {
    format!("menu_{}_{}", menu_id.0, item_id.0)
}

fn combo_box_options(spec: &WidgetSpec) -> Vec<String> {
    if let Some(text) = &spec.text {
        let items: Vec<String> = text
            .split('|')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        if !items.is_empty() {
            return items;
        }
    }

    vec![
        "Option 1".to_owned(),
        "Option 2".to_owned(),
        "Option 3".to_owned(),
    ]
}

fn data_list_items(spec: &WidgetSpec) -> Vec<String> {
    if !spec.data_list_items.is_empty() {
        return spec.data_list_items.clone();
    }

    if let Some(text) = &spec.text {
        let items: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if !items.is_empty() {
            return items;
        }
    }

    Vec::new()
}

fn tree_rows(spec: &WidgetSpec) -> Vec<String> {
    if !spec.tree_items.is_empty() {
        let mut rows = Vec::new();
        for item in &spec.tree_items {
            rows.extend(item.indented_rows());
        }
        return rows;
    }

    spec.text
        .iter()
        .flat_map(|text| text.lines().map(ToOwned::to_owned))
        .collect()
}

fn set_data_list_widget_items(
    list: &gtk::ListBox,
    items: &[String],
    drop: Option<(Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    for item in items {
        list.append(&new_list_row(item, drop.as_ref()));
    }
}

/// Builds one list-box row in the shape the whole-set path produces: a
/// left-aligned label, an optional row drop target, and an explicit
/// `ListBoxRow` wrapper. Appending the row (not the bare label) keeps the
/// wrapper identity stable across a keyed apply, so a surviving key keeps its
/// row widget instead of GTK wrapping the label again (B-528).
fn new_list_row(
    item: &str,
    drop: Option<&(Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
) -> gtk::ListBoxRow {
    let label = gtk::Label::new(Some(item));
    label.set_xalign(0.0);
    if let Some((events, target_widget)) = drop {
        // Each row is its own drop target, so the hit-tested target index
        // is simply this row's position in the list box.
        let drop_events = Rc::clone(events);
        let target_widget = *target_widget;
        let drop_target = gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::COPY);
        drop_target.connect_drop(move |target, value, _x, _y| {
            let Ok(text) = value.get::<String>() else {
                return false;
            };
            let Some(source_indices) = deserialize_row_indices(&text) else {
                return false;
            };
            let target_index = target
                .widget()
                .and_then(|row_label| row_label.parent())
                .and_then(|parent| parent.downcast::<gtk::ListBoxRow>().ok())
                .map(|row| row.index() as usize)
                .unwrap_or(0);
            drop_events.borrow_mut().push_back(UiEvent::Dropped {
                widget_id: target_widget,
                target_index,
                source_indices,
            });
            true
        });
        label.add_controller(drop_target);
    }
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&label));
    row
}

/// The label a list row renders, when the row has the expected shape.
fn list_row_label(row: &gtk::ListBoxRow) -> Option<gtk::Label> {
    row.child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
}

/// Number of rows a `ListBox` currently materializes.
fn list_box_row_count(list: &gtk::ListBox) -> usize {
    let mut count = 0;
    while list.row_at_index(count as i32).is_some() {
        count += 1;
    }
    count
}

/// The scroll region a row widget lives in, when it is inside one (a
/// container `ScrolledWindow`); the substrate of the DX-009 scroll anchor.
fn enclosing_scroller(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
    widget
        .ancestor(gtk::ScrolledWindow::static_type())
        .and_then(|ancestor| ancestor.downcast::<gtk::ScrolledWindow>().ok())
}

fn serialize_row_indices(indices: &[usize]) -> String {
    indices
        .iter()
        .map(|index| index.to_string())
        .collect::<Vec<String>>()
        .join(",")
}

fn deserialize_row_indices(text: &str) -> Option<Vec<usize>> {
    text.split(',')
        .filter(|part| !part.is_empty())
        .map(str::parse::<usize>)
        .collect::<Result<Vec<usize>, _>>()
        .ok()
}

fn selected_indices_of(widget: Option<&gtk::Widget>) -> Vec<usize> {
    widget
        .and_then(|value| value.downcast_ref::<gtk::ListBox>())
        .map(|list| {
            list.selected_rows()
                .iter()
                .map(|row| row.index() as usize)
                .collect()
        })
        .unwrap_or_default()
}

fn to_gtk_accelerator(shortcut: &str) -> Option<String> {
    let mut primary = false;
    let mut shift = false;
    let mut alt = false;
    let mut key: Option<String> = None;

    for token in shortcut
        .split('+')
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => primary = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            other => {
                let parsed = match other {
                    "enter" | "return" => "Return".to_owned(),
                    "esc" | "escape" => "Escape".to_owned(),
                    "tab" => "Tab".to_owned(),
                    "space" => "space".to_owned(),
                    "del" | "delete" => "Delete".to_owned(),
                    _ if other.len() == 1 => other.to_ascii_uppercase(),
                    _ => {
                        let upper = other.to_ascii_uppercase();
                        let number = upper.strip_prefix('F')?;
                        let value = number.parse::<u8>().ok()?;
                        if (1..=24).contains(&value) {
                            upper
                        } else {
                            return None;
                        }
                    }
                };
                key = Some(parsed);
            }
        }
    }

    let key = key?;
    let mut accel = String::new();
    if primary {
        accel.push_str("<Primary>");
    }
    if shift {
        accel.push_str("<Shift>");
    }
    if alt {
        accel.push_str("<Alt>");
    }
    accel.push_str(&key);
    Some(accel)
}

/// Whether a key stroke is claimed by a registered menu accelerator.
///
/// The CAP-002c precedence contract resolves accelerators before the widget
/// sees the press: a claimed stroke reports `MenuItemSelected` and produces
/// no `KeyDown`/`Char`. GTK resolves application accelerators late (in the
/// window's shortcut pass, after the focused widget had the event), so the
/// lane resolves the stroke against the registered accelerators itself -
/// the same early resolution the Win32 class-proc bridge performs
/// (`accelerator_consumed_char`), so both lanes report the same contract.
fn stroke_claims_accelerator(
    app: &gtk::Application,
    key: gtk::gdk::Key,
    state: gtk::gdk::ModifierType,
) -> bool {
    use gtk::gio::prelude::*;
    use gtk::prelude::*;

    let relevant = gtk::gdk::ModifierType::CONTROL_MASK
        | gtk::gdk::ModifierType::SHIFT_MASK
        | gtk::gdk::ModifierType::ALT_MASK
        | gtk::gdk::ModifierType::SUPER_MASK;
    for action_name in app.list_actions() {
        let Some(action) = app.lookup_action(&action_name) else {
            continue;
        };
        if !action.is_enabled() {
            continue;
        }
        for accel in app.accels_for_action(&format!("app.{action_name}")) {
            let Some((accel_key, accel_state)) = gtk::accelerator_parse(accel.as_str()) else {
                continue;
            };
            if accel_key == key && (accel_state & relevant) == (state & relevant) {
                return true;
            }
        }
    }
    false
}

fn gtk_alert_message_type(level: AlertLevel) -> gtk::MessageType {
    match level {
        AlertLevel::Info => gtk::MessageType::Info,
        AlertLevel::Warning => gtk::MessageType::Warning,
        AlertLevel::Error => gtk::MessageType::Error,
    }
}

/// CSS classes that give the `AlertDialog` placeholder a per-level accent
/// (B-481): the dialog itself carries the real severity once opened, and these
/// make the widget surface distinguish info/warning/error before activation.
const ALERT_SEVERITY_CLASSES: [&str; 3] =
    ["ngrs-alert-info", "ngrs-alert-warning", "ngrs-alert-error"];

fn alert_severity_class(level: AlertLevel) -> &'static str {
    match level {
        AlertLevel::Info => "ngrs-alert-info",
        AlertLevel::Warning => "ngrs-alert-warning",
        AlertLevel::Error => "ngrs-alert-error",
    }
}

fn apply_alert_severity_classes(button: &gtk::Button, level: AlertLevel) {
    for class in ALERT_SEVERITY_CLASSES {
        button.remove_css_class(class);
    }
    button.add_css_class(alert_severity_class(level));
}

/// Always-on provider rules for the alert-severity accents (B-481).
fn alert_severity_css() -> String {
    concat!(
        ".ngrs-alert-info { border-left-width: 4px; border-left-style: solid; border-left-color: #1c6dbb; }\n",
        ".ngrs-alert-warning { border-left-width: 4px; border-left-style: solid; border-left-color: #c9a227; }\n",
        ".ngrs-alert-error { border-left-width: 4px; border-left-style: solid; border-left-color: #c0392b; }\n"
    )
    .to_owned()
}

fn gtk_alert_title(level: AlertLevel) -> &'static str {
    match level {
        AlertLevel::Info => "Information",
        AlertLevel::Warning => "Warning",
        AlertLevel::Error => "Error",
    }
}

fn css_class_for_widget(widget_id: WidgetId) -> String {
    format!("ngrs-bg-{}", widget_id.0)
}

fn apply_widget_background_color(
    widget: &gtk::Widget,
    widget_id: WidgetId,
    color: Color,
    css_providers: &mut Vec<gtk::CssProvider>,
) -> GuiResult<()> {
    let class = css_class_for_widget(widget_id);
    let css = format!(
        ".{class}, .{class} > * {{ background-color: rgb({r}, {g}, {b}); background-image: none; }}",
        r = color.r,
        g = color.g,
        b = color.b,
    );

    let provider = gtk::CssProvider::new();
    provider.load_from_data(&css);

    let Some(display) = gtk::gdk::Display::default() else {
        return Err(GuiError::Backend(
            "No default GTK display available".to_owned(),
        ));
    };

    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    widget.add_css_class(&class);
    css_providers.push(provider);
    Ok(())
}

/// Formats a shared-model color as a GTK CSS `rgb()` value.
fn rgb(color: Color) -> String {
    format!("rgb({}, {}, {})", color.r, color.g, color.b)
}

/// Resolves the GTK light/dark preference (CAP-004c): the explicit
/// `gtk-application-prefer-dark-theme` flag wins, otherwise a `-dark` theme
/// name counts as dark.
fn theme_mode_from_settings(settings: &gtk::Settings) -> Option<ThemeMode> {
    if settings.is_gtk_application_prefer_dark_theme() {
        return Some(ThemeMode::Dark);
    }
    let name = settings.gtk_theme_name()?;
    Some(if name.to_lowercase().contains("dark") {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    })
}

/// Converts a gdk-pixbuf into the shared straight-alpha RGBA contract,
/// scaling to the requested edge while preserving the aspect ratio
/// (CAP-004d).
fn pixbuf_to_stock_raster(
    pixbuf: &gtk::gdk_pixbuf::Pixbuf,
    requested: u32,
) -> GuiResult<(u32, u32, Vec<u8>)> {
    let width = pixbuf.width().max(0) as u32;
    let height = pixbuf.height().max(0) as u32;
    if width == 0 || height == 0 {
        return Err(GuiError::Backend("GTK icon has no pixels".to_owned()));
    }
    let row_stride = pixbuf.rowstride().max(0) as usize;
    let channels = pixbuf.n_channels().max(0) as usize;
    let has_alpha = pixbuf.has_alpha();
    let bytes = pixbuf.read_pixel_bytes();
    let data: &[u8] = bytes.as_ref();
    if channels < 3 || data.len() < row_stride * height as usize {
        return Err(GuiError::Backend(
            "GTK icon pixel buffer is malformed".to_owned(),
        ));
    }

    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for y in 0..height as usize {
        for x in 0..width as usize {
            let offset = y * row_stride + x * channels;
            let (r, g, b, a) = if has_alpha {
                (
                    data[offset],
                    data[offset + 1],
                    data[offset + 2],
                    data[offset + 3],
                )
            } else {
                (data[offset], data[offset + 1], data[offset + 2], 255)
            };
            let target = (y * width as usize + x) * 4;
            rgba[target] = r;
            rgba[target + 1] = g;
            rgba[target + 2] = b;
            rgba[target + 3] = a;
        }
    }

    crate::artprov::resample_rgba_centered(&rgba, width, height, requested)
}

/// Provider CSS for a resolved theme (CAP-004b): token colors, typography
/// through `font-size`, and spacing through padding rules (plus utility
/// classes for the remaining scale steps the built-in controls do not use).
fn theme_css(theme: &Theme) -> String {
    let colors = theme.colors;
    let typography = theme.typography;
    let spacing = theme.spacing;
    format!(
        concat!(
            "window {{ background-color: {background}; color: {text}; font-size: {body}pt; padding: {xs}px; }}\n",
            "entry, spinbutton, textview, listbox, treeview, columnview {{ background-color: {surface}; color: {text}; border-color: {border}; padding: {sm}px; }}\n",
            "button {{ color: {text}; padding: {sm}px; }}\n",
            "label {{ color: {text}; }}\n",
            "separator {{ background-color: {border}; }}\n",
            ".ngrs-title {{ font-size: {title}pt; }}\n",
            ".ngrs-heading {{ font-size: {heading}pt; }}\n",
            ".ngrs-muted {{ color: {muted}; }}\n",
            ".ngrs-accent {{ color: {accent}; }}\n",
            ".ngrs-warning {{ color: {warning}; }}\n",
            ".ngrs-error {{ color: {error}; }}\n",
            ".ngrs-pad-md {{ padding: {md}px; }}\n",
            ".ngrs-pad-lg {{ padding: {lg}px; }}\n",
            ".ngrs-pad-xl {{ padding: {xl}px; }}\n"
        ),
        background = rgb(colors.background),
        surface = rgb(colors.surface),
        text = rgb(colors.text),
        muted = rgb(colors.text_muted),
        accent = rgb(colors.accent),
        border = rgb(colors.border),
        warning = rgb(colors.warning),
        error = rgb(colors.error),
        body = typography.body_size,
        title = typography.title_size,
        heading = typography.heading_size,
        xs = spacing.xs,
        sm = spacing.sm,
        md = spacing.md,
        lg = spacing.lg,
        xl = spacing.xl,
    )
}

/// CSS class carrying one per-widget theme override.
fn theme_override_class(widget_id: WidgetId, theme_override: ThemeOverride) -> String {
    let role = match theme_override {
        ThemeOverride::Background(_) => "bg",
        ThemeOverride::Foreground(_) => "fg",
        ThemeOverride::Padding(_) => "pad",
        ThemeOverride::FontSize(_) => "font",
    };
    format!("ngrs-ov-{role}-{}", widget_id.0)
}

/// Provider CSS for one per-widget override; the child combinator recolors
/// the label/entry subwidgets the way `apply_widget_background_color` does.
fn theme_override_css(class: &str, theme_override: ThemeOverride) -> String {
    match theme_override {
        ThemeOverride::Background(color) => format!(
            ".{class}, .{class} > * {{ background-color: {}; background-image: none; }}",
            rgb(color)
        ),
        ThemeOverride::Foreground(color) => {
            format!(".{class}, .{class} > * {{ color: {}; }}", rgb(color))
        }
        ThemeOverride::Padding(padding) => format!(".{class} {{ padding: {padding}px; }}"),
        ThemeOverride::FontSize(size) => {
            format!(".{class}, .{class} > * {{ font-size: {size}pt; }}")
        }
    }
}

fn apply_widget_position(widget: &NativeWidget, x: i32, y: i32) {
    match widget {
        NativeWidget::Window(_) => {}
        _ => {
            let native = widget.widget();
            native.set_halign(gtk::Align::Start);
            native.set_valign(gtk::Align::Start);
            native.set_margin_start(x.max(0));
            native.set_margin_top(y.max(0));
        }
    }
}

fn set_container_scroll_policy(container: &NativeContainer, vertical: bool, horizontal: bool) {
    let v_policy = if vertical {
        gtk::PolicyType::Automatic
    } else {
        gtk::PolicyType::Never
    };
    let h_policy = if horizontal {
        gtk::PolicyType::Automatic
    } else {
        gtk::PolicyType::Never
    };
    container.scroller.set_policy(h_policy, v_policy);
}

struct NativeContainer {
    scroller: gtk::ScrolledWindow,
    content: gtk::Box,
    /// GroupBox caption frame (`None` for plain containers); `set_text`
    /// updates its label so the kind matches Win32/Cocoa parity (B-411).
    label_frame: Option<gtk::Frame>,
}

/// GTK4 composition for `WidgetKind::Toolbar` (NPC-008b / B-435): a
/// `gtk::Box` of native buttons (GTK4 has no `GtkToolbar`), driven by the
/// shared toolbar model so click semantics cannot drift from Mock/Win32.
struct NativeToolbar {
    root: gtk::Box,
    orientation: ToolbarOrientation,
    /// Shared model rows; click handling mutates them through
    /// `toolbar::click_tool`.
    items: Rc<RefCell<Vec<ToolbarItem>>>,
    /// Toggle buttons by tool id, re-synced after radio exclusivity.
    toggles: Rc<RefCell<Vec<(ToolId, gtk::ToggleButton)>>>,
    /// Guards programmatic `set_active` from re-entering the click handler.
    syncing: Rc<Cell<bool>>,
}

#[derive(Clone, Copy)]
struct X11ChildWindow {
    display: usize,
    window: u64,
}

struct NativeVulkanCanvas {
    area: gtk::DrawingArea,
    x11_child: Rc<RefCell<Option<X11ChildWindow>>>,
    /// B-436: while set, the area's cairo draw func paints the built-in
    /// fallback cube (the real Vulkan path uses the X11 child window).
    demo_cube: Rc<Cell<bool>>,
}

/// B-436: cairo fallback cube for runs without a Vulkan renderer. Mirrors the
/// Win32 GDI cube (`paint_colored_cube`): the same six painter-sorted faces
/// around the canvas centre, so the lanes stay visually aligned.
fn paint_demo_cube(cr: &gtk::cairo::Context, width: f64, height: f64) {
    let width = width.max(1.0);
    let height = height.max(1.0);

    let vertices = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];

    let yaw = 0.65_f64;
    let pitch = -0.45_f64;
    let (sy, cy) = yaw.sin_cos();
    let (sx, cx) = pitch.sin_cos();

    let transformed: Vec<[f64; 3]> = vertices
        .iter()
        .map(|v| {
            let x1 = v[0] * cy + v[2] * sy;
            let z1 = -v[0] * sy + v[2] * cy;
            let y2 = v[1] * cx - z1 * sx;
            let z2 = v[1] * sx + z1 * cx;
            [x1, y2, z2]
        })
        .collect();

    let projected: Vec<(f64, f64)> = transformed
        .iter()
        .map(|v| {
            let depth = v[2] + 4.0;
            let scale = (width.min(height) * 0.28) / depth;
            (width * 0.5 + v[0] * scale, height * 0.52 - v[1] * scale)
        })
        .collect();

    let mut faces = vec![
        ([4usize, 5, 6, 7], (235u8, 72u8, 87u8)),
        ([0usize, 1, 2, 3], (64u8, 184u8, 245u8)),
        ([0usize, 3, 7, 4], (77u8, 217u8, 133u8)),
        ([1usize, 2, 6, 5], (250u8, 181u8, 64u8)),
        ([3usize, 2, 6, 7], (184u8, 112u8, 245u8)),
        ([0usize, 1, 5, 4], (250u8, 138u8, 77u8)),
    ];
    faces.sort_by(|(a, _), (b, _)| {
        let az = a.iter().map(|index| transformed[*index][2]).sum::<f64>() / 4.0;
        let bz = b.iter().map(|index| transformed[*index][2]).sum::<f64>() / 4.0;
        az.partial_cmp(&bz).unwrap_or(std::cmp::Ordering::Equal)
    });

    for (face, (r, g, b)) in faces {
        cr.set_source_rgb(
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
        );
        let (x0, y0) = projected[face[0]];
        cr.move_to(x0, y0);
        for index in &face[1..] {
            let (x, y) = projected[*index];
            cr.line_to(x, y);
        }
        cr.close_path();
        let _ = cr.fill();
    }
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XCreateSimpleWindow(
        display: *mut c_void,
        parent: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> c_ulong;
    fn XMapWindow(display: *mut c_void, window: c_ulong) -> c_int;
    fn XUnmapWindow(display: *mut c_void, window: c_ulong) -> c_int;
    fn XMoveResizeWindow(
        display: *mut c_void,
        window: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
}

fn move_resize_x11_child_window(
    area: &gtk::DrawingArea,
    root_window: &gtk::Window,
    x11_child: X11ChildWindow,
) {
    let allocation = area.allocation();
    let width = allocation.width().max(1) as c_uint;
    let height = allocation.height().max(1) as c_uint;
    let (x, y) = area
        .translate_coordinates(root_window, 0.0, 0.0)
        .unwrap_or((0.0, 0.0));

    unsafe {
        XMoveResizeWindow(
            x11_child.display as *mut c_void,
            x11_child.window as c_ulong,
            x.round() as c_int,
            y.round() as c_int,
            width,
            height,
        );
        XFlush(x11_child.display as *mut c_void);
    }
}

struct NativeDataGrid {
    area: gtk::DrawingArea,
    model: Rc<RefCell<Option<Box<dyn crate::widgets::DataGridModel>>>>,
    frozen_rows: Rc<Cell<usize>>,
    frozen_cols: Rc<Cell<usize>>,
    selection: Rc<RefCell<std::collections::HashSet<(usize, usize)>>>,
}

enum NativeWidget {
    Window(gtk::ApplicationWindow),
    Container(NativeContainer),
    GroupBox(NativeContainer),
    SplitPane(gtk::Paned),
    Label(gtk::Label),
    Button(gtk::Button),
    RadioButton(gtk::CheckButton),
    Slider(gtk::Scale),
    SpinBox(gtk::SpinButton),
    Separator(gtk::Separator),
    Tabs(gtk::Notebook),
    Image(gtk::Picture),
    DatePicker(gtk::Entry),
    LinkLabel(gtk::LinkButton),
    ListView(gtk::ListBox),
    TreeView(gtk::ListBox),
    FileChooserDialog(gtk::Button),
    AlertDialog(gtk::Button),
    TextInput(gtk::Entry),
    TextArea(gtk::TextView),
    VulkanCanvas(NativeVulkanCanvas),
    Checkbox(gtk::CheckButton),
    ComboBox(gtk::DropDown),
    ProgressBar(gtk::ProgressBar),
    DataList(gtk::ListBox),
    DataGrid(NativeDataGrid),
    Canvas(gtk::DrawingArea),
    Toolbar(NativeToolbar),
}

/// One row in the backend's ordered mirror of a menu (MENU-002b, B-466).
/// `gio::Menu` exposes no item-object accessor, so relabel/insert/remove
/// rebuild the model from these rows instead of mutating rows in place.
#[derive(Clone)]
enum MenuEntry {
    Item { item_id: MenuItemId, text: String },
    Submenu { submenu_id: MenuId, text: String },
}

/// A menu's live `gio::Menu` model (MENU-002b, B-466). The bar widget is
/// built only when a top-level menu is attached to a window: a submenu is
/// referenced by its parent row, and a bar built from a submenu's plain rows
/// logs "Don't know how to handle this item" (GTK expects only submenu rows
/// at bar level).
struct NativeMenu {
    items: gtk::gio::Menu,
}

impl NativeWidget {
    fn kind(&self) -> WidgetKind {
        match self {
            NativeWidget::Window(_) => WidgetKind::Window,
            NativeWidget::Container(_) => WidgetKind::Container,
            NativeWidget::GroupBox(_) => WidgetKind::GroupBox,
            NativeWidget::SplitPane(_) => WidgetKind::SplitPane,
            NativeWidget::Label(_) => WidgetKind::Label,
            NativeWidget::Button(_) => WidgetKind::Button,
            NativeWidget::RadioButton(_) => WidgetKind::RadioButton,
            NativeWidget::Slider(_) => WidgetKind::Slider,
            NativeWidget::SpinBox(_) => WidgetKind::SpinBox,
            NativeWidget::Separator(_) => WidgetKind::Separator,
            NativeWidget::Tabs(_) => WidgetKind::Tabs,
            NativeWidget::Image(_) => WidgetKind::Image,
            NativeWidget::DatePicker(_) => WidgetKind::DatePicker,
            NativeWidget::LinkLabel(_) => WidgetKind::LinkLabel,
            NativeWidget::ListView(_) => WidgetKind::ListView,
            NativeWidget::TreeView(_) => WidgetKind::TreeView,
            NativeWidget::FileChooserDialog(_) => WidgetKind::FileChooserDialog,
            NativeWidget::AlertDialog(_) => WidgetKind::AlertDialog,
            NativeWidget::TextInput(_) => WidgetKind::TextInput,
            NativeWidget::TextArea(_) => WidgetKind::TextArea,
            NativeWidget::VulkanCanvas(_) => WidgetKind::VulkanCanvas,
            NativeWidget::Checkbox(_) => WidgetKind::Checkbox,
            NativeWidget::ComboBox(_) => WidgetKind::ComboBox,
            NativeWidget::ProgressBar(_) => WidgetKind::ProgressBar,
            NativeWidget::DataList(_) => WidgetKind::DataList,
            NativeWidget::DataGrid(_) => WidgetKind::DataGrid,
            NativeWidget::Canvas(_) => WidgetKind::Canvas,
            NativeWidget::Toolbar(_) => WidgetKind::Toolbar,
        }
    }

    fn ensure_property(&self, property: WidgetProperty) -> GuiResult<()> {
        if property.supports(self.kind()) {
            Ok(())
        } else {
            Err(GuiError::UnsupportedWidget(property.operation()))
        }
    }

    fn widget(&self) -> &gtk::Widget {
        use gtk::prelude::*;
        match self {
            NativeWidget::Window(value) => value.upcast_ref(),
            NativeWidget::Container(value) => value.scroller.upcast_ref(),
            NativeWidget::GroupBox(value) => value.scroller.upcast_ref(),
            NativeWidget::SplitPane(value) => value.upcast_ref(),
            NativeWidget::Label(value) => value.upcast_ref(),
            NativeWidget::Button(value) => value.upcast_ref(),
            NativeWidget::RadioButton(value) => value.upcast_ref(),
            NativeWidget::Slider(value) => value.upcast_ref(),
            NativeWidget::SpinBox(value) => value.upcast_ref(),
            NativeWidget::Separator(value) => value.upcast_ref(),
            NativeWidget::Tabs(value) => value.upcast_ref(),
            NativeWidget::Image(value) => value.upcast_ref(),
            NativeWidget::DatePicker(value) => value.upcast_ref(),
            NativeWidget::LinkLabel(value) => value.upcast_ref(),
            NativeWidget::ListView(value) => value.upcast_ref(),
            NativeWidget::TreeView(value) => value.upcast_ref(),
            NativeWidget::FileChooserDialog(value) => value.upcast_ref(),
            NativeWidget::AlertDialog(value) => value.upcast_ref(),
            NativeWidget::TextInput(value) => value.upcast_ref(),
            NativeWidget::TextArea(value) => value.upcast_ref(),
            NativeWidget::VulkanCanvas(value) => value.area.upcast_ref(),
            NativeWidget::Checkbox(value) => value.upcast_ref(),
            NativeWidget::ComboBox(value) => value.upcast_ref(),
            NativeWidget::ProgressBar(value) => value.upcast_ref(),
            NativeWidget::DataList(value) => value.upcast_ref(),
            NativeWidget::DataGrid(value) => value.area.upcast_ref(),
            NativeWidget::Canvas(value) => value.upcast_ref(),
            NativeWidget::Toolbar(value) => value.root.upcast_ref(),
        }
    }
}

/// Shared per-list selection bookkeeping (B-473).
///
/// GTK's single-selection `ListBox` reports selections the app never made:
/// it picks the first row of a populated list once the window is shown, and
/// it emits `row-selected` for `select_row` calls the backend performs
/// itself. Mock records the spec only, and Win32's `LB_ADDSTRING`/
/// `LB_SETCURSEL` never notify, so both boot-time and programmatic
/// selections must stay silent - otherwise an app that maps a selection to
/// an action (the photo gallery navigates when a `places` row is picked)
/// runs it at startup. Only a click or key press on the list arms reporting.
#[derive(Clone, Default)]
struct ListSelectionState {
    /// Held while the backend mutates rows or the selection programmatically.
    suppress: Rc<Cell<bool>>,
    /// Armed by the first click or key press on the list.
    user_input: Rc<Cell<bool>>,
    /// The boot-time first-row pick is dropped once, silently, per
    /// population; a programmatic selection also sets this so a later signal
    /// for it is never mistaken for the boot pick.
    auto_pick_handled: Rc<Cell<bool>>,
}

/// Strict `YYYY-MM-DD` parse for the `DatePicker` value (B-351).
///
/// Accepts only complete dates with a real calendar day, so the entry can
/// report `DateChanged` on settled values instead of every keystroke: month
/// 1-12 and day 1..month length, leap years included. `None` covers partial
/// keystrokes ("2026-0"), impossible days ("2026-02-30") and any other text.
fn parse_iso_date_strict(text: &str) -> Option<(i32, u32, u32)> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    for (index, byte) in bytes.iter().enumerate() {
        if index != 4 && index != 7 && !byte.is_ascii_digit() {
            return None;
        }
    }
    let year = text[0..4].parse::<i32>().ok()?;
    let month = text[5..7].parse::<u32>().ok()?;
    let day = text[8..10].parse::<u32>().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        _ => 28,
    };
    (1..=max_day).contains(&day).then_some((year, month, day))
}

pub struct GtkBackend {
    app: gtk::Application,
    widgets: HashMap<WidgetId, NativeWidget>,
    menus: HashMap<MenuId, NativeMenu>,
    /// Backend-side ordered rows per menu (MENU-002b, B-466); the model is
    /// rebuilt from these after a dynamic insert/remove.
    menu_entries: HashMap<MenuId, Vec<MenuEntry>>,
    /// Owning menu per leaf item, so relabel/removal can find its model.
    menu_item_menus: HashMap<MenuItemId, MenuId>,
    /// Stateful `SimpleAction` per checkable menu item (CAP-027, B-278).
    /// Items start stateless; the first `set_menu_item_checked` converts the
    /// item's action in place (same action name, so the `gio::Menu` model
    /// needs no rebuild).
    menu_checkable_actions: Rc<RefCell<HashMap<MenuItemId, gtk::gio::SimpleAction>>>,
    /// Radio membership recorded by `declare_menu_radio_group`, so a user
    /// toggle can uncheck peers through their native actions.
    menu_radio_membership: Rc<RefCell<HashMap<MenuItemId, Vec<MenuItemId>>>>,
    /// Parent menu per submenu, so `remove_submenu` can detach a subtree.
    submenu_parents: HashMap<MenuId, MenuId>,
    /// Invisible group anchor per parent for `RadioButton` widgets (B-339):
    /// `GtkCheckButton` only renders a radio indicator when it belongs to a
    /// group, and GTK forbids a button from being its own group, so each
    /// parent keeps one never-parented anchor that its radios join.
    radio_anchors: HashMap<WidgetId, gtk::CheckButton>,
    context_menus: HashMap<WidgetId, MenuId>,
    context_gestures: HashMap<WidgetId, gtk::GestureClick>,
    row_drag_sources: HashMap<WidgetId, gtk::DragSource>,
    row_drop_targets: HashSet<WidgetId>,
    /// Selection bookkeeping per list widget (B-473), shared with the
    /// widget's `row-selected` handlers.
    list_selection: HashMap<WidgetId, ListSelectionState>,
    /// Key order materialized by the keyed-row path (DX-009, B-528), aligned
    /// with the widget's current rows. A whole-set write removes the entry so
    /// the next keyed apply rebuilds and re-records it instead of guessing
    /// which row belongs to which key.
    keyed_row_order: HashMap<WidgetId, Vec<RowKey>>,
    /// Page labels for `Tabs` widgets (B-349), seeded from `spec.tab_items`
    /// and updated by `set_tab_items`; consumed when a page is attached.
    tab_items: HashMap<WidgetId, Vec<String>>,
    canvas_scenes: HashMap<WidgetId, Rc<RefCell<Option<CanvasScene>>>>,
    canvas_surfaces: HashMap<WidgetId, Rc<RefCell<Option<CanvasSurface>>>>,
    /// Calendar affordance per `DatePicker` (B-351): the popover is
    /// parented to its entry and owns the calendar as its child.
    date_picker_popovers: HashMap<WidgetId, gtk::Popover>,
    events: Rc<RefCell<VecDeque<UiEvent>>>,
    alert_levels: Rc<RefCell<HashMap<WidgetId, AlertLevel>>>,
    /// Picker mode per file chooser, read at dialog time (PG-103).
    file_chooser_modes: Rc<RefCell<HashMap<WidgetId, FileChooserMode>>>,
    css_providers: Vec<gtk::CssProvider>,
    /// Resolved theme applied by `set_theme` (CAP-004b); its CSS is loaded
    /// into a single display provider that is reloaded in place.
    theme: Option<Theme>,
    theme_provider: Option<gtk::CssProvider>,
    /// Multi-child host per window (B-449): a `GtkWindow` has a single
    /// `set_child` slot, so the first child attach installs this vertical
    /// box and every later attach appends to it (the Windows lane stacks
    /// window children the same way).
    window_hosts: HashMap<WidgetId, gtk::Box>,
    /// Windows whose close request is intercepted (PA-101f); shared with
    /// each window's `close-request` handler, which reports
    /// `UiEvent::CloseRequested` and stops the default close while the id
    /// is present (B-493).
    close_guards: Rc<RefCell<HashSet<WidgetId>>>,
    /// Set by the thread-safe wake handle (ASYNC-002 / B-199); `poll_event`
    /// and `wait_event` swap it and report `UiEvent::TasksPending` once, so a
    /// `UiProxy` post drains promptly instead of waiting for an organic event.
    wake_flag: Arc<AtomicBool>,
}

/// A `Send + Sync` wake for the process-global default `GMainContext`.
///
/// `MainContext` itself is not `Send`, but `g_main_context_wakeup` is
/// documented as callable from any thread and the default context lives for
/// the whole process, so the raw handle is safe to move into the wake closure
/// (B-199).
struct DefaultContextWaker(*mut gtk::glib::ffi::GMainContext);

// SAFETY: the pointer is the default main context's, which outlives every
// backend, and GLib documents `g_main_context_wakeup` as thread-safe.
unsafe impl Send for DefaultContextWaker {}
unsafe impl Sync for DefaultContextWaker {}

impl DefaultContextWaker {
    fn new() -> Self {
        let context = gtk::glib::MainContext::default();
        Self(context.to_glib_none().0)
    }

    fn wake(&self) {
        if !self.0.is_null() {
            unsafe { gtk::glib::ffi::g_main_context_wakeup(self.0) }
        }
    }
}

impl GtkBackend {
    pub fn new(app_id: &str) -> Self {
        let app = gtk::Application::builder().application_id(app_id).build();
        // AT-SPI announces the application node from the GLib program name
        // (`g_get_prgname`); the backend never runs `g_application_run`, so
        // GLib leaves it unset and the bus reports the app as "Unnamed"
        // (B-500). The app id is the only name the backend receives, so
        // humanize it into a stable announcement. `application_name` is set
        // too, for GLib consumers that read that property instead.
        let display_name = application_display_name(app_id);
        gtk::glib::set_prgname(Some(&display_name));
        gtk::glib::set_application_name(&display_name);
        app.connect_activate(|_| {});
        let _ = app.register(None::<&gtk::gio::Cancellable>);
        let events = Rc::new(RefCell::new(VecDeque::new()));
        // Report system light/dark transitions through the event stream
        // (CAP-004c): GTK's settings object owns the desktop preference.
        if let Some(settings) = gtk::Settings::default() {
            let theme_events = Rc::clone(&events);
            // `connect_notify` requires a `Send + Sync` closure; the event queue
            // is `Rc`-shared on the GTK main thread, so use the local variant.
            settings.connect_notify_local(Some("gtk-theme-name"), move |settings, _| {
                if let Some(mode) = theme_mode_from_settings(settings) {
                    theme_events
                        .borrow_mut()
                        .push_back(UiEvent::ThemeChanged { mode });
                }
            });
            let theme_events = Rc::clone(&events);
            settings.connect_notify_local(
                Some("gtk-application-prefer-dark-theme"),
                move |settings, _| {
                    if let Some(mode) = theme_mode_from_settings(settings) {
                        theme_events
                            .borrow_mut()
                            .push_back(UiEvent::ThemeChanged { mode });
                    }
                },
            );
        }
        // Display transitions (CAP-005b, B-383): a fresh `DisplayInfo` for the
        // monitor whose geometry or scale changed, and for the monitor added
        // or removed at the model's position, so apps can re-query
        // `Ui::displays()`. The payload never guesses a primary flag - GDK4
        // has none.
        if let Some(display) = gtk::gdk::Display::default() {
            use gtk::gio::prelude::ListModelExt;

            let monitors = display.monitors();
            let list_events = Rc::clone(&events);
            {
                let monitors = monitors.clone();
                monitors.connect_items_changed(move |model, position, _removed, _added| {
                    let index = position.min(model.n_items().saturating_sub(1));
                    if let Some(monitor) = model
                        .item(index)
                        .and_then(|object| object.downcast::<gtk::gdk::Monitor>().ok())
                    {
                        list_events.borrow_mut().push_back(UiEvent::DisplayChanged {
                            display: gtk_display_info(&monitor, index as usize),
                        });
                    }
                });
            }
            for index in 0..monitors.n_items() {
                let Some(monitor) = monitors
                    .item(index)
                    .and_then(|object| object.downcast::<gtk::gdk::Monitor>().ok())
                else {
                    continue;
                };
                let metric_events = Rc::clone(&events);
                let monitor_index = index as usize;
                monitor.connect_invalidate(move |monitor| {
                    metric_events
                        .borrow_mut()
                        .push_back(UiEvent::DisplayChanged {
                            display: gtk_display_info(monitor, monitor_index),
                        });
                });
            }
        }
        let mut backend = Self {
            app,
            widgets: HashMap::new(),
            menus: HashMap::new(),
            menu_entries: HashMap::new(),
            menu_item_menus: HashMap::new(),
            menu_checkable_actions: Rc::new(RefCell::new(HashMap::new())),
            menu_radio_membership: Rc::new(RefCell::new(HashMap::new())),
            submenu_parents: HashMap::new(),
            radio_anchors: HashMap::new(),
            context_menus: HashMap::new(),
            context_gestures: HashMap::new(),
            row_drag_sources: HashMap::new(),
            row_drop_targets: HashSet::new(),
            list_selection: HashMap::new(),
            keyed_row_order: HashMap::new(),
            tab_items: HashMap::new(),
            canvas_scenes: HashMap::new(),
            canvas_surfaces: HashMap::new(),
            date_picker_popovers: HashMap::new(),
            events,
            alert_levels: Rc::new(RefCell::new(HashMap::new())),
            file_chooser_modes: Rc::new(RefCell::new(HashMap::new())),
            css_providers: Vec::new(),
            theme: None,
            theme_provider: None,
            window_hosts: HashMap::new(),
            close_guards: Rc::new(RefCell::new(HashSet::new())),
            wake_flag: Arc::new(AtomicBool::new(false)),
        };

        // Always-on alert-severity accents (B-481): `AlertDialog` is a
        // placeholder button on GTK, so the shared `AlertLevel` needs a visible
        // affordance before the dialog opens.
        if let Some(display) = gtk::gdk::Display::default() {
            let provider = gtk::CssProvider::new();
            provider.load_from_data(&alert_severity_css());
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            backend.css_providers.push(provider);
        }

        backend
    }

    /// Registers the `SimpleAction` (and optional accelerator) behind a menu
    /// row; `create_menu_item` and the dynamic `insert_menu_item` share this
    /// so a rebuilt row behaves exactly like a creation-time one (MENU-002b,
    /// B-466).
    fn add_menu_action(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let action_name = menu_action_id(menu_id, item_id);
        let detailed = format!("app.{action_name}");
        let action = gtk::gio::SimpleAction::new(&action_name, None);
        let events = Rc::clone(&self.events);
        action.connect_activate(move |_, _| {
            events
                .borrow_mut()
                .push_back(UiEvent::MenuItemSelected { menu_id, item_id });
        });
        self.app.add_action(&action);

        if let Some(value) = shortcut {
            let Some(accel) = to_gtk_accelerator(value) else {
                return Err(GuiError::Backend(format!(
                    "Invalid shortcut format: {value}"
                )));
            };
            self.app.set_accels_for_action(&detailed, &[accel.as_str()]);
        }
        Ok(())
    }

    /// Drops a removed row's action and accelerator (MENU-002b, B-466).
    fn drop_menu_action(&self, menu_id: MenuId, item_id: MenuItemId) {
        let action_name = menu_action_id(menu_id, item_id);
        let detailed = format!("app.{action_name}");
        self.app.set_accels_for_action(&detailed, &[]);
        self.app.remove_action(&action_name);
        // Checkable registries go with the row so a reused id starts clean
        // (CAP-027, B-278).
        self.menu_checkable_actions.borrow_mut().remove(&item_id);
        self.menu_radio_membership.borrow_mut().remove(&item_id);
    }

    /// Converts an item's stateless action into a stateful boolean action
    /// under the same action name (CAP-027, B-278). The `gio::Menu` model
    /// references actions by name, so the rows need no rebuild; a user
    /// activation arrives as `change-state`, commits the new state, unchecks
    /// radio peers, and reports one [`UiEvent::MenuItemToggled`].
    fn convert_menu_action_to_checkable(
        &self,
        menu_id: MenuId,
        item_id: MenuItemId,
        checked: bool,
    ) -> gtk::gio::SimpleAction {
        let action_name = menu_action_id(menu_id, item_id);
        self.app.remove_action(&action_name);
        let action =
            gtk::gio::SimpleAction::new_stateful(&action_name, None, &checked.to_variant());
        let events = Rc::clone(&self.events);
        let membership = Rc::clone(&self.menu_radio_membership);
        let actions = Rc::clone(&self.menu_checkable_actions);
        action.connect_change_state(move |action, value| {
            let checked = value.and_then(|value| value.get::<bool>()).unwrap_or(false);
            action.set_state(&checked.to_variant());
            if checked {
                let peers = membership
                    .borrow()
                    .get(&item_id)
                    .cloned()
                    .unwrap_or_default();
                let registry = actions.borrow();
                for peer in peers {
                    if peer != item_id {
                        if let Some(peer_action) = registry.get(&peer) {
                            peer_action.set_state(&false.to_variant());
                        }
                    }
                }
            }
            events.borrow_mut().push_back(UiEvent::MenuItemToggled {
                menu_id,
                item_id,
                checked,
            });
        });
        self.app.add_action(&action);
        self.menu_checkable_actions
            .borrow_mut()
            .insert(item_id, action.clone());
        action
    }

    /// Rebuilds one menu's `gio::Menu` model from the backend's ordered rows
    /// (MENU-002b, B-466): `gio::Menu` cannot remove a row by handle, so the
    /// model is emptied and re-appended after a structural change. The rows'
    /// actions live on the application and are unaffected.
    fn rebuild_menu_model(&self, menu_id: MenuId) {
        let (Some(entries), Some(native)) =
            (self.menu_entries.get(&menu_id), self.menus.get(&menu_id))
        else {
            return;
        };
        native.items.remove_all();
        for entry in entries {
            match entry {
                MenuEntry::Item { item_id, text } => {
                    let detailed = format!("app.{}", menu_action_id(menu_id, *item_id));
                    native.items.append(Some(text), Some(&detailed));
                }
                MenuEntry::Submenu { submenu_id, text } => {
                    if let Some(child) = self.menus.get(submenu_id) {
                        native.items.append_submenu(Some(text), &child.items);
                    }
                }
            }
        }
    }

    /// Returns the multi-child host for `window_id`, installing a vertical
    /// box as the window's single child on first use (B-449).
    fn ensure_window_host(
        &mut self,
        window_id: WidgetId,
        window: &gtk::ApplicationWindow,
    ) -> gtk::Box {
        if let Some(host) = self.window_hosts.get(&window_id) {
            return host.clone();
        }
        let host = gtk::Box::new(gtk::Orientation::Vertical, 6);
        window.set_child(Some(&host));
        self.window_hosts.insert(window_id, host.clone());
        host
    }

    /// Rebuilds a toolbar's native composition (NPC-008b / B-435). Shared by
    /// `create_widget` (declarative rows) and `set_toolbar_items`.
    fn apply_toolbar_items(
        &mut self,
        widget_id: WidgetId,
        items: &[ToolbarItem],
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let toolbar = match self.widgets.get(&widget_id) {
            Some(NativeWidget::Toolbar(toolbar)) => toolbar,
            Some(_) => return Err(GuiError::UnsupportedWidget("set_toolbar_items")),
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };
        let root = toolbar.root.clone();
        let state = Rc::clone(&toolbar.items);
        let toggles = Rc::clone(&toolbar.toggles);
        let syncing = Rc::clone(&toolbar.syncing);
        let events = Rc::clone(&self.events);

        *state.borrow_mut() = items.to_vec();
        toggles.borrow_mut().clear();
        syncing.set(true);
        while let Some(child) = root.first_child() {
            root.remove(&child);
        }
        root.set_spacing(4);
        root.set_orientation(gtk_toolbar_orientation(orientation));

        for item in items {
            match item {
                ToolbarItem::Separator => {
                    root.append(&gtk::Separator::new(gtk_toolbar_separator(orientation)));
                }
                ToolbarItem::Tool(tool) => {
                    let button = build_tool_button(tool);
                    if let Some(tooltip) = &tool.tooltip {
                        button.set_tooltip_text(Some(tooltip));
                    }
                    button.set_sensitive(tool.enabled);
                    button.set_visible(tool.visible);
                    apply_tool_accessible_name(&button, tool);
                    let tool_id = tool.id;
                    let checkable = tool.checkable;

                    // Hover and right-click report through the same event
                    // shapes as the Win32 hot-item and WM_CONTEXTMENU paths
                    // (NPC-008a/B-390).
                    let motion = gtk::EventControllerMotion::new();
                    {
                        let events = Rc::clone(&events);
                        motion.connect_enter(move |_, _, _| {
                            push_tool_hover(&events, widget_id, Some(tool_id));
                        });
                    }
                    {
                        let events = Rc::clone(&events);
                        motion.connect_leave(move |_| push_tool_hover(&events, widget_id, None));
                    }
                    button.add_controller(motion);
                    let context = gtk::GestureClick::new();
                    context.set_button(3);
                    {
                        let events = Rc::clone(&events);
                        context.connect_pressed(move |_, _, _, _| {
                            push_tool_context(&events, widget_id, tool_id);
                        });
                    }
                    button.add_controller(context);

                    {
                        let state = Rc::clone(&state);
                        let toggles = Rc::clone(&toggles);
                        let syncing = Rc::clone(&syncing);
                        let events = Rc::clone(&events);
                        button.connect_clicked(move |_| {
                            if syncing.get() {
                                return;
                            }
                            emit_tool_click(widget_id, tool_id, &state, &events);
                            if checkable {
                                // Mirror the model back onto every toggle so
                                // radio exclusivity un-checks the peers.
                                syncing.set(true);
                                let model = state.borrow();
                                for (id, peer) in toggles.borrow().iter() {
                                    if let Some(spec) = toolbar::find_tool(&model, *id) {
                                        peer.set_active(spec.checked);
                                    }
                                }
                                drop(model);
                                syncing.set(false);
                            }
                        });
                    }
                    if checkable {
                        if let Some(toggle) = button.downcast_ref::<gtk::ToggleButton>() {
                            toggles.borrow_mut().push((tool.id, toggle.clone()));
                        }
                    }
                    root.append(&button);
                }
            }
        }
        syncing.set(false);
        Ok(())
    }

    pub fn run(self) {
        self.app.run();
    }
}

/// Locates the input-method context a standard text control uses. `GtkEntry`
/// keeps its text in an internal `GtkText` child and `GtkTextView` handles its
/// own editing, but both create a `GtkIMMulticontext` and attach it to an
/// internal `GtkEventControllerKey` that is registered with
/// `gtk_widget_add_controller` (verified against the GTK 4.6/4.12/4.16
/// sources), so the controller list exposes GTK's own context. The backend
/// only observes that context instead of installing a second one, which would
/// fight over the platform IME.
fn find_text_control_im_context(widget: &gtk::Widget) -> Option<gtk::IMContext> {
    // `gtk::prelude` re-exports the glib/gdk traits, but `ListModelExt`
    // (for `n_items`/`item`) lives in the gio prelude.
    use gtk::gio::prelude::ListModelExt;
    use gtk::prelude::*;
    let mut pending = vec![widget.clone()];
    while let Some(current) = pending.pop() {
        let controllers = current.observe_controllers();
        for index in 0..controllers.n_items() {
            let Some(object) = controllers.item(index) else {
                continue;
            };
            let Ok(controller) = object.downcast::<gtk::EventControllerKey>() else {
                continue;
            };
            if let Some(context) = controller.im_context() {
                return Some(context);
            }
        }
        let mut child = current.first_child();
        while let Some(next) = child {
            pending.push(next.clone());
            child = next.next_sibling();
        }
    }
    None
}

/// Reports committed text and the composition lifecycle from an IM context as
/// the CAP-002c `Char`/`CompositionChanged` events (B-225, extended to the
/// standard text controls in B-228). One `Char` is reported per commit;
/// preedit updates are de-duplicated and the end of a composition reports
/// `None` exactly once, matching the Win32 lane's contract.
fn bridge_im_context_events(
    im_context: &gtk::IMContext,
    widget_id: WidgetId,
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
) {
    use gtk::prelude::*;
    let commit_events = Rc::clone(events);
    im_context.connect_commit(move |_context, text| {
        // Control characters are keys, not text (the documented contract);
        // the Win32 lane filters them per code unit in `join_char_unit`.
        let text: String = text.chars().filter(|ch| !ch.is_control()).collect();
        if text.is_empty() {
            return;
        }
        commit_events
            .borrow_mut()
            .push_back(UiEvent::Char { widget_id, text });
    });
    // Preedit changes are the composition lifecycle: report updates while
    // composing and one `None` when the preedit clears.
    let preedit_events = Rc::clone(events);
    let preedit_state: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    im_context.connect_preedit_changed(move |context| {
        let preedit = context.preedit_string().0.to_string();
        let mut state = preedit_state.borrow_mut();
        if preedit.is_empty() {
            if state.take().is_some() {
                preedit_events
                    .borrow_mut()
                    .push_back(UiEvent::CompositionChanged {
                        widget_id,
                        text: None,
                    });
            }
        } else if state.as_deref() != Some(preedit.as_str()) {
            *state = Some(preedit.clone());
            preedit_events
                .borrow_mut()
                .push_back(UiEvent::CompositionChanged {
                    widget_id,
                    text: Some(preedit),
                });
        }
    });
}

/// Applies a portable `ImageFit` to a GTK picture (PG-102).
///
/// `ContentFit` has no natural-size value, so `ImageFit::None` reports the
/// typed capability error instead of approximating; the candidate mapping
/// (`ContentFit::ScaleDown` plus `set_can_shrink(false)`) needs Linux-lane
/// verification before it can be claimed.
fn apply_image_fit(picture: &gtk::Picture, fit: ImageFit) -> GuiResult<()> {
    let content_fit = match fit {
        ImageFit::Contain => gtk::ContentFit::Contain,
        ImageFit::Cover => gtk::ContentFit::Cover,
        ImageFit::Fill => gtk::ContentFit::Fill,
        ImageFit::None => return Err(GuiError::UnsupportedCapability("image_fit_none".to_owned())),
    };
    picture.set_content_fit(content_fit);
    Ok(())
}

/// Loads a source image synchronously into a GTK picture (B-459).
///
/// `GtkPicture::set_filename` loads asynchronously, and the default
/// `can-shrink` reports a zero minimum height - combined with the
/// `GtkScrolledWindow` container (whose request is its child's *minimum*),
/// the picture collapsed to 0x0 and every Linux image capture rendered
/// blank. A synchronous `GdkTexture` load plus `set_can_shrink(false)` pins
/// the natural size before the first allocation and surfaces unreadable
/// files as a typed error instead of a silent empty widget.
fn load_image_texture(picture: &gtk::Picture, source: &str) -> GuiResult<()> {
    let texture = gtk::gdk::Texture::from_filename(source)
        .map_err(|error| GuiError::Backend(format!("failed to load image {source}: {error}")))?;
    picture.set_paintable(Some(&texture));
    picture.set_can_shrink(false);
    Ok(())
}

impl Backend for GtkBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let events = Rc::clone(&self.events);
        let native = match spec.kind {
            WidgetKind::Window => {
                let win = gtk::ApplicationWindow::new(&self.app);
                let (width, height) = spec.size.unwrap_or((640, 480));
                win.set_default_size(width, height);
                if let Some(title) = &spec.text {
                    win.set_title(Some(title));
                }
                let widget_id = spec.id;
                let close_events = Rc::clone(&events);
                // Close interception (PA-101f / B-493): a guarded window
                // reports `CloseRequested` and stays open (the app decides),
                // mirroring the Win32 `WM_CLOSE` brush-off; an unguarded one
                // reports `WindowClosed` and proceeds.
                let close_guards = Rc::clone(&self.close_guards);
                win.connect_close_request(move |_| {
                    if close_guards.borrow().contains(&widget_id) {
                        close_events
                            .borrow_mut()
                            .push_back(UiEvent::CloseRequested { widget_id });
                        return gtk::glib::Propagation::Stop;
                    }
                    close_events
                        .borrow_mut()
                        .push_back(UiEvent::WindowClosed { widget_id });
                    gtk::glib::Propagation::Proceed
                });
                let widget_id = spec.id;
                let width_events = Rc::clone(&events);
                win.connect_notify_local(Some("width"), move |value, _| {
                    width_events.borrow_mut().push_back(UiEvent::WindowResized {
                        widget_id,
                        width: value.width(),
                        height: value.height(),
                    });
                });
                let widget_id = spec.id;
                let height_events = Rc::clone(&events);
                win.connect_notify_local(Some("height"), move |value, _| {
                    height_events
                        .borrow_mut()
                        .push_back(UiEvent::WindowResized {
                            widget_id,
                            width: value.width(),
                            height: value.height(),
                        });
                });
                NativeWidget::Window(win)
            }
            WidgetKind::Container => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                let content = gtk::Box::new(gtk_orientation(direction), 6);
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_child(Some(&content));
                let container = NativeContainer {
                    scroller,
                    content,
                    label_frame: None,
                };
                set_container_scroll_policy(
                    &container,
                    spec.container_scroll_vertical,
                    spec.container_scroll_horizontal,
                );
                NativeWidget::Container(container)
            }
            WidgetKind::GroupBox => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                let content = gtk::Box::new(gtk_orientation(direction), 6);
                let frame = gtk::Frame::new(spec.text.as_deref());
                frame.set_child(Some(&content));
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_child(Some(&frame));
                let container = NativeContainer {
                    scroller,
                    content,
                    label_frame: Some(frame),
                };
                set_container_scroll_policy(
                    &container,
                    spec.container_scroll_vertical,
                    spec.container_scroll_horizontal,
                );
                NativeWidget::GroupBox(container)
            }
            WidgetKind::SplitPane => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Horizontal);
                let paned = gtk::Paned::new(gtk_orientation(direction));
                let ratio = spec.split_ratio.unwrap_or(50) as i32;
                paned.set_position(ratio.max(0));
                NativeWidget::SplitPane(paned)
            }
            WidgetKind::Label => NativeWidget::Label(gtk::Label::new(spec.text.as_deref())),
            WidgetKind::Button => {
                let label = spec.text.clone().unwrap_or_else(|| "Button".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((72, 48));
                button.set_size_request(width, height);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                button.connect_clicked(move |_| {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::Clicked { widget_id });
                });
                NativeWidget::Button(button)
            }
            WidgetKind::RadioButton => {
                let label = spec.text.clone().unwrap_or_else(|| "Option".to_owned());
                let radio = gtk::CheckButton::with_label(&label);
                if let Some(checked) = spec.checked {
                    radio.set_active(checked);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                radio.connect_toggled(move |value| {
                    events.borrow_mut().push_back(UiEvent::Toggled {
                        widget_id,
                        checked: value.is_active(),
                    });
                });
                NativeWidget::RadioButton(radio)
            }
            WidgetKind::Slider => {
                let (min, max) = spec.range.unwrap_or((0, 100));
                let step = spec.step.unwrap_or(1).max(1);
                let slider = gtk::Scale::with_range(
                    gtk::Orientation::Horizontal,
                    min as f64,
                    max.max(min + 1) as f64,
                    step as f64,
                );
                slider.set_value(spec.value.unwrap_or(min) as f64);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                slider.connect_value_changed(move |value| {
                    events.borrow_mut().push_back(UiEvent::ValueChanged {
                        widget_id,
                        value: value.value().round() as i32,
                    });
                });
                NativeWidget::Slider(slider)
            }
            WidgetKind::SpinBox => {
                let (min, max) = spec.range.unwrap_or((0, 100));
                let step = spec.step.unwrap_or(1).max(1);
                let spin =
                    gtk::SpinButton::with_range(min as f64, max.max(min + 1) as f64, step as f64);
                spin.set_value(spec.value.unwrap_or(min) as f64);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                spin.connect_value_changed(move |value| {
                    events.borrow_mut().push_back(UiEvent::ValueChanged {
                        widget_id,
                        value: value.value().round() as i32,
                    });
                });
                NativeWidget::SpinBox(spin)
            }
            WidgetKind::Separator => {
                NativeWidget::Separator(gtk::Separator::new(gtk::Orientation::Horizontal))
            }
            WidgetKind::Tabs => {
                let notebook = gtk::Notebook::new();
                if let Some(index) = spec.selected_index {
                    notebook.set_current_page(Some(index as u32));
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                notebook.connect_switch_page(move |_, _, page_num| {
                    events.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected: Some(page_num.to_string()),
                        index: Some(page_num as usize),
                    });
                });
                NativeWidget::Tabs(notebook)
            }
            WidgetKind::Image => {
                let picture = gtk::Picture::new();
                if let Some(source) = &spec.image_source {
                    // Best-effort at creation like `image_fit`: a missing
                    // asset keeps the empty picture and `set_image_source`
                    // reports the typed error when called explicitly.
                    let _ = load_image_texture(&picture, source);
                }

                // Creation is best-effort like `image_source`: an unsupported
                // mode is reported by `set_image_fit` rather than blocking
                // widget creation.
                let _ = apply_image_fit(&picture, spec.image_fit);

                // PG-101: the first click reports `Clicked` on release; the
                // second press of a double click reports `Activated`, so a
                // grid observes selection before activation (the same split
                // the row widgets use).
                let widget_id = spec.id;
                let click = gtk::GestureClick::new();
                click.set_button(gtk::gdk::BUTTON_PRIMARY);
                let press_events = Rc::clone(&events);
                click.connect_pressed(move |_gesture, n_press, _x, _y| {
                    if n_press == 2 {
                        press_events.borrow_mut().push_back(UiEvent::Activated {
                            widget_id,
                            index: None,
                        });
                    }
                });
                let release_events = Rc::clone(&events);
                click.connect_released(move |_gesture, n_press, _x, _y| {
                    if n_press == 1 {
                        release_events
                            .borrow_mut()
                            .push_back(UiEvent::Clicked { widget_id });
                    }
                });
                picture.add_controller(click);

                // Keyboard activation follows the CAP-002 opt-in: the image
                // becomes focusable through `Ui::set_focusable`, and Enter or
                // Space on the focused picture reports `Activated` like the
                // other controls' native activation.
                let keys = gtk::EventControllerKey::new();
                let key_events = Rc::clone(&events);
                keys.connect_key_pressed(move |controller, key, _keycode, _state| {
                    let focused = controller.widget().map(|w| w.is_focus()).unwrap_or(false);
                    if focused
                        && matches!(
                            key,
                            gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter | gtk::gdk::Key::space
                        )
                    {
                        key_events.borrow_mut().push_back(UiEvent::Activated {
                            widget_id,
                            index: None,
                        });
                    }
                    gtk::glib::Propagation::Proceed
                });
                picture.add_controller(keys);

                NativeWidget::Image(picture)
            }
            WidgetKind::DatePicker => {
                let entry = gtk::Entry::new();
                entry.set_placeholder_text(Some("YYYY-MM-DD"));
                if let Some(text) = &spec.date_value {
                    entry.set_text(text);
                }
                // Calendar affordance (B-351): the entry stays the single
                // native handle and keeps owning the value, while a
                // secondary icon opens a popover calendar - matching the
                // roadmap's "date chooser/calendar control" the way Win32
                // (`DATETIMEPICK_CLASSW`, B-214) and Cocoa (`NSDatePicker`,
                // B-190) already do. Hosts without an icon theme simply
                // render no icon; the entry keeps working either way.
                entry.set_icon_from_icon_name(
                    gtk::EntryIconPosition::Secondary,
                    Some("x-office-calendar"),
                );
                entry.set_icon_tooltip_text(gtk::EntryIconPosition::Secondary, Some("Pick a date"));
                let calendar = gtk::Calendar::new();
                let popover = gtk::Popover::new();
                popover.set_child(Some(&calendar));
                popover.set_parent(&entry);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                entry.connect_changed(move |value| {
                    let text = value.text();
                    // Partial keystrokes ("2026-0", "2026-02-3") are not a
                    // date yet, so only complete, real `YYYY-MM-DD` text
                    // reports `DateChanged` - the same settled-value
                    // semantics as the native pickers (Win32 reports on
                    // `DTN_DATETIMECHANGE`, never mid-typing).
                    if parse_iso_date_strict(&text).is_some() {
                        events.borrow_mut().push_back(UiEvent::DateChanged {
                            widget_id,
                            iso_date: text.to_string(),
                        });
                    }
                });
                // Seeding the calendar from the entry also emits
                // `day-selected`; this flag keeps that programmatic set from
                // being read as a user pick.
                let seeding = Rc::new(Cell::new(false));
                {
                    let entry = entry.clone();
                    let calendar = calendar.clone();
                    let popover = popover.clone();
                    let seeding = Rc::clone(&seeding);
                    entry.connect_icon_press(move |value, position| {
                        if position != gtk::EntryIconPosition::Secondary {
                            return;
                        }
                        if let Some((year, month, day)) = parse_iso_date_strict(&value.text()) {
                            if let Ok(date) = gtk::glib::DateTime::new(
                                &gtk::glib::TimeZone::utc(),
                                year,
                                month as i32,
                                day as i32,
                                0,
                                0,
                                0.0,
                            ) {
                                seeding.set(true);
                                calendar.select_day(&date);
                                seeding.set(false);
                            }
                        }
                        popover.popup();
                    });
                }
                {
                    let entry = entry.clone();
                    let popover = popover.clone();
                    calendar.connect_day_selected(move |calendar| {
                        if seeding.get() {
                            return;
                        }
                        let date = calendar.date();
                        // Writing through the entry keeps one `DateChanged`
                        // source; the popover closes once the day is applied.
                        entry.set_text(&format!(
                            "{:04}-{:02}-{:02}",
                            date.year(),
                            date.month(),
                            date.day_of_month()
                        ));
                        popover.popdown();
                    });
                }
                self.date_picker_popovers.insert(spec.id, popover);
                NativeWidget::DatePicker(entry)
            }
            WidgetKind::LinkLabel => {
                let label = spec.text.clone().unwrap_or_else(|| "Open link".to_owned());
                let url = spec
                    .link_url
                    .clone()
                    .unwrap_or_else(|| "https://example.com".to_owned());
                let link = gtk::LinkButton::builder().uri(&url).label(&label).build();
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                link.connect_clicked(move |value| {
                    events.borrow_mut().push_back(UiEvent::LinkActivated {
                        widget_id,
                        url: value.uri().to_string(),
                    });
                });
                NativeWidget::LinkLabel(link)
            }
            WidgetKind::ListView => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                let items = data_list_items(spec);
                let drop_config = spec.row_drop_target.then(|| (Rc::clone(&events), spec.id));
                set_data_list_widget_items(&list, &items, drop_config);
                let widget_id = spec.id;
                let row_state = ListSelectionState::default();
                let row_suppress = Rc::clone(&row_state.suppress);
                let row_user_input = Rc::clone(&row_state.user_input);
                let row_auto_handled = Rc::clone(&row_state.auto_pick_handled);
                let selection_events = Rc::clone(&events);
                list.connect_row_selected(move |list, row| {
                    if row_suppress.get() {
                        return;
                    }
                    if !row_user_input.get() {
                        // No click or key press reached the list yet: this is
                        // GTK's own first-row pick, not a user choice.
                        if !row_auto_handled.get() {
                            row_auto_handled.set(true);
                            row_suppress.set(true);
                            list.unselect_all();
                            row_suppress.set(false);
                        }
                        return;
                    }
                    let selected = row
                        .as_ref()
                        .and_then(|value| value.child())
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                        .map(|label| label.text().to_string());
                    let index = row.as_ref().and_then(|value| {
                        let row_index = value.index();
                        (row_index >= 0).then_some(row_index as usize)
                    });
                    selection_events
                        .borrow_mut()
                        .push_back(UiEvent::SelectionChanged {
                            widget_id,
                            selected,
                            index,
                        });
                });
                let multi_state = row_state.clone();
                let multi_events = Rc::clone(&events);
                list.connect_selected_rows_changed(move |list| {
                    if multi_state.suppress.get() || !multi_state.user_input.get() {
                        return;
                    }
                    if list.selection_mode() == gtk::SelectionMode::Multiple {
                        let indices: Vec<usize> = list
                            .selected_rows()
                            .iter()
                            .map(|row| row.index() as usize)
                            .collect();
                        multi_events
                            .borrow_mut()
                            .push_back(UiEvent::MultiSelectionChanged { widget_id, indices });
                    }
                });
                let activated_events = Rc::clone(&events);
                list.connect_row_activated(move |_, row| {
                    let index = row.index();
                    activated_events.borrow_mut().push_back(UiEvent::Activated {
                        widget_id,
                        index: (index >= 0).then_some(index as usize),
                    });
                });
                let click_state = Rc::clone(&row_state.user_input);
                let click = gtk::GestureClick::new();
                click.connect_pressed(move |_, _, _, _| click_state.set(true));
                list.add_controller(click);
                let key_state = Rc::clone(&row_state.user_input);
                let keys = gtk::EventControllerKey::new();
                keys.connect_key_pressed(move |_, _, _, _| {
                    key_state.set(true);
                    gtk::glib::Propagation::Proceed
                });
                list.add_controller(keys);
                self.list_selection.insert(spec.id, row_state);
                NativeWidget::ListView(list)
            }
            WidgetKind::TreeView => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                let items = tree_rows(spec);
                let drop_config = spec.row_drop_target.then(|| (Rc::clone(&events), spec.id));
                set_data_list_widget_items(&list, &items, drop_config);
                let widget_id = spec.id;
                let row_state = ListSelectionState::default();
                let row_suppress = Rc::clone(&row_state.suppress);
                let row_user_input = Rc::clone(&row_state.user_input);
                let row_auto_handled = Rc::clone(&row_state.auto_pick_handled);
                let selection_events = Rc::clone(&events);
                list.connect_row_selected(move |list, row| {
                    if row_suppress.get() {
                        return;
                    }
                    if !row_user_input.get() {
                        // No click or key press reached the list yet: this is
                        // GTK's own first-row pick, not a user choice.
                        if !row_auto_handled.get() {
                            row_auto_handled.set(true);
                            row_suppress.set(true);
                            list.unselect_all();
                            row_suppress.set(false);
                        }
                        return;
                    }
                    let selected = row
                        .and_then(|value| value.child())
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                        .map(|label| label.text().to_string());
                    let index = row.map(|value| value.index() as usize);
                    selection_events
                        .borrow_mut()
                        .push_back(UiEvent::SelectionChanged {
                            widget_id,
                            selected,
                            index,
                        });
                });
                let multi_state = row_state.clone();
                let multi_events = Rc::clone(&events);
                list.connect_selected_rows_changed(move |list| {
                    if multi_state.suppress.get() || !multi_state.user_input.get() {
                        return;
                    }
                    if list.selection_mode() == gtk::SelectionMode::Multiple {
                        let indices: Vec<usize> = list
                            .selected_rows()
                            .iter()
                            .map(|row| row.index() as usize)
                            .collect();
                        multi_events
                            .borrow_mut()
                            .push_back(UiEvent::MultiSelectionChanged { widget_id, indices });
                    }
                });
                let activated_events = Rc::clone(&events);
                list.connect_row_activated(move |_, row| {
                    let index = row.index();
                    activated_events.borrow_mut().push_back(UiEvent::Activated {
                        widget_id,
                        index: (index >= 0).then_some(index as usize),
                    });
                });
                let click_state = Rc::clone(&row_state.user_input);
                let click = gtk::GestureClick::new();
                click.connect_pressed(move |_, _, _, _| click_state.set(true));
                list.add_controller(click);
                let key_state = Rc::clone(&row_state.user_input);
                let keys = gtk::EventControllerKey::new();
                keys.connect_key_pressed(move |_, _, _, _| {
                    key_state.set(true);
                    gtk::glib::Propagation::Proceed
                });
                list.add_controller(keys);
                self.list_selection.insert(spec.id, row_state);
                NativeWidget::TreeView(list)
            }
            WidgetKind::FileChooserDialog => {
                let label = spec
                    .text
                    .clone()
                    .unwrap_or_else(|| "Choose File…".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((180, 40));
                button.set_size_request(width, height);

                let widget_id = spec.id;
                let events = Rc::clone(&events);
                // The mode is read at click time so `Ui::set_file_chooser_mode`
                // applies to the next invocation (PG-103). `GtkFileDialog` is
                // the GTK 4.10 replacement for the retired
                // `GtkFileChooserNative`: each activation opens a fresh native
                // dialog and reports the chosen path through its callback.
                let chooser_modes = Rc::clone(&self.file_chooser_modes);
                chooser_modes
                    .borrow_mut()
                    .insert(spec.id, spec.file_chooser_mode);
                button.connect_clicked(move |value| {
                    let owner_window = value
                        .root()
                        .and_then(|root| root.downcast::<gtk::Window>().ok());
                    let mode = chooser_modes
                        .borrow()
                        .get(&widget_id)
                        .copied()
                        .unwrap_or_default();

                    let (title, accept) = match mode {
                        FileChooserMode::OpenFile => ("Select File", "Open"),
                        FileChooserMode::PickFolder => ("Select Folder", "Select Folder"),
                    };
                    let dialog = gtk::FileDialog::builder()
                        .title(title)
                        .modal(true)
                        .accept_label(accept)
                        .build();

                    let response_events = Rc::clone(&events);
                    let report = move |result: Result<gtk::gio::File, gtk::glib::Error>| {
                        let selected = result
                            .ok()
                            .and_then(|file| file.path())
                            .map(|path| path.to_string_lossy().to_string());
                        response_events
                            .borrow_mut()
                            .push_back(UiEvent::SelectionChanged {
                                widget_id,
                                selected,
                                index: None,
                            });
                    };
                    match mode {
                        FileChooserMode::OpenFile => {
                            dialog.open(
                                owner_window.as_ref(),
                                None::<&gtk::gio::Cancellable>,
                                report,
                            );
                        }
                        FileChooserMode::PickFolder => {
                            dialog.select_folder(
                                owner_window.as_ref(),
                                None::<&gtk::gio::Cancellable>,
                                report,
                            );
                        }
                    }
                });

                let auto_open = std::env::var("NGRS_AUTO_OPEN_FILE_CHOOSER")
                    .ok()
                    .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                if auto_open {
                    let opened_once = Rc::new(RefCell::new(false));
                    let opened_once_map = Rc::clone(&opened_once);
                    button.connect_map(move |value| {
                        if *opened_once_map.borrow() {
                            return;
                        }
                        *opened_once_map.borrow_mut() = true;
                        value.emit_clicked();
                    });
                }

                NativeWidget::FileChooserDialog(button)
            }
            WidgetKind::AlertDialog => {
                let label = spec.text.clone().unwrap_or_else(|| "Show Alert".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((180, 40));
                button.set_size_request(width, height);
                apply_alert_severity_classes(&button, spec.alert_level.unwrap_or(AlertLevel::Info));

                let widget_id = spec.id;
                let alert_levels = Rc::clone(&self.alert_levels);
                button.connect_clicked(move |value| {
                    let level = alert_levels
                        .borrow()
                        .get(&widget_id)
                        .copied()
                        .unwrap_or(AlertLevel::Info);

                    let owner_window = value
                        .root()
                        .and_then(|root| root.downcast::<gtk::Window>().ok());

                    let message = value
                        .label()
                        .map(|text| text.to_string())
                        .filter(|text| !text.is_empty())
                        .unwrap_or_else(|| "Alert".to_owned());

                    // `GtkMessageDialog` is deprecated in GTK 4.10, but
                    // `GtkAlertDialog` exposes no severity channel
                    // (`message_type`/`title`), so migrating this arm now
                    // would drop the info/warning/error distinction the
                    // shared model carries. B-481 tracks the GTK severity
                    // affordance; migrate together with that item.
                    #[allow(deprecated)]
                    {
                        let dialog = gtk::MessageDialog::builder()
                            .modal(true)
                            .message_type(gtk_alert_message_type(level))
                            .buttons(gtk::ButtonsType::Ok)
                            .text(message)
                            .title(gtk_alert_title(level))
                            .build();

                        if let Some(owner) = owner_window.as_ref() {
                            dialog.set_transient_for(Some(owner));
                        }

                        dialog.connect_response(|dialog, _| {
                            dialog.close();
                        });
                        dialog.set_visible(true);
                    }
                });

                NativeWidget::AlertDialog(button)
            }
            WidgetKind::TextInput => {
                let entry = gtk::Entry::new();
                if let Some(text) = &spec.text {
                    entry.set_text(text);
                }
                let widget_id = spec.id;
                let changed_events = Rc::clone(&events);
                entry.connect_changed(move |value| {
                    changed_events.borrow_mut().push_back(UiEvent::TextChanged {
                        widget_id,
                        text: value.text().to_string(),
                    });
                });
                let submitted_events = Rc::clone(&events);
                entry.connect_activate(move |value| {
                    submitted_events
                        .borrow_mut()
                        .push_back(UiEvent::TextSubmitted {
                            widget_id,
                            text: value.text().to_string(),
                        });
                });
                NativeWidget::TextInput(entry)
            }
            WidgetKind::TextArea => {
                let text_area = gtk::TextView::new();
                text_area.set_wrap_mode(gtk::WrapMode::WordChar);
                if let Some(text) = &spec.text {
                    text_area.buffer().set_text(text);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                text_area.buffer().connect_changed(move |buffer| {
                    let start = buffer.start_iter();
                    let end = buffer.end_iter();
                    events.borrow_mut().push_back(UiEvent::TextChanged {
                        widget_id,
                        text: buffer.text(&start, &end, true).to_string(),
                    });
                });
                NativeWidget::TextArea(text_area)
            }
            WidgetKind::VulkanCanvas => {
                let canvas = gtk::DrawingArea::new();
                let (width, height) = spec.size.unwrap_or((640, 360));
                canvas.set_size_request(width, height);
                let demo_cube = Rc::new(Cell::new(false));
                let draw_flag = Rc::clone(&demo_cube);
                canvas.set_draw_func(move |_, cr, width, height| {
                    if draw_flag.get() {
                        paint_demo_cube(cr, f64::from(width), f64::from(height));
                    }
                });
                let x11_child = Rc::new(RefCell::new(None));
                let resize_child = Rc::clone(&x11_child);
                canvas.connect_resize(move |area, _, _| {
                    let Some(child_window) = *resize_child.borrow() else {
                        return;
                    };
                    let Some(root) = area.root() else {
                        return;
                    };
                    let Ok(root_window) = root.downcast::<gtk::Window>() else {
                        return;
                    };
                    move_resize_x11_child_window(area, &root_window, child_window);
                });

                NativeWidget::VulkanCanvas(NativeVulkanCanvas {
                    area: canvas,
                    x11_child,
                    demo_cube,
                })
            }
            WidgetKind::Checkbox => {
                let label = spec.text.clone().unwrap_or_else(|| "Checkbox".to_owned());
                let check = gtk::CheckButton::with_label(&label);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                check.connect_toggled(move |value| {
                    events.borrow_mut().push_back(UiEvent::Toggled {
                        widget_id,
                        checked: value.is_active(),
                    });
                });
                NativeWidget::Checkbox(check)
            }
            WidgetKind::ComboBox => {
                // `GtkDropDown` is the GTK 4.10 replacement for the
                // deprecated `GtkComboBoxText`; the string list is the item
                // model and the selection index is the dropdown position.
                let options = combo_box_options(spec);
                let option_refs: Vec<&str> = options.iter().map(String::as_str).collect();
                let combo_box = gtk::DropDown::from_strings(&option_refs);
                if !options.is_empty() {
                    combo_box.set_selected(0);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                combo_box.connect_selected_notify(move |value| {
                    let selected = value
                        .selected_item()
                        .and_then(|item| item.downcast::<gtk::StringObject>().ok())
                        .map(|item| item.string().to_string());
                    let index = value.selected();
                    events.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected,
                        index: (index != gtk::INVALID_LIST_POSITION).then_some(index as usize),
                    });
                });
                NativeWidget::ComboBox(combo_box)
            }
            WidgetKind::ProgressBar => {
                let progress_bar = gtk::ProgressBar::new();
                progress_bar.set_fraction(parse_progress_fraction(spec));
                NativeWidget::ProgressBar(progress_bar)
            }
            WidgetKind::DataList => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                let items = data_list_items(spec);
                let drop_config = spec.row_drop_target.then(|| (Rc::clone(&events), spec.id));
                set_data_list_widget_items(&list, &items, drop_config);

                let widget_id = spec.id;
                let row_state = ListSelectionState::default();
                let row_suppress = Rc::clone(&row_state.suppress);
                let row_user_input = Rc::clone(&row_state.user_input);
                let row_auto_handled = Rc::clone(&row_state.auto_pick_handled);
                let selection_events = Rc::clone(&events);
                list.connect_row_selected(move |list, row| {
                    if row_suppress.get() {
                        return;
                    }
                    if !row_user_input.get() {
                        // No click or key press reached the list yet: this is
                        // GTK's own first-row pick, not a user choice.
                        if !row_auto_handled.get() {
                            row_auto_handled.set(true);
                            row_suppress.set(true);
                            list.unselect_all();
                            row_suppress.set(false);
                        }
                        return;
                    }
                    let selected = row
                        .as_ref()
                        .and_then(|value| value.child())
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                        .map(|label| label.text().to_string());
                    let index = row.as_ref().and_then(|value| {
                        let row_index = value.index();
                        (row_index >= 0).then_some(row_index as usize)
                    });
                    selection_events
                        .borrow_mut()
                        .push_back(UiEvent::SelectionChanged {
                            widget_id,
                            selected,
                            index,
                        });
                });

                let multi_state = row_state.clone();
                let multi_events = Rc::clone(&events);
                list.connect_selected_rows_changed(move |list| {
                    if multi_state.suppress.get() || !multi_state.user_input.get() {
                        return;
                    }
                    if list.selection_mode() == gtk::SelectionMode::Multiple {
                        let indices: Vec<usize> = list
                            .selected_rows()
                            .iter()
                            .map(|row| row.index() as usize)
                            .collect();
                        multi_events
                            .borrow_mut()
                            .push_back(UiEvent::MultiSelectionChanged { widget_id, indices });
                    }
                });

                let activated_events = Rc::clone(&events);
                list.connect_row_activated(move |_, row| {
                    let index = row.index();
                    activated_events.borrow_mut().push_back(UiEvent::Activated {
                        widget_id,
                        index: (index >= 0).then_some(index as usize),
                    });
                });
                let click_state = Rc::clone(&row_state.user_input);
                let click = gtk::GestureClick::new();
                click.connect_pressed(move |_, _, _, _| click_state.set(true));
                list.add_controller(click);
                let key_state = Rc::clone(&row_state.user_input);
                let keys = gtk::EventControllerKey::new();
                keys.connect_key_pressed(move |_, _, _, _| {
                    key_state.set(true);
                    gtk::glib::Propagation::Proceed
                });
                list.add_controller(keys);
                self.list_selection.insert(spec.id, row_state);

                NativeWidget::DataList(list)
            }
            WidgetKind::DataGrid => {
                let area = gtk::DrawingArea::new();
                area.set_focusable(true);
                let model_ref: Rc<RefCell<Option<Box<dyn crate::widgets::DataGridModel>>>> =
                    Rc::new(RefCell::new(None));
                let frozen_rows = Rc::new(Cell::new(0));
                let frozen_cols = Rc::new(Cell::new(0));
                let selection = Rc::new(RefCell::new(std::collections::HashSet::new()));

                if !spec.data_grid_rows.is_empty() {
                    let simple = crate::widgets::SimpleDataGridModel {
                        rows: spec.data_grid_rows.clone(),
                    };
                    *model_ref.borrow_mut() = Some(Box::new(simple));
                }

                if let Some(model) = model_ref.borrow().as_ref() {
                    let rows = model.row_count();
                    let cols = model.col_count();
                    area.set_content_width((cols * 120) as i32);
                    area.set_content_height((rows * 24) as i32);
                }

                let draw_model = Rc::clone(&model_ref);
                let draw_f_rows = Rc::clone(&frozen_rows);
                let draw_f_cols = Rc::clone(&frozen_cols);
                let draw_selection = Rc::clone(&selection);
                area.set_draw_func(move |_area, ctx, _width, _height| {
                    ctx.set_source_rgb(1.0, 1.0, 1.0);
                    let _ = ctx.paint();
                    let model_opt = draw_model.borrow();
                    let sel = draw_selection.borrow();
                    if let Some(model) = model_opt.as_ref() {
                        let total_rows = model.row_count();
                        let total_cols = model.col_count();
                        let row_height = 24.0;
                        let col_width = 120.0;
                        let f_rows = draw_f_rows.get();
                        let f_cols = draw_f_cols.get();

                        let (clip_x1, clip_y1, clip_x2, clip_y2) = ctx.clip_extents().unwrap_or((
                            0.0,
                            0.0,
                            total_cols as f64 * col_width,
                            total_rows as f64 * row_height,
                        ));

                        let r_start = f_rows
                            + ((clip_y1 / row_height).floor() as usize)
                                .saturating_sub(f_rows)
                                .min(total_rows);
                        let r_end = ((clip_y2 / row_height).ceil() as usize).min(total_rows);
                        let c_start = f_cols
                            + ((clip_x1 / col_width).floor() as usize)
                                .saturating_sub(f_cols)
                                .min(total_cols);
                        let c_end = ((clip_x2 / col_width).ceil() as usize).min(total_cols);

                        ctx.set_font_size(14.0);

                        let draw_cell =
                            |r: usize, c: usize, is_frozen_r: bool, is_frozen_c: bool| {
                                let y = if is_frozen_r {
                                    (r as f64) * row_height + clip_y1
                                } else {
                                    (r as f64) * row_height
                                };
                                let x = if is_frozen_c {
                                    (c as f64) * col_width + clip_x1
                                } else {
                                    (c as f64) * col_width
                                };

                                if !is_frozen_r
                                    && y < clip_y1 + (f_rows as f64 * row_height)
                                    && y >= (f_rows as f64 * row_height)
                                {
                                    return;
                                }
                                if !is_frozen_c
                                    && x < clip_x1 + (f_cols as f64 * col_width)
                                    && x >= (f_cols as f64 * col_width)
                                {
                                    return;
                                }
                                let text = model.value_at(r, c);
                                let attr = model.get_attr(r, c).unwrap_or_default();
                                let is_selected = sel.contains(&(r, c));

                                if is_selected {
                                    ctx.set_source_rgb(0.85, 0.92, 1.0); // Light blue
                                    ctx.rectangle(x, y, col_width, row_height);
                                    let _ = ctx.fill();
                                } else if is_frozen_r || is_frozen_c {
                                    ctx.set_source_rgb(0.93, 0.93, 0.93);
                                    ctx.rectangle(x, y, col_width, row_height);
                                    let _ = ctx.fill();
                                } else if let Some(color) = &attr.bg_color {
                                    ctx.set_source_rgb(
                                        color.r as f64 / 255.0,
                                        color.g as f64 / 255.0,
                                        color.b as f64 / 255.0,
                                    );
                                    ctx.rectangle(x, y, col_width, row_height);
                                    let _ = ctx.fill();
                                }

                                ctx.set_source_rgb(0.8, 0.8, 0.8);
                                ctx.rectangle(x, y, col_width, row_height);
                                let _ = ctx.stroke();

                                if let Some(color) = &attr.text_color {
                                    ctx.set_source_rgb(
                                        color.r as f64 / 255.0,
                                        color.g as f64 / 255.0,
                                        color.b as f64 / 255.0,
                                    );
                                } else {
                                    ctx.set_source_rgb(0.0, 0.0, 0.0);
                                }

                                let font_slant = if attr.font_italic {
                                    gtk::cairo::FontSlant::Italic
                                } else {
                                    gtk::cairo::FontSlant::Normal
                                };
                                let font_weight = if attr.font_bold {
                                    gtk::cairo::FontWeight::Bold
                                } else {
                                    gtk::cairo::FontWeight::Normal
                                };
                                ctx.select_font_face("Sans", font_slant, font_weight);

                                if let Some(size) = attr.font_size {
                                    ctx.set_font_size(size as f64);
                                } else {
                                    ctx.set_font_size(14.0);
                                }

                                let text_width =
                                    ctx.text_extents(&text).map(|e| e.width()).unwrap_or(0.0);
                                let text_x = match attr
                                    .alignment
                                    .unwrap_or(crate::widgets::TextAlignment::Left)
                                {
                                    crate::widgets::TextAlignment::Left => x + 4.0,
                                    crate::widgets::TextAlignment::Center => {
                                        x + (col_width - text_width) / 2.0
                                    }
                                    crate::widgets::TextAlignment::Right => {
                                        x + col_width - text_width - 4.0
                                    }
                                };

                                ctx.move_to(text_x, y + 18.0);
                                let _ = ctx.show_text(&text);
                            };

                        for r in r_start..r_end {
                            for c in c_start..c_end {
                                draw_cell(r, c, false, false);
                            }
                        }
                        for r in r_start..r_end {
                            for c in 0..f_cols {
                                if c < total_cols {
                                    draw_cell(r, c, false, true);
                                }
                            }
                        }
                        for r in 0..f_rows {
                            if r < total_rows {
                                for c in c_start..c_end {
                                    draw_cell(r, c, true, false);
                                }
                            }
                        }
                        for r in 0..f_rows {
                            for c in 0..f_cols {
                                if r < total_rows && c < total_cols {
                                    draw_cell(r, c, true, true);
                                }
                            }
                        }
                    }
                });

                let widget_id = spec.id;
                let selection_events = Rc::clone(&events);
                let click_model = Rc::clone(&model_ref);
                let click = gtk::GestureClick::new();
                click.connect_released(move |_gesture, _n_press, x, y| {
                    let r = (y / 24.0) as usize;
                    let c = (x / 120.0) as usize;
                    let model_opt = click_model.borrow();
                    if let Some(model) = model_opt.as_ref() {
                        if r < model.row_count() {
                            let text = if model.col_count() > 0 {
                                model.value_at(r, 0)
                            } else {
                                String::new()
                            };
                            selection_events
                                .borrow_mut()
                                .push_back(UiEvent::SelectionChanged {
                                    widget_id,
                                    selected: Some(text),
                                    index: Some(r),
                                });
                            selection_events
                                .borrow_mut()
                                .push_back(UiEvent::GridCellClicked {
                                    widget_id,
                                    row: r,
                                    col: c,
                                });
                        }
                    }
                });

                let activated_events = Rc::clone(&events);
                let double_click_model = Rc::clone(&model_ref);
                click.connect_pressed(move |gesture, n_press, x, y| {
                    if n_press != 2 {
                        return;
                    }
                    let r = (y / 24.0) as usize;
                    let c = (x / 120.0) as usize;

                    let is_editable = {
                        let model_opt = double_click_model.borrow();
                        if let Some(model) = model_opt.as_ref() {
                            if r < model.row_count() {
                                if let Some(crate::widgets::GridCellEditor::Text) =
                                    model.get_editor(r, c)
                                {
                                    true
                                } else {
                                    activated_events.borrow_mut().push_back(UiEvent::Activated {
                                        widget_id,
                                        index: Some(r),
                                    });
                                    false
                                }
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    };

                    if is_editable {
                        let popover = gtk::Popover::new();
                        let entry = gtk::Entry::new();
                        let text = double_click_model.borrow().as_ref().unwrap().value_at(r, c);
                        entry.set_text(&text);
                        popover.set_child(Some(&entry));
                        popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(
                            (c as i32) * 120,
                            (r as i32) * 24,
                            120,
                            24,
                        )));

                        if let Some(area) = gesture.widget() {
                            popover.set_parent(&area);
                            let popover_clone = popover.clone();
                            let model_ref_edit = Rc::clone(&double_click_model);
                            let finish_events = Rc::clone(&activated_events);
                            let area_clone = area.clone();

                            entry.connect_activate(move |e| {
                                let new_text = e.text().to_string();
                                if let Some(model) = model_ref_edit.borrow_mut().as_mut() {
                                    model.set_value_at(r, c, new_text.clone());
                                }
                                finish_events.borrow_mut().push_back(
                                    UiEvent::GridCellEditingFinished {
                                        widget_id,
                                        row: r,
                                        col: c,
                                        new_value: new_text,
                                    },
                                );
                                popover_clone.unparent();
                                area_clone.queue_draw();
                            });

                            popover.popup();
                        }
                    }
                });
                area.add_controller(click);

                NativeWidget::DataGrid(NativeDataGrid {
                    area,
                    model: model_ref,
                    frozen_rows,
                    frozen_cols,
                    selection,
                })
            }
            WidgetKind::Canvas => {
                let area = gtk::DrawingArea::new();
                area.set_content_width(320);
                area.set_content_height(200);
                area.set_focusable(true);
                let scene_cell = Rc::new(RefCell::new(spec.canvas_scene.clone()));
                let surface_cell = Rc::new(RefCell::new(spec.canvas_surface.clone()));
                let draw_scene_cell = Rc::clone(&scene_cell);
                let draw_surface_cell = Rc::clone(&surface_cell);
                area.set_draw_func(move |_area, ctx, _width, _height| {
                    draw_canvas_content(
                        ctx,
                        &draw_scene_cell.borrow(),
                        &draw_surface_cell.borrow(),
                    );
                });
                let widget_id = spec.id;
                let pointer_events = Rc::clone(&events);
                let pointer = gtk::GestureClick::new();
                pointer.connect_pressed(move |gesture, _n_press, x, y| {
                    gesture.widget().map(|widget| widget.grab_focus());
                    pointer_events.borrow_mut().push_back(UiEvent::PointerDown {
                        widget_id,
                        x: x as f32,
                        y: y as f32,
                        button: gesture.current_button() as u8,
                    });
                });
                let release_events = Rc::clone(&events);
                pointer.connect_released(move |gesture, _n_press, x, y| {
                    release_events.borrow_mut().push_back(UiEvent::PointerUp {
                        widget_id,
                        x: x as f32,
                        y: y as f32,
                        button: gesture.current_button() as u8,
                    });
                });
                area.add_controller(pointer);

                let motion_events = Rc::clone(&events);
                let motion = gtk::EventControllerMotion::new();
                motion.connect_motion(move |_controller, x, y| {
                    motion_events.borrow_mut().push_back(UiEvent::PointerMove {
                        widget_id,
                        x: x as f32,
                        y: y as f32,
                    });
                });
                area.add_controller(motion);

                self.canvas_scenes.insert(spec.id, scene_cell);
                self.canvas_surfaces.insert(spec.id, surface_cell);
                NativeWidget::Canvas(area)
            }
            WidgetKind::ColorDialog => {
                // NPC-004 owns the `gtk::ColorDialog` mapping; this arm keeps
                // the Linux build exhaustive while the lane refuses the kind
                // with the same typed error the other backends report.
                return Err(GuiError::UnsupportedWidget("color_dialog"));
            }
            WidgetKind::FontDialog => {
                // NPC-006 owns the `gtk::FontDialog` mapping; refuse with the
                // same typed error until it lands.
                return Err(GuiError::UnsupportedWidget("font_dialog"));
            }
            WidgetKind::Toolbar => {
                // GTK4 has no `GtkToolbar`; the lane composes a `gtk::Box` of
                // native buttons driven by the shared model (NPC-008b/B-435),
                // matching the Win32 mapping. Declarative rows are applied
                // after registration.
                let root = gtk::Box::new(gtk_toolbar_orientation(spec.toolbar_orientation), 4);
                NativeWidget::Toolbar(NativeToolbar {
                    root,
                    orientation: spec.toolbar_orientation,
                    items: Rc::new(RefCell::new(Vec::new())),
                    toggles: Rc::new(RefCell::new(Vec::new())),
                    syncing: Rc::new(Cell::new(false)),
                })
            }
        };

        if let Some(color) = spec.background_color {
            apply_widget_background_color(
                native.widget(),
                spec.id,
                color,
                &mut self.css_providers,
            )?;
        }

        if let Some((x, y)) = spec.position {
            apply_widget_position(&native, x, y);
        }

        // Native focus transitions feed `UiEvent::FocusChanged` (B-224):
        // `GtkEventControllerFocus` reports enter/leave whenever GTK moves
        // focus, including `grab_focus` from `Backend::set_focus`. The same
        // state guards the CAP-002c keyboard bridge below so key events
        // bubbled from a focused child are not reported as the parent's
        // input.
        let has_focus = Rc::new(Cell::new(false));
        {
            use gtk::prelude::*;
            let focus_events = Rc::clone(&events);
            let widget_id = spec.id;
            let entered = Rc::clone(&has_focus);
            let focus = gtk::EventControllerFocus::new();
            focus.connect_enter(move |_| {
                entered.set(true);
                focus_events.borrow_mut().push_back(UiEvent::FocusChanged {
                    widget_id,
                    focused: true,
                });
            });
            let leave_events = Rc::clone(&events);
            let widget_id = spec.id;
            let left = Rc::clone(&has_focus);
            focus.connect_leave(move |_| {
                left.set(false);
                leave_events.borrow_mut().push_back(UiEvent::FocusChanged {
                    widget_id,
                    focused: false,
                });
            });
            native.widget().add_controller(focus);
        }

        // CAP-002c keyboard bridge: focusable widgets report raw key
        // transitions; a stroke claimed by a registered menu accelerator is
        // left to GTK's accelerator pass (which reports `MenuItemSelected`),
        // the same precedence the Win32 lane resolves explicitly. Committed
        // text and the IME composition lifecycle are observed from an input
        // context: the canvas owns a dedicated one, while standard text
        // controls use GTK's own context (B-228), so direct typing and IME
        // commits both report `Char` and `TextChanged` stays the value-level
        // signal.
        if crate::focus::is_focusable(spec) {
            use gtk::prelude::*;
            let keys = gtk::EventControllerKey::new();
            // Report before the control's own handlers run (B-526): a text
            // control's input context consumes the press while committing
            // the text, so a bubble-phase controller would never see the
            // `KeyDown` of a typed stroke (the Win32 lane reports at the
            // subclass proc for the same reason).
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            if spec.kind == WidgetKind::Canvas {
                let im_context = gtk::IMMulticontext::new();
                im_context.set_client_widget(Some(native.widget()));
                bridge_im_context_events(
                    im_context.upcast_ref::<gtk::IMContext>(),
                    spec.id,
                    &events,
                );
                keys.set_im_context(Some(im_context.upcast_ref::<gtk::IMContext>()));
            } else if matches!(spec.kind, WidgetKind::TextInput | WidgetKind::TextArea) {
                if let Some(im_context) = find_text_control_im_context(native.widget()) {
                    bridge_im_context_events(&im_context, spec.id, &events);
                }
            }
            let key_events = Rc::clone(&events);
            let has_focus_for_keys = Rc::clone(&has_focus);
            let key_app = self.app.clone();
            let widget_id = spec.id;
            keys.connect_key_pressed(move |_controller, key, _keycode, state| {
                if has_focus_for_keys.get() && !stroke_claims_accelerator(&key_app, key, state) {
                    key_events.borrow_mut().push_back(UiEvent::KeyDown {
                        widget_id,
                        key: key.name().map(|name| name.to_string()).unwrap_or_default(),
                        ctrl: state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
                        shift: state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
                        alt: state.contains(gtk::gdk::ModifierType::ALT_MASK),
                    });
                }
                gtk::glib::Propagation::Proceed
            });
            let key_up_events = Rc::clone(&events);
            let has_focus_for_releases = Rc::clone(&has_focus);
            let widget_id = spec.id;
            keys.connect_key_released(move |_controller, key, _keycode, state| {
                if has_focus_for_releases.get() {
                    key_up_events.borrow_mut().push_back(UiEvent::KeyUp {
                        widget_id,
                        key: key.name().map(|name| name.to_string()).unwrap_or_default(),
                        ctrl: state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
                        shift: state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
                        alt: state.contains(gtk::gdk::ModifierType::ALT_MASK),
                    });
                }
            });
            native.widget().add_controller(keys);
        }

        apply_accessibility(native.widget(), spec);
        self.widgets.insert(spec.id, native);
        if spec.kind == WidgetKind::Toolbar {
            // Compose the native buttons from the declarative rows (B-435).
            self.apply_toolbar_items(spec.id, &spec.toolbar_items, spec.toolbar_orientation)?;
        }
        if spec.kind == WidgetKind::Tabs {
            // Labels supplied in the creation spec apply as pages attach;
            // `set_tab_items` updates the same list (B-349).
            self.tab_items.insert(spec.id, spec.tab_items.clone());
        }
        if spec.kind == WidgetKind::AlertDialog {
            self.alert_levels
                .borrow_mut()
                .insert(spec.id, spec.alert_level.unwrap_or(AlertLevel::Info));
        }
        if spec.row_drop_target {
            self.row_drop_targets.insert(spec.id);
        }
        if spec.row_drag_source {
            let _ = self.set_row_drag(spec.id, true, false);
        }
        if spec.file_drop_target {
            let _ = self.set_file_drop_target(spec.id, true);
        }
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        // `items` is the live GMenuModel the window bar renders (B-492), so
        // submenus appended later show up without a rebuild; the bar widget
        // itself is built in `attach_menu_to_window`.
        let items = gtk::gio::Menu::new();
        self.menu_entries.insert(menu_id, Vec::new());
        self.menus.insert(menu_id, NativeMenu { items });
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        _slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        let Some(parent) = self.menus.get(&parent_id) else {
            return Err(GuiError::Backend(format!(
                "Parent menu not found: {}",
                parent_id.0
            )));
        };
        // The submenu's own model receives its children; no bar widget is
        // built for it (only a window-attached top-level menu gets one).
        let items = gtk::gio::Menu::new();
        parent.items.append_submenu(Some(text), &items);
        self.menu_entries
            .entry(parent_id)
            .or_default()
            .push(MenuEntry::Submenu {
                submenu_id,
                text: text.to_owned(),
            });
        self.submenu_parents.insert(submenu_id, parent_id);
        self.menus.insert(submenu_id, NativeMenu { items });
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(model) = self.menus.get(&menu_id).map(|menu| menu.items.clone()) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        let detailed = format!("app.{}", menu_action_id(menu_id, item_id));
        model.append(Some(text), Some(&detailed));
        self.add_menu_action(menu_id, item_id, shortcut)?;
        self.menu_entries
            .entry(menu_id)
            .or_default()
            .push(MenuEntry::Item {
                item_id,
                text: text.to_owned(),
            });
        self.menu_item_menus.insert(item_id, menu_id);
        Ok(())
    }

    fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        // GTK4 menus are action-based, so item sensitivity lives on the
        // item's `SimpleAction` (named `menu_<menu>_<item>`); there is no
        // widget flag to toggle. The action map is queried per menu.
        let menu_ids: Vec<MenuId> = self.menus.keys().copied().collect();
        for menu_id in menu_ids {
            let name = format!("menu_{}_{}", menu_id.0, item_id.0);
            if let Some(action) = self.app.lookup_action(&name) {
                if let Ok(action) = action.downcast::<gtk::gio::SimpleAction>() {
                    action.set_enabled(enabled);
                    return Ok(());
                }
            }
        }
        Err(GuiError::Backend(format!(
            "Menu item not found: {}",
            item_id.0
        )))
    }

    fn set_menu_item_checked(
        &mut self,
        item_id: MenuItemId,
        checked: bool,
        _radio: bool,
    ) -> GuiResult<()> {
        // GTK4 menu rows are action-backed and have no separate radio glyph:
        // the shared model owns exclusivity and the lane renders check marks
        // (CAP-027, B-278). The item's action is converted to a stateful one
        // on first use so plain rows keep their unmarked appearance.
        let Some(menu_id) = self.menu_item_menus.get(&item_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let existing = self.menu_checkable_actions.borrow().get(&item_id).cloned();
        let action = match existing {
            Some(action) => action,
            None => self.convert_menu_action_to_checkable(menu_id, item_id, checked),
        };
        action.set_state(&checked.to_variant());
        Ok(())
    }

    fn declare_menu_radio_group(&mut self, item_ids: &[MenuItemId]) -> GuiResult<()> {
        // No native radio indicator for `gio::Menu` rows; membership is
        // recorded so a user toggle unchecks peers through their actions.
        let members = item_ids.to_vec();
        for item_id in item_ids {
            self.menu_radio_membership
                .borrow_mut()
                .insert(*item_id, members.clone());
        }
        Ok(())
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        let Some(menu_id) = self.menu_item_menus.get(&item_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let Some(entries) = self.menu_entries.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        let label = entries.iter_mut().find_map(|entry| match entry {
            MenuEntry::Item {
                item_id: id,
                text: label,
            } if *id == item_id => Some(label),
            _ => None,
        });
        let Some(label) = label else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        *label = text.to_owned();
        self.rebuild_menu_model(menu_id);
        Ok(())
    }

    fn insert_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        index: usize,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        let entries = self.menu_entries.entry(menu_id).or_default();
        let position = index.min(entries.len());
        entries.insert(
            position,
            MenuEntry::Item {
                item_id,
                text: text.to_owned(),
            },
        );
        self.add_menu_action(menu_id, item_id, shortcut)?;
        self.menu_item_menus.insert(item_id, menu_id);
        self.rebuild_menu_model(menu_id);
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let Some(menu_id) = self.menu_item_menus.remove(&item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        if let Some(entries) = self.menu_entries.get_mut(&menu_id) {
            entries.retain(
                |entry| !matches!(entry, MenuEntry::Item { item_id: id, .. } if *id == item_id),
            );
        }
        self.drop_menu_action(menu_id, item_id);
        self.rebuild_menu_model(menu_id);
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        if !self.menus.contains_key(&submenu_id) {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        }

        // The subtree is this submenu plus every nested submenu (MENU-002b).
        let mut subtree = vec![submenu_id];
        let mut index = 0;
        while index < subtree.len() {
            let current = subtree[index];
            index += 1;
            for (child, parent) in &self.submenu_parents {
                if *parent == current && !subtree.contains(child) {
                    subtree.push(*child);
                }
            }
        }

        let parent_id = self.submenu_parents.remove(&submenu_id);
        if let Some(parent_id) = parent_id {
            if let Some(entries) = self.menu_entries.get_mut(&parent_id) {
                entries.retain(|entry| {
                    !matches!(entry, MenuEntry::Submenu { submenu_id: id, .. } if *id == submenu_id)
                });
            }
        }

        for menu_id in &subtree {
            let item_ids: Vec<MenuItemId> = self
                .menu_entries
                .get(menu_id)
                .map(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| match entry {
                            MenuEntry::Item { item_id, .. } => Some(*item_id),
                            MenuEntry::Submenu { .. } => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            for item_id in item_ids {
                self.menu_item_menus.remove(&item_id);
                self.drop_menu_action(*menu_id, item_id);
            }
            self.menu_entries.remove(menu_id);
            self.menus.remove(menu_id);
            self.submenu_parents.remove(menu_id);
        }
        self.context_menus
            .retain(|_, menu_id| !subtree.contains(menu_id));

        if let Some(parent_id) = parent_id {
            self.rebuild_menu_model(parent_id);
        }
        Ok(())
    }

    fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        // Repeat the kind guard on the backend side (the Ui::set_close_guard
        // contract), so a direct Backend caller gets the same typed error.
        match self.widgets.get(&widget_id) {
            Some(NativeWidget::Window(_)) => {}
            Some(_) => return Err(GuiError::UnsupportedWidget("set_close_guard")),
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        }
        if guarded {
            self.close_guards.borrow_mut().insert(widget_id);
        } else {
            self.close_guards.borrow_mut().remove(&widget_id);
        }
        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(NativeWidget::Window(window)) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        let Some(menu) = self.menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // The menu bar lives at the top of the window's multi-child host
        // (B-449); prepending keeps the bar above every existing child and
        // leaves the host as the window's single child.
        let window = window.clone();
        let items = menu.items.clone();
        // A bar tracks the live model, so rows appended later appear (B-492).
        let menu_bar = gtk::PopoverMenuBar::from_model(Some(&items));
        let host = self.ensure_window_host(window_id, &window);
        host.prepend(&menu_bar);
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let Some(menu) = self.menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // Reuse the same gio::Menu model the menu bar was built from; items
        // already carry `app.<action>` entries, so selecting one emits the
        // same `UiEvent::MenuItemSelected` as the menu bar.
        let model = menu.items.clone();
        let native = widget.widget().clone();
        let native_ref = native.clone();

        let gesture = gtk::GestureClick::new();
        gesture.set_button(gtk::gdk::BUTTON_SECONDARY);
        gesture.connect_pressed(move |_gesture, n_press, x, y| {
            if n_press != 1 {
                return;
            }
            let popover = gtk::PopoverMenu::from_model(Some(&model));
            popover.set_parent(&native_ref);
            popover.set_has_arrow(false);
            popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            popover.popup();
        });
        native.add_controller(gesture.clone());

        self.context_menus.insert(widget_id, menu_id);
        self.context_gestures.insert(widget_id, gesture);
        Ok(())
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        let parent = self.widgets.values().find_map(|widget| match widget {
            NativeWidget::Window(window) => Some(window.clone()),
            _ => None,
        });

        // `GtkAlertDialog` replaces the deprecated `GtkMessageDialog`
        // (GTK 4.10); button index 0 is the affirmative choice.
        let dialog = gtk::AlertDialog::builder()
            .modal(true)
            .message(title)
            .detail(message)
            .buttons(["Yes", "No"])
            .build();

        let events = Rc::clone(&self.events);
        dialog.choose(
            parent.as_ref(),
            None::<&gtk::gio::Cancellable>,
            move |response| {
                events.borrow_mut().push_back(UiEvent::DialogResponse {
                    token,
                    confirmed: matches!(response, Ok(0)),
                });
            },
        );
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::Window(value) => value.set_title(Some(text)),
            NativeWidget::Label(value) => value.set_label(text),
            NativeWidget::Button(value) => value.set_label(text),
            NativeWidget::RadioButton(value) => value.set_label(Some(text)),
            NativeWidget::DatePicker(value) => value.set_text(text),
            NativeWidget::LinkLabel(value) => value.set_label(text),
            NativeWidget::FileChooserDialog(value) => value.set_label(text),
            NativeWidget::AlertDialog(value) => value.set_label(text),
            NativeWidget::TextInput(value) => value.set_text(text),
            NativeWidget::TextArea(value) => value.buffer().set_text(text),
            NativeWidget::Checkbox(value) => value.set_label(Some(text)),
            NativeWidget::GroupBox(value) => {
                let Some(frame) = &value.label_frame else {
                    return Err(GuiError::UnsupportedWidget("set_text"));
                };
                frame.set_label(Some(text));
            }
            NativeWidget::ComboBox(_)
            | NativeWidget::ProgressBar(_)
            | NativeWidget::Container(_)
            | NativeWidget::SplitPane(_)
            | NativeWidget::Slider(_)
            | NativeWidget::SpinBox(_)
            | NativeWidget::Separator(_)
            | NativeWidget::Tabs(_)
            | NativeWidget::Image(_)
            | NativeWidget::ListView(_)
            | NativeWidget::TreeView(_)
            | NativeWidget::VulkanCanvas(_)
            | NativeWidget::DataList(_)
            | NativeWidget::DataGrid(_)
            | NativeWidget::Canvas(_)
            | NativeWidget::Toolbar(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
        }

        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if is_drawing_area(widget.widget()) {
            return Err(GuiError::UnsupportedCapability(
                "accessible name on GTK drawing areas (Canvas/VulkanCanvas)".to_owned(),
            ));
        }

        widget
            .widget()
            .update_property(&[gtk::accessible::Property::Label(name)]);
        apply_label_to_child_label(widget.widget(), name);
        Ok(())
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if is_drawing_area(widget.widget()) {
            return Err(GuiError::UnsupportedCapability(
                "accessible description on GTK drawing areas (Canvas/VulkanCanvas)".to_owned(),
            ));
        }

        widget
            .widget()
            .update_property(&[gtk::accessible::Property::Description(description)]);
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Checked)?;

        match widget {
            NativeWidget::Checkbox(value) => {
                value.set_active(checked);
                Ok(())
            }
            NativeWidget::RadioButton(value) => {
                value.set_active(checked);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_checked")),
        }
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Value)?;

        match widget {
            NativeWidget::Slider(slider) => {
                slider.set_value(value as f64);
                Ok(())
            }
            NativeWidget::SpinBox(spin) => {
                spin.set_value(value as f64);
                Ok(())
            }
            NativeWidget::ProgressBar(progress) => {
                progress.set_fraction((value as f64 / 100.0).clamp(0.0, 1.0));
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_value")),
        }
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Range)?;

        match widget {
            NativeWidget::Slider(slider) => {
                slider.set_range(min as f64, max as f64);
                Ok(())
            }
            NativeWidget::SpinBox(spin) => {
                spin.set_range(min as f64, max as f64);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_range")),
        }
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Step)?;

        match widget {
            NativeWidget::Slider(slider) => {
                slider.set_increments(step as f64, step as f64);
                Ok(())
            }
            NativeWidget::SpinBox(spin) => {
                spin.set_increments(step as f64, step as f64);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_step")),
        }
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::SelectedIndex)?;

        let list_selection = self.list_selection.get(&widget_id).cloned();
        match widget {
            NativeWidget::Tabs(notebook) => {
                notebook.set_current_page(Some(index as u32));
                Ok(())
            }
            NativeWidget::ComboBox(combo_box) => {
                let count = combo_box.model().map(|model| model.n_items()).unwrap_or(0);
                if (index as u32) < count {
                    combo_box.set_selected(index as u32);
                }
                Ok(())
            }
            NativeWidget::DataList(list)
            | NativeWidget::ListView(list)
            | NativeWidget::TreeView(list) => {
                if let Some(state) = &list_selection {
                    state.suppress.set(true);
                    state.auto_pick_handled.set(true);
                }
                if let Some(row) = list.row_at_index(index as i32) {
                    list.select_row(Some(&row));
                }
                if let Some(state) = &list_selection {
                    state.suppress.set(false);
                }
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_selected_index")),
        }
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::TabItems)?;

        let Some(notebook) = (match widget {
            NativeWidget::Tabs(notebook) => Some(notebook.clone()),
            _ => None,
        }) else {
            return Err(GuiError::UnsupportedWidget("set_tab_items"));
        };

        self.tab_items.insert(widget_id, items.to_vec());
        for index in 0..notebook.n_pages() {
            if let Some(label) = items.get(index as usize) {
                if let Some(page) = notebook.nth_page(Some(index)) {
                    notebook.set_tab_label_text(&page, label);
                }
            }
        }
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::SelectedIndices)?;

        let list_selection = self.list_selection.get(&widget_id).cloned();
        match widget {
            NativeWidget::DataList(list)
            | NativeWidget::ListView(list)
            | NativeWidget::TreeView(list) => {
                if let Some(state) = &list_selection {
                    state.suppress.set(true);
                    state.auto_pick_handled.set(true);
                }
                if !indices.is_empty() {
                    list.set_selection_mode(gtk::SelectionMode::Multiple);
                }
                list.unselect_all();
                for index in indices {
                    if let Some(row) = list.row_at_index(*index as i32) {
                        list.select_row(Some(&row));
                    }
                }
                if let Some(state) = &list_selection {
                    state.suppress.set(false);
                }
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_selected_indices")),
        }
    }

    /// Clears the native selection silently (DX-009, B-528): `unselect_all`
    /// reports through `row-selected`, so the shared suppression holds the
    /// same way a programmatic `set_selected_index` does.
    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::SelectedIndex)?;

        let list = match widget {
            NativeWidget::DataList(list)
            | NativeWidget::ListView(list)
            | NativeWidget::TreeView(list) => list.clone(),
            _ => return Err(GuiError::UnsupportedWidget("clear_selection")),
        };

        let list_selection = self.list_selection.get(&widget_id).cloned();
        if let Some(state) = &list_selection {
            state.suppress.set(true);
            state.auto_pick_handled.set(true);
        }
        list.unselect_all();
        if let Some(state) = &list_selection {
            state.suppress.set(false);
        }
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::RowDrag)?;

        let Some(list) = (match widget {
            NativeWidget::ListView(list)
            | NativeWidget::DataList(list)
            | NativeWidget::TreeView(list) => Some(list.clone()),
            _ => None,
        }) else {
            return Err(GuiError::UnsupportedWidget("set_row_drag"));
        };

        if source {
            let events = Rc::clone(&self.events);
            let drag_source = gtk::DragSource::new();
            drag_source.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);
            drag_source.connect_prepare(move |source, _x, _y| {
                let indices = selected_indices_of(source.widget().as_ref());
                if indices.is_empty() {
                    return None;
                }
                let text = serialize_row_indices(&indices);
                Some(gtk::gdk::ContentProvider::for_value(
                    &gtk::glib::Value::from(text),
                ))
            });
            let begin_events = Rc::clone(&events);
            drag_source.connect_drag_begin(move |source, _drag| {
                let indices = selected_indices_of(source.widget().as_ref());
                if !indices.is_empty() {
                    begin_events
                        .borrow_mut()
                        .push_back(UiEvent::DragStarted { widget_id, indices });
                }
            });
            list.add_controller(drag_source.clone());
            self.row_drag_sources.insert(widget_id, drag_source);
        } else {
            self.row_drag_sources.remove(&widget_id);
        }

        if target {
            self.row_drop_targets.insert(widget_id);
        } else {
            self.row_drop_targets.remove(&widget_id);
        }
        Ok(())
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if enabled {
            let events = Rc::clone(&self.events);
            let drop_target =
                gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::COPY);
            drop_target.connect_drop(move |_target, value, _x, _y| {
                if let Ok(text) = value.get::<String>() {
                    let paths: Vec<String> = text
                        .lines()
                        .map(|line| line.trim())
                        .filter(|line| !line.is_empty())
                        .map(|line| {
                            if let Some(stripped) = line.strip_prefix("file://") {
                                stripped.to_string()
                            } else {
                                line.to_string()
                            }
                        })
                        .collect();
                    if !paths.is_empty() {
                        events
                            .borrow_mut()
                            .push_back(UiEvent::FilesDropped { widget_id, paths });
                        return true;
                    }
                }
                false
            });
            widget.widget().add_controller(drop_target);
        }
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Window(value) = widget {
            value.set_default_size(width, height);
            return Ok(());
        }

        widget.widget().set_size_request(width, height);
        Ok(())
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        let orientation = match self.widgets.get(&widget_id) {
            Some(NativeWidget::Toolbar(toolbar)) => toolbar.orientation,
            Some(_) => return Err(GuiError::UnsupportedWidget("set_toolbar_items")),
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };
        self.apply_toolbar_items(widget_id, items, orientation)
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        if !matches!(self.widgets.get(&widget_id), Some(NativeWidget::Toolbar(_))) {
            return Err(match self.widgets.get(&widget_id) {
                None => GuiError::WidgetNotFound(widget_id.0),
                Some(_) => GuiError::UnsupportedWidget("toolbar"),
            });
        }
        let Some(NativeWidget::Toolbar(toolbar)) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::UnsupportedWidget("toolbar"));
        };
        // A GTK box restyles in place, so a vertical switch is a real
        // capability on this lane (Win32 reports `toolbar_vertical` instead).
        toolbar.orientation = orientation;
        toolbar
            .root
            .set_orientation(gtk_toolbar_orientation(orientation));
        let mut child = toolbar.root.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if let Some(separator) = widget.downcast_ref::<gtk::Separator>() {
                separator.set_orientation(gtk_toolbar_separator(orientation));
            }
        }
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DataListItems)?;

        let drop_config = self
            .row_drop_targets
            .contains(&widget_id)
            .then(|| (Rc::clone(&self.events), widget_id));

        let list_selection = self.list_selection.get(&widget_id).cloned();
        match widget {
            NativeWidget::DataList(list) | NativeWidget::ListView(list) => {
                if let Some(state) = &list_selection {
                    state.suppress.set(true);
                    state.auto_pick_handled.set(false);
                }
                set_data_list_widget_items(list, items, drop_config);
                // Replacing the rows drops any selection, like Win32's
                // `LB_RESETCONTENT`; the clear stays silent (B-473). The keyed
                // row order recorded by B-528 is gone with the old rows.
                list.unselect_all();
                self.keyed_row_order.remove(&widget_id);
                if let Some(state) = &list_selection {
                    state.suppress.set(false);
                }
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_data_list_items")),
        }
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DataGridRows)?;

        let NativeWidget::DataGrid(grid) = widget else {
            return Err(GuiError::UnsupportedWidget("set_data_grid_rows"));
        };

        // The grid renders from a `DataGridModel`; plain row vectors are
        // adapted through the shared in-memory model.
        let row_count = rows.len();
        let col_count = rows.first().map(Vec::len).unwrap_or(0);
        grid.area.set_content_width((col_count * 120) as i32);
        grid.area.set_content_height((row_count * 24) as i32);
        *grid.model.borrow_mut() = Some(Box::new(crate::widgets::SimpleDataGridModel {
            rows: rows.to_vec(),
        }));
        grid.area.queue_draw();
        // A whole-set write breaks the keyed row order recorded by B-528.
        self.keyed_row_order.remove(&widget_id);
        Ok(())
    }

    /// Applies a keyed row set in place (DX-009, B-528).
    ///
    /// `DataList`/`ListView` reuse their `ListBoxRow`s: surviving keys keep
    /// their row widget (cells are rewritten), inserted keys get new rows and
    /// removed keys lose theirs, and every row is placed in caller order. The
    /// native selection is restored for surviving keys - selection is keyed by
    /// the shared layer, not by index, so a lane that reset it natively would
    /// desync from the model. `DataGrid` renders from its model, so patching is
    /// a model rewrite plus a redraw. A widget last filled through a whole-set
    /// setter has no recorded key order: the first keyed apply rebuilds and
    /// records it (restoring the selection by index), and later applies patch.
    fn update_rows_keyed(
        &mut self,
        widget_id: WidgetId,
        kind: WidgetKind,
        rows: &[RowSet],
        _delta: &RowDelta,
    ) -> GuiResult<()> {
        if !matches!(
            kind,
            WidgetKind::DataList | WidgetKind::ListView | WidgetKind::DataGrid
        ) {
            return Err(GuiError::UnsupportedWidget("update_rows_keyed"));
        }

        let drop_config = self
            .row_drop_targets
            .contains(&widget_id)
            .then(|| (Rc::clone(&self.events), widget_id));

        let list = match self.widgets.get(&widget_id) {
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
            Some(widget) => match widget {
                NativeWidget::DataList(list) | NativeWidget::ListView(list) => {
                    widget.ensure_property(WidgetProperty::DataListItems)?;
                    list.clone()
                }
                NativeWidget::DataGrid(_) => {
                    let grid_rows: Vec<Vec<String>> =
                        rows.iter().map(|row| row.cells.clone()).collect();
                    self.set_data_grid_rows(widget_id, &grid_rows)?;
                    self.keyed_row_order
                        .insert(widget_id, rows.iter().map(|row| row.key).collect());
                    return Ok(());
                }
                _ => return Err(GuiError::UnsupportedWidget("update_rows_keyed")),
            },
        };

        let can_patch = self
            .keyed_row_order
            .get(&widget_id)
            .is_some_and(|keys| keys.len() == list_box_row_count(&list));
        let list_selection = self.list_selection.get(&widget_id).cloned();
        if let Some(state) = &list_selection {
            state.suppress.set(true);
            state.auto_pick_handled.set(true);
        }

        if can_patch {
            let old_keys = self
                .keyed_row_order
                .get(&widget_id)
                .cloned()
                .expect("checked above");
            let selected_keys: Vec<RowKey> = list
                .selected_rows()
                .iter()
                .filter_map(|row| old_keys.get(row.index() as usize).copied())
                .collect();

            let mut rows_by_key: HashMap<u64, gtk::ListBoxRow> = HashMap::new();
            for (index, key) in old_keys.iter().enumerate() {
                if let Some(row) = list.row_at_index(index as i32) {
                    rows_by_key.insert(key.0, row);
                }
            }

            // Keep every surviving row where it is and rewrite its cells in
            // place; drop only the removed rows, then splice the placed
            // sequence into caller order. The content never collapses to
            // nothing, so the scroller's value is not transiently clamped.
            let mut placed: Vec<gtk::ListBoxRow> = Vec::with_capacity(rows.len());
            for row_set in rows {
                match rows_by_key.remove(&row_set.key.0) {
                    Some(row) => {
                        if let Some(label) = list_row_label(&row) {
                            let text = row_set.text();
                            if label.text() != text {
                                label.set_text(&text);
                            }
                        }
                        placed.push(row);
                    }
                    None => placed.push(new_list_row(&row_set.text(), drop_config.as_ref())),
                }
            }
            for row in rows_by_key.values() {
                list.remove(row);
            }
            // Walk the target positions left to right and move the desired
            // row there when it is not already; detach + `insert` is the
            // GTK 4.10 reorder primitive, so only misplaced or inserted rows
            // move (B-528). Positions before `index` stay untouched.
            for (index, row) in placed.iter().enumerate() {
                let already_there = list
                    .row_at_index(index as i32)
                    .map(|current| {
                        let current: *mut gtk::ffi::GtkListBoxRow = current.to_glib_none().0;
                        let desired: *mut gtk::ffi::GtkListBoxRow = row.to_glib_none().0;
                        current == desired
                    })
                    .unwrap_or(false);
                if !already_there {
                    if row.parent().is_some() {
                        list.remove(row);
                    }
                    list.insert(row, index as i32);
                }
            }
            for key in &selected_keys {
                if let Some(index) = rows.iter().position(|row| row.key == *key) {
                    if let Some(row) = placed.get(index) {
                        list.select_row(Some(row));
                    }
                }
            }
        } else {
            // No recorded key order (first keyed apply, or a whole-set write
            // happened since): rebuild and restore the old indices, clamped.
            let selected: Vec<usize> = list
                .selected_rows()
                .iter()
                .map(|row| row.index() as usize)
                .collect();
            let items: Vec<String> = rows.iter().map(RowSet::text).collect();
            set_data_list_widget_items(&list, &items, drop_config);
            for index in selected {
                if let Some(row) = list.row_at_index(index as i32) {
                    list.select_row(Some(&row));
                }
            }
        }

        self.keyed_row_order
            .insert(widget_id, rows.iter().map(|row| row.key).collect());
        if let Some(state) = &list_selection {
            state.suppress.set(false);
        }
        Ok(())
    }

    /// Reports the topmost visible row (DX-009 scroll anchor, B-528).
    ///
    /// The anchor is the first row whose bottom edge lies below the enclosing
    /// scroller's viewport top; an unmapped widget or an unscrollable/empty
    /// list answers `Ok(None)` ("no anchor to preserve") instead of guessing.
    /// `DataGrid` draws fixed 24 px rows, so its anchor is the viewport top
    /// divided by that height.
    fn visible_anchor(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::DataList(list)
            | NativeWidget::ListView(list)
            | NativeWidget::TreeView(list) => {
                if list_box_row_count(list) == 0 || !list.is_mapped() {
                    return Ok(None);
                }
                let Some(scroller) = enclosing_scroller(list.upcast_ref()) else {
                    return Ok(None);
                };
                let top = scroller.vadjustment().value();
                if top <= 0.0 {
                    return Ok(Some(0));
                }
                for index in 0..list_box_row_count(list) {
                    if let Some(row) = list.row_at_index(index as i32) {
                        let allocation = row.allocation();
                        if f64::from(allocation.y() + allocation.height()) > top {
                            return Ok(Some(index));
                        }
                    }
                }
                Ok(Some(list_box_row_count(list) - 1))
            }
            NativeWidget::DataGrid(grid) => {
                if !grid.area.is_mapped() {
                    return Ok(None);
                }
                let Some(scroller) = enclosing_scroller(grid.area.upcast_ref()) else {
                    return Ok(None);
                };
                let top = scroller.vadjustment().value();
                if top <= 0.0 {
                    return Ok(Some(0));
                }
                Ok(Some((top / 24.0).floor() as usize))
            }
            _ => Err(GuiError::UnsupportedWidget("visible_anchor")),
        }
    }

    /// Scrolls the enclosing scroller so `index`'s row is at the viewport top
    /// (DX-009 re-anchor, B-528). An unmapped widget, an unscrollable list, or
    /// an out-of-range index is a documented no-op.
    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::DataList(list)
            | NativeWidget::ListView(list)
            | NativeWidget::TreeView(list) => {
                if !list.is_mapped() {
                    return Ok(());
                }
                let Some(scroller) = enclosing_scroller(list.upcast_ref()) else {
                    return Ok(());
                };
                let Some(row) = list.row_at_index(index as i32) else {
                    return Ok(());
                };
                let adjustment = scroller.vadjustment();
                adjustment.set_value(f64::from(row.allocation().y()));
                // Rows that were just re-placed are allocated a frame later,
                // so the immediate set can use a stale position; pin the
                // value again on the next idle and once more after a frame -
                // the last correction that observes a fresh allocation wins
                // (B-528).
                let row_handle = row.clone();
                let adjustment_idle = adjustment.clone();
                gtk::glib::idle_add_local_once(move || {
                    let target = f64::from(row_handle.allocation().y());
                    if (adjustment_idle.value() - target).abs() > 0.5 {
                        adjustment_idle.set_value(target);
                    }
                });
                let row_handle = row.clone();
                gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(16),
                    move || {
                        let target = f64::from(row_handle.allocation().y());
                        if (adjustment.value() - target).abs() > 0.5 {
                            adjustment.set_value(target);
                        }
                    },
                );
                Ok(())
            }
            NativeWidget::DataGrid(grid) => {
                if !grid.area.is_mapped() {
                    return Ok(());
                }
                let Some(scroller) = enclosing_scroller(grid.area.upcast_ref()) else {
                    return Ok(());
                };
                scroller.vadjustment().set_value(index as f64 * 24.0);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("scroll_to_row")),
        }
    }

    fn keyed_row_capabilities(&self, widget_id: WidgetId) -> KeyedRowCapabilities {
        match self.widgets.get(&widget_id) {
            Some(NativeWidget::DataList(list)) | Some(NativeWidget::ListView(list)) => {
                KeyedRowCapabilities {
                    keyed_apply: true,
                    clear_selection: true,
                    scroll_anchor: enclosing_scroller(list.upcast_ref()).is_some(),
                }
            }
            Some(NativeWidget::DataGrid(grid)) => KeyedRowCapabilities {
                keyed_apply: true,
                clear_selection: false,
                scroll_anchor: enclosing_scroller(grid.area.upcast_ref()).is_some(),
            },
            Some(NativeWidget::TreeView(list)) => KeyedRowCapabilities {
                keyed_apply: false,
                clear_selection: true,
                scroll_anchor: enclosing_scroller(list.upcast_ref()).is_some(),
            },
            _ => KeyedRowCapabilities::none(),
        }
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DataGridModel)?;

        let NativeWidget::DataGrid(grid) = widget else {
            return Err(GuiError::UnsupportedWidget("set_data_grid_model"));
        };

        let rows = model.row_count();
        let cols = model.col_count();
        grid.area.set_content_width((cols * 120) as i32);
        grid.area.set_content_height((rows * 24) as i32);

        *grid.model.borrow_mut() = Some(model);
        grid.area.queue_draw();

        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        _row: usize,
        _height: i32,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        // GALLERY-012 / B-362: the GTK grid cannot apply per-cell metrics
        // yet; refuse with a typed error instead of the former silent no-op
        // (no example calls these setters on this lane).
        Err(GuiError::UnsupportedCapability(
            "data_grid_metrics".to_owned(),
        ))
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        _col: usize,
        _width: i32,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Err(GuiError::UnsupportedCapability(
            "data_grid_metrics".to_owned(),
        ))
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DataGridFrozenPanes)?;

        let NativeWidget::DataGrid(grid) = widget else {
            return Err(GuiError::UnsupportedWidget("set_data_grid_frozen_panes"));
        };

        grid.frozen_rows.set(rows);
        grid.frozen_cols.set(cols);
        grid.area.queue_draw();

        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DataGridSelection)?;

        let NativeWidget::DataGrid(grid) = widget else {
            return Err(GuiError::UnsupportedWidget("set_data_grid_selection"));
        };

        let mut set = std::collections::HashSet::new();
        for &(r, c) in selection {
            set.insert((r, c));
        }
        *grid.selection.borrow_mut() = set;
        grid.area.queue_draw();

        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[crate::TreeItem]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::TreeItems)?;

        let list_selection = self.list_selection.get(&widget_id).cloned();
        if let NativeWidget::TreeView(list) = widget {
            let rows: Vec<String> = items.iter().flat_map(|item| item.indented_rows()).collect();
            let drop_config = self
                .row_drop_targets
                .contains(&widget_id)
                .then(|| (Rc::clone(&self.events), widget_id));
            if let Some(state) = &list_selection {
                state.suppress.set(true);
                state.auto_pick_handled.set(false);
            }
            set_data_list_widget_items(list, &rows, drop_config);
            // Replacing the rows drops any selection, like Win32's
            // `LB_RESETCONTENT`; the clear stays silent (B-473).
            list.unselect_all();
            if let Some(state) = &list_selection {
                state.suppress.set(false);
            }
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_tree_items"))
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        apply_widget_position(widget, x, y);
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        apply_widget_background_color(widget.widget(), widget_id, color, &mut self.css_providers)
    }

    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::Backend(
                "No default GTK display available".to_owned(),
            ));
        };
        let css = theme_css(theme);
        // One provider for the whole theme: reloading it in place replaces
        // the previous tokens instead of stacking providers per call.
        match &self.theme_provider {
            Some(provider) => provider.load_from_data(&css),
            None => {
                let provider = gtk::CssProvider::new();
                provider.load_from_data(&css);
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
                self.theme_provider = Some(provider);
            }
        }
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::Backend(
                "No default GTK display available".to_owned(),
            ));
        };
        let class = theme_override_class(widget_id, theme_override);
        let provider = gtk::CssProvider::new();
        provider.load_from_data(&theme_override_css(&class, theme_override));
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        widget.widget().add_css_class(&class);
        self.css_providers.push(provider);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // Removing the classes neutralizes the providers pushed by
        // `set_theme_override`; the providers themselves stay installed for
        // the process lifetime like the background-color ones.
        for role in ["bg", "fg", "pad", "font"] {
            widget
                .widget()
                .remove_css_class(&format!("ngrs-ov-{role}-{}", widget_id.0));
        }
        Ok(())
    }

    fn theme_capabilities(&self) -> ThemeCapabilities {
        ThemeCapabilities::all()
    }

    fn system_theme_mode(&self) -> Option<ThemeMode> {
        theme_mode_from_settings(&gtk::Settings::default()?)
    }

    fn display_capabilities(&self) -> DisplayCapabilities {
        // Enumeration and change reporting are real on this lane. GDK4 has no
        // primary-monitor flag (see `gtk_display_info`), which the capability
        // vocabulary deliberately does not express as a separate flag.
        DisplayCapabilities {
            enumeration: true,
            dpi_change_events: true,
        }
    }

    fn displays(&self) -> GuiResult<Vec<DisplayInfo>> {
        use gtk::gio::prelude::ListModelExt;

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        };
        let monitors = display.monitors();
        let mut displays = Vec::with_capacity(monitors.n_items() as usize);
        for index in 0..monitors.n_items() {
            let Some(monitor) = monitors
                .item(index)
                .and_then(|object| object.downcast::<gtk::gdk::Monitor>().ok())
            else {
                continue;
            };
            displays.push(gtk_display_info(&monitor, index as usize));
        }
        if displays.is_empty() {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        // Deterministic order: left-to-right, top-to-bottom. GDK offers no
        // primary flag, so no primary-first key exists on this lane.
        displays.sort_by_key(|display| (display.bounds.x, display.bounds.y, display.id));
        Ok(displays)
    }

    fn art_capabilities(&self) -> ArtCapabilities {
        // The icon theme serves both requested sizes; its recoloring follows
        // the GTK theme, not the application's `ThemeMode`.
        ArtCapabilities::native(true, false)
    }

    fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        use gtk::gio::prelude::FileExt;

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(crate::artprov::unsupported_native_icon(
                role,
                size,
                "no default GTK display",
            ));
        };
        let theme = gtk::IconTheme::for_display(&display);
        let paintable = theme.lookup_icon(
            role.xdg_name(),
            &[],
            size.pixels() as i32,
            1,
            gtk::TextDirection::None,
            gtk::IconLookupFlags::empty(),
        );
        let Some(path) = paintable.file().and_then(|file| file.path()) else {
            return Err(crate::artprov::unsupported_native_icon(
                role,
                size,
                "icon theme has no file-backed match",
            ));
        };
        let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_file_at_size(
            &path,
            size.pixels() as i32,
            size.pixels() as i32,
        )
        .map_err(|error| GuiError::Backend(format!("GTK icon load failed: {error}")))?;

        let (width, height, pixels) = pixbuf_to_stock_raster(&pixbuf, size.pixels())?;
        Ok(StockIcon {
            role,
            size,
            mode: self
                .theme
                .as_ref()
                .map(|theme| theme.mode)
                .unwrap_or(ThemeMode::Light),
            scale: 1,
            source: IconSource::Native,
            width,
            height,
            pixels,
        })
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::AlertLevel)?;

        if !matches!(widget, NativeWidget::AlertDialog(_)) {
            return Err(GuiError::UnsupportedWidget("set_alert_level"));
        }

        self.alert_levels.borrow_mut().insert(widget_id, level);
        if let Some(NativeWidget::AlertDialog(button)) = self.widgets.get(&widget_id) {
            apply_alert_severity_classes(button, level);
        }
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ImageSource)?;

        if let NativeWidget::Image(image) = widget {
            load_image_texture(image, source)?;
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_image_source"))
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ImageFit)?;

        if let NativeWidget::Image(image) = widget {
            return apply_image_fit(image, fit);
        }

        Err(GuiError::UnsupportedWidget("set_image_fit"))
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::FileChooserMode)?;

        if !matches!(widget, NativeWidget::FileChooserDialog(_)) {
            return Err(GuiError::UnsupportedWidget("set_file_chooser_mode"));
        }

        self.file_chooser_modes.borrow_mut().insert(widget_id, mode);
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DateValue)?;

        if let NativeWidget::DatePicker(date) = widget {
            date.set_text(iso_date);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_date_value"))
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::LinkUrl)?;

        if let NativeWidget::LinkLabel(link) = widget {
            link.set_uri(url);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_link_url"))
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ContainerDirection)?;

        match widget {
            NativeWidget::Container(container) | NativeWidget::GroupBox(container) => {
                container
                    .content
                    .set_orientation(gtk_orientation(direction));
                Ok(())
            }
            NativeWidget::SplitPane(pane) => {
                pane.set_orientation(gtk_orientation(direction));
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_container_direction")),
        }
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ContainerScroll)?;

        match widget {
            NativeWidget::Container(container) | NativeWidget::GroupBox(container) => {
                set_container_scroll_policy(container, vertical, horizontal);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_container_scroll")),
        }
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let NativeWidget::VulkanCanvas(canvas) = widget else {
            return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
        };

        // B-436: the fallback cube is painted by the area's cairo draw func,
        // so every repaint replays it (parity with the Win32 GDI path) and
        // examples without a Vulkan renderer keep running. If the example
        // already fetched the Vulkan host handle, the mapped X11 child
        // window would cover the drawing area, so hide it while the software
        // fallback owns the canvas.
        canvas.demo_cube.set(true);
        if let Some(child) = *canvas.x11_child.borrow() {
            unsafe {
                XUnmapWindow(child.display as *mut c_void, child.window as c_ulong);
                XFlush(child.display as *mut c_void);
            }
        }
        canvas.area.queue_draw();
        Ok(())
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::VulkanCanvas(canvas) = widget {
            let Some(root) = canvas.area.root() else {
                return Err(GuiError::Backend(
                    "VulkanCanvas root window is not available yet".to_owned(),
                ));
            };
            let Ok(root_window) = root.downcast::<gtk::Window>() else {
                return Err(GuiError::Backend(
                    "VulkanCanvas root is not a GTK window".to_owned(),
                ));
            };
            let Some(surface) = root_window.surface() else {
                return Err(GuiError::Backend(
                    "GTK surface is not available yet; call after showing window".to_owned(),
                ));
            };

            if let Ok(wayland_surface) = surface.clone().downcast::<gdk4_wayland::WaylandSurface>()
            {
                let wayland_display = wayland_surface.display();
                let Ok(wayland_display) =
                    wayland_display.downcast::<gdk4_wayland::WaylandDisplay>()
                else {
                    return Err(GuiError::Backend(
                        "Failed to access Wayland display".to_owned(),
                    ));
                };

                let wl_surface = unsafe {
                    gdk4_wayland::ffi::gdk_wayland_surface_get_wl_surface(
                        wayland_surface.to_glib_none().0,
                    )
                };
                let wl_display = unsafe {
                    gdk4_wayland::ffi::gdk_wayland_display_get_wl_display(
                        wayland_display.to_glib_none().0,
                    )
                };
                if wl_surface.is_null() || wl_display.is_null() {
                    return Err(GuiError::Backend(
                        "Wayland native handles are not available yet".to_owned(),
                    ));
                }

                return Ok(VulkanCanvasHandle::Wayland {
                    surface: wl_surface as usize,
                    display: wl_display as usize,
                });
            }

            if let Ok(x11_surface) = surface.clone().downcast::<gdk4_x11::X11Surface>() {
                let x11_display = x11_surface.display();
                let Ok(x11_display) = x11_display.downcast::<gdk4_x11::X11Display>() else {
                    return Err(GuiError::Backend("Failed to access X11 display".to_owned()));
                };

                let xdisplay = unsafe {
                    gdk4_x11::ffi::gdk_x11_display_get_xdisplay(x11_display.to_glib_none().0)
                };
                if xdisplay.is_null() {
                    return Err(GuiError::Backend(
                        "X11 display pointer is not available yet".to_owned(),
                    ));
                }

                if let Some(existing_child) = *canvas.x11_child.borrow() {
                    // Re-show the host window in case the software fallback
                    // cube (draw_demo_cube) hid it, then keep it aligned with
                    // the canvas allocation.
                    unsafe {
                        XMapWindow(xdisplay as *mut c_void, existing_child.window as c_ulong);
                        XFlush(xdisplay as *mut c_void);
                    }
                    move_resize_x11_child_window(&canvas.area, &root_window, existing_child);
                    return Ok(VulkanCanvasHandle::X11 {
                        window: existing_child.window,
                        display: existing_child.display,
                    });
                }

                let allocation = canvas.area.allocation();
                let width = allocation.width().max(1) as c_uint;
                let height = allocation.height().max(1) as c_uint;
                let (x, y) = canvas
                    .area
                    .translate_coordinates(&root_window, 0.0, 0.0)
                    .unwrap_or((0.0, 0.0));

                let child_window = unsafe {
                    XCreateSimpleWindow(
                        xdisplay as *mut c_void,
                        x11_surface.xid() as c_ulong,
                        x.round() as c_int,
                        y.round() as c_int,
                        width,
                        height,
                        0,
                        0,
                        0,
                    )
                };

                if child_window == 0 {
                    return Err(GuiError::Backend(
                        "Failed to create X11 child window for Vulkan canvas".to_owned(),
                    ));
                }

                unsafe {
                    XMapWindow(xdisplay as *mut c_void, child_window);
                    XFlush(xdisplay as *mut c_void);
                }

                let child = X11ChildWindow {
                    display: xdisplay as usize,
                    window: child_window as u64,
                };
                *canvas.x11_child.borrow_mut() = Some(child);
                move_resize_x11_child_window(&canvas.area, &root_window, child);

                return Ok(VulkanCanvasHandle::X11 {
                    window: child.window,
                    display: child.display,
                });
            }

            return Err(GuiError::Backend(
                "Unsupported GTK display backend for VulkanCanvas handle extraction".to_owned(),
            ));
        }

        Err(GuiError::UnsupportedWidget("get_vulkan_canvas_handle"))
    }

    fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: &CanvasScene) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let NativeWidget::Canvas(area) = widget else {
            return Err(GuiError::UnsupportedWidget("set_canvas_scene"));
        };
        if scene
            .primitives
            .iter()
            .any(|primitive| matches!(primitive, CanvasPrimitive::Image { .. }))
        {
            return Err(GuiError::UnsupportedWidget("canvas_image"));
        }
        if let Some(cell) = self.canvas_scenes.get(&widget_id) {
            *cell.borrow_mut() = Some(scene.clone());
            area.queue_draw();
        }
        Ok(())
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &CanvasSurface,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let NativeWidget::Canvas(area) = widget else {
            return Err(GuiError::UnsupportedWidget("set_canvas_surface"));
        };
        if let Some(cell) = self.canvas_surfaces.get(&widget_id) {
            *cell.borrow_mut() = Some(surface.clone());
            area.queue_draw();
        }
        Ok(())
    }

    fn reparent(&mut self, widget_id: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        // gtk4 container APIs steal a widget's parent automatically, so
        // reparenting is the same operation as attaching.
        self.add_child(new_parent, widget_id)
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let Some(parent_widget) = self.widgets.get(&parent) else {
            return Err(GuiError::WidgetNotFound(parent.0));
        };
        let Some(child_widget) = self.widgets.get(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };

        // Clone the handles the branch needs so the `self.widgets` borrows
        // end before the `window_hosts` mutation below (B-449).
        enum Attach {
            Window(gtk::ApplicationWindow),
            Container(gtk::Box),
            Tabs(gtk::Notebook),
            Split(gtk::Paned),
        }
        let attach = match parent_widget {
            NativeWidget::Window(window) => Attach::Window(window.clone()),
            NativeWidget::Container(container) | NativeWidget::GroupBox(container) => {
                Attach::Container(container.content.clone())
            }
            NativeWidget::Tabs(notebook) => Attach::Tabs(notebook.clone()),
            NativeWidget::SplitPane(paned) => Attach::Split(paned.clone()),
            _ => {
                return Err(GuiError::InvalidParentChild {
                    parent: parent.0,
                    child: child.0,
                });
            }
        };
        let child_native = child_widget.widget().clone();

        match attach {
            Attach::Window(window) => {
                // A `GtkWindow` has one `set_child` slot; attach through the
                // per-window host box so every child survives (B-449).
                let host = self.ensure_window_host(parent, &window);
                host.append(&child_native);
            }
            Attach::Container(content) => content.append(&child_native),
            Attach::Tabs(notebook) => {
                let position = notebook.n_pages() as usize;
                let label = self
                    .tab_items
                    .get(&parent)
                    .and_then(|items| items.get(position))
                    .map(String::as_str)
                    .unwrap_or("Tab");
                let tab_label = gtk::Label::new(Some(label));
                notebook.append_page(&child_native, Some(&tab_label));
            }
            Attach::Split(paned) => {
                if paned.start_child().is_none() {
                    paned.set_start_child(Some(&child_native));
                } else {
                    paned.set_end_child(Some(&child_native));
                }
            }
        }

        // Radios only render with a radio indicator when they belong to a
        // group (`GtkCheckButton` switches its indicator to "radio" on
        // joining one). Group every radio of a parent with that parent's
        // invisible anchor so single radios work too, and siblings become
        // mutually exclusive the way Win32 auto-radios behave (B-339).
        let radio = match self.widgets.get(&child) {
            Some(NativeWidget::RadioButton(radio)) => Some(radio.clone()),
            _ => None,
        };
        if let Some(radio) = radio {
            let anchor = self.radio_anchors.entry(parent).or_default();
            radio.set_group(Some(anchor));
        }
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::Window(value) => value.present(),
            _ => widget.widget().set_visible(true),
        }

        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.widget().set_visible(false);
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let child = widget.widget().clone();
        if let Some(parent) = child.parent() {
            if let Some(parent_box) = parent.downcast_ref::<gtk::Box>() {
                parent_box.remove(&child);
            } else if let Some(window) = parent.downcast_ref::<gtk::Window>() {
                window.set_child(gtk::Widget::NONE);
            } else if let Some(notebook) = parent.downcast_ref::<gtk::Notebook>() {
                if let Some(page) = notebook.page_num(&child) {
                    notebook.remove_page(Some(page));
                }
            } else if let Some(paned) = parent.downcast_ref::<gtk::Paned>() {
                if paned.start_child().as_ref() == Some(&child) {
                    paned.set_start_child(gtk::Widget::NONE);
                } else {
                    paned.set_end_child(gtk::Widget::NONE);
                }
            }
        }

        self.widgets.remove(&widget_id);
        self.window_hosts.remove(&widget_id);
        // A DatePicker's popover is parented to its entry (B-351), so it is
        // unparented before the entry drops - GTK warns about a popover that
        // still has a parent when the window tears down.
        if let Some(popover) = self.date_picker_popovers.remove(&widget_id) {
            popover.unparent();
        }
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.widget().set_sensitive(enabled);
        Ok(())
    }

    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        use gtk::prelude::*;
        // GTK moves focus only to focusable widgets that are mapped; the
        // resulting focus-in/out signals surface as `UiEvent::FocusChanged`
        // through the `GtkEventControllerFocus` installed at creation.
        let _ = widget.widget().grab_focus();
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        use gtk::prelude::*;
        widget.widget().set_can_focus(focusable);
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::Button(button) | NativeWidget::FileChooserDialog(button) => {
                button.emit_clicked();
                Ok(())
            }
            NativeWidget::LinkLabel(link) => {
                link.emit_clicked();
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("activate")),
        }
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        // XDG data home, e.g. ~/.local/share — per-user application data.
        Ok(gtk::glib::user_data_dir())
    }

    fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()> {
        // Headless runs have no default display; the Ui-level mirror still
        // carries the text so paste keeps working.
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(text);
        }
        Ok(())
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        let Some(display) = gtk::gdk::Display::default() else {
            return Ok(None);
        };
        let clipboard = display.clipboard();
        let result: Rc<RefCell<Option<Option<String>>>> = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&result);
        clipboard.read_text_async(None::<&gtk::gio::Cancellable>, move |res| {
            *slot.borrow_mut() = Some(match res {
                Ok(Some(text)) => Some(text.to_string()),
                Ok(None) | Err(_) => None,
            });
        });

        // Drive the main context until the async read lands (bounded).
        let context = gtk::glib::MainContext::default();
        for _ in 0..1000 {
            if result.borrow().is_some() {
                return Ok(result.borrow_mut().take().flatten());
            }
            context.iteration(false);
            if result.borrow().is_some() {
                return Ok(result.borrow_mut().take().flatten());
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Ok(None)
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.widget().set_tooltip_text(Some(text));
        Ok(())
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        let context = gtk::glib::MainContext::default();
        // Poll the fds once before checking `pending()`: GDK's X source only
        // becomes observable after a poll, so `pending()` alone would starve
        // pointer/keyboard input in apps that drive their own poll loop
        // (found via the B-303 canvas evidence lane).
        context.iteration(false);
        while context.pending() {
            context.iteration(false);
        }
        if self.wake_flag.swap(false, Ordering::SeqCst) {
            return Ok(Some(UiEvent::TasksPending));
        }
        Ok(self.events.borrow_mut().pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        let context = gtk::glib::MainContext::default();
        loop {
            while context.pending() {
                context.iteration(false);
            }
            if self.wake_flag.swap(false, Ordering::SeqCst) {
                return Ok(UiEvent::TasksPending);
            }
            if let Some(event) = self.events.borrow_mut().pop_front() {
                return Ok(event);
            }
            // Block until the next GTK source is ready (no busy wait); the
            // wake handle interrupts this for proxy posts (B-199).
            if !context.iteration(true) {
                // No sources left (e.g. the last window is gone): don't spin.
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }

    fn wake_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        let flag = Arc::clone(&self.wake_flag);
        let waker = DefaultContextWaker::new();
        Some(Arc::new(move || {
            flag.store(true, Ordering::SeqCst);
            waker.wake();
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbar::ToolSpec;
    use crate::Backend;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_APP_ID: AtomicUsize = AtomicUsize::new(1);

    fn backend() -> GtkBackend {
        gtk::init().expect("GTK test display must be available");
        let id = NEXT_APP_ID.fetch_add(1, Ordering::Relaxed);
        // The counter restarts in every process, so include the process id:
        // parallel test processes (nextest) must never register the same
        // `GApplication` id at the same time - the losing registration fails
        // and creating an `ApplicationWindow` for it crashes inside GTK
        // (B-471, reproduced under parallel load; serial runs exit before
        // the next process starts and never collide).
        GtkBackend::new(&format!(
            "com.native_gui_rs.tests.t{}.n{id}",
            std::process::id()
        ))
    }

    fn create(backend: &mut GtkBackend, id: u64, kind: WidgetKind, text: Option<&str>) -> WidgetId {
        let mut spec = WidgetSpec::new(WidgetId(id), kind);
        spec.text = text.map(str::to_owned);
        backend.create_widget(&spec).unwrap();
        spec.id
    }

    fn events(backend: &mut GtkBackend) -> Vec<UiEvent> {
        let context = gtk::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
        let mut result = Vec::new();
        while let Some(event) = backend.poll_event().unwrap() {
            result.push(event);
        }
        result
    }

    /// Regression guard for B-473: rebuilding a list's rows or selecting a
    /// row programmatically must stay silent, exactly like Mock (records the
    /// spec only) and Win32 (`LB_ADDSTRING`/`LB_SETCURSEL` never notify).
    /// GTK's `ListBox` auto-selects the first row once content arrives in
    /// single mode, and the photo gallery read that startup event as the
    /// user picking `places[0]`, then scanned Home/Pictures instead of the
    /// folder it was configured with.
    #[test]
    fn programmatic_list_updates_do_not_report_selection() {
        let mut backend = backend();
        let id = create(&mut backend, 9100, WidgetKind::DataList, None);
        backend
            .set_data_list_items(
                id,
                &["one".to_owned(), "two".to_owned(), "three".to_owned()],
            )
            .unwrap();
        backend.set_selected_index(id, 2).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(40));
        let drained = events(&mut backend);
        assert!(
            !drained.iter().any(|event| matches!(
                event,
                UiEvent::SelectionChanged { widget_id, .. }
                    | UiEvent::MultiSelectionChanged { widget_id, .. }
                    if *widget_id == id
            )),
            "programmatic list changes must not surface as user selection: {drained:?}"
        );
    }

    /// The photo gallery's startup path exactly (B-473): attach a `DataList`,
    /// fill it, then show the window. Nothing selects a row, yet GTK's
    /// single-selection `ListBox` reports the first row as selected once the
    /// window is shown - the gallery read that as the user picking
    /// `places[0]` and scanned Home/Pictures instead of its configured
    /// folder.
    #[test]
    fn showing_a_populated_data_list_reports_no_selection() {
        let mut ui = crate::Ui::new(backend());
        let window = ui.create(WidgetKind::Window, Some("t")).unwrap();
        let host = ui.create(WidgetKind::Container, None).unwrap();
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        ui.attach(window, host).unwrap();
        ui.attach(host, list).unwrap();
        ui.set_data_list_items(
            list,
            &["one".to_owned(), "two".to_owned(), "three".to_owned()],
        )
        .unwrap();
        ui.show(window).unwrap();
        let context = gtk::glib::MainContext::default();
        for _ in 0..40 {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut selection_events = Vec::new();
        ui.dispatch_events(|event| {
            if let UiEvent::SelectionChanged {
                widget_id: event_id,
                index,
                ..
            } = event
            {
                if event_id == list {
                    selection_events.push(index);
                }
            }
        })
        .unwrap();
        assert!(
            selection_events.is_empty(),
            "showing a populated list must not report a selection: {selection_events:?}"
        );
    }

    /// Pumps the main context until `condition` holds (or a deadline passes).
    /// GTK settles asynchronously under Xvfb (`present()`, CSS reloads,
    /// settings notify), so the smokes wait for state instead of racing it.
    fn pump_until(
        backend: &mut GtkBackend,
        mut condition: impl FnMut(&GtkBackend) -> bool,
    ) -> bool {
        let context = gtk::glib::MainContext::default();
        for _ in 0..400 {
            while context.pending() {
                context.iteration(false);
            }
            if condition(backend) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }

    fn is_focused(backend: &GtkBackend, id: WidgetId) -> bool {
        backend
            .widgets
            .get(&id)
            .map(|widget| widget.widget().is_focus())
            .unwrap_or(false)
    }

    /// PA-101f on GTK (B-493): a guarded window reports `CloseRequested` and
    /// survives the close attempt; lifting the guard lets the same request
    /// through as `WindowClosed`.
    #[test]
    fn close_guard_intercepts_and_reports_close_requested() {
        let mut backend = backend();
        let window = create(&mut backend, 1, WidgetKind::Window, Some("Guarded"));
        let native = match backend.widgets.get(&window) {
            Some(NativeWidget::Window(window)) => window.clone(),
            _ => panic!("the created widget must be a window"),
        };
        native.present();
        let _ = events(&mut backend);

        backend
            .set_close_guard(window, true)
            .expect("guard registers");
        native.close();
        let guarded = events(&mut backend);
        assert!(
            guarded
                .iter()
                .any(|event| matches!(event, UiEvent::CloseRequested { widget_id } if *widget_id == window)),
            "guarded close reports CloseRequested: {guarded:?}"
        );
        assert!(
            !guarded
                .iter()
                .any(|event| matches!(event, UiEvent::WindowClosed { .. })),
            "guarded close must not report WindowClosed: {guarded:?}"
        );

        // The window survived the intercepted request, so the same close
        // request now proceeds once the app lifts the guard.
        backend.set_close_guard(window, false).expect("guard lifts");
        native.close();
        let unguarded = events(&mut backend);
        assert!(
            unguarded.iter().any(
                |event| matches!(event, UiEvent::WindowClosed { widget_id } if *widget_id == window)
            ),
            "un-guarded close reports WindowClosed: {unguarded:?}"
        );
    }

    /// The close guard is a `Window`-only property; other kinds keep the
    /// shared typed rejection.
    #[test]
    fn close_guard_rejects_non_window_kinds() {
        let mut backend = backend();
        let label = create(&mut backend, 1, WidgetKind::Label, Some("no"));
        let error = backend
            .set_close_guard(label, true)
            .expect_err("label cannot be guarded");
        assert_eq!(error, GuiError::UnsupportedWidget("set_close_guard"));
    }

    /// ASYNC-002 / B-199 runtime evidence: a proxy post must interrupt a
    /// blocked `wait_event` instead of waiting for an organic GTK event. A
    /// long-lived timeout source keeps the context otherwise idle, so a
    /// prompt return can only come from the wake handle.
    #[test]
    fn wake_handle_interrupts_a_blocked_wait_event() {
        let mut backend = backend();
        let _window = create(&mut backend, 1, WidgetKind::Window, Some("Wake"));
        let handle = backend.wake_handle().expect("GTK exposes a wake handle");

        // Hold the context open for the next minute: `iteration(true)` would
        // otherwise block until a source fires - exactly the state a proxy
        // post has to interrupt.
        gtk::glib::timeout_add_seconds_once(60, || {});
        let context = gtk::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }

        let worker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            handle();
        });
        let started = std::time::Instant::now();
        let event = backend.wait_event().expect("wait_event returns");
        let elapsed = started.elapsed();
        worker.join().expect("waker thread");

        assert_eq!(event, UiEvent::TasksPending);
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "the wake handle must cut the blocking iteration short, took {elapsed:?}"
        );
    }

    /// B-339: radios must render with a radio indicator. `GtkCheckButton`
    /// only switches its indicator when it belongs to a group, so the backend
    /// groups every radio of a parent (single radios included) and siblings
    /// become mutually exclusive like Win32 auto-radios.
    #[test]
    fn radio_buttons_share_a_group_per_parent() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 1, WidgetKind::Window, Some("Radios"));
        let left = create(&mut backend, 2, WidgetKind::Container, None);
        let right = create(&mut backend, 3, WidgetKind::Container, None);
        let first = create(&mut backend, 4, WidgetKind::RadioButton, Some("A"));
        let second = create(&mut backend, 5, WidgetKind::RadioButton, Some("B"));
        let other = create(&mut backend, 6, WidgetKind::RadioButton, Some("C"));
        backend.add_child(window, left).unwrap();
        backend.add_child(window, right).unwrap();
        backend.add_child(left, first).unwrap();
        backend.add_child(left, second).unwrap();
        backend.add_child(right, other).unwrap();

        let radio = |backend: &GtkBackend, id: WidgetId| match backend.widgets.get(&id) {
            Some(NativeWidget::RadioButton(radio)) => radio.clone(),
            _ => panic!("radio expected"),
        };
        let (a, b, c) = (
            radio(&backend, first),
            radio(&backend, second),
            radio(&backend, other),
        );
        assert!(
            backend.radio_anchors.contains_key(&left),
            "each parent gets a group anchor for its radios"
        );
        assert!(
            backend.radio_anchors.contains_key(&right),
            "each parent keeps its own anchor"
        );
        assert_ne!(
            backend.radio_anchors.get(&left),
            backend.radio_anchors.get(&right),
            "separate parents hold separate groups"
        );

        // Siblings share one group; another parent's radio stays independent.
        a.set_active(true);
        b.set_active(true);
        assert!(!a.is_active() && b.is_active(), "siblings are exclusive");
        c.set_active(true);
        assert!(
            b.is_active() && c.is_active(),
            "parents hold separate groups"
        );
    }

    /// MENU-002b (B-466): GTK serves the shared dynamic-menu contract, so a
    /// state-driven menu (the notepad recent-files list) can relabel, insert,
    /// and remove rows without rebuilding the bar by hand.
    #[test]
    fn dynamic_menu_items_rebuild_the_gtk_model() {
        use gtk::prelude::*;

        let mut backend = backend();
        let menu = MenuId(1);
        let recent = MenuId(2);
        backend.create_menu(menu).unwrap();
        backend
            .add_submenu(menu, recent, MenuItemId(90), "Open Recent")
            .unwrap();
        backend
            .create_menu_item(recent, MenuItemId(3), "notes.txt", None)
            .unwrap();

        let labels = |backend: &GtkBackend, id: MenuId| {
            let model = backend.menus.get(&id).unwrap().items.clone();
            (0..model.n_items())
                .map(|position| {
                    model
                        .item_attribute_value(position, "label", None)
                        .and_then(|value| value.get::<String>())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(&backend, recent), vec!["notes.txt"]);

        // Insert at an index and relabel in place; order is preserved.
        backend
            .insert_menu_item(recent, MenuItemId(4), 0, "draft.txt", Some("Ctrl+O"))
            .unwrap();
        assert_eq!(labels(&backend, recent), vec!["draft.txt", "notes.txt"]);
        backend
            .set_menu_item_text(MenuItemId(3), "renamed.txt")
            .unwrap();
        assert_eq!(labels(&backend, recent), vec!["draft.txt", "renamed.txt"]);

        // Removal drops the row, its action, and its accelerator.
        assert!(backend.app.lookup_action("menu_2_4").is_some());
        backend.remove_menu_item(MenuItemId(4)).unwrap();
        assert_eq!(labels(&backend, recent), vec!["renamed.txt"]);
        assert!(backend.app.lookup_action("menu_2_4").is_none());
        assert!(backend.app.accels_for_action("app.menu_2_4").is_empty());

        // Detaching the submenu removes the parent's row and the child model.
        backend.remove_submenu(recent).unwrap();
        assert!(labels(&backend, menu).is_empty());
        assert!(!backend.menus.contains_key(&recent));
        assert!(backend.app.lookup_action("menu_2_3").is_none());
    }

    /// Drains events, pumping until at least one shows up (or a deadline
    /// passes): some signals (the settings notify) arrive asynchronously.
    fn pumped_events(backend: &mut GtkBackend) -> Vec<UiEvent> {
        for _ in 0..200 {
            let seen = events(backend);
            if !seen.is_empty() {
                return seen;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Vec::new()
    }

    #[test]
    fn button_text_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 1, WidgetKind::Button, Some("Before"));
        backend.set_text(id, "After").unwrap();
        let NativeWidget::Button(button) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(button.label().as_deref(), Some("After"));
    }

    /// B-449 regression: attaching several widgets straight to a window must
    /// keep every child. A bare `GtkWindow::set_child` replaced the previous
    /// child, so only the last attached widget (often a status line) stayed
    /// visible in the committed Linux captures.
    #[test]
    fn window_keeps_every_attached_child() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 40, WidgetKind::Window, Some("Multi"));
        let first = create(&mut backend, 41, WidgetKind::Label, Some("First"));
        let second = create(&mut backend, 42, WidgetKind::Label, Some("Second"));
        let third = create(&mut backend, 43, WidgetKind::Button, Some("Third"));
        backend.add_child(window, first).unwrap();
        backend.add_child(window, second).unwrap();
        backend.add_child(window, third).unwrap();

        let NativeWidget::Window(native) = backend.widgets.get(&window).unwrap() else {
            panic!()
        };
        let host = native
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .expect("the window hosts a multi-child box");
        let mut hosted = Vec::new();
        let mut child = host.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            hosted.push(widget);
        }
        assert_eq!(
            hosted.len(),
            3,
            "every attached child stays inside the window host"
        );
        for widget in &hosted {
            assert!(widget.parent().is_some(), "hosted children stay parented");
        }
        assert_eq!(
            hosted[2]
                .downcast_ref::<gtk::Button>()
                .and_then(|b| b.label())
                .as_deref(),
            Some("Third"),
            "children keep their attach order"
        );
    }

    /// B-436 regression: the GTK fallback cube no longer refuses with a
    /// Backend error - it flags the drawing area so the cairo draw func
    /// paints it on every repaint.
    #[test]
    fn draw_demo_cube_flags_the_gtk_canvas() {
        let mut backend = backend();
        let canvas = create(&mut backend, 44, WidgetKind::VulkanCanvas, None);
        backend
            .draw_demo_cube(canvas)
            .expect("the fallback cube draws");
        let NativeWidget::VulkanCanvas(native) = backend.widgets.get(&canvas).unwrap() else {
            panic!()
        };
        assert!(
            native.demo_cube.get(),
            "the draw func owns the fallback flag"
        );

        let label = create(&mut backend, 45, WidgetKind::Label, Some("L"));
        assert!(matches!(
            backend.draw_demo_cube(label),
            Err(GuiError::UnsupportedWidget("draw_demo_cube"))
        ));
    }

    /// B-468/B-224 GTK evidence: programmatic focus lands on the native
    /// widget and is reported as `UiEvent::FocusChanged`, and moving focus to
    /// a sibling reports the loss before the gain - mirroring the Win32
    /// `focus_moves_between_standard_controls_and_reports_events` smoke.
    #[test]
    fn focus_moves_between_standard_controls_and_reports_events() {
        let mut backend = backend();
        let window = create(&mut backend, 46, WidgetKind::Window, Some("Focus"));
        let first = create(&mut backend, 47, WidgetKind::Button, Some("First"));
        let second = create(&mut backend, 48, WidgetKind::Button, Some("Second"));
        backend.add_child(window, first).unwrap();
        backend.add_child(window, second).unwrap();
        backend.show(window).unwrap();
        assert!(
            pump_until(&mut backend, |backend| {
                matches!(
                    backend.widgets.get(&window),
                    Some(NativeWidget::Window(window)) if window.is_mapped()
                )
            }),
            "the window maps under Xvfb"
        );

        // Presenting may auto-focus a child (or none); park focus on the
        // second button and drain so the transitions asserted below are real
        // changes, not the initial focus settling.
        backend.set_focus(second).expect("focus second");
        assert!(
            pump_until(&mut backend, |backend| is_focused(backend, second)),
            "the second button takes GTK focus"
        );
        let _ = events(&mut backend);

        backend.set_focus(first).expect("focus first");
        assert!(
            pump_until(&mut backend, |backend| is_focused(backend, first)),
            "the first button owns GTK focus after set_focus"
        );
        let seen = events(&mut backend);
        let gained_first = seen.iter().any(|event| {
            matches!(
                event,
                UiEvent::FocusChanged {
                    widget_id,
                    focused: true
                } if *widget_id == first
            )
        });
        assert!(gained_first, "focus-in must be reported: {seen:?}");

        backend.set_focus(second).expect("focus second");
        assert!(
            pump_until(&mut backend, |backend| is_focused(backend, second)),
            "the second button owns GTK focus again"
        );
        let seen = events(&mut backend);
        let lost = seen.iter().position(|event| {
            matches!(
                event,
                UiEvent::FocusChanged {
                    widget_id,
                    focused: false
                } if *widget_id == first
            )
        });
        let gained = seen.iter().position(|event| {
            matches!(
                event,
                UiEvent::FocusChanged {
                    widget_id,
                    focused: true
                } if *widget_id == second
            )
        });
        assert!(lost.is_some(), "focus loss must be reported: {seen:?}");
        assert!(gained.is_some(), "focus gain must be reported: {seen:?}");
        assert!(lost < gained, "loss precedes gain: {seen:?}");
    }

    /// X11/XTest entry points for the real-keyboard smoke below (B-526).
    /// Declared inside the test module so the library keeps no link-time X11
    /// dependency; the GTK CI cell installs `libxtst-dev` for this test.
    mod xtest {
        #![allow(non_camel_case_types, non_snake_case)]
        use std::ffi::c_void;
        use std::os::raw::{c_char, c_int, c_uchar, c_uint, c_ulong};

        pub type Display = c_void;
        pub type XWindow = c_ulong;

        #[link(name = "X11")]
        extern "C" {
            pub fn XOpenDisplay(name: *const c_char) -> *mut Display;
            pub fn XCloseDisplay(display: *mut Display) -> c_int;
            pub fn XSetInputFocus(
                display: *mut Display,
                focus: XWindow,
                revert_to: c_int,
                time: c_ulong,
            ) -> c_int;
            pub fn XKeysymToKeycode(display: *mut Display, keysym: c_ulong) -> c_uchar;
            pub fn XFlush(display: *mut Display) -> c_int;
        }

        #[link(name = "Xtst")]
        extern "C" {
            pub fn XTestFakeKeyEvent(
                display: *mut Display,
                keycode: c_uint,
                is_press: c_int,
                delay: c_ulong,
            ) -> c_int;
        }
    }

    /// Keysym of the left Control key (`keysymdef.h`). ASCII keysyms are the
    /// character codes, so a stroke's key is just `ch as u64`.
    const XK_CONTROL_L: u64 = 0xffe3;

    /// The X11 window behind a mapped GTK window, or `None` when GDK runs on
    /// another backend (Wayland has no XTest): the smoke skips there.
    fn x11_window(window: &gtk::ApplicationWindow) -> Option<u64> {
        let surface = window.surface()?;
        let x11 = surface.downcast::<gdk4_x11::X11Surface>().ok()?;
        Some(x11.xid())
    }

    /// Hands the X input focus to the window through XTest's sibling Xlib
    /// call: a bare X server has no window manager to activate the window,
    /// and GTK only moves the focus widget inside an active toplevel.
    fn claim_x_focus(xwindow: u64) {
        /// `RevertToParent`: focus reverts to the parent when the window
        /// goes away.
        const REVERT_TO_PARENT: i32 = 2;
        /// `CurrentTime`.
        const NOW: u64 = 0;

        unsafe {
            let display = xtest::XOpenDisplay(std::ptr::null());
            if display.is_null() {
                return;
            }
            xtest::XSetInputFocus(display, xwindow as xtest::XWindow, REVERT_TO_PARENT, NOW);
            xtest::XFlush(display);
            xtest::XCloseDisplay(display);
        }
    }

    /// Sends one key stroke - the held `modifiers` plus `key` - to the X11
    /// window through XTest, i.e. the same server path a physical keyboard
    /// (and `xdotool key`) takes. The window claims the input focus first
    /// because the test's own window is not active on a bare X server
    /// (Xvfb runs no window manager) and because a sibling test process may
    /// have taken it. Returns false when the X display cannot be opened.
    fn inject_x_stroke(xwindow: u64, modifiers: &[u64], key: char) -> bool {
        /// `RevertToParent`: focus reverts to the parent when the window
        /// goes away.
        const REVERT_TO_PARENT: i32 = 2;
        /// `CurrentTime`.
        const NOW: u64 = 0;

        unsafe {
            let display = xtest::XOpenDisplay(std::ptr::null());
            if display.is_null() {
                return false;
            }
            let keycode = |keysym: u64| xtest::XKeysymToKeycode(display, keysym) as u32;
            xtest::XSetInputFocus(display, xwindow as xtest::XWindow, REVERT_TO_PARENT, NOW);
            for modifier in modifiers {
                xtest::XTestFakeKeyEvent(display, keycode(*modifier), 1, NOW);
            }
            let code = keycode(key as u64);
            xtest::XTestFakeKeyEvent(display, code, 1, NOW);
            xtest::XTestFakeKeyEvent(display, code, 0, NOW);
            for modifier in modifiers.iter().rev() {
                xtest::XTestFakeKeyEvent(display, keycode(*modifier), 0, NOW);
            }
            xtest::XFlush(display);
            xtest::XCloseDisplay(display);
        }
        true
    }

    /// Injects one stroke and pumps the main context until `done` holds,
    /// re-injecting up to three times: a sibling test process that presents
    /// its own window can steal the X focus between the focus request and
    /// the delivery, and each retry re-claims it. The events of the last
    /// attempt are returned for the assertion messages.
    fn pump_x_stroke(
        backend: &mut GtkBackend,
        xwindow: u64,
        modifiers: &[u64],
        key: char,
        done: impl Fn(&[UiEvent]) -> bool,
    ) -> Vec<UiEvent> {
        let mut last = Vec::new();
        for _ in 0..3 {
            let mut seen = Vec::new();
            if !inject_x_stroke(xwindow, modifiers, key) {
                return seen;
            }
            for _ in 0..200 {
                seen.extend(events(backend));
                if done(&seen) {
                    return seen;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            last = seen;
        }
        last
    }

    /// B-526/B-225 GTK runtime evidence: real X key events reach a mapped
    /// window's focused text input and follow the CAP-002c ordering contract
    /// (`KeyDown -> Char -> KeyUp`), while a stroke claimed by a menu
    /// accelerator reports `MenuItemSelected` and no widget `KeyDown`/`Char`
    /// and its `KeyUp` still arrives so apps can clear pressed-key state. The
    /// Win32 lane asserts the same contract from synthetic messages; this
    /// smoke drives the X server itself.
    #[test]
    fn real_x_keyboard_strokes_follow_ordering_and_accelerator_precedence() {
        let mut backend = backend();
        let window = create(&mut backend, 52, WidgetKind::Window, Some("Keys"));
        let input = create(&mut backend, 53, WidgetKind::TextInput, None);
        backend.add_child(window, input).unwrap();
        backend.show(window).unwrap();
        assert!(
            pump_until(&mut backend, |backend| matches!(
                backend.widgets.get(&window),
                Some(NativeWidget::Window(window)) if window.is_mapped()
            )),
            "the window maps under X11"
        );

        let xwindow = match backend.widgets.get(&window) {
            Some(NativeWidget::Window(native)) => x11_window(native),
            _ => None,
        };
        let Some(xwindow) = xwindow else {
            eprintln!("skipping: GDK is not running on X11, so XTest cannot inject keys");
            return;
        };

        // The accelerator row: attaching the menu makes the window serve it
        // like an application menu bar (the Win32 smoke's shape).
        let menu = MenuId(7);
        let item = MenuItemId(71);
        backend.create_menu(menu).unwrap();
        backend
            .create_menu_item(menu, item, "Save", Some("Ctrl+S"))
            .unwrap();

        // The X input focus is what activates the toplevel (without a window
        // manager nothing else would); GTK only moves the focus widget
        // inside an active toplevel, so the test claims it before focusing.
        claim_x_focus(xwindow);
        assert!(
            pump_until(&mut backend, |backend| matches!(
                backend.widgets.get(&window),
                Some(NativeWidget::Window(window)) if window.is_active()
            )),
            "the window becomes active under X11"
        );

        // `GtkEntry.grab_focus` forwards to the control's internal text
        // widget, so the outer entry is never `is_focus` itself - the lane's
        // own `FocusChanged` is the readiness signal (and the focus state
        // the key controller gates on).
        backend
            .set_focus(input)
            .expect("the text input takes focus");
        let mut focus_events = Vec::new();
        for _ in 0..200 {
            focus_events.extend(events(&mut backend));
            if focus_events.iter().any(|event| {
                matches!(
                    event,
                    UiEvent::FocusChanged {
                        widget_id,
                        focused: true
                    } if *widget_id == input
                )
            }) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            focus_events.iter().any(|event| matches!(
                event,
                UiEvent::FocusChanged {
                    widget_id,
                    focused: true
                } if *widget_id == input
            )),
            "the focused text input reports FocusChanged: {focus_events:?}"
        );
        backend.attach_menu_to_window(window, menu).unwrap();
        let _ = events(&mut backend);

        // A plain letter: the ordering contract on real delivery.
        let seen = pump_x_stroke(&mut backend, xwindow, &[], 'a', |events| {
            events
                .iter()
                .any(|event| matches!(event, UiEvent::KeyUp { key, .. } if key.as_str() == "a"))
        });
        let down = seen.iter().position(|event| {
            matches!(event, UiEvent::KeyDown { widget_id, key, .. }
                if *widget_id == input && key.as_str() == "a")
        });
        let text = seen.iter().position(|event| {
            matches!(event, UiEvent::Char { widget_id, text }
                if *widget_id == input && text.as_str() == "a")
        });
        let up = seen.iter().position(|event| {
            matches!(event, UiEvent::KeyUp { widget_id, key, .. }
                if *widget_id == input && key.as_str() == "a")
        });
        assert!(
            down.is_some(),
            "the real key-down reaches the focused text input: {seen:?}"
        );
        assert!(text.is_some(), "the commit reports its Char: {seen:?}");
        assert!(up.is_some(), "the release is reported: {seen:?}");
        assert!(
            down < text && text < up,
            "KeyDown -> Char -> KeyUp: {seen:?}"
        );

        // Ctrl+S is a claimed stroke: the menu accelerator wins.
        let seen = pump_x_stroke(&mut backend, xwindow, &[XK_CONTROL_L], 's', |events| {
            events.iter().any(|event| {
                matches!(event, UiEvent::MenuItemSelected { item_id, .. } if *item_id == item)
            }) && events
                .iter()
                .any(|event| matches!(event, UiEvent::KeyUp { key, .. } if key.as_str() == "s"))
        });
        assert!(
            seen.iter().any(|event| matches!(
                event,
                UiEvent::MenuItemSelected { menu_id, item_id }
                    if *menu_id == menu && *item_id == item
            )),
            "the claimed stroke activates the menu row: {seen:?}"
        );
        assert!(
            !seen.iter().any(|event| matches!(
                event,
                UiEvent::KeyDown { widget_id, key, .. }
                    if *widget_id == input && key.as_str() == "s"
            )),
            "a claimed stroke produces no widget KeyDown: {seen:?}"
        );
        assert!(
            !seen.iter().any(|event| matches!(
                event,
                UiEvent::Char { widget_id, .. } if *widget_id == input
            )),
            "a claimed stroke produces no Char: {seen:?}"
        );
        assert!(
            seen.iter().any(|event| matches!(
                event,
                UiEvent::KeyUp { widget_id, key, .. }
                    if *widget_id == input && key.as_str() == "s"
            )),
            "the claimed stroke still reports its KeyUp: {seen:?}"
        );
    }

    /// B-412 GTK evidence: an icon-only tool announces its resolved name
    /// through an empty composed label (the B-205 mechanism - GTK reads a
    /// button's name from its child label), the empty text keeps the visible
    /// layout untouched, and a text tool keeps its own label as the name
    /// source.
    #[test]
    fn icon_only_tools_compose_an_accessible_name_holder() {
        use gtk::prelude::*;

        let mut backend = backend();
        let toolbar = create(&mut backend, 70, WidgetKind::Toolbar, None);
        backend
            .set_toolbar_items(
                toolbar,
                &[
                    ToolbarItem::Tool(
                        toolbar::ToolSpec::new(ToolId(1), "S")
                            .with_display(ToolDisplay::IconOnly)
                            .with_icon(IconRole::Save)
                            .with_accessible_label("Save document"),
                    ),
                    ToolbarItem::Tool(
                        toolbar::ToolSpec::new(ToolId(2), "Save")
                            .with_display(ToolDisplay::TextOnly),
                    ),
                ],
            )
            .unwrap();

        let NativeWidget::Toolbar(native) = backend.widgets.get(&toolbar).unwrap() else {
            panic!("the created widget is a toolbar");
        };
        let mut buttons = Vec::new();
        let mut child = native.root.first_child();
        while let Some(widget) = child {
            if let Ok(button) = widget.clone().downcast::<gtk::Button>() {
                buttons.push(button);
            }
            child = widget.next_sibling();
        }
        assert_eq!(buttons.len(), 2, "one button per tool");

        // Icon-only: an image row plus the empty name holder; nothing paints
        // a visible label and no native button label is set.
        let row = buttons[0]
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .expect("the icon-only tool composes a row");
        let mut labels = Vec::new();
        let mut node = row.first_child();
        while let Some(current) = node {
            if let Ok(label) = current.clone().downcast::<gtk::Label>() {
                labels.push(label);
            }
            node = current.next_sibling();
        }
        assert_eq!(labels.len(), 1, "one name holder joins the icon row");
        assert_eq!(
            labels[0].text().as_str(),
            "",
            "the holder stays visually empty"
        );
        assert_eq!(buttons[0].label().as_deref(), None);

        // Text-only: the visible label is the accessible-name source.
        assert_eq!(buttons[1].label().as_deref(), Some("Save"));
    }

    /// B-470/B-231 GTK evidence: the lane reports the system light/dark
    /// preference through `system_theme_mode`, advertises detection and
    /// change events in `ThemeCapabilities`, and pushes
    /// `UiEvent::ThemeChanged` when the GTK settings flip (the dark flag
    /// wins over the theme name).
    #[test]
    fn system_theme_detection_reports_transitions() {
        let mut backend = backend();
        let capabilities = backend.theme_capabilities();
        assert!(
            capabilities.system_detection && capabilities.change_events,
            "the GTK lane advertises detection and change events"
        );

        let settings = gtk::Settings::default().expect("GTK test display settings");
        let original = settings.is_gtk_application_prefer_dark_theme();

        settings.set_gtk_application_prefer_dark_theme(true);
        assert_eq!(
            backend.system_theme_mode(),
            Some(ThemeMode::Dark),
            "the explicit dark flag wins over the theme name"
        );
        let seen = pumped_events(&mut backend);
        assert!(
            seen.iter().any(|event| matches!(
                event,
                UiEvent::ThemeChanged {
                    mode: ThemeMode::Dark
                }
            )),
            "the dark transition is reported: {seen:?}"
        );

        settings.set_gtk_application_prefer_dark_theme(false);
        let seen = pumped_events(&mut backend);
        if let Some(mode) = theme_mode_from_settings(&settings) {
            assert!(
                seen.iter()
                    .any(|event| matches!(event, UiEvent::ThemeChanged { mode: m } if *m == mode)),
                "the transition to {mode:?} is reported: {seen:?}"
            );
        }

        // Restore the display-global setting for any other test in the process.
        settings.set_gtk_application_prefer_dark_theme(original);
        let _ = events(&mut backend);
    }

    /// B-471/B-230 GTK evidence: `set_theme` token colors, typography, and
    /// spacing actually reach mapped native widgets through the display CSS
    /// provider (reloaded in place), and per-widget overrides apply and
    /// clear on top of the theme.
    #[test]
    fn theme_tokens_reach_native_widgets() {
        fn resolved_rgb(backend: &GtkBackend, id: WidgetId) -> (u8, u8, u8) {
            let rgba = backend
                .widgets
                .get(&id)
                .map(|widget| widget.widget().color())
                .expect("widget exists");
            (
                (rgba.red() * 255.0).round() as u8,
                (rgba.green() * 255.0).round() as u8,
                (rgba.blue() * 255.0).round() as u8,
            )
        }

        fn natural_width(backend: &GtkBackend, id: WidgetId) -> i32 {
            backend
                .widgets
                .get(&id)
                .map(|widget| widget.widget().measure(gtk::Orientation::Horizontal, -1).1)
                .expect("widget exists")
        }

        fn natural_height(backend: &GtkBackend, id: WidgetId) -> i32 {
            backend
                .widgets
                .get(&id)
                .map(|widget| widget.widget().measure(gtk::Orientation::Vertical, -1).1)
                .expect("widget exists")
        }

        let mut backend = backend();
        let window = create(&mut backend, 49, WidgetKind::Window, Some("Theme"));
        let label = create(&mut backend, 50, WidgetKind::Label, Some("Measure me"));
        let button = create(&mut backend, 51, WidgetKind::Button, Some("Pad me"));
        backend.add_child(window, label).unwrap();
        backend.add_child(window, button).unwrap();
        backend.show(window).unwrap();
        assert!(
            pump_until(&mut backend, |backend| {
                matches!(
                    backend.widgets.get(&window),
                    Some(NativeWidget::Window(value)) if value.is_mapped()
                )
            }),
            "the window maps under Xvfb"
        );

        let mut theme = Theme::light();
        theme.colors.text = Color::rgb(1, 2, 3);
        theme.typography.body_size = 8.0;
        theme.spacing.sm = 2;
        backend.set_theme(&theme).unwrap();
        assert!(
            pump_until(&mut backend, |backend| resolved_rgb(backend, label)
                == (1, 2, 3)),
            "the text token reaches the label color"
        );
        let narrow = natural_width(&backend, label);
        let short = natural_height(&backend, button);

        let mut larger = theme.clone();
        larger.colors.text = Color::rgb(250, 128, 77);
        larger.typography.body_size = 24.0;
        larger.spacing.sm = 20;
        backend.set_theme(&larger).unwrap();
        assert!(
            pump_until(&mut backend, |backend| resolved_rgb(backend, label)
                == (250, 128, 77)),
            "reloading the provider replaces the previous tokens"
        );
        // CSS font metrics land on the next style pass, so wait for the
        // measures to grow instead of reading them once right after the
        // provider reload.
        assert!(
            pump_until(&mut backend, |backend| natural_width(backend, label)
                > narrow),
            "typography grows the measured label width: {narrow} -> {}",
            natural_width(&backend, label)
        );
        assert!(
            pump_until(&mut backend, |backend| natural_height(backend, button)
                > short),
            "spacing grows the measured button height: {short} -> {}",
            natural_height(&backend, button)
        );

        // Per-widget overrides apply on top of the theme and clear back to it.
        backend
            .set_theme_override(label, ThemeOverride::Foreground(Color::rgb(9, 8, 7)))
            .unwrap();
        assert!(
            pump_until(&mut backend, |backend| resolved_rgb(backend, label)
                == (9, 8, 7)),
            "the foreground override wins over the theme token"
        );
        backend.clear_theme_overrides(label).unwrap();
        assert!(
            pump_until(&mut backend, |backend| resolved_rgb(backend, label)
                == (250, 128, 77)),
            "clearing the override restores the theme token"
        );
    }

    /// B-531/B-232 GTK evidence: the lane advertises native icon-theme art,
    /// resolves theme icons into the shared RGBA raster contract at the
    /// requested size, and answers roles the theme cannot resolve with the
    /// typed capability error instead of fabricated art.
    #[test]
    fn native_stock_icons_resolve_theme_art_or_report_typed_capability() {
        let backend = backend();
        let capabilities = backend.art_capabilities();
        assert!(
            capabilities.native_icons,
            "the GTK lane serves native icon-theme art"
        );
        assert!(
            capabilities.dpi_variants,
            "the icon theme serves both requested sizes"
        );
        assert!(
            !capabilities.theme_aware,
            "the icon theme recolors with the GTK theme, not the app theme mode"
        );

        let mut resolved = Vec::new();
        let mut unsupported = Vec::new();
        for role in IconRole::ALL {
            match backend.native_stock_icon(role, IconSize::Small) {
                Ok(icon) => resolved.push(icon),
                Err(GuiError::UnsupportedCapability(detail)) => unsupported.push(detail),
                Err(other) => panic!("unexpected error for {}: {other}", role.as_str()),
            }
        }
        assert!(
            !resolved.is_empty(),
            "the host icon theme resolves at least one role ({} roles answered with the typed capability error)",
            unsupported.len()
        );
        for icon in &resolved {
            assert_eq!(icon.size, IconSize::Small);
            assert_eq!(icon.scale, 1);
            assert_eq!(icon.source, IconSource::Native);
            assert_eq!(
                (icon.width, icon.height),
                (16, 16),
                "{} resolves at the requested 16 px size",
                icon.role.as_str()
            );
            assert_eq!(icon.pixels.len(), (icon.width * icon.height * 4) as usize);
            assert!(
                icon.pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] > 0),
                "{} carries visible art",
                icon.role.as_str()
            );
        }

        // The large variant shares the resolution path at the other size.
        let first = resolved[0].role;
        let large = backend
            .native_stock_icon(first, IconSize::Large)
            .expect("a resolved role resolves at both sizes");
        assert_eq!(large.size, IconSize::Large);
        assert_eq!((large.width, large.height), (32, 32));
    }

    /// B-459 regression: a sourced picture pins its natural size (minimum ==
    /// natural), so the `gtk::ScrolledWindow` container - whose size request
    /// is its child's *minimum* - cannot collapse the image to 0x0, the
    /// failure that rendered the Linux image captures blank. Unreadable
    /// sources surface as typed errors instead of an empty widget.
    #[test]
    fn image_source_pins_the_natural_size() {
        let mut backend = backend();
        let image = create(&mut backend, 60, WidgetKind::Image, None);
        {
            let NativeWidget::Image(picture) = backend.widgets.get(&image).unwrap() else {
                panic!()
            };
            assert!(picture.can_shrink(), "an empty picture stays shrinkable");
        }

        let source = format!("{}/examples/assets/image.png", env!("CARGO_MANIFEST_DIR"));
        backend.set_image_source(image, &source).unwrap();
        {
            let NativeWidget::Image(picture) = backend.widgets.get(&image).unwrap() else {
                panic!()
            };
            assert!(
                !picture.can_shrink(),
                "a sourced picture pins its natural size"
            );
            let measure = picture.measure(gtk::Orientation::Vertical, 640);
            assert!(
                measure.0 > 0,
                "a sourced picture has a nonzero minimum so the container cannot collapse it to 0x0"
            );
            assert!(
                measure.1 >= measure.0,
                "natural covers the minimum ({measure:?})"
            );
            assert!(measure.1 > 0, "the loaded asset sets a real size request");
        }

        let err = backend
            .set_image_source(image, "/nonexistent/ngrs-missing.png")
            .expect_err("unreadable sources report a typed error");
        assert!(matches!(err, GuiError::Backend(_)), "got {err:?}");
    }

    /// B-472/B-225 GTK evidence: a commit on a bridge-wired IM context
    /// reports exactly one `UiEvent::Char` per commit, with control
    /// characters filtered out (the documented CAP-002c contract).
    #[test]
    fn ime_commit_bridge_reports_char_events() {
        use gtk::prelude::*;

        // `backend()` runs `gtk::init`, which creating an IM context needs.
        let _backend = backend();
        let im_context = gtk::IMMulticontext::new();
        let events = Rc::new(RefCell::new(VecDeque::new()));
        bridge_im_context_events(
            im_context.upcast_ref::<gtk::IMContext>(),
            WidgetId(62),
            &events,
        );
        im_context.emit_by_name::<()>("commit", &[&"日本語"]);
        im_context.emit_by_name::<()>("commit", &[&"a\u{7}b"]);

        let seen: Vec<(WidgetId, String)> = events
            .borrow_mut()
            .drain(..)
            .filter_map(|event| match event {
                UiEvent::Char { widget_id, text } => Some((widget_id, text)),
                _ => None,
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                (WidgetId(62), "日本語".to_owned()),
                (WidgetId(62), "ab".to_owned()),
            ],
            "one Char per commit, control characters filtered"
        );
    }

    /// B-472/B-225 GTK evidence: the canvas installs its own bridged
    /// `IMMulticontext` and standard text controls bridge GTK's context; in
    /// both cases the context is discoverable through the widget's key
    /// controller, and a commit on it reaches the backend event queue.
    #[test]
    fn canvas_and_text_input_bridge_discovered_im_contexts() {
        use gtk::prelude::*;

        let mut backend = backend();
        let canvas = create(&mut backend, 63, WidgetKind::Canvas, None);
        let input = create(&mut backend, 64, WidgetKind::TextInput, None);

        let canvas_context = backend
            .widgets
            .get(&canvas)
            .and_then(|widget| find_text_control_im_context(widget.widget()))
            .expect("the canvas exposes a bridged IM context");
        canvas_context.emit_by_name::<()>("commit", &[&"canvas-commit"]);

        let input_context = backend
            .widgets
            .get(&input)
            .and_then(|widget| find_text_control_im_context(widget.widget()))
            .expect("the text input exposes a bridged IM context");
        input_context.emit_by_name::<()>("commit", &[&"input-commit"]);

        let seen: Vec<(WidgetId, String)> = events(&mut backend)
            .into_iter()
            .filter_map(|event| match event {
                UiEvent::Char { widget_id, text } => Some((widget_id, text)),
                _ => None,
            })
            .collect();
        assert!(
            seen.contains(&(canvas, "canvas-commit".to_owned())),
            "the canvas commit reaches the queue: {seen:?}"
        );
        assert!(
            seen.contains(&(input, "input-commit".to_owned())),
            "the text-input commit reaches the queue: {seen:?}"
        );
    }

    #[test]
    fn label_text_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 2, WidgetKind::Label, Some("Before"));
        backend.set_text(id, "After").unwrap();
        let NativeWidget::Label(label) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(label.label(), "After");
    }

    #[test]
    fn text_input_text_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 3, WidgetKind::TextInput, Some("Before"));
        backend.set_text(id, "After").unwrap();
        let NativeWidget::TextInput(entry) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(entry.text(), "After");
    }

    #[test]
    fn text_area_text_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 4, WidgetKind::TextArea, None);
        backend.set_text(id, "After").unwrap();
        let NativeWidget::TextArea(area) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let buffer = area.buffer();
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        assert_eq!(buffer.text(&start, &end, true), "After");
    }

    #[test]
    fn checkbox_checked_state_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 5, WidgetKind::Checkbox, Some("Check"));
        backend.set_checked(id, true).unwrap();
        let NativeWidget::Checkbox(check) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert!(check.is_active());
    }

    #[test]
    fn radio_checked_state_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 6, WidgetKind::RadioButton, Some("Radio"));
        backend.set_checked(id, true).unwrap();
        let NativeWidget::RadioButton(radio) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert!(radio.is_active());
    }

    #[test]
    fn slider_value_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 7, WidgetKind::Slider, None);
        backend.set_value(id, 37).unwrap();
        let NativeWidget::Slider(slider) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(slider.value(), 37.0);
    }

    #[test]
    fn spin_box_value_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 8, WidgetKind::SpinBox, None);
        backend.set_value(id, 42).unwrap();
        let NativeWidget::SpinBox(spin) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(spin.value(), 42.0);
    }

    #[test]
    fn progress_value_propagates_as_fraction() {
        let mut backend = backend();
        let id = create(&mut backend, 9, WidgetKind::ProgressBar, None);
        backend.set_value(id, 25).unwrap();
        let NativeWidget::ProgressBar(progress) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert!((progress.fraction() - 0.25).abs() < f64::EPSILON);
    }

    #[test]
    fn container_direction_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 10, WidgetKind::Container, None);
        backend
            .set_container_direction(id, ContainerDirection::Horizontal)
            .unwrap();
        let NativeWidget::Container(container) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(
            container.content.orientation(),
            gtk::Orientation::Horizontal
        );
    }

    /// B-411: GroupBox captions are updatable so the WYSIWYG preview can
    /// project GroupBox text portably (Win32/Cocoa already did).
    #[test]
    fn group_box_text_updates_frame_label() {
        use gtk::prelude::*;

        let mut backend = backend();
        let id = create(&mut backend, 44, WidgetKind::GroupBox, Some("Before"));
        backend.set_text(id, "After").unwrap();
        let NativeWidget::GroupBox(container) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let frame = container.label_frame.as_ref().expect("group box frame");
        assert_eq!(frame.label().as_deref(), Some("After"));
    }

    fn create_toolbar(
        backend: &mut GtkBackend,
        id: u64,
        items: Vec<ToolbarItem>,
        orientation: ToolbarOrientation,
    ) -> WidgetId {
        let mut spec = WidgetSpec::new(WidgetId(id), WidgetKind::Toolbar);
        spec.toolbar_items = items;
        spec.toolbar_orientation = orientation;
        backend.create_widget(&spec).unwrap();
        spec.id
    }

    fn toolbar_children(toolbar: &NativeToolbar) -> Vec<gtk::Widget> {
        use gtk::prelude::*;
        let mut children = Vec::new();
        let mut child = toolbar.root.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            children.push(widget);
        }
        children
    }

    /// B-435: the GTK lane composes the toolbar from native controls instead
    /// of refusing the kind, with the separator on the cross axis.
    #[test]
    fn toolbar_composes_buttons_and_separators() {
        let mut backend = backend();
        let items = vec![
            ToolbarItem::tool(ToolId(1), "New"),
            ToolbarItem::separator(),
            ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Bold").with_checkable()),
        ];
        let id = create_toolbar(&mut backend, 50, items, ToolbarOrientation::Vertical);
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(toolbar.root.orientation(), gtk::Orientation::Vertical);
        let children = toolbar_children(toolbar);
        assert_eq!(children.len(), 3);
        assert_eq!(
            children[0]
                .downcast_ref::<gtk::Button>()
                .and_then(|button| button.label())
                .as_deref(),
            Some("New")
        );
        assert!(
            children[0].downcast_ref::<gtk::ToggleButton>().is_none(),
            "plain tools are not toggles"
        );
        let separator = children[1]
            .downcast_ref::<gtk::Separator>()
            .expect("separator row");
        assert_eq!(separator.orientation(), gtk::Orientation::Horizontal);
        assert!(children[2].downcast_ref::<gtk::ToggleButton>().is_some());
    }

    /// B-435: clicks run through the shared rules — plain tools activate,
    /// radio members toggle with exclusivity reported per changed tool.
    #[test]
    fn toolbar_clicks_emit_shared_events() {
        use gtk::prelude::*;

        let mut backend = backend();
        let items = vec![
            ToolbarItem::tool(ToolId(1), "Run"),
            ToolbarItem::Tool(ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10))),
            ToolbarItem::Tool(ToolSpec::new(ToolId(11), "Right").with_radio_group(ToolId(10))),
        ];
        let id = create_toolbar(&mut backend, 51, items, ToolbarOrientation::Horizontal);
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let children = toolbar_children(toolbar);
        let buttons: Vec<&gtk::Button> = children
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::Button>())
            .collect();
        assert_eq!(buttons.len(), 3);

        buttons[0].emit_clicked();
        let queue: Vec<UiEvent> = backend.events.borrow().iter().cloned().collect();
        assert!(matches!(
            queue.last(),
            Some(UiEvent::ToolActivated { tool_id, .. }) if tool_id.0 == 1
        ));

        buttons[1].emit_clicked();
        buttons[2].emit_clicked();
        let queue: Vec<UiEvent> = backend.events.borrow().iter().cloned().collect();
        assert!(matches!(
            queue.get(queue.len() - 2),
            Some(UiEvent::ToolToggled {
                tool_id,
                checked: false,
                ..
            }) if tool_id.0 == 10
        ));
        assert!(matches!(
            queue.last(),
            Some(UiEvent::ToolToggled {
                tool_id,
                checked: true,
                ..
            }) if tool_id.0 == 11
        ));
    }

    /// B-435: rebuilds keep the orientation, vertical switching restyles the
    /// strip in place, and other kinds still report the typed error.
    #[test]
    fn toolbar_items_rebuild_and_orientation_switch() {
        let mut backend = backend();
        let id = create_toolbar(
            &mut backend,
            52,
            vec![ToolbarItem::tool(ToolId(1), "One")],
            ToolbarOrientation::Horizontal,
        );
        backend
            .set_toolbar_items(
                id,
                &[
                    ToolbarItem::tool(ToolId(2), "Two"),
                    ToolbarItem::separator(),
                ],
            )
            .unwrap();
        backend
            .set_toolbar_orientation(id, ToolbarOrientation::Vertical)
            .unwrap();

        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(toolbar.root.orientation(), gtk::Orientation::Vertical);
        let children = toolbar_children(toolbar);
        let labels: Vec<String> = children
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::Button>())
            .map(|button| button.label().map(|l| l.to_string()).unwrap_or_default())
            .collect();
        assert_eq!(labels, vec!["Two"]);
        let separator = children[1]
            .downcast_ref::<gtk::Separator>()
            .expect("separator row");
        assert_eq!(separator.orientation(), gtk::Orientation::Horizontal);

        let label = create(&mut backend, 53, WidgetKind::Label, Some("x"));
        assert!(matches!(
            backend.set_toolbar_items(label, &[]),
            Err(GuiError::UnsupportedWidget("set_toolbar_items"))
        ));
    }

    /// B-391: hover and right-click queue the shared event shapes; the GTK
    /// motion and click-gesture controllers cannot be emitted in-process, so
    /// the composition wires the same helpers the test drives here.
    #[test]
    fn toolbar_hover_and_context_queue_shared_events() {
        let mut backend = backend();
        let id = create_toolbar(
            &mut backend,
            54,
            vec![ToolbarItem::tool(ToolId(1), "New")],
            ToolbarOrientation::Horizontal,
        );
        backend.events.borrow_mut().clear();
        push_tool_hover(&backend.events, id, Some(ToolId(1)));
        push_tool_hover(&backend.events, id, None);
        push_tool_context(&backend.events, id, ToolId(1));
        let queue: Vec<UiEvent> = backend.events.borrow().iter().cloned().collect();
        assert!(matches!(
            queue.first(),
            Some(UiEvent::ToolHovered {
                widget_id,
                tool_id: Some(tool_id),
            }) if *widget_id == id && tool_id.0 == 1
        ));
        assert!(matches!(
            queue.get(1),
            Some(UiEvent::ToolHovered { tool_id: None, .. })
        ));
        assert!(matches!(
            queue.get(2),
            Some(UiEvent::ToolContext {
                widget_id,
                tool_id,
            }) if *widget_id == id && tool_id.0 == 1
        ));
    }

    /// B-391: display modes pick the icon/text presentation (with a text
    /// fallback when no icon is available), dropdown tools carry the chevron
    /// affordance, and the shared item state reaches the native controls.
    #[test]
    fn toolbar_display_modes_and_state_reach_the_controls() {
        use gtk::prelude::*;

        let mut backend = backend();
        let items = vec![
            ToolbarItem::Tool(ToolSpec::new(ToolId(1), "Save").with_icon(IconRole::Save)),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(2), "Copy")
                    .with_icon(IconRole::Copy)
                    .with_display(ToolDisplay::IconOnly),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(3), "Paste")
                    .with_icon(IconRole::Paste)
                    .with_display(ToolDisplay::TextOnly),
            ),
            ToolbarItem::Tool(ToolSpec::new(ToolId(4), "Layout").with_dropdown()),
            ToolbarItem::Tool(ToolSpec::new(ToolId(5), "Off").with_enabled(false)),
            ToolbarItem::Tool(ToolSpec::new(ToolId(6), "Hidden").with_visible(false)),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(7), "Bold")
                    .with_checkable()
                    .with_checked(true),
            ),
        ];
        let id = create_toolbar(&mut backend, 55, items, ToolbarOrientation::Horizontal);
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let children = toolbar_children(toolbar);
        assert_eq!(children.len(), 7);

        // IconAndText and IconOnly compose a child row (icon, optionally a
        // label); TextOnly ignores the icon and keeps the native label.
        let save = children[0].downcast_ref::<gtk::Button>().expect("button");
        assert!(save.label().is_none(), "icon+text composes a child row");
        assert!(save.child().is_some());
        let copy = children[1].downcast_ref::<gtk::Button>().expect("button");
        assert!(
            copy.label().is_none(),
            "icon-only keeps the label accessible"
        );
        assert!(copy.child().is_some());
        let paste = children[2].downcast_ref::<gtk::Button>().expect("button");
        assert_eq!(paste.label().as_deref(), Some("Paste"));
        assert!(
            paste
                .child()
                .and_then(|child| child.downcast::<gtk::Image>().ok())
                .is_none(),
            "text-only carries no icon"
        );

        // Dropdown tools keep the button click path and add the chevron.
        let layout = children[3].downcast_ref::<gtk::Button>().expect("button");
        assert!(
            layout.child().is_some(),
            "dropdown tools compose a chevron row"
        );

        // State: disabled, hidden, and checked reach the controls.
        assert!(!children[4].is_sensitive());
        assert!(!children[5].is_visible());
        let bold = children[6]
            .downcast_ref::<gtk::ToggleButton>()
            .expect("checkable tool is a toggle");
        assert!(bold.is_active());
    }

    /// B-383: the GTK lane enumerates real monitors with geometry, scale, and
    /// a stable connector-derived id, reports the changes through
    /// `DisplayChanged`, and never fabricates the GDK4-absent primary flag or
    /// work area.
    #[test]
    fn display_metrics_enumerate_monitors() {
        use gtk::gio::prelude::ListModelExt;

        let backend = backend();
        let displays = backend
            .displays()
            .expect("GTK enumerates monitors under an X11 session");
        assert!(!displays.is_empty(), "at least one monitor is connected");
        for display in &displays {
            assert!(display.bounds.width > 0 && display.bounds.height > 0);
            assert_eq!(
                display.work_area, display.bounds,
                "GDK4 has no work-area API: the lane mirrors the geometry"
            );
            assert!(display.scale_factor >= 1.0);
            assert!(!display.name.is_empty());
            assert!(
                !display.primary,
                "GDK4 has no primary flag: the lane never fabricates one"
            );
        }
        // Re-enumeration is stable: ids, order, and values do not change.
        assert_eq!(backend.displays().expect("second enumeration"), displays);
        assert_eq!(displays[0].id, display_id_from_name(&displays[0].name));

        let capabilities = backend.display_capabilities();
        assert!(capabilities.enumeration);
        assert!(capabilities.dpi_change_events);

        // The change bridge maps a monitor invalidation onto a fresh payload.
        backend.events.borrow_mut().clear();
        let monitor = gtk::gdk::Display::default()
            .and_then(|display| display.monitors().item(0))
            .and_then(|object| object.downcast::<gtk::gdk::Monitor>().ok())
            .expect("first monitor");
        monitor.emit_by_name::<()>("invalidate", &[]);
        let queue: Vec<UiEvent> = backend.events.borrow().iter().cloned().collect();
        assert!(matches!(
            queue.first(),
            Some(UiEvent::DisplayChanged { display }) if display.name == displays[0].name
        ));
    }

    /// B-400: `Ui::create_with_spec` applies creation-time state on the native
    /// lane (a vertical toolbar is a vertical box from the start), and a kind
    /// the backend refuses reports the typed error without registering
    /// anything.
    #[test]
    fn create_with_spec_applies_creation_time_state_and_fails_atomically() {
        let mut ui = crate::Ui::new(backend());

        let mut spec = WidgetSpec::new(WidgetId(999), WidgetKind::Toolbar);
        spec.toolbar_items = vec![
            ToolbarItem::tool(ToolId(1), "New"),
            ToolbarItem::separator(),
        ];
        spec.toolbar_orientation = ToolbarOrientation::Vertical;
        let toolbar = ui.create_with_spec(spec).expect("toolbar should create");
        assert_ne!(toolbar, WidgetId(999), "the registry stamps its own id");
        assert_eq!(ui.widget_count(), 1);
        let NativeWidget::Toolbar(native) = ui.backend().widgets.get(&toolbar).unwrap() else {
            panic!("toolbar widget")
        };
        assert_eq!(native.root.orientation(), gtk::Orientation::Vertical);
        assert_eq!(toolbar_children(native).len(), 2);

        // A refused kind is atomic: typed error, no widget registered.
        let refused = WidgetSpec::new(WidgetId(0), WidgetKind::FontDialog);
        assert!(matches!(
            ui.create_with_spec(refused),
            Err(GuiError::UnsupportedWidget("font_dialog"))
        ));
        assert_eq!(ui.widget_count(), 1);
        assert_eq!(
            ui.backend().widgets.len(),
            1,
            "the failed creation left no native widget behind"
        );
    }

    #[test]
    fn split_pane_direction_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 11, WidgetKind::SplitPane, None);
        backend
            .set_container_direction(id, ContainerDirection::Vertical)
            .unwrap();
        let NativeWidget::SplitPane(pane) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(pane.orientation(), gtk::Orientation::Vertical);
    }

    #[test]
    fn button_signal_emits_clicked() {
        let mut backend = backend();
        let id = create(&mut backend, 12, WidgetKind::Button, Some("Click"));
        let NativeWidget::Button(button) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        button.emit_clicked();
        assert!(events(&mut backend).iter().any(|event| matches!(
            event, UiEvent::Clicked { widget_id } if *widget_id == id
        )));
    }

    #[test]
    fn checkbox_signal_emits_toggled() {
        let mut backend = backend();
        let id = create(&mut backend, 13, WidgetKind::Checkbox, Some("Check"));
        let NativeWidget::Checkbox(check) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        check.set_active(true);
        assert!(events(&mut backend).iter().any(|event| matches!(
            event, UiEvent::Toggled { widget_id, checked } if *widget_id == id && *checked
        )));
    }

    #[test]
    fn text_input_signal_emits_text_changed() {
        let mut backend = backend();
        let id = create(&mut backend, 14, WidgetKind::TextInput, None);
        let NativeWidget::TextInput(entry) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        entry.set_text("typed");
        assert!(events(&mut backend).iter().any(|event| matches!(
            event, UiEvent::TextChanged { widget_id, text } if *widget_id == id && text == "typed"
        )));
    }

    #[test]
    fn theme_application_installs_provider() {
        let mut backend = backend();
        backend.set_theme(&Theme::light()).unwrap();
        assert!(backend.theme.is_some());
        assert!(backend.theme_provider.is_some());
    }

    #[test]
    fn invalid_setters_return_typed_errors() {
        let mut backend = backend();
        let id = create(&mut backend, 15, WidgetKind::Label, Some("Label"));
        assert!(matches!(
            backend.set_value(id, 1),
            Err(GuiError::UnsupportedWidget("set_value"))
        ));
        assert!(matches!(
            backend.set_checked(id, true),
            Err(GuiError::UnsupportedWidget("set_checked"))
        ));
    }

    /// B-500: AT-SPI announces the application node from the `GApplication`
    /// application-name; an unset name reports as "Unnamed".
    #[test]
    fn application_name_humanizes_the_app_id() {
        assert_eq!(
            application_display_name("NativeGuiRsAccess"),
            "Native Gui Rs Access"
        );
        assert_eq!(application_display_name("ngrs"), "ngrs");
        assert_eq!(
            application_display_name("com.native_gui_rs.app"),
            "com.native_gui_rs.app"
        );
    }

    /// B-500: AT-SPI announces the application node from the GLib program
    /// name; the backend never runs `g_application_run`, so it must set the
    /// name explicitly or the bus reports the app as "Unnamed".
    #[test]
    fn application_name_is_registered_for_at_spi() {
        let _backend = backend();
        let name = gtk::glib::prgname()
            .map(|name| name.to_string())
            .unwrap_or_default();
        assert!(
            !name.is_empty() && name != "Unnamed",
            "the accessibility bus must announce a real application name, got {name:?}"
        );
        assert_eq!(
            gtk::glib::application_name().map(|name| name.to_string()),
            Some(name),
            "both GLib name surfaces carry the same display name"
        );
    }

    /// B-499: GTK drawing areas (Canvas / VulkanCanvas) have no accessible
    /// implementation upstream, so the live setters report the typed
    /// capability error instead of silently no-op'ing - while every other
    /// kind keeps the working `Label`/`Description` path.
    #[test]
    fn canvas_accessibility_reports_typed_unsupported() {
        let mut backend = backend();
        let canvas = create(&mut backend, 90, WidgetKind::Canvas, None);
        let vulkan = create(&mut backend, 91, WidgetKind::VulkanCanvas, None);
        let label = create(&mut backend, 92, WidgetKind::Label, Some("Label"));

        assert!(matches!(
            backend.set_accessible_name(canvas, "Drawing canvas"),
            Err(GuiError::UnsupportedCapability(_))
        ));
        assert!(matches!(
            backend.set_accessible_description(canvas, "Sketch here"),
            Err(GuiError::UnsupportedCapability(_))
        ));
        assert!(matches!(
            backend.set_accessible_name(vulkan, "GPU canvas"),
            Err(GuiError::UnsupportedCapability(_))
        ));
        backend
            .set_accessible_name(label, "Greeting")
            .expect("labels are nameable");
        backend
            .set_accessible_description(label, "Says hello")
            .expect("labels carry descriptions");
    }

    /// B-351: the GTK `DatePicker` is a text entry with a calendar
    /// affordance (secondary icon plus a popover calendar), not a bare
    /// field - matching the roadmap mapping and the Win32/Cocoa pickers.
    #[test]
    fn date_picker_exposes_a_calendar_affordance() {
        let mut backend = backend();
        let id = create(&mut backend, 93, WidgetKind::DatePicker, None);
        let entry = match backend.widgets.get(&id) {
            Some(NativeWidget::DatePicker(entry)) => entry.clone(),
            _ => panic!("expected a DatePicker entry"),
        };

        assert_eq!(
            entry
                .icon_name(gtk::EntryIconPosition::Secondary)
                .as_deref(),
            Some("x-office-calendar"),
            "the entry must carry the calendar icon"
        );
        let popover = backend
            .date_picker_popovers
            .get(&id)
            .expect("the popover must be registered")
            .clone();
        assert!(
            popover.child().and_downcast::<gtk::Calendar>().is_some(),
            "the popover hosts the calendar"
        );
    }

    /// B-351: partial or impossible text never reports `DateChanged`; a
    /// complete, real date reports exactly once - the settled-value contract
    /// the native pickers follow.
    #[test]
    fn date_picker_reports_only_settled_valid_dates() {
        let mut backend = backend();
        let id = create(&mut backend, 94, WidgetKind::DatePicker, None);
        let entry = match backend.widgets.get(&id) {
            Some(NativeWidget::DatePicker(entry)) => entry.clone(),
            _ => panic!("expected a DatePicker entry"),
        };

        entry.set_text("2026-0");
        assert!(
            events(&mut backend).is_empty(),
            "partial keystrokes stay silent"
        );
        entry.set_text("2026-02-30");
        assert!(
            events(&mut backend).is_empty(),
            "impossible days stay silent"
        );
        entry.set_text("2024-02-29");
        assert_eq!(
            events(&mut backend),
            vec![UiEvent::DateChanged {
                widget_id: id,
                iso_date: "2024-02-29".to_owned(),
            }],
            "a real date reports once"
        );
    }

    /// B-351: picking a day in the popover calendar writes the ISO text into
    /// the entry and reports one `DateChanged` through the entry handler.
    #[test]
    fn date_picker_calendar_selection_writes_the_iso_value() {
        let mut backend = backend();
        let id = create(&mut backend, 95, WidgetKind::DatePicker, None);
        let entry = match backend.widgets.get(&id) {
            Some(NativeWidget::DatePicker(entry)) => entry.clone(),
            _ => panic!("expected a DatePicker entry"),
        };
        let calendar = backend
            .date_picker_popovers
            .get(&id)
            .expect("the popover must be registered")
            .child()
            .and_downcast::<gtk::Calendar>()
            .expect("the popover hosts the calendar");

        let date =
            gtk::glib::DateTime::new(&gtk::glib::TimeZone::utc(), 2026, 5, 4, 0, 0, 0.0).unwrap();
        calendar.select_day(&date);

        assert_eq!(entry.text(), "2026-05-04");
        assert_eq!(
            events(&mut backend),
            vec![UiEvent::DateChanged {
                widget_id: id,
                iso_date: "2026-05-04".to_owned(),
            }]
        );
    }

    /// Pumps the default main context for a while, so GTK can settle
    /// allocations and signals a `Ui`-driven scenario depends on.
    fn pump_context(iterations: usize) {
        let context = gtk::glib::MainContext::default();
        for _ in 0..iterations {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn ui_data_list(ui: &crate::Ui<GtkBackend>, list: WidgetId) -> gtk::ListBox {
        match ui.backend().widgets.get(&list) {
            Some(NativeWidget::DataList(list)) => list.clone(),
            _ => panic!("expected a DataList"),
        }
    }

    fn row_pointer(list: &gtk::ListBox, index: i32) -> usize {
        let row = list.row_at_index(index).expect("row exists");
        let ptr: *mut gtk::ffi::GtkListBoxRow = row.to_glib_none().0;
        ptr as usize
    }

    /// DX-009b (B-528): a keyed apply patches GTK rows in place - surviving
    /// keys keep their `ListBoxRow` widget, edited cells are rewritten, the
    /// native selection follows the selected key, and the shared classification
    /// matches Mock.
    #[test]
    fn keyed_apply_reuses_rows_and_preserves_selection() {
        let mut ui = crate::Ui::new(backend());
        let window = ui.create(WidgetKind::Window, Some("Keyed")).unwrap();
        let host = ui.create(WidgetKind::Container, None).unwrap();
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        ui.attach(window, host).unwrap();
        ui.attach(host, list).unwrap();

        let initial = vec![
            RowSet::new(1, &["one"]),
            RowSet::new(2, &["two"]),
            RowSet::new(3, &["three"]),
        ];
        let first = ui.set_rows_keyed(list, &initial).unwrap();
        assert_eq!(first.inserted, 3, "the first apply inserts every row");
        ui.set_selected_index(list, 1).unwrap();

        let list_box = ui_data_list(&ui, list);
        let row_one = row_pointer(&list_box, 0);
        let row_two = row_pointer(&list_box, 1);

        let next = vec![
            RowSet::new(2, &["two (edited)"]),
            RowSet::new(1, &["one"]),
            RowSet::new(4, &["four"]),
        ];
        let delta = ui.set_rows_keyed(list, &next).unwrap();
        assert_eq!(
            (delta.inserted, delta.updated, delta.removed, delta.moved),
            (1, 1, 1, 1),
            "the shared classification is unchanged by the native patch"
        );

        let list_box = ui_data_list(&ui, list);
        assert_eq!(
            row_pointer(&list_box, 0),
            row_two,
            "key 2 kept its row widget at its new index"
        );
        assert_eq!(
            row_pointer(&list_box, 1),
            row_one,
            "key 1 kept its row widget at its new index"
        );
        let label = list_box
            .row_at_index(0)
            .and_then(|row| list_row_label(&row))
            .expect("the reused row keeps a label");
        assert_eq!(label.text(), "two (edited)");
        assert_eq!(
            list_box
                .selected_rows()
                .iter()
                .map(|row| row.index())
                .collect::<Vec<i32>>(),
            vec![0],
            "the native selection followed key 2"
        );
    }

    /// DX-009b (B-528): the native clear drops the GTK selection without
    /// reporting it as a user action (the B-473 suppression contract holds
    /// for the keyed path too).
    #[test]
    fn native_clear_selection_is_silent() {
        let mut ui = crate::Ui::new(backend());
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        ui.set_data_list_items(list, &["one".to_owned(), "two".to_owned()])
            .unwrap();
        ui.set_selected_index(list, 1).unwrap();
        let list_box = ui_data_list(&ui, list);
        assert_eq!(list_box.selected_rows().len(), 1);

        ui.clear_selection(list).expect("native clear");
        assert!(
            list_box.selected_rows().is_empty(),
            "the native selection clears"
        );

        let mut seen = Vec::new();
        ui.dispatch_events(|event| seen.push(event))
            .expect("dispatch");
        assert!(
            !seen.iter().any(|event| matches!(
                event,
                UiEvent::SelectionChanged { widget_id, .. } if *widget_id == list
            )),
            "the clear stays silent: {seen:?}"
        );
    }

    /// DX-009b (B-528): the lane reports the scroll anchor, and a keyed apply
    /// re-anchors the captured key after rows move (the user's place stays
    /// under the viewport instead of jumping to the top).
    #[test]
    fn keyed_apply_re_anchors_the_scroll_anchor() {
        let mut ui = crate::Ui::new(backend());
        let window = ui.create(WidgetKind::Window, Some("Anchor")).unwrap();
        let host = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_scroll(host, true, false).unwrap();
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        ui.attach(window, host).unwrap();
        ui.attach(host, list).unwrap();

        let texts: Vec<String> = (0..30).map(|index| format!("row {index}")).collect();
        let rows: Vec<RowSet> = texts
            .iter()
            .enumerate()
            .map(|(index, text)| RowSet::new(index as u64, &[text.as_str()]))
            .collect();
        ui.set_rows_keyed(list, &rows).unwrap();
        ui.show(window).unwrap();
        pump_context(80);
        assert_eq!(
            ui.visible_anchor(list).unwrap(),
            Some(0),
            "the mapped list anchors at the first row"
        );

        ui.backend_mut().scroll_to_row(list, 5).unwrap();
        pump_context(10);
        assert_eq!(
            ui.visible_anchor(list).unwrap(),
            Some(5),
            "scroll_to_row moves the viewport"
        );

        let mut updated = vec![RowSet::new(100, &["inserted"])];
        updated.extend(rows.iter().cloned());
        ui.set_rows_keyed(list, &updated).unwrap();
        pump_context(10);
        assert_eq!(
            ui.visible_anchor(list).unwrap(),
            Some(6),
            "the anchor key followed its row through the insert"
        );
    }

    /// DX-009b (B-528): the lane reports its keyed-row capabilities.
    #[test]
    fn keyed_row_capabilities_report_the_gtk_surface() {
        let mut ui = crate::Ui::new(backend());
        let host = ui.create(WidgetKind::Container, None).unwrap();
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        let tree = ui.create(WidgetKind::TreeView, None).unwrap();
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.attach(host, list).unwrap();
        ui.attach(host, tree).unwrap();
        ui.attach(host, grid).unwrap();

        assert_eq!(
            ui.keyed_row_capabilities(list).unwrap(),
            KeyedRowCapabilities {
                keyed_apply: true,
                clear_selection: true,
                scroll_anchor: true,
            }
        );
        assert_eq!(
            ui.keyed_row_capabilities(tree).unwrap(),
            KeyedRowCapabilities {
                keyed_apply: false,
                clear_selection: true,
                scroll_anchor: true,
            }
        );
        assert_eq!(
            ui.keyed_row_capabilities(grid).unwrap(),
            KeyedRowCapabilities {
                keyed_apply: true,
                clear_selection: false,
                scroll_anchor: true,
            }
        );
    }

    /// B-481: the GTK `AlertDialog` placeholder carries a per-level accent and
    /// swaps it when the shared level changes.
    #[test]
    fn alert_dialog_placeholder_reports_severity_classes() {
        fn classes(backend: &GtkBackend, id: WidgetId) -> Vec<String> {
            backend
                .widgets
                .get(&id)
                .map(|widget| {
                    widget
                        .widget()
                        .css_classes()
                        .into_iter()
                        .map(|class| class.to_string())
                        .collect()
                })
                .expect("widget exists")
        }

        let mut backend = backend();
        let mut info = WidgetSpec::new(WidgetId(1), WidgetKind::AlertDialog);
        info.text = Some("Info".to_owned());
        info.alert_level = Some(AlertLevel::Info);
        backend.create_widget(&info).expect("info alert creates");

        let mut error = WidgetSpec::new(WidgetId(2), WidgetKind::AlertDialog);
        error.text = Some("Error".to_owned());
        error.alert_level = Some(AlertLevel::Error);
        backend.create_widget(&error).expect("error alert creates");

        let info_classes = classes(&backend, WidgetId(1));
        assert!(
            info_classes.contains(&"ngrs-alert-info".to_owned()),
            "creation applies the level class: {info_classes:?}"
        );
        assert!(!info_classes.contains(&"ngrs-alert-error".to_owned()));
        assert!(classes(&backend, WidgetId(2)).contains(&"ngrs-alert-error".to_owned()));

        backend
            .set_alert_level(WidgetId(1), AlertLevel::Warning)
            .expect("level switches");
        let after = classes(&backend, WidgetId(1));
        assert!(
            after.contains(&"ngrs-alert-warning".to_owned()),
            "the new class is applied: {after:?}"
        );
        assert!(
            !after.contains(&"ngrs-alert-info".to_owned()),
            "the old class is removed: {after:?}"
        );
    }

    /// CAP-027 (B-278): checking an item converts its action to a stateful
    /// one under the same name, swaps state on request, reports a user
    /// activation as `MenuItemToggled`, and unchecks radio peers.
    #[test]
    fn menu_item_checked_state_converts_actions_and_reports_user_toggles() {
        use gtk::prelude::*;

        let mut backend = backend();
        let menu = MenuId(1);
        let grid = MenuItemId(1);
        let rulers = MenuItemId(2);
        backend.create_menu(menu).unwrap();
        backend
            .create_menu_item(menu, grid, "Show grid", None)
            .unwrap();
        backend
            .create_menu_item(menu, rulers, "Show rulers", None)
            .unwrap();

        fn action_for(
            backend: &GtkBackend,
            menu: MenuId,
            item: MenuItemId,
        ) -> gtk::gio::SimpleAction {
            backend
                .app
                .lookup_action(&menu_action_id(menu, item))
                .and_then(|action| action.downcast::<gtk::gio::SimpleAction>().ok())
                .expect("menu action exists")
        }
        fn state_of(backend: &GtkBackend, menu: MenuId, item: MenuItemId) -> Option<bool> {
            action_for(backend, menu, item)
                .state()
                .and_then(|state| state.get::<bool>())
        }

        // A plain row starts stateless: without a checked write it keeps its
        // unmarked appearance.
        assert_eq!(state_of(&backend, menu, grid), None);

        backend.set_menu_item_checked(grid, true, false).unwrap();
        assert_eq!(state_of(&backend, menu, grid), Some(true));
        backend.set_menu_item_checked(grid, false, false).unwrap();
        assert_eq!(state_of(&backend, menu, grid), Some(false));
        // Programmatic sets are silent.
        assert!(events(&mut backend).is_empty());

        // A user activation arrives as `change-state` and reports one toggled
        // event; with radio membership it also unchecks the peers through
        // their native actions.
        backend.set_menu_item_checked(grid, true, false).unwrap();
        backend.declare_menu_radio_group(&[grid, rulers]).unwrap();
        backend.set_menu_item_checked(rulers, true, true).unwrap();
        assert_eq!(state_of(&backend, menu, grid), Some(true));

        action_for(&backend, menu, rulers).change_state(&false.to_variant());
        assert_eq!(
            events(&mut backend),
            vec![UiEvent::MenuItemToggled {
                menu_id: menu,
                item_id: rulers,
                checked: false,
            }]
        );
        assert_eq!(state_of(&backend, menu, rulers), Some(false));
        assert_eq!(state_of(&backend, menu, grid), Some(true));

        // Switching the radio row on clears the peer that held the check.
        action_for(&backend, menu, rulers).change_state(&true.to_variant());
        assert_eq!(
            events(&mut backend),
            vec![UiEvent::MenuItemToggled {
                menu_id: menu,
                item_id: rulers,
                checked: true,
            }]
        );
        assert_eq!(state_of(&backend, menu, rulers), Some(true));
        assert_eq!(state_of(&backend, menu, grid), Some(false));
    }
}

/// ADV-002b (B-359): typed default for the GTK lane.
///
/// The substrate spike proves the pattern in Mock and on Win32; GTK carries
/// an honest capability default until its lane verifies real hosting, so a
/// request against GTK never silently pretends to work. The arm uses no GTK
/// APIs, so it compiles for the Linux CI lane from any host.
#[cfg(feature = "property-grid")]
impl crate::advanced::PropertyGridBackend for GtkBackend {
    fn property_grid_capabilities(&self) -> crate::advanced::PropertyGridCapabilities {
        crate::advanced::PropertyGridCapabilities {
            supported: false,
            portable: false,
            engine: None,
            native_editors: false,
            virtualization: false,
        }
    }

    fn bind_property_model(
        &mut self,
        host: crate::WidgetId,
        _model: &crate::properties::PropertyModel,
    ) -> crate::error::GuiResult<()> {
        let _ = host;
        Err(crate::error::GuiError::UnsupportedCapability(
            "property_grid_gtk_pending".to_owned(),
        ))
    }

    fn set_property_value(
        &mut self,
        host: crate::WidgetId,
        _id: crate::properties::PropertyId,
        _value: &crate::properties::PropertyValue,
    ) -> crate::error::GuiResult<()> {
        let _ = host;
        Err(crate::error::GuiError::UnsupportedCapability(
            "property_grid_gtk_pending".to_owned(),
        ))
    }

    fn refresh_property_grid(&mut self, host: crate::WidgetId) -> crate::error::GuiResult<()> {
        let _ = host;
        Err(crate::error::GuiError::UnsupportedCapability(
            "property_grid_gtk_pending".to_owned(),
        ))
    }
}
