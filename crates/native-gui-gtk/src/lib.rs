#![cfg(target_os = "linux")]

mod drop_paths;
mod startup;
#[cfg(feature = "webview")]
mod webview;
mod wrap_layout;

pub use startup::{init, requested_renderer, set_renderer, GtkRenderer, KEEP_ENV, RENDERER_ENV};

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
#[cfg(feature = "widgets-canvas")]
use std::os::raw::{c_int, c_uint, c_ulong, c_void};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use gtk4 as gtk;
use wrap_layout::WrapLayout;

use native_gui_core::artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
use native_gui_core::drag::{
    DragCapabilities, DragPayload, DragPayloadKind, DragSessionId, DragSourceOptions,
    DragTargetOptions, DropCancelReason, DropEffect,
};
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use native_gui_core::timer::{TimerCapabilities, TimerId, TimerSpec, TimerStopPolicy};
use native_gui_core::toolbar::{self, ToolDisplay, ToolId, ToolbarItem, ToolbarOrientation};
use native_gui_core::widgets::RowOp;
use native_gui_core::windowing::{
    ShowEffect, Stacking, WindowCapabilities, WindowOptions, WindowRole, WindowShape,
};
use native_gui_core::VulkanCanvasHandle;
use native_gui_core::{
    AccessibleNotification, AlertLevel, Backend, CanvasScene, CanvasSurface, Color,
    ColorDialogData, ColumnSpec, ContainerDirection, ContainerWrap, FileChooserMode,
    FontDialogData, GpuSurfaceCapabilities, ImageFit, LabelAlignment, LabelWrap, MenuId,
    MenuItemId, TrayIconId, TrayIconSpec, UiEvent, WidgetId, WidgetKind, WidgetProperty,
    WidgetSpec,
};
#[cfg(feature = "widgets-canvas")]
use native_gui_core::{CanvasPrimitive, CanvasRect};
#[cfg(feature = "widgets-pickers")]
use native_gui_core::{FontDescriptor, FontWeight, Rgba};

/// Largest raster edge the cairo X11 image backend accepts:
/// probed on the wave host, `32767` rasterizes and `32768` reports
/// `InvalidSize`.
#[cfg(feature = "widgets-canvas")]
const CAIRO_MAX_RASTER_EDGE: u32 = 32767;

/// Validates a canvas surface against the GTK lane's raster limits and
/// returns the `(width, height, stride)` triple cairo needs.
///
/// Two failure modes are mapped to a typed error *before* any draw callback
/// touches cairo: cairo refuses image edges above [`CAIRO_MAX_RASTER_EDGE`],
/// and the cairo-rs bindings panic on widths above `i32::MAX` and on buffers
/// that cannot cover `stride * height`. A panic raised inside a GTK draw
/// callback is not recoverable, so the entry points refuse instead.
#[cfg(feature = "widgets-canvas")]
fn canvas_surface_raster_geometry(surface: &CanvasSurface) -> GuiResult<(i32, i32, i32)> {
    let width = surface.width();
    let height = surface.height();
    if width == 0 || height == 0 || width > CAIRO_MAX_RASTER_EDGE || height > CAIRO_MAX_RASTER_EDGE
    {
        return Err(GuiError::Backend(format!(
            "canvas surface {width}x{height} exceeds the GTK lane's {CAIRO_MAX_RASTER_EDGE}-px raster limit"
        )));
    }
    // Bounded by the limit check above, so both conversions fit and the RGBA8
    // stride stays inside `i32`.
    Ok((width as i32, height as i32, width as i32 * 4))
}

/// Draws a `CanvasSurface` at the canvas origin, premultiplying
/// into cairo's native-endian `ARgb32` layout.
#[cfg(feature = "widgets-canvas")]
fn draw_canvas_surface(ctx: &gtk::cairo::Context, surface: &CanvasSurface) {
    let Ok((width, height, stride)) = canvas_surface_raster_geometry(surface) else {
        // Un-rasterizable surfaces are refused at the entry points
        // (`create_widget`/`set_canvas_surface`); a draw callback cannot
        // report errors, so replay nothing.
        return;
    };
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

/// Parses an ISO `YYYY-MM-DD` date into its parts, mirroring the Win32
/// backend's parser (`windows_win32.rs::parse_iso_date`) so both lanes
/// accept the same input for `set_date_value`.
#[cfg(feature = "widgets-pickers")]
fn parse_iso_date(iso_date: &str) -> Option<(i32, u32, u32)> {
    let mut parts = iso_date.split('-');
    let year = parts.next()?.trim().parse::<i32>().ok()?;
    let month = parts.next()?.trim().parse::<u32>().ok()?;
    let day = parts.next()?.trim().parse::<u32>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

/// Formats a calendar's selected day as the shared ISO `YYYY-MM-DD` string.
#[cfg(feature = "widgets-pickers")]
fn iso_date_from_calendar(calendar: &gtk::Calendar) -> String {
    let date = calendar.date();
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        date.month(),
        date.day_of_month()
    )
}

#[cfg(feature = "widgets-pickers")]
fn gtk_datetime_from_calendar_date(
    date: native_gui_core::widgets::CalendarDate,
) -> GuiResult<gtk::glib::DateTime> {
    if !date.is_valid() {
        return Err(GuiError::Backend(format!(
            "Invalid calendar date: {}-{}-{}",
            date.year, date.month, date.day
        )));
    }
    gtk::glib::DateTime::new(
        &gtk::glib::TimeZone::local(),
        date.year,
        date.month as i32,
        date.day as i32,
        0,
        0,
        0.0,
    )
    .map_err(|_| GuiError::UnsupportedCapability("calendar_date_range".to_owned()))
}

/// Maps a GDK monitor to the portable display metrics.
///
/// GDK exposes no persistent monitor id, so the ordinal (1-based) is used as
/// the session identifier, and the monitor containing the desktop origin is
/// the primary (X11's primary region starts at the origin). The gtk4-rs 0.11
/// bindings do not expose `gdk_monitor_get_workarea`, so the work area is
/// reported as the full geometry instead of inventing reserved space.
fn display_info_for_monitor(
    monitor: &gtk::gdk::Monitor,
    index: usize,
) -> native_gui_core::DisplayInfo {
    let geometry = monitor.geometry();
    let bounds = native_gui_core::DisplayRect::new(
        geometry.x(),
        geometry.y(),
        geometry.width(),
        geometry.height(),
    );
    let name = monitor
        .connector()
        .filter(|connector| !connector.is_empty())
        .or_else(|| monitor.model())
        .map(|name| name.to_string())
        .unwrap_or_else(|| format!("Monitor {}", index + 1));
    native_gui_core::DisplayInfo::new(
        (index + 1) as u32,
        &name,
        bounds,
        bounds,
        f64::from(monitor.scale_factor()),
        bounds.contains(0, 0),
    )
}

/// Metrics for the monitor a surface currently sits on, used by the DPI
/// bridge to re-report a window's display after a monitor move.
fn display_info_for_surface(surface: &gtk::gdk::Surface) -> Option<native_gui_core::DisplayInfo> {
    use gtk::gio::prelude::ListModelExt;

    let display = surface.display();
    let monitor = display.monitor_at_surface(surface)?;
    let monitors = display.monitors();
    for index in 0..monitors.n_items() {
        if let Some(candidate) = monitors
            .item(index)
            .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())
        {
            if candidate == monitor {
                return Some(display_info_for_monitor(&monitor, index as usize));
            }
        }
    }
    Some(display_info_for_monitor(&monitor, 0))
}

/// Installs the DPI bridge on a window's surface: GDK raises
/// `notify::scale-factor` when the window moves to a monitor with a
/// different scale, so the bridge re-reports the window's display as
/// `UiEvent::DisplayChanged` (the Win32 `WM_DPICHANGED` analogue). The weak
/// reference keeps the signal handler from forming an ownership cycle with
/// the surface.
fn install_display_bridge(events: &Rc<RefCell<VecDeque<UiEvent>>>, surface: &gtk::gdk::Surface) {
    let weak_surface = surface.downgrade();
    let events = Rc::clone(events);
    surface.connect_scale_factor_notify(move |_| {
        let Some(surface) = weak_surface.upgrade() else {
            return;
        };
        if let Some(display) = display_info_for_surface(&surface) {
            events
                .borrow_mut()
                .push_back(UiEvent::DisplayChanged { display });
        }
    });
}

/// Renders the canvas content through cairo using the shared scene model.
/// The backend does not invent a white background or editor grid; it only
/// paints the app-owned `CanvasSurface` and the stored `CanvasScene`.
#[cfg(feature = "widgets-canvas")]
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
                // `pos` is the top-left of the text box (the Win32, Cocoa
                // and TUI contract); cairo draws from the baseline, so move
                // down by the font ascent. Without it the r6b ER cards
                // printed their titles above the middle of the header bar.
                let ascent = ctx
                    .font_extents()
                    .map(|extents| extents.ascent())
                    .unwrap_or(*size as f64 * 0.8);
                ctx.move_to(pos.0 as f64, pos.1 as f64 + ascent);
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

/// Maps the portable 0..=100 `split_ratio` percentage onto the pixel
/// position `GtkPaned` expects for an allocated extent.
#[cfg(feature = "widgets-containers")]
/// Keeps a `GtkPaned` sash outside a child's minimum so a later
/// `set_min_size` (the SQLite ER diagram widening the left pane) cannot
/// leave the child wider than its allocation and overflow off the start
/// edge.
fn honor_paned_child_minimum(child: &gtk::Widget) {
    let Some(parent) = child.parent() else {
        return;
    };
    let Ok(paned) = parent.downcast::<gtk::Paned>() else {
        return;
    };
    let horizontal = paned.orientation() == gtk::Orientation::Horizontal;
    let min = if horizontal {
        child.width_request()
    } else {
        child.height_request()
    };
    if min <= 0 {
        return;
    }
    let is_start = paned.start_child().is_some_and(|start| start == *child);
    if is_start {
        paned.set_shrink_start_child(false);
    } else if paned.end_child().is_some_and(|end| end == *child) {
        paned.set_shrink_end_child(false);
    } else {
        return;
    }
    let extent = if horizontal {
        paned.width()
    } else {
        paned.height()
    };
    if extent <= 0 {
        return;
    }
    if is_start {
        let end_min = paned
            .end_child()
            .map(|end| paned_child_request(&paned, &end))
            .unwrap_or(0);
        paned.set_position(clamp_split_position(paned.position(), extent, min, end_min));
    } else {
        let start_min = paned
            .start_child()
            .map(|start| paned_child_request(&paned, &start))
            .unwrap_or(0);
        paned.set_position(clamp_split_position(
            paned.position(),
            extent,
            start_min,
            min,
        ));
    }
}

#[cfg(feature = "widgets-containers")]
fn split_position(ratio_percent: i32, extent: i32) -> i32 {
    (i64::from(extent) * i64::from(ratio_percent) / 100) as i32
}

/// Minimum size request of a paned child along the sash axis.
#[cfg(feature = "widgets-containers")]
fn paned_child_request(paned: &gtk::Paned, child: &gtk::Widget) -> i32 {
    if paned.orientation() == gtk::Orientation::Horizontal {
        child.width_request()
    } else {
        child.height_request()
    }
    .max(0)
}

/// Clamps a divider position so both children keep their minimums when the
/// allocation is large enough, and never sits on the far edge (a first-frame
/// extent with only the start minimum honored used to collapse the end pane).
#[cfg(feature = "widgets-containers")]
fn clamp_split_position(desired: i32, extent: i32, start_min: i32, end_min: i32) -> i32 {
    if extent <= 0 {
        return 0;
    }
    let max_pos = (extent - end_min.max(0))
        .max(0)
        .min(extent.saturating_sub(1));
    let min_pos = start_min.max(0).min(max_pos);
    desired.max(min_pos).min(max_pos)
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

/// Pointer enter/leave over a tool queues `ToolHovered`
/// (the tool id on enter, `None` on leave), matching the Win32 lane's
/// `TBN_HOTITEMCHANGE` bridge.
fn emit_tool_hover(
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    widget_id: WidgetId,
    tool_id: Option<ToolId>,
) {
    events
        .borrow_mut()
        .push_back(UiEvent::ToolHovered { widget_id, tool_id });
}

/// A right-click on a tool queues `ToolContext`; the
/// application composes the menu — the same contract Win32's context bridge
/// and Mock's injection follow.
fn emit_tool_context(
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    widget_id: WidgetId,
    tool_id: ToolId,
) {
    events
        .borrow_mut()
        .push_back(UiEvent::ToolContext { widget_id, tool_id });
}

fn apply_accessibility(widget: &gtk::Widget, spec: &WidgetSpec) {
    if let Some(name) = spec.accessibility.name.as_deref() {
        set_accessible_label(widget, name);
    }
    if let Some(description) = spec.accessibility.description.as_deref() {
        widget.update_property(&[gtk::accessible::Property::Description(description)]);
    }
}

/// Makes `name` the accessible name screen readers see over AT-SPI.
///
/// `GtkButton` and `GtkCheckButton` point a `labelled-by` relation at their
/// caption label whenever their label is set, and GTK ranks that relation
/// above the `label` property. Left alone, the relation silently replaces an
/// explicit name with the caption, and once a composed child (icon plus
/// caption, or icon only) replaces the caption label, the relation points at a
/// detached label and the name reads as empty. Clearing the relation first
/// lets the `label` property decide the name.
fn set_accessible_label(widget: &impl IsA<gtk::Accessible>, name: &str) {
    widget.reset_relation(gtk::AccessibleRelation::LabelledBy);
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
}

/// Sets whether a text field tells screen readers it opens a popup.
///
/// `GtkEntry` claims a popup for every entry, so Orca reads each plain text
/// field as "opens popup". The claim is kept only while a completion list
/// is attached, which is the one popup the field can open.
#[cfg_attr(not(feature = "widgets-text"), allow(dead_code))]
fn set_entry_has_popup(entry: &gtk::Entry, has_popup: bool) {
    entry.update_property(&[gtk::accessible::Property::HasPopup(has_popup)]);
}

/// The name a list row announces: its non-empty cells, joined with ", ".
/// GTK does not name a `GtkListBoxRow` from its content, so without this every
/// row reads as an unnamed list item.
fn list_row_accessible_name(cells: &[String]) -> String {
    cells
        .iter()
        .map(|cell| cell.trim())
        .filter(|cell| !cell.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg_attr(
    not(any(feature = "widgets-data", feature = "widgets-choice")),
    allow(dead_code)
)]
fn name_list_row(row: &gtk::ListBoxRow, cells: &[String]) {
    row.update_property(
        &[gtk::accessible::Property::Label(&list_row_accessible_name(
            cells,
        ))],
    );
}

/// AT-SPI action exposed on checkboxes, as `<group>.<action>`.
pub const CHECKBOX_ACCESSIBLE_ACTION: &str = "checkbox.toggle";
/// AT-SPI actions exposed on sliders, as `<group>.<action>`.
pub const SLIDER_ACCESSIBLE_ACTIONS: [&str; 2] = ["slider.increment", "slider.decrement"];

/// GTK 4.14 only serves the AT-SPI action interface from fixed tables for
/// `GtkButton`, `GtkSwitch`, `GtkExpander` and the entries; every other widget
/// lists the actions in its own action muxer. `GtkCheckButton` is not a
/// `GtkButton` subclass in GTK 4 and `GtkScale` installs no actions, so both
/// expose an empty action list unless an action group is inserted on them.
#[cfg_attr(not(feature = "widgets-choice"), allow(dead_code))]
fn install_checkbox_accessible_actions(check: &gtk::CheckButton) {
    let group = gtk::gio::SimpleActionGroup::new();
    let toggle = gtk::gio::SimpleAction::new("toggle", None);
    let weak = check.downgrade();
    toggle.connect_activate(move |_, _| {
        if let Some(check) = weak.upgrade() {
            if check.is_sensitive() {
                check.set_active(!check.is_active());
            }
        }
    });
    group.add_action(&toggle);
    check.insert_action_group("checkbox", Some(&group));
}

#[cfg_attr(not(feature = "widgets-range"), allow(dead_code))]
fn install_slider_accessible_actions(slider: &gtk::Scale) {
    let group = gtk::gio::SimpleActionGroup::new();
    for (name, direction) in [("increment", 1.0), ("decrement", -1.0)] {
        let action = gtk::gio::SimpleAction::new(name, None);
        let weak = slider.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(slider) = weak.upgrade() {
                if slider.is_sensitive() {
                    let adjustment = slider.adjustment();
                    let step = adjustment.step_increment().max(1.0);
                    slider.set_value(adjustment.value() + direction * step);
                }
            }
        });
        group.add_action(&action);
    }
    slider.insert_action_group("slider", Some(&group));
}

/// Seeds the GLib program name from the executable name when nothing set it.
fn seed_program_name() {
    if gtk::glib::prgname().is_some() {
        return;
    }
    let name = std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|stem| !stem.is_empty());
    if let Some(name) = name {
        gtk::glib::set_prgname(Some(name.as_str()));
    }
}

/// Names the application after the first titled window when the program has
/// not named it. `g_get_application_name` falls back to the program name, so
/// an unchanged fallback means nothing set it; GLib warns on a second call, so
/// this runs at most once per process.
fn seed_application_name(title: &str) {
    static SEEDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let title = title.trim();
    if title.is_empty() {
        return;
    }
    let unset = match (gtk::glib::application_name(), gtk::glib::prgname()) {
        (None, _) => true,
        (Some(name), Some(program)) => name == program,
        (Some(_), None) => false,
    };
    if unset && !SEEDED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        gtk::glib::set_application_name(title);
    }
}

fn announce_accessibility_update(widget: &gtk::Widget, message: &str) {
    let mut announcer = widget.clone();
    while let Some(parent) = announcer.parent() {
        announcer = parent;
    }
    if !accessibility_announcements_supported(&announcer) {
        return;
    }
    announcer.announce(message, gtk::AccessibleAnnouncementPriority::Medium);
}

/// Returns whether `gtk_accessible_announce` is safe to call on `widget`.
///
/// With `GTK_A11Y=none` the widget has no AT context at all, so the safe
/// `AccessibleExt::at_context` wrapper panics on its non-null assertion. When
/// no AT-SPI bus is reachable (headless CI, minimal desktops), GTK falls back
/// to `GtkTestATContext`, which leaves the `announce` vfunc unset; GTK 4.18
/// calls it unconditionally and the process crashes with SIGSEGV. Announcing
/// is best-effort, so both cases skip it.
fn accessibility_announcements_supported(widget: &gtk::Widget) -> bool {
    use gtk::glib::translate::from_glib_full;

    let accessible = widget.upcast_ref::<gtk::Accessible>();
    // SAFETY: `accessible` is a live GtkAccessible borrowed for the call; gtk_accessible_get_at_context returns a new (transfer full) reference or NULL, and from_glib_full takes ownership of that reference exactly once.
    let context: Option<gtk::ATContext> = unsafe {
        from_glib_full(gtk::ffi::gtk_accessible_get_at_context(
            accessible.to_glib_none().0,
        ))
    };
    context.is_some_and(|context| context.type_().name() != "GtkTestATContext")
}

#[cfg(feature = "widgets-range")]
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

#[cfg(feature = "widgets-choice")]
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

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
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

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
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

/// Column bookkeeping for one `ListView`.
///
/// The lane composes columns inside the shipped `gtk::ListBox` row contract
/// (one row per record, so selection/activation/drag indexes are data-row
/// indexes), one `gtk::SizeGroup` per column so the header and every row's
/// cell share the column's width.
struct NativeListColumns {
    columns: Vec<ColumnSpec>,
    groups: Vec<gtk::SizeGroup>,
}

/// Attaches the row drop target a list row needs when the widget accepts
/// drops: the hit-tested target index is the row's position in the list box.
fn wire_row_drop_target(
    content: &impl IsA<gtk::Widget>,
    drop: Option<&(Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
) {
    let Some((events, target_widget)) = drop else {
        return;
    };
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
            .and_then(|content| content.parent())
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
    content.add_controller(drop_target);
}

const ROW_ICON_NAME_PREFIX: &str = "ng-row-icon-";

fn row_icon_widget(role: IconRole, mode: ThemeMode) -> gtk::Image {
    let image = toolbar_icon_image(role, mode).unwrap_or_else(|_| gtk::Image::new());
    image.set_pixel_size(16);
    image.set_widget_name(&format!("{ROW_ICON_NAME_PREFIX}{}", role.as_str()));
    image
}

fn row_content_icon_tag(content: &gtk::Widget) -> Option<String> {
    if let Some(image) = content.downcast_ref::<gtk::Image>() {
        return image
            .widget_name()
            .as_str()
            .strip_prefix(ROW_ICON_NAME_PREFIX)
            .map(str::to_owned);
    }
    if let Some(cell_box) = content.downcast_ref::<gtk::Box>() {
        let mut child = cell_box.first_child();
        while let Some(candidate) = child {
            if let Some(found) = row_content_icon_tag(&candidate) {
                return Some(found);
            }
            child = candidate.next_sibling();
        }
    }
    None
}

/// Builds one row's content: the shipped single label (optionally with leading
/// ArtProvider icon), or a columned horizontal cell box joining the column size
/// groups.
fn new_row_content(
    cells: &[String],
    columns: &[ColumnSpec],
    groups: &[gtk::SizeGroup],
    drop: Option<&(Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
    row_icon: Option<IconRole>,
    mode: ThemeMode,
) -> gtk::Widget {
    if columns.is_empty() {
        let text = cells.first().map(String::as_str).unwrap_or_default();
        if let Some(role) = row_icon {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let image = row_icon_widget(role, mode);
            let label = gtk::Label::new(Some(text));
            label.set_xalign(0.0);
            label.set_hexpand(true);
            row_box.append(&image);
            row_box.append(&label);
            wire_row_drop_target(&row_box, drop);
            return row_box.upcast();
        }
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        wire_row_drop_target(&label, drop);
        return label.upcast();
    }

    let cell_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    for (index, column) in columns.iter().enumerate() {
        let text = cells.get(index).map(String::as_str).unwrap_or_default();
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        if index == 0 {
            if let Some(role) = row_icon {
                let lead_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let image = row_icon_widget(role, mode);
                lead_box.append(&image);
                lead_box.append(&label);
                if let Some(width) = column.width {
                    lead_box.set_width_request(width);
                }
                if let Some(group) = groups.get(index) {
                    group.add_widget(&lead_box);
                }
                cell_box.append(&lead_box);
                continue;
            }
        }
        if let Some(width) = column.width {
            label.set_width_request(width);
        }
        if let Some(group) = groups.get(index) {
            group.add_widget(&label);
        }
        cell_box.append(&label);
    }
    wire_row_drop_target(&cell_box, drop);
    cell_box.upcast()
}

/// Removes cell widgets from column size groups when a row or header is destroyed.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn remove_row_from_groups(content: &gtk::Widget, groups: &[gtk::SizeGroup]) {
    if let Some(cell_box) = content.downcast_ref::<gtk::Box>() {
        let mut child = cell_box.first_child();
        let mut index = 0usize;
        while let Some(candidate) = child {
            let next = candidate.next_sibling();
            if let Some(group) = groups.get(index) {
                group.remove_widget(&candidate);
            }
            index += 1;
            child = next;
        }
    }
}

fn collect_row_labels(content: &gtk::Widget, out: &mut Vec<gtk::Label>) {
    if let Some(label) = content.downcast_ref::<gtk::Label>() {
        out.push(label.clone());
        return;
    }
    if let Some(cell_box) = content.downcast_ref::<gtk::Box>() {
        let mut child = cell_box.first_child();
        while let Some(candidate) = child {
            collect_row_labels(&candidate, out);
            child = candidate.next_sibling();
        }
    }
}

/// The cell texts one row content currently renders: a single cell
/// for the shipped label rows, one per label for columned cell boxes.
fn row_content_cells(content: &gtk::Widget) -> Vec<String> {
    let mut labels = Vec::new();
    collect_row_labels(content, &mut labels);
    labels
        .into_iter()
        .map(|label| label.text().to_string())
        .collect()
}

/// The cell texts every row of the list currently renders, in order.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn row_contents(list: &gtk::ListBox) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = list.first_child();
    while let Some(child) = row {
        row = child.next_sibling();
        let Some(list_row) = child.downcast_ref::<gtk::ListBoxRow>() else {
            continue;
        };
        let cells = list_row
            .child()
            .map(|content| row_content_cells(&content))
            .unwrap_or_default();
        rows.push(cells);
    }
    rows
}

/// Rewrites a row content's cells in place when both layout and row icon match;
/// returns `false` when the row has to be re-composed instead.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn update_row_cells_in_place(
    content: &gtk::Widget,
    cells: &[String],
    row_icon: Option<IconRole>,
) -> bool {
    let current_icon = row_content_icon_tag(content);
    let desired_icon = row_icon.map(|role| role.as_str().to_owned());
    if current_icon != desired_icon {
        return false;
    }
    if let Some(label) = content.downcast_ref::<gtk::Label>() {
        if let Some(text) = cells.first().filter(|_| cells.len() == 1) {
            label.set_text(text);
            return true;
        }
        return false;
    }
    if content.is::<gtk::Box>() {
        let mut labels = Vec::new();
        collect_row_labels(content, &mut labels);
        if labels.len() != cells.len() {
            return false;
        }
        for (label, cell) in labels.iter().zip(cells) {
            label.set_text(cell);
        }
        return true;
    }
    false
}

/// Builds the column header strip: one label per column, joined to the same
/// size groups as the cells so titles share the column widths.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn column_header_strip(columns: &[ColumnSpec], groups: &[gtk::SizeGroup]) -> gtk::Box {
    let strip = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    strip.add_css_class("heading");
    for (index, column) in columns.iter().enumerate() {
        let label = gtk::Label::new(Some(&column.title));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.add_css_class("heading");
        if let Some(width) = column.width {
            label.set_width_request(width);
        }
        if let Some(group) = groups.get(index) {
            group.add_widget(&label);
        }
        strip.append(&label);
    }
    strip
}

/// Installs the list's header function: GTK displays row headers
/// above the first row, keeping column headers aligned with row cells via
/// column SizeGroups without leaking widgets on reorder or row moves.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn install_list_header_func(
    list: &gtk::ListBox,
    columns: Vec<ColumnSpec>,
    groups: Vec<gtk::SizeGroup>,
) {
    let cols = columns;
    let grps = groups;
    list.set_header_func(move |row, before| {
        if before.is_none() && !cols.is_empty() {
            if row.header().is_none() {
                row.set_header(Some(&column_header_strip(&cols, &grps)));
            }
        } else if let Some(old_header) = row.header() {
            remove_row_from_groups(&old_header, &grps);
            row.set_header(None::<&gtk::Widget>);
        }
    });
}

/// Rebuilds or invalidates column headers after row mutations.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn update_list_headers(list: &gtk::ListBox, _columns: &[ColumnSpec], _groups: &[gtk::SizeGroup]) {
    list.invalidate_headers();
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn set_data_list_widget_items(
    list: &gtk::ListBox,
    items: &[String],
    icons: &[Option<IconRole>],
    mode: ThemeMode,
    drop: Option<(Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    for (index, item) in items.iter().enumerate() {
        let row_icon = icons.get(index).copied().flatten();
        let content = new_row_content(
            std::slice::from_ref(item),
            &[],
            &[],
            drop.as_ref(),
            row_icon,
            mode,
        );
        list.append(&content);
        if let Some(row) = list.row_at_index(index as i32) {
            name_list_row(&row, std::slice::from_ref(item));
        }
    }
}

/// How a list's rows are built: its column model and size groups, the
/// row drop target, per-row icons, and the theme the cells are styled for.
#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
struct RowLayout<'a> {
    columns: &'a [ColumnSpec],
    groups: &'a [gtk::SizeGroup],
    drop: Option<&'a (Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
    icons: &'a [Option<IconRole>],
    mode: ThemeMode,
}

/// Splices row cell vectors into the list's existing rows.
///
/// Keyed applies route through the plain population setter, so the lane
/// splices instead of rebuilding: the longest common prefix and suffix stay
/// untouched, the changed middle is rewritten in place (one reused row
/// widget per position - the `updated`/`moved` case; a cell-count change
/// recomposes just that row), and only the surplus tail of that run is
/// inserted or removed. Rebuilding would drop every row widget, and with
/// them the native selection and the scroll metrics the anchor capability
/// observes.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn splice_list_rows(
    list: &gtk::ListBox,
    previous: &[Vec<String>],
    rows: &[Vec<String>],
    layout: &RowLayout<'_>,
) {
    let RowLayout {
        columns,
        groups,
        drop,
        icons,
        mode,
    } = *layout;
    let mut existing_icons = Vec::new();
    let mut probe = list.first_child();
    while let Some(child) = probe {
        probe = child.next_sibling();
        if let Some(list_row) = child.downcast_ref::<gtk::ListBoxRow>() {
            existing_icons.push(list_row.child().and_then(|c| row_content_icon_tag(&c)));
        }
    }
    let desired_tags: Vec<Option<String>> = (0..rows.len())
        .map(|idx| {
            icons
                .get(idx)
                .copied()
                .flatten()
                .map(|r| r.as_str().to_owned())
        })
        .collect();
    let prefix = previous
        .iter()
        .zip(rows.iter())
        .enumerate()
        .take_while(|(idx, (old, new))| {
            old == new && existing_icons.get(*idx) == desired_tags.get(*idx)
        })
        .count();
    let suffix = previous[prefix..]
        .iter()
        .rev()
        .zip(rows[prefix..].iter().rev())
        .enumerate()
        .take_while(|(rev_i, (old, new))| {
            let old_idx = previous.len() - 1 - rev_i;
            let new_idx = rows.len() - 1 - rev_i;
            old == new && existing_icons.get(old_idx) == desired_tags.get(new_idx)
        })
        .count();
    let old_middle = previous.len() - prefix - suffix;
    let new_middle = rows.len() - prefix - suffix;
    let reused = old_middle.min(new_middle);

    let mut row = list.row_at_index(prefix as i32);
    for offset in 0..reused {
        let Some(current) = row else { break };
        let row_icon = icons.get(prefix + offset).copied().flatten();
        if let Some(content) = current.child() {
            if !update_row_cells_in_place(&content, &rows[prefix + offset], row_icon) {
                remove_row_from_groups(&content, groups);
                let replacement = new_row_content(
                    &rows[prefix + offset],
                    columns,
                    groups,
                    drop,
                    row_icon,
                    mode,
                );
                current.set_child(Some(&replacement));
            }
        }
        name_list_row(&current, &rows[prefix + offset]);
        row = current
            .next_sibling()
            .and_then(|next| next.downcast::<gtk::ListBoxRow>().ok());
    }

    if new_middle > old_middle {
        for (offset, cells) in rows[prefix + reused..prefix + new_middle]
            .iter()
            .enumerate()
        {
            let row_idx = prefix + reused + offset;
            let row_icon = icons.get(row_idx).copied().flatten();
            list.insert(
                &new_row_content(cells, columns, groups, drop, row_icon, mode),
                row_idx as i32,
            );
            if let Some(inserted) = list.row_at_index(row_idx as i32) {
                name_list_row(&inserted, cells);
            }
        }
    } else if old_middle > new_middle {
        // Drop the surplus run from the old middle; each removal shifts the
        // following rows down, so the same index serves every removal.
        for _ in 0..(old_middle - new_middle) {
            if let Some(surplus) = list.row_at_index((prefix + reused) as i32) {
                if let Some(header) = surplus.header() {
                    remove_row_from_groups(&header, groups);
                }
                if let Some(content) = surplus.child() {
                    remove_row_from_groups(&content, groups);
                }
                surplus.set_header(None::<&gtk::Widget>);
                list.remove(&surplus);
            }
        }
    }
}

/// Applies incremental row operations to a `GtkListBox`.
///
/// Updates cell contents in place where possible, inserts/removes individual
/// row widgets incrementally, moves existing `GtkListBoxRow` widgets, and
/// reorders without destroying the list or dropping selection state.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn apply_row_ops_to_list_box(
    list: &gtk::ListBox,
    ops: &[RowOp],
    columns: &[ColumnSpec],
    groups: &[gtk::SizeGroup],
    drop: Option<&(Rc<RefCell<VecDeque<UiEvent>>>, WidgetId)>,
    icons: &[Option<IconRole>],
    mode: ThemeMode,
) {
    for op in ops {
        match op {
            RowOp::Insert { index, row } => {
                let text = row.text();
                let cells: &[String] = if columns.is_empty() {
                    std::slice::from_ref(&text)
                } else {
                    row.cells.as_slice()
                };
                let row_icon = icons.get(*index).copied().flatten();
                let content = new_row_content(cells, columns, groups, drop, row_icon, mode);
                list.insert(&content, *index as i32);
                if let Some(inserted) = list.row_at_index(*index as i32) {
                    name_list_row(&inserted, cells);
                }
            }
            RowOp::Update { index, row } => {
                if let Some(list_row) = list.row_at_index(*index as i32) {
                    if let Some(content) = list_row.child() {
                        let text = row.text();
                        let cells: &[String] = if columns.is_empty() {
                            std::slice::from_ref(&text)
                        } else {
                            row.cells.as_slice()
                        };
                        let row_icon = icons.get(*index).copied().flatten();
                        if !update_row_cells_in_place(&content, cells, row_icon) {
                            remove_row_from_groups(&content, groups);
                            let replacement =
                                new_row_content(cells, columns, groups, drop, row_icon, mode);
                            list_row.set_child(Some(&replacement));
                        }
                        name_list_row(&list_row, cells);
                    }
                }
            }
            RowOp::Remove { index, .. } => {
                if let Some(list_row) = list.row_at_index(*index as i32) {
                    if let Some(header) = list_row.header() {
                        remove_row_from_groups(&header, groups);
                    }
                    if let Some(content) = list_row.child() {
                        remove_row_from_groups(&content, groups);
                    }
                    list.remove(&list_row);
                }
            }
            RowOp::Move {
                from_index,
                to_index,
                ..
            } => {
                if *from_index != *to_index {
                    if let Some(list_row) = list.row_at_index(*from_index as i32) {
                        list.remove(&list_row);
                        list.insert(&list_row, *to_index as i32);
                    }
                }
            }
            RowOp::Reorder { order } => {
                let mut current_rows = Vec::new();
                let mut child = list.first_child();
                while let Some(c) = child {
                    child = c.next_sibling();
                    if let Ok(r) = c.downcast::<gtk::ListBoxRow>() {
                        current_rows.push(r);
                    }
                }
                if order.len() == current_rows.len() {
                    for r in &current_rows {
                        list.remove(r);
                    }
                    for (new_pos, &old_idx) in order.iter().enumerate() {
                        if let Some(r) = current_rows.get(old_idx) {
                            list.insert(r, new_pos as i32);
                        }
                    }
                }
            }
        }
    }
    if !columns.is_empty() {
        update_list_headers(list, columns, groups);
    }
}

/// The nearest `GtkScrolledWindow` ancestor of `widget`, if any:
/// the scroll state the anchor capability observes and drives.
fn scrolled_ancestor(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
    let mut current = widget.parent();
    while let Some(parent) = current {
        if let Some(scroller) = parent.downcast_ref::<gtk::ScrolledWindow>() {
            return Some(scroller.clone());
        }
        current = parent.parent();
    }
    None
}

/// Maps a list's scrolled ancestor to the topmost visible row.
///
/// `compute_bounds` reports positions in rendered viewport space (the scroll
/// translation is already applied), so the anchor is the first row whose
/// bottom edge is still inside the viewport. `None` when the list has no
/// scrolled ancestor to observe (the shared model then skips re-anchoring
/// instead of guessing) or when it has no rows.
fn list_visible_anchor(list: &gtk::ListBox) -> Option<usize> {
    let scroller = scrolled_ancestor(list.upcast_ref())?;
    // Half a pixel of slack so the row sitting exactly at the viewport edge
    // - the row a re-anchor just scrolled to - counts as visible.
    let slack = 0.5;
    let mut row = list.first_child();
    let mut index = 0usize;
    while let Some(child) = row {
        row = child.next_sibling();
        if !child.is::<gtk::ListBoxRow>() {
            // The list's child list also carries row headers; they
            // are not rows and must not shift the anchor index.
            continue;
        }
        let bottom = child
            .compute_bounds(&scroller)
            .map(|rect| f64::from(rect.y()) + f64::from(rect.height()));
        if bottom.is_some_and(|bottom| bottom > slack) {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn list_rows_end_visible(list: &gtk::ListBox) -> Option<bool> {
    let scroller = scrolled_ancestor(list.upcast_ref())?;
    let mut child = list.first_child();
    let mut last_row = None;
    while let Some(row) = child {
        child = row.next_sibling();
        if row.is::<gtk::ListBoxRow>() {
            last_row = Some(row);
        }
    }
    let Some(last_row) = last_row else {
        return Some(false);
    };
    let bounds = last_row.compute_bounds(&scroller)?;
    let viewport_height = scroller.height() as f32;
    Some(bounds.y() < viewport_height && bounds.y() + bounds.height() > 0.0)
}

/// Scrolls a list's scrolled ancestor so `index` is its topmost visible row,
/// clamped to the adjustment's legal range.
///
/// Wait for the rendered frame: an idle can precede layout and still observe
/// the old adjustment range after a row write. The row's rendered position is
/// converted to a target value by adding the current scroll offset.
fn scroll_list_to_row(list: &gtk::ListBox, index: usize) {
    let Some(clock) = list.frame_clock() else {
        return;
    };
    let list = list.clone();
    let handler = Rc::new(RefCell::new(None));
    let pending = Rc::clone(&handler);
    *handler.borrow_mut() = Some(clock.connect_after_paint(move |clock| {
        if let Some(handler) = pending.borrow_mut().take() {
            clock.disconnect(handler);
        }
        scroll_list_to_row_now(&list, index);
    }));
    clock.request_phase(gtk::gdk::FrameClockPhase::AFTER_PAINT);
}

fn scroll_list_to_row_now(list: &gtk::ListBox, index: usize) {
    let Some(scroller) = scrolled_ancestor(list.upcast_ref()) else {
        return;
    };
    let Some(row) = list.row_at_index(index as i32) else {
        return;
    };
    let Some(bounds) = row.compute_bounds(&scroller) else {
        return;
    };
    let adjustment = scroller.vadjustment();
    let max = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
    let target = adjustment.value() + f64::from(bounds.y());
    adjustment.set_value(target.clamp(adjustment.lower(), max));
}

/// Row height of the grid's cairo layout; the anchor math divides by it.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
const DATA_GRID_ROW_HEIGHT: f64 = 24.0;

/// Topmost visible grid row from the scrolled ancestor's position.
///
/// `compute_bounds` reports the grid's position in rendered viewport space,
/// so the first visible row is the offset of the viewport top inside the
/// grid divided by the row height.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn grid_visible_anchor(grid: &NativeDataGrid) -> Option<usize> {
    let scroller = scrolled_ancestor(grid.area.upcast_ref())?;
    let row_count = grid
        .model
        .borrow()
        .as_ref()
        .map(|model| model.row_count())
        .unwrap_or(0);
    if row_count == 0 {
        return None;
    }
    let top = grid
        .area
        .compute_bounds(&scroller)
        .map(|rect| f64::from(rect.y()))
        .unwrap_or(0.0);
    let offset = (-top).max(0.0);
    Some(((offset / DATA_GRID_ROW_HEIGHT).floor() as usize).min(row_count - 1))
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn grid_rows_end_visible(grid: &NativeDataGrid) -> Option<bool> {
    let scroller = scrolled_ancestor(grid.area.upcast_ref())?;
    let row_count = grid
        .model
        .borrow()
        .as_ref()
        .map(|model| model.row_count())
        .unwrap_or(0);
    if row_count == 0 {
        return Some(false);
    }
    let bounds = grid.area.compute_bounds(&scroller)?;
    // Extents in f64 - `row_count as f32` loses integer precision past
    // 2^24 and the `bounds.y() + huge` sum absorbs the offset term; the f64
    // product stays exact below 2^53 and cannot wrap.
    let top = f64::from(bounds.y());
    let last_row_bottom = top + row_count as f64 * DATA_GRID_ROW_HEIGHT;
    let viewport_height = f64::from(scroller.height());
    Some(top < viewport_height && last_row_bottom > 0.0)
}

/// Scrolls a grid's scrolled ancestor so `index` is its topmost visible row,
/// clamped to the adjustment's legal range; deferred to the next
/// idle for the same post-relayout reason as the list scroll.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn scroll_grid_to_row(grid: &NativeDataGrid, index: usize) {
    let area = grid.area.clone();
    gtk::glib::idle_add_local_once(move || {
        let Some(scroller) = scrolled_ancestor(area.upcast_ref()) else {
            return;
        };
        let top = area
            .compute_bounds(&scroller)
            .map(|rect| f64::from(rect.y()))
            .unwrap_or(0.0);
        let adjustment = scroller.vadjustment();
        let max = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
        // Rendered top converted back to the value space, then the row offset.
        let target = adjustment.value() + top + index as f64 * DATA_GRID_ROW_HEIGHT;
        adjustment.set_value(target.clamp(adjustment.lower(), max));
    });
}

/// Wires a `GtkListBox`'s selection signals into the shared event queue.
///
/// GTK selects the first focusable row when the list gains keyboard
/// focus, and `select_row` echoes programmatic changes; neither is a user
/// choice, so only selection changes that a pointer or key press preceded
/// are reported (matching the Mock/Win32 silent `set_selected_index`
/// contract). Capture-phase controllers arm the gate before GTK's own
/// handlers run, so click selection and arrow-key navigation keep
/// reporting; the gate is consumed by the next selection and cleared when
/// focus leaves the list. The multiple-selection signal consumes the
/// same gate, so `set_selected_indices` (which selects through the native
/// widget) no longer echoes `MultiSelectionChanged` while a user's
/// multi-select still reports; the echo counter covers any notification a
/// backend write raises synchronously.
#[cfg_attr(
    not(any(feature = "widgets-data", feature = "widgets-choice")),
    allow(dead_code)
)]
fn wire_list_box_selection(
    list: &gtk::ListBox,
    widget_id: WidgetId,
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    echo_suppression: &Rc<Cell<usize>>,
) {
    let user_choice = Rc::new(Cell::new(false));

    let press_gate = Rc::clone(&user_choice);
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(move |_, _, _, _| press_gate.set(true));
    list.add_controller(click);

    let key_gate = Rc::clone(&user_choice);
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, _, _, _| {
        key_gate.set(true);
        gtk::glib::Propagation::Proceed
    });
    list.add_controller(keys);

    let focus_gate = Rc::clone(&user_choice);
    let focus = gtk::EventControllerFocus::new();
    focus.connect_leave(move |_| focus_gate.set(false));
    list.add_controller(focus);

    let selection_events = Rc::clone(events);
    let row_gate = Rc::clone(&user_choice);
    let row_echo = Rc::clone(echo_suppression);
    list.connect_row_selected(move |_, row| {
        if row_echo.get() > 0 || !row_gate.replace(false) {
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

    let multi_events = Rc::clone(events);
    let multi_gate = Rc::clone(&user_choice);
    let multi_echo = Rc::clone(echo_suppression);
    list.connect_selected_rows_changed(move |list| {
        if list.selection_mode() != gtk::SelectionMode::Multiple {
            return;
        }
        // A suppressed write (or a selection change no user
        // interaction preceded) is not user intent and stays silent.
        if multi_echo.get() > 0 || !multi_gate.replace(false) {
            return;
        }
        let indices: Vec<usize> = list
            .selected_rows()
            .iter()
            .map(|row| row.index() as usize)
            .collect();
        multi_events
            .borrow_mut()
            .push_back(UiEvent::MultiSelectionChanged { widget_id, indices });
    });

    // Win32/Cocoa parity: a single click selects, a double click (or Enter)
    // activates. GtkListBox would otherwise activate on every single click.
    list.set_activate_on_single_click(false);
    let activated_events = Rc::clone(events);
    list.connect_row_activated(move |_, row| {
        let index = row.index();
        activated_events.borrow_mut().push_back(UiEvent::Activated {
            widget_id,
            index: (index >= 0).then_some(index as usize),
        });
    });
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

/// Number of `ListBoxRow` children: the append position for a drop below
/// the last row.
fn list_row_count(list: &gtk::ListBox) -> usize {
    let mut count = 0;
    let mut child = list.first_child();
    while let Some(widget) = child {
        if widget.is::<gtk::ListBoxRow>() {
            count += 1;
        }
        child = widget.next_sibling();
    }
    count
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

fn map_gtk_key_token(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    match lower.as_str() {
        "enter" | "return" => Some("Return".to_owned()),
        "esc" | "escape" => Some("Escape".to_owned()),
        "tab" => Some("Tab".to_owned()),
        "space" => Some("space".to_owned()),
        "del" | "delete" => Some("Delete".to_owned()),
        "up" => Some("Up".to_owned()),
        "down" => Some("Down".to_owned()),
        "left" => Some("Left".to_owned()),
        "right" => Some("Right".to_owned()),
        "home" => Some("Home".to_owned()),
        "end" => Some("End".to_owned()),
        "pageup" | "page_up" => Some("Page_Up".to_owned()),
        "pagedown" | "page_down" => Some("Page_Down".to_owned()),
        "insert" | "ins" => Some("Insert".to_owned()),
        "backspace" => Some("BackSpace".to_owned()),
        "plus" => Some("plus".to_owned()),
        "minus" => Some("minus".to_owned()),
        "equal" | "equals" => Some("equal".to_owned()),
        "grave" => Some("grave".to_owned()),
        "asciitilde" | "tilde" => Some("asciitilde".to_owned()),
        "backslash" => Some("backslash".to_owned()),
        "slash" => Some("slash".to_owned()),
        "semicolon" => Some("semicolon".to_owned()),
        "apostrophe" | "quote" => Some("apostrophe".to_owned()),
        "comma" => Some("comma".to_owned()),
        "period" | "dot" => Some("period".to_owned()),
        // Map bare punctuation characters to GDK key names so
        // `gtk_accelerator_parse` does not reject them.
        "`" => Some("grave".to_owned()),
        "~" => Some("asciitilde".to_owned()),
        "-" => Some("minus".to_owned()),
        "=" => Some("equal".to_owned()),
        "+" => Some("plus".to_owned()),
        "[" => Some("bracketleft".to_owned()),
        "]" => Some("bracketright".to_owned()),
        "\\" => Some("backslash".to_owned()),
        ";" => Some("semicolon".to_owned()),
        "'" => Some("apostrophe".to_owned()),
        "," => Some("comma".to_owned()),
        "." => Some("period".to_owned()),
        "/" => Some("slash".to_owned()),
        "!" => Some("exclam".to_owned()),
        "@" => Some("at".to_owned()),
        "#" => Some("numbersign".to_owned()),
        "$" => Some("dollar".to_owned()),
        "%" => Some("percent".to_owned()),
        "^" => Some("asciicircum".to_owned()),
        "&" => Some("ampersand".to_owned()),
        "*" => Some("asterisk".to_owned()),
        "(" => Some("parenleft".to_owned()),
        ")" => Some("parenright".to_owned()),
        "_" => Some("underscore".to_owned()),
        "{" => Some("braceleft".to_owned()),
        "}" => Some("braceright".to_owned()),
        "|" => Some("bar".to_owned()),
        ":" => Some("colon".to_owned()),
        "\"" => Some("quotedbl".to_owned()),
        "<" => Some("less".to_owned()),
        ">" => Some("greater".to_owned()),
        "?" => Some("question".to_owned()),
        _ if token.len() == 1 => {
            let ch = token.chars().next()?;
            if ch.is_ascii_alphanumeric() {
                Some(token.to_ascii_uppercase())
            } else {
                None
            }
        }
        _ => {
            let upper = token.to_ascii_uppercase();
            let number = upper.strip_prefix('F')?;
            let value = number.parse::<u8>().ok()?;
            if (1..=24).contains(&value) {
                Some(upper)
            } else {
                None
            }
        }
    }
}

fn to_gtk_accelerator(shortcut: &str) -> Option<String> {
    let trimmed = shortcut.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut primary = false;
    let mut shift = false;
    let mut alt = false;
    let mut key: Option<String> = None;

    let (modifier_tokens, key_token): (Vec<&str>, Option<&str>) = if trimmed == "+" {
        (Vec::new(), Some("+"))
    } else if let Some(before) = trimmed.strip_suffix('+') {
        let before = before.trim_end();
        let stripped = before.strip_suffix('+').unwrap_or(before);
        (
            stripped
                .split('+')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .collect(),
            Some("+"),
        )
    } else {
        let mut tokens: Vec<&str> = trimmed
            .split('+')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .collect();
        let last = tokens.pop();
        (tokens, last)
    };

    for token in modifier_tokens {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => primary = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            other => {
                if key.is_none() {
                    key = map_gtk_key_token(other);
                } else {
                    return None;
                }
            }
        }
    }

    if let Some(kt) = key_token {
        if key.is_none() {
            match kt.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" => primary = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                _ => key = map_gtk_key_token(kt),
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
/// The keyboard precedence contract resolves accelerators before the widget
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

#[cfg(feature = "widgets-containers")]
fn gtk_alert_title(level: AlertLevel) -> &'static str {
    match level {
        AlertLevel::Info => "Information",
        AlertLevel::Warning => "Warning",
        AlertLevel::Error => "Error",
    }
}

fn css_class_for_widget(widget_id: WidgetId) -> String {
    format!("native-gui-bg-{}", widget_id.0)
}

fn apply_widget_background_color(
    native: &NativeWidget,
    widget_id: WidgetId,
    color: Color,
    bg_providers: &mut HashMap<WidgetId, gtk::CssProvider>,
) -> GuiResult<()> {
    let widget = native.widget();
    let class = css_class_for_widget(widget_id);
    // Leaf controls paint their direct children too (a button's inner label
    // box, an entry's text node). Containers must not: once a positioned
    // child exists, their content box is stacked as an overlay *above* the
    // positioned layer, and an opaque fill there hides every nested child.
    let selector = if native.as_container().is_some() {
        format!(".{class}")
    } else {
        // List rows stay transparent so the theme's `row:selected`
        // highlight is not painted over by the list's own fill.
        format!(".{class}, .{class} > *:not(row)")
    };
    let fg_clause = if native.as_container().is_none() {
        let lum = (color.r as f32 * 0.299 + color.g as f32 * 0.587 + color.b as f32 * 0.114) as u8;
        if lum < 128 {
            " color: #f8fafc;"
        } else {
            " color: #0f172a;"
        }
    } else {
        ""
    };
    let css = format!(
        "{selector} {{ background-color: rgb({r}, {g}, {b}); background-image: none;{fg_clause} }}",
        r = color.r,
        g = color.g,
        b = color.b,
    );

    // Reload existing provider in place to prevent accumulating CSS
    // providers on GdkDisplay when background color is updated repeatedly.
    if let Some(provider) = bg_providers.get(&widget_id) {
        provider.load_from_string(&css);
        widget.add_css_class(&class);
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = native {
            area.view.add_css_class(&class);
        }
        return Ok(());
    }

    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);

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
    #[cfg(feature = "widgets-text")]
    if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = native {
        area.view.add_css_class(&class);
    }
    bg_providers.insert(widget_id, provider);
    Ok(())
}

/// Applies a container's uniform content inset as a per-widget CSS
/// padding rule (GTK boxes have no padding property of their own).
fn apply_widget_padding(
    widget: &gtk::Widget,
    widget_id: WidgetId,
    padding: i32,
    padding_providers: &mut HashMap<WidgetId, gtk::CssProvider>,
) -> GuiResult<()> {
    let class = format!("native-gui-pad-{}", widget_id.0);
    let css = format!(".{class} {{ padding: {}px; }}", padding.max(0));

    // Reload existing provider in place to prevent accumulating CSS
    // providers on GdkDisplay when padding is updated repeatedly.
    if let Some(provider) = padding_providers.get(&widget_id) {
        provider.load_from_string(&css);
        widget.add_css_class(&class);
        return Ok(());
    }

    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);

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
    padding_providers.insert(widget_id, provider);
    Ok(())
}

/// Formats a shared-model color as a GTK CSS `rgb()` value.
fn rgb(color: Color) -> String {
    format!("rgb({}, {}, {})", color.r, color.g, color.b)
}

/// Resolves the GTK light/dark preference: the explicit
/// `gtk-application-prefer-dark-theme` flag wins, otherwise a `-dark` theme
/// name counts as dark.
fn is_high_contrast_from_settings(settings: &gtk::Settings) -> bool {
    if let Some(name) = settings.gtk_theme_name() {
        let lower = name.to_lowercase();
        if lower.contains("highcontrast") || lower.contains("high-contrast") {
            return true;
        }
    }
    false
}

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

fn is_missing_icon_paintable(paintable: &gtk::IconPaintable) -> bool {
    paintable.icon_name().as_deref().is_some_and(|name| {
        matches!(
            name.to_str(),
            Some("image-missing" | "image-missing-symbolic")
        )
    })
}

/// Returns true only when `theme` backs `name` with a real file/resource icon
/// rather than GTK's faint `image-missing` / `image-missing-symbolic` fallback.
fn theme_has_usable_icon(theme: &gtk::IconTheme, name: &str, pixels: u32) -> bool {
    if !theme.has_icon(name) {
        return false;
    }
    let paintable = theme.lookup_icon(
        name,
        &[],
        pixels as i32,
        1,
        gtk::TextDirection::None,
        gtk::IconLookupFlags::empty(),
    );
    !is_missing_icon_paintable(&paintable) && paintable.file().is_some()
}

/// Ordered freedesktop icon candidates for `role`.
///
/// `Preferences` prefers `emblem-system` (the gear icon on Adwaita and
/// freedesktop themes) before `preferences-system` (which Adwaita renders as a
/// wrench and screwdriver, and minimal themes omit).
fn gtk_icon_candidates<'a>(
    role: IconRole,
    symbolic: &'a str,
    prefer_symbolic: bool,
) -> Vec<&'a str> {
    match role {
        IconRole::ThemeToggle => {
            if prefer_symbolic {
                vec![
                    "weather-clear-night-symbolic",
                    "weather-clear-night",
                    symbolic,
                    role.xdg_name(),
                ]
            } else {
                vec![
                    "weather-clear-night-symbolic",
                    "weather-clear-night",
                    role.xdg_name(),
                    symbolic,
                ]
            }
        }
        IconRole::Preferences => {
            if prefer_symbolic {
                vec![
                    "emblem-system-symbolic",
                    "emblem-system",
                    symbolic,
                    role.xdg_name(),
                ]
            } else {
                vec![
                    "emblem-system-symbolic",
                    "emblem-system",
                    role.xdg_name(),
                    symbolic,
                ]
            }
        }
        _ => {
            if prefer_symbolic {
                vec![symbolic, role.xdg_name()]
            } else {
                vec![role.xdg_name(), symbolic]
            }
        }
    }
}

/// Resolves one icon name to a file-backed theme hit.
///
/// GTK answers a missing name with an `image-missing` fallback paintable, so
/// a hit is only accepted when the paintable's name is not the missing
/// placeholder and the theme backs it with a file.
fn theme_icon_path(theme: &gtk::IconTheme, name: &str, pixels: u32) -> Option<std::path::PathBuf> {
    use gtk::gio::prelude::FileExt;

    let paintable = theme.lookup_icon(
        name,
        &[],
        pixels as i32,
        1,
        gtk::TextDirection::None,
        gtk::IconLookupFlags::empty(),
    );
    if is_missing_icon_paintable(&paintable) {
        return None;
    }
    paintable.file().and_then(|file| file.path())
}

/// Converts a gdk-pixbuf into the shared straight-alpha RGBA contract,
/// scaling to the requested edge while preserving the aspect ratio.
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

    native_gui_core::artprov::resample_rgba_centered(&rgba, width, height, requested)
}

/// Provider CSS for a resolved theme: token colors, typography
/// through `font-size`, and spacing through padding rules (plus utility
/// classes for the remaining scale steps the built-in controls do not use).
fn theme_css(theme: &Theme) -> String {
    let colors = theme.colors;
    let typography = theme.typography;
    let spacing = theme.spacing;
    format!(
        concat!(
            "window, window.background {{ background-color: {background}; color: {text}; font-size: {body}pt; padding: {xs}px; }}\n",
            "entry, spinbutton, textview, columnview {{ background-color: {surface}; color: {text}; border-color: {border}; padding: {sm}px; }}\n",
            "list {{ background-color: {surface}; color: {text}; border-color: {border}; padding: {sm}px; }}\n",
            "list > row {{ min-height: 24px; }}\n",
            "list > row:selected, list > row:selected:hover {{ background-color: {selection}; }}\n",
            "button {{ background-color: {surface}; background-image: none; color: {text}; border-color: {border}; padding: {sm}px; }}\n",
            "button:hover {{ border-color: {accent}; }}\n",
            "button:active {{ background-color: {background}; }}\n",
            "button:disabled, button:disabled label {{ color: {muted}; }}\n",
            "label {{ color: {text}; }}\n",
            // Selected text keeps a solid accent with light text.
            // Without these rules Adwaita's selection colour stayed under
            // the themed `color`, so a selected entry in the dark theme read
            // as dark text on a dark blue fill (Wizard "Jane Doe").
            "entry > text > selection, spinbutton > text > selection, textview > text > selection, label > selection {{ background-color: {accent}; color: {selection_text}; }}\n",
            "separator {{ background-color: {border}; }}\n",
            "paned > separator {{ background-color: {border}; min-width: 4px; min-height: 4px; }}\n",
            "paned > separator:hover {{ background-color: {accent}; }}\n",
            "scrolledwindow, viewport {{ background-color: transparent; color: {text}; }}\n",
            "scrolledwindow.frame {{ background-color: {surface}; border: 1px solid {border}; }}\n",
            "scrollbar {{ background-color: transparent; }}\n",
            "scrollbar trough {{ background-color: transparent; }}\n",
            "scrollbar slider {{ min-width: 6px; min-height: 6px; background-color: {border}; border-radius: 3px; }}\n",
            "scrollbar slider:hover {{ background-color: {muted}; }}\n",
            "scrollbar slider:active {{ background-color: {accent}; }}\n",
            ".frame, scrolledwindow.frame {{ border: 1px solid {border}; }}\n",
            ".boxed-list {{ background-color: {surface}; border: 1px solid {border}; border-radius: 6px; }}\n",
            ".navigation-sidebar {{ background-color: {surface}; color: {text}; }}\n",
            // Decorations the base GTK theme paints itself (menubar,
            // popover menus, toolbar box) must follow the tokens too, or a
            // light desktop theme leaves themed text on a light background.
            "menubar, .toolbar {{ background-color: {background}; background-image: none; color: {text}; }}\n",
            "menubar > item {{ color: {text}; }}\n",
            "menubar > item:hover, menubar > item.active {{ background-color: {selection}; }}\n",
            "popover > contents, popover > arrow {{ background-color: {surface}; color: {text}; }}\n",
            "popover modelbutton {{ color: {text}; }}\n",
            "popover modelbutton:hover, popover modelbutton:selected {{ background-color: {selection}; }}\n",
            "popover modelbutton:disabled, popover modelbutton accelerator {{ color: {muted}; }}\n",
            ".native-gui-title {{ font-size: {title}pt; }}\n",
            ".native-gui-heading {{ font-size: {heading}pt; }}\n",
            ".native-gui-muted {{ color: {muted}; }}\n",
            ".native-gui-accent {{ color: {accent}; }}\n",
            ".native-gui-warning {{ color: {warning}; }}\n",
            ".native-gui-error {{ color: {error}; }}\n",
            ".native-gui-pad-md {{ padding: {md}px; }}\n",
            ".native-gui-pad-lg {{ padding: {lg}px; }}\n",
            ".native-gui-pad-xl {{ padding: {xl}px; }}\n"
        ),
        background = rgb(colors.background),
        surface = rgb(colors.surface),
        text = rgb(colors.text),
        muted = rgb(colors.text_muted),
        accent = rgb(colors.accent),
        selection = format!(
            "rgba({}, {}, {}, 0.45)",
            colors.accent.r, colors.accent.g, colors.accent.b
        ),
        border = rgb(colors.border),
        selection_text = "rgb(255, 255, 255)",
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

fn theme_override_role(theme_override: ThemeOverride) -> &'static str {
    match theme_override {
        ThemeOverride::Background(_) => "bg",
        ThemeOverride::Foreground(_) => "fg",
        ThemeOverride::Padding(_) => "pad",
        ThemeOverride::FontSize(_) => "font",
    }
}

/// CSS class carrying one per-widget theme override.
fn theme_override_class(widget_id: WidgetId, theme_override: ThemeOverride) -> String {
    let role = theme_override_role(theme_override);
    format!("native-gui-ov-{role}-{}", widget_id.0)
}

/// Provider CSS for one per-widget override; the child combinator recolors
/// the label/entry subwidgets the way `apply_widget_background_color` does.
fn theme_override_css(class: &str, theme_override: ThemeOverride) -> String {
    match theme_override {
        ThemeOverride::Background(color) => format!(
            ".{class}, .{class} > *:not(row) {{ background-color: {}; background-image: none; }}",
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

/// Re-queues the sizing of every container host in `widget`'s subtree.
///
/// A `GtkScrolledWindow` resolves its child allocation from the naturals GTK
/// measures before the window is mapped, and those are wrong for a
/// `GtkTextView`: without a width it reports the height of ~20 lines (380 px
/// for a two-line text area) as its *minimum*, so a container holding one
/// measures 460 px tall. Nothing re-resolves that allocation once the window
/// maps at its real size, which leaves the container's content box over-tall,
/// renders the text area over the whole window, and pushes every later
/// sibling past the bottom edge - where it is never painted and never
/// receives input (`gui_event_dispatch`'s button/checkbox/combo row). Queueing
/// a resize on the hosts re-measures the subtree against the size the window
/// actually got.
fn refresh_container_hosts(widget: &gtk::Widget) {
    if widget.is::<gtk::ScrolledWindow>() {
        widget.queue_resize();
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        refresh_container_hosts(&current);
    }
}

fn window_content_allocation(window: &gtk::ApplicationWindow) -> (i32, i32) {
    if let Some(host) = window.child() {
        let mut menu_height: i32 = 0;
        let mut child = host.first_child();
        while let Some(current) = child {
            child = current.next_sibling();
            if current.is::<gtk::PopoverMenuBar>() {
                menu_height = menu_height.saturating_add(current.height());
            }
        }
        return (host.width(), host.height().saturating_sub(menu_height));
    }
    (window.width(), window.height())
}

/// Default native extents for unsized controls whose GTK natural size is
/// degenerate.
#[cfg(feature = "widgets-range")]
const DEFAULT_SLIDER_TRACK_WIDTH: i32 = 160;
#[cfg(feature = "widgets-containers")]
const DEFAULT_SPLIT_PANE_SIZE: (i32, i32) = (320, 160);
/// Win32 creates every `ProgressBar` at its `default_widget_size` (240x24);
/// a bare `GtkProgressBar` measures a 4 px natural height, so an unsized bar
/// rendered as a degenerate strip pinned to the window edge.
#[cfg(feature = "widgets-range")]
const DEFAULT_PROGRESS_BAR_SIZE: (i32, i32) = (240, 24);

/// Widget kinds that fill their parent box's cross axis, mirroring the Win32
/// `layout_plan` rule (`fills_cross_axis`): layout containers and the row
/// widgets stretch across the box, every other kind keeps its natural cross
/// size (a nested horizontal group's buttons were
/// rendering as full-height ribbons because GTK's default is Fill).
fn box_child_fills_cross_axis(kind: WidgetKind) -> bool {
    #[cfg(feature = "widgets-canvas")]
    if matches!(
        kind,
        WidgetKind::Canvas | WidgetKind::VulkanCanvas | WidgetKind::GpuCanvas
    ) {
        return true;
    }
    #[cfg(feature = "widgets-containers")]
    if matches!(kind, WidgetKind::GroupBox | WidgetKind::SplitPane) {
        return true;
    }
    match kind {
        WidgetKind::Container => true,
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextArea | WidgetKind::RichText => true,
        #[cfg(feature = "widgets-data")]
        WidgetKind::ListView
        | WidgetKind::DataList
        | WidgetKind::DataGrid
        | WidgetKind::TreeView => true,
        _ => false,
    }
}

/// Applies a shared-layout rect to a child that lives in a `GtkFixed` layer:
/// the request is the computed size and the expand flags are cleared, because
/// a fixed parent never distributes space.
fn apply_layout_request(native: &gtk::Widget, width: i32, height: i32) {
    native.set_size_request(width, height);
    native.set_hexpand(false);
    native.set_vexpand(false);
    native.set_halign(gtk::Align::Start);
    native.set_valign(gtk::Align::Start);
}

/// Once positioning is enabled, a container's flow `content` box sits
/// as a full-size `GtkOverlay` overlay above its positioned `GtkFixed` layer.
/// GTK4 picks an empty box as the event target, so it would swallow every
/// click meant for the positioned children underneath; it only accepts input
/// while it actually hosts flow children.
fn sync_overlay_content_targeting(content: &gtk::Box) {
    if content
        .parent()
        .is_some_and(|parent| parent.is::<gtk::Overlay>())
    {
        content.set_can_target(content.first_child().is_some());
    }
}

/// Applies the box cross-axis rule to one child: a non-filling child
/// of a horizontal box is top-aligned at its natural height (`valign: Start`),
/// and a non-filling child of a vertical box is start-aligned at its natural width
/// (`halign: Start`), matching intrinsic Win32 sizing instead of stretching across
/// the entire window or container width. Filling children stretch in both axes.
/// The main axis of a container box. A wrapping container runs a
/// [`WrapLayout`] instead of its `GtkBoxLayout`, so `GtkBox::orientation`
/// must not be read for it.
fn box_orientation(content: &gtk::Box) -> gtk::Orientation {
    match wrap_layout_of(content) {
        Some(wrap) => wrap.orientation(),
        None => content.orientation(),
    }
}

/// Installs the layout a tool strip needs for `orientation`. Horizontal
/// strips wrap (GTK4 has no overflow chevron); vertical strips keep a
/// normal box layout so `GtkBox::orientation` remains authoritative.
fn apply_toolbar_box_layout(root: &gtk::Box, orientation: ToolbarOrientation) {
    match orientation {
        ToolbarOrientation::Horizontal => {
            root.set_layout_manager(Some(WrapLayout::new(
                gtk::Orientation::Horizontal,
                4,
                false,
            )));
            root.set_hexpand(true);
        }
        ToolbarOrientation::Vertical => {
            root.set_layout_manager(Some(gtk::BoxLayout::new(gtk::Orientation::Vertical)));
            root.set_spacing(4);
            root.set_orientation(gtk::Orientation::Vertical);
        }
    }
}

/// Minimum height the flow content of a container `scroller` bounded with
/// the `External` vertical policy needs at `width_request` (`-1` =
/// unconstrained), plus any group-box frame around it. Children pinned into
/// the positioned layer stay clipped to the computed bounds, so only the flow
/// box counts. 0 for a scroller that scrolls or grows with its content.
fn bounded_scroller_content_min_height(scroller: &gtk::ScrolledWindow, width_request: i32) -> i32 {
    if scroller.vscrollbar_policy() != gtk::PolicyType::External {
        return 0;
    }
    let mut child = scroller.child();
    if let Some(viewport) = child
        .as_ref()
        .and_then(|c| c.downcast_ref::<gtk::Viewport>())
    {
        child = viewport.child();
    }
    let Some(mut child) = child else {
        return 0;
    };
    let min_width = child.measure(gtk::Orientation::Horizontal, -1).0;
    let allocated_w = scroller.width();
    let effective_width = if width_request > 0 {
        width_request
    } else if allocated_w > 0 {
        allocated_w
    } else {
        -1
    };
    let for_width = if effective_width > 0 {
        effective_width.max(min_width)
    } else {
        -1
    };
    let mut decoration = 0;
    if let Some(frame) = child.downcast_ref::<gtk::Frame>() {
        let Some(inner) = frame.child() else {
            return 0;
        };
        decoration = (frame.measure(gtk::Orientation::Vertical, for_width).0
            - inner.measure(gtk::Orientation::Vertical, for_width).0)
            .max(0);
        child = inner;
    }
    if child.is::<gtk::Overlay>() {
        let mut layer = child.first_child();
        let mut flow = None;
        while let Some(widget) = layer {
            if widget.is::<gtk::Box>() {
                flow = Some(widget.clone());
                break;
            }
            layer = widget.next_sibling();
        }
        let Some(flow) = flow else {
            return 0;
        };
        child = flow;
    }
    if !child.is::<gtk::Box>() {
        return 0;
    }
    child.measure(gtk::Orientation::Vertical, for_width).0 + decoration
}

thread_local! {
    /// Bounded container viewports sized in the current layout pass, with the
    /// computed `(width, height)` request each one was given.
    static PENDING_CONTENT_FLOORS: RefCell<Vec<(gtk::ScrolledWindow, i32, i32)>> =
        const { RefCell::new(Vec::new()) };
}

/// Queues a bounded container viewport for [`apply_content_floors`], which
/// runs once the current layout pass has sized every child.
fn queue_content_floor(scroller: &gtk::ScrolledWindow, width: i32, height: i32) {
    let schedule = PENDING_CONTENT_FLOORS.with(|pending| {
        let mut pending = pending.borrow_mut();
        let schedule = pending.is_empty();
        pending.retain(|(queued, _, _)| queued != scroller);
        pending.push((scroller.clone(), width, height));
        schedule
    });
    if schedule {
        gtk::glib::idle_add_local_once(apply_content_floors);
    }
}

/// Raises each queued viewport, deepest first, to its content's minimum
/// height, so a row never clips a control the theme draws taller than the
/// computed layout allowed.
fn apply_content_floors() {
    let mut pending =
        PENDING_CONTENT_FLOORS.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
    pending.sort_by_cached_key(|(scroller, _, _)| {
        let mut depth = 0usize;
        let mut cursor = scroller.parent();
        while let Some(ancestor) = cursor {
            depth += 1;
            cursor = ancestor.parent();
        }
        std::cmp::Reverse(depth)
    });
    for (scroller, width, height) in pending {
        if scroller.height_request() != height || scroller.width_request() != width {
            // A later request replaced this one; it is queued on its own.
            continue;
        }
        let floor = bounded_scroller_content_min_height(&scroller, width);
        if floor > height {
            scroller.set_size_request(width, floor);
            raise_bounded_ancestor_scrollers(scroller.upcast_ref());
        }
    }
}

/// Layout sizes parents before children, so a container that had to grow
/// to fit its content can outgrow the height its bounded ancestors were
/// already given. Re-floor each bounded ancestor up to the window.
fn raise_bounded_ancestor_scrollers(widget: &gtk::Widget) {
    let mut cursor = widget.parent();
    while let Some(ancestor) = cursor {
        if ancestor.is::<gtk::Window>() {
            break;
        }
        if let Some(scroller) = ancestor.downcast_ref::<gtk::ScrolledWindow>() {
            let height = scroller.height_request();
            if height > 0 {
                let width = scroller.width_request();
                let floor = bounded_scroller_content_min_height(scroller, width);
                if floor > height {
                    scroller.set_size_request(width, floor);
                }
            }
        }
        cursor = ancestor.parent();
    }
}

fn wrap_layout_of(content: &gtk::Box) -> Option<WrapLayout> {
    content
        .layout_manager()
        .and_then(|manager| manager.downcast::<WrapLayout>().ok())
}

fn apply_box_child_cross_alignment(content: &gtk::Box, child: &gtk::Widget, kind: WidgetKind) {
    if box_child_fills_cross_axis(kind) {
        child.set_halign(gtk::Align::Fill);
        child.set_valign(gtk::Align::Fill);
        return;
    }
    if box_orientation(content) == gtk::Orientation::Horizontal {
        child.set_valign(gtk::Align::Start);
        child.set_halign(gtk::Align::Fill);
    } else {
        child.set_halign(gtk::Align::Start);
        // Fill on the main axis only when the box is not a scroller's
        // content: valign Fill inside a 380 px viewport shares that height
        // across every child and crushes explicitly sized rows.
        child.set_valign(if parent_scrolls_vertically(content.upcast_ref()) {
            gtk::Align::Start
        } else {
            gtk::Align::Fill
        });
        if kind == WidgetKind::Button {
            child.set_size_request(-1, child.height_request());
        }
    }
}

/// True when `widget` lives inside a vertically scrolling `GtkScrolledWindow`.
fn parent_scrolls_vertically(widget: &gtk::Widget) -> bool {
    let mut current = widget.parent();
    while let Some(parent) = current {
        if let Ok(scroller) = parent.clone().downcast::<gtk::ScrolledWindow>() {
            return scroller.vscrollbar_policy() == gtk::PolicyType::Automatic;
        }
        current = parent.parent();
    }
    false
}

/// True when `widget` lives inside a horizontally scrolling `GtkScrolledWindow`.
fn parent_scrolls_horizontally(widget: &gtk::Widget) -> bool {
    let mut current = widget.parent();
    while let Some(parent) = current {
        if let Ok(scroller) = parent.clone().downcast::<gtk::ScrolledWindow>() {
            return scroller.hscrollbar_policy() == gtk::PolicyType::Automatic;
        }
        current = parent.parent();
    }
    false
}

/// Leading decorative glyphs (arrows, chevrons, play/stop marks, crosses)
/// plus surrounding whitespace. A button that already has a stock icon should
/// not also paint these as label text (todo board, photo gallery, example
/// browser "▶ Launch example").
fn decorative_prefix_bytes(label: &str) -> usize {
    label
        .chars()
        .take_while(|ch| {
            ch.is_whitespace()
                || matches!(
                    *ch,
                    '<' | '>'
                        | '«'
                        | '»'
                        | '‹'
                        | '›'
                        | '←'
                        | '→'
                        | '↑'
                        | '↓'
                        | '◀'
                        | '▶'
                        | '▲'
                        | '▼'
                        | '◁'
                        | '▷'
                        | '⇦'
                        | '⇨'
                        | '⬅'
                        | '➡'
                        | '⟵'
                        | '⟶'
                        | '×'
                        | '✕'
                        | '✖'
                        | '⊗'
                        | '⊕'
                        | '•'
                        | '·'
                        | '–'
                        | '—'
                        | '◆'
                        | '■'
                )
        })
        .map(|ch| ch.len_utf8())
        .sum()
}

/// Visible caption once a stock icon is composed beside the label.
/// `None` means icon-only (empty, or the whole caption was decorative).
fn button_caption_with_icon(label: &str) -> Option<&str> {
    let rest = label[decorative_prefix_bytes(label)..].trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest)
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
    // Containers must propagate natural size by default to wrap
    // their content in manual layouts. `set_size` disables this propagation
    // and expansion when an explicit size is assigned, preserving the rigid panes.
    container.scroller.set_propagate_natural_width(true);
    container.scroller.set_propagate_natural_height(true);
    // Unconstrained containers expand by default so flexible panes absorb
    // spare space in parent boxes, keeping explicitly sized panes (sidebars,
    // inspector) rigid at their requested size.
    container.scroller.set_hexpand(true);
    container.scroller.set_vexpand(true);
    // A vertically scrolling box must keep its children's natural height so
    // the scroller can scroll (log viewer live-log rows were packed into the
    // viewport and crushed to ~10 px).
    if vertical {
        container.content.set_vexpand(false);
        container.content.set_valign(gtk::Align::Start);
        let mut child = container.content.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            widget.set_valign(gtk::Align::Start);
        }
    }
}

struct NativeContainer {
    scroller: gtk::ScrolledWindow,
    content: gtk::Box,
    positioned_layer: gtk::Fixed,
    overlay: gtk::Overlay,
    positioning_enabled: bool,
    /// GroupBox caption frame (`None` for plain containers); `set_text`
    /// updates its label so the kind matches Win32/Cocoa parity.
    label_frame: Option<gtk::Frame>,
}

/// GTK4 composition for `WidgetKind::Toolbar`: a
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

#[cfg(feature = "widgets-canvas")]
#[derive(Clone, Copy)]
struct X11ChildWindow {
    display: usize,
    window: u64,
}

#[cfg(feature = "widgets-canvas")]
#[derive(Clone, Copy)]
struct WaylandSubsurface {
    display: usize,
    compositor: usize,
    subcompositor: usize,
    surface: usize,
    subsurface: usize,
    last_pos: Option<(c_int, c_int)>,
}

#[cfg(feature = "widgets-canvas")]
struct NativeVulkanCanvas {
    area: gtk::DrawingArea,
    x11_child: Rc<RefCell<Option<X11ChildWindow>>>,
    wayland_subsurface: Rc<RefCell<Option<WaylandSubsurface>>>,
    /// While set, the area's cairo draw func paints the built-in
    /// fallback cube (the real Vulkan path uses the child X11 window or Wayland subsurface).
    demo_cube: Rc<Cell<bool>>,
}

/// Normalizes GTK4 `EventControllerScroll` deltas to the shared `UiEvent::PointerScroll`
/// contract (positive `delta_y` = scroll up / zoom in, positive `delta_x` = scroll right).
/// GTK4 reports negative `dy` when scrolling up, so `dy` is negated.
#[cfg(feature = "widgets-canvas")]
fn gtk_scroll_deltas(dx: f64, dy: f64) -> (f32, f32) {
    (dx as f32, -(dy as f32))
}

#[cfg(feature = "widgets-canvas")]
fn install_canvas_pointer_scroll(
    area: &gtk::DrawingArea,
    widget_id: WidgetId,
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    last_cursor: Rc<Cell<(f32, f32)>>,
) {
    use gtk::prelude::*;
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    let scroll_events = Rc::clone(events);
    scroll.connect_scroll(move |controller, dx, dy| {
        let (x, y) = last_cursor.get();
        let (delta_x, delta_y) = gtk_scroll_deltas(dx, dy);
        let state = controller.current_event_state();
        scroll_events.borrow_mut().push_back(UiEvent::PointerScroll {
            widget_id,
            x,
            y,
            delta_x,
            delta_y,
            ctrl: state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
            shift: state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
            alt: state.contains(gtk::gdk::ModifierType::ALT_MASK),
        });
        gtk::glib::Propagation::Stop
    });
    area.add_controller(scroll);
}

/// Cairo fallback cube for runs without a Vulkan renderer. Mirrors the
/// Win32 GDI cube (`paint_colored_cube`): the same six painter-sorted faces
/// around the canvas centre, so the lanes stay visually aligned.
#[cfg(feature = "widgets-canvas")]
fn paint_demo_cube(cr: &gtk::cairo::Context, width: f64, height: f64) {
    let width = width.max(1.0);
    let height = height.max(1.0);

    // Fill canvas surface background with white (matching Win32/Web canvas presentation),
    // eliminating transparent gutters where the window background shows through unpainted.
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.rectangle(0.0, 0.0, width, height);
    let _ = cr.fill();

    // Shared far-to-near painter. Keep this on
    // `native_gui_core::project_demo_cube` so the GTK, Win32, and Web
    // fallback cubes stay aligned.
    for face in native_gui_core::project_demo_cube(width, height) {
        let (r, g, b) = face.color;
        cr.set_source_rgb(
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
        );
        cr.move_to(face.points[0][0], face.points[0][1]);
        for point in &face.points[1..] {
            cr.line_to(point[0], point[1]);
        }
        cr.close_path();
        let _ = cr.fill();
    }
}

#[cfg(feature = "widgets-canvas")]
#[link(name = "X11")]
// SAFETY: External C declarations from standard X11 library (libX11.so).
// The caller must provide valid Display pointers and Window IDs allocated by the X server.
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
    fn XDestroyWindow(display: *mut c_void, window: c_ulong) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
}

#[cfg(feature = "widgets-canvas")]
fn x11_canvas_geometry(
    area: &gtk::DrawingArea,
    root_window: &gtk::Window,
) -> GuiResult<(c_int, c_int, c_uint, c_uint)> {
    let origin = area
        .compute_point(root_window, &gtk::graphene::Point::new(0.0, 0.0))
        .ok_or_else(|| {
            GuiError::Backend("Cannot translate Vulkan canvas coordinates to its GTK window".into())
        })?;
    Ok((
        origin.x().round() as c_int,
        origin.y().round() as c_int,
        area.width().max(1) as c_uint,
        area.height().max(1) as c_uint,
    ))
}

#[cfg(feature = "widgets-canvas")]
fn move_resize_x11_child_window(
    area: &gtk::DrawingArea,
    root_window: &gtk::Window,
    x11_child: X11ChildWindow,
) -> GuiResult<()> {
    let (x, y, width, height) = x11_canvas_geometry(area, root_window)?;

    // SAFETY: x11_child is a handle pair the X11 path validated before storing it: a live X11 Display* owned by GDK, and a non-zero child window created with XCreateSimpleWindow on that same display; XMoveResizeWindow and XFlush consume only handles that belong to this connection.
    unsafe {
        XMoveResizeWindow(
            x11_child.display as *mut c_void,
            x11_child.window as c_ulong,
            x,
            y,
            width,
            height,
        );
        XFlush(x11_child.display as *mut c_void);
    }
    Ok(())
}

/// Destroys the X11 child window created for Vulkan rendering and flushes the X display.
#[cfg(feature = "widgets-canvas")]
fn destroy_x11_child_window(x11_child: X11ChildWindow) {
    // SAFETY: x11_child is a handle pair the X11 path validated before storing it (live GDK-owned X11 Display*, non-zero child window from XCreateSimpleWindow), and the caller removes it from canvas.x11_child before this teardown, so XDestroyWindow runs exactly once for that window.
    unsafe {
        XDestroyWindow(
            x11_child.display as *mut c_void,
            x11_child.window as c_ulong,
        );
        XFlush(x11_child.display as *mut c_void);
    }
}

#[cfg(feature = "widgets-canvas")]
mod wayland_ffi {
    use std::ffi::{c_char, c_int, c_void, CStr};

    #[repr(C)]
    pub(super) struct WlProxy {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub(super) struct WlEventQueue {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub(super) struct WlInterface {
        pub name: *const c_char,
        pub version: c_int,
        pub method_count: c_int,
        pub methods: *const c_void,
        pub event_count: c_int,
        pub events: *const c_void,
    }

    #[repr(C)]
    pub(super) struct WlRegistryListener {
        pub global: extern "C" fn(*mut c_void, *mut WlProxy, u32, *const c_char, u32),
        pub global_remove: extern "C" fn(*mut c_void, *mut WlProxy, u32),
    }

    #[derive(Default)]
    pub(super) struct RegistryGlobals {
        pub compositor: Option<(u32, u32)>,
        pub subcompositor: Option<(u32, u32)>,
    }

    pub(super) extern "C" fn on_registry_global(
        data: *mut c_void,
        _registry: *mut WlProxy,
        name: u32,
        interface: *const c_char,
        version: u32,
    ) {
        if data.is_null() || interface.is_null() {
            return;
        }
        // SAFETY: `data` points to the live stack `RegistryGlobals` for the duration of `wl_display_roundtrip_queue`, and `interface` is a NUL-terminated C string from libwayland-client.
        unsafe {
            let globals = &mut *(data as *mut RegistryGlobals);
            match CStr::from_ptr(interface).to_bytes() {
                b"wl_compositor" => globals.compositor = Some((name, version)),
                b"wl_subcompositor" => globals.subcompositor = Some((name, version)),
                _ => {}
            }
        }
    }

    pub(super) extern "C" fn on_registry_global_remove(
        _data: *mut c_void,
        _registry: *mut WlProxy,
        _name: u32,
    ) {
    }

    // Core Wayland protocol opcodes from wayland.xml.
    pub(super) const WL_DISPLAY_GET_REGISTRY: u32 = 1;
    pub(super) const WL_REGISTRY_BIND: u32 = 0;
    pub(super) const WL_COMPOSITOR_CREATE_SURFACE: u32 = 0;
    pub(super) const WL_COMPOSITOR_CREATE_REGION: u32 = 1;
    pub(super) const WL_SUBCOMPOSITOR_DESTROY: u32 = 0;
    pub(super) const WL_SUBCOMPOSITOR_GET_SUBSURFACE: u32 = 1;
    pub(super) const WL_SUBSURFACE_DESTROY: u32 = 0;
    pub(super) const WL_SUBSURFACE_SET_POSITION: u32 = 1;
    pub(super) const WL_SUBSURFACE_SET_DESYNC: u32 = 5;
    pub(super) const WL_SURFACE_DESTROY: u32 = 0;
    pub(super) const WL_SURFACE_ATTACH: u32 = 1;
    pub(super) const WL_SURFACE_SET_INPUT_REGION: u32 = 5;
    pub(super) const WL_SURFACE_COMMIT: u32 = 6;
    pub(super) const WL_REGION_DESTROY: u32 = 0;

    #[link(name = "wayland-client")]
    // SAFETY: Standard libwayland-client C ABI symbols; callers pass only live Wayland display/proxy pointers returned by GDK or libwayland-client.
    unsafe extern "C" {
        pub(super) static wl_registry_interface: WlInterface;
        pub(super) static wl_compositor_interface: WlInterface;
        pub(super) static wl_subcompositor_interface: WlInterface;
        pub(super) static wl_surface_interface: WlInterface;
        pub(super) static wl_subsurface_interface: WlInterface;
        pub(super) static wl_region_interface: WlInterface;

        pub(super) fn wl_display_create_queue(display: *mut c_void) -> *mut WlEventQueue;
        pub(super) fn wl_display_roundtrip_queue(
            display: *mut c_void,
            queue: *mut WlEventQueue,
        ) -> c_int;
        pub(super) fn wl_display_flush(display: *mut c_void) -> c_int;
        pub(super) fn wl_event_queue_destroy(queue: *mut WlEventQueue);

        pub(super) fn wl_proxy_create_wrapper(proxy: *mut c_void) -> *mut WlProxy;
        pub(super) fn wl_proxy_wrapper_destroy(proxy_wrapper: *mut WlProxy);
        pub(super) fn wl_proxy_set_queue(proxy: *mut WlProxy, queue: *mut WlEventQueue);
        pub(super) fn wl_proxy_add_listener(
            proxy: *mut WlProxy,
            implementation: *const WlRegistryListener,
            data: *mut c_void,
        ) -> c_int;
        pub(super) fn wl_proxy_destroy(proxy: *mut WlProxy);
        pub(super) fn wl_proxy_marshal(proxy: *mut WlProxy, opcode: u32, ...);
        pub(super) fn wl_proxy_marshal_constructor(
            proxy: *mut WlProxy,
            opcode: u32,
            interface: *const WlInterface,
            ...
        ) -> *mut WlProxy;
        pub(super) fn wl_proxy_marshal_constructor_versioned(
            proxy: *mut WlProxy,
            opcode: u32,
            interface: *const WlInterface,
            version: u32,
            ...
        ) -> *mut WlProxy;
    }
}

/// Creates a dedicated `wl_surface` + `wl_subsurface` child parented to the root
/// GTK window's `wl_surface`, keeping Vulkan presentation isolated from GTK4's
/// widget compositing without touching GTK's default Wayland event queue.
#[cfg(feature = "widgets-canvas")]
fn create_wayland_subsurface(
    wl_display: *mut c_void,
    parent_surface: *mut c_void,
    x: c_int,
    y: c_int,
) -> GuiResult<WaylandSubsurface> {
    use wayland_ffi::*;
    if wl_display.is_null() || parent_surface.is_null() {
        return Err(GuiError::Backend(
            "Wayland native handles are not available yet".to_owned(),
        ));
    }

    // SAFETY: `wl_display` and `parent_surface` are live pointers from GDK for the shown root window; a private event queue isolates the registry roundtrip from GTK's queue, bound proxies reset to the default queue before the queue is destroyed, and partial allocations are cleaned up in reverse order on error.
    unsafe {
        let queue = wl_display_create_queue(wl_display);
        if queue.is_null() {
            return Err(GuiError::Backend(
                "Failed to create Wayland event queue for VulkanCanvas".to_owned(),
            ));
        }

        let display_wrapper = wl_proxy_create_wrapper(wl_display);
        if display_wrapper.is_null() {
            wl_event_queue_destroy(queue);
            return Err(GuiError::Backend(
                "Failed to wrap Wayland display for VulkanCanvas".to_owned(),
            ));
        }
        wl_proxy_set_queue(display_wrapper, queue);

        let registry = wl_proxy_marshal_constructor(
            display_wrapper,
            WL_DISPLAY_GET_REGISTRY,
            &wl_registry_interface,
            std::ptr::null_mut::<c_void>(),
        );
        if registry.is_null() {
            wl_proxy_wrapper_destroy(display_wrapper);
            wl_event_queue_destroy(queue);
            return Err(GuiError::Backend(
                "Failed to obtain Wayland registry for VulkanCanvas".to_owned(),
            ));
        }

        let mut globals = RegistryGlobals::default();
        let listener = WlRegistryListener {
            global: on_registry_global,
            global_remove: on_registry_global_remove,
        };
        wl_proxy_add_listener(
            registry,
            &listener,
            (&mut globals as *mut RegistryGlobals).cast::<c_void>(),
        );
        let roundtrip_ok = wl_display_roundtrip_queue(wl_display, queue) >= 0;

        let bind_error = |msg: &str| {
            wl_proxy_destroy(registry);
            wl_proxy_wrapper_destroy(display_wrapper);
            wl_event_queue_destroy(queue);
            GuiError::Backend(msg.to_owned())
        };

        if !roundtrip_ok {
            return Err(bind_error("Wayland registry roundtrip failed"));
        }

        let Some((comp_name, comp_ver)) = globals.compositor else {
            return Err(bind_error("Wayland compositor missing wl_compositor global"));
        };
        let Some((subcomp_name, _subcomp_ver)) = globals.subcompositor else {
            return Err(bind_error(
                "Wayland compositor missing wl_subcompositor global",
            ));
        };

        let bind_comp_ver = comp_ver.min(4).max(1);
        let compositor = wl_proxy_marshal_constructor_versioned(
            registry,
            WL_REGISTRY_BIND,
            &wl_compositor_interface,
            bind_comp_ver,
            comp_name,
            wl_compositor_interface.name,
            bind_comp_ver,
            std::ptr::null_mut::<c_void>(),
        );
        let subcompositor = wl_proxy_marshal_constructor_versioned(
            registry,
            WL_REGISTRY_BIND,
            &wl_subcompositor_interface,
            1u32,
            subcomp_name,
            wl_subcompositor_interface.name,
            1u32,
            std::ptr::null_mut::<c_void>(),
        );

        // Detach bound globals from the private queue before destroying the queue.
        if !compositor.is_null() {
            wl_proxy_set_queue(compositor, std::ptr::null_mut());
        }
        if !subcompositor.is_null() {
            wl_proxy_set_queue(subcompositor, std::ptr::null_mut());
        }
        wl_proxy_destroy(registry);
        wl_proxy_wrapper_destroy(display_wrapper);
        wl_event_queue_destroy(queue);

        if compositor.is_null() || subcompositor.is_null() {
            if !subcompositor.is_null() {
                wl_proxy_marshal(subcompositor, WL_SUBCOMPOSITOR_DESTROY);
                wl_proxy_destroy(subcompositor);
            }
            if !compositor.is_null() {
                wl_proxy_destroy(compositor);
            }
            return Err(GuiError::Backend(
                "Failed to bind wl_compositor / wl_subcompositor".to_owned(),
            ));
        }

        let child_surface = wl_proxy_marshal_constructor(
            compositor,
            WL_COMPOSITOR_CREATE_SURFACE,
            &wl_surface_interface,
            std::ptr::null_mut::<c_void>(),
        );
        if child_surface.is_null() {
            wl_proxy_marshal(subcompositor, WL_SUBCOMPOSITOR_DESTROY);
            wl_proxy_destroy(subcompositor);
            wl_proxy_destroy(compositor);
            return Err(GuiError::Backend(
                "Failed to create child wl_surface for VulkanCanvas".to_owned(),
            ));
        }

        // Empty input region keeps pointer/scroll/click events flowing to GTK4's DrawingArea.
        let empty_region = wl_proxy_marshal_constructor(
            compositor,
            WL_COMPOSITOR_CREATE_REGION,
            &wl_region_interface,
            std::ptr::null_mut::<c_void>(),
        );
        if !empty_region.is_null() {
            wl_proxy_marshal(child_surface, WL_SURFACE_SET_INPUT_REGION, empty_region);
            wl_proxy_marshal(empty_region, WL_REGION_DESTROY);
            wl_proxy_destroy(empty_region);
        }

        let subsurface = wl_proxy_marshal_constructor(
            subcompositor,
            WL_SUBCOMPOSITOR_GET_SUBSURFACE,
            &wl_subsurface_interface,
            std::ptr::null_mut::<c_void>(),
            child_surface,
            parent_surface,
        );
        if subsurface.is_null() {
            wl_proxy_marshal(child_surface, WL_SURFACE_DESTROY);
            wl_proxy_destroy(child_surface);
            wl_proxy_marshal(subcompositor, WL_SUBCOMPOSITOR_DESTROY);
            wl_proxy_destroy(subcompositor);
            wl_proxy_destroy(compositor);
            return Err(GuiError::Backend(
                "Failed to create wl_subsurface for VulkanCanvas".to_owned(),
            ));
        }

        // Desynchronized mode lets Vulkan swapchain commits present independently of GTK4 frames.
        wl_proxy_marshal(subsurface, WL_SUBSURFACE_SET_DESYNC);
        wl_proxy_marshal(subsurface, WL_SUBSURFACE_SET_POSITION, x, y);
        wl_proxy_marshal(child_surface, WL_SURFACE_COMMIT);
        wl_display_flush(wl_display);

        Ok(WaylandSubsurface {
            display: wl_display as usize,
            compositor: compositor as usize,
            subcompositor: subcompositor as usize,
            surface: child_surface as usize,
            subsurface: subsurface as usize,
            last_pos: Some((x, y)),
        })
    }
}

/// Computes the `VulkanCanvas` origin and size in the backing root
/// `wl_surface` coordinate space.
///
/// GTK4 client-side decorations/shadows offset the `GtkWindow` widget inside
/// its `wl_surface`; `wl_subsurface.set_position` is relative to that
/// `wl_surface`, so add `root_window.surface_transform()`.
#[cfg(feature = "widgets-canvas")]
fn wayland_canvas_geometry(
    area: &gtk::DrawingArea,
    root_window: &gtk::Window,
) -> GuiResult<(c_int, c_int, c_uint, c_uint)> {
    let (x, y, width, height) = x11_canvas_geometry(area, root_window)?;
    let (tx, ty) = root_window.surface_transform();
    Ok((
        x + tx.round() as c_int,
        y + ty.round() as c_int,
        width,
        height,
    ))
}

#[cfg(feature = "widgets-canvas")]
fn move_wayland_subsurface(
    area: &gtk::DrawingArea,
    root_window: &gtk::Window,
    sub: &mut WaylandSubsurface,
) -> GuiResult<()> {
    let (x, y, _width, _height) = wayland_canvas_geometry(area, root_window)?;
    if sub.last_pos == Some((x, y)) {
        return Ok(());
    }
    // SAFETY: `sub` holds live Wayland proxies created on `sub.display`; `set_position` updates the pending subsurface offset and `queue_draw` schedules GTK's parent commit so the compositor applies it.
    unsafe {
        wayland_ffi::wl_proxy_marshal(
            sub.subsurface as *mut wayland_ffi::WlProxy,
            wayland_ffi::WL_SUBSURFACE_SET_POSITION,
            x,
            y,
        );
        wayland_ffi::wl_display_flush(sub.display as *mut c_void);
    }
    sub.last_pos = Some((x, y));
    area.queue_draw();
    Ok(())
}

#[cfg(feature = "widgets-canvas")]
fn hide_wayland_subsurface(sub: WaylandSubsurface) {
    // SAFETY: `sub` holds live Wayland proxies created on `sub.display`; attaching a null buffer and committing detaches the surface content while the widget is unmapped (e.g., inactive tab) or showing the fallback cube.
    unsafe {
        let surface = sub.surface as *mut wayland_ffi::WlProxy;
        wayland_ffi::wl_proxy_marshal(
            surface,
            wayland_ffi::WL_SURFACE_ATTACH,
            std::ptr::null_mut::<c_void>(),
            0 as c_int,
            0 as c_int,
        );
        wayland_ffi::wl_proxy_marshal(surface, wayland_ffi::WL_SURFACE_COMMIT);
        wayland_ffi::wl_display_flush(sub.display as *mut c_void);
    }
}

#[cfg(feature = "widgets-canvas")]
fn destroy_wayland_subsurface(sub: WaylandSubsurface) {
    // SAFETY: `sub` was removed from `canvas.wayland_subsurface` before calling this function, so each proxy is destroyed exactly once in strict reverse creation order; `wl_compositor` has no destroy request in the core protocol.
    unsafe {
        use wayland_ffi::*;
        let subsurface = sub.subsurface as *mut WlProxy;
        let surface = sub.surface as *mut WlProxy;
        let subcompositor = sub.subcompositor as *mut WlProxy;
        let compositor = sub.compositor as *mut WlProxy;
        wl_proxy_marshal(subsurface, WL_SUBSURFACE_DESTROY);
        wl_proxy_destroy(subsurface);
        wl_proxy_marshal(surface, WL_SURFACE_DESTROY);
        wl_proxy_destroy(surface);
        wl_proxy_marshal(subcompositor, WL_SUBCOMPOSITOR_DESTROY);
        wl_proxy_destroy(subcompositor);
        wl_proxy_destroy(compositor);
        wl_display_flush(sub.display as *mut c_void);
    }
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
const GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH: i32 = 120;

/// Largest content extent a data grid reports to its scrolled ancestor.
/// `GtkDrawingArea::set_content_width`/`set_content_height` take
/// `i32`; the extent products (`cols * 120`, `rows * 24`) are `usize`, and an
/// unguarded `as i32` cast wraps an oversized grid's extent to a negative
/// value (`89_478_486 * 24` truncates to `-2_147_483_632`, and every count
/// above that flips the scroll range). Clamping keeps every extent a valid
/// non-negative content size for any representable model.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
const GTK_DATA_GRID_MAX_CONTENT_EXTENT: i32 = i32::MAX;

/// Converts a data-grid extent product (`count * unit`) into the `i32`
/// content size GTK accepts, saturating at
/// [`GTK_DATA_GRID_MAX_CONTENT_EXTENT`] so an oversized model clamps instead
/// of wrapping. The `u64` product saturates before the clamp, so even
/// a `usize::MAX` count cannot overflow the multiply.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn data_grid_content_extent(count: usize, unit: i32) -> i32 {
    let extent = (count as u64).saturating_mul(unit.max(0) as u64);
    extent.min(GTK_DATA_GRID_MAX_CONTENT_EXTENT as u64) as i32
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn data_grid_col_width(widths: &std::collections::HashMap<usize, i32>, col: usize) -> i32 {
    widths
        .get(&col)
        .copied()
        .filter(|&width| width > 0)
        .unwrap_or(GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH)
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn data_grid_col_x(widths: &std::collections::HashMap<usize, i32>, col: usize) -> f64 {
    (0..col)
        .map(|index| f64::from(data_grid_col_width(widths, index)))
        .sum()
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn data_grid_content_width_for(cols: usize, widths: &std::collections::HashMap<usize, i32>) -> i32 {
    let extent: u64 = (0..cols)
        .map(|col| data_grid_col_width(widths, col).max(0) as u64)
        .sum();
    extent.min(GTK_DATA_GRID_MAX_CONTENT_EXTENT as u64) as i32
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn data_grid_col_at_x(
    widths: &std::collections::HashMap<usize, i32>,
    cols: usize,
    x: f64,
) -> Option<usize> {
    if x < 0.0 || cols == 0 {
        return None;
    }
    let mut start = 0.0;
    for col in 0..cols {
        let width = f64::from(data_grid_col_width(widths, col));
        if x < start + width {
            return Some(col);
        }
        start += width;
    }
    None
}

// Hit-testing a live grid uses the stored per-column widths when present.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn grid_cell_at_with_widths(
    area: &gtk::Widget,
    x: f64,
    y: f64,
    frozen_rows: usize,
    frozen_cols: usize,
    model: &dyn native_gui_core::widgets::DataGridModel,
    widths: &std::collections::HashMap<usize, i32>,
) -> Option<(usize, usize)> {
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let scroller = area
        .ancestor(gtk::ScrolledWindow::static_type())
        .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok());
    let (scroll_x, scroll_y) = scroller.map_or((0.0, 0.0), |scroller| {
        (
            scroller.hadjustment().value(),
            scroller.vadjustment().value(),
        )
    });
    let frozen_width = data_grid_col_x(widths, frozen_cols);
    let row = {
        let size = 24.0;
        let position = if y < scroll_y + frozen_rows as f64 * size {
            y - scroll_y
        } else {
            y
        };
        (position.max(0.0) / size) as usize
    };
    let x = if x < scroll_x + frozen_width {
        x - scroll_x
    } else {
        x
    };
    let col = data_grid_col_at_x(widths, model.col_count(), x.max(0.0))?;
    (row < model.row_count()).then_some((row, col))
}

#[cfg(test)]
mod data_grid_render_tests {
    use super::*;

    fn rendered_data_grid_cells(include_long_first_cell: bool) -> Vec<u8> {
        let _ = gtk::init();
        let area = gtk::DrawingArea::new();
        let layout = area.create_pango_layout(None);
        let mut surface =
            gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 240, 24).unwrap();
        let ctx = gtk::cairo::Context::new(&surface).unwrap();
        ctx.set_source_rgb(1.0, 1.0, 1.0);
        ctx.paint().unwrap();
        ctx.set_source_rgb(0.0, 0.0, 0.0);

        if include_long_first_cell {
            draw_data_grid_cell_text(
                &ctx,
                &layout,
                "Ship native menu implementation",
                DataGridCellRect {
                    x: 0.0,
                    y: 0.0,
                    width: f64::from(GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH),
                    height: 24.0,
                },
                DataGridCellTextStyle::default(),
            );
        }
        draw_data_grid_cell_text(
            &ctx,
            &layout,
            "Mina",
            DataGridCellRect {
                x: f64::from(GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH),
                y: 0.0,
                width: f64::from(GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH),
                height: 24.0,
            },
            DataGridCellTextStyle::default(),
        );

        drop(ctx);
        surface.flush();
        let pixels = surface.data().unwrap().to_vec();
        pixels
    }

    #[test]
    fn cjk_cell_text_renders_without_tofu_glyphs() {
        let _ = gtk::init();
        let area = gtk::DrawingArea::new();
        let layout = area.create_pango_layout(None);
        let mut surface =
            gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 120, 24).unwrap();
        let ctx = gtk::cairo::Context::new(&surface).unwrap();
        ctx.set_source_rgb(1.0, 1.0, 1.0);
        ctx.paint().unwrap();
        ctx.set_source_rgb(0.0, 0.0, 0.0);

        draw_data_grid_cell_text(
            &ctx,
            &layout,
            "田中 太郎",
            DataGridCellRect {
                x: 0.0,
                y: 0.0,
                width: 120.0,
                height: 24.0,
            },
            DataGridCellTextStyle::default(),
        );

        drop(ctx);
        surface.flush();
        let pixels = surface.data().unwrap().to_vec();
        let painted_pixels = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|chunk| chunk[0] < 250 || chunk[1] < 250 || chunk[2] < 250)
            .count();
        assert!(
            painted_pixels > 0,
            "CJK text '田中 太郎' must paint visible glyphs via Pango font fallback"
        );
    }

    #[test]
    fn long_cell_text_is_ellipsized_and_cannot_paint_into_neighboring_column() {
        assert_eq!(GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH, 120);

        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1, 1).unwrap();
        let ctx = gtk::cairo::Context::new(&surface).unwrap();
        ctx.select_font_face(
            "Sans",
            gtk::cairo::FontSlant::Normal,
            gtk::cairo::FontWeight::Normal,
        );
        ctx.set_font_size(14.0);
        let displayed = ellipsize_data_grid_text(&ctx, "Ship native menu implementation", 112.0);
        assert!(displayed.ends_with('…'), "displayed text: {displayed}");
        assert!(
            ctx.text_extents(&displayed).unwrap().x_advance() <= 112.0,
            "ellipsized text exceeds the cell's inner width: {displayed}"
        );

        let with_long_first_cell = rendered_data_grid_cells(true);
        let neighboring_cell_only = rendered_data_grid_cells(false);
        let stride = 240 * 4;
        for y in 0..24 {
            for x in GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH as usize..240 {
                let pixel = y * stride + x * 4;
                assert_eq!(
                    &with_long_first_cell[pixel..pixel + 4],
                    &neighboring_cell_only[pixel..pixel + 4],
                    "first-column text changed the neighboring column at ({x}, {y})"
                );
            }
        }
    }
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
extern "C" {
    fn pango_cairo_show_layout(
        cr: *mut gtk::cairo::ffi::cairo_t,
        layout: *mut gtk::pango::ffi::PangoLayout,
    );
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn pango_show_layout(ctx: &gtk::cairo::Context, layout: &gtk::pango::Layout) {
    use gtk::glib::translate::ToGlibPtr;
    // SAFETY: ctx and layout are live references whose underlying C pointers are valid.
    unsafe {
        pango_cairo_show_layout(ctx.to_raw_none(), layout.to_glib_none().0);
    }
}

#[cfg(test)]
fn ellipsize_data_grid_text(ctx: &gtk::cairo::Context, text: &str, max_width: f64) -> String {
    let text_width = |value: &str| {
        ctx.text_extents(value)
            .map(|extents| extents.x_advance())
            .unwrap_or(f64::INFINITY)
    };
    if text_width(text) <= max_width {
        return text.to_owned();
    }

    let ellipsis = "…";
    if text_width(ellipsis) > max_width {
        return String::new();
    }

    let mut prefix = text;
    while let Some((index, _)) = prefix.char_indices().next_back() {
        prefix = &prefix[..index];
        let candidate = format!("{prefix}{ellipsis}");
        if text_width(&candidate) <= max_width {
            return candidate;
        }
    }
    ellipsis.to_owned()
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
#[derive(Clone, Copy)]
struct DataGridCellRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
#[derive(Clone, Copy)]
struct DataGridCellTextStyle {
    alignment: native_gui_core::widgets::TextAlignment,
    bold: bool,
    italic: bool,
    font_size: Option<u8>,
    base_font_size_px: f64,
}

impl Default for DataGridCellTextStyle {
    fn default() -> Self {
        Self {
            alignment: native_gui_core::widgets::TextAlignment::Left,
            bold: false,
            italic: false,
            font_size: None,
            base_font_size_px: 13.0,
        }
    }
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn data_grid_pango_description(style: DataGridCellTextStyle) -> gtk::pango::FontDescription {
    let mut desc = gtk::pango::FontDescription::new();
    desc.set_family("Sans");
    let size = style
        .font_size
        .map_or(style.base_font_size_px, f64::from)
        .max(1.0);
    desc.set_absolute_size(size * f64::from(gtk::pango::SCALE));
    desc.set_weight(if style.bold {
        gtk::pango::Weight::Bold
    } else {
        gtk::pango::Weight::Normal
    });
    desc.set_style(if style.italic {
        gtk::pango::Style::Italic
    } else {
        gtk::pango::Style::Normal
    });
    desc
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
fn draw_data_grid_cell_text(
    ctx: &gtk::cairo::Context,
    layout: &gtk::pango::Layout,
    text: &str,
    rect: DataGridCellRect,
    style: DataGridCellTextStyle,
) {
    if ctx.save().is_err() {
        return;
    }

    ctx.rectangle(rect.x, rect.y, rect.width, rect.height);
    ctx.clip();

    let desc = data_grid_pango_description(style);
    layout.set_font_description(Some(&desc));

    layout.set_text(text);
    let inner_width = (rect.width - 8.0).max(0.0);
    layout.set_width((inner_width * f64::from(gtk::pango::SCALE)) as i32);
    layout.set_ellipsize(gtk::pango::EllipsizeMode::End);

    match style.alignment {
        native_gui_core::widgets::TextAlignment::Left => {
            layout.set_alignment(gtk::pango::Alignment::Left);
        }
        native_gui_core::widgets::TextAlignment::Center => {
            layout.set_alignment(gtk::pango::Alignment::Center);
        }
        native_gui_core::widgets::TextAlignment::Right => {
            layout.set_alignment(gtk::pango::Alignment::Right);
        }
    }

    let (_, logical) = layout.pixel_extents();
    let text_height = f64::from(logical.height());
    let text_y = rect.y + ((rect.height - text_height) / 2.0).max(0.0);
    let text_x = rect.x + 4.0;

    ctx.move_to(text_x, text_y);
    pango_show_layout(ctx, layout);

    let _ = ctx.restore();
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
struct NativeDataGrid {
    area: gtk::DrawingArea,
    model: Rc<RefCell<Option<Box<dyn native_gui_core::widgets::DataGridModel>>>>,
    frozen_rows: Rc<Cell<usize>>,
    frozen_cols: Rc<Cell<usize>>,
    selection: Rc<RefCell<std::collections::HashSet<(usize, usize)>>>,
    selection_gesture:
        Rc<RefCell<native_gui_core::backend_support::grid_selection::GridSelectionGesture>>,
    col_widths: Rc<RefCell<std::collections::HashMap<usize, i32>>>,
    /// Active grid body font in Pango pixels; updated by theme and
    /// `ThemeOverride::FontSize` so painting and auto-sizing share it.
    font_size_px: Rc<Cell<f64>>,
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
struct NativeDataList {
    scroller: gtk::ScrolledWindow,
    list: gtk::ListBox,
    scrolling: bool,
}

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
impl NativeDataList {
    /// A row list whose scroller is wrapped in lazily, once `set_size` or a
    /// layout pass bounds it: an unbounded list keeps its natural
    /// all-rows height, a bounded one scrolls inside its allocation instead
    /// of overflowing its parent box and starving its siblings.
    fn unscrolled(list: gtk::ListBox) -> Self {
        list.add_css_class("boxed-list");
        list.add_css_class("frame");
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_has_frame(true);
        scroller.add_css_class("frame");
        scroller.set_overlay_scrolling(true);
        scroller.set_propagate_natural_height(false);
        scroller.set_propagate_natural_width(false);
        Self {
            scroller,
            list,
            scrolling: false,
        }
    }
}

/// A multi-line text widget wrapped in a `GtkScrolledWindow`.
///
/// Win32 (`WS_VSCROLL`), Cocoa (`NSScrollView` wrapping `NSTextView`), and
/// Web (`<textarea>`) encapsulate scrolling inside the multi-line editor so
/// natural text height does not balloon the parent layout container or cause
/// outer container scrollbars to scroll the application toolbar and status bar off-screen.
#[cfg(feature = "widgets-text")]
#[derive(Clone)]
struct NativeTextArea {
    scroller: gtk::ScrolledWindow,
    view: gtk::TextView,
}

/// Internal record of one active GTK timer.
#[derive(Debug, Clone, Copy)]
struct GtkTimer {
    spec: TimerSpec,
    started_at: Instant,
    deadline: Instant,
    widget_scope: Option<(WidgetId, TimerStopPolicy)>,
}

enum NativeWidget {
    Window(gtk::ApplicationWindow),
    Container(NativeContainer),
    #[cfg(feature = "widgets-containers")]
    GroupBox(NativeContainer),
    #[cfg(feature = "widgets-containers")]
    SplitPane(gtk::Paned),
    Label(gtk::Label),
    Button(gtk::Button),
    #[cfg(feature = "widgets-choice")]
    RadioButton(gtk::CheckButton),
    #[cfg(feature = "widgets-range")]
    Slider(gtk::Scale),
    #[cfg(feature = "widgets-range")]
    SpinBox(gtk::SpinButton),
    #[cfg(feature = "widgets-containers")]
    Separator(gtk::Separator),
    #[cfg(feature = "widgets-containers")]
    Tabs(gtk::Notebook),
    #[cfg(feature = "widgets-media")]
    Image(gtk::Picture),
    #[cfg(feature = "widgets-pickers")]
    DatePicker(NativeDatePicker),
    #[cfg(feature = "widgets-text")]
    LinkLabel(gtk::LinkButton),
    #[cfg(feature = "widgets-data")]
    ListView(NativeDataList),
    #[cfg(feature = "widgets-data")]
    TreeView(NativeDataList),
    #[cfg(feature = "widgets-pickers")]
    FileChooserDialog(gtk::Button),
    #[cfg(feature = "widgets-containers")]
    AlertDialog(gtk::Button),
    #[cfg(feature = "widgets-pickers")]
    ColorDialog(gtk::Button),
    #[cfg(feature = "widgets-pickers")]
    FontDialog(gtk::Button),
    #[cfg(feature = "widgets-text")]
    TextInput(gtk::Entry),
    #[cfg(feature = "widgets-text")]
    TextArea(NativeTextArea),
    #[cfg(feature = "widgets-text")]
    RichText(NativeTextArea),
    #[cfg(feature = "widgets-canvas")]
    VulkanCanvas(NativeVulkanCanvas),
    #[cfg(feature = "widgets-choice")]
    Checkbox(gtk::CheckButton),
    #[cfg(feature = "widgets-choice")]
    ComboBox(gtk::DropDown),
    #[cfg(feature = "widgets-choice")]
    MultiSelect(gtk::ListBox),
    #[cfg(feature = "widgets-range")]
    ProgressBar(gtk::ProgressBar),
    #[cfg(feature = "widgets-data")]
    DataList(NativeDataList),
    #[cfg(feature = "widgets-data")]
    DataGrid(NativeDataGrid),
    #[cfg(feature = "widgets-canvas")]
    Canvas(gtk::DrawingArea),
    Toolbar(NativeToolbar),
    #[cfg(feature = "widgets-pickers")]
    Calendar(NativeCalendar),
}

/// One recorded entry in a menu's slot order.
///
/// `gio::Menu` exposes no read-back of its entries, so the lane records what
/// it appended; the slot index is the model position used by relabel,
/// insert, and remove, and it survives those operations because every model
/// mutation goes through the same record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NativeMenuSlot {
    Item(MenuItemId),
    Submenu(MenuId),
}

#[derive(Clone, Debug)]
struct NativeMenuItemData {
    item_id: MenuItemId,
    text: String,
    #[allow(dead_code)]
    shortcut: Option<String>,
    enabled: bool,
}

struct NativeMenu {
    items: gtk::gio::Menu,
    /// Slot order mirrors the model's item order.
    slots: Vec<NativeMenuSlot>,
    entries: HashMap<MenuItemId, NativeMenuItemData>,
    submenus: HashMap<MenuId, String>,
}

/// The `app.<name>` action name for one menu row.
fn menu_action_name(menu_id: MenuId, item_id: MenuItemId) -> String {
    format!("menu_{}_{}", menu_id.0, item_id.0)
}

/// Parses an optional shared shortcut into a GTK accelerator string;
/// validation runs before any model mutation so a
/// rejected shortcut cannot leave a dangling row.
fn menu_accelerator(shortcut: Option<&str>) -> GuiResult<Option<String>> {
    match shortcut {
        None => Ok(None),
        Some(value) => match to_gtk_accelerator(value) {
            Some(accel) => Ok(Some(accel)),
            None => Err(GuiError::Backend(format!(
                "Invalid shortcut format: {value}"
            ))),
        },
    }
}

/// Date-picker composition: a `GtkMenuButton` that shows the ISO
/// date (with its dropdown arrow) and opens a popover `GtkCalendar`, the
/// roadmap's "date chooser/calendar control" mapping - the Win32 lane's
/// `SysDateTimePick32` counterpart.
#[cfg(feature = "widgets-pickers")]
struct NativeDatePicker {
    button: gtk::MenuButton,
    calendar: gtk::Calendar,
}

#[cfg(feature = "widgets-pickers")]
struct NativeCalendar {
    calendar: gtk::Calendar,
    last_selected_date: Rc<Cell<native_gui_core::widgets::CalendarDate>>,
}

/// Native state of an active StatusNotifierItem tray icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeTrayState {
    pub id: TrayIconId,
    pub tooltip: String,
    pub menu: Option<MenuId>,
    pub visible: bool,
    pub icon_bytes: Option<Vec<u8>>,
}

struct NativeTrayIcon {
    state: Rc<RefCell<NativeTrayState>>,
    reg_id: Option<gtk::gio::RegistrationId>,
    menu_reg_id: Option<gtk::gio::RegistrationId>,
    dbus_conn: Option<gtk::gio::DBusConnection>,
}

impl NativeWidget {
    fn kind(&self) -> WidgetKind {
        match self {
            NativeWidget::Window(_) => WidgetKind::Window,
            NativeWidget::Container(_) => WidgetKind::Container,
            #[cfg(feature = "widgets-containers")]
            NativeWidget::GroupBox(_) => WidgetKind::GroupBox,
            #[cfg(feature = "widgets-containers")]
            NativeWidget::SplitPane(_) => WidgetKind::SplitPane,
            NativeWidget::Label(_) => WidgetKind::Label,
            NativeWidget::Button(_) => WidgetKind::Button,
            #[cfg(feature = "widgets-choice")]
            NativeWidget::RadioButton(_) => WidgetKind::RadioButton,
            #[cfg(feature = "widgets-range")]
            NativeWidget::Slider(_) => WidgetKind::Slider,
            #[cfg(feature = "widgets-range")]
            NativeWidget::SpinBox(_) => WidgetKind::SpinBox,
            #[cfg(feature = "widgets-containers")]
            NativeWidget::Separator(_) => WidgetKind::Separator,
            #[cfg(feature = "widgets-containers")]
            NativeWidget::Tabs(_) => WidgetKind::Tabs,
            #[cfg(feature = "widgets-media")]
            NativeWidget::Image(_) => WidgetKind::Image,
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::DatePicker(_) => WidgetKind::DatePicker,
            #[cfg(feature = "widgets-text")]
            NativeWidget::LinkLabel(_) => WidgetKind::LinkLabel,
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(_) => WidgetKind::ListView,
            #[cfg(feature = "widgets-data")]
            NativeWidget::TreeView(_) => WidgetKind::TreeView,
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::FileChooserDialog(_) => WidgetKind::FileChooserDialog,
            #[cfg(feature = "widgets-containers")]
            NativeWidget::AlertDialog(_) => WidgetKind::AlertDialog,
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::ColorDialog(_) => WidgetKind::ColorDialog,
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::FontDialog(_) => WidgetKind::FontDialog,
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(_) => WidgetKind::TextInput,
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(_) => WidgetKind::TextArea,
            #[cfg(feature = "widgets-text")]
            NativeWidget::RichText(_) => WidgetKind::RichText,
            #[cfg(feature = "widgets-canvas")]
            NativeWidget::VulkanCanvas(_) => WidgetKind::VulkanCanvas,
            #[cfg(feature = "widgets-choice")]
            NativeWidget::Checkbox(_) => WidgetKind::Checkbox,
            #[cfg(feature = "widgets-choice")]
            NativeWidget::ComboBox(_) => WidgetKind::ComboBox,
            #[cfg(feature = "widgets-choice")]
            NativeWidget::MultiSelect(_) => WidgetKind::MultiSelect,
            #[cfg(feature = "widgets-range")]
            NativeWidget::ProgressBar(_) => WidgetKind::ProgressBar,
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataList(_) => WidgetKind::DataList,
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataGrid(_) => WidgetKind::DataGrid,
            #[cfg(feature = "widgets-canvas")]
            NativeWidget::Canvas(_) => WidgetKind::Canvas,
            NativeWidget::Toolbar(_) => WidgetKind::Toolbar,
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::Calendar(_) => WidgetKind::Calendar,
        }
    }

    fn ensure_property(&self, property: WidgetProperty) -> GuiResult<()> {
        if property.supports(self.kind()) {
            Ok(())
        } else {
            Err(GuiError::UnsupportedWidget(property.operation()))
        }
    }

    fn as_container(&self) -> Option<&NativeContainer> {
        match self {
            NativeWidget::Container(c) => Some(c),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::GroupBox(c) => Some(c),
            _ => None,
        }
    }

    fn as_container_mut(&mut self) -> Option<&mut NativeContainer> {
        match self {
            NativeWidget::Container(c) => Some(c),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::GroupBox(c) => Some(c),
            _ => None,
        }
    }

    /// The widget that carries the accessible name and description: the
    /// list itself for scrolled lists (the scroller is only chrome), the
    /// outer widget otherwise.
    fn accessible_widget(&self) -> &gtk::Widget {
        #[cfg(feature = "widgets-data")]
        use gtk::prelude::*;
        match self {
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(value)
            | NativeWidget::TreeView(value)
            | NativeWidget::DataList(value) => value.list.upcast_ref(),
            _ => self.widget(),
        }
    }

    fn widget(&self) -> &gtk::Widget {
        use gtk::prelude::*;
        match self {
            NativeWidget::Window(value) => value.upcast_ref(),
            NativeWidget::Container(value) => value.scroller.upcast_ref(),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::GroupBox(value) => value.scroller.upcast_ref(),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::SplitPane(value) => value.upcast_ref(),
            NativeWidget::Label(value) => value.upcast_ref(),
            NativeWidget::Button(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-choice")]
            NativeWidget::RadioButton(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-range")]
            NativeWidget::Slider(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-range")]
            NativeWidget::SpinBox(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::Separator(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::Tabs(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-media")]
            NativeWidget::Image(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::DatePicker(value) => value.button.upcast_ref(),
            #[cfg(feature = "widgets-text")]
            NativeWidget::LinkLabel(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(value) | NativeWidget::TreeView(value) if value.scrolling => {
                value.scroller.upcast_ref()
            }
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(value) | NativeWidget::TreeView(value) => {
                value.list.upcast_ref()
            }
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::FileChooserDialog(value)
            | NativeWidget::ColorDialog(value)
            | NativeWidget::FontDialog(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::AlertDialog(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(value) | NativeWidget::RichText(value) => {
                value.scroller.upcast_ref()
            }
            #[cfg(feature = "widgets-canvas")]
            NativeWidget::VulkanCanvas(value) => value.area.upcast_ref(),
            #[cfg(feature = "widgets-choice")]
            NativeWidget::Checkbox(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-choice")]
            NativeWidget::ComboBox(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-choice")]
            NativeWidget::MultiSelect(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-range")]
            NativeWidget::ProgressBar(value) => value.upcast_ref(),
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataList(value) if value.scrolling => value.scroller.upcast_ref(),
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataList(value) => value.list.upcast_ref(),
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataGrid(value) => value.area.upcast_ref(),
            #[cfg(feature = "widgets-canvas")]
            NativeWidget::Canvas(value) => value.upcast_ref(),
            NativeWidget::Toolbar(value) => value.root.upcast_ref(),
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::Calendar(value) => value.calendar.upcast_ref(),
        }
    }

    /// The lazily wrapped scroller of a row list, which carries the
    /// list's show/hide state into the wrap.
    fn row_list_scroller(&self) -> Option<&gtk::ScrolledWindow> {
        match self {
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(list)
            | NativeWidget::TreeView(list)
            | NativeWidget::DataList(list) => Some(&list.scroller),
            _ => None,
        }
    }

    fn list_box(&self) -> Option<&gtk::ListBox> {
        match self {
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(list)
            | NativeWidget::TreeView(list)
            | NativeWidget::DataList(list) => Some(&list.list),
            _ => None,
        }
    }
}

/// Frame-pacing and presentation timing metrics collected from `GdkFrameClock`
/// and `GdkFrameTimings` (BENCH-019).
#[derive(Debug, Clone, PartialEq)]
pub struct FramePacingReport {
    /// Number of frame timing samples inspected from the frame clock history.
    pub sample_count: usize,
    /// Number of frames successfully presented by the compositor/display server.
    pub presented_frames: usize,
    /// Number of frames where presentation was incomplete or dropped.
    pub dropped_frames: usize,
    /// Whether hardware presentation timestamps were provided by the display server.
    pub presentation_time_available: bool,
    /// Median (p50) interval between consecutive frames, in milliseconds.
    pub interval_p50_ms: f64,
    /// 95th percentile (p95) interval between consecutive frames, in milliseconds.
    pub interval_p95_ms: f64,
    /// 99th percentile (p99) interval between consecutive frames, in milliseconds.
    pub interval_p99_ms: f64,
    /// Refresh interval reported by the display surface, in milliseconds (0.0 if unknown).
    pub refresh_interval_ms: f64,
    /// Most recent frame counter recorded.
    pub current_frame_counter: i64,
}

pub struct GtkBackend {
    app: gtk::Application,
    /// Registration failure of the shared `GApplication`:
    /// `None` when the application reached the primary-instance state, which
    /// window creation requires.
    app_registration: Option<String>,
    widgets: HashMap<WidgetId, NativeWidget>,
    menus: Rc<RefCell<HashMap<MenuId, NativeMenu>>>,
    /// Owning menu per registered row.
    menu_item_homes: HashMap<MenuItemId, MenuId>,
    /// Parent link per submenu, so `remove_submenu` can
    /// detach it from its parent's slot.
    menu_parents: HashMap<MenuId, MenuId>,
    context_menus: HashMap<WidgetId, MenuId>,
    context_gestures: HashMap<WidgetId, gtk::GestureClick>,
    row_drag_sources: HashMap<WidgetId, gtk::DragSource>,
    row_drop_targets: HashSet<WidgetId>,
    /// List-level drop target per drop-enabled row widget, so drops
    /// below the last row or onto an empty list still land.
    row_list_drop_targets: HashMap<WidgetId, gtk::DropTarget>,
    /// External shell file drop targets per widget.
    file_drop_targets: HashMap<WidgetId, gtk::DropTarget>,
    /// Native drag sources per widget.
    native_drag_sources: HashMap<WidgetId, (gtk::DragSource, DragSourceOptions)>,
    /// Native drag-and-drop drop targets per widget.
    native_drop_targets: HashMap<WidgetId, (gtk::DropTarget, DragTargetOptions)>,
    /// Active in-process drag session id.
    active_drag_session: Rc<RefCell<Option<DragSessionId>>>,
    /// Source widget of active in-process drag session.
    active_drag_source: Rc<RefCell<Option<WidgetId>>>,
    /// Monotonic drag session id generator.
    next_drag_session_id: Rc<Cell<u64>>,
    /// DataGrid row data cache for incremental delta operations.
    data_grid_rows: HashMap<WidgetId, std::sync::Arc<Vec<Vec<String>>>>,
    /// DataList items cache for incremental delta operations.
    data_list_items: HashMap<WidgetId, Vec<String>>,
    /// ListView row cell cache for incremental delta operations.
    list_view_rows: HashMap<WidgetId, Vec<Vec<String>>>,
    /// Page labels for `Tabs` widgets, seeded from `spec.tab_items`
    /// and updated by `set_tab_items`; consumed when a page is attached.
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    tab_items: HashMap<WidgetId, Vec<String>>,
    /// Label wrapping modes, retained so later geometry updates cannot
    /// silently replace an application's requested mode.
    label_wrap_modes: HashMap<WidgetId, LabelWrap>,
    /// Completion wiring per `TextInput`, replaced by
    /// `set_text_completion_items` and dropped on `remove`.
    completions: HashMap<WidgetId, text_completion::NativeCompletion>,
    canvas_scenes: HashMap<WidgetId, Rc<RefCell<Option<CanvasScene>>>>,
    canvas_surfaces: HashMap<WidgetId, Rc<RefCell<Option<CanvasSurface>>>>,
    /// Reposition callbacks for active VulkanCanvas native surfaces (triggered after SplitPane moves).
    #[cfg_attr(not(feature = "widgets-canvas"), allow(dead_code))]
    vulkan_reposition_hooks: Rc<RefCell<HashMap<WidgetId, Rc<dyn Fn()>>>>,
    events: Rc<RefCell<VecDeque<UiEvent>>>,
    /// WebKit views hosted in containers (`webview` feature).
    #[cfg(feature = "webview")]
    webviews: HashMap<WidgetId, webview::GtkWebView>,
    close_guards: Rc<RefCell<HashSet<WidgetId>>>,
    alert_levels: Rc<RefCell<HashMap<WidgetId, AlertLevel>>>,
    /// Picker mode per file chooser, read at dialog time.
    #[allow(dead_code)]
    file_chooser_modes: Rc<RefCell<HashMap<WidgetId, FileChooserMode>>>,
    color_dialog_data: Rc<RefCell<HashMap<WidgetId, ColorDialogData>>>,
    font_dialog_data: Rc<RefCell<HashMap<WidgetId, FontDialogData>>>,
    bg_providers: HashMap<WidgetId, gtk::CssProvider>,
    padding_providers: HashMap<WidgetId, gtk::CssProvider>,
    flow_padding_providers: HashMap<WidgetId, gtk::CssProvider>,
    theme_override_providers: HashMap<(WidgetId, &'static str), gtk::CssProvider>,
    custom_font_providers: HashMap<WidgetId, gtk::CssProvider>,
    /// Active `ThemeOverride::FontSize` for custom-painted grids, in Pango
    /// pixels, so a later theme switch keeps the override in paint and sizing.
    data_grid_font_overrides: HashMap<WidgetId, f64>,
    row_icons: HashMap<WidgetId, Vec<Option<IconRole>>>,
    /// Per-widget providers that trim horizontal padding when a computed
    /// layout width is below the control's natural minimum.
    fit_providers: HashMap<WidgetId, gtk::CssProvider>,
    /// Locally cached clipboard text to satisfy in-process reads without
    /// pumping nested main context iterations.
    cached_clipboard_text: Option<String>,
    /// Resolved theme applied by `set_theme`; its CSS is loaded
    /// into a single display provider that is reloaded in place.
    theme: Option<Theme>,
    theme_provider: Option<gtk::CssProvider>,
    /// Multi-child host per window: a `GtkWindow` has a single
    /// `set_child` slot, so the first child attach installs this vertical
    /// box and every later attach appends to it (the Windows lane stacks
    /// window children the same way).
    window_hosts: HashMap<WidgetId, gtk::Box>,
    window_content_layers: HashMap<WidgetId, gtk::Fixed>,
    /// Explicit positions kept separate from flow layout in `GtkBox` parents.
    widget_positions: HashMap<WidgetId, (i32, i32)>,
    /// Minimum size floor per widget.
    pub min_sizes: HashMap<WidgetId, (i32, i32)>,
    /// Flow children of a positioning container that the shared layout pinned
    /// into the fixed layer. Their computed size is applied as a
    /// request because a `GtkFixed` parent never stretches a child.
    layout_placed: HashSet<WidgetId>,
    /// Latest computed size per widget, recorded in `set_layout_size` so a
    /// promoted flow child can take it verbatim.
    layout_sizes: HashMap<WidgetId, (i32, i32)>,
    /// App-requested size from `set_size` (not computed layout). Children of
    /// a scrolling container keep this floor so `set_layout_size` cannot
    /// shrink them into the viewport.
    explicit_sizes: HashMap<WidgetId, (i32, i32)>,
    /// Radio-group leader per parent: GTK draws the radio indicator
    /// only for a `CheckButton` that belongs to a group, so every attached
    /// `RadioButton` joins the (never parented) leader of its parent's
    /// group - the parent's radios are then mutually exclusive like the
    /// Win32 `BS_AUTORADIOBUTTON` default, and a lone radio still renders a
    /// circle instead of the checkbox square.
    radio_groups: HashMap<WidgetId, gtk::CheckButton>,
    /// Surface each window's DPI bridge was installed on:
    /// re-shown windows keep their bridge, and a re-created surface gets a
    /// fresh one.
    display_bridges: HashMap<WidgetId, gtk::gdk::Surface>,
    /// Column model and per-column size groups for
    /// columned `ListView` widgets.
    list_columns: HashMap<WidgetId, NativeListColumns>,
    /// Label text per icon-capable button, so
    /// `set_text` can recompose the child without losing the icon half.
    button_labels: HashMap<WidgetId, String>,
    /// Stock-art role per icon-capable button.
    button_icons: HashMap<WidgetId, IconRole>,
    /// Accessible name set by the application per widget, re-applied after a
    /// caption or child rebuild resets GTK's caption relation.
    accessible_names: HashMap<WidgetId, String>,
    wake_flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Depth counter for the backend's own writes. While it is
    /// non-zero, the selection/toggle bridges drop the notifications a
    /// `set_*` call raises synchronously (the widget echoing the write
    /// back), so programmatic setters match the silent Mock/Win32 recorders.
    echo_suppression: Rc<Cell<usize>>,
    /// Active system tray icons registered with this backend.
    tray_icons: HashMap<TrayIconId, NativeTrayIcon>,
    /// Extended window options per top-level window.
    window_options: HashMap<WidgetId, WindowOptions>,
    /// Transient owner tracking per window.
    transient_parents: HashMap<WidgetId, WidgetId>,
    /// Shared per-SplitPane first-pane ratio (`0..=100`) cells updated by `set_split_ratio`.
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    split_ratios: HashMap<WidgetId, Rc<Cell<i32>>>,
    /// Active timer records.
    timers: HashMap<TimerId, GtkTimer>,
}

impl GtkBackend {
    #[cfg(feature = "e2e")]
    fn e2e_ready_widget(&self, widget_id: WidgetId) -> GuiResult<&NativeWidget> {
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let native = widget.widget();
        if !native.is_mapped()
            || !native.is_sensitive()
            || native.width() <= 0
            || native.height() <= 0
        {
            return Err(GuiError::Backend(
                "e2e.readiness: GTK target is unmapped, disabled, or unallocated".into(),
            ));
        }
        Ok(widget)
    }

    pub fn new(app_id: &str) -> Self {
        // Initialize GTK with the startup settings (renderer, EGL vendor)
        // unless the caller already did; see `startup`.
        let _ = startup::init();
        // The AT-SPI application node takes its name from the program name.
        // `GApplication::run` would seed it from argv[0], but this backend
        // drives its own loop, so screen readers saw an unnamed application.
        seed_program_name();
        // NON_UNIQUE makes every process its own primary instance
        // (Win32/Cocoa parity). A unique app launched while another process
        // owns the id registers as a *remote* instance, and creating a
        // window on it segfaults inside GTK.
        let app = gtk::Application::builder()
            .application_id(app_id)
            .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.connect_activate(|_| {});
        // Keep the registration result instead of dropping
        // it. A `GApplication` that failed to register (a colliding id, a
        // session-bus refusal) cannot host windows - GTK warns "New
        // application windows must be added after the GApplication::startup
        // signal has been emitted" and keeps the window outside the
        // application's window list - so window creation reports a typed
        // error instead of running the application unregistered.
        let app_registration = app
            .register(None::<&gtk::gio::Cancellable>)
            .err()
            .map(|error| error.to_string());
        let events = Rc::new(RefCell::new(VecDeque::new()));
        // Report system light/dark transitions through the event stream:
        // GTK's settings object owns the desktop preference.
        if let Some(settings) = gtk::Settings::default() {
            let theme_events = Rc::clone(&events);
            // `connect_notify` requires a `Send + Sync` closure; the event queue
            // is `Rc`-shared on the GTK main thread, so use the local variant.
            settings.connect_notify_local(Some("gtk-theme-name"), move |settings, _| {
                if let Some(mode) = theme_mode_from_settings(settings) {
                    let high_contrast = is_high_contrast_from_settings(settings);
                    theme_events.borrow_mut().push_back(UiEvent::ThemeChanged {
                        mode,
                        high_contrast,
                    });
                }
            });
            let theme_events = Rc::clone(&events);
            settings.connect_notify_local(
                Some("gtk-application-prefer-dark-theme"),
                move |settings, _| {
                    if let Some(mode) = theme_mode_from_settings(settings) {
                        let high_contrast = is_high_contrast_from_settings(settings);
                        theme_events.borrow_mut().push_back(UiEvent::ThemeChanged {
                            mode,
                            high_contrast,
                        });
                    }
                },
            );
        }
        Self {
            app,
            app_registration,
            widgets: HashMap::new(),
            menus: Rc::new(RefCell::new(HashMap::new())),
            menu_item_homes: HashMap::new(),
            menu_parents: HashMap::new(),
            context_menus: HashMap::new(),
            context_gestures: HashMap::new(),
            row_drag_sources: HashMap::new(),
            row_drop_targets: HashSet::new(),
            row_list_drop_targets: HashMap::new(),
            file_drop_targets: HashMap::new(),
            native_drag_sources: HashMap::new(),
            native_drop_targets: HashMap::new(),
            active_drag_session: Rc::new(RefCell::new(None)),
            active_drag_source: Rc::new(RefCell::new(None)),
            next_drag_session_id: Rc::new(Cell::new(0)),
            data_grid_rows: HashMap::new(),
            data_list_items: HashMap::new(),
            list_view_rows: HashMap::new(),
            tab_items: HashMap::new(),
            label_wrap_modes: HashMap::new(),
            completions: HashMap::new(),
            canvas_scenes: HashMap::new(),
            canvas_surfaces: HashMap::new(),
            vulkan_reposition_hooks: Rc::new(RefCell::new(HashMap::new())),
            events,
            #[cfg(feature = "webview")]
            webviews: HashMap::new(),
            close_guards: Rc::new(RefCell::new(HashSet::new())),
            alert_levels: Rc::new(RefCell::new(HashMap::new())),
            file_chooser_modes: Rc::new(RefCell::new(HashMap::new())),
            color_dialog_data: Rc::new(RefCell::new(HashMap::new())),
            font_dialog_data: Rc::new(RefCell::new(HashMap::new())),
            bg_providers: HashMap::new(),
            padding_providers: HashMap::new(),
            flow_padding_providers: HashMap::new(),
            theme_override_providers: HashMap::new(),
            custom_font_providers: HashMap::new(),
            data_grid_font_overrides: HashMap::new(),
            row_icons: HashMap::new(),
            fit_providers: HashMap::new(),
            cached_clipboard_text: None,
            theme: None,
            theme_provider: None,
            window_hosts: HashMap::new(),
            window_content_layers: HashMap::new(),
            widget_positions: HashMap::new(),
            min_sizes: HashMap::new(),
            layout_placed: HashSet::new(),
            layout_sizes: HashMap::new(),
            explicit_sizes: HashMap::new(),
            radio_groups: HashMap::new(),
            display_bridges: HashMap::new(),
            list_columns: HashMap::new(),
            button_labels: HashMap::new(),
            button_icons: HashMap::new(),
            accessible_names: HashMap::new(),
            wake_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            echo_suppression: Rc::new(Cell::new(0)),
            tray_icons: HashMap::new(),
            window_options: HashMap::new(),
            transient_parents: HashMap::new(),
            split_ratios: HashMap::new(),
            timers: HashMap::new(),
        }
    }

    /// Guards window creation against a failed `GApplication` registration:
    /// GTK only tracks windows for an application that
    /// reached the primary-instance `startup` state, so the stored failure is
    /// reported as a typed error instead of building a window the application
    /// cannot own.
    fn require_registered(&self) -> GuiResult<()> {
        match &self.app_registration {
            None => Ok(()),
            Some(detail) => Err(GuiError::Backend(format!(
                "GTK application registration failed ({detail}); the window cannot be created"
            ))),
        }
    }

    /// Recomposes an icon-capable button's child from its recorded halves.
    ///
    /// A `GtkButton` has one child slot, so Win32's "attach an image beside
    /// the text" is a child rebuild here: `set_icon`/`set_text` call this so
    /// neither half can overwrite the other. The icon resolves through the
    /// portable art provider for the theme active at set time, matching the toolbar contract.
    fn refresh_button_presentation(&self, widget_id: WidgetId) -> GuiResult<()> {
        let button = match self.widgets.get(&widget_id) {
            Some(NativeWidget::Button(button)) => button,
            #[cfg(feature = "widgets-pickers")]
            Some(
                NativeWidget::FileChooserDialog(button)
                | NativeWidget::ColorDialog(button)
                | NativeWidget::FontDialog(button),
            ) => button,
            Some(_) => return Err(GuiError::UnsupportedWidget("set_icon")),
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };
        let label = self
            .button_labels
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();
        match self.button_icons.get(&widget_id) {
            Some(role) => {
                let mode = self
                    .theme
                    .as_ref()
                    .map(|theme| theme.mode)
                    .unwrap_or(ThemeMode::Light);
                let image = toolbar_icon_image(*role, mode)?;
                match button_caption_with_icon(&label) {
                    None => {
                        // Icon-only: centre the art and keep the original
                        // caption (or the role name) as the accessible name.
                        button.set_child(Some(&image));
                        let accessible = if label.trim().is_empty() {
                            role.xdg_name().replace('-', " ")
                        } else {
                            label.trim().to_owned()
                        };
                        set_accessible_label(button, &accessible);
                        if button.tooltip_text().is_none() {
                            button.set_tooltip_text(Some(&accessible));
                        }
                    }
                    Some(caption) => {
                        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                        row.append(&image);
                        row.append(&gtk::Label::new(Some(caption)));
                        button.set_child(Some(&row));
                        set_accessible_label(button, caption);
                    }
                }
            }
            None => {
                // Restore the plain label presentation the widget was
                // created with (`set_label` rebuilds the default label child
                // once the custom child is cleared).
                button.set_child(gtk::Widget::NONE);
                button.set_label(&label);
            }
        }
        if let Some(name) = self.accessible_names.get(&widget_id) {
            set_accessible_label(button, name);
        }
        Ok(())
    }

    /// Unregisters and drops all display CSS providers associated with a widget.
    fn remove_widget_css_providers(&mut self, widget_id: WidgetId) {
        if let Some(display) = gtk::gdk::Display::default() {
            if let Some(provider) = self.bg_providers.remove(&widget_id) {
                gtk::style_context_remove_provider_for_display(&display, &provider);
            }
            if let Some(provider) = self.padding_providers.remove(&widget_id) {
                gtk::style_context_remove_provider_for_display(&display, &provider);
            }
            if let Some(provider) = self.flow_padding_providers.remove(&widget_id) {
                gtk::style_context_remove_provider_for_display(&display, &provider);
            }
            if let Some(provider) = self.fit_providers.remove(&widget_id) {
                gtk::style_context_remove_provider_for_display(&display, &provider);
            }
            for role in ["bg", "fg", "pad", "font"] {
                if let Some(provider) = self.theme_override_providers.remove(&(widget_id, role)) {
                    gtk::style_context_remove_provider_for_display(&display, &provider);
                }
            }
            if let Some(provider) = self.custom_font_providers.remove(&widget_id) {
                gtk::style_context_remove_provider_for_display(&display, &provider);
            }
        } else {
            self.bg_providers.remove(&widget_id);
            self.padding_providers.remove(&widget_id);
            self.flow_padding_providers.remove(&widget_id);
            self.fit_providers.remove(&widget_id);
            for role in ["bg", "fg", "pad", "font"] {
                self.theme_override_providers.remove(&(widget_id, role));
            }
            self.custom_font_providers.remove(&widget_id);
        }
        self.data_grid_font_overrides.remove(&widget_id);
    }

    /// Returns the count of active CSS providers managed by the backend.
    #[doc(hidden)]
    pub fn active_css_provider_count(&self) -> usize {
        self.bg_providers.len()
            + self.padding_providers.len()
            + self.flow_padding_providers.len()
            + self.fit_providers.len()
            + self.theme_override_providers.len()
            + self.custom_font_providers.len()
            + usize::from(self.theme_provider.is_some())
    }

    /// Returns true if a file drop target is registered for the widget.
    #[doc(hidden)]
    pub fn has_file_drop_target(&self, widget_id: WidgetId) -> bool {
        self.file_drop_targets.contains_key(&widget_id)
    }

    /// Returns the registered GTypes for the widget's file drop target.
    #[doc(hidden)]
    pub fn file_drop_target_types(&self, widget_id: WidgetId) -> Option<Vec<gtk::glib::Type>> {
        self.file_drop_targets
            .get(&widget_id)
            .map(|target| target.types().to_vec())
    }

    /// Returns the registered DragAction for the widget's file drop target.
    #[doc(hidden)]
    pub fn file_drop_target_actions(&self, widget_id: WidgetId) -> Option<gtk::gdk::DragAction> {
        self.file_drop_targets
            .get(&widget_id)
            .map(|target| target.actions())
    }

    /// Returns true if a native drag source is registered for the widget.
    #[doc(hidden)]
    pub fn has_native_drag_source(&self, widget_id: WidgetId) -> bool {
        self.native_drag_sources.contains_key(&widget_id)
    }

    /// Returns the DragSourceOptions registered for the widget.
    #[doc(hidden)]
    pub fn native_drag_source_options(&self, widget_id: WidgetId) -> Option<DragSourceOptions> {
        self.native_drag_sources
            .get(&widget_id)
            .map(|(_, o)| o.clone())
    }

    /// Returns true if a native drop target is registered for the widget.
    #[doc(hidden)]
    pub fn has_native_drop_target(&self, widget_id: WidgetId) -> bool {
        self.native_drop_targets.contains_key(&widget_id)
    }

    /// Returns the DragTargetOptions registered for the widget.
    #[doc(hidden)]
    pub fn native_drop_target_options(&self, widget_id: WidgetId) -> Option<DragTargetOptions> {
        self.native_drop_targets
            .get(&widget_id)
            .map(|(_, o)| o.clone())
    }

    /// Programmatically triggers a GTK native drag session on a configured source widget.
    pub fn gtk_start_drag_session(&mut self, widget_id: WidgetId) -> GuiResult<DragSessionId> {
        let options = self
            .native_drag_sources
            .get(&widget_id)
            .map(|(_, o)| o.clone())
            .ok_or(GuiError::UnsupportedWidget("set_drag_source"))?;
        let id = self.next_drag_session_id.get().saturating_add(1);
        self.next_drag_session_id.set(id);
        let session = DragSessionId(id);
        *self.active_drag_session.borrow_mut() = Some(session);
        *self.active_drag_source.borrow_mut() = Some(widget_id);
        self.events
            .borrow_mut()
            .push_back(UiEvent::DragSessionStarted {
                widget_id,
                session,
                kinds: options.kinds,
            });
        Ok(session)
    }

    /// Programmatically simulates drag enter onto a GTK native drop target.
    pub fn gtk_drag_enter(
        &mut self,
        session: DragSessionId,
        target: WidgetId,
        position: (i32, i32),
    ) -> GuiResult<bool> {
        let Some(active) = *self.active_drag_session.borrow() else {
            return Ok(false);
        };
        if active != session {
            return Ok(false);
        }
        let Some((_, target_options)) = self.native_drop_targets.get(&target) else {
            return Err(GuiError::UnsupportedWidget("set_drag_target_options"));
        };
        let offered: Vec<String> = target_options
            .kinds
            .iter()
            .map(|k| k.mime_type().to_string())
            .collect();
        self.events.borrow_mut().push_back(UiEvent::DragEntered {
            target,
            session,
            position,
            offered,
        });
        Ok(true)
    }

    /// Programmatically simulates drag motion over a GTK native drop target.
    pub fn gtk_drag_move(
        &mut self,
        session: DragSessionId,
        target: WidgetId,
        position: (i32, i32),
    ) -> bool {
        if *self.active_drag_session.borrow() != Some(session) {
            return false;
        }
        self.events.borrow_mut().push_back(UiEvent::DragMoved {
            target,
            session,
            position,
        });
        true
    }

    /// Programmatically simulates drag exit from a GTK native drop target.
    pub fn gtk_drag_exit(&mut self, session: DragSessionId, target: WidgetId) -> bool {
        if *self.active_drag_session.borrow() != Some(session) {
            return false;
        }
        self.events
            .borrow_mut()
            .push_back(UiEvent::DragExited { target, session });
        true
    }

    /// Programmatically simulates a drop delivery onto a GTK native drop target.
    pub fn gtk_drag_drop(
        &mut self,
        session: DragSessionId,
        target: WidgetId,
        position: (i32, i32),
        payload: DragPayload,
    ) -> GuiResult<bool> {
        if *self.active_drag_session.borrow() != Some(session) {
            return Ok(false);
        }
        let Some((_, target_options)) = self.native_drop_targets.get(&target) else {
            return Err(GuiError::UnsupportedWidget("set_drag_target_options"));
        };
        *self.active_drag_session.borrow_mut() = None;
        *self.active_drag_source.borrow_mut() = None;
        self.events.borrow_mut().push_back(UiEvent::DragDropped {
            target,
            session,
            position,
            payload,
            effect: target_options.effect,
        });
        Ok(true)
    }

    /// Programmatically cancels an active GTK drag session.
    pub fn gtk_cancel_drag_session(
        &mut self,
        session: DragSessionId,
        reason: DropCancelReason,
    ) -> bool {
        if *self.active_drag_session.borrow() != Some(session) {
            return false;
        }
        *self.active_drag_session.borrow_mut() = None;
        *self.active_drag_source.borrow_mut() = None;
        self.events
            .borrow_mut()
            .push_back(UiEvent::DragCancelled { session, reason });
        true
    }

    /// Runs `update` with the programmatic-echo suppression armed.
    ///
    /// The bridges are built to report native selection/toggle changes (the
    /// user path). A `set_*` call also raises those same notifications - the
    /// widget echoing the write back - which Mock/Win32 do not record as
    /// events, so the backend's own writes run suppressed and any change
    /// the user makes afterwards still reports.
    #[allow(dead_code)]
    fn without_echo(&self, update: impl FnOnce()) {
        self.echo_suppression.set(self.echo_suppression.get() + 1);
        update();
        self.echo_suppression
            .set(self.echo_suppression.get().saturating_sub(1));
    }

    /// The column model and per-column size groups of a columned list widget;
    /// empty for lists on the shipped single-column
    /// contract. Cloned, so the caller can compose rows while holding only
    /// immutable backend state.
    fn list_column_record(&self, widget_id: WidgetId) -> (Vec<ColumnSpec>, Vec<gtk::SizeGroup>) {
        match self.list_columns.get(&widget_id) {
            Some(record) => (record.columns.clone(), record.groups.clone()),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// Checks `self.widgets` before reporting an unsupported widget operation so
    /// feature-disabled `Backend` stubs keep `WidgetNotFound`-before-`UnsupportedWidget`
    /// precedence.
    #[cfg(any(not(feature = "widgets-data"), not(feature = "widgets-choice")))]
    fn unsupported_widget_for(
        &self,
        widget_id: WidgetId,
        operation: &'static str,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Err(GuiError::UnsupportedWidget(operation))
    }

    /// Registers the `SimpleAction` behind one menu row:
    /// activation reports the shared `MenuItemSelected`, and `accel` (an
    /// already-validated GTK accelerator) becomes the row's shortcut.
    fn register_menu_action(&mut self, menu_id: MenuId, item_id: MenuItemId, accel: Option<&str>) {
        let action_name = menu_action_name(menu_id, item_id);
        let action = gtk::gio::SimpleAction::new(&action_name, None);
        let events = Rc::clone(&self.events);
        action.connect_activate(move |_, _| {
            events
                .borrow_mut()
                .push_back(UiEvent::MenuItemSelected { menu_id, item_id });
        });
        self.app.add_action(&action);
        if let Some(accel) = accel {
            self.app
                .set_accels_for_action(&format!("app.{action_name}"), &[accel]);
        }
    }

    /// Removes one row's action (and its accelerator) from the application.
    fn drop_menu_item_action(&mut self, menu_id: MenuId, item_id: MenuItemId) {
        let action_name = menu_action_name(menu_id, item_id);
        self.app
            .set_accels_for_action(&format!("app.{action_name}"), &[]);
        self.app.remove_action(&action_name);
    }

    /// Drops one menu (and everything nested under it) from the bookkeeping
    /// along with its rows' actions.
    fn drop_menu_subtree(&mut self, menu_id: MenuId) {
        let Some(menu) = self.menus.borrow_mut().remove(&menu_id) else {
            return;
        };
        for slot in menu.slots {
            match slot {
                NativeMenuSlot::Item(item_id) => {
                    self.menu_item_homes.remove(&item_id);
                    self.drop_menu_item_action(menu_id, item_id);
                }
                NativeMenuSlot::Submenu(child_id) => {
                    self.menu_parents.remove(&child_id);
                    self.drop_menu_subtree(child_id);
                }
            }
        }
    }

    /// Re-applies the box cross-axis rule to a container's direct children
    /// : a direction flip changes which axis is the cross axis, so
    /// every child that must keep its natural cross size is re-aligned.
    fn reflow_box_children_cross_alignment(&self, content: &gtk::Box) {
        for native in self.widgets.values() {
            let child = native.widget();
            if child.parent().as_ref() == Some(content.upcast_ref::<gtk::Widget>()) {
                apply_box_child_cross_alignment(content, child, native.kind());
            }
        }
    }

    /// Returns the multi-child host for `window_id`, installing a vertical
    /// box as the window's single child on first use.
    fn ensure_window_host(
        &mut self,
        window_id: WidgetId,
        window: &gtk::ApplicationWindow,
    ) -> gtk::Box {
        if let Some(host) = self.window_hosts.get(&window_id) {
            return host.clone();
        }
        let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let fixed = gtk::Fixed::new();
        // Install this layer only for fixed children; an empty expanding layer
        // would steal allocation from an unpositioned, flow-layout root.
        fixed.set_hexpand(true);
        fixed.set_vexpand(true);
        window.set_child(Some(&host));
        self.window_hosts.insert(window_id, host.clone());
        self.window_content_layers.insert(window_id, fixed);
        host
    }

    /// The positioned layer of the container that owns `content`, but only
    /// when that container already pins app-positioned children.
    ///
    /// Unlike [`Self::positioned_layer_for_content`] this never enables
    /// positioning mode, so a container whose children are all flow children
    /// keeps its native box layout.
    fn enabled_positioned_layer_for_content(&self, content: &gtk::Box) -> Option<gtk::Fixed> {
        self.widgets.values().find_map(|widget| {
            let container = widget.as_container()?;
            if container.content == *content && container.positioning_enabled {
                Some(container.positioned_layer.clone())
            } else {
                None
            }
        })
    }

    fn positioned_layer_for_content(&mut self, content: &gtk::Box) -> Option<gtk::Fixed> {
        self.widgets.values_mut().find_map(|widget| {
            let container = widget.as_container_mut()?;
            if container.content == *content {
                if !container.positioning_enabled {
                    if let Some(frame) = &container.label_frame {
                        frame.set_child(gtk::Widget::NONE);
                    } else {
                        container.scroller.set_child(gtk::Widget::NONE);
                    }
                    container
                        .overlay
                        .set_child(Some(&container.positioned_layer));
                    container.overlay.add_overlay(&container.content);
                    container
                        .overlay
                        .set_measure_overlay(&container.content, true);
                    container.content.set_hexpand(true);
                    container.content.set_vexpand(true);
                    container.content.set_halign(gtk::Align::Fill);
                    container.content.set_valign(gtk::Align::Fill);
                    container.positioned_layer.set_hexpand(true);
                    container.positioned_layer.set_vexpand(true);
                    if let Some(frame) = &container.label_frame {
                        frame.set_child(Some(&container.overlay));
                    } else {
                        container.scroller.set_child(Some(&container.overlay));
                    }
                    container.positioning_enabled = true;
                }
                sync_overlay_content_targeting(&container.content);
                Some(container.positioned_layer.clone())
            } else {
                None
            }
        })
    }

    #[cfg(feature = "widgets-data")]
    fn enable_data_list_scrolling(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(
            NativeWidget::DataList(data_list)
            | NativeWidget::ListView(data_list)
            | NativeWidget::TreeView(data_list),
        ) = self.widgets.get(&widget_id)
        else {
            return Ok(());
        };
        if data_list.scrolling {
            return Ok(());
        }

        let list = data_list.list.clone();
        let scroller = data_list.scroller.clone();
        // The scroller becomes the widget `show`/`hide` toggle; `hide` on an
        // unwrapped list also hid the scroller, so the list itself turns
        // visible here (a list hidden before its first layout pass
        // must not leave an empty, space-taking scroller).
        if !scroller.get_visible() {
            list.set_visible(true);
        }
        match list.parent() {
            Some(parent) if parent.is::<gtk::Fixed>() => {
                let fixed = parent
                    .downcast::<gtk::Fixed>()
                    .expect("checked fixed parent");
                let (x, y) = self
                    .widget_positions
                    .get(&widget_id)
                    .map(|(x, y)| (*x as f64, *y as f64))
                    .unwrap_or_else(|| fixed.child_position(&list));
                fixed.remove(&list);
                scroller.set_child(Some(&list));
                fixed.put(&scroller, x, y);
                self.refresh_fixed_content_extent(&fixed);
            }
            Some(parent) if parent.is::<gtk::Box>() => {
                let content = parent.downcast::<gtk::Box>().expect("checked box parent");
                let previous = list.prev_sibling();
                content.remove(&list);
                scroller.set_child(Some(&list));
                content.insert_child_after(&scroller, previous.as_ref());
            }
            Some(parent) if parent.is::<gtk::Paned>() => {
                let paned = parent
                    .downcast::<gtk::Paned>()
                    .expect("checked paned parent");
                if paned.start_child().as_ref() == Some(list.upcast_ref()) {
                    paned.set_start_child(gtk::Widget::NONE);
                    scroller.set_child(Some(&list));
                    scroller.add_css_class("navigation-sidebar");
                    paned.set_start_child(Some(&scroller));
                } else if paned.end_child().as_ref() == Some(list.upcast_ref()) {
                    paned.set_end_child(gtk::Widget::NONE);
                    scroller.set_child(Some(&list));
                    paned.set_end_child(Some(&scroller));
                } else {
                    return Err(GuiError::Backend(
                        "data list is not a split-pane child while enabling scrolling".to_owned(),
                    ));
                }
            }
            Some(_) => {
                #[cfg(feature = "widgets-containers")]
                let notebook_page = self.widgets.values().find_map(|widget| {
                    let NativeWidget::Tabs(notebook) = widget else {
                        return None;
                    };
                    notebook
                        .page_num(&list)
                        .map(|page| (notebook.clone(), page))
                });
                #[cfg(not(feature = "widgets-containers"))]
                let notebook_page: Option<(gtk::Notebook, u32)> = None;
                let Some((notebook, page)) = notebook_page else {
                    return Err(GuiError::Backend(
                        "data list has an unsupported parent while enabling scrolling".to_owned(),
                    ));
                };
                let label = notebook.tab_label(&list);
                let selected = notebook.current_page();
                self.without_echo(|| {
                    notebook.remove_page(Some(page));
                    scroller.set_child(Some(&list));
                    notebook.insert_page(&scroller, label.as_ref(), Some(page));
                    notebook.set_current_page(selected);
                });
            }
            None => scroller.set_child(Some(&list)),
        }

        let Some(
            NativeWidget::DataList(data_list)
            | NativeWidget::ListView(data_list)
            | NativeWidget::TreeView(data_list),
        ) = self.widgets.get_mut(&widget_id)
        else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        data_list.scrolling = true;
        // A size or min-size applied before the wrap left a height request
        // on the list equal to the viewport, so rows were packed into that
        // height instead of scrolling (taborder focus-log, and any list
        // that called `set_min_size` first).
        list.set_size_request(-1, -1);
        list.set_vexpand(false);
        list.set_hexpand(true);
        list.set_valign(gtk::Align::Start);
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    fn enable_data_list_scrolling(&mut self, _widget_id: WidgetId) -> GuiResult<()> {
        Ok(())
    }

    /// Trims a button's horizontal padding when its computed width is below
    /// the natural minimum, and restores the theme padding once it fits.
    fn fit_button_padding(&mut self, widget_id: WidgetId, tight: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !tight && !self.fit_providers.contains_key(&widget_id) {
            return Ok(());
        }
        let class = format!("native-gui-fit-{}", widget_id.0);
        let css = if tight {
            format!("button.{class}, button.{class} label, .{class} {{ min-width: 0; padding-left: 0; padding-right: 0; margin-left: 0; margin-right: 0; border-left-width: 0; border-right-width: 0; }}")
        } else {
            String::new()
        };
        if let Some(provider) = self.fit_providers.get(&widget_id) {
            provider.load_from_string(&css);
            return Ok(());
        }
        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::Backend(
                "No default GTK display available".to_owned(),
            ));
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER,
        );
        widget.widget().add_css_class(&class);
        self.fit_providers.insert(widget_id, provider);
        Ok(())
    }

    fn refresh_fixed_content_extent(&self, fixed: &gtk::Fixed) {
        let mut width = 0;
        let mut height = 0;
        let mut child = fixed.first_child();
        while let Some(native) = child {
            child = native.next_sibling();
            let stored_position = self.widgets.iter().find_map(|(id, widget)| {
                (widget.widget() == &native)
                    .then(|| self.widget_positions.get(id).copied())
                    .flatten()
            });
            let (x, y) = stored_position
                .map(|(x, y)| (x as f64, y as f64))
                .unwrap_or_else(|| fixed.child_position(&native));
            let (minimum_width, _, _, _) = native.measure(gtk::Orientation::Horizontal, -1);
            let (minimum_height, _, _, _) = native.measure(gtk::Orientation::Vertical, -1);
            width = width.max(
                (x.ceil() as i32).saturating_add(native.width_request().max(minimum_width).max(0)),
            );
            height = height.max(
                (y.ceil() as i32)
                    .saturating_add(native.height_request().max(minimum_height).max(0)),
            );
        }
        if width == 0 && height == 0 {
            fixed.set_size_request(-1, -1);
        } else {
            fixed.set_size_request(width, height);
        }
    }

    fn refresh_fixed_parent_extent(&self, widget_id: WidgetId) {
        if let Some(fixed) = self
            .widgets
            .get(&widget_id)
            .and_then(|widget| widget.widget().parent())
            .and_then(|parent| parent.downcast::<gtk::Fixed>().ok())
        {
            self.refresh_fixed_content_extent(&fixed);
        }
    }

    /// Keeps an unwrapped `Label` (`LabelWrap::None`) from widening a bounded
    /// container or `GtkFixed` layer past the window viewport.
    fn sync_bounded_label_ellipsize(
        &self,
        widget_id: WidgetId,
        always_bound: bool,
    ) -> GuiResult<()> {
        let Some(NativeWidget::Label(label)) = self.widgets.get(&widget_id) else {
            return Ok(());
        };
        let wrap = self
            .label_wrap_modes
            .get(&widget_id)
            .copied()
            .ok_or_else(|| {
                GuiError::Backend(format!(
                    "missing label wrap mode for widget {}",
                    widget_id.0
                ))
            })?;
        let bounded = always_bound || !parent_scrolls_horizontally(label.upcast_ref());
        apply_bounded_label_presentation(label, wrap, bounded);
        Ok(())
    }

    /// Rebuilds a toolbar's native composition. Shared by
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
        // Tool icons resolve through the portable art provider for the
        // active theme, so a tool strip matches `Ui::stock_icon` art.
        let mode = self
            .theme
            .as_ref()
            .map(|theme| theme.mode)
            .unwrap_or(ThemeMode::Light);

        *state.borrow_mut() = items.to_vec();
        toggles.borrow_mut().clear();
        syncing.set(true);
        while let Some(child) = root.first_child() {
            root.remove(&child);
        }
        root.add_css_class("toolbar");
        // GTK4 has no GtkToolbar overflow; wrap tools onto the next line
        // when the strip is narrower than its natural width (drawing board,
        // markdown editor). A vertical strip uses GtkBoxLayout so
        // orientation switches stay on the box.
        apply_toolbar_box_layout(&root, orientation);

        for item in items {
            match item {
                ToolbarItem::Separator => {
                    root.append(&gtk::Separator::new(gtk_toolbar_separator(orientation)));
                }
                ToolbarItem::Tool(tool) => {
                    let button = gtk::ToggleButton::new();
                    button.add_css_class("flat");
                    button.set_child(Some(&toolbar_button_child(tool, mode)?));
                    // An icon-only tool keeps its label as the tooltip source
                    // (`ToolDisplay` contract).
                    let tooltip = tool.tooltip.clone().or_else(|| {
                        (tool.display == ToolDisplay::IconOnly).then(|| tool.label.clone())
                    });
                    if let Some(tooltip) = tooltip {
                        button.set_tooltip_text(Some(&tooltip));
                    }
                    button.set_sensitive(tool.enabled);
                    button.set_visible(tool.visible);
                    button.set_active(tool.checked);
                    button.update_property(&[gtk::accessible::Property::Label(&tool.label)]);
                    let tool_id = tool.id;
                    let checkable = tool.checkable;
                    {
                        let state = Rc::clone(&state);
                        let toggles = Rc::clone(&toggles);
                        let syncing = Rc::clone(&syncing);
                        let events = Rc::clone(&events);
                        let reset = button.clone();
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
                            } else {
                                // Plain buttons must not stay depressed.
                                reset.set_active(false);
                            }
                        });
                    }
                    // Hover and right-click travel the same
                    // normalized path as clicks (Win32's hot-item and context
                    // bridges), so applications never see lane-specific tool
                    // input.
                    {
                        let enter_events = Rc::clone(&events);
                        let leave_events = Rc::clone(&events);
                        let motion = gtk::EventControllerMotion::new();
                        motion.connect_enter(move |_, _, _| {
                            emit_tool_hover(&enter_events, widget_id, Some(tool_id));
                        });
                        motion.connect_leave(move |_| {
                            emit_tool_hover(&leave_events, widget_id, None);
                        });
                        button.add_controller(motion);
                    }
                    {
                        let context_events = Rc::clone(&events);
                        let context = gtk::GestureClick::new();
                        context.set_button(3);
                        context.connect_pressed(move |_, _, _, _| {
                            emit_tool_context(&context_events, widget_id, tool_id);
                        });
                        button.add_controller(context);
                    }
                    if checkable {
                        toggles.borrow_mut().push((tool.id, button.clone()));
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

    /// Sets the placeholder / hint text on a text input control.
    pub fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-text")]
        {
            let NativeWidget::TextInput(entry) = widget else {
                return Err(GuiError::UnsupportedWidget("set_placeholder_text"));
            };
            entry.set_placeholder_text(if text.is_empty() { None } else { Some(text) });
            Ok(())
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = widget;
            let _ = text;
            Err(GuiError::UnsupportedWidget("set_placeholder_text"))
        }
    }

    /// Sets monospace font rendering on a supported widget (`TextArea`, `TextInput`, `Label`,
    /// `RichText`).
    pub fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::Monospace)?;
        match widget {
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(area) | NativeWidget::RichText(area) => {
                area.view.set_monospace(monospace);
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(entry) => {
                if monospace {
                    entry.add_css_class("monospace");
                } else {
                    entry.remove_css_class("monospace");
                }
            }
            NativeWidget::Label(label) => {
                if monospace {
                    label.add_css_class("monospace");
                } else {
                    label.remove_css_class("monospace");
                }
            }
            _ => return Err(GuiError::UnsupportedWidget("set_monospace")),
        }
        Ok(())
    }

    /// Returns the native allocation `(x, y, width, height)` relative to the
    /// widget's parent (or window). In GTK4 `widget.allocation()` includes the
    /// widget's border box, while `widget.width()`/`height()` omit Adwaita's
    /// 4px focus/padding ring on check/radio buttons.
    #[doc(hidden)]
    #[allow(deprecated)]
    pub fn native_frame(&self, widget_id: WidgetId) -> Option<(i32, i32, i32, i32)> {
        let widget = self.widgets.get(&widget_id)?.widget();
        let alloc = widget.allocation();
        let (x, y) = widget
            .parent()
            .and_then(|parent| widget.compute_point(&parent, &gtk::graphene::Point::new(0.0, 0.0)))
            .map(|p| (p.x().round() as i32, p.y().round() as i32))
            .unwrap_or((alloc.x(), alloc.y()));
        Some((
            x,
            y,
            alloc.width().max(widget.width()),
            alloc.height().max(widget.height()),
        ))
    }

    /// Captures a GTK widget by widget id to RGBA pixels without external tools.
    pub fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(native) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let widget = native.widget();
        capture_gtk_widget_rgba(widget)
    }

    /// Captures a GTK window by widget id to RGBA pixels, optionally including decorations.
    pub fn capture_window_rgba(
        &self,
        window_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(native) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        match native {
            NativeWidget::Window(window) => {
                let (w, h, pixels) = capture_gtk_widget_rgba(window.upcast_ref())?;
                if include_decorations {
                    Ok((w, h, pixels))
                } else if let Some(titlebar) = window.titlebar() {
                    let tb_h = titlebar.height().max(0) as u32;
                    if tb_h > 0 && tb_h < h {
                        let client_h = h - tb_h;
                        let start_byte = (tb_h * w * 4) as usize;
                        let client_pixels = if start_byte < pixels.len() {
                            pixels[start_byte..].to_vec()
                        } else {
                            pixels
                        };
                        Ok((w, client_h, client_pixels))
                    } else {
                        Ok((w, h, pixels))
                    }
                } else {
                    Ok((w, h, pixels))
                }
            }
            #[cfg(feature = "widgets-containers")]
            NativeWidget::AlertDialog(_) => capture_gtk_widget_rgba(native.widget()),
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::FileChooserDialog(_) => capture_gtk_widget_rgba(native.widget()),
            _ => Err(GuiError::UnsupportedWidget("capture_window")),
        }
    }

    /// BENCH-019: queries frame-pacing and presentation feedback
    /// metrics for a window from its underlying `GdkFrameClock`.
    pub fn frame_pacing_timings(&self, window_id: WidgetId) -> GuiResult<FramePacingReport> {
        let Some(native) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        let window = match native {
            NativeWidget::Window(w) => w,
            _ => return Err(GuiError::Backend("target widget is not a Window".into())),
        };

        let Some(clock) = window.frame_clock() else {
            return Err(GuiError::Backend(
                "no GdkFrameClock available for window (window may not be mapped or realized)"
                    .into(),
            ));
        };

        let start = clock.history_start();
        let end = clock.frame_counter();

        let mut sample_count = 0;
        let mut presented_frames = 0;
        let mut dropped_frames = 0;
        let mut presentation_time_available = false;
        let mut intervals = Vec::new();
        let mut last_timestamp: Option<i64> = None;
        let mut refresh_interval_us = 0;

        for counter in start..=end {
            if let Some(timings) = clock.timings(counter) {
                sample_count += 1;
                if refresh_interval_us == 0 {
                    refresh_interval_us = timings.refresh_interval();
                }

                let pres = timings.presentation_time();
                let is_complete = timings.is_complete();

                if pres > 0 {
                    presentation_time_available = true;
                    presented_frames += 1;
                    if let Some(prev) = last_timestamp {
                        let dt = pres.saturating_sub(prev);
                        if dt > 0 {
                            intervals.push(dt as f64 / 1000.0);
                        }
                    }
                    last_timestamp = Some(pres);
                } else if is_complete {
                    presented_frames += 1;
                    let frame_time = timings.frame_time();
                    if !presentation_time_available {
                        if let Some(prev) = last_timestamp {
                            let dt = frame_time.saturating_sub(prev);
                            if dt > 0 {
                                intervals.push(dt as f64 / 1000.0);
                            }
                        }
                        last_timestamp = Some(frame_time);
                    }
                } else {
                    dropped_frames += 1;
                }
            }
        }

        intervals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let percentile = |data: &[f64], pct: f64| -> f64 {
            if data.is_empty() {
                return 0.0;
            }
            let idx = ((data.len() - 1) as f64 * pct).round() as usize;
            data[idx.min(data.len() - 1)]
        };

        let interval_p50_ms = percentile(&intervals, 0.50);
        let interval_p95_ms = percentile(&intervals, 0.95);
        let interval_p99_ms = percentile(&intervals, 0.99);

        Ok(FramePacingReport {
            sample_count,
            presented_frames,
            dropped_frames,
            presentation_time_available,
            interval_p50_ms,
            interval_p95_ms,
            interval_p99_ms,
            refresh_interval_ms: refresh_interval_us as f64 / 1000.0,
            current_frame_counter: end,
        })
    }

    /// Returns the number of active system tray icons registered with this backend.
    pub fn tray_icon_count(&self) -> usize {
        self.tray_icons.len()
    }

    /// Returns whether the given tray icon exists in this backend.
    pub fn has_tray_icon(&self, id: TrayIconId) -> bool {
        self.tray_icons.contains_key(&id)
    }

    /// Returns the tooltip text of the given tray icon, if present.
    pub fn tray_icon_tooltip(&self, id: TrayIconId) -> Option<String> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.borrow().tooltip.clone())
    }

    /// Returns the menu bound to the given tray icon, if present.
    pub fn tray_icon_menu(&self, id: TrayIconId) -> Option<Option<MenuId>> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.borrow().menu)
    }

    /// Returns whether the given tray icon is visible.
    pub fn tray_icon_visible(&self, id: TrayIconId) -> Option<bool> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.borrow().visible)
    }

    /// Returns whether the tray icon has an active D-Bus SNI registration.
    pub fn tray_icon_is_registered(&self, id: TrayIconId) -> bool {
        self.tray_icons
            .get(&id)
            .is_some_and(|icon| icon.reg_id.is_some())
    }

    /// Returns the icon bytes of the given tray icon, if present.
    pub fn tray_icon_bytes(&self, id: TrayIconId) -> Option<Option<Vec<u8>>> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.borrow().icon_bytes.clone())
    }

    fn create_tray_icon_impl(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        if !is_sni_host_available() {
            return Err(GuiError::UnsupportedCapability(
                "status_notifier_item".to_owned(),
            ));
        }

        if let Some(ref bytes) = spec.icon_bytes {
            tray_bytes_to_pixmap(bytes)?;
        }

        let state = Rc::new(RefCell::new(NativeTrayState {
            id: spec.id,
            tooltip: spec.tooltip.clone(),
            menu: spec.menu,
            visible: spec.visible,
            icon_bytes: spec.icon_bytes.clone(),
        }));

        let mut reg_id = None;
        let mut menu_reg_id = None;
        let mut dbus_conn = None;

        if let Ok(conn) =
            gtk::gio::bus_get_sync(gtk::gio::BusType::Session, gtk::gio::Cancellable::NONE)
        {
            let object_path = format!("/StatusNotifierItem/native_gui_{}", spec.id.0);
            if let Ok(node_info) = gtk::gio::DBusNodeInfo::for_xml(SNI_INTERFACE_XML) {
                if let Some(interface_info) = node_info.interfaces().first() {
                    let prop_state = Rc::clone(&state);
                    let method_events = Rc::clone(&self.events);
                    let tray_id = spec.id;

                    let registered = conn
                        .register_object(&object_path, interface_info)
                        .method_call(
                            move |_conn,
                                  _sender,
                                  _path,
                                  _interface,
                                  method,
                                  _params,
                                  invocation| {
                                if method == "Activate" {
                                    method_events.borrow_mut().push_back(UiEvent::Clicked {
                                        widget_id: WidgetId(tray_id.0),
                                    });
                                } else if method == "SecondaryActivate" {
                                    method_events.borrow_mut().push_back(UiEvent::Activated {
                                        widget_id: WidgetId(tray_id.0),
                                        index: None,
                                    });
                                } else if method == "ContextMenu" {
                                    method_events.borrow_mut().push_back(UiEvent::Clicked {
                                        widget_id: WidgetId(tray_id.0),
                                    });
                                }
                                invocation.return_value(None);
                            },
                        )
                        .property(
                            move |_conn,
                                  _sender,
                                  _path,
                                  _interface,
                                  property|
                                  -> gtk::glib::Variant {
                                let b = prop_state.borrow();
                                match property {
                                    "Category" => gtk::glib::Variant::from("ApplicationStatus"),
                                    "Id" => gtk::glib::Variant::from(
                                        format!("native_gui_tray_{}", b.id.0).as_str(),
                                    ),
                                    "Title" => gtk::glib::Variant::from(b.tooltip.as_str()),
                                    "Status" => gtk::glib::Variant::from(if b.visible {
                                        "Active"
                                    } else {
                                        "Passive"
                                    }),
                                    "WindowId" => 0i32.to_variant(),
                                    "ItemIsMenu" => false.to_variant(),
                                    "Menu" => {
                                        if b.menu.is_some() {
                                            gtk::glib::Variant::from(
                                                gtk::glib::variant::ObjectPath::try_from(format!(
                                                    "/StatusNotifierItem/native_gui_{}/Menu",
                                                    b.id.0
                                                ))
                                                .unwrap(),
                                            )
                                        } else {
                                            gtk::glib::Variant::from(
                                                gtk::glib::variant::ObjectPath::try_from(
                                                    "/NO_DBUSMENU",
                                                )
                                                .unwrap(),
                                            )
                                        }
                                    }
                                    "ToolTip" => {
                                        let empty_pixmap: Vec<(i32, i32, Vec<u8>)> = Vec::new();
                                        let tuple = ("", empty_pixmap, b.tooltip.as_str(), "");
                                        tuple.to_variant()
                                    }
                                    "IconPixmap" => {
                                        if let Some(ref bytes) = b.icon_bytes {
                                            if let Ok(pixmap) = tray_bytes_to_pixmap(bytes) {
                                                vec![pixmap].to_variant()
                                            } else {
                                                default_stock_tray_pixmap().to_variant()
                                            }
                                        } else {
                                            default_stock_tray_pixmap().to_variant()
                                        }
                                    }
                                    "IconName" => {
                                        if let Ok(name) = std::env::var("NATIVE_GUI_TRAY_ICON_NAME")
                                        {
                                            name.to_variant()
                                        } else {
                                            "".to_variant()
                                        }
                                    }
                                    _ => gtk::glib::Variant::from(""),
                                }
                            },
                        )
                        .build();

                    if let Ok(rid) = registered {
                        let _ = conn.call_sync(
                            Some("org.kde.StatusNotifierWatcher"),
                            "/StatusNotifierWatcher",
                            "org.kde.StatusNotifierWatcher",
                            "RegisterStatusNotifierItem",
                            Some(&(object_path.as_str(),).to_variant()),
                            None,
                            gtk::gio::DBusCallFlags::NONE,
                            1000,
                            gtk::gio::Cancellable::NONE,
                        );
                        reg_id = Some(rid);
                        dbus_conn = Some(conn.clone());
                    }
                }
            }

            // Register com.canonical.dbusmenu object on the session bus
            let menu_object_path = format!("/StatusNotifierItem/native_gui_{}/Menu", spec.id.0);
            if let Ok(dbusmenu_node_info) = gtk::gio::DBusNodeInfo::for_xml(DBUSMENU_INTERFACE_XML)
            {
                if let Some(dbusmenu_iface) = dbusmenu_node_info.interfaces().first() {
                    let dbusmenu_state = Rc::clone(&state);
                    let dbusmenu_events = Rc::clone(&self.events);
                    let dbusmenu_menus = Rc::clone(&self.menus);

                    let registered_menu = conn
                        .register_object(&menu_object_path, dbusmenu_iface)
                        .method_call(
                            move |_conn, _sender, _path, _interface, method, params, invocation| {
                                match method {
                                    "GetLayout" => {
                                        let bound_menu = dbusmenu_state.borrow().menu;
                                        let menus = dbusmenu_menus.borrow();
                                        let layout = build_dbusmenu_layout(&menus, bound_menu);
                                        let tuple = (1u32, layout);
                                        invocation.return_value(Some(&tuple.to_variant()));
                                    }
                                    "Event" => {
                                        if let Some((id, event_id, _data, _ts)) =
                                            params.get::<(i32, String, gtk::glib::Variant, u32)>()
                                        {
                                            if event_id == "clicked" {
                                                let item_id = MenuItemId(id as u64);
                                                let bound_menu = dbusmenu_state
                                                    .borrow()
                                                    .menu
                                                    .unwrap_or(MenuId(0));
                                                dbusmenu_events.borrow_mut().push_back(
                                                    UiEvent::MenuItemSelected {
                                                        menu_id: bound_menu,
                                                        item_id,
                                                    },
                                                );
                                            }
                                        }
                                        invocation.return_value(None);
                                    }
                                    "EventGroup" => {
                                        if let Some((events,)) = params
                                            .get::<(Vec<(i32, String, gtk::glib::Variant, u32)>,)>()
                                        {
                                            for (id, event_id, _data, _ts) in events {
                                                if event_id == "clicked" {
                                                    let item_id = MenuItemId(id as u64);
                                                    let bound_menu = dbusmenu_state
                                                        .borrow()
                                                        .menu
                                                        .unwrap_or(MenuId(0));
                                                    dbusmenu_events.borrow_mut().push_back(
                                                        UiEvent::MenuItemSelected {
                                                            menu_id: bound_menu,
                                                            item_id,
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                        let errors: Vec<i32> = Vec::new();
                                        invocation.return_value(Some(&(errors,).to_variant()));
                                    }
                                    "AboutToShow" => {
                                        invocation.return_value(Some(&(false,).to_variant()));
                                    }
                                    "AboutToShowGroup" => {
                                        let updates: Vec<i32> = Vec::new();
                                        let errors: Vec<i32> = Vec::new();
                                        invocation
                                            .return_value(Some(&(updates, errors).to_variant()));
                                    }
                                    "GetGroupProperties" => {
                                        let mut group_props: Vec<(
                                            i32,
                                            std::collections::HashMap<String, gtk::glib::Variant>,
                                        )> = Vec::new();
                                        if let Some((ids, property_names)) =
                                            params.get::<(Vec<i32>, Vec<String>)>()
                                        {
                                            let menus = dbusmenu_menus.borrow();
                                            for id in ids {
                                                if let Some(mut props) =
                                                    get_dbusmenu_item_props(&menus, id)
                                                {
                                                    if !property_names.is_empty() {
                                                        props.retain(|k, _| {
                                                            property_names.contains(k)
                                                        });
                                                    }
                                                    group_props.push((id, props));
                                                }
                                            }
                                        }
                                        invocation.return_value(Some(&(group_props,).to_variant()));
                                    }
                                    "GetProperty" => {
                                        let mut result = "".to_variant();
                                        if let Some((id, name)) = params.get::<(i32, String)>() {
                                            let menus = dbusmenu_menus.borrow();
                                            if let Some(props) = get_dbusmenu_item_props(&menus, id)
                                            {
                                                if let Some(val) = props.get(&name) {
                                                    result = val.clone();
                                                }
                                            }
                                        }
                                        invocation.return_value(Some(&(result,).to_variant()));
                                    }
                                    _ => {
                                        invocation.return_value(None);
                                    }
                                }
                            },
                        )
                        .property(
                            move |_conn,
                                  _sender,
                                  _path,
                                  _interface,
                                  property|
                                  -> gtk::glib::Variant {
                                match property {
                                    "Version" => 3u32.to_variant(),
                                    "TextDirection" => "ltr".to_variant(),
                                    "Status" => "normal".to_variant(),
                                    "IconThemePath" => Vec::<String>::new().to_variant(),
                                    _ => "".to_variant(),
                                }
                            },
                        )
                        .build();

                    if let Ok(mrid) = registered_menu {
                        menu_reg_id = Some(mrid);
                    }
                }
            }
        }

        self.tray_icons.insert(
            spec.id,
            NativeTrayIcon {
                state,
                reg_id,
                menu_reg_id,
                dbus_conn,
            },
        );

        Ok(spec.id)
    }

    fn destroy_tray_icon_impl(&mut self, id: TrayIconId) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.remove(&id) else {
            return Ok(());
        };
        if let Some(conn) = &icon.dbus_conn {
            if let Some(reg_id) = icon.reg_id {
                let _ = conn.unregister_object(reg_id);
            }
            if let Some(menu_reg_id) = icon.menu_reg_id {
                let _ = conn.unregister_object(menu_reg_id);
            }
        }
        Ok(())
    }

    fn set_tray_icon_tooltip_impl(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        icon.state.borrow_mut().tooltip = tooltip.to_owned();
        if let Some(conn) = &icon.dbus_conn {
            let path = format!("/StatusNotifierItem/native_gui_{}", id.0);
            let _ = conn.emit_signal(
                None,
                &path,
                "org.kde.StatusNotifierItem",
                "NewToolTip",
                None,
            );
            let _ = conn.emit_signal(None, &path, "org.kde.StatusNotifierItem", "NewTitle", None);
        }
        Ok(())
    }

    fn set_tray_icon_menu_impl(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        icon.state.borrow_mut().menu = menu;
        if let Some(conn) = &icon.dbus_conn {
            let path = format!("/StatusNotifierItem/native_gui_{}", id.0);
            let _ = conn.emit_signal(None, &path, "org.kde.StatusNotifierItem", "NewMenu", None);
            let menu_path = format!("/StatusNotifierItem/native_gui_{}/Menu", id.0);
            let _ = conn.emit_signal(
                None,
                &menu_path,
                "com.canonical.dbusmenu",
                "LayoutUpdated",
                Some(&(1u32, 0i32).to_variant()),
            );
        }
        Ok(())
    }

    fn notify_tray_menu_updated(&self, menu_id: MenuId) {
        for icon in self.tray_icons.values() {
            if icon.state.borrow().menu == Some(menu_id) {
                if let Some(conn) = &icon.dbus_conn {
                    let id = icon.state.borrow().id;
                    let menu_path = format!("/StatusNotifierItem/native_gui_{}/Menu", id.0);
                    let _ = conn.emit_signal(
                        None,
                        &menu_path,
                        "com.canonical.dbusmenu",
                        "LayoutUpdated",
                        Some(&(1u32, 0i32).to_variant()),
                    );
                }
            }
        }
    }

    fn set_tray_icon_visible_impl(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        icon.state.borrow_mut().visible = visible;
        if let Some(conn) = &icon.dbus_conn {
            let path = format!("/StatusNotifierItem/native_gui_{}", id.0);
            let status = if visible { "Active" } else { "Passive" };
            let _ = conn.emit_signal(
                None,
                &path,
                "org.kde.StatusNotifierItem",
                "NewStatus",
                Some(&(status,).to_variant()),
            );
        }
        Ok(())
    }

    /// Replaces the tray icon image pixels.
    pub fn set_tray_icon_icon_impl(
        &mut self,
        id: TrayIconId,
        icon_bytes: Option<Vec<u8>>,
    ) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        if let Some(ref bytes) = icon_bytes {
            tray_bytes_to_pixmap(bytes)?;
        }
        icon.state.borrow_mut().icon_bytes = icon_bytes;
        if let Some(conn) = &icon.dbus_conn {
            let path = format!("/StatusNotifierItem/native_gui_{}", id.0);
            let _ = conn.emit_signal(None, &path, "org.kde.StatusNotifierItem", "NewIcon", None);
        }
        Ok(())
    }

    // --- Window Capabilities ---

    /// Reports extended window capabilities on GTK4.
    pub fn window_capabilities(&self) -> WindowCapabilities {
        if std::env::var("NATIVE_GUI_DISABLE_EXTENDED_WINDOWS").is_ok_and(|val| val == "1") {
            return WindowCapabilities::none();
        }
        WindowCapabilities {
            anchored_popups: false,
            popup_focus_dismissal: false,
            transient_ownership: true,
            undecorated: true,
            always_on_top: false,
            uniform_translucency: true,
            shape_rounded: false,
            shape_region: false,
            show_fade: false,
            show_slide: false,
        }
    }

    /// Applies extended window options to an existing top-level GTK window.
    pub fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        let window = match self.widgets.get(&widget_id) {
            Some(NativeWidget::Window(win)) => win.clone(),
            Some(_) => return Err(GuiError::UnsupportedWidget("set_window_options")),
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };

        let caps = self.window_capabilities();
        if !options.decorations && !caps.undecorated {
            return Err(GuiError::UnsupportedCapability(
                "window_undecorated".to_owned(),
            ));
        }
        if options.stacking == Stacking::AlwaysOnTop && !caps.always_on_top {
            return Err(GuiError::UnsupportedCapability(
                "window_always_on_top".to_owned(),
            ));
        }
        if options.opacity < 1.0 && !caps.uniform_translucency {
            return Err(GuiError::UnsupportedCapability("window_opacity".to_owned()));
        }
        if let WindowShape::Rounded { .. } = options.shape {
            if !caps.shape_rounded {
                return Err(GuiError::UnsupportedCapability(
                    "window_shape_rounded".to_owned(),
                ));
            }
        }
        if options.role == WindowRole::Popup && !caps.anchored_popups {
            return Err(GuiError::UnsupportedCapability("window_popup".to_owned()));
        }
        if options.show_effect != ShowEffect::None && !caps.show_fade {
            return Err(GuiError::UnsupportedCapability(
                "window_show_effect".to_owned(),
            ));
        }
        if options.hide_effect != ShowEffect::None {
            return Err(GuiError::UnsupportedCapability(
                "window_hide_effect".to_owned(),
            ));
        }

        // 1. Transient ownership
        if let Some(old_parent) = self.transient_parents.remove(&widget_id) {
            let _ = old_parent;
            window.set_transient_for(None::<&gtk::Window>);
        }
        if let Some(parent_id) = options.transient_for {
            let parent_window = match self.widgets.get(&parent_id) {
                Some(NativeWidget::Window(parent_win)) => parent_win.clone(),
                Some(_) => return Err(GuiError::UnsupportedWidget("transient_for")),
                None => return Err(GuiError::WidgetNotFound(parent_id.0)),
            };
            window.set_transient_for(Some(&parent_window));
            self.transient_parents.insert(widget_id, parent_id);
        }

        // 2. Decorations
        window.set_decorated(options.decorations);

        // 3. Opacity
        let alpha = (options.opacity as f64).clamp(0.0, 1.0);
        window.set_opacity(alpha);

        self.window_options.insert(widget_id, *options);
        Ok(())
    }

    /// Returns the options last applied to a window, if recorded.
    pub fn window_options(&self, widget_id: WidgetId) -> Option<WindowOptions> {
        self.window_options.get(&widget_id).copied()
    }

    /// Hides a popup without synthesizing user-dismissal events.
    pub fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.hide(widget_id)
    }

    // --- Timers ---

    /// Reports native timer capabilities on GTK.
    pub fn timer_capabilities(&self) -> TimerCapabilities {
        if std::env::var("NATIVE_GUI_DISABLE_TIMERS").is_ok_and(|val| val == "1") {
            return TimerCapabilities::none();
        }
        TimerCapabilities {
            timers: true,
            widget_timers: true,
        }
    }

    /// Starts a standalone one-shot or repeating timer.
    pub fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        let caps = self.timer_capabilities();
        if !caps.timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        spec.validate()?;
        if self.timers.contains_key(&timer) {
            return Err(GuiError::Backend(format!(
                "Timer already exists: {}",
                timer.0
            )));
        }
        let now = Instant::now();
        let deadline = now
            .checked_add(spec.first_delay)
            .ok_or_else(|| GuiError::Backend("Timer deadline overflow".to_owned()))?;
        self.timers.insert(
            timer,
            GtkTimer {
                spec,
                started_at: now,
                deadline,
                widget_scope: None,
            },
        );
        let wake = gtk::glib::MainContext::default();
        gtk::glib::timeout_add_local_once(spec.first_delay, move || {
            wake.wakeup();
        });
        Ok(())
    }

    /// Starts a timer bound to a widget lifecycle.
    pub fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        let caps = self.timer_capabilities();
        if !caps.timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        if !caps.widget_timers {
            return Err(GuiError::UnsupportedCapability("widget_timer".to_owned()));
        }
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        spec.validate()?;
        if self.timers.contains_key(&timer) {
            return Err(GuiError::Backend(format!(
                "Timer already exists: {}",
                timer.0
            )));
        }
        let now = Instant::now();
        let deadline = now
            .checked_add(spec.first_delay)
            .ok_or_else(|| GuiError::Backend("Timer deadline overflow".to_owned()))?;
        self.timers.insert(
            timer,
            GtkTimer {
                spec,
                started_at: now,
                deadline,
                widget_scope: Some((widget_id, stop_policy)),
            },
        );
        let wake = gtk::glib::MainContext::default();
        gtk::glib::timeout_add_local_once(spec.first_delay, move || {
            wake.wakeup();
        });
        Ok(())
    }

    /// Cancels a live timer id.
    pub fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        if self.timers.remove(&timer).is_some() {
            Ok(())
        } else {
            Err(GuiError::Backend(format!("Timer not found: {}", timer.0)))
        }
    }

    /// Advances and services any due timers, queueing `UiEvent::TimerFired` events.
    pub fn service_due_timers(&mut self) -> GuiResult<()> {
        let now = Instant::now();
        let mut due: Vec<(TimerId, GtkTimer)> = self
            .timers
            .iter()
            .filter_map(|(&id, &timer)| (timer.deadline <= now).then_some((id, timer)))
            .collect();
        due.sort_by(|(id_a, a), (id_b, b)| {
            a.deadline.cmp(&b.deadline).then_with(|| id_a.cmp(id_b))
        });

        for (id, timer) in due {
            if !self.timers.contains_key(&id) {
                continue;
            }
            let elapsed = now.saturating_duration_since(timer.started_at);
            if let Some(interval) = timer.spec.interval {
                if interval.is_zero() {
                    self.timers.remove(&id);
                    continue;
                }
                if timer.spec.coalesce {
                    let overdue = now.saturating_duration_since(timer.deadline);
                    let missed = (overdue.as_nanos() / interval.as_nanos()) as u32;
                    let steps = (missed as u64) + 1;
                    if let Some(next_deadline) = timer
                        .deadline
                        .checked_add(interval.saturating_mul(steps as u32))
                    {
                        if let Some(stored) = self.timers.get_mut(&id) {
                            stored.deadline = next_deadline;
                        }
                        let wake = gtk::glib::MainContext::default();
                        let remaining = next_deadline.saturating_duration_since(now);
                        gtk::glib::timeout_add_local_once(remaining, move || {
                            wake.wakeup();
                        });
                    } else {
                        self.timers.remove(&id);
                    }
                    self.events.borrow_mut().push_back(UiEvent::TimerFired {
                        timer: id,
                        elapsed,
                        missed,
                    });
                } else {
                    if let Some(next_deadline) = timer.deadline.checked_add(interval) {
                        if let Some(stored) = self.timers.get_mut(&id) {
                            stored.deadline = next_deadline;
                        }
                        let wake = gtk::glib::MainContext::default();
                        let remaining = next_deadline.saturating_duration_since(now);
                        gtk::glib::timeout_add_local_once(remaining, move || {
                            wake.wakeup();
                        });
                    } else {
                        self.timers.remove(&id);
                    }
                    self.events.borrow_mut().push_back(UiEvent::TimerFired {
                        timer: id,
                        elapsed,
                        missed: 0,
                    });
                }
            } else {
                self.timers.remove(&id);
                self.events.borrow_mut().push_back(UiEvent::TimerFired {
                    timer: id,
                    elapsed,
                    missed: 0,
                });
            }
        }
        Ok(())
    }
}

const SNI_INTERFACE_XML: &str = r#"<node>
  <interface name="org.kde.StatusNotifierItem">
    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="WindowId" type="i" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
    <property name="IconPixmap" type="a(iiay)" access="read"/>
    <property name="IconName" type="s" access="read"/>
    <method name="ContextMenu">
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="Activate">
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="SecondaryActivate">
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="Scroll">
      <arg type="i" name="delta" direction="in"/>
      <arg type="s" name="orientation" direction="in"/>
    </method>
    <signal name="NewTitle"/>
    <signal name="NewIcon"/>
    <signal name="NewAttentionIcon"/>
    <signal name="NewOverlayIcon"/>
    <signal name="NewToolTip"/>
    <signal name="NewStatus">
      <arg type="s" name="status"/>
    </signal>
    <signal name="NewMenu"/>
  </interface>
</node>"#;

const DBUSMENU_INTERFACE_XML: &str = r#"<node>
  <interface name="com.canonical.dbusmenu">
    <property name="Version" type="u" access="read"/>
    <property name="TextDirection" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconThemePath" type="as" access="read"/>
    <method name="GetLayout">
      <arg type="i" name="parentId" direction="in"/>
      <arg type="i" name="recursionDepth" direction="in"/>
      <arg type="as" name="propertyNames" direction="in"/>
      <arg type="u" name="revision" direction="out"/>
      <arg type="(ia{sv}av)" name="layout" direction="out"/>
    </method>
    <method name="GetGroupProperties">
      <arg type="ai" name="ids" direction="in"/>
      <arg type="as" name="propertyNames" direction="in"/>
      <arg type="a(ia{sv})" name="properties" direction="out"/>
    </method>
    <method name="GetProperty">
      <arg type="i" name="id" direction="in"/>
      <arg type="s" name="name" direction="in"/>
      <arg type="v" name="value" direction="out"/>
    </method>
    <method name="Event">
      <arg type="i" name="id" direction="in"/>
      <arg type="s" name="eventId" direction="in"/>
      <arg type="v" name="data" direction="in"/>
      <arg type="u" name="timestamp" direction="in"/>
    </method>
    <method name="EventGroup">
      <arg type="a(isvu)" name="events" direction="in"/>
      <arg type="ai" name="idErrors" direction="out"/>
    </method>
    <method name="AboutToShow">
      <arg type="i" name="id" direction="in"/>
      <arg type="b" name="needUpdate" direction="out"/>
    </method>
    <method name="AboutToShowGroup">
      <arg type="ai" name="ids" direction="in"/>
      <arg type="ai" name="updatesNeeded" direction="out"/>
      <arg type="ai" name="idErrors" direction="out"/>
    </method>
    <signal name="ItemsPropertiesUpdated">
      <arg type="a(ia{sv})" name="updatedProps"/>
      <arg type="a(ias)" name="removedProps"/>
    </signal>
    <signal name="LayoutUpdated">
      <arg type="u" name="revision"/>
      <arg type="i" name="parent"/>
    </signal>
    <signal name="ItemActivationRequested">
      <arg type="i" name="id"/>
      <arg type="u" name="timestamp"/>
    </signal>
  </interface>
</node>"#;

fn default_stock_tray_pixmap() -> Vec<(i32, i32, Vec<u8>)> {
    const SIDE: usize = 24;
    let mut argb = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let in_bounds = (2..=21).contains(&x) && (2..=21).contains(&y);
            let corner = (x == 2 || x == 21) && (y == 2 || y == 21);
            if !in_bounds || corner {
                argb.extend_from_slice(&[0, 0, 0, 0]);
            } else if y <= 6 {
                if y == 4 && x == 5 {
                    argb.extend_from_slice(&[255, 239, 68, 68]);
                } else if y == 4 && x == 8 {
                    argb.extend_from_slice(&[255, 245, 158, 11]);
                } else if y == 4 && x == 11 {
                    argb.extend_from_slice(&[255, 16, 185, 129]);
                } else {
                    argb.extend_from_slice(&[255, 30, 41, 59]);
                }
            } else if x == 2 || x == 21 || y == 21 {
                argb.extend_from_slice(&[255, 51, 65, 85]);
            } else if (y == 11 || y == 12) && (6..=17).contains(&x) {
                argb.extend_from_slice(&[255, 59, 130, 246]);
            } else if (y == 15 || y == 16) && (6..=14).contains(&x) {
                argb.extend_from_slice(&[255, 96, 165, 250]);
            } else {
                argb.extend_from_slice(&[255, 248, 250, 252]);
            }
        }
    }
    vec![(SIDE as i32, SIDE as i32, argb)]
}

fn build_dbusmenu_children(
    menus: &HashMap<MenuId, NativeMenu>,
    menu_id: MenuId,
) -> Vec<gtk::glib::Variant> {
    let mut children_variants = Vec::new();
    if let Some(menu) = menus.get(&menu_id) {
        for slot in &menu.slots {
            match slot {
                NativeMenuSlot::Item(item_id) => {
                    if let Some(entry) = menu.entries.get(item_id) {
                        let mut props: std::collections::HashMap<&str, gtk::glib::Variant> =
                            std::collections::HashMap::new();
                        props.insert("label", gtk::glib::Variant::from(entry.text.as_str()));
                        props.insert("enabled", gtk::glib::Variant::from(entry.enabled));
                        props.insert("visible", gtk::glib::Variant::from(true));
                        let empty_children: Vec<gtk::glib::Variant> = Vec::new();
                        let item_tuple = (entry.item_id.0 as i32, props, empty_children);
                        children_variants.push(item_tuple.to_variant());
                    }
                }
                NativeMenuSlot::Submenu(sub_id) => {
                    let label = menu.submenus.get(sub_id).map(String::as_str).unwrap_or("");
                    let mut props: std::collections::HashMap<&str, gtk::glib::Variant> =
                        std::collections::HashMap::new();
                    props.insert("label", gtk::glib::Variant::from(label));
                    props.insert("children-display", gtk::glib::Variant::from("submenu"));
                    props.insert("enabled", gtk::glib::Variant::from(true));
                    props.insert("visible", gtk::glib::Variant::from(true));

                    let sub_children = build_dbusmenu_children(menus, *sub_id);
                    let sub_tuple = (sub_id.0 as i32, props, sub_children);
                    children_variants.push(sub_tuple.to_variant());
                }
            }
        }
    }
    children_variants
}

fn get_dbusmenu_item_props(
    menus: &HashMap<MenuId, NativeMenu>,
    id: i32,
) -> Option<std::collections::HashMap<String, gtk::glib::Variant>> {
    if id == 0 {
        let mut props = std::collections::HashMap::new();
        props.insert(
            "children-display".to_string(),
            gtk::glib::Variant::from("submenu"),
        );
        return Some(props);
    }
    let target_item_id = MenuItemId(id as u64);
    let target_menu_id = MenuId(id as u64);
    for menu in menus.values() {
        if let Some(entry) = menu.entries.get(&target_item_id) {
            let mut props = std::collections::HashMap::new();
            props.insert(
                "label".to_string(),
                gtk::glib::Variant::from(entry.text.as_str()),
            );
            props.insert(
                "enabled".to_string(),
                gtk::glib::Variant::from(entry.enabled),
            );
            props.insert("visible".to_string(), gtk::glib::Variant::from(true));
            return Some(props);
        }
        if let Some(label) = menu.submenus.get(&target_menu_id) {
            let mut props = std::collections::HashMap::new();
            props.insert(
                "label".to_string(),
                gtk::glib::Variant::from(label.as_str()),
            );
            props.insert(
                "children-display".to_string(),
                gtk::glib::Variant::from("submenu"),
            );
            props.insert("enabled".to_string(), gtk::glib::Variant::from(true));
            props.insert("visible".to_string(), gtk::glib::Variant::from(true));
            return Some(props);
        }
    }
    None
}

fn build_dbusmenu_layout(
    menus: &HashMap<MenuId, NativeMenu>,
    menu_id: Option<MenuId>,
) -> (
    i32,
    std::collections::HashMap<&'static str, gtk::glib::Variant>,
    Vec<gtk::glib::Variant>,
) {
    let children_variants = match menu_id {
        Some(id) => build_dbusmenu_children(menus, id),
        None => Vec::new(),
    };
    let mut root_props: std::collections::HashMap<&'static str, gtk::glib::Variant> =
        std::collections::HashMap::new();
    root_props.insert("children-display", gtk::glib::Variant::from("submenu"));
    (0i32, root_props, children_variants)
}

fn is_sni_host_available() -> bool {
    if std::env::var("NATIVE_GUI_DISABLE_SYSTEM_TRAY").is_ok() {
        return false;
    }
    if std::env::var("NATIVE_GUI_FORCE_STATUS_NOTIFIER_HOST").is_ok() {
        return true;
    }
    let Ok(conn) = gtk::gio::bus_get_sync(gtk::gio::BusType::Session, gtk::gio::Cancellable::NONE)
    else {
        return false;
    };
    let Ok(owner) = conn.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "GetNameOwner",
        Some(&("org.kde.StatusNotifierWatcher",).to_variant()),
        gtk::glib::VariantTy::new("(s)").ok(),
        gtk::gio::DBusCallFlags::NONE,
        500,
        gtk::gio::Cancellable::NONE,
    ) else {
        return false;
    };
    !owner.to_string().is_empty()
}

const TRAY_ICON_MAX_SIDE: u32 = 256;

fn tray_rgba_side(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty()
        || !bytes.len().is_multiple_of(4)
        || bytes.len() > (TRAY_ICON_MAX_SIDE * TRAY_ICON_MAX_SIDE * 4) as usize
    {
        return None;
    }
    let pixels = (bytes.len() / 4) as u32;
    let side = (pixels as f64).sqrt().round() as u32;
    (side > 0 && side <= TRAY_ICON_MAX_SIDE && side * side == pixels).then_some(side)
}

fn tray_bytes_to_pixmap(bytes: &[u8]) -> GuiResult<(i32, i32, Vec<u8>)> {
    let side = tray_rgba_side(bytes)
        .ok_or_else(|| GuiError::Backend("Invalid tray icon dimensions".to_owned()))?;
    let mut argb = Vec::with_capacity(bytes.len());
    for &[r, g, b, a] in bytes.as_chunks::<4>().0 {
        argb.push(a);
        argb.push(r);
        argb.push(g);
        argb.push(b);
    }
    Ok((side as i32, side as i32, argb))
}

/// Locates the input-method context a standard text control uses. `GtkEntry`
/// keeps its text in an internal `GtkText` child and `GtkTextView` handles its
/// own editing, but both create a `GtkIMMulticontext` and attach it to an
/// internal `GtkEventControllerKey` that is registered with
/// `gtk_widget_add_controller` (verified against the GTK 4.6/4.12/4.16
/// sources), so the controller list exposes GTK's own context. The backend
/// only observes that context instead of installing a second one, which would
/// fight over the platform IME.
#[allow(dead_code)]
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
/// the keyboard `Char`/`CompositionChanged` events (extended to the
/// standard text controls). One `Char` is reported per commit;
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

/// Reports the settled value of a text control as `UiEvent::TextChanged`.
/// `GtkEntry::set_text` fires `changed` once for its internal delete
/// step and once for the insert, while Win32's `WM_SETTEXT` and the Mock
/// backend report the settled value once; emitting the transient intermediate
/// state made the GTK lane inconsistent with every other lane, so per-iteration
/// bursts coalesce into one event carrying the final text.
#[allow(dead_code)]
fn bridge_text_changes(
    widget_id: WidgetId,
    events: &Rc<RefCell<VecDeque<UiEvent>>>,
    pending: &Rc<RefCell<Option<String>>>,
    text: String,
) {
    let first_change = pending.borrow().is_none();
    *pending.borrow_mut() = Some(text);
    if first_change {
        let events = Rc::clone(events);
        let pending = Rc::clone(pending);
        gtk::glib::idle_add_local_once(move || {
            if let Some(text) = pending.borrow_mut().take() {
                events
                    .borrow_mut()
                    .push_back(UiEvent::TextChanged { widget_id, text });
            }
        });
    }
}

/// The GTK `TextInput` completion mapping.
///
/// `GtkEntryCompletion` and its `GtkListStore` source are deprecated since
/// GTK 4.10 — without a drop-in replacement (GTK points applications at
/// custom popup implementations) — but they remain the supported entry
/// completion control on every GTK 4 release, so the lane keeps the mapping
/// the roadmap fixes (`docs/widget-expansion-roadmap.md`, "TextInput
/// completion") and allows the deprecation here. The shared model stays
/// untouched: this module only owns the native wiring.
#[allow(deprecated, dead_code)]
mod text_completion {
    use super::*;
    use gtk::glib::SignalHandlerId;

    /// The completion wiring installed on one `TextInput`.
    ///
    /// `session` tracks the shared popup-session contract: it turns on when
    /// the stored list has a match for the current text (Escape, a focus
    /// leave, or a match-less text change then reports
    /// `UiEvent::SuggestionDismissed` exactly once, and a commit reports
    /// `UiEvent::SuggestionSelected` instead). `composing` carries the IME guard: while a preedit
    /// is active the popup stays non-interactive
    /// so Enter/Escape/navigation belong to the composition.
    pub(super) struct NativeCompletion {
        pub(super) completion: gtk::EntryCompletion,
        changed_handler: SignalHandlerId,
        escape: gtk::EventControllerKey,
        focus: gtk::EventControllerFocus,
    }

    impl NativeCompletion {
        /// Detaches the wiring from `entry` (list replacement or empty list).
        pub(super) fn detach(self, entry: &gtk::Entry) {
            entry.disconnect(self.changed_handler);
            entry.remove_controller(&self.escape);
            entry.remove_controller(&self.focus);
            entry.set_completion(None::<&gtk::EntryCompletion>);
        }
    }

    /// Whether a stored item matches the query: case-insensitive `starts_with`
    /// on the trimmed text, the lane-owned filter the shared design fixes.
    pub(super) fn completion_item_matches(item: &str, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        !query.is_empty() && item.to_lowercase().starts_with(&query)
    }

    /// Applies the IME guard: while a preedit is active the popup is
    /// switched off (`popup-completion` false), so no completion key handling
    /// competes with the composition; it is restored when the preedit ends.
    pub(super) fn apply_ime_guard(completion: &gtk::EntryCompletion, composing: bool) {
        completion.set_popup_completion(!composing);
    }

    /// Builds the completion for `entry` over a one-column `GtkListStore`.
    pub(super) fn build(
        entry: &gtk::Entry,
        widget_id: WidgetId,
        items: &[String],
        events: &Rc<RefCell<VecDeque<UiEvent>>>,
    ) -> NativeCompletion {
        let store = gtk::ListStore::new(&[gtk::glib::Type::STRING]);
        for item in items {
            store.insert_with_values(None, &[(0, item)]);
        }

        let completion = gtk::EntryCompletion::new();
        completion.set_model(Some(&store));
        completion.set_text_column(0);
        // The shared contract: inline ("ghost text") completion stays off,
        // the popup is the only surface.
        completion.set_inline_completion(false);
        completion.set_popup_completion(true);

        let session = Rc::new(Cell::new(false));
        let composing = Rc::new(Cell::new(false));

        // Lane-owned filter: the same predicate the session tracking uses, so
        // a non-empty match set always shows a row and an empty one never does.
        {
            let store = store.clone();
            completion.set_match_func(move |_completion, key, iter| {
                let item: String = store.get(iter, 0);
                completion_item_matches(&item, key)
            });
        }

        // Commit bridge: a selection is a notification, not a model write,
        // so the default text replacement is suppressed
        // (`Propagation::Stop`) and the application applies the accepted text
        // through `Ui::set_text`.
        {
            let session = Rc::clone(&session);
            let events = Rc::clone(events);
            completion.connect_match_selected(move |_completion, model, iter| {
                let text: String = model.get(iter, 0);
                session.set(false);
                events
                    .borrow_mut()
                    .push_back(UiEvent::SuggestionSelected { widget_id, text });
                gtk::glib::Propagation::Stop
            });
        }

        // Dismissal bridge: Escape, a focus leave, or a text change that
        // empties the match set closes the session exactly once. A text
        // change that still matches keeps it open (the popup stays up).
        let changed_handler = {
            let session = Rc::clone(&session);
            let events = Rc::clone(events);
            let items = items.to_vec();
            entry.connect_changed(move |value| {
                let text = value.text().to_string();
                let matched = items
                    .iter()
                    .any(|item| completion_item_matches(item, &text));
                if matched {
                    session.set(true);
                } else if session.replace(false) {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::SuggestionDismissed { widget_id });
                }
            })
        };
        let escape = {
            let session = Rc::clone(&session);
            let events = Rc::clone(events);
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |_controller, key, _keycode, _state| {
                // Escape cancels the suggestion session; the entry still sees
                // the stroke (Proceed) so its own cancel behaviour is intact.
                if key == gtk::gdk::Key::Escape && session.replace(false) {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::SuggestionDismissed { widget_id });
                }
                gtk::glib::Propagation::Proceed
            });
            entry.add_controller(keys.clone());
            keys
        };
        let focus = {
            let session = Rc::clone(&session);
            let events = Rc::clone(events);
            let focus = gtk::EventControllerFocus::new();
            focus.connect_leave(move |_| {
                // A click elsewhere (or any focus move) closes the popup
                // without acceptance.
                if session.replace(false) {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::SuggestionDismissed { widget_id });
                }
            });
            entry.add_controller(focus.clone());
            focus
        };

        // IME guard: observe the entry's own IM context (the one the
        // Keyboard bridge already reports from) and keep the popup
        // non-interactive while a preedit is active.
        if let Some(im_context) = find_text_control_im_context(entry.upcast_ref()) {
            let completion = completion.clone();
            let composing = Rc::clone(&composing);
            im_context.connect_preedit_changed(move |context| {
                let active = !context.preedit_string().0.is_empty();
                if composing.replace(active) != active {
                    apply_ime_guard(&completion, active);
                }
            });
        }

        NativeCompletion {
            completion,
            changed_handler,
            escape,
            focus,
        }
    }
}

/// Applies a portable `ImageFit` to a GTK picture.
///
/// `ContentFit` has no natural-size value, so `ImageFit::None` reports the
/// typed capability error instead of approximating; the candidate mapping
/// (`ContentFit::ScaleDown` plus `set_can_shrink(false)`) needs Linux-lane
/// verification before it can be claimed.
#[cfg(feature = "widgets-media")]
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

fn apply_gtk_label_wrap(label: &gtk::Label, wrap: LabelWrap) {
    match wrap {
        LabelWrap::None => {
            label.set_wrap(false);
            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            label.set_ellipsize(gtk::pango::EllipsizeMode::None);
        }
        LabelWrap::Word => {
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::Word);
            label.set_ellipsize(gtk::pango::EllipsizeMode::None);
        }
        LabelWrap::Char => {
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::Char);
            label.set_ellipsize(gtk::pango::EllipsizeMode::None);
        }
        LabelWrap::WordChar => {
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            label.set_ellipsize(gtk::pango::EllipsizeMode::None);
        }
    }
}

/// Applies `wrap`, and for bounded single-line labels (`LabelWrap::None`)
/// enables end-ellipsization so GTK4 reports a shrinkable minimum width instead
/// of widening non-scrolling parent containers past fixed window bounds.
fn apply_bounded_label_presentation(label: &gtk::Label, wrap: LabelWrap, bounded_width: bool) {
    apply_gtk_label_wrap(label, wrap);
    if bounded_width && matches!(wrap, LabelWrap::None) {
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    }
}

/// Loads a source image synchronously into a GTK picture.
///
/// `GtkPicture::set_filename` loads asynchronously, and the default
/// `can-shrink` reports a zero minimum height - combined with the
/// `GtkScrolledWindow` container (whose request is its child's *minimum*),
/// the picture collapsed to 0x0 and every Linux image capture rendered
/// blank. A synchronous `GdkTexture` load plus `set_can_shrink(false)` pins
/// the natural size before the first allocation and surfaces unreadable
/// files as a typed error instead of a silent empty widget.
#[allow(dead_code)]
fn load_image_texture(picture: &gtk::Picture, source: &str) -> GuiResult<()> {
    let texture = gtk::gdk::Texture::from_filename(source)
        .map_err(|error| GuiError::Backend(format!("failed to load image {source}: {error}")))?;
    picture.set_paintable(Some(&texture));
    // An explicit app size request (`Ui::set_size`) must win over the
    // natural-size pin - the request is the picture's floor instead, which
    // keeps the no-collapse guarantee (nonzero minimum) while letting a
    // 160x120 request shrink a 320x240 thumbnail into the tile. Pictures
    // without an explicit request keep the pinned natural size.
    if picture.width_request() > 0 || picture.height_request() > 0 {
        picture.set_can_shrink(true);
    } else {
        picture.set_can_shrink(false);
    }
    Ok(())
}

/// Builds a `GtkImage` for one toolbar tool icon from the portable art
/// provider.
///
/// The raster is the 1x `IconSize::Small` variant (16 logical px) with the
/// palette resolved for `mode`, so a tool strip follows the active theme the
/// same way `Ui::stock_icon` does; GTK scales the texture for HiDPI displays.
///
/// `Pixbuf::from_mut_slice` panics on zero dimensions or an
/// undersized raster, so a malformed art-provider raster becomes a typed
/// error instead.
fn toolbar_icon_image_for_theme(
    role: IconRole,
    mode: ThemeMode,
    theme: Option<&gtk::IconTheme>,
) -> GuiResult<gtk::Image> {
    let pixels = IconSize::Small.pixels();
    // Prefer the desktop icon theme so tool art matches the rest of
    // the GTK desktop (symbolic first, per the GNOME HIG for toolbars; it also
    // recolors with light/dark themes). Reject `image-missing` placeholders so
    // roles absent from the active theme fall back to the portable raster.
    if let Some(theme) = theme {
        let symbolic = format!("{}-symbolic", role.xdg_name());
        for name in gtk_icon_candidates(role, &symbolic, true) {
            if theme_has_usable_icon(theme, name, pixels) {
                let image = gtk::Image::from_icon_name(name);
                image.set_pixel_size(pixels as i32);
                return Ok(image);
            }
        }
    }
    let icon = native_gui_core::artprov::render_stock_icon(role, IconSize::Small, mode, 1);
    let (width, height) = (icon.width as usize, icon.height as usize);
    if width == 0 || height == 0 || icon.pixels.len() != width * height * 4 {
        return Err(GuiError::Backend(format!(
            "GTK toolbar icon raster is malformed ({}x{}, {} bytes)",
            icon.width,
            icon.height,
            icon.pixels.len()
        )));
    }
    let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_mut_slice(
        icon.pixels,
        gtk::gdk_pixbuf::Colorspace::Rgb,
        true,
        8,
        icon.width as i32,
        icon.height as i32,
        (icon.width * 4) as i32,
    );
    let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
    let image = gtk::Image::from_paintable(Some(&texture));
    image.set_pixel_size(pixels as i32);
    Ok(image)
}

fn toolbar_icon_image(role: IconRole, mode: ThemeMode) -> GuiResult<gtk::Image> {
    let theme = gtk::gdk::Display::default().map(|display| gtk::IconTheme::for_display(&display));
    toolbar_icon_image_for_theme(role, mode, theme.as_ref())
}

/// Builds a compact trailing dropdown indicator widget for `ToolSpec::dropdown`.
fn toolbar_dropdown_arrow() -> gtk::Widget {
    if let Some(display) = gtk::gdk::Display::default() {
        let theme = gtk::IconTheme::for_display(&display);
        for name in ["pan-down-symbolic", "go-down-symbolic"] {
            if theme.has_icon(name) {
                let image = gtk::Image::from_icon_name(name);
                image.set_pixel_size(14);
                image.add_css_class("dropdown-arrow");
                return image.upcast();
            }
        }
    }
    let arrow = gtk::Label::new(Some("\u{25BE}"));
    arrow.add_css_class("dropdown-arrow");
    arrow.upcast()
}

/// Composes the button child for one toolbar tool: the
/// art-provider image, the label, or both, per `ToolDisplay`, plus a trailing
/// dropdown indicator when `tool.dropdown` is true. A tool without an icon
/// falls back to its label so `IconOnly` never renders an empty button.
fn toolbar_button_child(tool: &toolbar::ToolSpec, mode: ThemeMode) -> GuiResult<gtk::Widget> {
    let label = gtk::Label::new(Some(&tool.label));
    let icon = tool
        .icon
        .filter(|_| tool.display != ToolDisplay::TextOnly)
        .map(|role| toolbar_icon_image(role, mode))
        .transpose()?;
    let append_dropdown = |primary: gtk::Widget| -> gtk::Widget {
        if !tool.dropdown {
            return primary;
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        row.append(&primary);
        row.append(&toolbar_dropdown_arrow());
        row.upcast()
    };
    Ok(match (icon, tool.display) {
        (Some(image), ToolDisplay::IconOnly) => append_dropdown(image.upcast()),
        (Some(image), _) => {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            row.append(&image);
            row.append(&label);
            if tool.dropdown {
                row.append(&toolbar_dropdown_arrow());
            }
            row.upcast()
        }
        (None, _) => append_dropdown(label.upcast()),
    })
}

#[allow(dead_code)]
/// Derives a deterministic tag table key for a [`native_gui_core::TextStyle`].
fn tag_name_for_style(style: &native_gui_core::TextStyle) -> String {
    let fg_str = match &style.fg_color {
        Some(c) => format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b),
        None => "none".to_string(),
    };
    let bg_str = match &style.bg_color {
        Some(c) => format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b),
        None => "none".to_string(),
    };
    let scale_str = match style.scale {
        Some(s) => format!("{:.3}", s),
        None => "none".to_string(),
    };
    let link_str = style.link.as_deref().unwrap_or("none");
    format!(
        "native_gui_rt_b{}_i{}_u{}_s{}_m{}_sc{}_fg{}_bg{}_d{}_ind{}_l{}",
        style.bold as u8,
        style.italic as u8,
        style.underline as u8,
        style.strikethrough as u8,
        style.monospace as u8,
        scale_str,
        fg_str,
        bg_str,
        style.dimmed as u8,
        style.paragraph_indent,
        link_str
    )
}

#[allow(dead_code)]
/// Creates a new `gtk::TextTag` configured with the visual style of a [`native_gui_core::TextStyle`].
fn create_tag_for_style(name: &str, style: &native_gui_core::TextStyle) -> gtk::TextTag {
    let tag = gtk::TextTag::new(Some(name));
    if style.bold {
        tag.set_weight(700);
    }
    if style.italic {
        tag.set_style(gtk::pango::Style::Italic);
    }
    if style.underline || style.link.is_some() {
        tag.set_underline(gtk::pango::Underline::Single);
    }
    if style.strikethrough {
        tag.set_strikethrough(true);
    }
    if style.monospace {
        tag.set_family(Some("monospace"));
    }
    if let Some(scale) = style.scale {
        tag.set_scale(f64::from(scale));
    }
    if let Some(fg) = style.fg_color {
        let rgba = gtk::gdk::RGBA::new(
            f32::from(fg.r) / 255.0,
            f32::from(fg.g) / 255.0,
            f32::from(fg.b) / 255.0,
            1.0,
        );
        tag.set_foreground_rgba(Some(&rgba));
    } else if style.dimmed {
        // Theme-aware dimmed text (dimmed marker treatment)
        let rgba = gtk::gdk::RGBA::new(0.55, 0.55, 0.55, 0.85);
        tag.set_foreground_rgba(Some(&rgba));
    } else if style.link.is_some() {
        // Default link color when not explicitly styled
        let rgba = gtk::gdk::RGBA::new(0.18, 0.45, 0.85, 1.0);
        tag.set_foreground_rgba(Some(&rgba));
    }
    if let Some(bg) = style.bg_color {
        let rgba = gtk::gdk::RGBA::new(
            f32::from(bg.r) / 255.0,
            f32::from(bg.g) / 255.0,
            f32::from(bg.b) / 255.0,
            1.0,
        );
        tag.set_background_rgba(Some(&rgba));
    }
    if style.paragraph_indent > 0 {
        let indent_px = if style.paragraph_indent <= 10 {
            (style.paragraph_indent * 24) as i32
        } else {
            style.paragraph_indent as i32
        };
        tag.set_left_margin(indent_px);
    }
    tag
}

/// Applies a set of styled runs to a `GtkTextView`'s buffer.
///
/// Removes existing style tags from the text buffer without altering
/// text or caret position, then applies the requested tags by byte or
/// char offset.
#[cfg(feature = "widgets-text")]
fn apply_rich_text_runs(view: &gtk::TextView, runs: &[native_gui_core::TextRun]) -> GuiResult<()> {
    let buffer = view.buffer();
    let (start_bound, end_bound) = buffer.bounds();

    // Preserve caret position and selection bounds during restyle
    let selection = buffer
        .selection_bounds()
        .map(|(s, e)| (s.offset(), e.offset()));
    let cursor_pos = if let Some(mark) = buffer.mark("insert") {
        buffer.iter_at_mark(&mark).offset()
    } else {
        0
    };

    // Remove existing custom style tags from the text buffer
    buffer.remove_all_tags(&start_bound, &end_bound);

    let tag_table = buffer.tag_table();
    let total_chars = buffer.char_count().max(0) as usize;
    let full_text = buffer.text(&start_bound, &end_bound, true);
    let is_ascii = full_text.len() == total_chars;

    for run in runs {
        if run.range.start >= run.range.end {
            continue;
        }

        let tag_name = tag_name_for_style(&run.style);
        let tag = match tag_table.lookup(&tag_name) {
            Some(existing) => existing,
            None => {
                let new_tag = create_tag_for_style(&tag_name, &run.style);
                let _ = tag_table.add(&new_tag);
                new_tag
            }
        };

        let (start_char, end_char) = if is_ascii {
            (
                run.range.start.min(total_chars) as i32,
                run.range.end.min(total_chars) as i32,
            )
        } else {
            // Multi-byte UTF-8 string: convert byte index to char index
            let start =
                char_offset_from_byte_offset(&full_text, run.range.start).min(total_chars) as i32;
            let end =
                char_offset_from_byte_offset(&full_text, run.range.end).min(total_chars) as i32;
            (start, end)
        };

        if start_char < end_char {
            let start_iter = buffer.iter_at_offset(start_char);
            let end_iter = buffer.iter_at_offset(end_char);
            buffer.apply_tag(&tag, &start_iter, &end_iter);
        }
    }

    // Ensure caret and selection remain identical after restyle
    if let Some((s_off, e_off)) = selection {
        buffer.select_range(&buffer.iter_at_offset(s_off), &buffer.iter_at_offset(e_off));
    } else {
        let cur_iter = buffer.iter_at_offset(cursor_pos);
        buffer.place_cursor(&cur_iter);
    }

    Ok(())
}

#[allow(dead_code)]
fn char_offset_from_byte_offset(text: &str, byte_offset: usize) -> usize {
    if byte_offset >= text.len() {
        return text.chars().count();
    }
    let mut boundary = byte_offset;
    while boundary > 0 && !text.is_char_boundary(boundary) {
        boundary -= 1;
    }
    text[..boundary].chars().count()
}

#[cfg(feature = "widgets-pickers")]
fn rgba_to_gdk(rgba: Rgba) -> gtk::gdk::RGBA {
    gtk::gdk::RGBA::new(
        rgba.r as f32 / 255.0,
        rgba.g as f32 / 255.0,
        rgba.b as f32 / 255.0,
        rgba.a as f32 / 255.0,
    )
}

#[cfg(feature = "widgets-pickers")]
fn gdk_to_rgba(rgba: &gtk::gdk::RGBA) -> Rgba {
    Rgba::new(
        (rgba.red() * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgba.green() * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgba.blue() * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgba.alpha() * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

#[cfg(feature = "widgets-pickers")]
fn font_descriptor_to_pango(desc: &FontDescriptor) -> gtk::pango::FontDescription {
    let mut pango_desc = gtk::pango::FontDescription::new();
    pango_desc.set_family(&desc.family);
    pango_desc.set_size((desc.size_pt * gtk::pango::SCALE as f32) as i32);
    let pango_weight = match desc.weight {
        FontWeight::Thin => gtk::pango::Weight::Thin,
        FontWeight::Light => gtk::pango::Weight::Light,
        FontWeight::Regular => gtk::pango::Weight::Normal,
        FontWeight::Medium => gtk::pango::Weight::Medium,
        FontWeight::Semibold => gtk::pango::Weight::Semibold,
        FontWeight::Bold => gtk::pango::Weight::Bold,
        FontWeight::Black => gtk::pango::Weight::Heavy,
    };
    pango_desc.set_weight(pango_weight);
    pango_desc.set_style(if desc.italic {
        gtk::pango::Style::Italic
    } else {
        gtk::pango::Style::Normal
    });
    pango_desc
}

#[cfg(feature = "widgets-pickers")]
fn pango_to_font_descriptor(desc: &gtk::pango::FontDescription) -> FontDescriptor {
    let family = desc
        .family()
        .map(|s| s.to_string())
        .unwrap_or_else(|| "Sans".to_string());
    let size_pt = if desc.is_size_absolute() {
        desc.size() as f32
    } else {
        (desc.size() as f32) / (gtk::pango::SCALE as f32)
    };
    let weight = match desc.weight() {
        gtk::pango::Weight::Thin | gtk::pango::Weight::Ultralight => FontWeight::Thin,
        gtk::pango::Weight::Light => FontWeight::Light,
        gtk::pango::Weight::Normal => FontWeight::Regular,
        gtk::pango::Weight::Medium => FontWeight::Medium,
        gtk::pango::Weight::Semibold => FontWeight::Semibold,
        gtk::pango::Weight::Bold => FontWeight::Bold,
        gtk::pango::Weight::Ultrabold | gtk::pango::Weight::Heavy => FontWeight::Black,
        _ => FontWeight::Regular,
    };
    let italic = matches!(
        desc.style(),
        gtk::pango::Style::Italic | gtk::pango::Style::Oblique
    );
    FontDescriptor {
        family,
        size_pt,
        weight,
        italic,
    }
}

impl native_gui_core::ui::TextMeasure for GtkBackend {
    fn measure_text(
        &self,
        widget_id: native_gui_core::widgets::WidgetId,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        let _ = (widget_id, known_dimensions, available_space);
        None
    }

    fn measure_text_style(
        &self,
        widget_id: native_gui_core::widgets::WidgetId,
        text: &str,
        style: native_gui_core::ui::TextMeasureStyle,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        #[cfg(not(feature = "widgets-data"))]
        {
            let _ = (widget_id, text, style);
            None
        }
        #[cfg(feature = "widgets-data")]
        {
            let NativeWidget::DataGrid(grid) = self.widgets.get(&widget_id)? else {
                return None;
            };
            let base_px = grid.font_size_px.get().max(1.0);
            let size_px = style
                .font_size_pt
                .filter(|size| size.is_finite() && *size > 0.0)
                .map_or(base_px, |pt| f64::from(pt) * 96.0 / 72.0);
            let desc = data_grid_pango_description(DataGridCellTextStyle {
                bold: style.bold,
                italic: style.italic,
                font_size: None,
                base_font_size_px: size_px,
                ..Default::default()
            });
            let layout = grid.area.create_pango_layout(None);
            layout.set_font_description(Some(&desc));
            layout.set_text(text);
            let (_, logical) = layout.pixel_extents();
            Some(native_gui_core::layout::Size::new(
                f64::from(logical.width()).max(0.0) as f32,
                f64::from(logical.height()).max(0.0) as f32,
            ))
        }
    }
}

impl Backend for GtkBackend {
    fn backend_name(&self) -> &'static str {
        "gtk"
    }

    type NativeHandle = VulkanCanvasHandle;
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let events = Rc::clone(&self.events);
        // The selection/toggle bridges share the backend's
        // programmatic-echo counter, so every write path is covered.
        let echo_suppression = Rc::clone(&self.echo_suppression);
        let _ = &echo_suppression;
        let native = match spec.kind {
            WidgetKind::Window => {
                // A window for an unregistered application
                // is not tracked by GTK; report the registration failure as a
                // typed error instead.
                self.require_registered()?;
                let win = gtk::ApplicationWindow::new(&self.app);
                let (width, height) = spec.size.unwrap_or((640, 480));
                win.set_default_size(width, height);
                if let Some(title) = &spec.text {
                    win.set_title(Some(title));
                    // The first titled window also names the application
                    // (the AT-SPI application description) unless the
                    // program set one itself.
                    seed_application_name(title);
                }
                let widget_id = spec.id;
                let close_events = Rc::clone(&events);
                let close_guards = Rc::clone(&self.close_guards);
                win.connect_close_request(move |_| {
                    let guarded = close_guards.borrow().contains(&widget_id);
                    close_events.borrow_mut().push_back(if guarded {
                        UiEvent::CloseRequested { widget_id }
                    } else {
                        UiEvent::WindowClosed { widget_id }
                    });
                    if guarded {
                        gtk::glib::Propagation::Stop
                    } else {
                        gtk::glib::Propagation::Proceed
                    }
                });
                let widget_id = spec.id;
                // GtkWindow's allocated dimensions are not reliably notified
                // through `notify::width`/`height`; sample the frame allocation
                // and emit only when it changes.
                let last_size = Cell::new((0, 0));
                let resize_events = Rc::clone(&events);
                win.add_tick_callback(move |window, _clock| {
                    if !window.is_visible() {
                        return gtk::glib::ControlFlow::Continue;
                    }
                    let size = window_content_allocation(window);
                    if size.0 > 0 && size.1 > 0 && size != last_size.get() {
                        last_size.set(size);
                        // Re-resolve container allocations that were
                        // measured before the window had this size.
                        if let Some(host) = window.child() {
                            refresh_container_hosts(&host);
                        }
                        resize_events
                            .borrow_mut()
                            .push_back(UiEvent::WindowResized {
                                widget_id,
                                width: size.0,
                                height: size.1,
                            });
                    }
                    gtk::glib::ControlFlow::Continue
                });
                NativeWidget::Window(win)
            }
            WidgetKind::Container => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                let content = gtk::Box::new(gtk_orientation(direction), 6);
                let overlay = gtk::Overlay::new();
                let positioned_layer = gtk::Fixed::new();
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_child(Some(&content));
                let container = NativeContainer {
                    scroller,
                    content,
                    positioned_layer,
                    overlay,
                    positioning_enabled: false,
                    label_frame: None,
                };
                set_container_scroll_policy(
                    &container,
                    spec.container_scroll_vertical,
                    spec.container_scroll_horizontal,
                );
                // If creation spec has an explicit size, enforce rigidity
                if let Some((width, height)) = spec.size {
                    container.scroller.set_propagate_natural_width(false);
                    container.scroller.set_propagate_natural_height(false);
                    container.scroller.set_hexpand(false);
                    container.scroller.set_vexpand(false);
                    container.scroller.set_size_request(width, height);
                }
                NativeWidget::Container(container)
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                let content = gtk::Box::new(gtk_orientation(direction), 6);
                let overlay = gtk::Overlay::new();
                let positioned_layer = gtk::Fixed::new();
                let frame = gtk::Frame::new(spec.text.as_deref());
                frame.set_child(Some(&content));
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_child(Some(&frame));
                let container = NativeContainer {
                    scroller,
                    content,
                    positioned_layer,
                    overlay,
                    positioning_enabled: false,
                    label_frame: Some(frame),
                };
                set_container_scroll_policy(
                    &container,
                    spec.container_scroll_vertical,
                    spec.container_scroll_horizontal,
                );
                // If creation spec has an explicit size, enforce rigidity
                if let Some((width, height)) = spec.size {
                    container.scroller.set_propagate_natural_width(false);
                    container.scroller.set_propagate_natural_height(false);
                    container.scroller.set_hexpand(false);
                    container.scroller.set_vexpand(false);
                    container.scroller.set_size_request(width, height);
                }
                NativeWidget::GroupBox(container)
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Horizontal);
                let paned = gtk::Paned::new(gtk_orientation(direction));
                // Do not let either child shrink to a sliver. A first-frame
                // position at the far edge used to collapse the photo gallery
                // inspector even after the default ratio was applied.
                paned.set_shrink_start_child(false);
                paned.set_shrink_end_child(false);
                // `split_ratio` is the portable 0..=100 percentage
                // (`WidgetSpec::split_ratio`), but `GtkPaned::position` is a
                // pixel offset and the paned has no allocation at creation
                // time. Applying the raw ratio as pixels opened the divider
                // at 50 px and collapsed the first pane, so defer:
                // the first frame the paned has a real extent, place the
                // divider at that share of the allocation (GTK clamps the
                // result to the children's minimum sizes). Afterwards the
                // divider follows the user's drags.
                let ratio = Rc::new(Cell::new(i32::from(spec.split_ratio.unwrap_or(50).min(100))));
                self.split_ratios.insert(spec.id, Rc::clone(&ratio));
                // Re-apply the ratio until the user drags, including after the
                // first allocation. A single tick at the first non-zero extent
                // (sometimes the unconstrained natural width) left the sash at
                // the far edge once the window settled, collapsing the end pane.
                // Track real pointer drags or handle key navigation so GTK's
                // initial layout and resize allocations do not mark the sash as
                // user-moved before `split_ratio` can be applied.
                let user_dragged = Rc::new(Cell::new(false));
                let applying = Rc::new(Cell::new(false));
                let pointer_dragging = Rc::new(Cell::new(false));
                let key_moving = Rc::new(Cell::new(false));

                let drag_controller = gtk::GestureDrag::new();
                drag_controller.set_button(0);
                drag_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
                let drag_active_update = Rc::clone(&pointer_dragging);
                drag_controller.connect_drag_update(move |_, dx, dy| {
                    if dx != 0.0 || dy != 0.0 {
                        drag_active_update.set(true);
                    }
                });
                let drag_active_end = Rc::clone(&pointer_dragging);
                drag_controller.connect_drag_end(move |_, _, _| {
                    drag_active_end.set(false);
                });
                let drag_active_cancel = Rc::clone(&pointer_dragging);
                drag_controller.connect_cancel(move |_, _| {
                    drag_active_cancel.set(false);
                });
                paned.add_controller(drag_controller);

                let key_controller = gtk::EventControllerKey::new();
                key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
                let key_paned = paned.clone();
                let key_active_press = Rc::clone(&key_moving);
                key_controller.connect_key_pressed(move |_, key, _, _| {
                    let focus_in_child = key_paned.focus_child().is_some_and(|focus| {
                        key_paned
                            .start_child()
                            .is_some_and(|child| focus == child || focus.is_ancestor(&child))
                            || key_paned
                                .end_child()
                                .is_some_and(|child| focus == child || focus.is_ancestor(&child))
                    });
                    if !focus_in_child
                        && matches!(
                            key,
                            gtk::gdk::Key::Left
                                | gtk::gdk::Key::Right
                                | gtk::gdk::Key::Up
                                | gtk::gdk::Key::Down
                                | gtk::gdk::Key::Home
                                | gtk::gdk::Key::End
                                | gtk::gdk::Key::Page_Up
                                | gtk::gdk::Key::Page_Down
                        )
                    {
                        key_active_press.set(true);
                    }
                    gtk::glib::Propagation::Proceed
                });
                let key_active_release = Rc::clone(&key_moving);
                key_controller.connect_key_released(move |_, _, _, _| {
                    key_active_release.set(false);
                });
                paned.add_controller(key_controller);

                let tick_dragged = Rc::clone(&user_dragged);
                let tick_applying = Rc::clone(&applying);
                let tick_ratio = Rc::clone(&ratio);
                paned.add_tick_callback(move |paned, _clock| {
                    if tick_dragged.get() {
                        return gtk::glib::ControlFlow::Break;
                    }
                    let extent = match paned.orientation() {
                        gtk::Orientation::Horizontal => paned.width(),
                        _ => paned.height(),
                    };
                    if extent <= 0 {
                        return gtk::glib::ControlFlow::Continue;
                    }
                    let start_min = paned
                        .start_child()
                        .map(|child| paned_child_request(paned, &child))
                        .unwrap_or(0);
                    let end_min = paned
                        .end_child()
                        .map(|child| paned_child_request(paned, &child))
                        .unwrap_or(0);
                    let desired = clamp_split_position(
                        split_position(tick_ratio.get(), extent),
                        extent,
                        start_min,
                        end_min,
                    );
                    if paned.position() != desired {
                        tick_applying.set(true);
                        paned.set_position(desired);
                        tick_applying.set(false);
                    }
                    gtk::glib::ControlFlow::Continue
                });
                let widget_id = spec.id;
                let split_events = Rc::clone(&events);
                let notify_dragged = Rc::clone(&user_dragged);
                let notify_applying = Rc::clone(&applying);
                let notify_pointer_dragging = Rc::clone(&pointer_dragging);
                let notify_key_moving = Rc::clone(&key_moving);
                let notify_vulkan_hooks = Rc::clone(&self.vulkan_reposition_hooks);
                paned.connect_position_notify(move |paned| {
                    let extent = match paned.orientation() {
                        gtk::Orientation::Horizontal => paned.width(),
                        _ => paned.height(),
                    };
                    if extent > 0 {
                        if !notify_applying.get()
                            && (notify_pointer_dragging.get() || notify_key_moving.get())
                        {
                            notify_dragged.set(true);
                        }
                        split_events
                            .borrow_mut()
                            .push_back(UiEvent::SplitPaneMoved {
                                widget_id,
                                position: paned.position(),
                                extent,
                            });
                    }
                    if !notify_vulkan_hooks.borrow().is_empty() {
                        let hooks_cell = Rc::clone(&notify_vulkan_hooks);
                        gtk::glib::idle_add_local_once(move || {
                            let hooks: Vec<Rc<dyn Fn()>> =
                                hooks_cell.borrow().values().cloned().collect();
                            for hook in hooks {
                                hook();
                            }
                        });
                    }
                });
                // Without an authored size a paned has a 1px natural extent
                // and loses both panes; give it a usable default
                // that any explicit or computed size replaces.
                if spec.size.is_none() {
                    paned.set_size_request(DEFAULT_SPLIT_PANE_SIZE.0, DEFAULT_SPLIT_PANE_SIZE.1);
                }
                NativeWidget::SplitPane(paned)
            }
            WidgetKind::Label => {
                let label = gtk::Label::new(spec.text.as_deref());
                let xalign = match spec.label_alignment {
                    LabelAlignment::Left => 0.0,
                    LabelAlignment::Center => 0.5,
                    LabelAlignment::Right => 1.0,
                };
                label.set_xalign(xalign);
                label.set_halign(if spec.label_alignment == LabelAlignment::Left {
                    gtk::Align::Start
                } else {
                    gtk::Align::Fill
                });
                apply_gtk_label_wrap(&label, spec.label_wrap);
                if spec.monospace {
                    label.add_css_class("monospace");
                }
                self.label_wrap_modes.insert(spec.id, spec.label_wrap);
                NativeWidget::Label(label)
            }
            WidgetKind::Button => {
                // A button created without text stays blank so an icon-only
                // control (todo board move/delete) is not titled "Button"
                // the way `GtkButton::with_label` would default it.
                let label = spec.text.clone().unwrap_or_default();
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((72, 48));
                button.set_size_request(width, height);
                // Seed start alignment so buttons keep natural size
                // instead of stretching to full window width.
                button.set_halign(gtk::Align::Start);
                button.set_valign(gtk::Align::Start);
                // Keep the label half so `set_icon`/
                // `set_text` recompose the child from both halves.
                self.button_labels.insert(spec.id, label);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                button.connect_clicked(move |_| {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::Clicked { widget_id });
                });
                NativeWidget::Button(button)
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton => {
                let label = spec.text.clone().unwrap_or_else(|| "Option".to_owned());
                let radio = gtk::CheckButton::with_label(&label);
                if let Some(checked) = spec.checked {
                    radio.set_active(checked);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let suppressed = Rc::clone(&echo_suppression);
                radio.connect_toggled(move |value| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    events.borrow_mut().push_back(UiEvent::Toggled {
                        widget_id,
                        checked: value.is_active(),
                    });
                });
                NativeWidget::RadioButton(radio)
            }
            #[cfg(feature = "widgets-range")]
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
                install_slider_accessible_actions(&slider);
                // An unsized scale collapses to its knob; reserve a
                // usable track that any explicit or computed size replaces.
                if spec.size.is_none() {
                    slider.set_size_request(DEFAULT_SLIDER_TRACK_WIDTH, -1);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let suppressed = Rc::clone(&echo_suppression);
                slider.connect_value_changed(move |value| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    events.borrow_mut().push_back(UiEvent::ValueChanged {
                        widget_id,
                        value: value.value().round() as i32,
                    });
                });
                NativeWidget::Slider(slider)
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => {
                let (min, max) = spec.range.unwrap_or((0, 100));
                let step = spec.step.unwrap_or(1).max(1);
                let spin =
                    gtk::SpinButton::with_range(min as f64, max.max(min + 1) as f64, step as f64);
                spin.set_value(spec.value.unwrap_or(min) as f64);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let suppressed = Rc::clone(&echo_suppression);
                spin.connect_value_changed(move |value| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    events.borrow_mut().push_back(UiEvent::ValueChanged {
                        widget_id,
                        value: value.value().round() as i32,
                    });
                });
                NativeWidget::SpinBox(spin)
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => {
                NativeWidget::Separator(gtk::Separator::new(gtk::Orientation::Horizontal))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs => {
                let notebook = gtk::Notebook::new();
                notebook.set_show_border(false);
                if let Some(index) = spec.selected_index {
                    notebook.set_current_page(Some(index as u32));
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let suppressed = Rc::clone(&echo_suppression);
                notebook.connect_switch_page(move |_, _, page_num| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    events.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected: Some(page_num.to_string()),
                        index: Some(page_num as usize),
                    });
                });
                NativeWidget::Tabs(notebook)
            }
            #[cfg(feature = "widgets-media")]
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

                // The first click reports `Clicked` on release; the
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

                // Keyboard activation follows the keyboard opt-in: the image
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
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => {
                let calendar = gtk::Calendar::new();
                let popover = gtk::Popover::new();
                popover.set_child(Some(&calendar));
                let button = gtk::MenuButton::new();
                button.set_popover(Some(&popover));
                button.set_always_show_arrow(true);
                // Only a *calendar selection* reports `DateChanged`
                // (the old entry emitted unvalidated partial text on every
                // keystroke). Programmatic `select_day` calls re-enter the
                // handler; a label that already matches means the change is
                // a `set_date_value` sync and nothing is emitted.
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let label_button = button.clone();
                let suppressed = Rc::clone(&echo_suppression);
                calendar.connect_day_selected(move |calendar| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    let iso_date = iso_date_from_calendar(calendar);
                    if label_button
                        .label()
                        .is_some_and(|label| label == iso_date.as_str())
                    {
                        return;
                    }
                    label_button.set_label(&iso_date);
                    events.borrow_mut().push_back(UiEvent::DateChanged {
                        widget_id,
                        iso_date,
                    });
                });
                if let Some(iso_date) = spec.date_value.as_deref() {
                    if let Some(date) = parse_iso_date(iso_date).and_then(|(year, month, day)| {
                        gtk::glib::DateTime::new(
                            &gtk::glib::TimeZone::local(),
                            year,
                            month as i32,
                            day as i32,
                            0,
                            0,
                            0.0,
                        )
                        .ok()
                    }) {
                        button.set_label(iso_date);
                        calendar.select_day(&date);
                    }
                }
                NativeWidget::DatePicker(NativeDatePicker { button, calendar })
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                let label = spec.text.clone().unwrap_or_else(|| "Open link".to_owned());
                let url = spec
                    .link_url
                    .clone()
                    .unwrap_or_else(|| "https://example.com".to_owned());
                let link = gtk::LinkButton::builder().uri(&url).label(&label).build();
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                link.connect_activate_link(move |value| {
                    events.borrow_mut().push_back(UiEvent::LinkActivated {
                        widget_id,
                        url: value.uri().to_string(),
                    });
                    gtk::glib::Propagation::Stop
                });
                NativeWidget::LinkLabel(link)
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                let widget_id = spec.id;
                let drop_config = spec.row_drop_target.then(|| (Rc::clone(&events), spec.id));
                let theme_mode = self
                    .theme
                    .as_ref()
                    .map(|t| t.mode)
                    .unwrap_or(ThemeMode::Light);
                if !spec.row_icons.is_empty() {
                    self.row_icons.insert(widget_id, spec.row_icons.clone());
                }
                if spec.list_columns.is_empty() {
                    let items = data_list_items(spec);
                    self.data_list_items.insert(widget_id, items.clone());
                    set_data_list_widget_items(
                        &list,
                        &items,
                        &spec.row_icons,
                        theme_mode,
                        drop_config,
                    );
                } else {
                    // Creation-time column model:
                    // render the spec's rows under its columns directly.
                    let groups: Vec<gtk::SizeGroup> = spec
                        .list_columns
                        .iter()
                        .map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal))
                        .collect();
                    let rows: Vec<Vec<String>> = if spec.list_rows.is_empty() {
                        data_list_items(spec)
                            .iter()
                            .map(|text| vec![text.clone()])
                            .collect()
                    } else {
                        spec.list_rows.clone()
                    };
                    self.list_view_rows.insert(widget_id, rows.clone());
                    splice_list_rows(
                        &list,
                        &[],
                        &rows,
                        &RowLayout {
                            columns: &spec.list_columns,
                            groups: &groups,
                            drop: drop_config.as_ref(),
                            icons: &spec.row_icons,
                            mode: theme_mode,
                        },
                    );
                    install_list_header_func(&list, spec.list_columns.clone(), groups.clone());
                    update_list_headers(&list, &spec.list_columns, &groups);
                    self.list_columns.insert(
                        widget_id,
                        NativeListColumns {
                            columns: spec.list_columns.clone(),
                            groups,
                        },
                    );
                }
                wire_list_box_selection(&list, widget_id, &events, &echo_suppression);
                NativeWidget::ListView(NativeDataList::unscrolled(list))
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                let items = tree_rows(spec);
                let drop_config = spec.row_drop_target.then(|| (Rc::clone(&events), spec.id));
                set_data_list_widget_items(&list, &items, &[], ThemeMode::Light, drop_config);
                let widget_id = spec.id;
                wire_list_box_selection(&list, widget_id, &events, &echo_suppression);
                NativeWidget::TreeView(NativeDataList::unscrolled(list))
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog => {
                let label = spec
                    .text
                    .clone()
                    .unwrap_or_else(|| "Choose File…".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((180, 40));
                button.set_size_request(width, height);
                // Keep the label half so `set_icon`/
                // `set_text` recompose the child from both halves.
                self.button_labels.insert(spec.id, label);

                let widget_id = spec.id;
                let events = Rc::clone(&events);
                // The mode is read at click time so `Ui::set_file_chooser_mode`
                // applies to the next invocation.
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

                    // GTK 4.10 deprecates `FileChooserNative`; `FileDialog` is
                    // the replacement (a fresh dialog per invocation is the
                    // documented pattern). The reported `SelectionChanged`
                    // contract is unchanged: `Some(path)` on accept, `None` on
                    // cancel.
                    let (title, accept) = match mode {
                        FileChooserMode::OpenFile => ("Select File", "Open"),
                        FileChooserMode::PickFolder => ("Select Folder", "Select Folder"),
                        FileChooserMode::SaveFile => ("Save As", "Save"),
                    };
                    let dialog = gtk::FileDialog::builder()
                        .title(title)
                        .modal(true)
                        .accept_label(accept)
                        .build();

                    let response_events = Rc::clone(&events);
                    let callback = move |result: Result<gtk::gio::File, gtk::glib::Error>| {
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
                        FileChooserMode::OpenFile => dialog.open(
                            owner_window.as_ref(),
                            None::<&gtk::gio::Cancellable>,
                            callback,
                        ),
                        FileChooserMode::PickFolder => dialog.select_folder(
                            owner_window.as_ref(),
                            None::<&gtk::gio::Cancellable>,
                            callback,
                        ),
                        FileChooserMode::SaveFile => dialog.save(
                            owner_window.as_ref(),
                            None::<&gtk::gio::Cancellable>,
                            callback,
                        ),
                    }
                });

                let auto_open = std::env::var("NATIVE_GUI_AUTO_OPEN_FILE_CHOOSER")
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
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => {
                let label = spec.text.clone().unwrap_or_else(|| "Show Alert".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((180, 40));
                button.set_size_request(width, height);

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

                    // GTK 4.10 deprecates `MessageDialog`; `AlertDialog` is the
                    // replacement. The severity title the old dialog carried in
                    // its title bar becomes the modern dialog's heading (the
                    // modern dialog has no message-type icon), and the message
                    // becomes its body.
                    let dialog = gtk::AlertDialog::builder()
                        .modal(true)
                        .message(gtk_alert_title(level))
                        .detail(message)
                        .build();
                    dialog.set_buttons(&["OK"]);

                    dialog.show(owner_window.as_ref());
                });

                NativeWidget::AlertDialog(button)
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => {
                let entry = gtk::Entry::new();
                set_entry_has_popup(&entry, false);
                if let Some(text) = &spec.text {
                    entry.set_text(text);
                }
                if let Some(placeholder) = &spec.placeholder_text {
                    entry.set_placeholder_text(Some(placeholder.as_str()));
                }
                if spec.monospace {
                    entry.add_css_class("monospace");
                }
                let widget_id = spec.id;
                let changed_events = Rc::clone(&events);
                let pending_text: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
                let suppressed = Rc::clone(&echo_suppression);
                entry.connect_changed(move |value| {
                    if suppressed.get() > 0 {
                        // Programmatic `set_text` is silent.
                        pending_text.borrow_mut().take();
                        return;
                    }
                    bridge_text_changes(
                        widget_id,
                        &changed_events,
                        &pending_text,
                        value.text().to_string(),
                    );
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
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea => {
                let text_area = gtk::TextView::new();
                text_area.set_wrap_mode(gtk::WrapMode::WordChar);
                if spec.monospace {
                    text_area.set_monospace(true);
                }
                if let Some(text) = &spec.text {
                    text_area.buffer().set_text(text);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let pending_text: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
                let suppressed = Rc::clone(&echo_suppression);
                text_area.buffer().connect_changed(move |buffer| {
                    if suppressed.get() > 0 {
                        // Programmatic `set_text` is silent.
                        pending_text.borrow_mut().take();
                        return;
                    }
                    let start = buffer.start_iter();
                    let end = buffer.end_iter();
                    let text = buffer.text(&start, &end, true).to_string();
                    bridge_text_changes(widget_id, &events, &pending_text, text);
                });
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
                scroller.set_has_frame(false);
                scroller.set_overlay_scrolling(true);
                scroller.set_propagate_natural_height(false);
                scroller.set_propagate_natural_width(false);
                scroller.set_hexpand(true);
                scroller.set_vexpand(true);
                scroller.set_child(Some(&text_area));
                NativeWidget::TextArea(NativeTextArea {
                    scroller,
                    view: text_area,
                })
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText => {
                let text_view = gtk::TextView::new();
                text_view.set_wrap_mode(gtk::WrapMode::WordChar);
                if spec.monospace {
                    text_view.set_monospace(true);
                }
                if let Some(text) = &spec.text {
                    text_view.buffer().set_text(text);
                }
                // Backtab is focus traversal by default. Rich text editors
                // need the same editable tab insertion as Tab, with Shift
                // reported before TextChanged so list outdent can consume it.
                let tabs = gtk::EventControllerKey::new();
                tabs.set_propagation_phase(gtk::PropagationPhase::Capture);
                let tab_events = Rc::clone(&events);
                let tab_buffer = text_view.buffer();
                let tab_widget = spec.id;
                tabs.connect_key_pressed(move |_, key, _, state| {
                    if (key == gtk::gdk::Key::ISO_Left_Tab || key == gtk::gdk::Key::Tab)
                        && state.contains(gtk::gdk::ModifierType::SHIFT_MASK)
                        && !state.intersects(
                            gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK,
                        )
                    {
                        tab_events.borrow_mut().push_back(UiEvent::KeyDown {
                            widget_id: tab_widget,
                            key: "Tab".to_owned(),
                            ctrl: false,
                            shift: true,
                            alt: false,
                        });
                        tab_buffer.delete_selection(true, true);
                        tab_buffer.insert_at_cursor("\t");
                        gtk::glib::Propagation::Stop
                    } else {
                        gtk::glib::Propagation::Proceed
                    }
                });
                text_view.add_controller(tabs);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let pending_text: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
                let suppressed = Rc::clone(&echo_suppression);
                text_view.buffer().connect_changed(move |buffer| {
                    if suppressed.get() > 0 {
                        // Programmatic `set_text` is silent.
                        pending_text.borrow_mut().take();
                        return;
                    }
                    let start = buffer.start_iter();
                    let end = buffer.end_iter();
                    let text = buffer.text(&start, &end, true).to_string();
                    bridge_text_changes(widget_id, &events, &pending_text, text);
                });
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
                scroller.set_has_frame(false);
                scroller.set_overlay_scrolling(true);
                scroller.set_propagate_natural_height(false);
                scroller.set_propagate_natural_width(false);
                scroller.set_hexpand(true);
                scroller.set_vexpand(true);
                scroller.set_child(Some(&text_view));
                NativeWidget::RichText(NativeTextArea {
                    scroller,
                    view: text_view,
                })
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas | WidgetKind::GpuCanvas => {
                use gtk::prelude::*;
                let canvas = gtk::DrawingArea::new();
                let (width, height) = spec.size.unwrap_or((640, 360));
                canvas.set_size_request(width, height);
                let focusable = native_gui_core::focus::is_focusable(spec);
                canvas.set_can_focus(focusable);
                canvas.set_focusable(focusable);
                let demo_cube = Rc::new(Cell::new(false));
                let draw_flag = Rc::clone(&demo_cube);
                canvas.set_draw_func(move |_, cr, width, height| {
                    if draw_flag.get() {
                        paint_demo_cube(cr, f64::from(width), f64::from(height));
                    }
                });

                let click = gtk::GestureClick::new();
                click.connect_pressed(move |gesture, _n_press, _x, _y| {
                    if let Some(widget) = gesture.widget() {
                        if widget.is_focusable() {
                            let _ = widget.grab_focus();
                        }
                    }
                });
                canvas.add_controller(click);

                let last_cursor = Rc::new(Cell::new((0.0_f32, 0.0_f32)));
                let motion_cursor = Rc::clone(&last_cursor);
                let motion = gtk::EventControllerMotion::new();
                motion.connect_motion(move |_controller, x, y| {
                    motion_cursor.set((x as f32, y as f32));
                });
                canvas.add_controller(motion);
                install_canvas_pointer_scroll(&canvas, spec.id, &events, last_cursor);

                let x11_child = Rc::new(RefCell::new(None));
                let wayland_subsurface = Rc::new(RefCell::new(None));

                let reposition_area = canvas.clone();
                let reposition_x11 = Rc::clone(&x11_child);
                let reposition_wl = Rc::clone(&wayland_subsurface);
                let reposition: Rc<dyn Fn()> = Rc::new(move || {
                    let Some(root) = reposition_area.root() else {
                        return;
                    };
                    let Ok(root_window) = root.downcast::<gtk::Window>() else {
                        return;
                    };
                    if let Some(child_window) = *reposition_x11.borrow() {
                        if let Err(error) =
                            move_resize_x11_child_window(&reposition_area, &root_window, child_window)
                        {
                            eprintln!("GTK Vulkan canvas resize failed: {error}");
                        }
                    }
                    if let Some(sub) = reposition_wl.borrow_mut().as_mut() {
                        if let Err(error) =
                            move_wayland_subsurface(&reposition_area, &root_window, sub)
                        {
                            eprintln!("GTK Wayland Vulkan canvas reposition failed: {error}");
                        }
                    }
                });
                self.vulkan_reposition_hooks
                    .borrow_mut()
                    .insert(spec.id, Rc::clone(&reposition));

                let resize_hook = Rc::clone(&reposition);
                canvas.connect_resize(move |_, _, _| {
                    resize_hook();
                });
                let map_hook = Rc::clone(&reposition);
                canvas.connect_map(move |_| {
                    map_hook();
                });
                let unmap_wl = Rc::clone(&wayland_subsurface);
                canvas.connect_unmap(move |_| {
                    if let Some(sub) = *unmap_wl.borrow() {
                        hide_wayland_subsurface(sub);
                    }
                });
                let unrealize_wl = Rc::clone(&wayland_subsurface);
                canvas.connect_unrealize(move |_| {
                    if let Some(sub) = unrealize_wl.borrow_mut().take() {
                        destroy_wayland_subsurface(sub);
                    }
                });

                NativeWidget::VulkanCanvas(NativeVulkanCanvas {
                    area: canvas,
                    x11_child,
                    wayland_subsurface,
                    demo_cube,
                })
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox => {
                let label = spec.text.clone().unwrap_or_else(|| "Checkbox".to_owned());
                let check = gtk::CheckButton::with_label(&label);
                install_checkbox_accessible_actions(&check);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let suppressed = Rc::clone(&echo_suppression);
                check.connect_toggled(move |value| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    events.borrow_mut().push_back(UiEvent::Toggled {
                        widget_id,
                        checked: value.is_active(),
                    });
                });
                NativeWidget::Checkbox(check)
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => {
                // GTK 4.10 deprecates `ComboBoxText`; `DropDown` backed by a
                // `StringList` is the replacement and keeps the same
                // select-one-of-N contract.
                let items = combo_box_options(spec);
                let item_refs: Vec<&str> = items.iter().map(String::as_str).collect();
                let combo_box = gtk::DropDown::from_strings(&item_refs);
                combo_box.set_enable_search(true);
                combo_box.set_selected(0);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let suppressed = Rc::clone(&echo_suppression);
                combo_box.connect_selected_notify(move |value| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    let selected = value
                        .selected_item()
                        .and_then(|item| item.downcast::<gtk::StringObject>().ok())
                        .map(|text| text.string().to_string());
                    let index = value.selected();
                    events.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected,
                        index: (index != gtk::INVALID_LIST_POSITION).then_some(index as usize),
                    });
                });
                NativeWidget::ComboBox(combo_box)
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Multiple);
                list.add_css_class("boxed-list");
                let items = combo_box_options(spec);
                for item in &items {
                    let label = gtk::Label::new(Some(item));
                    label.set_xalign(0.0);
                    let row = gtk::ListBoxRow::new();
                    row.set_child(Some(&label));
                    name_list_row(&row, std::slice::from_ref(item));
                    // GTK's default ListBoxRow focus handler wipes out
                    // multiple selections on window focus (`gtk_list_box_row_set_focus`
                    // treats row focus without Ctrl as an un-modified navigation,
                    // clearing all other selections and leaving only 1 item selected).
                    // Prevent row focus stealing so multi-selection persists.
                    row.set_focusable(false);
                    list.append(&row);
                }
                if !spec.selected_indices.is_empty() {
                    for index in &spec.selected_indices {
                        if let Some(row) = list.row_at_index(*index as i32) {
                            list.select_row(Some(&row));
                        }
                    }
                }
                let widget_id = spec.id;
                wire_list_box_selection(&list, widget_id, &events, &echo_suppression);
                NativeWidget::MultiSelect(list)
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar => {
                let progress_bar = gtk::ProgressBar::new();
                progress_bar.set_fraction(parse_progress_fraction(spec));
                // GTK's bare progress bar measures height 4, so an
                // unsized bar was allocated a degenerate strip pinned to the
                // window's top edge. Floor unsized bars at the Win32
                // default_widget_size (240x24); an explicit or computed size
                // still replaces the request.
                if spec.size.is_none() {
                    progress_bar
                        .set_size_request(DEFAULT_PROGRESS_BAR_SIZE.0, DEFAULT_PROGRESS_BAR_SIZE.1);
                }
                NativeWidget::ProgressBar(progress_bar)
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                list.add_css_class("boxed-list");
                list.add_css_class("frame");
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
                scroller.set_has_frame(true);
                scroller.add_css_class("frame");
                scroller.set_overlay_scrolling(true);
                scroller.set_propagate_natural_height(false);
                scroller.set_propagate_natural_width(false);
                let items = data_list_items(spec);
                self.data_list_items.insert(spec.id, items.clone());
                if !spec.row_icons.is_empty() {
                    self.row_icons.insert(spec.id, spec.row_icons.clone());
                }
                let theme_mode = self
                    .theme
                    .as_ref()
                    .map(|t| t.mode)
                    .unwrap_or(ThemeMode::Light);
                let drop_config = spec.row_drop_target.then(|| (Rc::clone(&events), spec.id));
                set_data_list_widget_items(&list, &items, &spec.row_icons, theme_mode, drop_config);

                let widget_id = spec.id;
                wire_list_box_selection(&list, widget_id, &events, &echo_suppression);

                NativeWidget::DataList(NativeDataList {
                    scroller,
                    list,
                    scrolling: false,
                })
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => {
                let area = gtk::DrawingArea::new();
                area.set_focusable(true);
                let model_ref: Rc<
                    RefCell<Option<Box<dyn native_gui_core::widgets::DataGridModel>>>,
                > = Rc::new(RefCell::new(None));
                let frozen_rows = Rc::new(Cell::new(0));
                let frozen_cols = Rc::new(Cell::new(0));
                let selection = Rc::new(RefCell::new(std::collections::HashSet::new()));
                let col_widths: Rc<RefCell<std::collections::HashMap<usize, i32>>> =
                    Rc::new(RefCell::new(std::collections::HashMap::new()));

                if !spec.data_grid_rows.is_empty() {
                    self.data_grid_rows
                        .insert(spec.id, std::sync::Arc::clone(&spec.data_grid_rows));
                    let simple = native_gui_core::widgets::SimpleDataGridModel {
                        rows: spec.data_grid_rows.as_ref().clone(),
                    };
                    *model_ref.borrow_mut() = Some(Box::new(simple));
                }

                if let Some(model) = model_ref.borrow().as_ref() {
                    let rows = model.row_count();
                    let cols = model.col_count();
                    area.set_content_width(data_grid_content_extent(
                        cols,
                        GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH,
                    ));
                    area.set_content_height(data_grid_content_extent(rows, 24));
                }

                let draw_model = Rc::clone(&model_ref);
                let draw_f_rows = Rc::clone(&frozen_rows);
                let draw_f_cols = Rc::clone(&frozen_cols);
                let draw_selection = Rc::clone(&selection);
                let draw_col_widths = Rc::clone(&col_widths);
                let font_size_px = Rc::new(Cell::new(
                    self.theme
                        .as_ref()
                        .map_or(13.0, |theme| f64::from(theme.typography.body_size) * 96.0 / 72.0)
                        .max(1.0),
                ));
                let draw_font_size_px = Rc::clone(&font_size_px);
                area.set_draw_func(move |area, ctx, _width, _height| {
                    let draw_base_font_px = draw_font_size_px.get().max(1.0);
                    ctx.set_source_rgb(1.0, 1.0, 1.0);
                    let _ = ctx.paint();
                    let model_opt = draw_model.borrow();
                    let sel = draw_selection.borrow();
                    let widths = draw_col_widths.borrow();
                    if let Some(model) = model_opt.as_ref() {
                        let layout = area.create_pango_layout(None);
                        let total_rows = model.row_count();
                        let total_cols = model.col_count();
                        let row_height = 24.0;
                        let f_rows = draw_f_rows.get();
                        let f_cols = draw_f_cols.get();
                        let content_w = f64::from(data_grid_content_width_for(total_cols, &widths));

                        let (clip_x1, clip_y1, clip_x2, clip_y2) = ctx.clip_extents().unwrap_or((
                            0.0,
                            0.0,
                            content_w,
                            total_rows as f64 * row_height,
                        ));

                        let r_start = f_rows
                            + ((clip_y1 / row_height).floor() as usize)
                                .saturating_sub(f_rows)
                                .min(total_rows);
                        let r_end = ((clip_y2 / row_height).ceil() as usize).min(total_rows);
                        let frozen_width = data_grid_col_x(&widths, f_cols);
                        let c_start = f_cols
                            + data_grid_col_at_x(&widths, total_cols, clip_x1)
                                .unwrap_or(0)
                                .saturating_sub(f_cols)
                                .min(total_cols);
                        let c_end = data_grid_col_at_x(&widths, total_cols, clip_x2 - 0.5)
                            .map(|col| (col + 1).min(total_cols))
                            .unwrap_or(total_cols);

                        let draw_cell =
                            |r: usize, c: usize, is_frozen_r: bool, is_frozen_c: bool| {
                                let col_width = f64::from(data_grid_col_width(&widths, c));
                                let col_x = data_grid_col_x(&widths, c);
                                let y = if is_frozen_r {
                                    (r as f64) * row_height + clip_y1
                                } else {
                                    (r as f64) * row_height
                                };
                                let x = if is_frozen_c { col_x + clip_x1 } else { col_x };

                                if !is_frozen_r
                                    && y < clip_y1 + (f_rows as f64 * row_height)
                                    && y >= (f_rows as f64 * row_height)
                                {
                                    return;
                                }
                                if !is_frozen_c && x < clip_x1 + frozen_width && x >= frozen_width {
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

                                draw_data_grid_cell_text(
                                    ctx,
                                    &layout,
                                    &text,
                                    DataGridCellRect {
                                        x,
                                        y,
                                        width: col_width,
                                        height: row_height,
                                    },
                                    DataGridCellTextStyle {
                                        alignment: attr.alignment.unwrap_or(
                                            native_gui_core::widgets::TextAlignment::Left,
                                        ),
                                        bold: attr.font_bold,
                                        italic: attr.font_italic,
                                        font_size: attr.font_size,
                                        base_font_size_px: draw_base_font_px,
                                    },
                                );
                            };

                        // Pin the visible band for the cell-read pass
                        // below so a synchronous delivery from a fetch hook
                        // cannot evict a row that is about to be drawn; the
                        // pin is released after the frozen-corner loop. Frozen
                        // rows read outside the scrolling band are folded in
                        // while the intervals touch; the single band cannot
                        // express a disjoint frozen prefix once the grid is
                        // scrolled away from the top.
                        let (pin_start, pin_end) = if f_rows > 0 && r_start <= f_rows {
                            (0, r_end.max(f_rows))
                        } else {
                            (r_start, r_end)
                        };
                        model.pin_visible_band(pin_start, pin_end.saturating_sub(pin_start));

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

                        // Release the visible-band pin opened for this
                        // pass.
                        model.clear_pinned_band();
                    }
                });

                let widget_id = spec.id;
                let selection_events = Rc::clone(&events);
                let click_model = Rc::clone(&model_ref);
                let click_selection = Rc::clone(&selection);
                let click_f_rows = Rc::clone(&frozen_rows);
                let click_f_cols = Rc::clone(&frozen_cols);
                let click_widths = Rc::clone(&col_widths);
                let gesture_state = Rc::new(RefCell::new(
                    native_gui_core::backend_support::grid_selection::GridSelectionGesture::default(
                    ),
                ));
                let selection_gesture = Rc::clone(&gesture_state);
                let pressed_state = Rc::clone(&gesture_state);
                let click = gtk::GestureClick::new();
                click.set_button(1);
                click.connect_pressed(move |gesture, _n_press, x, y| {
                    let Some(area) = gesture.widget() else {
                        return;
                    };
                    let model_opt = click_model.borrow();
                    if let Some(model) = model_opt.as_ref() {
                        if let Some((r, c)) = grid_cell_at_with_widths(
                            &area,
                            x,
                            y,
                            click_f_rows.get(),
                            click_f_cols.get(),
                            model.as_ref(),
                            &click_widths.borrow(),
                        ) {
                            area.grab_focus();
                            let modifiers = gesture.current_event_state();
                            let mut cells = click_selection.borrow_mut();
                            pressed_state.borrow_mut().begin(
                                &mut cells,
                                (r, c),
                                modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK),
                                modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK),
                            );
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
                            selection_events
                                .borrow_mut()
                                .push_back(UiEvent::GridSelectionChanged {
                                widget_id,
                                selected_ranges:
                                    native_gui_core::backend_support::grid_selection::ordered_cells(
                                        &cells,
                                    ),
                            });
                            area.queue_draw();
                        }
                    }
                });
                let released_state = Rc::clone(&gesture_state);
                click.connect_released(move |_, _, _, _| released_state.borrow_mut().end());
                let motion = gtk::EventControllerMotion::new();
                let motion_model = Rc::clone(&model_ref);
                let motion_selection = Rc::clone(&selection);
                let motion_events = Rc::clone(&events);
                let motion_f_rows = Rc::clone(&frozen_rows);
                let motion_f_cols = Rc::clone(&frozen_cols);
                let motion_widths = Rc::clone(&col_widths);
                motion.connect_motion(move |controller, x, y| {
                    if !controller
                        .current_event_state()
                        .contains(gtk::gdk::ModifierType::BUTTON1_MASK)
                    {
                        gesture_state.borrow_mut().end();
                        return;
                    }
                    let Some(area) = controller.widget() else {
                        return;
                    };
                    let model = motion_model.borrow();
                    let Some(model) = model.as_ref() else {
                        return;
                    };
                    let Some(cell) = grid_cell_at_with_widths(
                        &area,
                        x,
                        y,
                        motion_f_rows.get(),
                        motion_f_cols.get(),
                        model.as_ref(),
                        &motion_widths.borrow(),
                    ) else {
                        return;
                    };
                    let mut cells = motion_selection.borrow_mut();
                    let previous = cells.clone();
                    gesture_state.borrow_mut().extend(&mut cells, cell);
                    if *cells != previous {
                        motion_events
                            .borrow_mut()
                            .push_back(UiEvent::GridSelectionChanged {
                                widget_id,
                                selected_ranges:
                                    native_gui_core::backend_support::grid_selection::ordered_cells(
                                        &cells,
                                    ),
                            });
                        area.queue_draw();
                    }
                });
                area.add_controller(motion);

                let activated_events = Rc::clone(&events);
                let double_click_model = Rc::clone(&model_ref);
                let edit_f_rows = Rc::clone(&frozen_rows);
                let edit_f_cols = Rc::clone(&frozen_cols);
                let edit_widths = Rc::clone(&col_widths);
                click.connect_pressed(move |gesture, n_press, x, y| {
                    if n_press != 2 {
                        return;
                    }
                    let Some(area) = gesture.widget() else {
                        return;
                    };
                    let Some((r, c)) = double_click_model.borrow().as_ref().and_then(|model| {
                        grid_cell_at_with_widths(
                            &area,
                            x,
                            y,
                            edit_f_rows.get(),
                            edit_f_cols.get(),
                            model.as_ref(),
                            &edit_widths.borrow(),
                        )
                    }) else {
                        return;
                    };

                    let is_editable = {
                        let model_opt = double_click_model.borrow();
                        if let Some(model) = model_opt.as_ref() {
                            if r < model.row_count() {
                                if let Some(native_gui_core::widgets::GridCellEditor::Text) =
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
                        set_entry_has_popup(&entry, false);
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
                    selection_gesture,
                    col_widths,
                    font_size_px,
                })
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas => {
                // Refuse a spec surface the lane cannot
                // rasterize before any state is built (the shared model
                // already validates the buffer length).
                if let Some(surface) = &spec.canvas_surface {
                    canvas_surface_raster_geometry(surface)?;
                }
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

                let last_cursor = Rc::new(Cell::new((0.0_f32, 0.0_f32)));
                let motion_cursor = Rc::clone(&last_cursor);
                let motion_events = Rc::clone(&events);
                let motion = gtk::EventControllerMotion::new();
                motion.connect_motion(move |_controller, x, y| {
                    motion_cursor.set((x as f32, y as f32));
                    motion_events.borrow_mut().push_back(UiEvent::PointerMove {
                        widget_id,
                        x: x as f32,
                        y: y as f32,
                    });
                });
                area.add_controller(motion);
                install_canvas_pointer_scroll(&area, widget_id, &events, last_cursor);

                self.canvas_scenes.insert(spec.id, scene_cell);
                self.canvas_surfaces.insert(spec.id, surface_cell);
                NativeWidget::Canvas(area)
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog => {
                let label = spec
                    .text
                    .clone()
                    .unwrap_or_else(|| "Choose Color…".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((180, 40));
                button.set_size_request(width, height);
                self.button_labels.insert(spec.id, label);

                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let color_data = Rc::clone(&self.color_dialog_data);
                if let Some(ref data) = spec.color_dialog_data {
                    color_data.borrow_mut().insert(spec.id, data.clone());
                }

                button.connect_clicked(move |value| {
                    let owner_window = value
                        .root()
                        .and_then(|root| root.downcast::<gtk::Window>().ok());

                    let current_data = color_data
                        .borrow()
                        .get(&widget_id)
                        .cloned()
                        .unwrap_or_default();

                    let initial_gdk = rgba_to_gdk(current_data.initial);

                    let title = value
                        .label()
                        .map(|s| s.to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Choose Color".to_owned());

                    let dialog = gtk::ColorDialog::builder()
                        .title(title)
                        .modal(true)
                        .with_alpha(current_data.show_alpha)
                        .build();

                    let response_events = Rc::clone(&events);
                    let response_color_data = Rc::clone(&color_data);

                    dialog.choose_rgba(
                        owner_window.as_ref(),
                        Some(&initial_gdk),
                        None::<&gtk::gio::Cancellable>,
                        move |result| {
                            let selected = match result {
                                Ok(rgba) => {
                                    let chosen = gdk_to_rgba(&rgba);
                                    if let Some(data) =
                                        response_color_data.borrow_mut().get_mut(&widget_id)
                                    {
                                        data.remember_accepted(chosen);
                                    }
                                    Some(chosen)
                                }
                                Err(_) => None,
                            };

                            response_events
                                .borrow_mut()
                                .push_back(UiEvent::ColorSelected {
                                    widget_id,
                                    color: selected,
                                });
                        },
                    );
                });

                let auto_open = std::env::var("NATIVE_GUI_AUTO_OPEN_COLOR_CHOOSER")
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

                NativeWidget::ColorDialog(button)
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog => {
                let label = spec
                    .text
                    .clone()
                    .unwrap_or_else(|| "Choose Font…".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((180, 40));
                button.set_size_request(width, height);
                self.button_labels.insert(spec.id, label);

                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let font_data = Rc::clone(&self.font_dialog_data);
                if let Some(ref data) = spec.font_dialog_data {
                    font_data.borrow_mut().insert(spec.id, data.clone());
                }

                button.connect_clicked(move |value| {
                    let owner_window = value
                        .root()
                        .and_then(|root| root.downcast::<gtk::Window>().ok());

                    let current_data = font_data
                        .borrow()
                        .get(&widget_id)
                        .cloned()
                        .unwrap_or_else(|| FontDialogData::new(FontDescriptor::new("Sans", 12.0)));

                    let initial_pango = font_descriptor_to_pango(&current_data.initial);

                    let title = value
                        .label()
                        .map(|s| s.to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Choose Font".to_owned());

                    let dialog = gtk::FontDialog::builder().title(title).modal(true).build();

                    let response_events = Rc::clone(&events);
                    let response_font_data = Rc::clone(&font_data);

                    dialog.choose_font(
                        owner_window.as_ref(),
                        Some(&initial_pango),
                        None::<&gtk::gio::Cancellable>,
                        move |result| {
                            let selected = match result {
                                Ok(desc) => {
                                    let mut parsed = pango_to_font_descriptor(&desc);
                                    parsed.size_pt = current_data.clamp_size(parsed.size_pt);
                                    let effects = current_data.effects;
                                    if let Some(data) =
                                        response_font_data.borrow_mut().get_mut(&widget_id)
                                    {
                                        data.initial = parsed.clone();
                                    }
                                    Some((parsed, effects))
                                }
                                Err(_) => None,
                            };

                            response_events
                                .borrow_mut()
                                .push_back(UiEvent::FontSelected {
                                    widget_id,
                                    selection: selected,
                                });
                        },
                    );
                });

                let auto_open = std::env::var("NATIVE_GUI_AUTO_OPEN_FONT_CHOOSER")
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

                NativeWidget::FontDialog(button)
            }
            WidgetKind::Toolbar => {
                // GTK4 has no `GtkToolbar`; the lane composes a `gtk::Box` of
                // native buttons driven by the shared model,
                // matching the Win32 mapping. Declarative rows are applied
                // after registration.
                let root = gtk::Box::new(gtk_toolbar_orientation(spec.toolbar_orientation), 4);
                // The theme's tool-strip styling (padding, flat
                // children) rather than a row of framed push buttons.
                root.add_css_class("toolbar");
                NativeWidget::Toolbar(NativeToolbar {
                    root,
                    orientation: spec.toolbar_orientation,
                    items: Rc::new(RefCell::new(Vec::new())),
                    toggles: Rc::new(RefCell::new(Vec::new())),
                    syncing: Rc::new(Cell::new(false)),
                })
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => {
                let cal = gtk::Calendar::new();
                let (width, height) = spec.size.unwrap_or((280, 200));
                cal.set_size_request(width, height);
                if spec.calendar_selection_mode
                    != native_gui_core::widgets::CalendarSelectionMode::Single
                {
                    return Err(GuiError::UnsupportedCapability(
                        "calendar_selection_mode".to_owned(),
                    ));
                }
                if spec.calendar_min_date.is_some() || spec.calendar_max_date.is_some() {
                    return Err(GuiError::UnsupportedCapability(
                        "calendar_bounds".to_owned(),
                    ));
                }
                if spec.calendar_first_day_of_week
                    != native_gui_core::widgets::CalendarFirstDayOfWeek::LocaleDefault
                {
                    return Err(GuiError::UnsupportedCapability(
                        "calendar_first_day_of_week".to_owned(),
                    ));
                }
                let date = cal.date();
                let last_selected_date =
                    Rc::new(Cell::new(native_gui_core::widgets::CalendarDate::new(
                        date.year(),
                        date.month() as u32,
                        date.day_of_month() as u32,
                    )));
                if let Some(selected_date) = spec.calendar_selected_dates.first().copied() {
                    if spec.calendar_selected_dates.len() > 1 {
                        return Err(GuiError::UnsupportedCapability(
                            "calendar_multiple_selection".to_owned(),
                        ));
                    }
                    let selected = gtk_datetime_from_calendar_date(selected_date)?;
                    cal.select_day(&selected);
                    last_selected_date.set(selected_date);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                let last_selected = Rc::clone(&last_selected_date);
                let suppressed = Rc::clone(&echo_suppression);
                cal.connect_day_selected(move |c| {
                    if suppressed.get() > 0 {
                        return;
                    }
                    let date = c.date();
                    let selected_date = native_gui_core::widgets::CalendarDate::new(
                        date.year(),
                        date.month() as u32,
                        date.day_of_month() as u32,
                    );
                    if last_selected.get() == selected_date {
                        return;
                    }
                    last_selected.set(selected_date);
                    events
                        .borrow_mut()
                        .push_back(UiEvent::CalendarDateSelected {
                            widget_id,
                            date: selected_date,
                            selected_dates: vec![selected_date],
                        });
                });
                NativeWidget::Calendar(NativeCalendar {
                    calendar: cal,
                    last_selected_date,
                })
            }
            // `WidgetKind` is `#[non_exhaustive]` in native-gui-core, so a lane must
            // carry a wildcard even when it maps every variant today; refuse
            // unmapped kinds with the sibling backends' typed error (the crate split left this
            // match without the arm, and the
            // Linux-only lane had not been compiled since, so nothing caught
            // it until the WSL verification).
            _ => return Err(GuiError::UnsupportedWidget("unsupported widget kind")),
        };

        if let Some(color) = spec.background_color {
            apply_widget_background_color(&native, spec.id, color, &mut self.bg_providers)?;
        }

        if let Some((x, y)) = spec.position {
            apply_widget_position(&native, x, y);
        }

        // Native focus transitions feed `UiEvent::FocusChanged`:
        // `GtkEventControllerFocus` reports enter/leave whenever GTK moves
        // focus, including `grab_focus` from `Backend::set_focus`. The same
        // state guards the keyboard bridge below so key events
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

        // Keyboard keyboard bridge: focusable widgets report raw key
        // transitions; a stroke claimed by a registered menu accelerator is
        // left to GTK's accelerator pass (which reports `MenuItemSelected`),
        // the same precedence the Win32 lane resolves explicitly. Committed
        // text and the IME composition lifecycle are observed from an input
        // context: the canvas owns a dedicated one, while standard text
        // controls use GTK's own context, so direct typing and IME
        // commits both report `Char` and `TextChanged` stays the value-level
        // signal.
        #[cfg(feature = "widgets-canvas")]
        let is_vulkan_canvas = matches!(spec.kind, WidgetKind::VulkanCanvas | WidgetKind::GpuCanvas);
        #[cfg(not(feature = "widgets-canvas"))]
        let is_vulkan_canvas = false;
        if native_gui_core::focus::is_focusable(spec) || is_vulkan_canvas {
            use gtk::prelude::*;
            let keys = gtk::EventControllerKey::new();
            // Report before the control's own handlers run: a text
            // control's input context consumes the press while committing
            // the text, so a bubble-phase controller would never see the
            // `KeyDown` of a typed stroke (the Win32 lane reports at the
            // subclass proc for the same reason).
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            #[cfg(feature = "widgets-canvas")]
            let is_canvas = spec.kind == WidgetKind::Canvas;
            #[cfg(not(feature = "widgets-canvas"))]
            let is_canvas = false;
            if is_canvas {
                let im_context = gtk::IMMulticontext::new();
                im_context.set_client_widget(Some(native.widget()));
                bridge_im_context_events(
                    im_context.upcast_ref::<gtk::IMContext>(),
                    spec.id,
                    &events,
                );
                keys.set_im_context(Some(im_context.upcast_ref::<gtk::IMContext>()));
            } else {
                #[cfg(feature = "widgets-text")]
                if matches!(
                    spec.kind,
                    WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
                ) {
                    if let Some(im_context) = find_text_control_im_context(native.widget()) {
                        bridge_im_context_events(&im_context, spec.id, &events);
                    }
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
                        key: key
                            .name()
                            .map(|name| native_gui_core::gtk_key_name(name.as_str()))
                            .unwrap_or_default(),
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
                        key: key
                            .name()
                            .map(|name| native_gui_core::gtk_key_name(name.as_str()))
                            .unwrap_or_default(),
                        ctrl: state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
                        shift: state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
                        alt: state.contains(gtk::gdk::ModifierType::ALT_MASK),
                    });
                }
            });
            native.widget().add_controller(keys);
        }

        apply_accessibility(native.accessible_widget(), spec);
        if let Some(name) = spec.accessibility.name.as_deref() {
            self.accessible_names.insert(spec.id, name.to_owned());
        }
        self.widgets.insert(spec.id, native);
        if spec.kind == WidgetKind::Toolbar {
            // Compose the native buttons from the declarative rows.
            self.apply_toolbar_items(spec.id, &spec.toolbar_items, spec.toolbar_orientation)?;
        }
        if let Some(role) = spec.icon {
            let icon_capable = spec.kind == WidgetKind::Button || {
                #[cfg(feature = "widgets-pickers")]
                {
                    matches!(
                        spec.kind,
                        WidgetKind::FileChooserDialog
                            | WidgetKind::ColorDialog
                            | WidgetKind::FontDialog
                    )
                }
                #[cfg(not(feature = "widgets-pickers"))]
                {
                    false
                }
            };
            if icon_capable {
                // A declarative icon applies after
                // registration like the other creation-time spec fields.
                self.set_icon(spec.id, Some(role))?;
            }
        }
        #[cfg(feature = "widgets-pickers")]
        if spec.kind == WidgetKind::ColorDialog {
            if let Some(ref data) = spec.color_dialog_data {
                self.color_dialog_data
                    .borrow_mut()
                    .insert(spec.id, data.clone());
            }
        }
        #[cfg(feature = "widgets-pickers")]
        if spec.kind == WidgetKind::FontDialog {
            if let Some(ref data) = spec.font_dialog_data {
                self.font_dialog_data
                    .borrow_mut()
                    .insert(spec.id, data.clone());
            }
        }
        #[cfg(feature = "widgets-text")]
        if spec.kind == WidgetKind::TextInput && !spec.completion_items.is_empty() {
            // A declarative completion list applies after
            // registration like the other creation-time spec fields.
            let _ = self.set_text_completion_items(spec.id, &spec.completion_items);
        }
        #[cfg(feature = "widgets-text")]
        if spec.kind == WidgetKind::RichText && !spec.rich_text_runs.is_empty() {
            let _ = self.set_rich_text_runs(spec.id, &spec.rich_text_runs);
        }
        #[cfg(feature = "widgets-containers")]
        if spec.kind == WidgetKind::Tabs {
            // Labels supplied in the creation spec apply as pages attach;
            // `set_tab_items` updates the same list.
            self.tab_items.insert(spec.id, spec.tab_items.clone());
        }
        #[cfg(feature = "widgets-containers")]
        if spec.kind == WidgetKind::AlertDialog {
            self.alert_levels
                .borrow_mut()
                .insert(spec.id, spec.alert_level.unwrap_or(AlertLevel::Info));
        }
        #[cfg(feature = "widgets-containers")]
        let is_container_or_group =
            matches!(spec.kind, WidgetKind::Container | WidgetKind::GroupBox);
        #[cfg(not(feature = "widgets-containers"))]
        let is_container_or_group = spec.kind == WidgetKind::Container;
        if is_container_or_group {
            // Creation-time flow spacing/inset from the spec (the
            // `Ui::create_with` path); live updates use the setters.
            if let Some(gap) = spec.container_gap {
                let _ = self.set_container_gap(spec.id, gap);
            }
            if let Some(padding) = spec.container_padding {
                let _ = self.set_container_padding(spec.id, padding);
            }
        }
        if spec.row_drag_source || spec.row_drop_target {
            let _ = self.set_row_drag(spec.id, spec.row_drag_source, spec.row_drop_target);
        }
        if spec.file_drop_target {
            let _ = self.set_file_drop_target(spec.id, true);
        }
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        // The menu keeps its live `items` model only; the bar is
        // built from it in `attach_menu_to_window`. A private empty model
        // there left every attached GTK menu bar (paint, notepad, file
        // manager, menu example) rendering no entries at all.
        // `slots` records the model order for the dynamic operations.
        let items = gtk::gio::Menu::new();
        self.menus.borrow_mut().insert(
            menu_id,
            NativeMenu {
                items,
                slots: Vec::new(),
                entries: HashMap::new(),
                submenus: HashMap::new(),
            },
        );
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        _slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        let mut menus = self.menus.borrow_mut();
        let Some(parent) = menus.get_mut(&parent_id) else {
            return Err(GuiError::Backend(format!(
                "Parent menu not found: {}",
                parent_id.0
            )));
        };
        let items = gtk::gio::Menu::new();
        // Shared labels mark access keys with `&`; GTK underlines the
        // character after `_`.
        let label = native_gui_core::menus::translate_access_keys(
            text,
            native_gui_core::menus::AccessKeyStyle::Underscore,
        );
        parent.items.append_submenu(Some(&label), &items);
        // The parent slot records where the submenu sits, so
        // `remove_submenu` can detach it again.
        parent.slots.push(NativeMenuSlot::Submenu(submenu_id));
        parent.submenus.insert(submenu_id, text.to_owned());
        menus.insert(
            submenu_id,
            NativeMenu {
                items,
                slots: Vec::new(),
                entries: HashMap::new(),
                submenus: HashMap::new(),
            },
        );
        self.menu_parents.insert(submenu_id, parent_id);
        drop(menus);
        self.notify_tray_menu_updated(parent_id);
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        // Validate the shortcut before touching the model:
        // a rejected accelerator leaves no dangling row.
        let accel = menu_accelerator(shortcut)?;
        let mut menus = self.menus.borrow_mut();
        let Some(menu) = menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        let detailed = format!("app.{}", menu_action_name(menu_id, item_id));
        // Shared labels mark access keys with `&`; GTK underlines the
        // character after `_`.
        let label = native_gui_core::menus::translate_access_keys(
            text,
            native_gui_core::menus::AccessKeyStyle::Underscore,
        );
        menu.items.append(Some(&label), Some(&detailed));
        menu.slots.push(NativeMenuSlot::Item(item_id));
        menu.entries.insert(
            item_id,
            NativeMenuItemData {
                item_id,
                text: text.to_owned(),
                shortcut: shortcut.map(str::to_owned),
                enabled: true,
            },
        );

        self.menu_item_homes.insert(item_id, menu_id);
        drop(menus);
        self.register_menu_action(menu_id, item_id, accel.as_deref());
        self.notify_tray_menu_updated(menu_id);
        Ok(())
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        let Some(menu_id) = self.menu_item_homes.get(&item_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let mut menus = self.menus.borrow_mut();
        let Some(menu) = menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let Some(position) = menu
            .slots
            .iter()
            .position(|slot| *slot == NativeMenuSlot::Item(item_id))
        else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        // A `gio::Menu` row is immutable once appended, so a relabel is a
        // remove + insert at the same position; the action (and its
        // accelerator) is untouched.
        let label = native_gui_core::menus::translate_access_keys(
            text,
            native_gui_core::menus::AccessKeyStyle::Underscore,
        );
        let detailed = format!("app.{}", menu_action_name(menu_id, item_id));
        menu.items.remove(position as i32);
        menu.items
            .insert(position as i32, Some(&label), Some(&detailed));
        if let Some(entry) = menu.entries.get_mut(&item_id) {
            entry.text = text.to_owned();
        }
        drop(menus);
        self.notify_tray_menu_updated(menu_id);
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
        // Validate before mutating; an index past the end
        // appends, matching the shared rule.
        let accel = menu_accelerator(shortcut)?;
        let mut menus = self.menus.borrow_mut();
        let Some(menu) = menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        let position = index.min(menu.slots.len());
        let detailed = format!("app.{}", menu_action_name(menu_id, item_id));
        let label = native_gui_core::menus::translate_access_keys(
            text,
            native_gui_core::menus::AccessKeyStyle::Underscore,
        );
        menu.items
            .insert(position as i32, Some(&label), Some(&detailed));
        menu.slots.insert(position, NativeMenuSlot::Item(item_id));
        menu.entries.insert(
            item_id,
            NativeMenuItemData {
                item_id,
                text: text.to_owned(),
                shortcut: shortcut.map(str::to_owned),
                enabled: true,
            },
        );

        self.menu_item_homes.insert(item_id, menu_id);
        drop(menus);
        self.register_menu_action(menu_id, item_id, accel.as_deref());
        self.notify_tray_menu_updated(menu_id);
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let Some(menu_id) = self.menu_item_homes.remove(&item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        if let Some(menu) = self.menus.borrow_mut().get_mut(&menu_id) {
            if let Some(position) = menu
                .slots
                .iter()
                .position(|slot| *slot == NativeMenuSlot::Item(item_id))
            {
                menu.items.remove(position as i32);
                menu.slots.remove(position);
            }
            menu.entries.remove(&item_id);
        }
        self.drop_menu_item_action(menu_id, item_id);
        self.notify_tray_menu_updated(menu_id);
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        let Some(parent_id) = self.menu_parents.remove(&submenu_id) else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        if let Some(parent) = self.menus.borrow_mut().get_mut(&parent_id) {
            if let Some(position) = parent
                .slots
                .iter()
                .position(|slot| *slot == NativeMenuSlot::Submenu(submenu_id))
            {
                parent.items.remove(position as i32);
                parent.slots.remove(position);
            }
            parent.submenus.remove(&submenu_id);
        }
        // Detach the whole subtree: its rows, their actions, and any nested
        // submenus leave with it (mirrors the shared `remove_submenu` rule).
        self.drop_menu_subtree(submenu_id);
        self.notify_tray_menu_updated(parent_id);
        Ok(())
    }

    fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        // GTK4 menus are action-based, so item sensitivity lives on the
        // item's `SimpleAction` (named `menu_<menu>_<item>`); there is no
        // widget flag to toggle (the row lookup is the record).
        let Some(menu_id) = self.menu_item_homes.get(&item_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let name = menu_action_name(menu_id, item_id);
        if let Some(action) = self.app.lookup_action(&name) {
            if let Ok(action) = action.downcast::<gtk::gio::SimpleAction>() {
                action.set_enabled(enabled);
                if let Some(menu) = self.menus.borrow_mut().get_mut(&menu_id) {
                    if let Some(entry) = menu.entries.get_mut(&item_id) {
                        entry.enabled = enabled;
                    }
                }
                self.notify_tray_menu_updated(menu_id);
                return Ok(());
            }
        }
        Err(GuiError::Backend(format!(
            "Menu item not found: {}",
            item_id.0
        )))
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(NativeWidget::Window(window)) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        let menus = self.menus.borrow();
        let Some(menu) = menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // The menu bar lives at the top of the window's multi-child host;
        // prepending keeps the bar above every existing child and
        // leaves the host as the window's single child.
        //
        // Build the bar here from the menu's live `items` model, the
        // one `add_submenu` and `create_menu_item` populate. Building it from
        // a private empty model left every attached GTK menu bar blank; the
        // shared model also keeps later changes (dynamic menu items) live.
        let window = window.clone();
        let menu_bar = gtk::PopoverMenuBar::from_model(Some(&menu.items));
        drop(menus);
        let host = self.ensure_window_host(window_id, &window);
        host.prepend(&menu_bar);
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let menus = self.menus.borrow();
        let Some(menu) = menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        // Reuse the same gio::Menu model the menu bar was built from; items
        // already carry `app.<action>` entries, so selecting one emits the
        // same `UiEvent::MenuItemSelected` as the menu bar.
        let model = menu.items.clone();
        drop(menus);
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

    fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !matches!(widget, NativeWidget::Window(_)) {
            return Err(GuiError::UnsupportedWidget("set_close_guard"));
        }
        let mut close_guards = self.close_guards.borrow_mut();
        if guarded {
            close_guards.insert(widget_id);
        } else {
            close_guards.remove(&widget_id);
        }
        Ok(())
    }

    fn set_combo_box_items(&mut self, widget_id: WidgetId, _items: &[String]) -> GuiResult<()> {
        #[cfg(feature = "widgets-choice")]
        {
            let Some(NativeWidget::ComboBox(combo_box)) = self.widgets.get(&widget_id) else {
                return match self.widgets.get(&widget_id) {
                    None => Err(GuiError::WidgetNotFound(widget_id.0)),
                    Some(_) => Err(GuiError::UnsupportedWidget("set_combo_box_items")),
                };
            };
            let combo_box = combo_box.clone();
            let previous = combo_box.selected();
            let refs: Vec<&str> = _items.iter().map(String::as_str).collect();
            let model = gtk::StringList::new(&refs);
            // Swapping the model re-selects natively; the shared contract keeps
            // the index when still valid, silently (no SelectionChanged echo).
            self.without_echo(|| {
                combo_box.set_model(Some(&model));
                let keep =
                    previous != gtk::INVALID_LIST_POSITION && (previous as usize) < _items.len();
                combo_box.set_selected(if keep {
                    previous
                } else if _items.is_empty() {
                    gtk::INVALID_LIST_POSITION
                } else {
                    0
                });
            });
            Ok(())
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            self.unsupported_widget_for(widget_id, "set_combo_box_items")
        }
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        let parent = self.widgets.values().find_map(|widget| match widget {
            NativeWidget::Window(window) => Some(window.clone()),
            _ => None,
        });

        // GTK 4.10 deprecates `MessageDialog`; `AlertDialog::choose` is the
        // replacement. Its buttons carry index response ids, so the Yes button
        // (index 0) confirms and both No and a dismissed dialog do not.
        let dialog = gtk::AlertDialog::builder()
            .modal(true)
            .message(title)
            .detail(message)
            .build();
        dialog.set_buttons(&["Yes", "No"]);
        dialog.set_default_button(0);
        dialog.set_cancel_button(1);

        let events = Rc::clone(&self.events);
        dialog.choose(
            parent.as_ref(),
            None::<&gtk::gio::Cancellable>,
            move |result| {
                events.borrow_mut().push_back(UiEvent::DialogResponse {
                    token,
                    confirmed: matches!(result, Ok(0)),
                });
            },
        );
        Ok(())
    }

    fn native_window_handle(
        &self,
        window_id: WidgetId,
    ) -> GuiResult<native_gui_core::window_handle::NativeWindowHandle> {
        use native_gui_core::window_handle::NativeWindowHandle;
        let Some(widget) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        let NativeWidget::Window(window) = widget else {
            return Err(GuiError::UnsupportedWidget("native_window_handle"));
        };
        let Some(surface) = window.surface() else {
            return Err(GuiError::Backend(
                "GTK surface is not available yet; call after showing the window".to_owned(),
            ));
        };
        if let Ok(wayland_surface) = surface.clone().downcast::<gdk4_wayland::WaylandSurface>() {
            let Ok(wayland_display) = wayland_surface
                .display()
                .downcast::<gdk4_wayland::WaylandDisplay>()
            else {
                return Err(GuiError::Backend(
                    "Failed to access Wayland display".to_owned(),
                ));
            };
            // SAFETY: wayland_surface is a live WaylandSurface GObject of this window, so gdk_wayland_surface_get_wl_surface returns its wl_surface pointer (null-checked below).
            let wl_surface = unsafe {
                gdk4_wayland::ffi::gdk_wayland_surface_get_wl_surface(
                    wayland_surface.to_glib_none().0,
                )
            };
            // SAFETY: wayland_display is the live WaylandDisplay of that surface, so gdk_wayland_display_get_wl_display returns its wl_display pointer (null-checked below).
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
            return Ok(NativeWindowHandle::Wayland {
                surface: wl_surface as usize,
                display: wl_display as usize,
            });
        }
        if let Ok(x11_surface) = surface.clone().downcast::<gdk4_x11::X11Surface>() {
            let Ok(x11_display) = x11_surface.display().downcast::<gdk4_x11::X11Display>() else {
                return Err(GuiError::Backend("Failed to access X11 display".to_owned()));
            };
            // SAFETY: x11_display is the live X11Display of this surface, so gdk_x11_display_get_xdisplay returns the Xlib Display* GDK owns for it (null-checked below).
            let xdisplay = unsafe {
                gdk4_x11::ffi::gdk_x11_display_get_xdisplay(x11_display.to_glib_none().0)
            };
            let xid = x11_surface.xid();
            if xdisplay.is_null() || xid == 0 {
                return Err(GuiError::Backend(
                    "X11 native handles are not available yet".to_owned(),
                ));
            }
            return Ok(NativeWindowHandle::X11 {
                window: xid,
                display: xdisplay as usize,
            });
        }
        Err(GuiError::UnsupportedCapability(
            "native_window_handle (unknown GDK backend)".to_owned(),
        ))
    }

    fn show_file_dialog(
        &mut self,
        token: u64,
        request: &native_gui_core::file_dialog::FileDialog,
    ) -> GuiResult<()> {
        let parent = self.widgets.values().find_map(|widget| match widget {
            NativeWidget::Window(window) => Some(window.clone()),
            _ => None,
        });
        let (default_title, accept) = match request.mode {
            FileChooserMode::OpenFile => ("Select File", "Open"),
            FileChooserMode::PickFolder => ("Select Folder", "Select Folder"),
            FileChooserMode::SaveFile => ("Save As", "Save"),
        };
        let dialog = gtk::FileDialog::builder()
            .title(request.title.as_deref().unwrap_or(default_title))
            .modal(true)
            .accept_label(accept)
            .build();
        if !request.filters.is_empty() {
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            for spec in &request.filters {
                let filter = gtk::FileFilter::new();
                filter.set_name(Some(&spec.name));
                for pattern in &spec.patterns {
                    filter.add_pattern(pattern);
                }
                filters.append(&filter);
            }
            if let Some(first) = filters.item(0).and_downcast::<gtk::FileFilter>() {
                dialog.set_default_filter(Some(&first));
            }
            dialog.set_filters(Some(&filters));
        }
        if let Some(folder) = &request.folder {
            dialog.set_initial_folder(Some(&gtk::gio::File::for_path(folder)));
        }
        if let Some(name) = &request.suggested_name {
            dialog.set_initial_name(Some(name));
        }

        let events = Rc::clone(&self.events);
        let respond = move |paths: Vec<std::path::PathBuf>| {
            events
                .borrow_mut()
                .push_back(UiEvent::FileDialogResponse { token, paths });
        };
        let single = move |result: Result<gtk::gio::File, gtk::glib::Error>| {
            respond(
                result
                    .ok()
                    .and_then(|file| file.path())
                    .into_iter()
                    .collect(),
            );
        };
        let cancellable = None::<&gtk::gio::Cancellable>;
        match request.mode {
            FileChooserMode::OpenFile if request.multiple => {
                let events = Rc::clone(&self.events);
                dialog.open_multiple(parent.as_ref(), cancellable, move |result| {
                    let paths = result
                        .ok()
                        .map(|files| {
                            (0..files.n_items())
                                .filter_map(|index| files.item(index))
                                .filter_map(|item| item.downcast::<gtk::gio::File>().ok())
                                .filter_map(|file| file.path())
                                .collect()
                        })
                        .unwrap_or_default();
                    events
                        .borrow_mut()
                        .push_back(UiEvent::FileDialogResponse { token, paths });
                });
            }
            FileChooserMode::OpenFile => dialog.open(parent.as_ref(), cancellable, single),
            FileChooserMode::PickFolder => {
                dialog.select_folder(parent.as_ref(), cancellable, single)
            }
            FileChooserMode::SaveFile => dialog.save(parent.as_ref(), cancellable, single),
        }
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // An icon-capable button owns a composed
        // child, so the label update rebuilds the presentation from the
        // recorded halves instead of replacing the icon child.
        let icon_capable = matches!(widget, NativeWidget::Button(_)) || {
            #[cfg(feature = "widgets-pickers")]
            {
                matches!(
                    widget,
                    NativeWidget::FileChooserDialog(_)
                        | NativeWidget::ColorDialog(_)
                        | NativeWidget::FontDialog(_)
                )
            }
            #[cfg(not(feature = "widgets-pickers"))]
            {
                false
            }
        };
        if icon_capable {
            self.button_labels.insert(widget_id, text.to_owned());
            return self.refresh_button_presentation(widget_id);
        }

        match widget {
            NativeWidget::Window(value) => value.set_title(Some(text)),
            NativeWidget::Label(value) => value.set_label(text),
            #[cfg(feature = "widgets-choice")]
            NativeWidget::RadioButton(value) => value.set_label(Some(text)),
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::DatePicker(value) => value.button.set_label(text),
            #[cfg(feature = "widgets-text")]
            NativeWidget::LinkLabel(value) => value.set_label(text),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::AlertDialog(value) => value.set_label(text),
            // Rewriting identical text resets the cursor to 0, so an
            // app that echoes `TextChanged` back through `set_text` would
            // insert each keystroke at the start ("fish" -> "hsif").
            // Programmatic writes are silent (no `TextChanged` echo);
            // the `changed` handlers skip while `echo_suppression` is held.
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(value) => {
                if value.text() != text {
                    self.without_echo(|| value.set_text(text));
                }
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(value) | NativeWidget::RichText(value) => {
                let buffer = value.view.buffer();
                let (start, end) = buffer.bounds();
                if buffer.text(&start, &end, true) != text {
                    self.without_echo(|| buffer.set_text(text));
                }
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::Checkbox(value) => value.set_label(Some(text)),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::GroupBox(value) => {
                let Some(frame) = &value.label_frame else {
                    return Err(GuiError::UnsupportedWidget("set_text"));
                };
                frame.set_label(Some(text));
            }
            // Icon-capable buttons returned above.
            NativeWidget::Button(_) => {
                unreachable!("icon-capable buttons recompose above")
            }
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::FileChooserDialog(_)
            | NativeWidget::ColorDialog(_)
            | NativeWidget::FontDialog(_) => {
                unreachable!("icon-capable buttons recompose above")
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::ComboBox(_) | NativeWidget::MultiSelect(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            NativeWidget::Container(_) | NativeWidget::Toolbar(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::Calendar(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            #[cfg(feature = "widgets-containers")]
            NativeWidget::SplitPane(_) | NativeWidget::Separator(_) | NativeWidget::Tabs(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(_)
            | NativeWidget::TreeView(_)
            | NativeWidget::DataList(_)
            | NativeWidget::DataGrid(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            // Cocoa parity: typing into a SpinBox writes its entry, and a plain
            // integer also moves the value (the adjustment clamps it to the
            // range). Programmatic writes are silent like the other inputs.
            #[cfg(feature = "widgets-range")]
            NativeWidget::SpinBox(spin) => {
                self.without_echo(|| match text.trim().parse::<i32>() {
                    Ok(parsed) => spin.set_value(f64::from(parsed)),
                    Err(_) => spin.set_text(text),
                });
            }
            #[cfg(feature = "widgets-range")]
            NativeWidget::ProgressBar(_) | NativeWidget::Slider(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            #[cfg(feature = "widgets-canvas")]
            NativeWidget::VulkanCanvas(_) | NativeWidget::Canvas(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
            #[cfg(feature = "widgets-media")]
            NativeWidget::Image(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
        }
        // A new checkbox or radio caption re-points GTK's caption relation;
        // keep the application's accessible name in charge.
        if let Some(name) = self.accessible_names.get(&widget_id) {
            set_accessible_label(widget.accessible_widget(), name);
        }

        Ok(())
    }

    fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        match self.widgets.get(&widget_id) {
            Some(NativeWidget::Label(label)) => {
                label.set_xalign(match alignment {
                    LabelAlignment::Left => 0.0,
                    LabelAlignment::Center => 0.5,
                    LabelAlignment::Right => 1.0,
                });
                label.set_halign(if alignment == LabelAlignment::Left {
                    gtk::Align::Start
                } else {
                    gtk::Align::Fill
                });
                Ok(())
            }
            Some(NativeWidget::Button(button)) => {
                let xalign = match alignment {
                    LabelAlignment::Left => 0.0,
                    LabelAlignment::Center => 0.5,
                    LabelAlignment::Right => 1.0,
                };
                if let Some(child) = button.child() {
                    if let Ok(label) = child.downcast::<gtk::Label>() {
                        label.set_xalign(xalign);
                    }
                }
                Ok(())
            }
            Some(_) => Err(GuiError::UnsupportedWidget("set_label_alignment")),
            None => Err(GuiError::WidgetNotFound(widget_id.0)),
        }
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        let Some(NativeWidget::Label(label)) = self.widgets.get(&widget_id) else {
            return if self.widgets.contains_key(&widget_id) {
                Err(GuiError::UnsupportedWidget("set_label_wrap"))
            } else {
                Err(GuiError::WidgetNotFound(widget_id.0))
            };
        };
        let label = label.clone();
        self.label_wrap_modes.insert(widget_id, wrap);
        let explicit = self.explicit_sizes.contains_key(&widget_id);
        if explicit || self.layout_sizes.contains_key(&widget_id) {
            self.sync_bounded_label_ellipsize(widget_id, explicit)?;
        } else {
            apply_gtk_label_wrap(&label, wrap);
        }
        Ok(())
    }

    fn text_selection(&self, widget_id: WidgetId) -> GuiResult<(usize, usize)> {
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[allow(unreachable_patterns)]
        match widget {
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(value) => {
                let (start, end) = value
                    .selection_bounds()
                    .unwrap_or_else(|| (value.position(), value.position()));
                Ok((
                    start.min(end).max(0) as usize,
                    start.max(end).max(0) as usize,
                ))
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(value) | NativeWidget::RichText(value) => {
                let buffer = value.view.buffer();
                let (start, end) = buffer.selection_bounds().map_or_else(
                    || {
                        let at = buffer.cursor_position();
                        (at, at)
                    },
                    |(start, end)| (start.offset(), end.offset()),
                );
                Ok((start.max(0) as usize, end.max(0) as usize))
            }
            _ => Err(GuiError::UnsupportedWidget("text_selection")),
        }
    }

    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        _start: usize,
        _end: usize,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // GTK positions selections in characters, matching the shared
        // contract, so the offsets apply directly.
        #[allow(unreachable_patterns)]
        match widget {
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(value) => {
                value.select_region(_start as i32, _end as i32);
                Ok(())
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(value) | NativeWidget::RichText(value) => {
                let buffer = value.view.buffer();
                let start_iter = buffer.iter_at_offset(_start as i32);
                let end_iter = buffer.iter_at_offset(_end as i32);
                buffer.select_range(&start_iter, &end_iter);
                // Keep a programmatic jump (find, go to line) on screen.
                value
                    .view
                    .scroll_to_mark(&buffer.get_insert(), 0.1, false, 0.0, 0.0);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_text_selection")),
        }
    }

    #[allow(deprecated)] // `GtkEntryCompletion` is deprecated since 4.10.
    fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-text")]
        {
            let NativeWidget::TextInput(entry) = widget else {
                return Err(GuiError::UnsupportedWidget("set_text_completion_items"));
            };
            let entry = entry.clone();

            // Replace (or clear) the previous wiring first: the old `changed`,
            // key, and focus handlers are disconnected so a re-set list cannot
            // stack handlers and double-report events.
            if let Some(previous) = self.completions.remove(&widget_id) {
                previous.detach(&entry);
            }
            set_entry_has_popup(&entry, !items.is_empty());
            if items.is_empty() {
                // An empty list means completion is off (shared contract).
                return Ok(());
            }

            let native = text_completion::build(&entry, widget_id, items, &self.events);
            entry.set_completion(Some(&native.completion));
            self.completions.insert(widget_id, native);
            Ok(())
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = widget;
            let _ = items;
            Err(GuiError::UnsupportedWidget("set_text_completion_items"))
        }
    }

    fn set_rich_text_runs(
        &mut self,
        widget_id: WidgetId,
        runs: &[native_gui_core::TextRun],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-text")]
        {
            let view = match widget {
                NativeWidget::RichText(view) | NativeWidget::TextArea(view) => &view.view,
                _ => return Err(GuiError::UnsupportedWidget("set_rich_text_runs")),
            };
            apply_rich_text_runs(view, runs)?;
            Ok(())
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = widget;
            let _ = runs;
            Err(GuiError::UnsupportedWidget("set_rich_text_runs"))
        }
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.set_placeholder_text(widget_id, text)
    }

    fn set_password_mode(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::PasswordMode)?;
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextInput(entry) = widget {
            entry.set_visibility(!enabled);
            return Ok(());
        }
        let _ = enabled;
        Err(GuiError::UnsupportedWidget("set_password_mode"))
    }

    fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        self.set_monospace(widget_id, monospace)
    }

    fn set_font(
        &mut self,
        widget_id: WidgetId,
        font: Option<&native_gui_core::FontDescriptor>,
    ) -> GuiResult<()> {
        if let Some(descriptor) = font {
            descriptor
                .validate()
                .map_err(|error| GuiError::Backend(error.to_string()))?;
        }
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::Font)?;

        let class = format!("native-gui-wfont-{}", widget_id.0);
        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::Backend(
                "No default GTK display available".to_owned(),
            ));
        };

        if let Some(descriptor) = font {
            let escaped = descriptor.family.replace('\\', "\\\\").replace('"', "\\\"");
            let weight = match descriptor.weight {
                native_gui_core::FontWeight::Thin => 100,
                native_gui_core::FontWeight::Light => 300,
                native_gui_core::FontWeight::Regular => 400,
                native_gui_core::FontWeight::Medium => 500,
                native_gui_core::FontWeight::Semibold => 600,
                native_gui_core::FontWeight::Bold => 700,
                native_gui_core::FontWeight::Black => 900,
            };
            let style = if descriptor.italic {
                "italic"
            } else {
                "normal"
            };
            let css = format!(
                ".{class}, .{class} > * {{ font-family: \"{escaped}\"; font-size: {}pt; font-weight: {weight}; font-style: {style}; }}",
                descriptor.size_pt
            );
            if let Some(provider) = self.custom_font_providers.get(&widget_id) {
                provider.load_from_string(&css);
            } else {
                let provider = gtk::CssProvider::new();
                provider.load_from_string(&css);
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
                self.custom_font_providers.insert(widget_id, provider);
            }
            widget.widget().add_css_class(&class);
            #[cfg(feature = "widgets-text")]
            if let NativeWidget::TextArea(area) = widget {
                area.view.add_css_class(&class);
            }
        } else {
            widget.widget().remove_css_class(&class);
            #[cfg(feature = "widgets-text")]
            if let NativeWidget::TextArea(area) = widget {
                area.view.remove_css_class(&class);
            }
            if let Some(provider) = self.custom_font_providers.remove(&widget_id) {
                gtk::style_context_remove_provider_for_display(&display, &provider);
            }
        }
        widget.widget().queue_resize();
        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        set_accessible_label(widget.accessible_widget(), name);
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
            set_accessible_label(&area.view, name);
        }
        self.accessible_names.insert(widget_id, name.to_owned());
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

        widget
            .accessible_widget()
            .update_property(&[gtk::accessible::Property::Description(description)]);
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
            area.view
                .update_property(&[gtk::accessible::Property::Description(description)]);
        }
        Ok(())
    }

    fn post_accessible_notification(
        &mut self,
        widget_id: WidgetId,
        notification: AccessibleNotification,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match notification {
            AccessibleNotification::ValueChanged => {
                widget.ensure_property(WidgetProperty::Value)?;
                #[cfg(feature = "widgets-range")]
                {
                    let (value, text) = match widget {
                        NativeWidget::Slider(slider) => {
                            let value = slider.value();
                            (value, value.round().to_string())
                        }
                        NativeWidget::SpinBox(spin) => {
                            let value = spin.value();
                            (value, value.round().to_string())
                        }
                        NativeWidget::ProgressBar(progress) => {
                            let value = progress.fraction();
                            (value, format!("{:.0}%", value * 100.0))
                        }
                        _ => return Err(GuiError::UnsupportedWidget("accessible value update")),
                    };
                    widget.widget().update_property(&[
                        gtk::accessible::Property::ValueNow(value),
                        gtk::accessible::Property::ValueText(&text),
                    ]);
                    announce_accessibility_update(widget.widget(), &text);
                }
                #[cfg(not(feature = "widgets-range"))]
                {
                    return Err(GuiError::UnsupportedWidget("accessible value update"));
                }
            }
            AccessibleNotification::TextChanged => {
                let text: Option<gtk::glib::GString> = match widget {
                    #[cfg(feature = "widgets-text")]
                    NativeWidget::TextInput(entry) => Some(entry.text()),
                    #[cfg(feature = "widgets-text")]
                    NativeWidget::TextArea(view) | NativeWidget::RichText(view) => {
                        let buffer = view.view.buffer();
                        let (start, end) = buffer.bounds();
                        Some(buffer.text(&start, &end, true))
                    }
                    _ => None,
                };
                if let Some(text) = text {
                    widget
                        .widget()
                        .update_property(&[gtk::accessible::Property::ValueText(&text)]);
                }
                announce_accessibility_update(widget.widget(), "Text updated");
            }
            // GTK reports focus through the native focus transition generated
            // by set_focus; Accessible has no writable focused state.
            AccessibleNotification::FocusChanged => {}
            AccessibleNotification::Announcement(message) => {
                announce_accessibility_update(widget.widget(), &message)
            }
        }
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, _checked: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Checked)?;

        match widget {
            #[cfg(feature = "widgets-choice")]
            NativeWidget::Checkbox(value) => {
                // Silent like Mock/Win32 - only user toggles report.
                self.without_echo(|| value.set_active(_checked));
                Ok(())
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::RadioButton(value) => {
                // The suppressed window also covers the group sibling GTK
                // deactivates as part of the same write.
                self.without_echo(|| value.set_active(_checked));
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_checked")),
        }
    }

    fn set_value(&mut self, widget_id: WidgetId, _value: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Value)?;

        match widget {
            #[cfg(feature = "widgets-range")]
            NativeWidget::Slider(slider) => {
                self.without_echo(|| slider.set_value(_value as f64));
                Ok(())
            }
            #[cfg(feature = "widgets-range")]
            NativeWidget::SpinBox(spin) => {
                self.without_echo(|| spin.set_value(_value as f64));
                Ok(())
            }
            #[cfg(feature = "widgets-range")]
            NativeWidget::ProgressBar(progress) => {
                let fraction = (_value as f64 / 100.0).clamp(0.0, 1.0);
                progress.set_fraction(fraction);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_value")),
        }
    }

    fn set_range(&mut self, widget_id: WidgetId, _min: i32, _max: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Range)?;

        match widget {
            #[cfg(feature = "widgets-range")]
            NativeWidget::Slider(slider) => {
                self.without_echo(|| slider.set_range(_min as f64, _max as f64));
                Ok(())
            }
            #[cfg(feature = "widgets-range")]
            NativeWidget::SpinBox(spin) => {
                self.without_echo(|| spin.set_range(_min as f64, _max as f64));
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_range")),
        }
    }

    fn set_step(&mut self, widget_id: WidgetId, _step: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::Step)?;

        match widget {
            #[cfg(feature = "widgets-range")]
            NativeWidget::Slider(slider) => {
                self.without_echo(|| slider.set_increments(_step as f64, _step as f64));
                Ok(())
            }
            #[cfg(feature = "widgets-range")]
            NativeWidget::SpinBox(spin) => {
                self.without_echo(|| spin.set_increments(_step as f64, _step as f64));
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
        let _ = index;

        match widget {
            #[cfg(feature = "widgets-containers")]
            NativeWidget::Tabs(notebook) => {
                self.without_echo(|| notebook.set_current_page(Some(index as u32)));
                Ok(())
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::ComboBox(combo_box) => {
                // The drop-down bridge reports user picks; the
                // backend's own write stays silent like Mock/Win32.
                self.without_echo(|| combo_box.set_selected(index as u32));
                Ok(())
            }
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataList(data_list) => {
                self.without_echo(|| {
                    if let Some(row) = data_list.list.row_at_index(index as i32) {
                        data_list.list.select_row(Some(&row));
                    }
                });
                Ok(())
            }
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(NativeDataList { list, .. })
            | NativeWidget::TreeView(NativeDataList { list, .. }) => {
                self.without_echo(|| {
                    if let Some(row) = list.row_at_index(index as i32) {
                        list.select_row(Some(&row));
                    }
                });
                Ok(())
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::MultiSelect(list) => {
                self.without_echo(|| {
                    if let Some(row) = list.row_at_index(index as i32) {
                        list.select_row(Some(&row));
                    }
                });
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

        #[cfg(feature = "widgets-containers")]
        {
            let NativeWidget::Tabs(notebook) = widget else {
                return Err(GuiError::UnsupportedWidget("set_tab_items"));
            };
            let notebook = notebook.clone();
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
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = (widget, items);
            Err(GuiError::UnsupportedWidget("set_tab_items"))
        }
    }

    #[cfg(any(feature = "widgets-data", feature = "widgets-choice"))]
    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::SelectedIndices)?;

        match widget {
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataList(data_list) => {
                let list = &data_list.list;
                self.without_echo(|| {
                    if !indices.is_empty() {
                        list.set_selection_mode(gtk::SelectionMode::Multiple);
                    }
                    list.unselect_all();
                    for index in indices {
                        if let Some(row) = list.row_at_index(*index as i32) {
                            list.select_row(Some(&row));
                        }
                    }
                });
                Ok(())
            }
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(NativeDataList { list, .. })
            | NativeWidget::TreeView(NativeDataList { list, .. }) => {
                self.without_echo(|| {
                    if !indices.is_empty() {
                        list.set_selection_mode(gtk::SelectionMode::Multiple);
                    }
                    list.unselect_all();
                    for index in indices {
                        if let Some(row) = list.row_at_index(*index as i32) {
                            list.select_row(Some(&row));
                        }
                    }
                });
                Ok(())
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::MultiSelect(list) => {
                self.without_echo(|| {
                    if !indices.is_empty() {
                        list.set_selection_mode(gtk::SelectionMode::Multiple);
                    }
                    list.unselect_all();
                    for index in indices {
                        if let Some(row) = list.row_at_index(*index as i32) {
                            row.set_focusable(false);
                            list.select_row(Some(&row));
                        }
                    }
                });
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("set_selected_indices")),
        }
    }

    #[cfg(not(any(feature = "widgets-data", feature = "widgets-choice")))]
    fn set_selected_indices(&mut self, widget_id: WidgetId, _indices: &[usize]) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_selected_indices")
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::RowDrag)?;

        let Some(list) = widget.list_box().cloned() else {
            return Err(GuiError::UnsupportedWidget("set_row_drag"));
        };

        // Re-enabling replaces the previous controllers instead of stacking
        // a second drag source / drop target on the list.
        if let Some(previous) = self.row_drag_sources.remove(&widget_id) {
            list.remove_controller(&previous);
        }
        if let Some(previous) = self.row_list_drop_targets.remove(&widget_id) {
            list.remove_controller(&previous);
        }

        if source {
            let events = Rc::clone(&self.events);
            let drag_source = gtk::DragSource::new();
            drag_source.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);
            drag_source.connect_prepare(move |source, _x, y| {
                // `GtkListBox` selects on button release, which a drag
                // cancels, so pressing an unselected row and dragging would
                // find no selection. Drag the row under the pointer, selecting
                // it first (a user selection: it reports `SelectionChanged`).
                if let Some(list) = source
                    .widget()
                    .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
                {
                    if let Some(row) = list.row_at_y(y as i32) {
                        if !row.is_selected() {
                            list.select_row(Some(&row));
                        }
                    }
                }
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
        }

        if target {
            self.row_drop_targets.insert(widget_id);
            // Row contents carry their own drop targets (exact row index);
            // this list-level target catches drops on the empty area below
            // the last row and on an empty list, appending at the end.
            let drop_events = Rc::clone(&self.events);
            let drop_target =
                gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::COPY);
            drop_target.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);
            drop_target.connect_drop(move |target, value, _x, y| {
                let Ok(text) = value.get::<String>() else {
                    return false;
                };
                let Some(source_indices) = deserialize_row_indices(&text) else {
                    return false;
                };
                let Some(list) = target
                    .widget()
                    .and_then(|widget| widget.downcast::<gtk::ListBox>().ok())
                else {
                    return false;
                };
                let target_index = match list.row_at_y(y as i32) {
                    Some(row) => row.index().max(0) as usize,
                    None => list_row_count(&list),
                };
                drop_events.borrow_mut().push_back(UiEvent::Dropped {
                    widget_id,
                    target_index,
                    source_indices,
                });
                true
            });
            list.add_controller(drop_target.clone());
            self.row_list_drop_targets.insert(widget_id, drop_target);
        } else {
            self.row_drop_targets.remove(&widget_id);
        }

        // Rows built before this call carry the previous drop wiring;
        // re-compose them so row-level targets match the new flag.
        let (columns, groups) = self.list_column_record(widget_id);
        let drop_config = target.then(|| (Rc::clone(&self.events), widget_id));
        let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
        let mode = self
            .theme
            .as_ref()
            .map(|t| t.mode)
            .unwrap_or(ThemeMode::Light);
        let mut row = list.first_child();
        let mut row_idx = 0usize;
        while let Some(child) = row {
            let next = child.next_sibling();
            if let Some(list_row) = child.downcast_ref::<gtk::ListBoxRow>() {
                if let Some(content) = list_row.child() {
                    let cells = row_content_cells(&content);
                    let row_icon = icons.get(row_idx).copied().flatten();
                    let replacement = new_row_content(
                        &cells,
                        &columns,
                        &groups,
                        drop_config.as_ref(),
                        row_icon,
                        mode,
                    );
                    list_row.set_child(Some(&replacement));
                }
                row_idx += 1;
            }
            row = next;
        }
        Ok(())
    }

    fn set_rich_text_images(
        &mut self,
        widget_id: WidgetId,
        images: &[native_gui_core::widgets::RichTextImage],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-text")]
        {
            let view = match widget {
                NativeWidget::RichText(view) => &view.view,
                _ => return Err(GuiError::UnsupportedWidget("set_rich_text_images")),
            };

            let buffer = view.buffer();
            for img in images {
                let total_chars = buffer.char_count() as usize;
                let offset = img.offset.min(total_chars) as i32;
                let mut iter = buffer.iter_at_offset(offset);
                let anchor = buffer.create_child_anchor(&mut iter);
                let picture = gtk::Picture::new();
                let _ = load_image_texture(&picture, &img.source);
                if let Some(max_w) = img.max_width {
                    picture.set_content_fit(gtk::ContentFit::Contain);
                    picture.set_width_request(max_w as i32);
                }
                view.add_child_at_anchor(&picture, &anchor);
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = widget;
            let _ = images;
            Err(GuiError::UnsupportedWidget("set_rich_text_images"))
        }
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        // Remove previous controller if re-registered or disabled
        if let Some(previous) = self.file_drop_targets.remove(&widget_id) {
            widget.widget().remove_controller(&previous);
        }
        if enabled {
            let events = Rc::clone(&self.events);
            let maybe_text_view: Option<gtk::TextView> = match widget {
                #[cfg(feature = "widgets-text")]
                NativeWidget::TextArea(tv) | NativeWidget::RichText(tv) => Some(tv.view.clone()),
                _ => None,
            };
            // Linux desktop file managers (Thunar, Nautilus, Dolphin) drag
            // files as `text/uri-list` which GTK deserializes to `GdkFileList` or `GFile`.
            // Registering only `String` caused GTK to reject drops outright because GTK4
            // provides no built-in `text/uri-list -> gchararray` converter.
            // Also enable both COPY and MOVE actions because file managers default to MOVE
            // or advertise COPY | MOVE.
            let drop_target = gtk::DropTarget::new(
                gtk::gdk::FileList::static_type(),
                gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE,
            );
            drop_target.set_types(&[
                gtk::gdk::FileList::static_type(),
                gtk::gio::File::static_type(),
                gtk::glib::Type::STRING,
            ]);
            drop_target.connect_drop(move |_target, value, _x, _y| {
                if let Ok(file_list) = value.get::<gtk::gdk::FileList>() {
                    let paths: Vec<String> = file_list
                        .files()
                        .into_iter()
                        .filter_map(|file| {
                            file.path()
                                .map(|p| p.to_string_lossy().into_owned())
                                .or_else(|| drop_paths::file_drop_path(&file.uri()))
                        })
                        .collect();
                    if !paths.is_empty() {
                        events
                            .borrow_mut()
                            .push_back(UiEvent::FilesDropped { widget_id, paths });
                        return true;
                    }
                }

                if let Ok(file) = value.get::<gtk::gio::File>() {
                    let path = file
                        .path()
                        .map(|p| p.to_string_lossy().into_owned())
                        .or_else(|| drop_paths::file_drop_path(&file.uri()));
                    if let Some(path) = path {
                        events.borrow_mut().push_back(UiEvent::FilesDropped {
                            widget_id,
                            paths: vec![path],
                        });
                        return true;
                    }
                }

                if let Ok(text) = value.get::<String>() {
                    let offset = if let Some(ref tv) = maybe_text_view {
                        tv.iter_at_position(_x as i32, _y as i32)
                            .map(|(iter, _)| iter.offset() as usize)
                    } else {
                        None
                    };

                    let lines: Vec<&str> = text
                        .lines()
                        .map(|line| line.trim())
                        .filter(|line| !line.is_empty())
                        .collect();

                    let all_urls = !lines.is_empty()
                        && lines.iter().all(|l| {
                            l.starts_with("http://")
                                || l.starts_with("https://")
                                || l.starts_with("ftp://")
                        });

                    if all_urls {
                        events.borrow_mut().push_back(UiEvent::UrlsDropped {
                            widget_id,
                            urls: lines.iter().map(|s| s.to_string()).collect(),
                            offset,
                        });
                        return true;
                    }

                    let all_files = !lines.is_empty()
                        && lines
                            .iter()
                            .all(|l| l.starts_with("file://") || l.starts_with('/'));

                    if all_files {
                        let paths: Vec<String> = lines
                            .iter()
                            .filter_map(|line| drop_paths::file_drop_path(line))
                            .collect();
                        events
                            .borrow_mut()
                            .push_back(UiEvent::FilesDropped { widget_id, paths });
                        return true;
                    }

                    // Otherwise emit plain text dropped
                    if !text.is_empty() {
                        events.borrow_mut().push_back(UiEvent::TextDropped {
                            widget_id,
                            text,
                            offset,
                        });
                        return true;
                    }
                }
                false
            });
            widget.widget().add_controller(drop_target.clone());
            self.file_drop_targets.insert(widget_id, drop_target);
        }
        Ok(())
    }

    fn drag_capabilities(&self) -> DragCapabilities {
        DragCapabilities {
            text: true,
            custom_mime: true,
            drop_feedback: true,
            preview: false,
        }
    }

    fn set_drag_source_options(
        &mut self,
        widget_id: WidgetId,
        options: &DragSourceOptions,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let gtk_widget = widget.widget().clone();

        if let Some((old_source, _)) = self.native_drag_sources.remove(&widget_id) {
            gtk_widget.remove_controller(&old_source);
        }

        if options.kinds.is_empty() {
            return Ok(());
        }

        let drag_source = gtk::DragSource::new();
        drag_source.set_actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE);

        let kinds = options.kinds.clone();
        drag_source.connect_prepare(move |_source, _x, _y| {
            let mut providers: Vec<gtk::gdk::ContentProvider> = Vec::new();
            for kind in &kinds {
                match kind {
                    DragPayloadKind::Text => {
                        providers.push(gtk::gdk::ContentProvider::for_bytes(
                            "text/plain",
                            &gtk::glib::Bytes::from(b""),
                        ));
                    }
                    DragPayloadKind::Custom { mime } => {
                        providers.push(gtk::gdk::ContentProvider::for_bytes(
                            mime,
                            &gtk::glib::Bytes::from(b""),
                        ));
                    }
                }
            }
            if providers.is_empty() {
                None
            } else if providers.len() == 1 {
                Some(providers.remove(0))
            } else {
                Some(gtk::gdk::ContentProvider::new_union(&providers))
            }
        });

        let events = Rc::clone(&self.events);
        let active_session = Rc::clone(&self.active_drag_session);
        let active_source = Rc::clone(&self.active_drag_source);
        let next_id = Rc::clone(&self.next_drag_session_id);
        let source_kinds = options.kinds.clone();

        drag_source.connect_drag_begin(move |_source, _drag| {
            let id = next_id.get().saturating_add(1);
            next_id.set(id);
            let session = DragSessionId(id);
            *active_session.borrow_mut() = Some(session);
            *active_source.borrow_mut() = Some(widget_id);
            events.borrow_mut().push_back(UiEvent::DragSessionStarted {
                widget_id,
                session,
                kinds: source_kinds.clone(),
            });
        });

        let events_cancel = Rc::clone(&self.events);
        let active_session_cancel = Rc::clone(&self.active_drag_session);
        let active_source_cancel = Rc::clone(&self.active_drag_source);
        drag_source.connect_drag_cancel(move |_source, _drag, reason| {
            *active_source_cancel.borrow_mut() = None;
            if let Some(session) = active_session_cancel.borrow_mut().take() {
                let cancel_reason = match reason {
                    gtk::gdk::DragCancelReason::UserCancelled => DropCancelReason::Escape,
                    _ => DropCancelReason::BackendFailed,
                };
                events_cancel
                    .borrow_mut()
                    .push_back(UiEvent::DragCancelled {
                        session,
                        reason: cancel_reason,
                    });
            }
            true
        });

        let events_end = Rc::clone(&self.events);
        let active_session_end = Rc::clone(&self.active_drag_session);
        let active_source_end = Rc::clone(&self.active_drag_source);
        drag_source.connect_drag_end(move |_source, _drag, _delete_data| {
            *active_source_end.borrow_mut() = None;
            if let Some(session) = active_session_end.borrow_mut().take() {
                events_end.borrow_mut().push_back(UiEvent::DragCancelled {
                    session,
                    reason: DropCancelReason::BackendFailed,
                });
            }
        });

        gtk_widget.add_controller(drag_source.clone());
        self.native_drag_sources
            .insert(widget_id, (drag_source, options.clone()));
        Ok(())
    }

    fn set_drag_target_options(
        &mut self,
        widget_id: WidgetId,
        options: &DragTargetOptions,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let gtk_widget = widget.widget().clone();

        if let Some((old_target, _)) = self.native_drop_targets.remove(&widget_id) {
            gtk_widget.remove_controller(&old_target);
        }

        if options.kinds.is_empty() {
            return Ok(());
        }

        let action = match options.effect {
            DropEffect::Copy => gtk::gdk::DragAction::COPY,
            DropEffect::Move => gtk::gdk::DragAction::MOVE,
            DropEffect::Link => gtk::gdk::DragAction::LINK,
            DropEffect::None => gtk::gdk::DragAction::empty(),
        };

        let drop_target = gtk::DropTarget::new(gtk::glib::Type::STRING, action);
        drop_target.set_types(&[gtk::glib::Type::STRING, gtk::glib::Bytes::static_type()]);

        let events = Rc::clone(&self.events);
        let active_session = Rc::clone(&self.active_drag_session);
        let next_id = Rc::clone(&self.next_drag_session_id);
        let target_kinds = options.kinds.clone();
        let target_effect = options.effect;

        let events_enter = Rc::clone(&events);
        let active_session_enter = Rc::clone(&active_session);
        let next_id_enter = Rc::clone(&next_id);
        let kinds_enter = target_kinds.clone();

        drop_target.connect_enter(move |target, x, y| {
            let session = match *active_session_enter.borrow() {
                Some(s) => s,
                None => {
                    let id = next_id_enter.get().saturating_add(1);
                    next_id_enter.set(id);
                    let s = DragSessionId(id);
                    *active_session_enter.borrow_mut() = Some(s);
                    s
                }
            };

            let offered_mimes: Vec<String> = target
                .current_drop()
                .map(|d| {
                    d.formats()
                        .mime_types()
                        .into_iter()
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default();

            let compatible_offered: Vec<String> = kinds_enter
                .iter()
                .map(|k| k.mime_type().to_string())
                .filter(|m| offered_mimes.is_empty() || offered_mimes.iter().any(|om| om == m))
                .collect();

            if compatible_offered.is_empty() && !offered_mimes.is_empty() {
                return gtk::gdk::DragAction::empty();
            }

            events_enter.borrow_mut().push_back(UiEvent::DragEntered {
                target: widget_id,
                session,
                position: (x as i32, y as i32),
                offered: compatible_offered,
            });

            action
        });

        let events_motion = Rc::clone(&events);
        let active_session_motion = Rc::clone(&active_session);
        drop_target.connect_motion(move |_target, x, y| {
            if let Some(session) = *active_session_motion.borrow() {
                events_motion.borrow_mut().push_back(UiEvent::DragMoved {
                    target: widget_id,
                    session,
                    position: (x as i32, y as i32),
                });
            }
            action
        });

        let events_leave = Rc::clone(&events);
        let active_session_leave = Rc::clone(&active_session);
        drop_target.connect_leave(move |_target| {
            if let Some(session) = *active_session_leave.borrow() {
                events_leave.borrow_mut().push_back(UiEvent::DragExited {
                    target: widget_id,
                    session,
                });
            }
        });

        let events_drop = Rc::clone(&events);
        let active_session_drop = Rc::clone(&active_session);
        let target_kinds_drop = target_kinds.clone();
        drop_target.connect_drop(move |_target, value, x, y| {
            let session = active_session_drop
                .borrow_mut()
                .take()
                .unwrap_or(DragSessionId(1));

            let payload = if let Ok(text) = value.get::<String>() {
                DragPayload::Text { text }
            } else if let Ok(bytes) = value.get::<gtk::glib::Bytes>() {
                let mime = target_kinds_drop
                    .iter()
                    .find_map(|k| match k {
                        DragPayloadKind::Custom { mime } => Some(mime.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "application/octet-stream".to_string());
                DragPayload::Custom {
                    mime,
                    bytes: bytes.to_vec(),
                }
            } else {
                DragPayload::Text {
                    text: String::new(),
                }
            };

            events_drop.borrow_mut().push_back(UiEvent::DragDropped {
                target: widget_id,
                session,
                position: (x as i32, y as i32),
                payload,
                effect: target_effect,
            });
            true
        });

        gtk_widget.add_controller(drop_target.clone());
        self.native_drop_targets
            .insert(widget_id, (drop_target, options.clone()));
        Ok(())
    }

    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        let widget = self.widgets.get(&widget_id)?;
        // Notebook/toolbar decorations are measured, and so are the fixed-height
        // leaf controls, which otherwise seed layout with zero height so auto
        // rows collapse and their flow boxes keep GTK's default expansion.
        // Scrolling composites and containers stay unmeasured (`None`).
        #[cfg(feature = "widgets-range")]
        let is_range = matches!(
            widget,
            NativeWidget::ProgressBar(_) | NativeWidget::Slider(_) | NativeWidget::SpinBox(_)
        );
        #[cfg(not(feature = "widgets-range"))]
        let is_range = false;

        #[cfg(feature = "widgets-choice")]
        let is_choice = matches!(
            widget,
            NativeWidget::Checkbox(_)
                | NativeWidget::RadioButton(_)
                | NativeWidget::ComboBox(_)
                | NativeWidget::MultiSelect(_)
        );
        #[cfg(not(feature = "widgets-choice"))]
        let is_choice = false;

        #[cfg(feature = "widgets-containers")]
        let is_container = matches!(
            widget,
            NativeWidget::Tabs(_) | NativeWidget::AlertDialog(_) | NativeWidget::Separator(_)
        );
        #[cfg(not(feature = "widgets-containers"))]
        let is_container = false;

        let is_picker = {
            #[cfg(feature = "widgets-pickers")]
            {
                matches!(
                    widget,
                    NativeWidget::FileChooserDialog(_)
                        | NativeWidget::ColorDialog(_)
                        | NativeWidget::FontDialog(_)
                        | NativeWidget::DatePicker(_)
                )
            }
            #[cfg(not(feature = "widgets-pickers"))]
            {
                false
            }
        };

        let is_text = {
            #[cfg(feature = "widgets-text")]
            {
                matches!(
                    widget,
                    NativeWidget::LinkLabel(_) | NativeWidget::TextInput(_)
                )
            }
            #[cfg(not(feature = "widgets-text"))]
            {
                false
            }
        };

        if !is_range
            && !is_choice
            && !is_container
            && !is_picker
            && !is_text
            && !matches!(
                widget,
                NativeWidget::Toolbar(_) | NativeWidget::Label(_) | NativeWidget::Button(_)
            )
        {
            return None;
        }
        let native = widget.widget();
        let (_, width, _, _) = native.measure(gtk::Orientation::Horizontal, -1);
        let (_, height, _, _) = native.measure(gtk::Orientation::Vertical, width);
        Some((width, height))
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        self.enable_data_list_scrolling(widget_id)?;
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Window(value) = widget {
            value.set_default_size(width, height);
            self.explicit_sizes.insert(widget_id, (width, height));
            return Ok(());
        }
        self.explicit_sizes.insert(widget_id, (width, height));

        // An explicitly sized container must not propagate its
        // natural size, and must not expand, so fixed-size panes stay rigid
        // instead of absorbing spare pixels. Manual containers default to true
        // so they wrap their content and expand to absorb available layout space.
        if let Some(container) = widget.as_container() {
            container.scroller.set_propagate_natural_width(false);
            container.scroller.set_propagate_natural_height(false);
            container.scroller.set_hexpand(false);
            container.scroller.set_vexpand(false);
        }

        // On an image the explicit size is the floor; keep the picture
        // shrinkable so a loaded texture's natural size cannot override the
        // request (the no-collapse protection is the request itself).
        #[cfg(feature = "widgets-media")]
        if let NativeWidget::Image(picture) = widget {
            picture.set_can_shrink(true);
        }
        // Preserve the caller-selected mode while keeping an explicit width
        // from propagating the label's natural text width to its parent.
        self.sync_bounded_label_ellipsize(widget_id, true)?;
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if let NativeWidget::Button(button) = widget {
            if let Some(parent) = button.parent() {
                if let Ok(box_parent) = parent.downcast::<gtk::Box>() {
                    if box_orientation(&box_parent) == gtk::Orientation::Vertical {
                        // In a vertical container / form, buttons keep their natural
                        // width on the cross axis instead of stretching across the full container width.
                        button.set_size_request(-1, height);
                        self.refresh_fixed_parent_extent(widget_id);
                        return Ok(());
                    }
                }
            }
        }
        widget.widget().set_size_request(width, height);
        self.refresh_fixed_parent_extent(widget_id);
        Ok(())
    }

    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        // Apply the floor to the scroller, not an unwrapped list whose
        // height request would later squash rows into the viewport.
        self.enable_data_list_scrolling(widget_id)?;
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if width <= 0 && height <= 0 {
            self.min_sizes.remove(&widget_id);
            widget.widget().set_size_request(-1, -1);
            #[cfg(feature = "widgets-text")]
            if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
                area.scroller.set_min_content_height(-1);
                area.scroller.set_min_content_width(-1);
            }
        } else {
            self.min_sizes
                .insert(widget_id, (width.max(0), height.max(0)));
            let req_w = if width <= 0 { -1 } else { width };
            let req_h = if height <= 0 { -1 } else { height };
            #[cfg(feature = "widgets-text")]
            if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
                // A hard height request on the scroller (Pretty JSON's 220 px
                // min) plus padding can overflow a fixed window and clip the
                // last line with no scrollbar. Keep the min as a
                // content hint and let set_layout_size / vexpand assign the
                // allocation so the scroller can shrink and scroll.
                area.scroller.set_min_content_width(req_w);
                area.scroller.set_min_content_height(req_h);
                area.scroller.set_size_request(req_w, -1);
                area.scroller.set_propagate_natural_height(false);
                #[cfg(feature = "widgets-containers")]
                honor_paned_child_minimum(widget.widget());
                return Ok(());
            }
            widget.widget().set_size_request(req_w, req_h);
            #[cfg(feature = "widgets-containers")]
            honor_paned_child_minimum(widget.widget());
        }
        Ok(())
    }

    fn set_layout_size(
        &mut self,
        widget_id: WidgetId,
        mut width: i32,
        mut height: i32,
        expand_width: bool,
        expand_height: bool,
    ) -> GuiResult<()> {
        self.enable_data_list_scrolling(widget_id)?;
        if let Some(&(min_w, min_h)) = self.min_sizes.get(&widget_id) {
            if min_w > 0 {
                width = width.max(min_w);
            }
            if min_h > 0 {
                height = height.max(min_h);
            }
        }
        self.layout_sizes.insert(widget_id, (width, height));
        // Keep unwrapped labels in non-horizontally-scrolling containers
        // (and fixed layers) from widening the parent container past the window.
        self.sync_bounded_label_ellipsize(widget_id, false)?;
        // A flow child the shared layout pinned into the fixed layer
        // keeps the computed rect verbatim - a `GtkFixed` parent never
        // stretches a child, so leaving the size to a `vexpand` flag (or to
        // the widget's natural size) would render it 0 px wide and thousands
        // of pixels tall for a wrapping `TextView`.
        if self.layout_placed.contains(&widget_id) {
            let Some(widget) = self.widgets.get(&widget_id) else {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            };
            apply_layout_request(widget.widget(), width, height);
            self.refresh_fixed_parent_extent(widget_id);
            return Ok(());
        }
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // The shared layout sizes a wrapping container's cross axis
        // as a single line, so a wrapping row keeps GTK's height-for-width
        // measure instead of the computed height; the width stays pinned.
        let wraps = widget
            .as_container()
            .is_some_and(|container| wrap_layout_of(&container.content).is_some())
            || matches!(
                widget,
                NativeWidget::Toolbar(toolbar)
                    if toolbar.orientation == ToolbarOrientation::Horizontal
                        && wrap_layout_of(&toolbar.root).is_some()
            );
        if let Some(container) = widget.as_container() {
            container.scroller.set_propagate_natural_width(false);
            container.scroller.set_propagate_natural_height(wraps);
            // Never propagates child minima even when natural-size propagation
            // is off. External bounds the computed viewport without showing bars.
            let h_policy = container.scroller.hscrollbar_policy();
            let v_policy = container.scroller.vscrollbar_policy();
            container.scroller.set_policy(
                if h_policy == gtk::PolicyType::Never {
                    gtk::PolicyType::External
                } else {
                    h_policy
                },
                if v_policy == gtk::PolicyType::Never && !wraps {
                    gtk::PolicyType::External
                } else {
                    v_policy
                },
            );
        }
        #[cfg(feature = "widgets-media")]
        if let NativeWidget::Image(picture) = widget {
            picture.set_can_shrink(true);
        }

        let native = widget.widget();
        let in_vertical_box = matches!(widget, NativeWidget::Button(_))
            && native
                .parent()
                .and_then(|p| p.downcast::<gtk::Box>().ok())
                .is_some_and(|b| box_orientation(&b) == gtk::Orientation::Vertical);
        let width_request = if in_vertical_box && !expand_width {
            -1
        } else if expand_width {
            match native.width_request() {
                request if request > width && width > 0 => width,
                request => request,
            }
        } else {
            width
        };
        let parent_scrolls_v = parent_scrolls_vertically(native);
        let explicit = self.explicit_sizes.get(&widget_id).copied();
        let is_multi_select = {
            #[cfg(feature = "widgets-choice")]
            {
                matches!(widget, NativeWidget::MultiSelect(_))
            }
            #[cfg(not(feature = "widgets-choice"))]
            {
                false
            }
        };
        let height_request = if wraps {
            -1
        } else if parent_scrolls_v || is_multi_select {
            // Keep an explicit or natural height so a scrolling parent can
            // scroll, and a multi-select list can show every option (Zig
            // was clipped when the computed height covered only five rows).
            let floor = explicit.map(|(_, h)| h).filter(|&h| h > 0).unwrap_or(0);
            let for_width = if width_request > 0 { width_request } else { -1 };
            let natural = native.measure(gtk::Orientation::Vertical, for_width).1;
            height.max(floor).max(natural).max(0)
        } else if expand_height {
            native.height_request()
        } else {
            height
        };
        native.set_size_request(width_request, height_request);
        // A non-scrolling container bounds its viewport with the `External`
        // policy, which ignores the content's minimum. Native controls never
        // shrink below their theme minimum (Adwaita buttons, dropdowns and
        // file-chooser buttons need about 34 px), so a row the shared layout
        // sized shorter than that would cut their bottom edges off. Once the
        // pass has sized every child, the viewport is raised to what its
        // content needs.
        if let Some(container) = widget
            .as_container()
            .filter(|_| !wraps && height_request > 0)
        {
            queue_content_floor(&container.scroller, width_request, height_request);
        }
        let fit_button = matches!(widget, NativeWidget::Button(_)) && width > 0 && !in_vertical_box;
        let native = native.clone();
        if fit_button {
            let minimum = native.measure(gtk::Orientation::Horizontal, -1).0;
            self.fit_button_padding(widget_id, minimum > width)?;
        }
        self.refresh_fixed_parent_extent(widget_id);
        native.set_hexpand(expand_width);
        native.set_vexpand(expand_height);
        native.set_halign(if expand_width {
            gtk::Align::Fill
        } else {
            gtk::Align::Start
        });
        native.set_valign(if expand_height {
            gtk::Align::Fill
        } else {
            gtk::Align::Start
        });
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
        // Horizontal strips use WrapLayout; swap back to GtkBoxLayout when
        // the tool strip goes vertical so GtkBox::orientation stays valid.
        toolbar.orientation = orientation;
        apply_toolbar_box_layout(&toolbar.root, orientation);
        let mut child = toolbar.root.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if let Some(separator) = widget.downcast_ref::<gtk::Separator>() {
                separator.set_orientation(gtk_toolbar_separator(orientation));
            }
        }
        Ok(())
    }

    #[cfg(any(feature = "widgets-data", feature = "widgets-choice"))]
    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DataListItems)?;

        let drop_config = self
            .row_drop_targets
            .contains(&widget_id)
            .then(|| (Rc::clone(&self.events), widget_id));

        let list = match widget {
            #[cfg(feature = "widgets-data")]
            NativeWidget::DataList(data_list) => &data_list.list,
            #[cfg(feature = "widgets-data")]
            NativeWidget::ListView(data_list) => &data_list.list,
            #[cfg(feature = "widgets-choice")]
            NativeWidget::MultiSelect(list) => list,
            _ => return Err(GuiError::UnsupportedWidget("set_data_list_items")),
        };
        // Splice against what the rows currently render
        // (cell-wise) so a keyed apply reuses row widgets instead
        // of rebuilding and keeps the native selection and scroll metrics.
        let (columns, groups) = self.list_column_record(widget_id);
        let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
        let mode = self
            .theme
            .as_ref()
            .map(|t| t.mode)
            .unwrap_or(ThemeMode::Light);
        let previous = row_contents(list);
        let rows: Vec<Vec<String>> = items.iter().map(|text| vec![text.clone()]).collect();
        splice_list_rows(
            list,
            &previous,
            &rows,
            &RowLayout {
                columns: &columns,
                groups: &groups,
                drop: drop_config.as_ref(),
                icons: &icons,
                mode,
            },
        );
        if !columns.is_empty() {
            update_list_headers(list, &columns, &groups);
        }
        self.data_list_items.insert(widget_id, items.to_vec());
        Ok(())
    }

    #[cfg(not(any(feature = "widgets-data", feature = "widgets-choice")))]
    fn set_data_list_items(&mut self, widget_id: WidgetId, _items: &[String]) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_list_items")
    }

    #[cfg(feature = "widgets-data")]
    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ListViewColumns)?;

        let NativeWidget::ListView(NativeDataList { list, .. }) = widget else {
            return Err(GuiError::UnsupportedWidget("set_list_columns"));
        };
        let list = list.clone();
        let drop_config = self
            .row_drop_targets
            .contains(&widget_id)
            .then(|| (Rc::clone(&self.events), widget_id));

        if columns.is_empty() {
            // Empty columns return the widget to the shipped single-column
            // row contract.
            self.list_columns.remove(&widget_id);
        } else {
            let groups = columns
                .iter()
                .map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal))
                .collect();
            self.list_columns.insert(
                widget_id,
                NativeListColumns {
                    columns: columns.to_vec(),
                    groups,
                },
            );
        }
        let (column_model, groups) = self.list_column_record(widget_id);
        install_list_header_func(&list, column_model.clone(), groups.clone());

        // Re-compose every row under the new column layout, keeping the
        // cell texts each row already renders.
        let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
        let mode = self
            .theme
            .as_ref()
            .map(|t| t.mode)
            .unwrap_or(ThemeMode::Light);
        let mut row = list.first_child();
        let mut row_idx = 0usize;
        while let Some(child) = row {
            let next = child.next_sibling();
            if let Some(list_row) = child.downcast_ref::<gtk::ListBoxRow>() {
                if let Some(content) = list_row.child() {
                    let cells = row_content_cells(&content);
                    let row_icon = icons.get(row_idx).copied().flatten();
                    let replacement = new_row_content(
                        &cells,
                        &column_model,
                        &groups,
                        drop_config.as_ref(),
                        row_icon,
                        mode,
                    );
                    list_row.set_child(Some(&replacement));
                }
                row_idx += 1;
            }
            row = next;
        }
        update_list_headers(&list, &column_model, &groups);
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_list_columns(&mut self, widget_id: WidgetId, _columns: &[ColumnSpec]) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_list_columns")
    }

    #[cfg(feature = "widgets-data")]
    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ListViewRows)?;

        let NativeWidget::ListView(NativeDataList { list, .. }) = widget else {
            return Err(GuiError::UnsupportedWidget("set_list_rows"));
        };
        let drop_config = self
            .row_drop_targets
            .contains(&widget_id)
            .then(|| (Rc::clone(&self.events), widget_id));
        let (column_model, groups) = self.list_column_record(widget_id);

        let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
        let mode = self
            .theme
            .as_ref()
            .map(|t| t.mode)
            .unwrap_or(ThemeMode::Light);
        let previous = row_contents(list);
        splice_list_rows(
            list,
            &previous,
            rows,
            &RowLayout {
                columns: &column_model,
                groups: &groups,
                drop: drop_config.as_ref(),
                icons: &icons,
                mode,
            },
        );
        if !column_model.is_empty() {
            update_list_headers(list, &column_model, &groups);
        }
        self.list_view_rows.insert(widget_id, rows.to_vec());
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_list_rows(&mut self, widget_id: WidgetId, _rows: &[Vec<String>]) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_list_rows")
    }

    #[cfg(feature = "widgets-data")]
    fn set_row_icons(&mut self, widget_id: WidgetId, icons: &[Option<IconRole>]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::RowIcons)?;
        let list = match widget {
            NativeWidget::DataList(data_list) | NativeWidget::ListView(data_list) => {
                data_list.list.clone()
            }
            _ => return Err(GuiError::UnsupportedWidget("set_row_icons")),
        };
        self.row_icons.insert(widget_id, icons.to_vec());
        let drop_config = self
            .row_drop_targets
            .contains(&widget_id)
            .then(|| (Rc::clone(&self.events), widget_id));
        let (column_model, groups) = self.list_column_record(widget_id);
        let mode = self
            .theme
            .as_ref()
            .map(|t| t.mode)
            .unwrap_or(ThemeMode::Light);
        let rows = row_contents(&list);
        let selected_idx = list.selected_row().map(|r| r.index());
        splice_list_rows(
            &list,
            &rows,
            &rows,
            &RowLayout {
                columns: &column_model,
                groups: &groups,
                drop: drop_config.as_ref(),
                icons,
                mode,
            },
        );
        if !column_model.is_empty() {
            update_list_headers(&list, &column_model, &groups);
        }
        if let Some(idx) = selected_idx.filter(|idx| *idx >= 0) {
            self.without_echo(|| {
                if let Some(row) = list.row_at_index(idx) {
                    list.select_row(Some(&row));
                }
            });
        }
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_row_icons(&mut self, widget_id: WidgetId, _icons: &[Option<IconRole>]) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_row_icons")
    }

    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ClearSelection)?;

        if let Some(list) = widget.list_box() {
            list.unselect_all();
            Ok(())
        } else {
            #[cfg(feature = "widgets-data")]
            if let NativeWidget::DataGrid(grid) = widget {
                grid.selection.borrow_mut().clear();
                grid.selection_gesture
                    .borrow_mut()
                    .reset(&grid.selection.borrow());
                grid.area.queue_draw();
                return Ok(());
            }
            Err(GuiError::UnsupportedWidget("clear_selection"))
        }
    }

    fn visible_anchor_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let Some(list) = widget.list_box() {
            Ok(list_visible_anchor(list))
        } else {
            #[cfg(feature = "widgets-data")]
            if let NativeWidget::DataGrid(grid) = widget {
                return Ok(grid_visible_anchor(grid));
            }
            Ok(None)
        }
    }

    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let Some(list) = widget.list_box() {
            scroll_list_to_row(list, index);
            Ok(())
        } else {
            #[cfg(feature = "widgets-data")]
            if let NativeWidget::DataGrid(grid) = widget {
                scroll_grid_to_row(grid, index);
                return Ok(());
            }
            Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned()))
        }
    }

    fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let visible = if let Some(list) = widget.list_box() {
            list_rows_end_visible(list)
        } else {
            #[cfg(feature = "widgets-data")]
            if let NativeWidget::DataGrid(grid) = widget {
                grid_rows_end_visible(grid)
            } else {
                return Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned()));
            }
            #[cfg(not(feature = "widgets-data"))]
            return Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned()));
        };
        visible.ok_or_else(|| GuiError::UnsupportedCapability("scroll_anchor".to_owned()))
    }

    #[cfg(feature = "widgets-data")]
    fn apply_row_delta(
        &mut self,
        widget_id: WidgetId,
        ops: &[native_gui_core::widgets::RowOp],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::DataGrid(_) => {
                widget.ensure_property(WidgetProperty::DataGridRows)?;
            }
            NativeWidget::DataList(_) => {
                widget.ensure_property(WidgetProperty::DataListItems)?;
            }
            NativeWidget::ListView(_) => {
                if self.list_columns.contains_key(&widget_id) {
                    widget.ensure_property(WidgetProperty::ListViewRows)?;
                } else {
                    widget.ensure_property(WidgetProperty::DataListItems)?;
                }
            }
            _ => return Err(GuiError::UnsupportedWidget("apply_row_delta")),
        }

        match widget {
            NativeWidget::DataGrid(grid) => {
                let mut rows = self
                    .data_grid_rows
                    .get(&widget_id)
                    .map(|arc| (**arc).clone())
                    .unwrap_or_else(|| {
                        if let Some(model) = grid.model.borrow().as_ref() {
                            let r_count = model.row_count();
                            let c_count = model.col_count();
                            let mut m_rows = Vec::with_capacity(r_count);
                            for r in 0..r_count {
                                let mut row = Vec::with_capacity(c_count);
                                for c in 0..c_count {
                                    row.push(model.value_at(r, c));
                                }
                                m_rows.push(row);
                            }
                            m_rows
                        } else {
                            Vec::new()
                        }
                    });

                native_gui_core::widgets::apply_row_ops_to_cells(&mut rows, ops);

                let row_count = rows.len();
                let col_count = rows.first().map(Vec::len).unwrap_or(0);
                grid.area.set_content_width(data_grid_content_extent(
                    col_count,
                    GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH,
                ));
                grid.area
                    .set_content_height(data_grid_content_extent(row_count, 24));
                *grid.model.borrow_mut() =
                    Some(Box::new(native_gui_core::widgets::SimpleDataGridModel {
                        rows: rows.clone(),
                    }));
                grid.area.queue_draw();
                self.data_grid_rows
                    .insert(widget_id, std::sync::Arc::new(rows));
                Ok(())
            }
            NativeWidget::DataList(data_list) => {
                let list = data_list.list.clone();
                let (columns, groups) = self.list_column_record(widget_id);
                let drop_config = self
                    .row_drop_targets
                    .contains(&widget_id)
                    .then(|| (Rc::clone(&self.events), widget_id));

                let items = self.data_list_items.entry(widget_id).or_insert_with(|| {
                    row_contents(&list)
                        .into_iter()
                        .map(|c| c.into_iter().next().unwrap_or_default())
                        .collect()
                });
                native_gui_core::widgets::apply_row_ops_to_items(items, ops);

                let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
                let mode = self
                    .theme
                    .as_ref()
                    .map(|t| t.mode)
                    .unwrap_or(ThemeMode::Light);
                self.echo_suppression.set(self.echo_suppression.get() + 1);
                apply_row_ops_to_list_box(
                    &list,
                    ops,
                    &columns,
                    &groups,
                    drop_config.as_ref(),
                    &icons,
                    mode,
                );
                self.echo_suppression.set(self.echo_suppression.get() - 1);
                Ok(())
            }
            NativeWidget::ListView(data_list) => {
                let list = data_list.list.clone();
                let (columns, groups) = self.list_column_record(widget_id);
                let drop_config = self
                    .row_drop_targets
                    .contains(&widget_id)
                    .then(|| (Rc::clone(&self.events), widget_id));

                if !columns.is_empty() {
                    let rows = self
                        .list_view_rows
                        .entry(widget_id)
                        .or_insert_with(|| row_contents(&list));
                    native_gui_core::widgets::apply_row_ops_to_cells(rows, ops);
                } else {
                    let items = self.data_list_items.entry(widget_id).or_insert_with(|| {
                        row_contents(&list)
                            .into_iter()
                            .map(|c| c.into_iter().next().unwrap_or_default())
                            .collect()
                    });
                    native_gui_core::widgets::apply_row_ops_to_items(items, ops);
                }

                let icons = self.row_icons.get(&widget_id).cloned().unwrap_or_default();
                let mode = self
                    .theme
                    .as_ref()
                    .map(|t| t.mode)
                    .unwrap_or(ThemeMode::Light);
                self.echo_suppression.set(self.echo_suppression.get() + 1);
                apply_row_ops_to_list_box(
                    &list,
                    ops,
                    &columns,
                    &groups,
                    drop_config.as_ref(),
                    &icons,
                    mode,
                );
                self.echo_suppression.set(self.echo_suppression.get() - 1);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("apply_row_delta")),
        }
    }

    #[cfg(not(feature = "widgets-data"))]
    fn apply_row_delta(
        &mut self,
        widget_id: WidgetId,
        _ops: &[native_gui_core::widgets::RowOp],
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "apply_row_delta")
    }

    #[cfg(feature = "widgets-data")]
    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: std::sync::Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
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
        grid.area.set_content_width(data_grid_content_extent(
            col_count,
            GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH,
        ));
        grid.area
            .set_content_height(data_grid_content_extent(row_count, 24));
        *grid.model.borrow_mut() = Some(Box::new(native_gui_core::widgets::SimpleDataGridModel {
            rows: rows.as_ref().clone(),
        }));
        grid.area.queue_draw();
        self.data_grid_rows
            .insert(widget_id, std::sync::Arc::clone(&rows));
        Ok(())
    }

    #[cfg(feature = "widgets-data")]
    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn native_gui_core::widgets::DataGridModel>,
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
        grid.area.set_content_width(data_grid_content_extent(
            cols,
            GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH,
        ));
        grid.area
            .set_content_height(data_grid_content_extent(rows, 24));

        *grid.model.borrow_mut() = Some(model);
        grid.area.queue_draw();

        Ok(())
    }

    #[cfg(feature = "widgets-data")]
    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        _row: usize,
        _height: i32,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        // The GTK grid cannot apply per-cell metrics
        // yet; refuse with a typed error instead of the former silent no-op
        // (no example calls these setters on this lane).
        Err(GuiError::UnsupportedCapability(
            "data_grid_metrics".to_owned(),
        ))
    }

    #[cfg(feature = "widgets-data")]
    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::DataGridColWidth)?;
        let NativeWidget::DataGrid(grid) = widget else {
            return Err(GuiError::UnsupportedWidget("set_data_grid_col_width"));
        };
        if width > 0 {
            grid.col_widths.borrow_mut().insert(col, width);
        } else {
            grid.col_widths.borrow_mut().remove(&col);
        }
        let cols = grid
            .model
            .borrow()
            .as_ref()
            .map(|model| model.col_count())
            .unwrap_or(col.saturating_add(1));
        grid.area
            .set_content_width(data_grid_content_width_for(cols, &grid.col_widths.borrow()));
        grid.area.queue_draw();
        Ok(())
    }

    #[cfg(feature = "widgets-data")]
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

    #[cfg(feature = "widgets-data")]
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
        grid.selection_gesture
            .borrow_mut()
            .reset(&grid.selection.borrow());
        grid.area.queue_draw();

        Ok(())
    }

    #[cfg(feature = "widgets-data")]
    fn set_tree_items(
        &mut self,
        widget_id: WidgetId,
        items: &[native_gui_core::TreeItem],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::TreeItems)?;

        if let NativeWidget::TreeView(NativeDataList { list, .. }) = widget {
            let rows: Vec<String> = items.iter().flat_map(|item| item.indented_rows()).collect();
            let drop_config = self
                .row_drop_targets
                .contains(&widget_id)
                .then(|| (Rc::clone(&self.events), widget_id));
            set_data_list_widget_items(list, &rows, &[], ThemeMode::Light, drop_config);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_tree_items"))
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        _rows: std::sync::Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_grid_rows")
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        _model: Box<dyn native_gui_core::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_grid_model")
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        _row: usize,
        _height: i32,
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_grid_row_height")
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        _col: usize,
        _width: i32,
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_grid_col_width")
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        _rows: usize,
        _cols: usize,
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_grid_frozen_panes")
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_data_grid_selection")
    }

    #[cfg(not(feature = "widgets-data"))]
    fn set_tree_items(
        &mut self,
        widget_id: WidgetId,
        _items: &[native_gui_core::TreeItem],
    ) -> GuiResult<()> {
        self.unsupported_widget_for(widget_id, "set_tree_items")
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let child_native = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .widget()
            .clone();
        self.widget_positions.insert(widget_id, (x, y));
        if let Some(parent) = child_native.parent() {
            if let Some(fixed) = parent.downcast_ref::<gtk::Fixed>() {
                fixed.move_(&child_native, x as f64, y as f64);
                self.refresh_fixed_content_extent(fixed);
                return Ok(());
            }
            if let Some(content) = parent.downcast_ref::<gtk::Box>() {
                if let Some(positioned_layer) = self.positioned_layer_for_content(content) {
                    content.remove(&child_native);
                    sync_overlay_content_targeting(content);
                    child_native.set_margin_start(0);
                    child_native.set_margin_top(0);
                    positioned_layer.put(&child_native, x as f64, y as f64);
                    self.refresh_fixed_content_extent(&positioned_layer);
                } else if let Some(window_id) = self
                    .window_hosts
                    .iter()
                    .find_map(|(id, host)| (host == content).then_some(*id))
                {
                    let fixed = &self.window_content_layers[&window_id];
                    content.remove(&child_native);
                    if fixed.parent().is_none() {
                        content.append(fixed);
                    }
                    child_native.set_margin_start(0);
                    child_native.set_margin_top(0);
                    fixed.put(&child_native, x as f64, y as f64);
                    self.refresh_fixed_content_extent(fixed);
                }
                return Ok(());
            }
        }

        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        apply_widget_position(widget, x, y);
        Ok(())
    }

    fn set_layout_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if self.widget_positions.contains_key(&widget_id) {
            return Ok(());
        }
        let child_native = widget.widget().clone();
        if let Some(parent) = child_native.parent() {
            if let Ok(fixed) = parent.clone().downcast::<gtk::Fixed>() {
                fixed.move_(&child_native, x as f64, y as f64);
                self.refresh_fixed_content_extent(&fixed);
                return Ok(());
            }
            // A container that pins app-positioned children in its
            // fixed layer still has to place its *flow* children at the
            // shared layout's computed position. Left in the flow overlay
            // box, a stretched flow child (a `TextArea` panel with
            // `flex_grow`) filled the whole overlay, painted its background
            // over the positioned layer and swallowed every pointer pick
            // meant for the controls underneath - `gui_keyboard` rendered
            // only the top 57 px and could not be typed into. Only
            // containers that already have a positioned layer are promoted;
            // a pure flow container keeps its native box layout.
            if let Ok(content) = parent.downcast::<gtk::Box>() {
                if let Some(positioned_layer) = self.enabled_positioned_layer_for_content(&content)
                {
                    content.remove(&child_native);
                    sync_overlay_content_targeting(&content);
                    child_native.set_margin_start(0);
                    child_native.set_margin_top(0);
                    positioned_layer.put(&child_native, x as f64, y as f64);
                    self.layout_placed.insert(widget_id);
                    // A `GtkFixed` parent does not stretch a child, so the
                    // computed rect has to become the child's request; the
                    // box's expand flags would leave a wrapping `TextView`
                    // at its 0 x N natural size.
                    if let Some(&(width, height)) = self.layout_sizes.get(&widget_id) {
                        apply_layout_request(&child_native, width, height);
                    }
                    self.refresh_fixed_content_extent(&positioned_layer);
                }
            }
        }
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        apply_widget_background_color(widget, widget_id, color, &mut self.bg_providers)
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
            Some(provider) => provider.load_from_string(&css),
            None => {
                let provider = gtk::CssProvider::new();
                provider.load_from_string(&css);
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
                self.theme_provider = Some(provider);
            }
        }
        #[cfg(feature = "widgets-data")]
        for (id, widget) in &self.widgets {
            if let NativeWidget::DataGrid(grid) = widget {
                let px = self.data_grid_font_overrides.get(id).copied().unwrap_or_else(|| {
                    f64::from(theme.typography.body_size) * 96.0 / 72.0
                });
                grid.font_size_px.set(px.max(1.0));
                grid.area.queue_draw();
            }
        }
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        if matches!(theme_override, ThemeOverride::Padding(_)) {
            return Err(GuiError::UnsupportedCapability(
                "theme override padding".to_owned(),
            ));
        }

        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let role = theme_override_role(theme_override);
        let class = theme_override_class(widget_id, theme_override);
        let css = theme_override_css(&class, theme_override);

        #[cfg(feature = "widgets-data")]
        if let NativeWidget::DataGrid(grid) = widget {
            if let ThemeOverride::FontSize(size) = theme_override {
                if size.is_finite() && size > 0.0 {
                    let px = f64::from(size) * 96.0 / 72.0;
                    self.data_grid_font_overrides.insert(widget_id, px);
                    grid.font_size_px.set(px);
                    grid.area.queue_draw();
                }
            }
        }
        let _ = theme_override;
        if let Some(provider) = self.theme_override_providers.get(&(widget_id, role)) {
            provider.load_from_string(&css);
            widget.widget().add_css_class(&class);
            #[cfg(feature = "widgets-text")]
            if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
                area.view.add_css_class(&class);
            }
            return Ok(());
        }

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::Backend(
                "No default GTK display available".to_owned(),
            ));
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        widget.widget().add_css_class(&class);
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
            area.view.add_css_class(&class);
        }
        self.theme_override_providers
            .insert((widget_id, role), provider);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        // Unregister all active theme override providers from GdkDisplay
        // and drop them instead of leaving them installed for the process lifetime.
        if let Some(display) = gtk::gdk::Display::default() {
            for role in ["bg", "fg", "pad", "font"] {
                if let Some(provider) = self.theme_override_providers.remove(&(widget_id, role)) {
                    gtk::style_context_remove_provider_for_display(&display, &provider);
                }
            }
        } else {
            for role in ["bg", "fg", "pad", "font"] {
                self.theme_override_providers.remove(&(widget_id, role));
            }
        }

        for role in ["bg", "fg", "pad", "font"] {
            let class_name = format!("native-gui-ov-{role}-{}", widget_id.0);
            widget.widget().remove_css_class(&class_name);
            #[cfg(feature = "widgets-text")]
            if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
                area.view.remove_css_class(&class_name);
            }
        }
        #[cfg(feature = "widgets-data")]
        if let NativeWidget::DataGrid(grid) = widget {
            self.data_grid_font_overrides.remove(&widget_id);
            let px = self.theme.as_ref().map_or(13.0, |theme| {
                f64::from(theme.typography.body_size) * 96.0 / 72.0
            });
            grid.font_size_px.set(px.max(1.0));
            grid.area.queue_draw();
        }
        Ok(())
    }

    fn theme_capabilities(&self) -> ThemeCapabilities {
        ThemeCapabilities::all()
    }

    fn system_theme_mode(&self) -> Option<ThemeMode> {
        theme_mode_from_settings(&gtk::Settings::default()?)
    }

    fn system_high_contrast(&self) -> bool {
        gtk::Settings::default()
            .map(|s| is_high_contrast_from_settings(&s))
            .unwrap_or(false)
    }

    fn art_capabilities(&self) -> ArtCapabilities {
        // The icon theme serves both requested sizes; its recoloring follows
        // the GTK theme, not the application's `ThemeMode`.
        ArtCapabilities::native(true, false)
    }

    fn display_capabilities(&self) -> native_gui_core::DisplayCapabilities {
        native_gui_core::DisplayCapabilities::all()
    }

    fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        GpuSurfaceCapabilities {
            vulkan_surface: true,
            metal_surface: false,
            directx_surface: false,
            raw_window_handle: false,
            diagnostic_placeholder: false,
            headless_emulation: false,
        }
    }

    fn displays(&self) -> GuiResult<Vec<native_gui_core::DisplayInfo>> {
        use gtk::gio::prelude::ListModelExt;

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        };
        let monitors = display.monitors();
        let mut displays: Vec<native_gui_core::DisplayInfo> = Vec::new();
        for index in 0..monitors.n_items() {
            let Some(monitor) = monitors
                .item(index)
                .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())
            else {
                continue;
            };
            if monitor.is_valid() {
                displays.push(display_info_for_monitor(&monitor, index as usize));
            }
        }
        if displays.is_empty() {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        // GDK has no primary flag; when the layout does not place any monitor
        // over the origin, the first enumerated monitor takes the role so a
        // primary is always reported.
        if !displays.iter().any(|display| display.primary) {
            displays[0].primary = true;
        }
        // Deterministic order, mirroring Win32: primary first, then
        // left-to-right, top-to-bottom.
        displays.sort_by_key(|display| {
            (
                !display.primary,
                display.bounds.x,
                display.bounds.y,
                display.id,
            )
        });
        Ok(displays)
    }

    fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        let Some(display) = gtk::gdk::Display::default() else {
            return Err(native_gui_core::artprov::unsupported_native_icon(
                role,
                size,
                "no default GTK display",
            ));
        };
        let theme = gtk::IconTheme::for_display(&display);
        // Modern themes (Adwaita 46 and later) ship several legacy role
        // names only as `-symbolic` variants, so the exact name is tried
        // first and the symbolic rendition second. Both load through
        // gdk-pixbuf; the SVG loader rasterizes symbolic art at the
        // requested edge.
        let symbolic = format!("{}-symbolic", role.xdg_name());
        let path = gtk_icon_candidates(role, &symbolic, false)
            .into_iter()
            .find_map(|name| theme_icon_path(&theme, name, size.pixels()));
        let Some(path) = path else {
            return Err(native_gui_core::artprov::unsupported_native_icon(
                role,
                size,
                "icon theme has neither the role name nor its symbolic fallback",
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

        #[cfg(feature = "widgets-containers")]
        let is_alert_dialog = matches!(widget, NativeWidget::AlertDialog(_));
        #[cfg(not(feature = "widgets-containers"))]
        let is_alert_dialog = false;

        if !is_alert_dialog {
            return Err(GuiError::UnsupportedWidget("set_alert_level"));
        }

        self.alert_levels.borrow_mut().insert(widget_id, level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ImageSource)?;
        let _ = source;

        #[cfg(feature = "widgets-media")]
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
        let _ = fit;

        #[cfg(feature = "widgets-media")]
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

        #[cfg(feature = "widgets-pickers")]
        {
            if !matches!(widget, NativeWidget::FileChooserDialog(_)) {
                return Err(GuiError::UnsupportedWidget("set_file_chooser_mode"));
            }

            self.file_chooser_modes.borrow_mut().insert(widget_id, mode);
            Ok(())
        }
        #[cfg(not(feature = "widgets-pickers"))]
        {
            let _ = mode;
            Err(GuiError::UnsupportedWidget("set_file_chooser_mode"))
        }
    }

    fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        match self.widgets.get(&widget_id) {
            Some(NativeWidget::Button(_)) => {}
            #[cfg(feature = "widgets-pickers")]
            Some(
                NativeWidget::FileChooserDialog(_)
                | NativeWidget::ColorDialog(_)
                | NativeWidget::FontDialog(_),
            ) => {}
            Some(_) => return Err(GuiError::UnsupportedWidget("set_icon")),
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        }
        match icon {
            Some(role) => {
                self.button_icons.insert(widget_id, role);
            }
            None => {
                self.button_icons.remove(&widget_id);
            }
        }
        self.refresh_button_presentation(widget_id)
    }

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::ColorDialogData)?;
        #[cfg(feature = "widgets-pickers")]
        {
            if !matches!(widget, NativeWidget::ColorDialog(_)) {
                return Err(GuiError::UnsupportedWidget("set_color_dialog_data"));
            }
            self.color_dialog_data
                .borrow_mut()
                .insert(widget_id, data.clone());
            Ok(())
        }
        #[cfg(not(feature = "widgets-pickers"))]
        {
            let _ = data;
            Err(GuiError::UnsupportedWidget("set_color_dialog_data"))
        }
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::FontDialogData)?;
        #[cfg(feature = "widgets-pickers")]
        {
            if !matches!(widget, NativeWidget::FontDialog(_)) {
                return Err(GuiError::UnsupportedWidget("set_font_dialog_data"));
            }
            self.font_dialog_data
                .borrow_mut()
                .insert(widget_id, data.clone());
            Ok(())
        }
        #[cfg(not(feature = "widgets-pickers"))]
        {
            let _ = data;
            Err(GuiError::UnsupportedWidget("set_font_dialog_data"))
        }
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::DateValue)?;

        #[cfg(feature = "widgets-pickers")]
        if let NativeWidget::DatePicker(picker) = widget {
            // Validate like the Win32 lane instead of writing raw
            // text, then move the calendar; the label is set first so the
            // `day-selected` handler treats the move as a programmatic sync
            // and emits nothing.
            let date = parse_iso_date(iso_date)
                .and_then(|(year, month, day)| {
                    gtk::glib::DateTime::new(
                        &gtk::glib::TimeZone::local(),
                        year,
                        month as i32,
                        day as i32,
                        0,
                        0,
                        0.0,
                    )
                    .ok()
                })
                .ok_or_else(|| {
                    GuiError::Backend(format!("invalid ISO date for set_date_value: {iso_date}"))
                })?;
            picker.button.set_label(iso_date);
            self.without_echo(|| picker.calendar.select_day(&date));
            return Ok(());
        }

        let _ = iso_date;
        Err(GuiError::UnsupportedWidget("set_date_value"))
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[native_gui_core::widgets::CalendarDate],
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarDates)?;
        #[cfg(feature = "widgets-pickers")]
        {
            let NativeWidget::Calendar(calendar) = widget else {
                return Err(GuiError::UnsupportedWidget("calendar"));
            };
            let [date] = dates else {
                return Err(GuiError::UnsupportedCapability(
                    "calendar_single_date_selection".to_owned(),
                ));
            };
            let native_date = gtk_datetime_from_calendar_date(*date)?;
            calendar.last_selected_date.set(*date);
            self.without_echo(|| calendar.calendar.select_day(&native_date));
            Ok(())
        }
        #[cfg(not(feature = "widgets-pickers"))]
        {
            let _ = dates;
            Err(GuiError::UnsupportedWidget("calendar"))
        }
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        _min_date: Option<native_gui_core::widgets::CalendarDate>,
        _max_date: Option<native_gui_core::widgets::CalendarDate>,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarBounds)?;
        Err(GuiError::UnsupportedCapability(
            "calendar_bounds".to_owned(),
        ))
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: native_gui_core::widgets::CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarFirstDayOfWeek)?;
        if first_day == native_gui_core::widgets::CalendarFirstDayOfWeek::LocaleDefault {
            Ok(())
        } else {
            Err(GuiError::UnsupportedCapability(
                "calendar_first_day_of_week".to_owned(),
            ))
        }
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: native_gui_core::widgets::CalendarSelectionMode,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        widget.ensure_property(WidgetProperty::CalendarSelectionMode)?;
        if mode == native_gui_core::widgets::CalendarSelectionMode::Single {
            Ok(())
        } else {
            Err(GuiError::UnsupportedCapability(
                "calendar_selection_mode".to_owned(),
            ))
        }
    }

    fn set_link_url(&mut self, widget_id: WidgetId, _url: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::LinkUrl)?;

        #[cfg(feature = "widgets-text")]
        if let NativeWidget::LinkLabel(link) = widget {
            link.set_uri(_url);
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

        if let Some(container) = widget.as_container() {
            match wrap_layout_of(&container.content) {
                Some(wrap) => wrap.set_orientation(gtk_orientation(direction)),
                None => container
                    .content
                    .set_orientation(gtk_orientation(direction)),
            }
            // A direction flip changes which axis is the cross
            // axis, so the child alignment follows the new orientation.
            let content = container.content.clone();
            self.reflow_box_children_cross_alignment(&content);
            return Ok(());
        }
        #[cfg(feature = "widgets-containers")]
        if let NativeWidget::SplitPane(pane) = widget {
            pane.set_orientation(gtk_orientation(direction));
            return Ok(());
        }
        Err(GuiError::UnsupportedWidget("set_container_direction"))
    }

    fn set_container_wrap(&mut self, widget_id: WidgetId, wrap: ContainerWrap) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ContainerWrap)?;

        let Some(container) = widget.as_container() else {
            return Err(GuiError::UnsupportedWidget("set_container_wrap"));
        };
        let content = &container.content;
        let current = wrap_layout_of(content);
        match wrap {
            // GTK boxes never wrap, so a wrapping container swaps its
            // box layout for a flow layout that keeps the direction and gap.
            ContainerWrap::Wrap | ContainerWrap::WrapReverse => {
                let reverse = wrap == ContainerWrap::WrapReverse;
                let (orientation, spacing) = match &current {
                    Some(layout) => (layout.orientation(), layout.spacing()),
                    None => (content.orientation(), content.spacing()),
                };
                content.set_layout_manager(Some(WrapLayout::new(orientation, spacing, reverse)));
                // A height the shared layout already pinned is one line tall;
                // the wrapped lines size the row from here on (see
                // `set_layout_size`).
                let scroller = &container.scroller;
                if scroller.vscrollbar_policy() == gtk::PolicyType::External {
                    scroller.set_policy(scroller.hscrollbar_policy(), gtk::PolicyType::Never);
                }
                scroller.set_propagate_natural_height(true);
                scroller.set_size_request(scroller.width_request(), -1);
            }
            ContainerWrap::NoWrap => {
                if let Some(layout) = current {
                    content.set_layout_manager(Some(gtk::BoxLayout::new(layout.orientation())));
                    content.set_spacing(layout.spacing());
                }
            }
        }
        Ok(())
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

        if let Some(container) = widget.as_container() {
            set_container_scroll_policy(container, vertical, horizontal);
            Ok(())
        } else {
            Err(GuiError::UnsupportedWidget("set_container_scroll"))
        }
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.ensure_property(WidgetProperty::ContainerGap)?;

        if let Some(container) = widget.as_container() {
            // GTK boxes space their children with a single `spacing`
            // value; the uniform gap maps onto it directly.
            match wrap_layout_of(&container.content) {
                Some(wrap) => wrap.set_spacing(gap),
                None => container.content.set_spacing(gap.max(0)),
            }
            Ok(())
        } else {
            Err(GuiError::UnsupportedWidget("set_container_gap"))
        }
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        let target = {
            let Some(widget) = self.widgets.get(&widget_id) else {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            };

            widget.ensure_property(WidgetProperty::ContainerPadding)?;

            if let Some(container) = widget.as_container() {
                container.content.clone()
            } else {
                return Err(GuiError::UnsupportedWidget("set_container_padding"));
            }
        };

        apply_widget_padding(
            target.upcast_ref(),
            widget_id,
            padding.max(0),
            &mut self.padding_providers,
        )
    }

    fn apply_flow_padding(&mut self, widget_id: WidgetId, padding: [i32; 4]) -> GuiResult<()> {
        let content = match self.widgets.get(&widget_id) {
            Some(w) => match w.as_container() {
                Some(container) => container.content.clone(),
                None => return Err(GuiError::UnsupportedWidget("apply_flow_padding")),
            },
            None => return Err(GuiError::WidgetNotFound(widget_id.0)),
        };
        let class = format!("native-gui-flow-pad-{}", widget_id.0);
        let [top, right, bottom, left] = padding.map(|side| side.max(0));
        let css = format!(".{class} {{ padding: {top}px {right}px {bottom}px {left}px; }}");

        // Reload existing provider in place to prevent accumulating CSS
        // providers on GdkDisplay when flow padding is updated repeatedly.
        if let Some(provider) = self.flow_padding_providers.get(&widget_id) {
            provider.load_from_string(&css);
            content.add_css_class(&class);
            return Ok(());
        }

        let Some(display) = gtk::gdk::Display::default() else {
            return Err(GuiError::Backend(
                "No default GTK display available".to_owned(),
            ));
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        content.add_css_class(&class);
        self.flow_padding_providers.insert(widget_id, provider);
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        #[cfg(feature = "widgets-canvas")]
        {
            let NativeWidget::VulkanCanvas(canvas) = widget else {
                return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
            };

            // The fallback cube is painted by the area's cairo draw func,
            // so every repaint replays it (parity with the Win32 GDI path) and
            // examples without a Vulkan renderer keep running. If the example
            // already fetched the Vulkan host handle, the mapped X11 child
            // window would cover the drawing area, so hide it while the software
            // fallback owns the canvas.
            canvas.demo_cube.set(true);
            if let Some(child) = *canvas.x11_child.borrow() {
                // SAFETY: child is a handle pair the X11 path validated before storing it (live GDK-owned X11 Display*, non-zero child window from XCreateSimpleWindow); XUnmapWindow only unmaps that window and XFlush drains that connection.
                unsafe {
                    XUnmapWindow(child.display as *mut c_void, child.window as c_ulong);
                    XFlush(child.display as *mut c_void);
                }
            }
            if let Some(sub) = *canvas.wayland_subsurface.borrow() {
                hide_wayland_subsurface(sub);
            }
            canvas.area.queue_draw();
            Ok(())
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget;
            Err(GuiError::UnsupportedWidget("draw_demo_cube"))
        }
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(not(feature = "widgets-canvas"))]
        let _ = widget;

        #[cfg(feature = "widgets-canvas")]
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

                // SAFETY: wayland_surface is a WaylandSurface GObject derived from the live GTK surface, so gdk_wayland_surface_get_wl_surface returns that surface's wl_surface pointer; the pointer is null-checked below before any handle is published.
                let wl_surface = unsafe {
                    gdk4_wayland::ffi::gdk_wayland_surface_get_wl_surface(
                        wayland_surface.to_glib_none().0,
                    )
                };
                // SAFETY: wayland_display is a WaylandDisplay GObject downcast from that live surface's display, so gdk_wayland_display_get_wl_display returns that display's wl_display pointer; the pointer is null-checked below before any handle is published.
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

                if let Some(existing) = canvas.wayland_subsurface.borrow_mut().as_mut() {
                    move_wayland_subsurface(&canvas.area, &root_window, existing)?;
                    return Ok(VulkanCanvasHandle::Wayland {
                        surface: existing.surface,
                        display: existing.display,
                    });
                }

                let (x, y, _width, _height) = wayland_canvas_geometry(&canvas.area, &root_window)?;
                let child = create_wayland_subsurface(
                    wl_display as *mut c_void,
                    wl_surface as *mut c_void,
                    x,
                    y,
                )?;
                *canvas.wayland_subsurface.borrow_mut() = Some(child);

                return Ok(VulkanCanvasHandle::Wayland {
                    surface: child.surface,
                    display: child.display,
                });
            }

            if let Ok(x11_surface) = surface.clone().downcast::<gdk4_x11::X11Surface>() {
                let x11_display = x11_surface.display();
                let Ok(x11_display) = x11_display.downcast::<gdk4_x11::X11Display>() else {
                    return Err(GuiError::Backend("Failed to access X11 display".to_owned()));
                };

                // SAFETY: x11_display is an X11Display GObject downcast from the live surface's display, so gdk_x11_display_get_xdisplay returns the Xlib Display* GDK holds for it; the pointer is null-checked below and lives as long as GDK.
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
                    // SAFETY: xdisplay is the null-checked live Display* of this X11Display and existing_child.window is the non-zero child window XCreateSimpleWindow created on that same display, so XMapWindow re-maps an existing child and XFlush drains that connection.
                    unsafe {
                        XMapWindow(xdisplay as *mut c_void, existing_child.window as c_ulong);
                        XFlush(xdisplay as *mut c_void);
                    }
                    move_resize_x11_child_window(&canvas.area, &root_window, existing_child)?;
                    return Ok(VulkanCanvasHandle::X11 {
                        window: existing_child.window,
                        display: existing_child.display,
                    });
                }

                let (x, y, width, height) = x11_canvas_geometry(&canvas.area, &root_window)?;

                // SAFETY: xdisplay is the null-checked live Display* of this X11Display and x11_surface.xid() is the XID of the X11 window backing that surface, so XCreateSimpleWindow creates a child of a valid parent; its returned XID is checked for zero below.
                let child_window = unsafe {
                    XCreateSimpleWindow(
                        xdisplay as *mut c_void,
                        x11_surface.xid() as c_ulong,
                        x,
                        y,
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

                // SAFETY: xdisplay is the same null-checked live Display* and child_window is the non-zero XID XCreateSimpleWindow just returned for it, so XMapWindow maps that existing child and XFlush drains that connection.
                unsafe {
                    XMapWindow(xdisplay as *mut c_void, child_window);
                    XFlush(xdisplay as *mut c_void);
                }

                let child = X11ChildWindow {
                    display: xdisplay as usize,
                    window: child_window as u64,
                };
                *canvas.x11_child.borrow_mut() = Some(child);
                move_resize_x11_child_window(&canvas.area, &root_window, child)?;

                return Ok(VulkanCanvasHandle::X11 {
                    window: child.window,
                    display: child.display,
                });
            }

            return Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()));
        }

        Err(GuiError::UnsupportedWidget("get_vulkan_canvas_handle"))
    }

    fn native_canvas_window_handle(
        &self,
        widget_id: WidgetId,
    ) -> GuiResult<native_gui_core::window_handle::NativeWindowHandle> {
        use native_gui_core::window_handle::NativeWindowHandle;
        let handle = self.native_handle(widget_id)?;
        match handle {
            VulkanCanvasHandle::Wayland { surface, display } => {
                Ok(NativeWindowHandle::Wayland { surface, display })
            }
            VulkanCanvasHandle::X11 { window, display } => {
                Ok(NativeWindowHandle::X11 { window, display })
            }
            _ => Err(GuiError::UnsupportedCapability(
                "native_canvas_window_handle".to_owned(),
            )),
        }
    }

    fn widget_client_extent(&self, widget_id: WidgetId) -> Option<(f32, f32, u32, u32)> {
        use gtk::prelude::*;
        let widget = self.widgets.get(&widget_id)?.widget();
        if !widget.is_mapped() {
            return Some((0.0, 0.0, 0, 0));
        }
        let lw = widget.width();
        let lh = widget.height();
        if lw <= 0 || lh <= 0 {
            return Some((0.0, 0.0, 0, 0));
        }
        let scale = i32::from(widget.scale_factor()).max(1) as u32;
        Some((
            lw as f32,
            lh as f32,
            (lw as u32).saturating_mul(scale),
            (lh as u32).saturating_mul(scale),
        ))
    }

    fn set_split_ratio(&mut self, widget_id: WidgetId, ratio: u8) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-containers")]
        {
            use gtk::prelude::*;
            let NativeWidget::SplitPane(paned) = widget else {
                return Err(GuiError::UnsupportedWidget("set_split_ratio"));
            };
            let clamped = i32::from(ratio.min(100));
            if let Some(cell) = self.split_ratios.get(&widget_id) {
                cell.set(clamped);
            }
            let extent = match paned.orientation() {
                gtk::Orientation::Horizontal => paned.width(),
                _ => paned.height(),
            };
            if extent > 0 {
                let start_min = paned
                    .start_child()
                    .map(|child| paned_child_request(paned, &child))
                    .unwrap_or(0);
                let end_min = paned
                    .end_child()
                    .map(|child| paned_child_request(paned, &child))
                    .unwrap_or(0);
                let desired =
                    clamp_split_position(split_position(clamped, extent), extent, start_min, end_min);
                paned.set_position(desired);
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = (widget, ratio);
            Err(GuiError::UnsupportedWidget("set_split_ratio"))
        }
    }

    fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: &CanvasScene) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-canvas")]
        {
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
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget;
            let _ = scene;
            Err(GuiError::UnsupportedWidget("set_canvas_scene"))
        }
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &CanvasSurface,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-canvas")]
        {
            let NativeWidget::Canvas(area) = widget else {
                return Err(GuiError::UnsupportedWidget("set_canvas_surface"));
            };
            // Refuse a surface the X11/cairo raster pipeline
            // cannot take before touching backend state, so a refusal leaves the
            // previously stored surface (if any) in place.
            canvas_surface_raster_geometry(surface)?;
            if let Some(cell) = self.canvas_surfaces.get(&widget_id) {
                *cell.borrow_mut() = Some(surface.clone());
                area.queue_draw();
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget;
            let _ = surface;
            Err(GuiError::UnsupportedWidget("set_canvas_surface"))
        }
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
        // end before the `window_hosts` mutation below.
        enum Attach {
            Window(gtk::ApplicationWindow),
            Container(gtk::Box),
            #[cfg(feature = "widgets-containers")]
            Tabs(gtk::Notebook),
            #[cfg(feature = "widgets-containers")]
            Split(gtk::Paned),
        }
        let attach = match parent_widget {
            NativeWidget::Window(window) => Attach::Window(window.clone()),
            w if w.as_container().is_some() => {
                Attach::Container(w.as_container().unwrap().content.clone())
            }
            #[cfg(feature = "widgets-containers")]
            NativeWidget::Tabs(notebook) => Attach::Tabs(notebook.clone()),
            #[cfg(feature = "widgets-containers")]
            NativeWidget::SplitPane(paned) => Attach::Split(paned.clone()),
            _ => {
                return Err(GuiError::InvalidParentChild {
                    parent: parent.0,
                    child: child.0,
                });
            }
        };
        let child_native = child_widget.widget().clone();
        #[cfg(feature = "widgets-choice")]
        let child_radio = match child_widget {
            NativeWidget::RadioButton(radio) => Some(radio.clone()),
            _ => None,
        };
        #[cfg(not(feature = "widgets-choice"))]
        let child_radio: Option<gtk::CheckButton> = None;
        let flow_root =
            child_widget.as_container().is_some() && !self.widget_positions.contains_key(&child);
        if matches!(&attach, Attach::Window(_)) {
            if let Some(container) = child_widget.as_container() {
                container.scroller.set_propagate_natural_width(false);
                container.scroller.set_propagate_natural_height(false);
                container.scroller.set_hexpand(true);
                container.scroller.set_vexpand(true);
            }
        }

        match attach {
            Attach::Window(window) => {
                // A `GtkWindow` has one `set_child` slot; attach through the
                // per-window host box so every child survives.
                let host = self.ensure_window_host(parent, &window);
                if flow_root {
                    child_native.set_hexpand(true);
                    child_native.set_vexpand(true);
                    host.append(&child_native);
                    return Ok(());
                }
                if let Some(fixed) = self.window_content_layers.get(&parent) {
                    if fixed.parent().is_none() {
                        host.append(fixed);
                    }
                    let (x, y) = self
                        .widget_positions
                        .get(&child)
                        .copied()
                        .unwrap_or((child_native.margin_start(), child_native.margin_top()));
                    child_native.set_margin_start(0);
                    child_native.set_margin_top(0);
                    fixed.put(&child_native, x as f64, y as f64);
                    self.refresh_fixed_content_extent(fixed);
                }
            }
            Attach::Container(content) => {
                if let Some((x, y)) = self.widget_positions.get(&child).copied() {
                    let Some(positioned_layer) = self.positioned_layer_for_content(&content) else {
                        return Err(GuiError::Backend(
                            "container positioning layer was not initialized".to_owned(),
                        ));
                    };
                    child_native.set_margin_start(0);
                    child_native.set_margin_top(0);
                    positioned_layer.put(&child_native, x as f64, y as f64);
                    self.refresh_fixed_content_extent(&positioned_layer);
                } else {
                    // Re-attaching an attached child moves it to the
                    // end, matching the shared model's child order; a plain
                    // `append` of a parented widget is a GTK critical no-op.
                    match child_native.parent() {
                        Some(old) if old == *content.upcast_ref::<gtk::Widget>() => {
                            let last = content.last_child();
                            if last.as_ref() != Some(&child_native) {
                                content.reorder_child_after(&child_native, last.as_ref());
                            }
                        }
                        Some(old) => {
                            if let Ok(old_box) = old.downcast::<gtk::Box>() {
                                old_box.remove(&child_native);
                            }
                            content.append(&child_native);
                        }
                        None => content.append(&child_native),
                    }
                    sync_overlay_content_targeting(&content);
                    // Leaves stop filling the cross axis of
                    // a horizontal box, matching the Win32 layout plan.
                    apply_box_child_cross_alignment(&content, &child_native, child_widget.kind());
                }
            }
            #[cfg(feature = "widgets-containers")]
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
            #[cfg(feature = "widgets-containers")]
            Attach::Split(paned) => {
                if paned.start_child().is_none() {
                    child_native.add_css_class("navigation-sidebar");
                    if let Some(container) = child_widget.as_container() {
                        container.content.add_css_class("navigation-sidebar");
                    }
                    paned.set_start_child(Some(&child_native));
                } else {
                    paned.set_end_child(Some(&child_native));
                }
            }
        }

        // Join the child radio to its parent's group, so GTK renders
        // the radio indicator and keeps the parent's radios mutually
        // exclusive (the Win32 default). `set_group` restyles the leader's
        // indicator too, which is why the leader exists even for one radio.
        if let Some(radio) = child_radio {
            let leader = self.radio_groups.entry(parent).or_default().clone();
            self.without_echo(|| radio.set_group(Some(&leader)));
        }
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Window(window) = widget {
            let window = window.clone();
            window.present();
            // Bridge the surface's scale-factor changes (GDK
            // raises them when the window moves to another-DPI monitor) into
            // `UiEvent::DisplayChanged`. Install once per surface: a re-shown
            // window keeps its bridge, a re-created surface gets a fresh one.
            if let Some(surface) = window.surface() {
                if self.display_bridges.get(&widget_id) != Some(&surface) {
                    install_display_bridge(&self.events, &surface);
                    self.display_bridges.insert(widget_id, surface);
                }
            }
            return Ok(());
        }

        widget.widget().set_visible(true);
        if let Some(scroller) = widget.row_list_scroller() {
            scroller.set_visible(true);
        }
        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        widget.widget().set_visible(false);
        if let Some(scroller) = widget.row_list_scroller() {
            scroller.set_visible(false);
        }
        self.timers.retain(|_, timer| {
            timer.widget_scope != Some((widget_id, TimerStopPolicy::RemoveOrHide))
        });
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        #[cfg(feature = "webview")]
        self.forget_webview(widget_id);
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let child = widget.widget().clone();
        let parent_fixed = child
            .parent()
            .and_then(|parent| parent.downcast::<gtk::Fixed>().ok());
        if let Some(parent) = child.parent() {
            if let Some(parent_box) = parent.downcast_ref::<gtk::Box>() {
                parent_box.remove(&child);
                sync_overlay_content_targeting(parent_box);
            } else if let Some(parent_fixed) = parent.downcast_ref::<gtk::Fixed>() {
                parent_fixed.remove(&child);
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
        self.close_guards.borrow_mut().remove(&widget_id);
        self.widget_positions.remove(&widget_id);
        self.min_sizes.remove(&widget_id);
        if let Some(parent) = parent_fixed {
            self.refresh_fixed_content_extent(&parent);
        }
        self.window_hosts.remove(&widget_id);
        self.window_content_layers.remove(&widget_id);
        // The completion wiring goes with the widget.
        self.completions.remove(&widget_id);
        self.label_wrap_modes.remove(&widget_id);
        // The column record goes with the widget.
        self.list_columns.remove(&widget_id);
        self.data_grid_rows.remove(&widget_id);
        self.data_list_items.remove(&widget_id);
        self.list_view_rows.remove(&widget_id);
        self.row_icons.remove(&widget_id);
        // The button presentation record dies with
        // the widget too.
        self.button_labels.remove(&widget_id);
        self.button_icons.remove(&widget_id);
        self.accessible_names.remove(&widget_id);
        self.file_drop_targets.remove(&widget_id);
        if let Some((controller, _)) = self.native_drag_sources.remove(&widget_id) {
            child.remove_controller(&controller);
        }
        if let Some((controller, _)) = self.native_drop_targets.remove(&widget_id) {
            child.remove_controller(&controller);
        }
        if self.active_drag_source.borrow().as_ref() == Some(&widget_id) {
            *self.active_drag_source.borrow_mut() = None;
            if let Some(session) = self.active_drag_session.borrow_mut().take() {
                self.events.borrow_mut().push_back(UiEvent::DragCancelled {
                    session,
                    reason: DropCancelReason::SourceRemoved,
                });
            }
        }
        // Unregister all display CSS providers for this widget.
        self.remove_widget_css_providers(widget_id);
        // Destroy native child surfaces for Vulkan canvas if allocated.
        #[cfg(feature = "widgets-canvas")]
        if let Some(NativeWidget::VulkanCanvas(canvas)) = self.widgets.get(&widget_id) {
            if let Some(child) = canvas.x11_child.borrow_mut().take() {
                destroy_x11_child_window(child);
            }
            if let Some(sub) = canvas.wayland_subsurface.borrow_mut().take() {
                destroy_wayland_subsurface(sub);
            }
        }
        self.vulkan_reposition_hooks.borrow_mut().remove(&widget_id);
        self.canvas_scenes.remove(&widget_id);
        self.canvas_surfaces.remove(&widget_id);
        self.color_dialog_data.borrow_mut().remove(&widget_id);
        self.font_dialog_data.borrow_mut().remove(&widget_id);
        self.window_options.remove(&widget_id);
        self.transient_parents.remove(&widget_id);
        self.split_ratios.remove(&widget_id);
        self.timers
            .retain(|_, timer| timer.widget_scope.map(|(id, _)| id) != Some(widget_id));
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
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
            let _ = area.view.grab_focus();
        } else if let NativeWidget::TextInput(entry) = widget {
            // `GtkEntry::grab_focus` selects the whole contents; screenshots
            // and caret placement should not leave the text selected.
            let _ = entry.grab_focus_without_selecting();
        } else {
            let _ = widget.widget().grab_focus();
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = widget.widget().grab_focus();
        }
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        use gtk::prelude::*;
        widget.widget().set_can_focus(focusable);
        widget.widget().set_focusable(focusable);
        #[cfg(feature = "widgets-text")]
        if let NativeWidget::TextArea(area) | NativeWidget::RichText(area) = widget {
            area.view.set_can_focus(focusable);
            area.view.set_focusable(focusable);
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::Button(button) => {
                button.emit_clicked();
                Ok(())
            }
            #[cfg(feature = "widgets-pickers")]
            NativeWidget::FileChooserDialog(button)
            | NativeWidget::ColorDialog(button)
            | NativeWidget::FontDialog(button) => {
                button.emit_clicked();
                Ok(())
            }
            #[cfg(feature = "widgets-containers")]
            NativeWidget::AlertDialog(button) => {
                button.emit_clicked();
                Ok(())
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::LinkLabel(link) => {
                link.emit_clicked();
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("activate")),
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_capability(
        &self,
        widget_id: WidgetId,
        operation: native_gui_core::Operation,
    ) -> GuiResult<native_gui_core::Capability> {
        use native_gui_core::{Capability, InputMode, Operation};
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let supported = match operation {
            Operation::Click => matches!(widget, NativeWidget::Button(_)),
            Operation::TypeText => {
                #[cfg(feature = "widgets-text")]
                {
                    matches!(
                        widget,
                        NativeWidget::TextInput(_)
                            | NativeWidget::TextArea(_)
                            | NativeWidget::RichText(_)
                    )
                }
                #[cfg(not(feature = "widgets-text"))]
                {
                    false
                }
            }
            #[cfg(feature = "widgets-choice")]
            Operation::Check | Operation::Checked => matches!(widget, NativeWidget::Checkbox(_)),
            #[cfg(not(feature = "widgets-choice"))]
            Operation::Check | Operation::Checked => false,
            Operation::Text => {
                let is_text = {
                    #[cfg(feature = "widgets-text")]
                    {
                        matches!(
                            widget,
                            NativeWidget::TextInput(_)
                                | NativeWidget::TextArea(_)
                                | NativeWidget::RichText(_)
                        )
                    }
                    #[cfg(not(feature = "widgets-text"))]
                    {
                        false
                    }
                };
                matches!(widget, NativeWidget::Button(_)) || is_text
            }
            _ => false,
        };
        Ok(if supported {
            Capability::Supported {
                mode: InputMode::SemanticNative,
            }
        } else {
            Capability::Unsupported {
                reason: format!(
                    "{} has no demonstrated GTK mapping for {:?}",
                    operation.name(),
                    widget.kind()
                ),
            }
        })
    }

    #[cfg(feature = "e2e")]
    fn e2e_click(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let widget = self.e2e_ready_widget(widget_id)?;
        let NativeWidget::Button(button) = widget else {
            return Err(GuiError::UnsupportedWidget("e2e.click"));
        };
        button.emit_clicked();
        Ok(())
    }

    #[cfg(feature = "e2e")]
    fn e2e_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        if text.contains('\0') {
            return Err(GuiError::Backend(
                "e2e.invalid_argument: GTK text cannot contain NUL".into(),
            ));
        }
        let widget = self.e2e_ready_widget(widget_id)?;
        #[allow(unreachable_patterns)]
        match widget {
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(entry) => {
                if !entry.is_editable() {
                    return Err(GuiError::Backend(
                        "e2e.type_text: entry is not editable".into(),
                    ));
                }
                if !entry.grab_focus_without_selecting() {
                    return Err(GuiError::Backend(
                        "e2e.type_text: entry could not acquire focus".into(),
                    ));
                }
                if let Some((start, end)) = entry.selection_bounds() {
                    entry.delete_text(start, end);
                    entry.set_position(start);
                }
                let mut position = entry.position();
                entry.insert_text(text, &mut position);
                entry.set_position(position);
                Ok(())
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(area) | NativeWidget::RichText(area) => {
                let view = &area.view;
                if !view.is_editable() || !view.grab_focus() {
                    return Err(GuiError::Backend(
                        "e2e.type_text: text view is not editable or could not acquire focus"
                            .into(),
                    ));
                }
                let buffer = view.buffer();
                buffer.delete_selection(true, true);
                buffer.insert_at_cursor(text);
                Ok(())
            }
            _ => Err(GuiError::UnsupportedWidget("e2e.type_text")),
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_check(&mut self, widget_id: WidgetId, _checked: bool) -> GuiResult<()> {
        #[cfg(feature = "widgets-choice")]
        {
            let NativeWidget::Checkbox(check) = self.e2e_ready_widget(widget_id)? else {
                return Err(GuiError::UnsupportedWidget("e2e.check"));
            };
            if check.is_active() != _checked {
                check.set_active(_checked);
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = self.e2e_ready_widget(widget_id)?;
            Err(GuiError::UnsupportedWidget("e2e.check"))
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_text(&self, widget_id: WidgetId) -> GuiResult<String> {
        #[allow(unreachable_patterns)]
        match self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
        {
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(entry) => Ok(entry.text().to_string()),
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(view) | NativeWidget::RichText(view) => {
                let buffer = view.view.buffer();
                Ok(buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), true)
                    .to_string())
            }
            NativeWidget::Button(button) => Ok(button.label().unwrap_or_default().to_string()),
            _ => Err(GuiError::UnsupportedWidget("e2e.text")),
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_checked(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let widget = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(feature = "widgets-choice")]
        match widget {
            NativeWidget::Checkbox(check) => Ok(check.is_active()),
            _ => Err(GuiError::UnsupportedWidget("e2e.checked")),
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = widget;
            Err(GuiError::UnsupportedWidget("e2e.checked"))
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        if self
            .wake_flag
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(Some(UiEvent::TasksPending));
        }
        let context = gtk::glib::MainContext::default();
        let started = std::time::Instant::now();
        for _ in 0..64 {
            context.iteration(false);
            if !context.pending() || started.elapsed() >= std::time::Duration::from_millis(5) {
                break;
            }
        }
        Ok(self.events.borrow_mut().pop_front())
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        // XDG data home, e.g. ~/.local/share — per-user application data.
        Ok(gtk::glib::user_data_dir())
    }

    fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()> {
        self.cached_clipboard_text = Some(text.to_owned());
        // Headless runs have no default display; the Ui-level mirror still
        // carries the text so paste keeps working.
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(text);
        }
        Ok(())
    }

    fn paste_image_from_clipboard(
        &mut self,
    ) -> GuiResult<Option<native_gui_core::widgets::ClipboardImage>> {
        let Some(display) = gtk::gdk::Display::default() else {
            return Ok(None);
        };
        let clipboard = display.clipboard();
        let result = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&result);
        let context = gtk::glib::MainContext::new();
        let cancellable = gtk::gio::Cancellable::new();
        context
            .with_thread_default(|| {
                clipboard.read_texture_async(Some(&cancellable), move |res| {
                    *slot.borrow_mut() = Some(res);
                });
            })
            .map_err(|e| GuiError::Backend(format!("Clipboard context: {e}")))?;
        // Like clipboard_text, use an isolated context rather than reentering
        // arbitrary UI callbacks while the Backend is exclusively borrowed.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while result.borrow().is_none() && std::time::Instant::now() < deadline {
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let Some(Ok(Some(texture))) = result.borrow_mut().take() else {
            cancellable.cancel();
            return Ok(None);
        };
        let (width, height) = (texture.width(), texture.height());
        if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 64 * 1024 * 1024 {
            return Err(GuiError::Backend(
                "Clipboard texture dimensions invalid or too large".to_owned(),
            ));
        }
        let mut rgba = vec![0; width as usize * height as usize * 4];
        texture.download(&mut rgba, width as usize * 4);
        // GDK_MEMORY_DEFAULT is premultiplied BGRA on little-endian hosts,
        // ARGB on big-endian hosts. The public contract is straight RGBA.
        for pixel in rgba.as_chunks_mut::<4>().0 {
            #[cfg(target_endian = "little")]
            pixel.swap(0, 2);
            #[cfg(target_endian = "big")]
            pixel.rotate_left(1);
            let alpha = u32::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
                }
            }
        }
        Ok(Some(native_gui_core::widgets::ClipboardImage::new(
            width as u32,
            height as u32,
            rgba,
        )))
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        let Some(display) = gtk::gdk::Display::default() else {
            return Ok(None);
        };
        let clipboard = display.clipboard();
        if clipboard.is_local() && self.cached_clipboard_text.is_some() {
            return Ok(self.cached_clipboard_text.clone());
        }
        let result: Rc<RefCell<Option<Option<String>>>> = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&result);
        let sub_context = gtk::glib::MainContext::new();
        let _ = sub_context.with_thread_default(|| {
            clipboard.read_text_async(None::<&gtk::gio::Cancellable>, move |res| {
                *slot.borrow_mut() = Some(match res {
                    Ok(Some(text)) => Some(text.to_string()),
                    Ok(None) | Err(_) => None,
                });
            });
        });

        // Drive the isolated sub_context until the async read lands (bounded).
        // Driving an isolated sub_context instead of MainContext::default()
        // ensures no pending UI events, signals, or user callbacks are pumped re-entrantly.
        for _ in 0..50 {
            if result.borrow().is_some() {
                let text = result.borrow_mut().take().flatten();
                self.cached_clipboard_text = text.clone();
                return Ok(text);
            }
            sub_context.iteration(false);
            if result.borrow().is_some() {
                let text = result.borrow_mut().take().flatten();
                self.cached_clipboard_text = text.clone();
                return Ok(text);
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
        self.service_due_timers()?;
        if let Some(event) = self.events.borrow_mut().pop_front() {
            return Ok(Some(event));
        }
        if self
            .wake_flag
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(Some(UiEvent::TasksPending));
        }
        let context = gtk::glib::MainContext::default();
        // Poll the fds once before checking `pending()`: GDK's X source only
        // becomes observable after a poll, so `pending()` alone would starve
        // pointer/keyboard input in apps that drive their own poll loop
        // (found via the canvas evidence lane).
        context.iteration(false);
        while context.pending() {
            context.iteration(false);
        }
        self.service_due_timers()?;
        if self
            .wake_flag
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(Some(UiEvent::TasksPending));
        }
        Ok(self.events.borrow_mut().pop_front())
    }

    fn wake_handle(&self) -> Option<std::sync::Arc<dyn Fn() + Send + Sync>> {
        let wake_flag = std::sync::Arc::clone(&self.wake_flag);
        Some(std::sync::Arc::new(move || {
            wake_flag.store(true, std::sync::atomic::Ordering::SeqCst);
            gtk::glib::MainContext::default().wakeup();
        }))
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        let context = gtk::glib::MainContext::default();
        loop {
            self.service_due_timers()?;
            if self
                .wake_flag
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Ok(UiEvent::TasksPending);
            }
            while context.pending() {
                context.iteration(false);
            }
            self.service_due_timers()?;
            if self
                .wake_flag
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Ok(UiEvent::TasksPending);
            }
            if let Some(event) = self.events.borrow_mut().pop_front() {
                return Ok(event);
            }
            // Block until the next GTK source is ready (no busy wait).
            if !context.iteration(true) {
                // No sources left (e.g. the last window is gone): don't spin.
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }

    fn capture_window_rgba(
        &self,
        widget_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        GtkBackend::capture_window_rgba(self, widget_id, include_decorations)
    }

    fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        GtkBackend::capture_widget_rgba(self, widget_id)
    }

    fn native_read_text(&self, widget_id: WidgetId) -> GuiResult<Option<String>> {
        use gtk::prelude::*;
        let Some(native) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[allow(unreachable_patterns)]
        match native {
            NativeWidget::Button(btn) => Ok(btn.label().map(|s| s.to_string())),
            NativeWidget::Label(lbl) => Ok(Some(lbl.text().to_string())),
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(entry) => Ok(Some(entry.text().to_string())),
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(tv) | NativeWidget::RichText(tv) => {
                let buf = tv.view.buffer();
                Ok(Some(
                    buf.text(&buf.start_iter(), &buf.end_iter(), true)
                        .to_string(),
                ))
            }
            NativeWidget::Window(win) => Ok(win.title().map(|s| s.to_string())),
            _ => Ok(None),
        }
    }

    fn native_read_checked(&self, widget_id: WidgetId) -> GuiResult<Option<bool>> {
        #[cfg(feature = "widgets-choice")]
        {
            use gtk::prelude::*;
            let Some(native) = self.widgets.get(&widget_id) else {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            };
            match native {
                NativeWidget::Checkbox(chk) | NativeWidget::RadioButton(chk) => {
                    Ok(Some(chk.is_active()))
                }
                _ => Ok(None),
            }
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            if !self.widgets.contains_key(&widget_id) {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            }
            Ok(None)
        }
    }

    fn native_click(&self, widget_id: WidgetId) -> GuiResult<bool> {
        use gtk::prelude::*;
        let Some(native) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        match native {
            NativeWidget::Button(btn) => {
                btn.emit_clicked();
                Ok(true)
            }
            #[cfg(feature = "widgets-choice")]
            NativeWidget::Checkbox(chk) | NativeWidget::RadioButton(chk) => {
                chk.set_active(!chk.is_active());
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn native_type_text(&self, widget_id: WidgetId, _text: &str) -> GuiResult<bool> {
        #[allow(unused_imports)]
        use gtk::prelude::*;
        let Some(native) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[allow(unreachable_patterns)]
        match native {
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextInput(entry) => {
                entry.set_text(_text);
                Ok(true)
            }
            #[cfg(feature = "widgets-text")]
            NativeWidget::TextArea(tv) | NativeWidget::RichText(tv) => {
                tv.view.buffer().set_text(_text);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn create_tray_icon(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        self.create_tray_icon_impl(spec)
    }

    fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        self.destroy_tray_icon_impl(id)
    }

    fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        self.set_tray_icon_tooltip_impl(id, tooltip)
    }

    fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        self.set_tray_icon_menu_impl(id, menu)
    }

    fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        self.set_tray_icon_visible_impl(id, visible)
    }

    fn set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()> {
        self.set_tray_icon_icon_impl(id, icon_bytes)
    }

    fn window_capabilities(&self) -> WindowCapabilities {
        self.window_capabilities()
    }

    fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        self.set_window_options(widget_id, options)
    }

    fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.dismiss_popup(widget_id)
    }

    fn timer_capabilities(&self) -> TimerCapabilities {
        self.timer_capabilities()
    }

    fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        self.start_timer(timer, spec)
    }

    fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        self.start_widget_timer(timer, widget_id, spec, stop_policy)
    }

    fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.cancel_timer(timer)
    }
}

/// Captures any GTK widget to RGBA pixels using , ,
/// and  without external import/xwd tools (E2E-005).
fn capture_gtk_widget_rgba(widget: &gtk::Widget) -> GuiResult<(u32, u32, Vec<u8>)> {
    // Flush any pending GTK layout/render iterations so allocations are up to date.
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }

    let width = if widget.width() > 0 {
        widget.width()
    } else {
        let (_, nat_w, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
        nat_w.max(1)
    };
    let height = if widget.height() > 0 {
        widget.height()
    } else {
        let (_, nat_h, _, _) = widget.measure(gtk::Orientation::Vertical, width);
        nat_h.max(1)
    };

    let paintable = gtk::WidgetPaintable::new(Some(widget));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
    let Some(node) = snapshot.to_node() else {
        return Ok((
            width as u32,
            height as u32,
            vec![0u8; (width * height * 4) as usize],
        ));
    };

    let display = widget.display();
    let renderer = gtk::gsk::CairoRenderer::new();
    renderer
        .realize_for_display(&display)
        .map_err(|e| GuiError::Backend(format!("GTK renderer realization failed: {e}")))?;
    let texture = renderer.render_texture(&node, None);
    renderer.unrealize();

    let mut downloader = gtk::gdk::TextureDownloader::new(&texture);
    downloader.set_format(gtk::gdk::MemoryFormat::R8g8b8a8);
    let (bytes, stride) = downloader.download_bytes();

    let w = texture.width().max(1) as usize;
    let h = texture.height().max(1) as usize;
    let raw = bytes.as_ref();
    let mut pixels = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        let start = row * stride;
        let end = start + w * 4;
        if end <= raw.len() {
            pixels.extend_from_slice(&raw[start..end]);
        } else {
            pixels.resize(pixels.len() + w * 4, 0);
        }
    }
    Ok((w as u32, h as u32, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_core::toolbar::ToolSpec;
    use native_gui_core::Backend;
    #[cfg(feature = "widgets-text")]
    use native_gui_core::{TextRun, TextStyle};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_APP_ID: AtomicUsize = AtomicUsize::new(1);

    fn backend() -> GtkBackend {
        gtk::init().expect("GTK test display must be available");
        let id = NEXT_APP_ID.fetch_add(1, Ordering::Relaxed);
        // The counter restarts in every process, so include the process id:
        // parallel test processes (nextest) must never register the same
        // `GApplication` id at the same time - the losing registration fails
        // and creating an `ApplicationWindow` for it crashes inside GTK
        // (reproduced under parallel load; serial runs exit before
        // the next process starts and never collide).
        GtkBackend::new(&format!(
            "dev.native_gui.tests.t{}.n{id}",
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

    /// Extent products are clamped before the `i32` cast; the exact
    /// count at which the unguarded expression wrapped is pinned here.
    #[test]
    fn data_grid_content_extent_clamps_instead_of_wrapping() {
        assert_eq!(data_grid_content_extent(0, 24), 0);
        assert_eq!(data_grid_content_extent(2, 24), 48);
        assert_eq!(
            data_grid_content_extent(3, GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH),
            360
        );
        // The unguarded expression this helper replaced wrapped here:
        // 89_478_486 * 24 = 2_147_483_664 -> `as i32` = -2_147_483_632.
        assert_eq!((89_478_486usize * 24) as i32, -2_147_483_632);
        assert_eq!(data_grid_content_extent(89_478_485, 24), 2_147_483_640);
        assert_eq!(
            data_grid_content_extent(89_478_486, 24),
            GTK_DATA_GRID_MAX_CONTENT_EXTENT
        );
        // Columns wrap at the same kind of boundary: 17_895_697 * 120 fits,
        // 17_895_698 * 120 = 2_147_483_760 -> negative as i32.
        assert_eq!(
            data_grid_content_extent(17_895_697, GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH),
            2_147_483_640
        );
        assert_eq!(
            data_grid_content_extent(17_895_698, GTK_DATA_GRID_FALLBACK_COLUMN_WIDTH),
            GTK_DATA_GRID_MAX_CONTENT_EXTENT
        );
        // A count whose product would overflow the 64-bit multiply clamps too.
        assert_eq!(
            data_grid_content_extent(usize::MAX, 24),
            GTK_DATA_GRID_MAX_CONTENT_EXTENT
        );
    }

    /// A model larger than the `i32` extent range installs and reports
    /// a clamped, non-negative content size instead of a wrapped negative one
    /// (pre-guard, the `usize` multiply panicked in debug builds).
    #[test]
    #[cfg(feature = "widgets-data")]
    fn oversized_data_grid_model_extents_clamp_instead_of_wrapping() {
        struct HugeGridModel;
        impl native_gui_core::widgets::DataGridModel for HugeGridModel {
            fn row_count(&self) -> usize {
                usize::MAX
            }
            fn col_count(&self) -> usize {
                usize::MAX
            }
            fn value_at(&self, _row: usize, _col: usize) -> String {
                String::new()
            }
        }

        let mut backend = backend();
        let id = create(&mut backend, 903, WidgetKind::DataGrid, None);
        backend
            .set_data_grid_model(id, Box::new(HugeGridModel))
            .expect("oversized model installs");
        let Some(NativeWidget::DataGrid(grid)) = backend.widgets.get(&id) else {
            panic!("native data grid should exist");
        };
        assert_eq!(grid.area.content_width(), GTK_DATA_GRID_MAX_CONTENT_EXTENT);
        assert_eq!(grid.area.content_height(), GTK_DATA_GRID_MAX_CONTENT_EXTENT);
    }

    /// The grid draw pass pins its visible band on the model through
    /// the trait object the backend holds and releases it after the last cell
    /// read; reads stay non-blocking while the window has nothing resident.
    #[test]
    #[cfg(feature = "widgets-data")]
    fn data_grid_draw_pass_pins_visible_band_and_stays_non_blocking() {
        use native_gui_core::widgets::{
            DataGridModel, WindowedDataGridConfig, WindowedDataGridModel,
        };
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        /// A windowed model wrapped so the test can observe the band calls a
        /// backend makes through the `dyn DataGridModel` it holds.
        struct SpyModel {
            inner: WindowedDataGridModel,
            pins: Rc<RefCell<Vec<(usize, usize)>>>,
            clears: Rc<Cell<usize>>,
        }
        impl DataGridModel for SpyModel {
            fn row_count(&self) -> usize {
                self.inner.row_count()
            }
            fn col_count(&self) -> usize {
                self.inner.col_count()
            }
            fn value_at(&self, row: usize, col: usize) -> String {
                self.inner.value_at(row, col)
            }
            fn is_row_resident(&self, row: usize) -> bool {
                self.inner.is_row_resident(row)
            }
            fn pin_visible_band(&self, first_row: usize, count: usize) {
                self.pins.borrow_mut().push((first_row, count));
                self.inner.pin_visible_band(first_row, count);
            }
            fn clear_pinned_band(&self) {
                self.clears.set(self.clears.get() + 1);
                self.inner.clear_pinned_band();
            }
        }

        let mut backend = backend();
        let window = create(
            &mut backend,
            904,
            WidgetKind::Window,
            Some("Grid draw band"),
        );
        let grid_id = create(&mut backend, 905, WidgetKind::DataGrid, None);
        backend.add_child(window, grid_id).unwrap();
        backend.set_size(window, 380, 160).unwrap();

        let requested: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));
        let requests_log = Rc::clone(&requested);
        let model = WindowedDataGridModel::new(
            1_000,
            2,
            WindowedDataGridConfig::new(4, 16 * 1024),
            move |row| requests_log.borrow_mut().push(row),
            || {},
        );
        let handle = model.handle();
        let pins: Rc<RefCell<Vec<(usize, usize)>>> = Rc::new(RefCell::new(Vec::new()));
        let clears = Rc::new(Cell::new(0));
        backend
            .set_data_grid_model(
                grid_id,
                Box::new(SpyModel {
                    inner: model,
                    pins: Rc::clone(&pins),
                    clears: Rc::clone(&clears),
                }),
            )
            .expect("windowed model installs");
        backend.show(window).unwrap();
        assert!(pump_until(&mut backend, |backend| {
            let NativeWidget::DataGrid(grid) = &backend.widgets[&grid_id] else {
                return false;
            };
            grid.area.is_mapped() && grid.area.width() > 0
        }));
        let NativeWidget::DataGrid(grid) = &backend.widgets[&grid_id] else {
            panic!("native data grid should exist");
        };
        let width = f64::from(grid.area.width());
        let height = f64::from(grid.area.height());

        // Render the realized grid offscreen: `WidgetPaintable` runs the same
        // snapshot the compositor would run, which invokes the draw func.
        let paintable = gtk::WidgetPaintable::new(Some(&grid.area));
        paintable.snapshot(&gtk::Snapshot::new(), width, height);

        let pins = pins.borrow();
        let (pin_first, pin_count) = pins
            .iter()
            .rev()
            .find(|(_, count)| *count > 0)
            .copied()
            .expect("a drawn pass pins a non-empty band");
        assert_eq!(clears.get(), pins.len(), "pins pair with clears: {pins:?}");
        assert_eq!(handle.pinned_band(), None, "the pass released its pin");
        assert_eq!(pin_first, 0, "an unscrolled draw starts at row 0");

        // The culled read pass touched only the pinned visible band: every
        // requested row lies inside it, and the tail of the 1,000-row model
        // is never read.
        let requested = requested.borrow();
        assert!(!requested.is_empty(), "a non-resident draw requests rows");
        for row in requested.iter() {
            assert!(
                *row >= pin_first && *row < pin_first + pin_count,
                "requested row {row} escapes the pinned band {pin_first}..{}",
                pin_first + pin_count
            );
        }
        assert!(
            handle.fetches_requested() <= pin_count,
            "only rows inside the visible band may be fetched"
        );
        assert_eq!(
            handle.resident_row_count(),
            0,
            "the draw never blocks for or materialises a row"
        );
    }

    #[test]
    fn label_presentation_setters_survive_size_updates() {
        let mut backend = backend();
        let id = create(&mut backend, 901, WidgetKind::Label, Some("word wrapping"));
        backend
            .set_label_wrap(id, LabelWrap::Char)
            .expect("GTK labels support character wrapping");
        backend
            .set_label_alignment(id, LabelAlignment::Right)
            .expect("GTK labels support right alignment");
        backend.set_size(id, 140, 36).expect("label size");

        let Some(NativeWidget::Label(label)) = backend.widgets.get(&id) else {
            panic!("native label should exist");
        };
        assert!(label.wraps());
        assert_eq!(label.wrap_mode(), gtk::pango::WrapMode::Char);
        assert_eq!(label.xalign(), 1.0);
        assert_eq!(label.halign(), gtk::Align::Fill);

        let initial = WidgetSpec::new(WidgetId(902), WidgetKind::Label)
            .with_label_alignment(LabelAlignment::Center)
            .with_label_wrap(LabelWrap::Word);
        backend
            .create_widget(&initial)
            .expect("initial label options");
        backend
            .set_size(initial.id, 120, 30)
            .expect("initial mode survives size");
        let Some(NativeWidget::Label(label)) = backend.widgets.get(&initial.id) else {
            panic!("native label should exist");
        };
        assert!(label.wraps());
        assert_eq!(label.wrap_mode(), gtk::pango::WrapMode::Word);
        assert_eq!(label.xalign(), 0.5);
    }

    #[cfg(any(feature = "widgets-data", feature = "widgets-text"))]
    fn controllers_of<T: IsA<gtk::EventController>>(widget: &impl IsA<gtk::Widget>) -> usize {
        let model = widget.as_ref().observe_controllers();
        (0..model.n_items())
            .filter_map(|index| model.item(index))
            .filter(|item| item.is::<T>())
            .count()
    }

    /// Row drag wiring is idempotent and complete: one drag source and
    /// one list-level drop target per list (catching drops below the last row
    /// and on an empty list), row-level targets on existing rows, and every
    /// controller removed again when drag is disabled.
    #[test]
    #[cfg(feature = "widgets-data")]
    fn row_drag_wiring_replaces_controllers_and_covers_existing_rows() {
        let mut backend = backend();
        let id = create(&mut backend, 1, WidgetKind::DataList, None);
        backend
            .set_data_list_items(id, &["a".to_owned(), "b".to_owned()])
            .expect("seed rows");
        let list = backend.widgets[&id].list_box().cloned().expect("list box");
        let first_row_content = || {
            list.row_at_index(0)
                .and_then(|row| row.child())
                .expect("row content")
        };

        backend.set_row_drag(id, true, true).expect("enable drag");
        backend
            .set_row_drag(id, true, true)
            .expect("re-enable drag");
        assert_eq!(controllers_of::<gtk::DragSource>(&list), 1);
        assert_eq!(controllers_of::<gtk::DropTarget>(&list), 1);
        assert_eq!(
            controllers_of::<gtk::DropTarget>(&first_row_content()),
            1,
            "rows seeded before the flag gain a row drop target"
        );

        backend
            .set_row_drag(id, false, false)
            .expect("disable drag");
        assert_eq!(controllers_of::<gtk::DragSource>(&list), 0);
        assert_eq!(controllers_of::<gtk::DropTarget>(&list), 0);
        assert_eq!(controllers_of::<gtk::DropTarget>(&first_row_content()), 0);
    }

    /// GTK4 native drag session suite verifying capabilities, controller attachment
    /// lifecycle, session events (started -> entered -> moved -> dropped), and cancellation on removal.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn test_gtk_native_drag_sessions_suite() {
        let mut backend = backend();

        // 1. Capability checks
        let capabilities = backend.drag_capabilities();
        assert!(capabilities.text);
        assert!(capabilities.custom_mime);
        assert!(capabilities.drop_feedback);
        assert!(!capabilities.preview);

        // 2. Controller lifecycle checks
        let source_id = create(&mut backend, 1, WidgetKind::Button, Some("Source"));
        let target_id = create(&mut backend, 2, WidgetKind::TextInput, Some("Target"));

        let source_widget = backend.widgets[&source_id].widget().clone();
        let target_widget = backend.widgets[&target_id].widget().clone();

        let source_options = DragSourceOptions {
            kinds: vec![
                DragPayloadKind::Text,
                DragPayloadKind::Custom {
                    mime: "application/x-test-data".to_string(),
                },
            ],
        };
        backend
            .set_drag_source_options(source_id, &source_options)
            .expect("enable source");
        assert_eq!(controllers_of::<gtk::DragSource>(&source_widget), 1);
        assert!(backend.has_native_drag_source(source_id));
        assert_eq!(
            backend
                .native_drag_source_options(source_id)
                .unwrap()
                .kinds
                .len(),
            2
        );

        // Re-enabling with updated options replaces controller cleanly
        let updated_source_options = DragSourceOptions {
            kinds: vec![DragPayloadKind::Text],
        };
        backend
            .set_drag_source_options(source_id, &updated_source_options)
            .expect("update source");
        assert_eq!(controllers_of::<gtk::DragSource>(&source_widget), 1);
        assert_eq!(
            backend
                .native_drag_source_options(source_id)
                .unwrap()
                .kinds
                .len(),
            1
        );

        // Disabling removes controller
        backend
            .set_drag_source_options(source_id, &DragSourceOptions { kinds: vec![] })
            .expect("clear source");
        assert_eq!(controllers_of::<gtk::DragSource>(&source_widget), 0);
        assert!(!backend.has_native_drag_source(source_id));

        // Drop target options lifecycle
        let target_options = DragTargetOptions {
            kinds: vec![DragPayloadKind::Custom {
                mime: "application/x-test-data".to_string(),
            }],
            effect: DropEffect::Move,
        };
        backend
            .set_drag_target_options(target_id, &target_options)
            .expect("enable target");
        assert_eq!(controllers_of::<gtk::DropTarget>(&target_widget), 1);
        assert!(backend.has_native_drop_target(target_id));
        assert_eq!(
            backend
                .native_drop_target_options(target_id)
                .unwrap()
                .effect,
            DropEffect::Move
        );

        backend
            .set_drag_target_options(
                target_id,
                &DragTargetOptions {
                    kinds: vec![],
                    effect: DropEffect::None,
                },
            )
            .expect("clear target");
        assert_eq!(controllers_of::<gtk::DropTarget>(&target_widget), 0);
        assert!(!backend.has_native_drop_target(target_id));

        // 3. Full session event stream
        backend
            .set_drag_source_options(source_id, &source_options)
            .expect("re-enable source");
        backend
            .set_drag_target_options(target_id, &target_options)
            .expect("re-enable target");

        backend.events.borrow_mut().clear();

        let session = backend
            .gtk_start_drag_session(source_id)
            .expect("start session");
        assert_eq!(session, DragSessionId(1));

        let entered = backend
            .gtk_drag_enter(session, target_id, (24, 48))
            .expect("enter");
        assert!(entered);

        let moved = backend.gtk_drag_move(session, target_id, (30, 52));
        assert!(moved);

        let dropped = backend
            .gtk_drag_drop(
                session,
                target_id,
                (32, 54),
                DragPayload::Custom {
                    mime: "application/x-test-data".to_string(),
                    bytes: vec![10, 20, 30],
                },
            )
            .expect("drop");
        assert!(dropped);

        let events: Vec<UiEvent> = backend.events.borrow_mut().drain(..).collect();
        assert_eq!(events.len(), 4);
        assert_eq!(
            events[0],
            UiEvent::DragSessionStarted {
                widget_id: source_id,
                session,
                kinds: source_options.kinds,
            }
        );
        assert_eq!(
            events[1],
            UiEvent::DragEntered {
                target: target_id,
                session,
                position: (24, 48),
                offered: vec!["application/x-test-data".to_string()],
            }
        );
        assert_eq!(
            events[2],
            UiEvent::DragMoved {
                target: target_id,
                session,
                position: (30, 52),
            }
        );
        assert_eq!(
            events[3],
            UiEvent::DragDropped {
                target: target_id,
                session,
                position: (32, 54),
                payload: DragPayload::Custom {
                    mime: "application/x-test-data".to_string(),
                    bytes: vec![10, 20, 30],
                },
                effect: DropEffect::Move,
            }
        );

        // 4. Cancellation on source widget removal
        let session2 = backend
            .gtk_start_drag_session(source_id)
            .expect("start second session");
        assert_eq!(session2, DragSessionId(2));

        backend.remove(source_id).expect("remove source");

        let events: Vec<UiEvent> = backend.events.borrow_mut().drain(..).collect();
        assert_eq!(events.len(), 2);
        assert_eq!(
            events[0],
            UiEvent::DragSessionStarted {
                widget_id: source_id,
                session: session2,
                kinds: vec![
                    DragPayloadKind::Text,
                    DragPayloadKind::Custom {
                        mime: "application/x-test-data".to_string(),
                    },
                ],
            }
        );
        assert_eq!(
            events[1],
            UiEvent::DragCancelled {
                session: session2,
                reason: DropCancelReason::SourceRemoved,
            }
        );
    }

    /// List fills must leave rows transparent so `row:selected`
    /// shows, and the theme paints an explicit selected-row highlight.
    #[test]
    fn list_backgrounds_keep_the_selected_row_highlight_visible() {
        let css = theme_override_css("x", ThemeOverride::Background(Color::rgb(1, 2, 3)));
        assert!(css.contains(".x > *:not(row)"), "{css}");
        let theme = theme_css(&Theme::dark());
        assert!(theme.contains("list > row:selected"), "{theme}");
    }

    /// Selected text in entries and text views keeps a solid accent
    /// fill with light text in both themes, so a selected dark-theme entry
    /// stays readable.
    #[test]
    fn selected_text_uses_solid_accent_with_light_text() {
        for theme in [Theme::dark(), Theme::light()] {
            let css = theme_css(&theme);
            let accent = rgb(theme.colors.accent);
            let rule = css
                .lines()
                .find(|line| line.starts_with("entry > text > selection"))
                .unwrap_or_else(|| panic!("no selection rule in {css}"));
            assert!(rule.contains("textview > text > selection"), "{rule}");
            assert!(
                rule.contains(&format!("background-color: {accent};")),
                "{rule}"
            );
            assert!(rule.contains("color: rgb(255, 255, 255);"), "{rule}");
        }
    }

    /// The flow `content` overlay of a positioning container must not
    /// swallow pointer input meant for the positioned children underneath,
    /// yet stays targetable while it hosts flow children.
    #[test]
    fn positioned_container_children_receive_pointer_picks() {
        let mut backend = backend();
        let window = create(&mut backend, 1, WidgetKind::Window, Some("pick"));
        let root = create(&mut backend, 2, WidgetKind::Container, None);
        let button = create(&mut backend, 3, WidgetKind::Button, Some("Hit me"));
        backend.add_child(window, root).expect("attach root");
        backend.add_child(root, button).expect("attach button");
        backend
            .set_position(button, 40, 60)
            .expect("position button");
        backend.set_size(button, 120, 32).expect("size button");
        let content = match &backend.widgets[&root] {
            NativeWidget::Container(container) => container.content.clone(),
            _ => panic!("root is not a container"),
        };
        assert!(
            !content.can_target(),
            "an empty flow overlay must let clicks through"
        );

        backend.set_size(window, 400, 300).expect("size window");
        backend.show(window).expect("present window");
        let native_window = backend.widgets[&window].widget().clone();
        let native_button = backend.widgets[&button].widget().clone();
        let context = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while native_button.width() == 0 && std::time::Instant::now() < deadline {
            context.iteration(true);
        }
        let center = native_button
            .compute_point(&native_window, &gtk::graphene::Point::new(60.0, 16.0))
            .expect("button is inside the window");
        let picked = native_window
            .pick(
                f64::from(center.x()),
                f64::from(center.y()),
                gtk::PickFlags::DEFAULT,
            )
            .expect("something is under the button center");
        assert!(
            picked == native_button || picked.is_ancestor(&native_button),
            "pick hit {} instead of the positioned button",
            picked.type_().name()
        );

        let flow = create(&mut backend, 4, WidgetKind::Label, Some("flow"));
        backend.add_child(root, flow).expect("attach flow child");
        assert!(content.can_target(), "flow children stay clickable");
        backend.remove(flow).expect("remove flow child");
        assert!(!content.can_target());
    }

    /// A flow child of a positioning container follows the shared
    /// layout's computed rect. Left in the flow overlay it stretched to the
    /// whole container, painted its background over every positioned child
    /// and swallowed their pointer picks (`gui_keyboard` rendered only the
    /// top 57 px of an 800x600 window).
    #[test]
    #[cfg(feature = "widgets-text")]
    fn layout_placed_flow_child_leaves_the_flow_overlay() {
        let mut backend = backend();
        let window = create(&mut backend, 1, WidgetKind::Window, Some("layout pinned"));
        let root = create(&mut backend, 2, WidgetKind::Container, None);
        let header = create(&mut backend, 3, WidgetKind::Label, Some("Header"));
        let panel = create(&mut backend, 4, WidgetKind::TextArea, Some("panel"));
        backend.add_child(window, root).expect("attach root");
        backend.add_child(root, header).expect("attach header");
        backend.add_child(root, panel).expect("attach panel");
        backend
            .set_position(header, 20, 16)
            .expect("position header");
        backend.set_size(header, 200, 20).expect("size header");
        let content = match &backend.widgets[&root] {
            NativeWidget::Container(container) => container.content.clone(),
            _ => panic!("root is not a container"),
        };
        assert!(content.can_target(), "the flow panel starts in the overlay");

        // The shared layout sizes and pins the flow child (computed rect for
        // `gui_keyboard`'s detail panel: 800x144 at y=376).
        backend
            .set_layout_size(panel, 800, 144, true, true)
            .expect("computed size");
        backend
            .set_layout_position(panel, 0, 376)
            .expect("computed position");
        let native = backend.widgets[&panel].widget().clone();
        assert!(
            !content.can_target(),
            "a promoted flow child must leave the flow overlay click-through"
        );
        assert!(
            native
                .parent()
                .is_some_and(|parent| parent.is::<gtk::Fixed>()),
            "the flow child must be pinned in the container's fixed layer"
        );
        assert_eq!(
            (native.width_request(), native.height_request()),
            (800, 144),
            "a fixed parent never stretches, so the computed rect becomes the request"
        );
        let fixed = native
            .parent()
            .and_then(|parent| parent.downcast::<gtk::Fixed>().ok())
            .expect("fixed parent");
        // `child_position` reads the allocation transform, so map the window
        // before asserting the pinned rect.
        backend.set_size(window, 800, 600).expect("size window");
        backend.show(window).expect("present window");
        let context = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while native.width() == 0 && std::time::Instant::now() < deadline {
            context.iteration(true);
        }
        assert_eq!(
            fixed.child_position(&native),
            (0.0, 376.0),
            "the child keeps the computed flow position"
        );
        assert_eq!(
            (native.width(), native.height()),
            (800, 144),
            "the fixed layer allocates the computed rect"
        );

        // An app-positioned sibling with an explicit size is untouched.
        let native_header = backend.widgets[&header].widget().clone();
        assert_eq!(
            backend.widget_positions.get(&header).copied(),
            Some((20, 16))
        );
        assert!(native_header
            .parent()
            .is_some_and(|parent| parent.is::<gtk::Fixed>()));
    }

    /// An explicitly sized label wraps/ellipsizes inside its box like
    /// a Win32 STATIC instead of demanding its full text width, which grew
    /// the window whenever the text did.
    #[test]
    fn sized_label_minimum_width_does_not_follow_long_text() {
        let mut backend = backend();
        let long = "event ".repeat(200);
        let label = create(&mut backend, 1, WidgetKind::Label, Some(&long));
        backend.set_size(label, 120, 20).expect("size label");
        let (minimum, _, _, _) = backend.widgets[&label]
            .widget()
            .measure(gtk::Orientation::Horizontal, -1);
        assert_eq!(minimum, 120);
    }

    /// An unwrapped label that only receives a computed layout size (not an
    /// explicit `set_size`) must still shrink instead of reporting its full
    /// text width, which would widen a bounded container past a fixed window.
    #[test]
    fn layout_sized_label_minimum_width_does_not_follow_long_text() {
        let mut backend = backend();
        let long = "event ".repeat(200);
        let label = create(&mut backend, 1, WidgetKind::Label, Some(&long));
        let (natural_min, _, _, _) = backend.widgets[&label]
            .widget()
            .measure(gtk::Orientation::Horizontal, -1);
        assert!(
            natural_min > 400,
            "precondition: unwrapped text is wider than the layout box, got {natural_min}"
        );
        backend
            .set_layout_size(label, 400, 20, false, false)
            .expect("layout-size label");
        let (minimum, _, _, _) = backend.widgets[&label]
            .widget()
            .measure(gtk::Orientation::Horizontal, -1);
        assert!(
            minimum <= 400,
            "a layout-sized unwrapped label must not demand its natural text width, got {minimum}"
        );
    }

    #[test]
    fn guarded_close_stays_open_until_the_guard_is_removed() {
        let mut backend = backend();
        let id = create(&mut backend, 1, WidgetKind::Window, Some("close guard"));
        let window = match backend.widgets.get(&id).expect("window exists") {
            NativeWidget::Window(window) => window.clone(),
            _ => panic!("created widget is not a window"),
        };
        backend.show(id).expect("present window");
        backend
            .set_close_guard(id, true)
            .expect("guard a window close");

        window.close();
        let close_events = events(&mut backend);
        assert!(
            close_events.contains(&UiEvent::CloseRequested { widget_id: id }),
            "guarded close should be delivered to the app: {close_events:?}"
        );
        assert!(
            !close_events.contains(&UiEvent::WindowClosed { widget_id: id }),
            "guarded close must not be reported as closed: {close_events:?}"
        );
        assert!(
            window.is_visible(),
            "guarded close must keep the window open"
        );

        backend
            .set_close_guard(id, false)
            .expect("remove the close guard");
        window.close();
        assert!(
            events(&mut backend).contains(&UiEvent::WindowClosed { widget_id: id }),
            "an unguarded close follows the native close path"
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

    /// Regression: attaching several widgets straight to a window must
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
        let fixed = host
            .first_child()
            .and_then(|child| child.downcast::<gtk::Fixed>().ok())
            .expect("the window host contains its fixed layout layer");
        let mut hosted = Vec::new();
        let mut child = fixed.first_child();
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

    /// Regression: the GTK fallback cube no longer refuses with a
    /// Backend error - it flags the drawing area so the cairo draw func
    /// paints it on every repaint.
    #[test]
    #[cfg(feature = "widgets-canvas")]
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

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn gtk_scroll_deltas_normalize_vertical_sign() {
        // GTK4 reports negative dy for scroll-up; contract uses positive delta_y for scroll-up.
        assert_eq!(gtk_scroll_deltas(0.0, -1.0), (0.0, 1.0));
        assert_eq!(gtk_scroll_deltas(0.0, 1.0), (0.0, -1.0));
        assert_eq!(gtk_scroll_deltas(2.5, -0.5), (2.5, 0.5));
    }

    /// Runtime Wayland evidence for #97: `VulkanCanvas` allocates a dedicated
    /// `wl_surface` + `wl_subsurface` child rather than returning the root
    /// window's `wl_surface`, repositions on `SplitPane` divider moves and
    /// window resize, hides on tab switch (`unmap`), and tears down cleanly.
    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn wayland_vulkan_canvas_uses_isolated_subsurface() {
        use gtk::prelude::*;

        let mut backend = backend();
        let display = gtk::gdk::Display::default().expect("GTK display");
        if display.downcast_ref::<gdk4_wayland::WaylandDisplay>().is_none() {
            eprintln!("skipping Wayland subsurface test: active GDK backend is not Wayland");
            return;
        }

        let win_id = WidgetId(9700);
        let mut win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
        win_spec.text = Some("Wayland Subsurface #97".to_owned());
        win_spec.size = Some((800, 600));
        backend.create_widget(&win_spec).unwrap();

        let root_box_id = WidgetId(9701);
        let mut root_box_spec = WidgetSpec::new(root_box_id, WidgetKind::Container);
        root_box_spec.parent = Some(win_id);
        root_box_spec.container_direction = Some(ContainerDirection::Vertical);
        backend.create_widget(&root_box_spec).unwrap();

        let tb_id = create_toolbar(
            &mut backend,
            9702,
            vec![ToolbarItem::Tool(
                ToolSpec::new(ToolId(1), "Refresh").with_icon(IconRole::Refresh),
            )],
            ToolbarOrientation::Horizontal,
        );
        backend.add_child(root_box_id, tb_id).unwrap();

        let split_id = WidgetId(9703);
        let mut split_spec = WidgetSpec::new(split_id, WidgetKind::SplitPane);
        split_spec.parent = Some(root_box_id);
        split_spec.container_direction = Some(ContainerDirection::Horizontal);
        backend.create_widget(&split_spec).unwrap();

        let sidebar_id = create(&mut backend, 9704, WidgetKind::Label, Some("Sidebar"));
        let tabs_id = WidgetId(9705);
        let mut tabs_spec = WidgetSpec::new(tabs_id, WidgetKind::Tabs);
        tabs_spec.parent = Some(split_id);
        backend.create_widget(&tabs_spec).unwrap();

        let canvas_id = WidgetId(9706);
        let mut canvas_spec = WidgetSpec::new(canvas_id, WidgetKind::VulkanCanvas);
        canvas_spec.size = Some((200, 200));
        backend.create_widget(&canvas_spec).unwrap();
        let other_tab_id = create(&mut backend, 9707, WidgetKind::Label, Some("Other Tab"));

        backend.add_child(win_id, root_box_id).unwrap();
        backend.add_child(root_box_id, split_id).unwrap();
        backend.add_child(split_id, sidebar_id).unwrap();
        backend.add_child(split_id, tabs_id).unwrap();
        backend.add_child(tabs_id, canvas_id).unwrap();
        backend.add_child(tabs_id, other_tab_id).unwrap();
        backend
            .set_tab_items(tabs_id, &["3D".to_owned(), "Notes".to_owned()])
            .unwrap();
        backend.set_selected_index(tabs_id, 0).unwrap();

        let pump = |ms: u64| {
            let ctx = gtk::glib::MainContext::default();
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            while std::time::Instant::now() < deadline {
                ctx.iteration(false);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };

        let window = match backend.widgets.get(&win_id).unwrap() {
            NativeWidget::Window(w) => w.clone(),
            _ => panic!("expected window"),
        };
        let root_window: gtk::Window = window.clone().upcast();
        let canvas_area = match backend.widgets.get(&canvas_id).unwrap() {
            NativeWidget::VulkanCanvas(c) => c.area.clone(),
            _ => panic!("expected VulkanCanvas"),
        };
        let paned = match backend.widgets.get(&split_id).unwrap() {
            NativeWidget::SplitPane(p) => p.clone(),
            _ => panic!("expected SplitPane"),
        };

        window.present();
        let ctx = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1000);
        while std::time::Instant::now() < deadline {
            ctx.iteration(false);
            if window.surface().is_some() && canvas_area.width() > 0 && canvas_area.height() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        pump(100);

        let root_surface = window.surface().expect("root GTK surface");
        let wayland_surface = root_surface
            .clone()
            .downcast::<gdk4_wayland::WaylandSurface>()
            .expect("WaylandSurface");
        // SAFETY: `wayland_surface` is a live GDK WaylandSurface; reading its pointer only compares addresses.
        let root_wl_surface = unsafe {
            gdk4_wayland::ffi::gdk_wayland_surface_get_wl_surface(wayland_surface.to_glib_none().0)
        } as usize;
        assert_ne!(root_wl_surface, 0);

        let surf_tx = window.surface_transform();
        let widget_geom_before =
            x11_canvas_geometry(&canvas_area, &root_window).expect("widget geometry");
        let geom_before =
            wayland_canvas_geometry(&canvas_area, &root_window).expect("wayland geometry");
        assert_eq!(geom_before.0, widget_geom_before.0 + surf_tx.0.round() as c_int);
        assert_eq!(geom_before.1, widget_geom_before.1 + surf_tx.1.round() as c_int);
        eprintln!(
            "#97 surface_transform={surf_tx:?} widget_geom={widget_geom_before:?} wl_geom_before={geom_before:?} root_wl_surface=0x{root_wl_surface:x}"
        );

        let handle1 = backend.native_handle(canvas_id).expect("native_handle 1");
        let (child_wl_surface, wl_display) = match handle1 {
            VulkanCanvasHandle::Wayland { surface, display } => (surface, display),
            other => panic!("expected Wayland handle, got {other:?}"),
        };
        assert_ne!(child_wl_surface, 0);
        assert_ne!(wl_display, 0);
        assert_ne!(
            child_wl_surface, root_wl_surface,
            "VulkanCanvas must return a dedicated child wl_surface, not the root window surface"
        );
        eprintln!(
            "#97 child_wl_surface=0x{child_wl_surface:x} wl_display=0x{wl_display:x}"
        );

        // Second call must reuse the same child surface.
        let handle2 = backend.native_handle(canvas_id).expect("native_handle 2");
        assert_eq!(
            handle2, handle1,
            "repeated native_handle must reuse the same Wayland subsurface"
        );

        // Force SplitPane divider to shift (via start child minimum width) -> triggers vulkan_reposition_hooks.
        backend.set_min_size(sidebar_id, 520, 0).unwrap();
        let shifted = pump_until(&mut backend, |backend| {
            let Some(NativeWidget::VulkanCanvas(c)) = backend.widgets.get(&canvas_id) else {
                return false;
            };
            let pos = c.wayland_subsurface.borrow().and_then(|s| s.last_pos);
            pos.is_some_and(|(x, _)| x > geom_before.0 + 50)
        });
        let geom_after_split =
            wayland_canvas_geometry(&canvas_area, &root_window).expect("after split");
        let stored_pos = match backend.widgets.get(&canvas_id).unwrap() {
            NativeWidget::VulkanCanvas(c) => c.wayland_subsurface.borrow().unwrap().last_pos,
            _ => panic!("expected VulkanCanvas"),
        };
        eprintln!(
            "#97 after SplitPane shift (paned_pos={}, paned_w={}): wl_geom={geom_after_split:?} stored_pos={stored_pos:?}",
            paned.position(),
            paned.width(),
        );
        assert!(
            shifted,
            "SplitPane shift should move Wayland subsurface X from {} (got {stored_pos:?})",
            geom_before.0
        );
        assert_eq!(
            stored_pos,
            Some((geom_after_split.0, geom_after_split.1)),
            "subsurface position cache should match new Wayland canvas origin"
        );

        // Resize window -> triggers connect_resize / SplitPane ratio -> move_wayland_subsurface.
        backend.set_size(win_id, 980, 700).unwrap();
        window.set_default_size(980, 700);
        pump(200);
        let geom_after_resize =
            wayland_canvas_geometry(&canvas_area, &root_window).expect("after resize");
        let stored_after_resize = match backend.widgets.get(&canvas_id).unwrap() {
            NativeWidget::VulkanCanvas(c) => c.wayland_subsurface.borrow().unwrap().last_pos,
            _ => panic!("expected VulkanCanvas"),
        };
        eprintln!(
            "#97 after resize: wl_geom={geom_after_resize:?} stored_pos={stored_after_resize:?}"
        );

        // Switch away from VulkanCanvas tab -> triggers unmap -> hide_wayland_subsurface.
        backend.set_selected_index(tabs_id, 1).unwrap();
        pump(100);
        assert!(
            !canvas_area.is_mapped(),
            "canvas should be unmapped when another tab is active"
        );

        // Switch back to VulkanCanvas tab -> triggers map -> move_wayland_subsurface.
        backend.set_selected_index(tabs_id, 0).unwrap();
        pump(100);
        assert!(
            canvas_area.is_mapped(),
            "canvas should be mapped again when its tab is re-selected"
        );

        // Calling draw_demo_cube hides the subsurface cleanly.
        backend.draw_demo_cube(canvas_id).expect("draw_demo_cube");
        pump(50);

        // Clean teardown: remove widget then close window; flush display to surface any protocol errors.
        backend.remove(canvas_id).expect("remove canvas");
        window.close();
        pump(100);

        // SAFETY: `wl_display` is still owned by GDK for the live test process; roundtrip surfaces any asynchronous Wayland protocol error sent by the compositor.
        let rt = unsafe {
            let err = wayland_ffi::wl_display_flush(wl_display as *mut c_void);
            err
        };
        assert!(rt >= 0, "wl_display_flush failed after teardown: {rt}");
    }

    /// GTK evidence: programmatic focus lands on the native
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

    /// GTK evidence: the lane reports the system light/dark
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
                    mode: ThemeMode::Dark,
                    ..
                }
            )),
            "the dark transition is reported: {seen:?}"
        );

        settings.set_gtk_application_prefer_dark_theme(false);
        let seen = pumped_events(&mut backend);
        if let Some(mode) = theme_mode_from_settings(&settings) {
            assert!(
                seen.iter().any(
                    |event| matches!(event, UiEvent::ThemeChanged { mode: m, .. } if *m == mode)
                ),
                "the transition to {mode:?} is reported: {seen:?}"
            );
        }

        // Restore the display-global setting for any other test in the process.
        settings.set_gtk_application_prefer_dark_theme(original);
        let _ = events(&mut backend);
    }

    /// GTK evidence: `set_theme` token colors, typography, and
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

        backend
            .set_theme_override(window, ThemeOverride::Background(Color::rgb(10, 11, 12)))
            .unwrap();
        assert!(
            backend
                .widgets
                .get(&window)
                .unwrap()
                .widget()
                .has_css_class(&format!("native-gui-ov-bg-{}", window.0)),
            "the background override class is applied"
        );

        let label_width_before_font = natural_width(&backend, label);
        backend
            .set_theme_override(label, ThemeOverride::FontSize(48.0))
            .unwrap();
        assert!(
            pump_until(&mut backend, |backend| natural_width(backend, label)
                > label_width_before_font),
            "the font size override grows the label"
        );

        let err = backend
            .set_theme_override(button, ThemeOverride::Padding(12))
            .unwrap_err();
        assert!(
            matches!(err, GuiError::UnsupportedCapability(msg) if msg == "theme override padding"),
            "Padding is refused"
        );
    }

    /// Regression: a sourced picture pins its natural size (minimum ==
    /// natural), so the `gtk::ScrolledWindow` container - whose size request
    /// is its child's *minimum* - cannot collapse the image to 0x0, the
    /// failure that rendered the Linux image captures blank. Unreadable
    /// sources surface as typed errors instead of an empty widget.
    #[test]
    #[cfg(feature = "widgets-media")]
    fn image_source_pins_the_natural_size() {
        let mut backend = backend();
        let image = create(&mut backend, 60, WidgetKind::Image, None);
        {
            let NativeWidget::Image(picture) = backend.widgets.get(&image).unwrap() else {
                panic!()
            };
            assert!(picture.can_shrink(), "an empty picture stays shrinkable");
        }

        let source = format!(
            "{}/../../apps/native-gui-examples/examples/assets/image.png",
            env!("CARGO_MANIFEST_DIR")
        );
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
            .set_image_source(image, "/nonexistent/native-gui-missing.png")
            .expect_err("unreadable sources report a typed error");
        assert!(matches!(err, GuiError::Backend(_)), "got {err:?}");
    }

    /// An explicit `set_size` on an image must win over the texture's
    /// natural size - the gallery requests 160x120 tiles for 320x240
    /// thumbnails, and the natural-size pin made every tile render at
    /// natural size and overflow the grid. The test mirrors the gallery's
    /// scrolled grid (a vertical container with horizontal scroll).
    #[test]
    #[cfg(feature = "widgets-media")]
    fn image_explicit_size_beats_the_natural_size_pin() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 70, WidgetKind::Window, Some("Tiles"));
        backend.set_size(window, 720, 320).unwrap();
        let grid = create(&mut backend, 76, WidgetKind::Container, None);
        backend
            .set_container_direction(grid, ContainerDirection::Vertical)
            .unwrap();
        backend.set_container_scroll(grid, false, true).unwrap();
        backend.add_child(window, grid).unwrap();
        let row = create(&mut backend, 71, WidgetKind::Container, None);
        backend
            .set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        backend.add_child(grid, row).unwrap();
        let mut tiles = Vec::new();
        for index in 0..4 {
            let tile = create(&mut backend, 72 + index, WidgetKind::Image, None);
            backend.set_size(tile, 160, 120).unwrap();
            backend.add_child(row, tile).unwrap();
            tiles.push(tile);
        }
        let source = format!(
            "{}/../../apps/native-gui-examples/examples/assets/image.png",
            env!("CARGO_MANIFEST_DIR")
        );
        for tile in &tiles {
            backend.set_image_source(*tile, &source).unwrap();
        }
        backend.show(window).unwrap();

        assert!(
            pump_until(&mut backend, |backend| {
                matches!(
                    backend.widgets.get(&tiles[3]),
                    Some(NativeWidget::Image(picture)) if picture.width() > 0
                )
            }),
            "the tiles allocate under Xvfb"
        );
        for tile in &tiles {
            let NativeWidget::Image(picture) = backend.widgets.get(tile).unwrap() else {
                panic!()
            };
            assert!(
                picture.can_shrink(),
                "an explicit request keeps the picture shrinkable"
            );
            // The request is the floor: the 320x240 texture no longer pins
            // the minimum, so containers may shrink the tile to fit.
            assert_eq!(
                picture.measure(gtk::Orientation::Horizontal, -1).0,
                160,
                "the horizontal minimum is the explicit request"
            );
            assert_eq!(
                picture.measure(gtk::Orientation::Vertical, -1).0,
                120,
                "the vertical minimum is the explicit request"
            );
            // With the natural-size pin the tile kept the texture's 320x240
            // allocation and the row overflowed the window; now it stays
            // within its 4-column share of the 720 px window (the row
            // distributes the spare pixels evenly, hence the small slack).
            assert!(
                picture.width() <= 182 && picture.height() <= 122,
                "the tile fits its share of the row (got {}x{})",
                picture.width(),
                picture.height()
            );
        }
    }

    /// GTK evidence: a commit on a bridge-wired IM context
    /// reports exactly one `UiEvent::Char` per commit, with control
    /// characters filtered out (the documented keyboard input contract).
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

    /// GTK evidence: the canvas installs its own bridged
    /// `IMMulticontext` and standard text controls bridge GTK's context; in
    /// both cases the context is discoverable through the widget's key
    /// controller, and a commit on it reaches the backend event queue.
    #[test]
    #[cfg(all(feature = "widgets-canvas", feature = "widgets-text"))]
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

    /// GTK evidence: standard text controls observe GTK's own IM
    /// context, so an IME commit reports exactly one `Char` for the owning
    /// widget (control characters filtered) with no duplicates and no
    /// cross-talk between sibling controls, while `TextChanged` stays the
    /// separate value-level signal for programmatic text.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_control_ime_commits_report_one_char_per_commit() {
        use gtk::prelude::*;

        let mut backend = backend();
        let input = create(&mut backend, 65, WidgetKind::TextInput, None);
        let area = create(&mut backend, 66, WidgetKind::TextArea, None);

        let input_context = backend
            .widgets
            .get(&input)
            .and_then(|widget| find_text_control_im_context(widget.widget()))
            .expect("the text input bridges GTK's IM context");
        let area_context = backend
            .widgets
            .get(&area)
            .and_then(|widget| find_text_control_im_context(widget.widget()))
            .expect("the text area bridges GTK's IM context");

        input_context.emit_by_name::<()>("commit", &[&"日本語"]);
        input_context.emit_by_name::<()>("commit", &[&"x\u{8}y"]);
        area_context.emit_by_name::<()>("commit", &[&"area-commit"]);

        let chars: Vec<(WidgetId, String)> = events(&mut backend)
            .into_iter()
            .filter_map(|event| match event {
                UiEvent::Char { widget_id, text } => Some((widget_id, text)),
                _ => None,
            })
            .collect();
        assert_eq!(
            chars,
            vec![
                (input, "日本語".to_owned()),
                (input, "xy".to_owned()),
                (area, "area-commit".to_owned()),
            ],
            "one Char per commit, control characters filtered, no cross-talk"
        );

        backend.set_text(input, "typed").unwrap();
        let after = events(&mut backend);
        let text_changes: Vec<(WidgetId, String)> = after
            .iter()
            .filter_map(|event| match event {
                UiEvent::TextChanged { widget_id, text } => Some((*widget_id, text.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            text_changes,
            Vec::<(WidgetId, String)>::new(),
            "programmatic set_text is silent; saw {after:?}"
        );
        assert!(
            !after
                .iter()
                .any(|event| matches!(event, UiEvent::Char { .. })),
            "programmatic text does not fabricate commits"
        );
    }

    /// The GTK completion mapping - a one-column store
    /// behind `GtkEntryCompletion` (inline completion off), the lane filter
    /// (case-insensitive prefix on the trimmed query), the commit bridge
    /// (`match-selected` reports `SuggestionSelected` and suppresses GTK's
    /// own text replacement), the dismissal bridge (Escape and an emptied
    /// match set report exactly one `SuggestionDismissed` per session), and
    /// the IME popup guard.
    /// Whether the entry's accessible `has-popup` property reads `true`.
    #[cfg(feature = "widgets-text")]
    fn entry_claims_popup(entry: &gtk::Entry) -> bool {
        use gtk::glib::translate::ToGlibPtr;

        let accessible = entry.upcast_ref::<gtk::Accessible>();
        // SAFETY: `accessible` is a live GtkAccessible borrowed for the call; the variadic value is the gboolean the property takes, and the returned string (NULL on a match) is owned by the caller and freed with g_free.
        unsafe {
            let mismatch = gtk::ffi::gtk_test_accessible_check_property(
                accessible.to_glib_none().0,
                gtk::ffi::GTK_ACCESSIBLE_PROPERTY_HAS_POPUP,
                1 as std::os::raw::c_int,
            );
            let claims = mismatch.is_null();
            gtk::glib::ffi::g_free(mismatch.cast());
            claims
        }
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_input_claims_a_popup_only_with_completion() {
        let mut backend = backend();
        let input = create(&mut backend, 69, WidgetKind::TextInput, None);
        let entry = match backend.widgets.get(&input).expect("widget exists") {
            NativeWidget::TextInput(entry) => entry.clone(),
            _ => panic!("expected a text input"),
        };
        assert!(!entry_claims_popup(&entry), "a plain field opens no popup");

        backend
            .set_text_completion_items(input, &["alpha".to_owned()])
            .expect("completion items");
        assert!(entry_claims_popup(&entry), "completion opens a popup");

        backend
            .set_text_completion_items(input, &[])
            .expect("clear completion");
        assert!(!entry_claims_popup(&entry), "cleared completion");
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    #[allow(deprecated)] // The mapping intentionally uses `GtkEntryCompletion` (see `text_completion`).
    fn text_completion_maps_the_shared_contract() {
        use gtk::prelude::*;

        let mut backend = backend();
        let input = create(&mut backend, 67, WidgetKind::TextInput, None);
        let button = create(&mut backend, 68, WidgetKind::Button, Some("b"));

        // Kind and existence guards.
        assert!(matches!(
            backend.set_text_completion_items(button, &["x".to_owned()]),
            Err(GuiError::UnsupportedWidget("set_text_completion_items"))
        ));
        assert!(matches!(
            backend.set_text_completion_items(WidgetId(9_999), &["x".to_owned()]),
            Err(GuiError::WidgetNotFound(9_999))
        ));

        let items = ["alpha".to_owned(), "beta".to_owned(), "Gamma".to_owned()];
        backend
            .set_text_completion_items(input, &items)
            .expect("a TextInput accepts completion items");

        let entry = match backend.widgets.get(&input).expect("widget exists") {
            NativeWidget::TextInput(entry) => entry.clone(),
            _ => panic!("expected a text input"),
        };
        let completion = entry
            .completion()
            .expect("the entry carries the completion");
        assert!(
            !completion.is_inline_completion(),
            "inline completion stays off"
        );
        assert!(completion.is_popup_completion(), "the popup is the surface");
        assert_eq!(completion.text_column(), 0, "one text column");
        let model = completion.model().expect("the completion binds the store");
        assert_eq!(
            model.iter_n_children(None::<&gtk::TreeIter>),
            3,
            "all items stored"
        );

        // The lane filter: case-insensitive prefix on the trimmed query.
        assert!(text_completion::completion_item_matches("alpha", " AL"));
        assert!(text_completion::completion_item_matches("Gamma", "gam"));
        assert!(!text_completion::completion_item_matches("beta", "al"));
        assert!(!text_completion::completion_item_matches("beta", "  "));

        // A matching text opens a session; a commit reports
        // `SuggestionSelected` and leaves the entry text for the application
        // to apply (the shared "notification, not a model write" rule).
        backend.set_text(input, "al").expect("set text");
        let _ = events(&mut backend);
        let iter = model.iter_first().expect("a first row");
        let handled = completion.emit_by_name::<bool>("match-selected", &[&model, &iter]);
        assert!(
            handled,
            "the lane handles the selection (GTK's text replacement suppressed)"
        );
        let seen = events(&mut backend);
        assert!(
            seen.iter().any(|event| matches!(
                event,
                UiEvent::SuggestionSelected { widget_id, text }
                    if *widget_id == input && text == "alpha"
            )),
            "the commit bridges to SuggestionSelected: {seen:?}"
        );
        assert_eq!(
            entry.text().as_str(),
            "al",
            "the entry text is untouched until the application applies it"
        );

        // The commit ended the session, so a later match-less text change is
        // not a dismissal (never follows a selection for the same session).
        backend.set_text(input, "zz").expect("set text");
        let seen = events(&mut backend);
        assert!(
            !seen.iter().any(|event| matches!(
                event,
                UiEvent::SuggestionDismissed { widget_id } if *widget_id == input
            )),
            "no dismissal after a commit: {seen:?}"
        );

        // A fresh session dismisses exactly once when the match set empties.
        backend.set_text(input, "be").expect("set text");
        let _ = events(&mut backend);
        backend.set_text(input, "zzz").expect("set text");
        let seen = events(&mut backend);
        let dismissals = seen
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    UiEvent::SuggestionDismissed { widget_id } if *widget_id == input
                )
            })
            .count();
        assert_eq!(dismissals, 1, "one dismissal per session: {seen:?}");

        // A re-set list replaces the wiring instead of stacking handlers
        // (a second Escape-style dismissal cannot double-report); the
        // replacement binds only the new list.
        backend
            .set_text_completion_items(input, &["one".to_owned()])
            .expect("replacing the list is accepted");
        let replacement = entry
            .completion()
            .expect("the entry carries the replacement");
        assert_ne!(
            completion, replacement,
            "the completion object was replaced"
        );
        let replacement_model = replacement.model().expect("the replacement binds a model");
        assert_eq!(
            replacement_model.iter_n_children(None::<&gtk::TreeIter>),
            1,
            "the replacement stores only the new list"
        );

        // IME guard: the popup is non-interactive while a preedit is
        // active and restored when the composition ends.
        text_completion::apply_ime_guard(&replacement, true);
        assert!(
            !replacement.is_popup_completion(),
            "the popup is off during a preedit"
        );
        text_completion::apply_ime_guard(&replacement, false);
        assert!(
            replacement.is_popup_completion(),
            "the popup returns after the preedit"
        );

        // An empty list turns completion off and detaches the wiring.
        backend
            .set_text_completion_items(input, &[])
            .expect("clearing is accepted");
        assert!(
            entry.completion().is_none(),
            "an empty list detaches the completion"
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
    #[cfg(feature = "widgets-text")]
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
    #[cfg(feature = "widgets-text")]
    fn text_input_placeholder_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 301, WidgetKind::TextInput, None);
        backend.set_placeholder_text(id, "Search...").unwrap();
        let entry = match backend.widgets.get(&id).unwrap() {
            NativeWidget::TextInput(entry) => entry.clone(),
            _ => panic!(),
        };
        assert_eq!(entry.placeholder_text().as_deref(), Some("Search..."));
        backend.set_placeholder_text(id, "").unwrap();
        assert_eq!(
            entry.placeholder_text().as_deref(),
            Some(""),
            "GTK returns an empty string rather than None when the cue is cleared"
        );
    }

    #[test]
    fn text_input_placeholder_rejects_unsupported_widget() {
        let mut backend = backend();
        let id = create(&mut backend, 302, WidgetKind::Button, Some("btn"));
        assert!(matches!(
            backend.set_placeholder_text(id, "Search..."),
            Err(GuiError::UnsupportedWidget("set_placeholder_text"))
        ));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_area_text_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 4, WidgetKind::TextArea, None);
        backend.set_text(id, "After").unwrap();
        let NativeWidget::TextArea(area) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let buffer = area.view.buffer();
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        assert_eq!(buffer.text(&start, &end, true), "After");
    }

    /// `set_text_selection` applies the shared character offsets to
    /// the native GTK selection of entries and text views.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_selection_positions_the_native_controls() {
        let mut backend = backend();
        let input = create(&mut backend, 61, WidgetKind::TextInput, Some("report.txt"));
        backend.set_text_selection(input, 0, 6).unwrap();
        {
            let NativeWidget::TextInput(entry) = backend.widgets.get(&input).unwrap() else {
                panic!()
            };
            assert_eq!(entry.selection_bounds(), Some((0, 6)));
        }

        // GTK positions selections in characters, so a non-BMP character
        // stays one offset (the selection contract).
        backend.set_text(input, "🦀name").unwrap();
        backend.set_text_selection(input, 1, 3).unwrap();
        {
            let NativeWidget::TextInput(entry) = backend.widgets.get(&input).unwrap() else {
                panic!()
            };
            assert_eq!(entry.selection_bounds(), Some((1, 3)));
        }

        let area = create(
            &mut backend,
            62,
            WidgetKind::TextArea,
            Some("first\nsecond"),
        );
        backend.set_text_selection(area, 0, 5).unwrap();
        let NativeWidget::TextArea(view) = backend.widgets.get(&area).unwrap() else {
            panic!()
        };
        let buffer = view.view.buffer();
        let (start, end) = buffer.selection_bounds().expect("selection is set");
        assert_eq!((start.offset(), end.offset()), (0, 5));
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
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
    #[cfg(feature = "widgets-choice")]
    fn radio_checked_state_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 6, WidgetKind::RadioButton, Some("Radio"));
        backend.set_checked(id, true).unwrap();
        let NativeWidget::RadioButton(radio) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert!(radio.is_active());
    }

    /// Regression: a GTK `CheckButton` only draws the radio indicator
    /// when it belongs to a group (GTK renames the indicator's CSS node to
    /// `radio`). Attached radios now join their parent's group, so siblings
    /// are mutually exclusive like the Win32 `BS_AUTORADIOBUTTON` default
    /// and even a lone radio renders a circle instead of the checkbox square
    /// the Linux captures showed.
    #[test]
    #[cfg(feature = "widgets-choice")]
    fn radio_buttons_group_per_parent_and_render_radios() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 62, WidgetKind::Window, Some("Radios"));
        let left = create(&mut backend, 63, WidgetKind::Container, None);
        let right = create(&mut backend, 64, WidgetKind::Container, None);
        let first = create(&mut backend, 65, WidgetKind::RadioButton, Some("First"));
        let second = create(&mut backend, 66, WidgetKind::RadioButton, Some("Second"));
        let lone = create(&mut backend, 67, WidgetKind::RadioButton, Some("Lone"));
        let checkbox = create(&mut backend, 68, WidgetKind::Checkbox, Some("Check"));

        backend.add_child(window, left).unwrap();
        backend.add_child(window, right).unwrap();
        backend.add_child(left, first).unwrap();
        backend.add_child(left, second).unwrap();
        backend.add_child(left, checkbox).unwrap();
        backend.add_child(right, lone).unwrap();

        // Every radio renders the radio indicator: GTK renames the
        // indicator's CSS node from `check` to `radio` (the Adwaita theme
        // styles `radio` as a circle), while an ungrouped checkbox keeps the
        // `check` node.
        for id in [first, second, lone] {
            let NativeWidget::RadioButton(radio) = backend.widgets.get(&id).unwrap() else {
                panic!()
            };
            let indicator = radio
                .first_child()
                .expect("the indicator is the check button's first child");
            assert_eq!(
                indicator.css_name(),
                "radio",
                "the indicator renders as a radio, not a checkbox"
            );
        }

        // The sibling checkbox keeps the check indicator.
        let NativeWidget::Checkbox(check) = backend.widgets.get(&checkbox).unwrap() else {
            panic!()
        };
        let check_indicator = check
            .first_child()
            .expect("the indicator is the check button's first child");
        assert_eq!(check_indicator.css_name(), "check");

        let is_active = |backend: &GtkBackend, id| {
            matches!(
                backend.widgets.get(&id),
                Some(NativeWidget::RadioButton(radio)) if radio.is_active()
            )
        };

        // Radios of one parent are mutually exclusive...
        backend.set_checked(first, true).unwrap();
        backend.set_checked(second, true).unwrap();
        assert!(
            !is_active(&backend, first),
            "activating the sibling switched the first radio off"
        );
        assert!(is_active(&backend, second));

        // ...while a radio in another parent keeps its own selection.
        backend.set_checked(lone, true).unwrap();
        assert!(is_active(&backend, lone));
        assert!(
            is_active(&backend, second),
            "the other parent's group is independent"
        );
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn calendar_selection_is_single_date_and_reports_selected_dates() {
        let mut backend = backend();
        let widget_id = create(&mut backend, 70, WidgetKind::Calendar, None);
        let selected = native_gui_core::widgets::CalendarDate::new(2026, 3, 6);

        backend
            .set_calendar_selected_dates(widget_id, &[selected])
            .unwrap();
        assert!(
            events(&mut backend)
                .iter()
                .all(|event| !matches!(event, UiEvent::CalendarDateSelected { .. })),
            "programmatic selection does not emit a user event"
        );

        let calendar = match backend.widgets.get(&widget_id).unwrap() {
            NativeWidget::Calendar(native) => native.calendar.clone(),
            _ => panic!("calendar widget maps to GtkCalendar"),
        };
        let date = calendar.date();
        assert_eq!(
            (date.year(), date.month() as u32, date.day_of_month() as u32),
            (selected.year, selected.month, selected.day)
        );

        let changed = native_gui_core::widgets::CalendarDate::new(2026, 3, 9);
        let changed_native = gtk_datetime_from_calendar_date(changed).unwrap();
        calendar.select_day(&changed_native);
        assert!(pumped_events(&mut backend).iter().any(|event| matches!(
            event,
            UiEvent::CalendarDateSelected {
                widget_id: event_widget,
                date,
                selected_dates,
            } if *event_widget == widget_id && *date == changed && selected_dates == &[changed]
        )));
        assert!(matches!(
            backend.set_calendar_selected_dates(widget_id, &[]),
            Err(GuiError::UnsupportedCapability(capability))
                if capability == "calendar_single_date_selection"
        ));
        assert!(matches!(
            backend.set_calendar_selection_mode(
                widget_id,
                native_gui_core::widgets::CalendarSelectionMode::Multiple
            ),
            Err(GuiError::UnsupportedCapability(capability))
                if capability == "calendar_selection_mode"
        ));
    }

    /// The GTK date picker is the roadmap's date-chooser mapping - a
    /// `GtkMenuButton` over a popover `GtkCalendar` - `set_date_value` moves
    /// the calendar with ISO validation (the Win32 contract), a malformed
    /// value is a typed error, and only a calendar selection reports
    /// `DateChanged` (never unvalidated partial text).
    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn date_picker_maps_to_a_calendar_popover_and_reports_validated_dates() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 71, WidgetKind::Window, Some("Dates"));
        let picker_id = create(&mut backend, 72, WidgetKind::DatePicker, None);
        backend.add_child(window, picker_id).unwrap();

        // The native composition is the calendar affordance.
        let (button, calendar) = {
            let NativeWidget::DatePicker(picker) = backend.widgets.get(&picker_id).unwrap() else {
                panic!()
            };
            (picker.button.clone(), picker.calendar.clone())
        };
        let popover = button.popover().expect("the button opens a popover");
        assert!(
            popover
                .child()
                .and_then(|child| child.downcast::<gtk::Calendar>().ok())
                .is_some(),
            "the popover hosts a calendar"
        );

        // `set_date_value` validates and moves the calendar without emitting
        // an event (the shared setter is the programmatic path).
        backend.set_date_value(picker_id, "2026-03-06").unwrap();
        assert_eq!(button.label().as_deref(), Some("2026-03-06"));
        let date = calendar.date();
        assert_eq!(
            (date.year(), date.month(), date.day_of_month()),
            (2026, 3, 6)
        );
        assert!(
            !events(&mut backend)
                .iter()
                .any(|event| matches!(event, UiEvent::DateChanged { .. })),
            "a programmatic set reports no DateChanged"
        );

        // Malformed input is a typed error and leaves the picker alone.
        assert!(matches!(
            backend.set_date_value(picker_id, "06/03/2026"),
            Err(GuiError::Backend(_))
        ));
        assert_eq!(button.label().as_deref(), Some("2026-03-06"));

        // A calendar selection reports the validated ISO date and re-labels
        // the button (this is how a user pick arrives).
        let picked =
            gtk::glib::DateTime::new(&gtk::glib::TimeZone::local(), 2026, 3, 9, 0, 0, 0.0).unwrap();
        calendar.select_day(&picked);
        assert!(pumped_events(&mut backend).iter().any(|event| matches!(
            event,
            UiEvent::DateChanged { widget_id, iso_date }
                if *widget_id == picker_id && iso_date == "2026-03-09"
        )));
        assert_eq!(button.label().as_deref(), Some("2026-03-09"));
    }

    /// GDK enumeration reports the Xvfb monitor as it is -
    /// positive physical bounds, a scale factor, one primary, and no
    /// fabricated work area (the gtk4-rs 0.11 bindings expose none, so the
    /// full geometry is reported).
    #[test]
    fn displays_reports_the_gdk_monitor() {
        let backend = backend();
        assert!(backend.display_capabilities().enumeration);
        assert!(backend.display_capabilities().dpi_change_events);

        let displays = backend.displays().expect("GDK enumerates monitors");
        assert!(!displays.is_empty(), "Xvfb maps at least one monitor");
        assert_eq!(
            displays.iter().filter(|display| display.primary).count(),
            1,
            "exactly one primary is reported"
        );
        let mut ids: Vec<u32> = displays.iter().map(|display| display.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), displays.len(), "display ids are unique");
        for display in &displays {
            assert!(
                display.bounds.width > 0 && display.bounds.height > 0,
                "physical bounds are reported: {display:?}"
            );
            assert_eq!(
                display.work_area, display.bounds,
                "GDK reports no work area, so the geometry is reported as-is"
            );
            assert!(display.scale_factor >= 1.0);
            assert_eq!(display.dpi(), (display.scale_factor * 96.0).round() as u32);
            assert!(!display.name.is_empty());
        }
    }

    /// The surface's scale-factor notification (how GDK
    /// reports a window moving to a different-DPI monitor) re-reports the
    /// window's display through `UiEvent::DisplayChanged`, mirroring the
    /// Win32 `WM_DPICHANGED` bridge.
    #[test]
    fn surface_scale_notify_reports_the_window_display() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 73, WidgetKind::Window, Some("Displays"));
        backend.show(window).unwrap();
        assert!(
            pump_until(&mut backend, |backend| matches!(
                backend.widgets.get(&window),
                Some(NativeWidget::Window(window)) if window.surface().is_some()
            )),
            "the window has a surface under X11"
        );
        let _ = events(&mut backend);

        let surface = match backend.widgets.get(&window) {
            Some(NativeWidget::Window(window)) => window.surface().expect("surface"),
            _ => panic!(),
        };
        // Fire the notification GDK raises on a scale change.
        surface.notify("scale-factor");

        let reported = pumped_events(&mut backend);
        let display = reported
            .iter()
            .find_map(|event| match event {
                UiEvent::DisplayChanged { display } => Some(display.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the scale notification reports the display: {reported:?}"));
        let enumerated = backend.displays().expect("enumeration");
        assert!(
            enumerated
                .iter()
                .any(|candidate| candidate.bounds == display.bounds),
            "the reported display matches enumeration: {display:?} vs {enumerated:?}"
        );
    }

    #[test]
    #[cfg(feature = "widgets-range")]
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
    #[cfg(feature = "widgets-range")]
    fn spin_box_value_propagates() {
        let mut backend = backend();
        let id = create(&mut backend, 8, WidgetKind::SpinBox, None);
        backend.set_value(id, 42).unwrap();
        let NativeWidget::SpinBox(spin) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(spin.value(), 42.0);
    }

    /// The showcase tours type a font size into a SpinBox; GTK must accept it
    /// (it returned `UnsupportedWidget("set_text")` and the example exited).
    #[test]
    #[cfg(feature = "widgets-range")]
    fn spin_box_set_text_moves_the_value_within_its_range() {
        let mut backend = backend();
        let id = create(&mut backend, 8, WidgetKind::SpinBox, None);
        backend.set_range(id, 8, 32).unwrap();
        backend.set_text(id, "18").unwrap();
        let NativeWidget::SpinBox(spin) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(spin.value(), 18.0);
        backend.set_text(id, "40").unwrap();
        let NativeWidget::SpinBox(spin) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(spin.value(), 32.0, "values above the range clamp to it");
        backend.set_text(id, "abc").unwrap();
        let NativeWidget::SpinBox(spin) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert_eq!(spin.value(), 32.0, "non-numeric text leaves the value");
    }

    #[test]
    #[cfg(feature = "widgets-range")]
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

    /// GroupBox captions are updatable so the WYSIWYG preview can
    /// project GroupBox text portably (Win32/Cocoa already did).
    #[cfg(feature = "widgets-containers")]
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

    /// `set_icon` composes the portable art-provider
    /// image beside the label child, `set_text` recomposes without losing the
    /// art, clearing restores the plain label presentation, and other kinds
    /// are refused with the shared operation name.
    #[test]
    fn button_icons_compose_the_child_and_survive_text_updates() {
        use gtk::prelude::*;

        let mut backend = backend();
        let button = create(&mut backend, 93, WidgetKind::Button, Some("Save"));
        {
            let NativeWidget::Button(view) = backend.widgets.get(&button).unwrap() else {
                panic!("button");
            };
            assert_eq!(view.label().as_deref(), Some("Save"));
        }

        backend.set_icon(button, Some(IconRole::Save)).unwrap();
        {
            let NativeWidget::Button(view) = backend.widgets.get(&button).unwrap() else {
                panic!("button");
            };
            let row = view
                .child()
                .and_then(|child| child.downcast::<gtk::Box>().ok())
                .expect("icon composition is a box row");
            let mut children = Vec::new();
            let mut slot = row.first_child();
            while let Some(widget) = slot {
                slot = widget.next_sibling();
                children.push(widget);
            }
            assert_eq!(children.len(), 2, "image + label");
            assert!(
                children[0].downcast_ref::<gtk::Image>().is_some(),
                "the art stands first"
            );
            assert_eq!(
                children[1]
                    .downcast_ref::<gtk::Label>()
                    .map(|label| label.text().to_string()),
                Some("Save".to_owned())
            );
        }

        // A text update recomposes with the art retained.
        backend.set_text(button, "Save all").unwrap();
        {
            let NativeWidget::Button(view) = backend.widgets.get(&button).unwrap() else {
                panic!("button");
            };
            let row = view
                .child()
                .and_then(|child| child.downcast::<gtk::Box>().ok())
                .expect("the composition survives the text update");
            let mut last_label = None;
            let mut slot = row.first_child();
            while let Some(widget) = slot {
                slot = widget.next_sibling();
                if let Some(label) = widget.downcast_ref::<gtk::Label>() {
                    last_label = Some(label.text().to_string());
                }
            }
            assert_eq!(last_label, Some("Save all".to_owned()));
        }

        // Clearing restores the plain label presentation.
        backend.set_icon(button, None).unwrap();
        {
            let NativeWidget::Button(view) = backend.widgets.get(&button).unwrap() else {
                panic!("button");
            };
            assert!(
                view.child()
                    .and_then(|child| child.downcast::<gtk::Box>().ok())
                    .is_none(),
                "no composition remains"
            );
            assert_eq!(view.label().as_deref(), Some("Save all"));
        }

        #[cfg(feature = "widgets-pickers")]
        {
            // File chooser buttons share the mapping; other kinds are refused.
            let chooser = create(
                &mut backend,
                94,
                WidgetKind::FileChooserDialog,
                Some("Open File..."),
            );
            backend.set_icon(chooser, Some(IconRole::Open)).unwrap();
            let NativeWidget::FileChooserDialog(view) = backend.widgets.get(&chooser).unwrap()
            else {
                panic!("chooser");
            };
            assert!(
                view.child()
                    .and_then(|child| child.downcast::<gtk::Box>().ok())
                    .is_some(),
                "file chooser buttons compose the art too"
            );
        }
        let label = create(&mut backend, 95, WidgetKind::Label, Some("status"));
        assert_eq!(
            backend.set_icon(label, Some(IconRole::Save)).unwrap_err(),
            GuiError::UnsupportedWidget("set_icon")
        );
    }

    /// Icon-only buttons stay blank (no default "Button" title). A caption
    /// that is only a decorative glyph is hidden beside the icon; a leading
    /// play/arrow mark is stripped from mixed captions (example browser).
    #[test]
    fn icon_only_buttons_do_not_duplicate_decorative_glyphs() {
        use gtk::prelude::*;

        let mut backend = backend();
        let icon_only = create(&mut backend, 401, WidgetKind::Button, None);
        backend
            .set_icon(icon_only, Some(IconRole::NavigateBack))
            .unwrap();
        {
            let NativeWidget::Button(view) = backend.widgets.get(&icon_only).unwrap() else {
                panic!("button");
            };
            assert!(
                view.child()
                    .and_then(|child| child.downcast::<gtk::Image>().ok())
                    .is_some(),
                "icon-only buttons show the art alone"
            );
            assert!(
                view.label().is_none() || view.label().as_deref() == Some(""),
                "no default Button title"
            );
        }

        let glyph = create(&mut backend, 402, WidgetKind::Button, Some("<"));
        backend
            .set_icon(glyph, Some(IconRole::NavigateBack))
            .unwrap();
        {
            let NativeWidget::Button(view) = backend.widgets.get(&glyph).unwrap() else {
                panic!("button");
            };
            assert!(
                view.child()
                    .and_then(|child| child.downcast::<gtk::Image>().ok())
                    .is_some(),
                "a decorative glyph next to an icon is icon-only"
            );
        }

        let launch = create(
            &mut backend,
            403,
            WidgetKind::Button,
            Some("▶  Launch example"),
        );
        backend.set_icon(launch, Some(IconRole::Play)).unwrap();
        {
            let NativeWidget::Button(view) = backend.widgets.get(&launch).unwrap() else {
                panic!("button");
            };
            let row = view
                .child()
                .and_then(|child| child.downcast::<gtk::Box>().ok())
                .expect("icon + remaining caption");
            let mut caption = None;
            let mut slot = row.first_child();
            while let Some(widget) = slot {
                slot = widget.next_sibling();
                if let Some(label) = widget.downcast_ref::<gtk::Label>() {
                    caption = Some(label.text().to_string());
                }
            }
            assert_eq!(caption.as_deref(), Some("Launch example"));
        }
    }

    /// Rows inside a vertically scrolling container keep the height `set_size`
    /// asked for, even when a later layout pass reports a shorter computed
    /// height (live-log rows were crushed into the viewport).
    #[cfg(feature = "widgets-containers")]
    #[test]
    fn scrolling_container_rows_keep_explicit_height() {
        use gtk::prelude::*;

        let mut backend = backend();
        let parent = create(&mut backend, 410, WidgetKind::Container, None);
        backend.set_container_scroll(parent, true, false).unwrap();
        backend.set_size(parent, 400, 80).unwrap();
        let row = create(&mut backend, 411, WidgetKind::Container, None);
        backend.add_child(parent, row).unwrap();
        backend.set_size(row, 400, 30).unwrap();
        backend.set_layout_size(row, 400, 10, false, false).unwrap();
        let NativeWidget::Container(native) = backend.widgets.get(&row).unwrap() else {
            panic!("row container");
        };
        assert!(
            native.scroller.height_request() >= 30,
            "explicit 30 px row must not shrink to the computed 10 px (got {})",
            native.scroller.height_request()
        );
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

    /// The tool label a composed button shows: the label is the
    /// button's child, and icon-and-text rows carry it after the image.
    fn toolbar_button_label(button: &gtk::ToggleButton) -> Option<String> {
        use gtk::prelude::*;
        let child = button.child()?;
        if let Some(label) = child.downcast_ref::<gtk::Label>() {
            return Some(label.text().to_string());
        }
        let row = child.downcast_ref::<gtk::Box>()?;
        let mut slot = row.first_child();
        while let Some(widget) = slot {
            slot = widget.next_sibling();
            if let Some(label) = widget.downcast_ref::<gtk::Label>() {
                return Some(label.text().to_string());
            }
        }
        None
    }

    /// The GTK lane composes the toolbar from native controls instead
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
                .downcast_ref::<gtk::ToggleButton>()
                .and_then(toolbar_button_label),
            Some("New".to_owned())
        );
        let separator = children[1]
            .downcast_ref::<gtk::Separator>()
            .expect("separator row");
        assert_eq!(separator.orientation(), gtk::Orientation::Horizontal);
        assert!(children[2].downcast_ref::<gtk::ToggleButton>().is_some());
    }

    /// Clicks run through the shared rules — plain tools activate,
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
        let buttons: Vec<&gtk::ToggleButton> = children
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::ToggleButton>())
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

    /// Tool icons render the portable art-provider raster and honor
    /// `ToolDisplay` — icon-and-text composes image plus label, icon-only
    /// shows the image (the label stays the tooltip source), text-only
    /// ignores a configured icon, and a tool without an icon falls back to
    /// its label.
    #[test]
    fn toolbar_tools_render_art_provider_icons_and_display_modes() {
        use gtk::prelude::*;

        let mut backend = backend();
        let items = vec![
            ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New").with_icon(IconRole::New)),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(2), "Open")
                    .with_icon(IconRole::Open)
                    .with_display(ToolDisplay::IconOnly),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(3), "Save")
                    .with_icon(IconRole::Save)
                    .with_display(ToolDisplay::TextOnly),
            ),
            ToolbarItem::tool(ToolId(4), "Plain"),
        ];
        let id = create_toolbar(&mut backend, 53, items, ToolbarOrientation::Horizontal);
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let children = toolbar_children(toolbar);
        let buttons: Vec<&gtk::ToggleButton> = children
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::ToggleButton>())
            .collect();
        assert_eq!(buttons.len(), 4);

        // IconAndText: a row holding the image and the label.
        let row = buttons[0]
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .expect("icon-and-text composes a row");
        let mut row_children = Vec::new();
        let mut child = row.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            row_children.push(widget);
        }
        assert!(
            row_children
                .first()
                .is_some_and(|widget| widget.is::<gtk::Image>()),
            "the art-provider image leads the row"
        );
        let label = row_children
            .get(1)
            .and_then(|widget| widget.downcast_ref::<gtk::Label>())
            .expect("the label follows the image");
        assert_eq!(label.text(), "New");

        // IconOnly: the bare image; the label stays the tooltip source.
        let image = buttons[1]
            .child()
            .and_then(|child| child.downcast::<gtk::Image>().ok())
            .expect("icon-only shows the image");
        assert!(
            image.paintable().is_some() || image.icon_name().is_some(),
            "the desktop icon or raster is attached"
        );
        assert_eq!(buttons[1].tooltip_text().as_deref(), Some("Open"));

        // TextOnly ignores a configured icon; a tool without one falls back
        // to its label.
        for button in [buttons[2], buttons[3]] {
            assert!(
                button.child().is_some_and(|child| child.is::<gtk::Label>()),
                "text-only tools render their label"
            );
        }
        assert_eq!(buttons[2].tooltip_text(), None);
    }

    /// Regression test for #91: `IconRole::Preferences` must paint a visible
    /// gear glyph at comparable ink weight to `IconRole::Refresh` (never a
    /// faint `image-missing` placeholder), and must fall back to the built-in
    /// art-provider gear when the icon theme lacks the role.
    #[test]
    fn preferences_toolbar_icon_matches_refresh_ink_and_falls_back_to_gear() {
        use gtk::prelude::*;

        let mut backend = backend();
        let win_id = WidgetId(9100);
        let mut win_spec = WidgetSpec::new(win_id, WidgetKind::Window);
        win_spec.text = Some("Icon Test".to_owned());
        win_spec.size = Some((320, 120));
        backend.create_widget(&win_spec).unwrap();
        let items = vec![
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(1), "Refresh")
                    .with_icon(IconRole::Refresh)
                    .with_display(ToolDisplay::IconOnly),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(2), "Settings")
                    .with_icon(IconRole::Preferences)
                    .with_display(ToolDisplay::IconOnly),
            ),
        ];
        let tb_id = create_toolbar(&mut backend, 9101, items, ToolbarOrientation::Horizontal);
        let NativeWidget::Window(window) = backend.widgets.get(&win_id).unwrap() else {
            panic!("expected window");
        };
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&tb_id).unwrap() else {
            panic!("expected toolbar");
        };
        window.set_child(Some(&toolbar.root));
        window.present();
        let ctx = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            ctx.iteration(false);
            if toolbar.root.width() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // Give icon paintables a few extra idle cycles to settle before snapshotting.
        for _ in 0..10 {
            ctx.iteration(false);
        }

        let children = toolbar_children(toolbar);
        let buttons: Vec<&gtk::ToggleButton> = children
            .iter()
            .filter_map(|w| w.downcast_ref::<gtk::ToggleButton>())
            .collect();
        assert_eq!(buttons.len(), 2);

        let refresh_img = buttons[0]
            .child()
            .and_then(|c| c.downcast::<gtk::Image>().ok())
            .expect("refresh icon image");
        let prefs_img = buttons[1]
            .child()
            .and_then(|c| c.downcast::<gtk::Image>().ok())
            .expect("preferences icon image");

        if let Some(name) = prefs_img.icon_name() {
            assert_ne!(name, "image-missing");
            assert_ne!(name, "image-missing-symbolic");
            assert_eq!(
                name, "emblem-system-symbolic",
                "expected gear icon on Adwaita/freedesktop theme, got {name}"
            );
        }

        let ink_alpha_sum = |img: &gtk::Image| -> (usize, u64) {
            let (w, h, rgba) =
                capture_gtk_widget_rgba(img.upcast_ref::<gtk::Widget>()).expect("capture icon");
            assert!(w > 0 && h > 0);
            let mut opaque_pixels = 0usize;
            let mut alpha_sum = 0u64;
            for px in rgba.chunks_exact(4) {
                let a = u64::from(px[3]);
                if a > 32 {
                    opaque_pixels += 1;
                }
                alpha_sum += a;
            }
            (opaque_pixels, alpha_sum)
        };

        let (refresh_px, refresh_alpha) = ink_alpha_sum(&refresh_img);
        let (prefs_px, prefs_alpha) = ink_alpha_sum(&prefs_img);
        eprintln!(
            "#91 ink check: refresh=({refresh_px} px, alpha={refresh_alpha}) prefs=({prefs_px} px, alpha={prefs_alpha})"
        );
        assert!(refresh_px > 20, "refresh icon should have visible ink");
        assert!(
            prefs_px >= refresh_px / 2 && prefs_alpha >= refresh_alpha / 2,
            "preferences icon too faint vs refresh: prefs=({prefs_px}, {prefs_alpha}) refresh=({refresh_px}, {refresh_alpha})"
        );

        // Missing-theme lookup must reject missing names and `image-missing`.
        let empty_theme = gtk::IconTheme::new();
        empty_theme.set_search_path(&[]);
        empty_theme.set_theme_name(Some("does-not-exist-ng-test"));
        assert!(!theme_has_usable_icon(&empty_theme, "preferences-system-symbolic", 16));
        assert!(!theme_has_usable_icon(&empty_theme, "image-missing", 16));
        assert!(!theme_has_usable_icon(&empty_theme, "image-missing-symbolic", 16));
        assert!(!theme_has_usable_icon(&empty_theme, "definitely-missing-ng-icon", 16));

        // When no usable theme is available, `toolbar_icon_image_for_theme`
        // must paint the built-in art-provider gear raster.
        let fallback_img =
            toolbar_icon_image_for_theme(IconRole::Preferences, ThemeMode::Light, None)
                .expect("fallback gear image");
        assert!(
            fallback_img.icon_name().is_none(),
            "no-theme fallback should use portable paintable, not icon name"
        );
        assert!(fallback_img.paintable().is_some());
        let (fb_px, fb_alpha) = {
            buttons[1].set_child(Some(&fallback_img));
            let fb_deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
            while std::time::Instant::now() < fb_deadline {
                ctx.iteration(false);
                if fallback_img.width() > 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            for _ in 0..10 {
                ctx.iteration(false);
            }
            eprintln!(
                "#91 fallback size={}x{} paintable={:?}",
                fallback_img.width(),
                fallback_img.height(),
                fallback_img.paintable().map(|p| (p.intrinsic_width(), p.intrinsic_height()))
            );
            ink_alpha_sum(&fallback_img)
        };
        eprintln!("#91 fallback gear ink check: ({fb_px} px, alpha={fb_alpha})");
        assert!(
            fb_px >= refresh_px / 2 && fb_alpha >= refresh_alpha / 2,
            "fallback gear too faint vs refresh: fallback=({fb_px}, {fb_alpha}) refresh=({refresh_px}, {refresh_alpha})"
        );

        // `native_stock_icon` must also resolve `IconRole::Preferences` cleanly.
        let native_prefs = backend
            .native_stock_icon(IconRole::Preferences, IconSize::Large)
            .expect("native Preferences icon");
        assert_eq!(native_prefs.source, IconSource::Native);
        assert!(native_prefs.has_visible_pixels());

        window.close();
    }

    #[test]
    fn toolbar_dropdown_tools_render_arrow_indicator_b1751() {
        use gtk::prelude::*;

        let mut backend = backend();
        let items = vec![
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(1), "Layout")
                    .with_icon(IconRole::Preferences)
                    .with_dropdown(),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(2), "Filter")
                    .with_display(ToolDisplay::TextOnly)
                    .with_dropdown(),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(3), "More")
                    .with_icon(IconRole::Open)
                    .with_display(ToolDisplay::IconOnly)
                    .with_dropdown(),
            ),
        ];
        let id = create_toolbar(&mut backend, 54, items, ToolbarOrientation::Horizontal);
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let children = toolbar_children(toolbar);
        let buttons: Vec<&gtk::ToggleButton> = children
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::ToggleButton>())
            .collect();
        assert_eq!(buttons.len(), 3);

        for (button, expected_count) in [(buttons[0], 3), (buttons[1], 2), (buttons[2], 2)] {
            let row = button
                .child()
                .and_then(|child| child.downcast::<gtk::Box>().ok())
                .expect("dropdown tool composes a horizontal box");
            let mut row_children = Vec::new();
            let mut child = row.first_child();
            while let Some(widget) = child {
                child = widget.next_sibling();
                row_children.push(widget);
            }
            assert_eq!(
                row_children.len(),
                expected_count,
                "dropdown tool must keep its trailing indicator"
            );
            assert!(
                row_children
                    .last()
                    .is_some_and(|widget| widget.has_css_class("dropdown-arrow")),
                "dropdown tool must tag its trailing arrow indicator"
            );
        }
    }

    /// Runtime evidence: the native tier resolves the
    /// freedesktop names through the active icon theme for both DPI
    /// variants; every served raster is non-empty at the requested edge, and
    /// roles the installed theme cannot serve stay typed
    /// `UnsupportedCapability` errors instead of fabricated art.
    #[test]
    fn native_stock_icons_resolve_through_the_icon_theme() {
        let backend = backend();

        // Names every freedesktop theme ships; the lane must serve these
        // natively (the rest of the role set is theme-dependent).
        let canonical = [
            IconRole::Information,
            IconRole::Warning,
            IconRole::Error,
            IconRole::Folder,
            IconRole::NavigateBack,
            IconRole::NavigateForward,
        ];
        for role in canonical {
            let icon = backend
                .native_stock_icon(role, IconSize::Large)
                .unwrap_or_else(|err| panic!("{role:?}: {err:?}"));
            assert_eq!(icon.source, IconSource::Native);
            assert_eq!(icon.role, role);
            assert_eq!(
                (icon.width, icon.height),
                (IconSize::Large.pixels(), IconSize::Large.pixels())
            );
            assert!(
                icon.has_visible_pixels(),
                "{role:?} decoded to an empty raster"
            );
        }

        // The full role set must degrade cleanly: a valid raster or the
        // typed capability error — never a panic, an empty raster, or
        // fabricated art.
        let mut resolved = 0usize;
        let mut refused = 0usize;
        for role in IconRole::ALL {
            for size in IconSize::ALL {
                match backend.native_stock_icon(role, size) {
                    Ok(icon) => {
                        resolved += 1;
                        assert_eq!(icon.source, IconSource::Native);
                        assert_eq!((icon.width, icon.height), (size.pixels(), size.pixels()));
                        assert!(
                            icon.has_visible_pixels(),
                            "{role:?}/{size:?} decoded to an empty raster"
                        );
                    }
                    Err(GuiError::UnsupportedCapability(_)) => refused += 1,
                    Err(other) => panic!("{role:?}/{size:?}: unexpected error {other:?}"),
                }
            }
        }
        eprintln!(
            "GTK native tier: {resolved} resolved, {refused} typed refusals over {} role-size probes",
            IconRole::ALL.len() * IconSize::ALL.len()
        );
    }

    /// Every tool button carries hover tracking (enter/leave) and a
    /// button-3 context gesture, and the emitters queue the normalized events
    /// the Win32 lane's hot-item/context bridges also produce.
    #[test]
    fn toolbar_tools_report_hover_and_context() {
        use gtk::gio::prelude::ListModelExt;
        use gtk::prelude::*;

        let mut backend = backend();
        let items = vec![
            ToolbarItem::tool(ToolId(1), "Run"),
            ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Toggle").with_checkable()),
        ];
        let id = create_toolbar(&mut backend, 52, items, ToolbarOrientation::Horizontal);
        let NativeWidget::Toolbar(toolbar) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        let children = toolbar_children(toolbar);
        let buttons: Vec<&gtk::ToggleButton> = children
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::ToggleButton>())
            .collect();
        assert_eq!(buttons.len(), 2);
        for button in &buttons {
            let controllers = button.observe_controllers();
            let mut has_motion = false;
            let mut has_context = false;
            for index in 0..controllers.n_items() {
                let Some(object) = controllers.item(index) else {
                    continue;
                };
                if object
                    .downcast_ref::<gtk::EventControllerMotion>()
                    .is_some()
                {
                    has_motion = true;
                }
                if let Some(click) = object.downcast_ref::<gtk::GestureClick>() {
                    has_context |= click.button() == 3;
                }
            }
            assert!(has_motion, "tool buttons track pointer enter/leave");
            assert!(has_context, "tool buttons carry a right-click gesture");
        }

        emit_tool_hover(&backend.events, id, Some(ToolId(1)));
        emit_tool_hover(&backend.events, id, None);
        emit_tool_context(&backend.events, id, ToolId(2));
        let queue: Vec<UiEvent> = backend.events.borrow().iter().cloned().collect();
        assert!(matches!(
            queue.get(queue.len() - 3),
            Some(UiEvent::ToolHovered { tool_id, .. }) if tool_id.is_some_and(|tool| tool.0 == 1)
        ));
        assert!(matches!(
            queue.get(queue.len() - 2),
            Some(UiEvent::ToolHovered { tool_id: None, .. })
        ));
        assert!(matches!(
            queue.last(),
            Some(UiEvent::ToolContext { tool_id, .. }) if tool_id.0 == 2
        ));
    }

    /// Rebuilds keep the orientation, vertical switching restyles the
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
            .filter_map(|widget| widget.downcast_ref::<gtk::ToggleButton>())
            .map(|button| toolbar_button_label(button).unwrap_or_default())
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

    #[cfg(feature = "widgets-containers")]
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

    #[cfg(feature = "widgets-containers")]
    #[test]
    fn split_position_maps_the_percentage_onto_the_extent() {
        assert_eq!(split_position(30, 600), 180);
        assert_eq!(split_position(0, 860), 0);
        assert_eq!(split_position(100, 860), 860);
        assert_eq!(split_position(50, 1), 0);
        assert_eq!(split_position(100, 1_000_000), 1_000_000);
    }

    #[cfg(feature = "widgets-containers")]
    #[test]
    fn clamp_split_position_keeps_both_child_minimums() {
        // 72% of 870 is 626, which would leave the end pane only 244 px; the
        // inspector minimum of 260 must win, without pinning the sash to the
        // far edge.
        assert_eq!(clamp_split_position(626, 870, 0, 260), 610);
        assert_eq!(clamp_split_position(869, 870, 0, 260), 610);
        assert_eq!(clamp_split_position(0, 870, 500, 260), 500);
        assert_eq!(clamp_split_position(2000, 870, 0, 260), 610);
        assert_eq!(clamp_split_position(72, 100, 0, 0), 72);
        assert_eq!(clamp_split_position(0, 0, 10, 10), 0);
    }

    /// A start-child minimum almost as wide as the first allocation must not
    /// leave the end pane collapsed after the window settles at its real size.
    #[cfg(feature = "widgets-containers")]
    #[test]
    fn split_pane_end_pane_stays_open_after_a_late_resize() {
        let mut backend = backend();
        let window = create(&mut backend, 70, WidgetKind::Window, Some("Split"));
        backend.set_size(window, 200, 320).unwrap();
        let mut spec = WidgetSpec::new(WidgetId(71), WidgetKind::SplitPane);
        spec.split_ratio = Some(72);
        backend.create_widget(&spec).unwrap();
        let split = spec.id;
        backend.set_size(split, 200, 320).unwrap();
        let first = create(&mut backend, 72, WidgetKind::Label, Some("Left"));
        let second = create(&mut backend, 73, WidgetKind::Label, Some("Inspector"));
        backend.set_min_size(second, 260, 0).unwrap();
        backend.add_child(window, split).unwrap();
        backend.add_child(split, first).unwrap();
        backend.add_child(split, second).unwrap();
        backend.show(window).unwrap();
        let _ = pump_until(&mut backend, |backend| {
            matches!(
                backend.widgets.get(&split),
                Some(NativeWidget::SplitPane(paned)) if paned.width() > 0
            )
        });
        backend.set_size(window, 900, 320).unwrap();
        backend.set_size(split, 900, 320).unwrap();
        let landed = pump_until(&mut backend, |backend| {
            matches!(
                backend.widgets.get(&split),
                Some(NativeWidget::SplitPane(paned))
                    if paned.width() >= 800
                        && paned.position() <= paned.width() - 260
                        && paned.position() >= paned.width() / 2
            )
        });
        let NativeWidget::SplitPane(paned) = backend.widgets.get(&split).unwrap() else {
            panic!()
        };
        assert!(
            landed,
            "the end pane stays at least 260 px after resize (width {}, position {})",
            paned.width(),
            paned.position()
        );
        assert!(
            paned.width() - paned.position() >= 250,
            "inspector width {} is collapsed",
            paned.width() - paned.position()
        );
    }

    /// `split_ratio` is the portable 0..=100 percentage. The GTK lane
    /// used to apply it as a raw pixel offset, so an unset ratio opened the
    /// divider at 50 px and collapsed the first pane; the ratio must land as
    /// a share of the paned's real allocation instead.
    #[cfg(feature = "widgets-containers")]
    #[test]
    fn split_pane_ratio_lands_at_a_percentage_of_the_allocation() {
        let mut backend = backend();
        let window = create(&mut backend, 62, WidgetKind::Window, Some("Split"));
        backend.set_size(window, 600, 320).unwrap();
        let mut spec = WidgetSpec::new(WidgetId(63), WidgetKind::SplitPane);
        spec.split_ratio = Some(30);
        backend.create_widget(&spec).unwrap();
        let split = spec.id;
        backend.set_size(split, 600, 320).unwrap();
        let first = create(&mut backend, 64, WidgetKind::Label, Some("Left"));
        let second = create(&mut backend, 65, WidgetKind::Label, Some("Right"));
        backend.add_child(window, split).unwrap();
        backend.add_child(split, first).unwrap();
        backend.add_child(split, second).unwrap();
        backend.show(window).unwrap();

        let landed = pump_until(&mut backend, |backend| {
            matches!(
                backend.widgets.get(&split),
                Some(NativeWidget::SplitPane(paned))
                    if paned.width() >= 300
                        && (paned.position() - split_position(30, paned.width())).abs() <= 2
            )
        });
        let NativeWidget::SplitPane(paned) = backend.widgets.get(&split).unwrap() else {
            panic!()
        };
        assert!(
            landed,
            "the divider lands at 30% of the paned allocation (width {}, position {})",
            paned.width(),
            paned.position()
        );
        assert!(
            paned.width() >= 300,
            "the smoke window keeps its default width (got {})",
            paned.width()
        );
        let expected = split_position(30, paned.width());
        assert!(
            (paned.position() - expected).abs() <= 2,
            "the divider lands at 30% of {} px (expected {expected} px, got {} px)",
            paned.width(),
            paned.position()
        );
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
    #[cfg(feature = "widgets-choice")]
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

    /// Checkboxes expose a toggle action for assistive technology; invoking
    /// it flips the box and reports `Toggled` like a click would.
    #[test]
    #[cfg(feature = "widgets-choice")]
    fn checkbox_accessible_toggle_action_flips_the_box() {
        let mut backend = backend();
        let id = create(&mut backend, 41, WidgetKind::Checkbox, Some("Notify"));
        let NativeWidget::Checkbox(check) = backend.widgets.get(&id).unwrap() else {
            panic!()
        };
        assert!(!check.is_active());
        check
            .activate_action(CHECKBOX_ACCESSIBLE_ACTION, None)
            .expect("checkbox exposes its accessible toggle action");
        assert!(check.is_active());
        assert!(events(&mut backend).iter().any(|event| matches!(
            event, UiEvent::Toggled { widget_id, checked } if *widget_id == id && *checked
        )));
    }

    /// Sliders expose increment/decrement actions that step by the slider's
    /// step and stay inside its range.
    #[test]
    #[cfg(feature = "widgets-range")]
    fn slider_accessible_step_actions_move_by_one_step() {
        let mut backend = backend();
        let mut spec = WidgetSpec::new(WidgetId(42), WidgetKind::Slider);
        spec.range = Some((0, 20));
        spec.step = Some(5);
        spec.value = Some(10);
        backend.create_widget(&spec).unwrap();
        let NativeWidget::Slider(slider) = backend.widgets.get(&spec.id).unwrap() else {
            panic!()
        };
        let [increment, decrement] = SLIDER_ACCESSIBLE_ACTIONS;
        slider.activate_action(increment, None).unwrap();
        assert_eq!(slider.value(), 15.0);
        slider.activate_action(increment, None).unwrap();
        slider.activate_action(increment, None).unwrap();
        assert_eq!(slider.value(), 20.0);
        slider.activate_action(decrement, None).unwrap();
        assert_eq!(slider.value(), 15.0);
        assert!(events(&mut backend).iter().any(|event| matches!(
            event, UiEvent::ValueChanged { widget_id, value } if *widget_id == spec.id && *value == 15
        )));
    }

    /// A list row announces its non-empty cells; GTK does not name rows from
    /// their content on its own.
    #[test]
    fn list_row_accessible_name_joins_non_empty_cells() {
        let cells = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(list_row_accessible_name(&cells(&["Team"])), "Team");
        assert_eq!(
            list_row_accessible_name(&cells(&["report.pdf", " ", "12 KB"])),
            "report.pdf, 12 KB"
        );
        assert_eq!(list_row_accessible_name(&[]), "");
    }

    /// An application-set accessible name outlives caption and icon rebuilds,
    /// which reset GTK's caption relation.
    #[test]
    fn button_accessible_name_survives_caption_and_icon_rebuilds() {
        let mut backend = backend();
        let id = create(&mut backend, 43, WidgetKind::Button, Some("Save"));
        backend.set_accessible_name(id, "Save document").unwrap();
        backend.set_icon(id, Some(IconRole::Save)).unwrap();
        backend.set_text(id, "Save now").unwrap();
        assert_eq!(
            backend.accessible_names.get(&id).map(String::as_str),
            Some("Save document")
        );
        backend.remove(id).unwrap();
        assert!(!backend.accessible_names.contains_key(&id));
    }

    /// The backend seeds a program name so the AT-SPI application node is not
    /// unnamed.
    #[test]
    fn backend_seeds_a_program_name() {
        let _backend = backend();
        assert!(gtk::glib::prgname().is_some_and(|name| !name.is_empty()));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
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

    /// Dogfooding: replacing a ComboBox's options swaps the
    /// DropDown model silently and keeps an in-range selection.
    #[test]
    fn native_window_handle_reports_the_realized_x11_window() {
        use native_gui_core::window_handle::NativeWindowHandle;
        let mut backend = backend();
        create(&mut backend, 160, WidgetKind::Window, Some("handles"));
        // Not realized yet: an error, never a placeholder.
        assert!(backend.native_window_handle(WidgetId(160)).is_err());
        Backend::show(&mut backend, WidgetId(160)).expect("show");
        assert!(pump_until(&mut backend, |b| b
            .native_window_handle(WidgetId(160))
            .is_ok()));
        match backend.native_window_handle(WidgetId(160)) {
            Ok(NativeWindowHandle::X11 { window, display }) => {
                assert_ne!(window, 0);
                assert_ne!(display, 0);
            }
            Ok(NativeWindowHandle::Wayland { surface, display }) => {
                assert_ne!(surface, 0);
                assert_ne!(display, 0);
            }
            other => panic!("unexpected handle: {other:?}"),
        }
        assert!(matches!(
            backend.native_window_handle(WidgetId(999)),
            Err(GuiError::WidgetNotFound(999))
        ));
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn combo_box_items_replace_the_model_silently() {
        use gtk::prelude::*;

        let mut backend = backend();
        let mut spec = WidgetSpec::new(WidgetId(150), WidgetKind::ComboBox);
        spec.text = Some("A|B|C".to_owned());
        backend.create_widget(&spec).unwrap();
        let combo = WidgetId(150);
        backend.set_selected_index(combo, 2).unwrap();
        let _ = events(&mut backend);

        backend
            .set_combo_box_items(combo, &["W".into(), "X".into(), "Y".into(), "Z".into()])
            .unwrap();
        let NativeWidget::ComboBox(drop_down) = backend.widgets.get(&combo).unwrap() else {
            panic!()
        };
        let model = drop_down.model().expect("model");
        assert_eq!(model.n_items(), 4);
        assert_eq!(drop_down.selected(), 2);
        backend
            .set_combo_box_items(combo, &["only".into()])
            .unwrap();
        let NativeWidget::ComboBox(drop_down) = backend.widgets.get(&combo).unwrap() else {
            panic!()
        };
        assert_eq!(drop_down.selected(), 0);
        let echoes: Vec<UiEvent> = events(&mut backend)
            .into_iter()
            .filter(|event| matches!(event, UiEvent::SelectionChanged { .. }))
            .collect();
        assert!(echoes.is_empty(), "silent replacement; saw {echoes:?}");
    }

    /// `set_text` on single- and multi-line
    /// text controls emits no `TextChanged`, while a native (user) edit
    /// still does.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn programmatic_set_text_is_silent_but_native_edits_report() {
        use gtk::prelude::*;

        let mut backend = backend();
        let input = create(&mut backend, 140, WidgetKind::TextInput, None);
        let area = create(&mut backend, 141, WidgetKind::TextArea, None);
        let _ = events(&mut backend);

        backend.set_text(input, "from app").unwrap();
        backend.set_text(area, "notes from app").unwrap();
        backend.set_text(input, "").unwrap();
        let echoes: Vec<UiEvent> = events(&mut backend)
            .into_iter()
            .filter(|event| matches!(event, UiEvent::TextChanged { .. }))
            .collect();
        assert!(echoes.is_empty(), "no programmatic echo; saw {echoes:?}");

        let NativeWidget::TextArea(view) = backend.widgets.get(&area).unwrap() else {
            panic!()
        };
        view.view.buffer().set_text("user typed");
        assert!(events(&mut backend).iter().any(|event| matches!(
            event,
            UiEvent::TextChanged { widget_id, text } if *widget_id == area && text == "user typed"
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
    fn theme_applies_surface_and_text_tokens_to_gtk_list_nodes() {
        let theme = Theme::dark();
        let css = theme_css(&theme);
        let list_rule = format!(
            "list {{ background-color: {}; color: {}; border-color: {}; padding: {}px; }}",
            rgb(theme.colors.surface),
            rgb(theme.colors.text),
            rgb(theme.colors.border),
            theme.spacing.sm,
        );

        assert!(
            css.contains(&list_rule),
            "GtkListBox uses the `list` CSS node and must receive theme surface/text tokens"
        );
        assert!(
            !css.contains("listbox"),
            "theme CSS must not target the obsolete GtkListBox node name"
        );
    }

    #[test]
    fn theme_applies_tokens_to_gtk_menu_bar_nodes() {
        let theme = Theme::dark();
        let css = theme_css(&theme);
        let selection = format!(
            "rgba({}, {}, {}, 0.45)",
            theme.colors.accent.r, theme.colors.accent.g, theme.colors.accent.b
        );

        assert!(css.contains("menubar, .toolbar {"));
        assert!(css.contains("menubar > item {"));
        assert!(css.contains(&format!(
            "menubar > item:hover, menubar > item.active {{ background-color: {selection}; }}"
        )));
        assert!(
            !css.contains("popovermenubar"),
            "GtkPopoverMenuBar uses the `menubar` CSS node"
        );
    }

    #[test]
    fn theme_pairs_button_text_with_its_surface_and_disables_native_gradient() {
        for theme in [Theme::light(), Theme::dark()] {
            let css = theme_css(&theme);
            assert!(css.contains(&format!(
                "button {{ background-color: {}; background-image: none; color: {}; border-color: {}; padding: {}px; }}",
                rgb(theme.colors.surface),
                rgb(theme.colors.text),
                rgb(theme.colors.border),
                theme.spacing.sm,
            )));
            assert!(css.contains(&format!(
                "button:hover {{ border-color: {}; }}",
                rgb(theme.colors.accent),
            )));
            assert!(css.contains(&format!(
                "button:disabled, button:disabled label {{ color: {}; }}",
                rgb(theme.colors.text_muted),
            )));
        }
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

    /// The `AlertDialog` widget's click path opens the modern
    /// `gtk::AlertDialog` toplevel (the GTK 4.10 replacement for the
    /// deprecated `MessageDialog`).
    #[cfg(feature = "widgets-containers")]
    #[test]
    fn alert_dialog_click_opens_the_modern_dialog_window() {
        let mut backend = backend();
        let window = create(&mut backend, 16, WidgetKind::Window, Some("Alerts"));
        let alert = create(
            &mut backend,
            17,
            WidgetKind::AlertDialog,
            Some("Something happened"),
        );
        backend.add_child(window, alert).unwrap();
        backend.show(window).unwrap();

        let main_window = backend
            .widgets
            .get(&window)
            .expect("window exists")
            .widget()
            .clone();
        let before = gtk::Window::list_toplevels().len();
        backend.activate(alert).unwrap();
        let opened = pump_until(&mut backend, |_| {
            gtk::Window::list_toplevels().len() > before
        });
        assert!(opened, "the alert dialog window should open on click");

        for toplevel in gtk::Window::list_toplevels() {
            if toplevel != main_window {
                if let Ok(dialog) = toplevel.downcast::<gtk::Window>() {
                    dialog.close();
                }
            }
        }
    }

    /// `ComboBox` is a `DropDown` over a `StringList` after the
    /// GTK 4.10 migration. The bridge reports the selection changes the
    /// backend did not write (`SelectionChanged` with the selected text and
    /// index), while `set_selected_index` writes the widget silently - the
    /// programmatic echo behind the interval-combo noise is gone, in
    /// line with the Mock/Win32 recorders.
    #[test]
    #[cfg(feature = "widgets-choice")]
    fn combo_box_selection_reports_through_drop_down() {
        let mut backend = backend();
        let combo = create(
            &mut backend,
            18,
            WidgetKind::ComboBox,
            Some("Alpha|Beta|Gamma"),
        );

        backend.set_selected_index(combo, 2).unwrap();
        assert!(
            events(&mut backend).is_empty(),
            "set_selected_index must not echo SelectionChanged"
        );
        {
            let NativeWidget::ComboBox(native) = backend.widgets.get(&combo).unwrap() else {
                panic!()
            };
            assert_eq!(native.selected(), 2, "the programmatic write lands");
        }

        // The native path (a user pick) still reports.
        {
            let NativeWidget::ComboBox(native) = backend.widgets.get(&combo).unwrap() else {
                panic!()
            };
            native.set_selected(1);
        }
        assert!(events(&mut backend).iter().any(|event| matches!(
            event,
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(text),
                index: Some(1),
            } if *widget_id == combo && text == "Beta"
        )));
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn multi_select_reports_multiple_selection_changed() {
        let mut backend = backend();
        let multi = create(
            &mut backend,
            199,
            WidgetKind::MultiSelect,
            Some("Red|Green|Blue"),
        );

        backend.set_selected_indices(multi, &[0, 2]).unwrap();
        assert!(
            events(&mut backend).is_empty(),
            "programmatic set_selected_indices on MultiSelect must be silent"
        );
        {
            let NativeWidget::MultiSelect(list) = backend.widgets.get(&multi).unwrap() else {
                panic!()
            };
            assert_eq!(list.selected_rows().len(), 2);
            for row in list.selected_rows() {
                assert!(!row.is_focusable(), "MultiSelect rows must not steal focus");
            }
        }
    }

    /// The GTK lane's programmatic writes match the silent Mock/Win32
    /// recorders - `set_selected_indices` (multi-selection lists),
    /// `set_checked` (checkbox and radio, including the sibling a radio
    /// switch deactivates) write native state without echoing
    /// `MultiSelectionChanged`/`Toggled`. The native paths the bridges were
    /// built for still report (`checkbox_signal_emits_toggled`, the combo
    /// test above).
    #[cfg(any(feature = "widgets-data", feature = "widgets-choice"))]
    #[test]
    fn programmatic_writes_stay_silent() {
        let mut backend = backend();
        #[cfg(feature = "widgets-data")]
        {
            let list = create(&mut backend, 71, WidgetKind::DataList, None);
            backend
                .set_data_list_items(
                    list,
                    &["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()],
                )
                .unwrap();

            // Multi-selection: the mode switch plus the native selects stay
            // silent (the focus gate covers the row events).
            backend.set_selected_indices(list, &[0, 2]).unwrap();
            assert!(
                events(&mut backend).is_empty(),
                "set_selected_indices must not echo MultiSelectionChanged"
            );
            {
                let NativeWidget::DataList(native) = backend.widgets.get(&list).unwrap() else {
                    panic!()
                };
                assert_eq!(native.list.selection_mode(), gtk::SelectionMode::Multiple);
                let selected: Vec<i32> = native
                    .list
                    .selected_rows()
                    .iter()
                    .map(|row| row.index())
                    .collect();
                assert_eq!(selected, vec![0, 2], "the programmatic write lands");
            }
        }

        #[cfg(feature = "widgets-choice")]
        {
            use gtk::prelude::*;

            let window = create(&mut backend, 70, WidgetKind::Window, None);
            // Checkbox: the programmatic write is silent.
            let check = create(&mut backend, 72, WidgetKind::Checkbox, Some("Check"));
            backend.set_checked(check, true).unwrap();
            assert!(
                events(&mut backend).is_empty(),
                "set_checked must not echo Toggled"
            );
            {
                let NativeWidget::Checkbox(native) = backend.widgets.get(&check).unwrap() else {
                    panic!()
                };
                assert!(native.is_active(), "the programmatic write lands");
            }

            // Radio pair: switching the group's checked member deactivates the
            // sibling as part of the same programmatic write - still silent.
            let first = create(&mut backend, 73, WidgetKind::RadioButton, Some("First"));
            let second = create(&mut backend, 74, WidgetKind::RadioButton, Some("Second"));
            backend.add_child(window, first).unwrap();
            backend.add_child(window, second).unwrap();
            backend.set_checked(first, true).unwrap();
            assert!(
                events(&mut backend).is_empty(),
                "the radio switch must not echo Toggled"
            );
            backend.set_checked(second, true).unwrap();
            assert!(
                events(&mut backend).is_empty(),
                "the deactivated sibling must not echo Toggled either"
            );
            {
                let NativeWidget::RadioButton(native) = backend.widgets.get(&first).unwrap() else {
                    panic!()
                };
                assert!(!native.is_active(), "the sibling switch lands");
            }
        }
    }

    /// The container gap maps to the GTK box spacing and the padding
    /// lands as a per-widget CSS rule on the same box; `SplitPane` keeps its
    /// ratio semantics and refuses both.
    #[test]
    fn container_gap_and_padding_reach_the_gtk_box() {
        let mut backend = backend();
        let container = create(&mut backend, 60, WidgetKind::Container, None);

        backend.set_container_gap(container, 12).unwrap();
        {
            let NativeWidget::Container(native) = backend.widgets.get(&container).unwrap() else {
                panic!()
            };
            assert_eq!(native.content.spacing(), 12);
        }

        backend.set_container_padding(container, 7).unwrap();
        {
            let NativeWidget::Container(native) = backend.widgets.get(&container).unwrap() else {
                panic!()
            };
            assert!(
                native.content.has_css_class("native-gui-pad-60"),
                "the padding rule is attached to the container box"
            );
        }

        #[cfg(feature = "widgets-containers")]
        {
            let split = create(&mut backend, 61, WidgetKind::SplitPane, None);
            assert!(matches!(
                backend.set_container_gap(split, 4),
                Err(GuiError::UnsupportedWidget("set_container_gap"))
            ));
            assert!(matches!(
                backend.set_container_padding(split, 4),
                Err(GuiError::UnsupportedWidget("set_container_padding"))
            ));
        }
    }

    /// `show_confirm_dialog` maps the modern `gtk::AlertDialog`'s
    /// button responses back to `DialogResponse` — the Yes button is the
    /// first one, so its response id (0) confirms.
    #[test]
    fn confirm_dialog_maps_alert_dialog_responses() {
        fn collect_buttons(widget: &gtk::Widget, found: &mut Vec<gtk::Button>) {
            if let Ok(button) = widget.clone().downcast::<gtk::Button>() {
                found.push(button);
            }
            let mut child = widget.first_child();
            while let Some(next) = child {
                collect_buttons(&next, found);
                child = next.next_sibling();
            }
        }

        let mut backend = backend();
        let window = create(&mut backend, 19, WidgetKind::Window, Some("Confirm"));
        backend.show(window).unwrap();

        let main_window = backend
            .widgets
            .get(&window)
            .expect("window exists")
            .widget()
            .clone();
        let before = gtk::Window::list_toplevels().len();
        backend
            .show_confirm_dialog(7, "Delete?", "This moves the file to the trash.")
            .unwrap();
        assert!(
            pump_until(&mut backend, |_| {
                gtk::Window::list_toplevels().len() > before
            }),
            "the confirm dialog should open"
        );

        let dialog = gtk::Window::list_toplevels()
            .into_iter()
            .find(|widget| widget != &main_window)
            .expect("the confirm dialog is a toplevel");
        let mut buttons = Vec::new();
        collect_buttons(&dialog, &mut buttons);
        let yes = buttons
            .iter()
            .find(|button| button.label().map(|label| label == "Yes").unwrap_or(false))
            .expect("the confirm dialog offers a Yes button")
            .clone();

        yes.emit_clicked();
        assert!(pumped_events(&mut backend).iter().any(|event| matches!(
            event,
            UiEvent::DialogResponse {
                token: 7,
                confirmed: true,
            }
        )));
    }

    /// Regression: the attached menu bar must expose the submenus and
    /// items added after `create_menu`. The bar used to be built from a
    /// private empty model while `add_submenu` appended to the menu's own
    /// `items`, so every GTK menu bar (`gui_paint`, `gui_notepad`,
    /// `gui_file_manager`, `gui_menu_example`) rendered with no entries.
    #[test]
    fn menu_bar_model_carries_submenus_and_items_added_later() {
        use gtk::gio::prelude::*;
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 70, WidgetKind::Window, Some("Menus"));
        backend.show(window).unwrap();

        let menu = MenuId(8);
        let file = MenuId(9);
        backend.create_menu(menu).unwrap();
        backend
            .add_submenu(menu, file, MenuItemId(80), "&File")
            .unwrap();
        backend
            .create_menu_item(file, MenuItemId(81), "New", Some("Ctrl+N"))
            .unwrap();
        backend.attach_menu_to_window(window, menu).unwrap();

        let NativeWidget::Window(native) = backend.widgets.get(&window).unwrap() else {
            panic!()
        };
        let host = native
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .expect("the window hosts a multi-child box");
        let menu_bar = host
            .first_child()
            .and_then(|child| child.downcast::<gtk::PopoverMenuBar>().ok())
            .expect("the attached bar sits at the top of the window host");

        // The bar reads the menu's live model: the File submenu added after
        // `create_menu` is present, and it links the submenu model the item
        // landed in.
        let model = menu_bar.menu_model().expect("the bar keeps its model");
        assert_eq!(model.n_items(), 1, "the bar model carries the File submenu");
        let file_model = model
            .item_link(0, gtk::gio::MENU_LINK_SUBMENU)
            .expect("the File entry links its submenu model");
        assert_eq!(
            file_model.n_items(),
            1,
            "the File submenu carries the item added later"
        );
        let label = file_model
            .item_attribute_value(0, gtk::gio::MENU_ATTRIBUTE_LABEL, None)
            .and_then(|value| value.get::<String>())
            .expect("the item keeps its label");
        assert_eq!(label, "New");
    }

    /// The dynamic-menu mapping updates the live
    /// `gio::Menu` model in place - relabel keeps the position and the row's
    /// action, insert lands at the requested index (past the end appends),
    /// remove drops the row and its action, and `remove_submenu` detaches a
    /// subtree (rows and actions) from its parent slot.
    #[test]
    fn dynamic_menu_items_update_the_gio_models() {
        use gtk::gio::prelude::*;

        let mut backend = backend();
        let menu = MenuId(10);
        backend.create_menu(menu).unwrap();
        backend
            .create_menu_item(menu, MenuItemId(90), "New", Some("Ctrl+N"))
            .unwrap();
        backend
            .create_menu_item(menu, MenuItemId(91), "Open", None)
            .unwrap();

        let labels = |backend: &GtkBackend| -> Vec<String> {
            let menus = backend.menus.borrow();
            let menu = menus.get(&menu).expect("the menu exists");
            let result = (0..menu.items.n_items())
                .map(|index| {
                    menu.items
                        .item_attribute_value(index, gtk::gio::MENU_ATTRIBUTE_LABEL, None)
                        .and_then(|value| value.get::<String>())
                        .expect("every row keeps its label")
                })
                .collect();
            drop(menus);
            result
        };
        assert_eq!(labels(&backend), vec!["New".to_owned(), "Open".to_owned()]);

        // Relabel in place: the slot and the row's action survive.
        backend
            .set_menu_item_text(MenuItemId(90), "New Document")
            .unwrap();
        assert_eq!(
            labels(&backend),
            vec!["New Document".to_owned(), "Open".to_owned()]
        );
        assert!(
            backend.app.lookup_action("menu_10_90").is_some(),
            "the relabel keeps the row's action"
        );

        // Insert in the middle; an index past the end appends.
        backend
            .insert_menu_item(menu, MenuItemId(92), 1, "Open Recent", None)
            .unwrap();
        assert_eq!(
            labels(&backend),
            vec![
                "New Document".to_owned(),
                "Open Recent".to_owned(),
                "Open".to_owned()
            ]
        );
        backend
            .insert_menu_item(menu, MenuItemId(93), 99, "Quit", Some("Ctrl+Q"))
            .unwrap();
        assert_eq!(
            labels(&backend).len(),
            4,
            "a stale index appends: {:?}",
            labels(&backend)
        );

        // Remove drops the row and its action.
        backend.remove_menu_item(MenuItemId(93)).unwrap();
        assert_eq!(labels(&backend).len(), 3);
        assert!(
            backend.app.lookup_action("menu_10_93").is_none(),
            "the removed row's action is gone"
        );

        // Unknown ids and menus are typed backend errors.
        assert!(matches!(
            backend.set_menu_item_text(MenuItemId(999), "x"),
            Err(GuiError::Backend(_))
        ));
        assert!(matches!(
            backend.remove_menu_item(MenuItemId(999)),
            Err(GuiError::Backend(_))
        ));
        assert!(matches!(
            backend.insert_menu_item(MenuId(999), MenuItemId(94), 0, "x", None),
            Err(GuiError::Backend(_))
        ));

        // Submenu detach: the Recent subtree leaves the model and its
        // actions leave the application; a second detach is refused.
        let recent = MenuId(11);
        backend
            .add_submenu(menu, recent, MenuItemId(95), "Recent")
            .unwrap();
        backend
            .create_menu_item(recent, MenuItemId(96), "a.txt", None)
            .unwrap();
        assert!(backend.app.lookup_action("menu_11_96").is_some());
        backend.remove_submenu(recent).unwrap();
        assert!(
            !backend.menus.borrow().contains_key(&recent),
            "the detached submenu leaves the menu map"
        );
        assert!(
            backend.app.lookup_action("menu_11_96").is_none(),
            "the subtree's actions are dropped with it"
        );
        assert_eq!(
            labels(&backend).len(),
            3,
            "the parent returns to its own rows: {:?}",
            labels(&backend)
        );
        assert!(matches!(
            backend.remove_submenu(recent),
            Err(GuiError::Backend(_))
        ));
        assert!(matches!(
            backend.remove_submenu(menu),
            Err(GuiError::Backend(_))
        ));
    }

    /// X11/XTest entry points for the real-keyboard smoke below.
    /// Declared inside the test module so the library keeps no link-time X11
    /// dependency; the GTK CI cell installs `libxtst-dev` for this test.
    #[cfg(feature = "widgets-text")]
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
    #[cfg(feature = "widgets-text")]
    const XK_CONTROL_L: u64 = 0xffe3;

    /// The X11 window behind a mapped GTK window, or `None` when GDK runs on
    /// another backend (Wayland has no XTest): the smoke skips there.
    #[cfg(feature = "widgets-text")]
    fn x11_window(window: &gtk::ApplicationWindow) -> Option<u64> {
        let surface = window.surface()?;
        let x11 = surface.downcast::<gdk4_x11::X11Surface>().ok()?;
        Some(x11.xid())
    }

    /// Hands the X input focus to the window through XTest's sibling Xlib
    /// call: a bare X server has no window manager to activate the window,
    /// and GTK only moves the focus widget inside an active toplevel.
    #[cfg(feature = "widgets-text")]
    fn claim_x_focus(xwindow: u64) {
        /// `RevertToParent`: focus reverts to the parent when the window
        /// goes away.
        const REVERT_TO_PARENT: i32 = 2;
        /// `CurrentTime`.
        const NOW: u64 = 0;

        // SAFETY: XOpenDisplay(null) only reads $DISPLAY and returns a Display* or null, which is checked before use; XSetInputFocus then targets the XID read from the mapped GTK surface, and XFlush/XCloseDisplay close exactly the connection opened here.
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
    #[cfg(feature = "widgets-text")]
    fn inject_x_stroke(xwindow: u64, modifiers: &[u64], key: char) -> bool {
        /// `RevertToParent`: focus reverts to the parent when the window
        /// goes away.
        const REVERT_TO_PARENT: i32 = 2;
        /// `CurrentTime`.
        const NOW: u64 = 0;

        // SAFETY: XOpenDisplay(null) returns a Display* or null, which is checked before use; every later Xlib/XTest call (XSetInputFocus, XKeysymToKeycode, XTestFakeKeyEvent, XFlush) uses that same connection and XCloseDisplay releases exactly the one opened here.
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
    #[cfg(feature = "widgets-text")]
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

    /// GTK runtime evidence: real X key events reach a mapped
    /// window's focused text input and follow the keyboard ordering contract
    /// (`KeyDown -> Char -> KeyUp`), while a stroke claimed by a menu
    /// accelerator reports `MenuItemSelected` and no widget `KeyDown`/`Char`
    /// and its `KeyUp` still arrives so apps can clear pressed-key state. The
    /// Win32 lane asserts the same contract from synthetic messages; this
    /// smoke drives the X server itself.
    #[test]
    #[cfg(feature = "widgets-text")]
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

    /// A canvas surface the X11/cairo raster pipeline
    /// cannot take is refused with a typed error at both entry points, and a
    /// refusal leaves the previously stored surface in place.
    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn oversized_canvas_surface_is_refused_with_a_typed_error() {
        let mut backend = backend();
        let canvas = create(&mut backend, 80, WidgetKind::Canvas, None);

        // 32767 px is the largest edge cairo rasterizes (probed on the wave
        // host); 32768 is the first refused one.
        let limit = CanvasSurface::from_rgba(32_767, 1, vec![0u8; 32_767 * 4])
            .expect("the shared model accepts the limit surface");
        backend
            .set_canvas_surface(canvas, &limit)
            .expect("the largest rasterizable surface lands");

        let oversized = CanvasSurface::from_rgba(32_768, 1, vec![0u8; 32_768 * 4])
            .expect("the shared model has no raster limit of its own");
        let err = backend
            .set_canvas_surface(canvas, &oversized)
            .expect_err("a surface above the raster limit is refused");
        let GuiError::Backend(message) = err else {
            panic!("expected a typed backend error, got {err:?}")
        };
        assert!(
            message.contains("raster limit"),
            "the message names the raster limit: {message}"
        );
        let stored = backend
            .canvas_surfaces
            .get(&canvas)
            .expect("the canvas keeps its surface cell")
            .borrow()
            .clone();
        assert_eq!(
            stored.as_ref(),
            Some(&limit),
            "the refusal is transactional: the stored surface is unchanged"
        );

        // Creation refuses the same surface before building any state.
        let mut spec = WidgetSpec::new(WidgetId(81), WidgetKind::Canvas);
        spec.canvas_surface = Some(oversized);
        let err = backend
            .create_widget(&spec)
            .expect_err("creation refuses the un-rasterizable surface");
        assert!(matches!(err, GuiError::Backend(_)), "typed: {err:?}");
        assert!(
            !backend.widgets.contains_key(&WidgetId(81)),
            "no widget was registered for the refused spec"
        );
    }

    /// A backend whose `GApplication` failed to register
    /// (a colliding id) reports a typed error for window creation instead of
    /// running the window outside the application; the registering backend
    /// keeps creating windows.
    #[test]
    fn failed_app_registration_reports_a_typed_error() {
        // GTK is process-global: when a parallel test already initialized it,
        // `gtk::init` reports the main-context acquire race. The backend only
        // needs GTK to be initialized at all, so the result is not asserted.
        let _ = gtk::init();
        let id = format!("com.native_gui_rs.tests.dupb{}", std::process::id());
        let mut winner = GtkBackend::new(&id);
        let mut loser = GtkBackend::new(&id);

        winner
            .create_widget(&WidgetSpec::new(WidgetId(1), WidgetKind::Window))
            .expect("the first registration wins the bus name");

        let err = loser
            .create_widget(&WidgetSpec::new(WidgetId(2), WidgetKind::Window))
            .expect_err("the losing registration cannot host windows");
        let GuiError::Backend(message) = err else {
            panic!("expected a typed backend error, got {err:?}")
        };
        assert!(
            message.contains("registration"),
            "the message names the registration failure: {message}"
        );
    }

    /// The columned `ListView` composes columns
    /// inside the shipped `ListBox` row contract - one row per record (so
    /// row indexes stay data-row indexes for selection, keyed applies, and
    /// the scroll anchor), a header above the first row, one cell per
    /// column, and a return to the single-label contract when the columns
    /// are cleared. The splice path is covered too: a cells update reuses
    /// the row widgets instead of rebuilding them.
    #[test]
    #[cfg(feature = "widgets-data")]
    fn columned_list_view_composes_headers_and_cells() {
        use gtk::prelude::*;

        let mut backend = backend();
        let id = create(&mut backend, 50, WidgetKind::ListView, None);
        backend
            .set_list_columns(
                id,
                &[
                    ColumnSpec::new("Name").with_width(120),
                    ColumnSpec::new("Size"),
                ],
            )
            .expect("install columns");
        backend
            .set_list_rows(
                id,
                &[
                    vec!["alpha".to_owned(), "1 KB".to_owned()],
                    vec!["beta".to_owned(), "2 KB".to_owned()],
                    vec!["gamma".to_owned(), "3 KB".to_owned()],
                ],
            )
            .expect("install rows");

        let NativeWidget::ListView(NativeDataList { list, .. }) =
            backend.widgets.get(&id).expect("the list")
        else {
            panic!("the ListView keeps the composed ListBox contract");
        };
        let list = list.clone();

        // One row per record: the header is not a row, so index math over
        // the list still addresses the data. GTK keeps the header widget in
        // the list's child list, so count real rows only.
        let mut rows: Vec<gtk::ListBoxRow> = Vec::new();
        let mut headers: Vec<Vec<String>> = Vec::new();
        let mut child = list.first_child();
        while let Some(candidate) = child {
            if let Some(row) = candidate.downcast_ref::<gtk::ListBoxRow>() {
                rows.push(row.clone());
            } else {
                headers.push(row_content_cells(&candidate));
            }
            child = candidate.next_sibling();
        }
        assert_eq!(rows.len(), 3, "one row per record");
        assert_eq!(
            headers,
            vec![vec!["Name".to_owned(), "Size".to_owned()]],
            "the header strip is attached in the list"
        );
        let mut rows: Vec<gtk::ListBoxRow> = Vec::new();
        let mut child = list.first_child();
        while let Some(candidate) = child {
            if let Some(row) = candidate.downcast_ref::<gtk::ListBoxRow>() {
                rows.push(row.clone());
            }
            child = candidate.next_sibling();
        }

        // The first row carries the column header strip; later rows do not.
        let header = rows[0].header().expect("a header above the first row");
        assert_eq!(row_content_cells(&header), vec!["Name", "Size"]);
        assert!(rows[1].header().is_none(), "no header on the second row");

        // Every row renders one label per column, in order.
        assert_eq!(
            row_contents(&list),
            vec![
                vec!["alpha".to_owned(), "1 KB".to_owned()],
                vec!["beta".to_owned(), "2 KB".to_owned()],
                vec!["gamma".to_owned(), "3 KB".to_owned()],
            ]
        );

        // Splice: a cell update reuses the row widget (selection and the
        // scroll metrics survive a data change).
        let before = rows[1].clone();
        backend
            .set_list_rows(
                id,
                &[
                    vec!["alpha".to_owned(), "1 KB".to_owned()],
                    vec!["beta".to_owned(), "9 KB".to_owned()],
                    vec!["gamma".to_owned(), "3 KB".to_owned()],
                ],
            )
            .expect("update one cell");
        let NativeWidget::ListView(NativeDataList { list, .. }) =
            backend.widgets.get(&id).expect("the list")
        else {
            panic!();
        };
        let reused = list.row_at_index(1).expect("row 1 survives the splice");
        assert!(
            reused == before,
            "the splice reuses the row widget instead of rebuilding"
        );
        assert_eq!(
            row_contents(list),
            vec![
                vec!["alpha".to_owned(), "1 KB".to_owned()],
                vec!["beta".to_owned(), "9 KB".to_owned()],
                vec!["gamma".to_owned(), "3 KB".to_owned()],
            ]
        );

        // Clearing the columns returns the widget to the shipped label
        // contract, and the plain population setter still applies.
        backend.set_list_columns(id, &[]).expect("clear columns");
        backend
            .set_data_list_items(id, &["solo".to_owned()])
            .expect("plain items over the cleared contract");
        let NativeWidget::ListView(NativeDataList { list, .. }) =
            backend.widgets.get(&id).expect("the list")
        else {
            panic!();
        };
        let row = list.row_at_index(0).expect("the single row");
        assert!(list.row_at_index(1).is_none(), "one row after the reset");
        let content = row.child().expect("row content");
        assert!(
            content.downcast_ref::<gtk::Label>().is_some(),
            "back to the shipped label contract"
        );
        assert_eq!(
            content.downcast_ref::<gtk::Label>().expect("label").text(),
            "solo"
        );
        assert!(row.header().is_none(), "no header without columns");
    }

    /// A wrapping row moves buttons that do not fit onto a new line
    /// instead of pushing them past the container edge (Batch Renamer's
    /// action row clipped "Apply (guarded)" on GTK).
    #[test]
    fn wrapping_container_moves_overflowing_children_to_a_new_line() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 80, WidgetKind::Window, Some("Wrap"));
        backend.set_size(window, 300, 240).unwrap();
        let root = create(&mut backend, 81, WidgetKind::Container, None);
        backend
            .set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        let row = create(&mut backend, 82, WidgetKind::Container, None);
        backend
            .set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        backend.set_container_gap(row, 8).unwrap();
        backend
            .set_container_wrap(row, ContainerWrap::Wrap)
            .unwrap();
        let labels = [
            "Preview",
            "Recheck metadata only",
            "Discard preview",
            "Apply (guarded)",
        ];
        let buttons: Vec<WidgetId> = labels
            .iter()
            .enumerate()
            .map(|(index, text)| {
                create(
                    &mut backend,
                    83 + index as u64,
                    WidgetKind::Button,
                    Some(text),
                )
            })
            .collect();
        backend.add_child(window, root).unwrap();
        backend.add_child(root, row).unwrap();
        for &button in &buttons {
            backend.add_child(row, button).unwrap();
        }
        // The shared layout pins the row at one line of buttons; the wrapped
        // second line must still get room.
        backend.set_layout_size(row, 280, 40, true, false).unwrap();
        backend.show(window).unwrap();

        // (row width, row height, [(x, y, right, bottom)] per button)
        type RowBounds = (f32, f32, Vec<(f32, f32, f32, f32)>);
        let bounds = |backend: &GtkBackend| -> Option<RowBounds> {
            let row_widget = backend.widgets.get(&row)?.widget().clone();
            let rects = buttons
                .iter()
                .map(|id| {
                    let native = backend.widgets.get(id)?.widget().clone();
                    let rect = native.compute_bounds(&row_widget)?;
                    Some((
                        rect.x(),
                        rect.y(),
                        rect.x() + rect.width(),
                        rect.y() + rect.height(),
                    ))
                })
                .collect::<Option<Vec<_>>>()?;
            Some((row_widget.width() as f32, row_widget.height() as f32, rects))
        };
        // Every button sits inside the row, and the last one wrapped below
        // the first; the row grew to hold the second line.
        let settled = |(width, height, rects): &RowBounds| {
            *width > 100.0
                && rects.iter().all(|(_, _, right, bottom)| {
                    *right > 20.0 && *right <= width + 0.5 && *bottom <= height + 0.5
                })
                && rects[rects.len() - 1].1 > rects[0].1
        };
        assert!(
            pump_until(&mut backend, |backend| bounds(backend)
                .is_some_and(|b| settled(&b))),
            "the wrapped row never fit its buttons: {:?}",
            bounds(&backend)
        );

        // Turning wrapping off restores a box layout with the same axis and gap.
        backend
            .set_container_wrap(row, ContainerWrap::NoWrap)
            .unwrap();
        let NativeWidget::Container(container) = backend.widgets.get(&row).unwrap() else {
            panic!("row is a container")
        };
        assert!(wrap_layout_of(&container.content).is_none());
        assert_eq!(
            container.content.orientation(),
            gtk::Orientation::Horizontal
        );
        assert_eq!(container.content.spacing(), 8);
    }

    /// In a horizontal box a leaf keeps its natural
    /// cross size. The `gui_widget_container_directions` tree attaches a
    /// vertical and a horizontal group to a horizontal root: the groups fill
    /// the root's height, and the horizontal group's leaf buttons must stay
    /// compact instead of stretching into full-height ribbons (the Win32
    /// `layout_plan` shape). Containers still fill, which the group height
    /// itself proves - it is taller than its leaf buttons.
    #[test]
    fn horizontal_box_leaves_keep_their_natural_cross_size() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(&mut backend, 60, WidgetKind::Window, Some("Directions"));
        let root = create(&mut backend, 61, WidgetKind::Container, None);
        backend
            .set_container_direction(root, ContainerDirection::Horizontal)
            .unwrap();
        let vertical = create(&mut backend, 62, WidgetKind::Container, None);
        backend
            .set_container_direction(vertical, ContainerDirection::Vertical)
            .unwrap();
        let horizontal = create(&mut backend, 63, WidgetKind::Container, None);
        backend
            .set_container_direction(horizontal, ContainerDirection::Horizontal)
            .unwrap();
        // The vertical group carries the tall column, so the horizontal group
        // fills its height - exactly the shape that rendered the ribbons.
        let v_title = create(&mut backend, 64, WidgetKind::Label, Some("Vertical"));
        let v_one = create(&mut backend, 65, WidgetKind::Button, Some("One"));
        let v_two = create(&mut backend, 66, WidgetKind::Button, Some("Two"));
        let h_title = create(&mut backend, 67, WidgetKind::Label, Some("Horizontal"));
        let h_one = create(&mut backend, 68, WidgetKind::Button, Some("One"));
        let h_two = create(&mut backend, 69, WidgetKind::Button, Some("Two"));

        backend.add_child(window, root).unwrap();
        backend.add_child(root, vertical).unwrap();
        backend.add_child(root, horizontal).unwrap();
        backend.add_child(vertical, v_title).unwrap();
        backend.add_child(vertical, v_one).unwrap();
        backend.add_child(vertical, v_two).unwrap();
        backend.add_child(horizontal, h_title).unwrap();
        backend.add_child(horizontal, h_one).unwrap();
        backend.add_child(horizontal, h_two).unwrap();
        backend.show(window).unwrap();

        // The vertical group's leaves give the root its height: the
        // horizontal group stretches to that height (containers fill), while
        // the row's buttons must stay at their natural, compact height -
        // the same height the vertical group's buttons render at. Waits for
        // real allocations (a pre-layout placeholder reports near-zero
        // heights for every widget and would satisfy a naive comparison).
        assert!(
            pump_until(&mut backend, |backend| {
                let Some(group) = backend.widgets.get(&horizontal) else {
                    return false;
                };
                let (Some(v_button), Some(h_button)) =
                    (backend.widgets.get(&v_one), backend.widgets.get(&h_one))
                else {
                    return false;
                };
                let (v_height, h_height) = (v_button.widget().height(), h_button.widget().height());
                v_height >= 20 && h_height >= 20 && group.widget().height() > v_height + 8
            }),
            "the layout never settled: group={:?} v_one={:?} h_one={:?}",
            backend
                .widgets
                .get(&horizontal)
                .map(|widget| widget.widget().height()),
            backend
                .widgets
                .get(&v_one)
                .map(|widget| widget.widget().height()),
            backend
                .widgets
                .get(&h_one)
                .map(|widget| widget.widget().height())
        );

        let group_height = backend
            .widgets
            .get(&horizontal)
            .map(|widget| widget.widget().height())
            .unwrap_or(0);
        let v_height = backend
            .widgets
            .get(&v_one)
            .map(|widget| widget.widget().height())
            .unwrap_or(0);
        let h_height = backend
            .widgets
            .get(&h_one)
            .map(|widget| widget.widget().height())
            .unwrap_or(0);
        assert!(
            group_height > h_height + 8,
            "the group must be stretched by its taller sibling for this \
             check: group {group_height}px vs button {h_height}px"
        );
        assert!(
            (h_height - v_height).abs() <= 2,
            "a nested horizontal group's leaf must keep its natural cross \
             size (h_one {h_height}px vs the vertical group's {v_height}px, \
             group {group_height}px)"
        );

        // A direction flip re-applies the rule: the flipped group keeps its
        // children laid out under the new orientation.
        backend
            .set_container_direction(horizontal, ContainerDirection::Vertical)
            .unwrap();
        assert!(
            pump_until(&mut backend, |backend| {
                let Some(button) = backend.widgets.get(&h_one) else {
                    return false;
                };
                button.widget().height() > 0
            }),
            "the flipped group never settled"
        );
    }

    /// BUG: buttons in vertical/standard containers keep natural cross
    /// size (halign: Start) matching Win32 instead of stretching across the
    /// full container/window width.
    #[test]
    fn vertical_box_buttons_keep_natural_cross_size() {
        use gtk::prelude::*;

        let mut backend = backend();
        let window = create(
            &mut backend,
            70,
            WidgetKind::Window,
            Some("Button Natural Size"),
        );
        let container = create(&mut backend, 71, WidgetKind::Container, None);
        let button = create(&mut backend, 72, WidgetKind::Button, Some("Press"));

        backend.add_child(window, container).unwrap();
        backend.add_child(container, button).unwrap();
        backend.show(window).unwrap();

        assert_eq!(
            backend.widgets.get(&button).unwrap().widget().halign(),
            gtk::Align::Start,
            "button in vertical container must have halign Start to avoid stretching horizontally"
        );
    }

    /// Unconstrained containers expand to absorb layout space
    /// while explicitly sized containers remain rigid (hexpand/vexpand false, propagate false).
    #[test]
    fn container_sizing_rigid_panes_do_not_expand() {
        let mut backend = backend();
        let _window = create(&mut backend, 80, WidgetKind::Window, Some("Panes"));
        let flexible = create(&mut backend, 81, WidgetKind::Container, None);
        let rigid = create(&mut backend, 82, WidgetKind::Container, None);

        backend.set_size(rigid, 226, 620).unwrap();

        let NativeWidget::Container(flex_c) = backend.widgets.get(&flexible).unwrap() else {
            panic!("flexible container");
        };
        assert!(
            flex_c.scroller.hexpands(),
            "unconstrained container must hexpand"
        );
        assert!(
            flex_c.scroller.vexpands(),
            "unconstrained container must vexpand"
        );
        assert!(
            flex_c.scroller.propagates_natural_width(),
            "unconstrained container propagates width"
        );
        assert!(
            flex_c.scroller.propagates_natural_height(),
            "unconstrained container propagates height"
        );

        let NativeWidget::Container(rigid_c) = backend.widgets.get(&rigid).unwrap() else {
            panic!("rigid container");
        };
        assert!(
            !rigid_c.scroller.hexpands(),
            "rigid container must not hexpand"
        );
        assert!(
            !rigid_c.scroller.vexpands(),
            "rigid container must not vexpand"
        );
        assert!(
            !rigid_c.scroller.propagates_natural_width(),
            "rigid container must not propagate width"
        );
        assert!(
            !rigid_c.scroller.propagates_natural_height(),
            "rigid container must not propagate height"
        );
    }

    #[test]
    fn window_root_containers_do_not_propagate_descendant_natural_size() {
        let mut backend = backend();
        let window = create(&mut backend, 83, WidgetKind::Window, Some("Window sizing"));
        let root = create(&mut backend, 84, WidgetKind::Container, None);
        let content = create(&mut backend, 85, WidgetKind::Label, Some("Root content"));
        backend.add_child(root, content).unwrap();

        {
            let NativeWidget::Container(container) = backend.widgets.get(&root).unwrap() else {
                panic!("root container");
            };
            assert!(
                container.scroller.propagates_natural_height(),
                "unattached containers keep natural-size propagation"
            );
        }

        backend.add_child(window, root).unwrap();

        let NativeWidget::Container(container) = backend.widgets.get(&root).unwrap() else {
            panic!("root container");
        };
        assert!(
            !container.scroller.propagates_natural_width(),
            "a window root must not make the window wider than its requested size"
        );
        assert!(
            !container.scroller.propagates_natural_height(),
            "a window root must not make the window taller than its requested size"
        );
    }

    #[test]
    fn positioning_a_window_flow_root_moves_it_to_the_fixed_layer() {
        let mut backend = backend();
        let window = create(
            &mut backend,
            86,
            WidgetKind::Window,
            Some("Root positioning"),
        );
        let root = create(&mut backend, 87, WidgetKind::Container, None);
        backend.add_child(window, root).unwrap();

        let native = backend.widgets[&root].widget().clone();
        let host = &backend.window_hosts[&window];
        let fixed = &backend.window_content_layers[&window];
        assert_eq!(native.parent().as_ref(), Some(host.upcast_ref()));
        assert!(fixed.parent().is_none());

        backend.set_position(root, 12, 24).unwrap();
        backend.show(window).unwrap();
        for _ in 0..10 {
            while backend.poll_event().unwrap().is_some() {}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let fixed = &backend.window_content_layers[&window];
        assert_eq!(native.parent().as_ref(), Some(fixed.upcast_ref()));
        assert_eq!(fixed.child_position(&native), (12.0, 24.0));
        assert_eq!(native.margin_start(), 0);
        assert_eq!(native.margin_top(), 0);
    }

    /// Window content layer fixed container expands to fill the window
    /// so positioned direct children layout cleanly across the window area.
    #[test]
    fn window_content_layer_fixed_expands_to_window() {
        let mut backend = backend();
        let window = create(&mut backend, 90, WidgetKind::Window, Some("Fixed Layer"));
        let button = create(&mut backend, 91, WidgetKind::Button, Some("Direct"));

        backend.add_child(window, button).unwrap();
        backend.set_position(button, 20, 30).unwrap();

        let fixed = backend
            .window_content_layers
            .get(&window)
            .expect("fixed content layer");
        assert!(fixed.hexpands(), "window fixed content layer must hexpand");
        assert!(fixed.vexpands(), "window fixed content layer must vexpand");

        let button_widget = backend.widgets.get(&button).unwrap().widget();
        assert_eq!(
            button_widget.margin_start(),
            0,
            "margin_start migrated to fixed coord"
        );
        assert_eq!(
            button_widget.margin_top(),
            0,
            "margin_top migrated to fixed coord"
        );
    }

    /// Computed bounds wrap TreeView/ListView rows in a scroller like
    /// DataList, so an all-rows natural height cannot overflow the parent box
    /// and starve siblings; a list hidden before the wrap stays hidden, and
    /// re-attaching a box child moves it instead of a GTK-critical append.
    #[test]
    #[cfg(feature = "widgets-data")]
    fn computed_row_lists_scroll_keep_hidden_state_and_reattach_moves() {
        let mut backend = backend();
        let column = create(&mut backend, 300, WidgetKind::Container, None);
        let rows = (0..60)
            .map(|index| format!("Folder {index}"))
            .collect::<Vec<_>>()
            .join("\n");
        let tree = create(&mut backend, 301, WidgetKind::TreeView, Some(&rows));
        let list = create(&mut backend, 302, WidgetKind::ListView, Some(&rows));
        let label = create(&mut backend, 303, WidgetKind::Label, Some("Tail"));
        for child in [tree, list, label] {
            backend.add_child(column, child).unwrap();
        }
        backend.hide(list).unwrap();
        backend.set_layout_size(tree, 200, 120, true, true).unwrap();
        backend.set_layout_size(list, 200, 120, true, true).unwrap();

        for id in [tree, list] {
            let (NativeWidget::TreeView(rows) | NativeWidget::ListView(rows)) =
                &backend.widgets[&id]
            else {
                panic!("row list");
            };
            assert!(rows.scrolling, "computed bounds need a scroll viewport");
            assert!(rows.list.is_ancestor(&rows.scroller));
            assert!(!rows.scroller.propagates_natural_height());
            assert!(rows.list.get_visible(), "the scroller owns visibility");
            assert_eq!(rows.scroller.get_visible(), id == tree);
        }
        backend.show(list).unwrap();
        assert!(backend.widgets[&list].widget().get_visible());

        let NativeWidget::Container(container) = &backend.widgets[&column] else {
            panic!("container");
        };
        let content = container.content.clone();
        let tree_native = backend.widgets[&tree].widget().clone();
        backend.add_child(column, tree).unwrap();
        assert_eq!(content.last_child().as_ref(), Some(&tree_native));
        assert_eq!(tree_native.parent().as_ref(), Some(content.upcast_ref()));
    }

    #[cfg(all(feature = "widgets-data", feature = "widgets-containers"))]
    #[test]
    fn computed_data_list_layout_enables_scrolling_in_supported_parents() {
        let mut backend = backend();
        for (index, kind) in [
            WidgetKind::Container,
            WidgetKind::Tabs,
            WidgetKind::SplitPane,
            WidgetKind::SplitPane,
        ]
        .into_iter()
        .enumerate()
        {
            let parent = create(&mut backend, 200 + index as u64 * 2, kind, None);
            let list = create(
                &mut backend,
                201 + index as u64 * 2,
                WidgetKind::DataList,
                Some("First\nSecond\nThird"),
            );
            if kind == WidgetKind::SplitPane && index == 2 {
                let other = create(&mut backend, 252, WidgetKind::Label, Some("Other pane"));
                backend.add_child(parent, other).unwrap();
            }
            backend.add_child(parent, list).unwrap();
            if kind == WidgetKind::Tabs {
                let other = create(&mut backend, 251, WidgetKind::Container, None);
                backend.add_child(parent, other).unwrap();
                backend.set_selected_index(parent, 1).unwrap();
            }
            let _ = events(&mut backend);
            let NativeWidget::DataList(before) = &backend.widgets[&list] else {
                panic!("data list");
            };
            assert!(!before.scrolling, "unsized lists retain natural sizing");
            backend.set_layout_size(list, 200, 120, true, true).unwrap();
            let NativeWidget::DataList(after) = &backend.widgets[&list] else {
                panic!("data list");
            };
            assert!(after.scrolling, "computed bounds need a scroll viewport");
            assert!(after.list.is_ancestor(&after.scroller));
            assert!(after.scroller.parent().is_some());
            assert!(!after.scroller.propagates_natural_height());
            match &backend.widgets[&parent] {
                NativeWidget::Tabs(notebook) => {
                    assert_eq!(notebook.n_pages(), 2);
                    assert_eq!(notebook.current_page(), Some(1));
                }
                NativeWidget::SplitPane(paned) => {
                    let actual = if index == 2 {
                        paned.end_child()
                    } else {
                        paned.start_child()
                    };
                    assert_eq!(actual, Some(after.scroller.clone().upcast()));
                }
                _ => {}
            }
            assert!(
                events(&mut backend)
                    .iter()
                    .all(|event| !matches!(event, UiEvent::SelectionChanged { .. })),
                "wrapping a viewport must not report a user selection"
            );
        }
    }

    #[cfg(all(feature = "widgets-data", feature = "widgets-containers"))]
    #[test]
    fn shell_decorations_measurement_matches_native_minima_without_measuring_scrollers() {
        let mut backend = backend();
        let tabs = create(&mut backend, 270, WidgetKind::Tabs, None);
        let page = create(&mut backend, 271, WidgetKind::Container, Some("Untitled"));
        backend.add_child(tabs, page).unwrap();
        let toolbar = create(&mut backend, 272, WidgetKind::Toolbar, None);
        backend
            .set_toolbar_items(toolbar, &[ToolbarItem::tool(ToolId(270), "Open")])
            .unwrap();
        for id in [tabs, toolbar] {
            let native = backend.widgets[&id].widget();
            let (_, width, _, _) = native.measure(gtk::Orientation::Horizontal, -1);
            let (_, height, _, _) = native.measure(gtk::Orientation::Vertical, width);
            assert_eq!(backend.natural_size(id), Some((width, height)));
            assert!(height > 0);
        }
        assert_eq!(backend.natural_size(page), None);
        let list = create(&mut backend, 273, WidgetKind::DataList, Some("One\nTwo"));
        assert_eq!(backend.natural_size(list), None);
        assert_eq!(backend.natural_size(WidgetId(u64::MAX)), None);
    }

    #[test]
    fn flow_root_resize_uses_content_allocation_below_the_native_menu() {
        let mut backend = backend();
        let window = create(&mut backend, 230, WidgetKind::Window, Some("Menu content"));
        let root = create(&mut backend, 231, WidgetKind::Container, None);
        backend.add_child(window, root).unwrap();
        backend.set_size(window, 320, 240).unwrap();
        backend.set_layout_size(root, 320, 240, true, true).unwrap();
        let menu = MenuId(230);
        let file = MenuId(231);
        backend.create_menu(menu).unwrap();
        backend
            .add_submenu(menu, file, MenuItemId(230), "File")
            .unwrap();
        backend.attach_menu_to_window(window, menu).unwrap();
        backend.show(window).unwrap();
        assert!(pump_until(&mut backend, |backend| {
            backend.widgets[&root].widget().height() > 0
        }));
        let root_native = backend.widgets[&root].widget();
        let NativeWidget::Window(native) = &backend.widgets[&window] else {
            panic!("window");
        };
        let expected = (root_native.width(), root_native.height());
        assert!(
            expected.1 < native.height(),
            "the menu occupies client space"
        );
        assert_eq!(window_content_allocation(native), expected);
        assert!(pump_until(&mut backend, |backend| {
            backend.events.borrow().iter().any(|event| {
                matches!(event, UiEvent::WindowResized { widget_id, width, height }
                    if *widget_id == window && (*width, *height) == expected)
            })
        }));
    }

    #[test]
    fn computed_container_bounds_clip_positioned_minima_without_scrollbars() {
        let mut backend = backend();
        let window = create(&mut backend, 220, WidgetKind::Window, Some("Pane bounds"));
        let root = create(&mut backend, 221, WidgetKind::Container, None);
        let pane = create(&mut backend, 222, WidgetKind::Container, None);
        let child = create(&mut backend, 223, WidgetKind::Label, Some("Positioned"));
        backend.add_child(window, root).unwrap();
        backend.add_child(root, pane).unwrap();
        backend.add_child(pane, child).unwrap();
        backend.set_size(child, 100, 100).unwrap();
        backend.set_position(child, 0, 1000).unwrap();
        backend.set_size(window, 320, 240).unwrap();
        backend.set_layout_size(root, 320, 240, true, true).unwrap();
        backend.set_layout_size(pane, 320, 240, true, true).unwrap();
        backend.show(window).unwrap();
        assert!(pump_until(&mut backend, |backend| {
            let native = backend.widgets[&window].widget();
            native.is_mapped() && native.width() > 0
        }));
        let native = backend.widgets[&window].widget();
        assert_eq!((native.width(), native.height()), (320, 240));
        let NativeWidget::Container(container) = &backend.widgets[&pane] else {
            panic!("container");
        };
        assert_eq!(
            container.scroller.hscrollbar_policy(),
            gtk::PolicyType::External
        );
        assert_eq!(
            container.scroller.vscrollbar_policy(),
            gtk::PolicyType::External
        );
    }

    #[test]
    fn bounded_rows_never_clip_controls_below_their_native_minimum() {
        let mut backend = backend();
        let window = create(&mut backend, 230, WidgetKind::Window, Some("Row floor"));
        let root = create(&mut backend, 231, WidgetKind::Container, None);
        let outer = create(&mut backend, 232, WidgetKind::Container, None);
        let row = create(&mut backend, 233, WidgetKind::Container, None);
        let button = create(&mut backend, 234, WidgetKind::Button, Some("Cancel"));
        backend.add_child(window, root).unwrap();
        backend.add_child(root, outer).unwrap();
        backend.add_child(outer, row).unwrap();
        backend.add_child(row, button).unwrap();
        backend.set_size(window, 320, 240).unwrap();
        backend.set_size(button, 100, 20).unwrap();
        // Parent first, the way the shared layout applies a pass: every
        // level gets the 20 px the app asked for, below the theme minimum.
        backend.set_layout_size(root, 320, 240, true, true).unwrap();
        backend
            .set_layout_size(outer, 320, 20, false, false)
            .unwrap();
        backend.set_layout_size(row, 320, 20, false, false).unwrap();
        backend
            .set_layout_size(button, 100, 20, false, false)
            .unwrap();
        backend.show(window).unwrap();
        assert!(pump_until(&mut backend, |backend| {
            let native = backend.widgets[&button].widget();
            native.is_mapped() && native.height() > 0
        }));
        let button_native = backend.widgets[&button].widget();
        let button_min = button_native.measure(gtk::Orientation::Vertical, -1).0;
        assert!(button_min > 20, "the theme keeps buttons above 20 px");
        for bounded in [outer, row] {
            let NativeWidget::Container(container) = &backend.widgets[&bounded] else {
                panic!("container");
            };
            assert_eq!(
                container.scroller.vscrollbar_policy(),
                gtk::PolicyType::External
            );
            let scroller = container.scroller.clone();
            // The button's border box must sit inside every bounded row
            // that holds it, or the row cuts its bottom edge off.
            assert!(
                pump_until(&mut backend, |backend| {
                    let button = backend.widgets[&button].widget();
                    button.compute_bounds(&scroller).is_some_and(|bounds| {
                        bounds.height().round() as i32 >= button_min
                            && bounds.y() >= 0.0
                            && bounds.y() + bounds.height() <= scroller.height() as f32
                    })
                }),
                "the button fits its bounded row at its native height"
            );
        }
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn auto_layout_palette_does_not_enlarge_its_window_to_all_rows() {
        let mut backend = backend();
        let window = create(
            &mut backend,
            210,
            WidgetKind::Window,
            Some("Palette sizing"),
        );
        let root = create(&mut backend, 211, WidgetKind::Container, None);
        let rows = (0..100)
            .map(|index| format!("Palette item {index}"))
            .collect::<Vec<_>>()
            .join("\n");
        let list = create(&mut backend, 212, WidgetKind::DataList, Some(&rows));
        backend.add_child(window, root).unwrap();
        backend.add_child(root, list).unwrap();
        backend.set_size(window, 320, 240).unwrap();
        backend.set_layout_size(root, 320, 240, true, true).unwrap();
        backend.set_layout_size(list, 320, 240, true, true).unwrap();
        backend.show(window).unwrap();
        assert!(pump_until(&mut backend, |backend| {
            let native = backend.widgets[&window].widget();
            native.is_mapped() && native.width() > 0
        }));
        let native = backend.widgets[&window].widget();
        assert_eq!((native.width(), native.height()), (320, 240));
        let NativeWidget::DataList(data_list) = &backend.widgets[&list] else {
            panic!("data list");
        };
        assert!(data_list.scroller.vadjustment().upper() > 240.0);
    }

    /// A root container that stacks a `TextArea` above a fixed control
    /// row must keep that row inside the window.
    ///
    /// GTK measures a text view before the window is mapped, where it reports
    /// the height of ~20 lines as its *minimum* (380 px for the two-line text
    /// area below). Because the container's host resolved its child
    /// allocation from those pre-map naturals and never revisited it, a
    /// mapped window could keep a 424 px tall content box inside a 280 px
    /// window - painting the text area across the whole window and pushing
    /// the row past the bottom edge, never painted and never picked (the
    /// `gui_event_dispatch` report). Reproducing that end to end needs a
    /// window manager's map/resize handshake, so the fix is covered by an
    /// Xvfb + metacity run; this test pins the layout contract for the same
    /// widget shape.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_area_control_row_stays_inside_the_window() {
        use native_gui_core::declarative::{Button, Container, DeclarativeUi, TextArea, Window};

        let mut ui = native_gui_core::Ui::new(backend());
        let mut window = WidgetId(0);
        let mut root = WidgetId(0);
        let mut editor = WidgetId(0);
        let mut row = WidgetId(0);
        let mut button = WidgetId(0);
        let mut app = Window::new("Event dispatch layout")
            .size(620.0, 280.0)
            .bind_id(&mut window)
            .child(
                Container::vertical()
                    .bind_id(&mut root)
                    .percent_size(1.0, 1.0)
                    .padding(18.0)
                    .gap(0.0, 12.0)
                    .child(
                        TextArea::new("type here\nsecond line")
                            .bind_id(&mut editor)
                            .flex_grow(1.0),
                    )
                    .child(
                        Container::horizontal()
                            .bind_id(&mut row)
                            .gap(12.0, 0.0)
                            .child(
                                Button::new("Click me")
                                    .size(110.0, 32.0)
                                    .bind_id(&mut button),
                            ),
                    ),
            );
        ui.render(&mut app).expect("render event dispatch layout");
        ui.set_size(window, 620, 280).expect("size window");
        ui.compute_layout(window, 620.0, 280.0)
            .expect("compute initial layout");
        ui.set_layout_root(window).expect("register resize layout");
        ui.show(window).expect("show event dispatch layout");
        settle(&mut ui);

        let window_native = ui.backend().widgets[&window].widget().clone();
        let bounds = |id: WidgetId| {
            ui.backend().widgets[&id]
                .widget()
                .compute_bounds(&window_native)
                .expect("widget is allocated inside the window")
        };
        let editor_rect = bounds(editor);
        let row_rect = bounds(row);
        let button_rect = bounds(button);
        let content_height = window_native.height() as f32;
        let report = format!(
            "window={}x{}, editor y={} h={}, row y={} h={}, button y={} h={}",
            window_native.width(),
            window_native.height(),
            editor_rect.y(),
            editor_rect.height(),
            row_rect.y(),
            row_rect.height(),
            button_rect.y(),
            button_rect.height(),
        );
        assert!(
            editor_rect.height() < content_height,
            "the text area must share the window with the control row: {report}"
        );
        assert!(
            row_rect.y() + row_rect.height() <= content_height,
            "the control row must stay inside the window: {report}"
        );
        assert!(
            button_rect.height() > 0.0 && button_rect.width() > 0.0,
            "the button must keep a real allocation: {report}"
        );
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn computed_notepad_layout_expands_editor_without_flow_offset() {
        use native_gui_core::declarative::{
            Button, Container, DeclarativeUi, Label, TextArea, Window,
        };

        let mut ui = native_gui_core::Ui::new(backend());
        let mut window = WidgetId(0);
        let mut root = WidgetId(0);
        let mut editor = WidgetId(0);
        let mut app = Window::new("Notepad layout").bind_id(&mut window).child(
            Container::vertical()
                .bind_id(&mut root)
                .percent_size(1.0, 1.0)
                .child(
                    Container::horizontal()
                        .padding(8.0)
                        .gap(8.0, 8.0)
                        .child(Button::new("Save").size(100.0, 32.0)),
                )
                .child(TextArea::new("").bind_id(&mut editor).flex_grow(1.0))
                .child(Label::new("").padding(6.0)),
        );
        assert_eq!(ui.render(&mut app).expect("render Notepad layout"), window);
        ui.set_size(window, 740, 850).expect("size native window");
        ui.compute_layout(window, 600.0, 480.0)
            .expect("compute initial layout");
        ui.set_layout_root(window).expect("register resize layout");
        ui.show(window).expect("show Notepad layout");

        let mut resized = Vec::new();
        for _ in 0..20 {
            ui.dispatch_events(|event| {
                if let UiEvent::WindowResized { width, height, .. } = event {
                    resized.push((width, height));
                }
            })
            .expect("dispatch GTK resize");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let backend = ui.backend();
        let root_native = backend.widgets[&root].widget();
        let editor_native = backend.widgets[&editor].widget();
        let window_native = backend.widgets[&window].widget();
        assert!(
            root_native.width() > 600
                && root_native.height() > 480
                && editor_native.width() > 600
                && editor_native.height() > 420,
            "the native editor must grow with its larger window allocation; events={resized:?}, window={}x{}, root={}x{} ({}, {}), editor={}x{} ({}, {})",
            window_native.width(),
            window_native.height(),
            root_native.width(),
            root_native.height(),
            root_native.hexpands(),
            root_native.vexpands(),
            editor_native.width(),
            editor_native.height(),
            editor_native.hexpands(),
            editor_native.vexpands()
        );
        assert_eq!(
            backend.widgets[&editor].widget().margin_top(),
            0,
            "GTK flow layout, not a duplicate computed margin, positions the editor"
        );
    }

    /// Builds the canonical Calculator composition (318x322, 6-key rows) and
    /// returns the Ui, window id and every key id in row-major order.
    fn calculator_fixture() -> (
        native_gui_core::Ui<GtkBackend>,
        WidgetId,
        Vec<Vec<WidgetId>>,
    ) {
        use native_gui_core::declarative::{Button, Container, DeclarativeUi, Label, Window};

        let mut ui = native_gui_core::Ui::new(backend());
        ui.set_theme_mode(ThemeMode::Dark).expect("theme");
        let mut window = WidgetId(0);
        let mut keypad = WidgetId(0);
        let mut app = Window::new("Calculator")
            .size(318.0, 322.0)
            .bind_id(&mut window)
            .child(
                Container::vertical()
                    .percent_size(1.0, 1.0)
                    .padding(2.0)
                    .gap(4.0, 4.0)
                    .child(Label::new("0").flex_grow(0.22))
                    .child(
                        Container::horizontal()
                            .flex_grow(0.08)
                            .child(Label::new("").flex_grow(1.0)),
                    )
                    .child(
                        Container::vertical()
                            .bind_id(&mut keypad)
                            .flex_grow(0.7)
                            .gap(4.0, 4.0),
                    ),
            );
        ui.render(&mut app).expect("render calculator");
        let mut rows = Vec::new();
        for labels in [
            &["7", "8", "9", "/", "Undo", "Clear"][..],
            &["4", "5", "6", "*", "(", ")"][..],
            &["1", "2", "3", "-", "x2", "r"][..],
            &["0", ".", "%", "+", "="][..],
        ] {
            let mut row = Container::horizontal().gap(2.0, 2.0).flex_grow(1.0);
            let row_id = ui.render(&mut row).expect("row");
            ui.attach(keypad, row_id).expect("attach row");
            let mut keys = Vec::new();
            for &label in labels {
                let mut id = WidgetId(0);
                let kw = if label == "=" { 90 } else { 42 };
                let mut node = Button::new(label)
                    .bind_id(&mut id)
                    .flex_grow(kw as f32)
                    .bg_color(Color::rgb(214, 214, 214));
                ui.render(&mut node).expect("key");
                ui.attach(row_id, id).expect("attach key");
                ui.set_size(id, kw, 36).unwrap();
                keys.push(id);
            }
            rows.push(keys);
        }
        let menu = ui.create_menu().unwrap();
        let view = ui.add_submenu(menu, "View").unwrap();
        ui.add_menu_item(view, "Standard").unwrap();
        ui.attach_menu_to_window(window, menu).unwrap();
        ui.set_size(window, 318, 322).unwrap();
        ui.compute_layout(window, 318.0, 322.0).unwrap();
        ui.show(window).expect("show");
        ui.set_layout_root(window).expect("layout root");
        (ui, window, rows)
    }

    /// Every key's right edge must sit inside each native ancestor's
    /// allocation, so no trailing column is clipped by a viewport.
    fn assert_calculator_keys_inside_ancestors(
        ui: &native_gui_core::Ui<GtkBackend>,
        rows: &[Vec<WidgetId>],
        context: &str,
    ) {
        let backend = ui.backend();
        for (row_index, row) in rows.iter().enumerate() {
            for (column, id) in row.iter().enumerate() {
                let key = backend.widgets[id].widget();
                let mut ancestor = key.parent();
                while let Some(parent) = ancestor {
                    let bounds = key
                        .compute_bounds(&parent)
                        .expect("key and ancestor share a tree");
                    assert!(
                        bounds.x() >= -0.5 && bounds.x() + bounds.width() <= parent.width() as f32 + 0.5,
                        "{context}: key row {row_index} column {column} spans {}..{} outside {} width {}",
                        bounds.x(),
                        bounds.x() + bounds.width(),
                        parent.type_().name(),
                        parent.width()
                    );
                    ancestor = parent.parent();
                }
            }
        }
    }

    fn settle(ui: &mut native_gui_core::Ui<GtkBackend>) {
        for _ in 0..30 {
            ui.dispatch_events(|_| {}).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// The canonical 318x322 Calculator keeps all six key columns
    /// (including the last, "Clear") inside the native keypad, at the
    /// requested size and after a narrower resize.
    /// An unsized Slider keeps a usable native track (not just a knob).
    #[test]
    #[cfg(feature = "widgets-range")]
    fn unsized_slider_keeps_a_usable_track() {
        let mut ui = native_gui_core::Ui::new(backend());
        let window = ui.create(WidgetKind::Window, Some("Slider")).unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        let slider = ui.create(WidgetKind::Slider, Some("Value")).unwrap();
        ui.attach(window, container).unwrap();
        ui.attach(container, slider).unwrap();
        ui.set_range(slider, 0, 100).unwrap();
        ui.set_step(slider, 5).unwrap();
        ui.set_value(slider, 35).unwrap();
        ui.show(window).unwrap();
        settle(&mut ui);
        let NativeWidget::Slider(scale) = &ui.backend().widgets[&slider] else {
            panic!("slider");
        };
        assert!(scale.is_mapped());
        assert!(
            scale.width() >= 100,
            "the track is wider than its knob: {}x{}",
            scale.width(),
            scale.height()
        );
        let trough = scale.first_child().expect("scale trough");
        let filled = trough.first_child().expect("highlight");
        assert!(trough.width() >= 100, "trough {}", trough.width());
        let fraction = filled.width() as f64 / trough.width() as f64;
        assert!(
            (0.2..0.5).contains(&fraction),
            "value 35 of 100 fills about a third of the track, got {fraction}"
        );
    }

    /// An unsized SplitPane in the window layer shows both labeled panes.
    #[cfg(feature = "widgets-containers")]
    #[test]
    fn unsized_split_pane_shows_both_panes() {
        let mut ui = native_gui_core::Ui::new(backend());
        let window = ui.create(WidgetKind::Window, Some("Split")).unwrap();
        let split = ui.create(WidgetKind::SplitPane, None).unwrap();
        let left = ui.create(WidgetKind::Label, Some("Left pane")).unwrap();
        let right = ui.create(WidgetKind::Label, Some("Right pane")).unwrap();
        ui.attach(window, split).unwrap();
        ui.set_container_direction(split, ContainerDirection::Horizontal)
            .unwrap();
        ui.attach(split, left).unwrap();
        ui.attach(split, right).unwrap();
        ui.show(window).unwrap();
        settle(&mut ui);
        let backend = ui.backend();
        let pane = backend.widgets[&split].widget();
        assert!(
            pane.width() >= 200 && pane.height() >= 100,
            "{}x{}",
            pane.width(),
            pane.height()
        );
        for id in [left, right] {
            let label = backend.widgets[&id].widget();
            assert!(label.is_mapped(), "pane label is mapped");
            assert!(label.width() >= 50 && label.height() > 0);
        }
    }

    #[test]
    fn calculator_keypad_columns_stay_inside_native_bounds() {
        let (mut ui, window, rows) = calculator_fixture();
        settle(&mut ui);
        assert_calculator_keys_inside_ancestors(&ui, &rows, "requested 318x322");
        assert_eq!(rows[0].len(), 6, "the first row has six columns");

        ui.set_size(window, 300, 322).unwrap();
        settle(&mut ui);
        assert_calculator_keys_inside_ancestors(&ui, &rows, "narrow 300x322");
    }

    /// A declarative Task Board tree (auto-height rows of labels,
    /// entries, and buttons) must allocate natively where layout computed it.
    /// Unmeasured leaves used to seed zero heights, so every row kept GTK's
    /// default expansion and the spare height was split into equal bands;
    /// declarative padding never reached the native flow boxes either.
    #[test]
    #[cfg(all(feature = "widgets-text", feature = "widgets-data"))]
    fn declarative_auto_rows_match_computed_layout() {
        use native_gui_core::declarative::{DeclarativeUi, Node};
        use native_gui_core::layout::FlexDirection;

        let mut ui = native_gui_core::Ui::new(backend());
        let (mut window, mut header, mut add_row, mut input) =
            (WidgetId(0), WidgetId(0), WidgetId(0), WidgetId(0));
        let (mut board, mut actions, mut list, mut status) =
            (WidgetId(0), WidgetId(0), WidgetId(0), WidgetId(0));
        let row = || {
            Node::new(WidgetKind::Container)
                .flex_direction(FlexDirection::Row)
                .gap(12.0, 12.0)
        };
        let mut header_node = row().bind_id(&mut header);
        header_node.children.push(
            Node::new(WidgetKind::Label)
                .text("Task Board")
                .flex_grow(1.0),
        );
        #[cfg(feature = "widgets-range")]
        header_node
            .children
            .push(Node::new(WidgetKind::ProgressBar).flex_grow(2.0));
        let mut add_node = row().bind_id(&mut add_row);
        add_node.children.push(
            Node::new(WidgetKind::TextInput)
                .flex_grow(1.0)
                .bind_id(&mut input),
        );
        add_node
            .children
            .push(Node::new(WidgetKind::Button).text("Add Task"));
        let mut actions_node = row().bind_id(&mut actions);
        actions_node
            .children
            .push(Node::new(WidgetKind::Button).text("Delete"));
        let mut column = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Column)
            .flex_grow(1.0)
            .padding(12.0)
            .gap(12.0, 12.0);
        column
            .children
            .push(Node::new(WidgetKind::Label).text("To Do"));
        column.children.push(actions_node);
        column.children.push(
            Node::new(WidgetKind::DataList)
                .flex_grow(1.0)
                .bind_id(&mut list),
        );
        let mut board_node = row().flex_grow(1.0).bind_id(&mut board);
        board_node.children.push(column);
        let mut root_id = WidgetId(0);
        let mut root = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Column)
            .padding(16.0)
            .gap(12.0, 12.0)
            .bind_id(&mut root_id);
        root.children.push(header_node);
        root.children.push(add_node);
        root.children.push(board_node);
        root.children.push(
            Node::new(WidgetKind::Label)
                .text("status")
                .bind_id(&mut status),
        );
        let mut app = Node::new(WidgetKind::Window)
            .text("Task Board layout")
            .bind_id(&mut window);
        app.children.push(root);
        ui.render(&mut app).expect("render task board tree");
        ui.set_layout_root(window).expect("layout root");
        ui.set_size(window, 980, 640).expect("size window");
        ui.compute_layout(window, 980.0, 640.0)
            .expect("compute layout");
        ui.show(window).expect("show");
        settle(&mut ui);

        let window_native = ui.backend().widgets[&window].widget().clone();
        let bounds = |id: WidgetId| {
            let rect = ui.backend().widgets[&id]
                .widget()
                .compute_bounds(&window_native)
                .expect("widget is allocated inside the window");
            (rect.x(), rect.y(), rect.width(), rect.height())
        };
        let (_, root_y, _, _) = bounds(root_id);
        let (_, header_y, _, header_h) = bounds(header);
        let (_, add_y, _, add_h) = bounds(add_row);
        let (_, board_y, _, board_h) = bounds(board);
        let (input_x, _, input_w, _) = bounds(input);
        let (_, actions_y, _, actions_h) = bounds(actions);
        let (_, list_y, _, list_h) = bounds(list);
        let (_, status_y, _, _) = bounds(status);
        let report = format!(
            "root y={root_y}; header y={header_y} h={header_h}; add y={add_y} h={add_h}; board y={board_y} \
             h={board_h}; input x={input_x} w={input_w}; actions y={actions_y} h={actions_h}; \
             list y={list_y} h={list_h}; status y={status_y}"
        );

        assert!(
            header_h > 0.0 && header_h < 60.0,
            "header keeps its natural height: {report}"
        );
        assert_eq!(
            header_y - root_y,
            16.0,
            "root padding insets the first row: {report}"
        );
        assert!(
            add_y > header_y + header_h && add_y < header_y + header_h + 20.0,
            "the add row directly follows the header: {report}"
        );
        assert!(
            add_h < 80.0,
            "the add row does not absorb spare height: {report}"
        );
        assert_eq!(
            input_x, 16.0,
            "the input starts at the root padding: {report}"
        );
        assert!(input_w > 600.0, "flex_grow widens the input: {report}");
        assert!(
            board_h > 400.0,
            "the growing board row takes the spare height: {report}"
        );
        assert!(
            actions_h < 80.0,
            "the column action row keeps its height: {report}"
        );
        assert!(
            list_h > 250.0,
            "the growing list takes the column's spare height: {report}"
        );
        assert!(
            status_y > board_y + board_h,
            "status follows the board: {report}"
        );
    }

    /// Echoing a text input's own text back through `set_text` (the
    /// change-only bindings pattern) must not move the cursor, or typed text
    /// lands at position 0 and reads backwards ("fish" -> "hsif").
    #[test]
    #[cfg(feature = "widgets-text")]
    fn set_text_with_unchanged_text_keeps_the_cursor() {
        let mut backend = backend();
        let id = create(&mut backend, 1, WidgetKind::TextInput, None);
        let NativeWidget::TextInput(entry) = &backend.widgets[&id] else {
            unreachable!("text input maps to a GtkEntry")
        };
        let entry = entry.clone();
        entry.set_text("fi");
        entry.set_position(2);

        backend.set_text(id, "fi").expect("echo unchanged text");
        assert_eq!(entry.position(), 2, "an unchanged write keeps the cursor");

        backend.set_text(id, "").expect("clear the input");
        assert_eq!(entry.text(), "", "a changed write still replaces the text");
    }

    /// GTK4 WYSIWYG shell polish contracts:
    /// - DataList has `boxed-list` and `frame` classes, `has_frame`, and overlay scrollbars.
    /// - Tabs have `show_border == false` so the tab strip does not draw a heavy bar.
    /// - Label defaults to `xalign == 0.0` and `halign == Start`.
    /// - Non-expanding buttons in a vertical box do not stretch to the full container width.
    /// - SplitPane start child receives `navigation-sidebar` styling.
    #[cfg(all(feature = "widgets-data", feature = "widgets-containers"))]
    #[test]
    fn wysiwyg_shell_polish_contracts_b791() {
        use gtk::prelude::*;

        let mut backend = backend();

        // 1. DataList has boxed-list and frame classes, has_frame, and overlay scrollbars.
        let list_id = create(&mut backend, 401, WidgetKind::DataList, Some("Alpha\nBeta"));
        let NativeWidget::DataList(data_list) = &backend.widgets[&list_id] else {
            panic!("expected DataList");
        };
        assert!(data_list.list.has_css_class("boxed-list"));
        assert!(data_list.list.has_css_class("frame"));
        assert!(data_list.scroller.has_frame());
        assert!(data_list.scroller.has_css_class("frame"));
        assert!(data_list.scroller.is_overlay_scrolling());

        // 2. Tabs have show_border == false.
        let tabs_id = create(&mut backend, 402, WidgetKind::Tabs, None);
        let NativeWidget::Tabs(notebook) = &backend.widgets[&tabs_id] else {
            panic!("expected Tabs");
        };
        assert!(!notebook.shows_border());

        // 3. Label defaults to xalign == 0.0 and halign == Start.
        let label_id = create(&mut backend, 403, WidgetKind::Label, Some("Inspect"));
        let NativeWidget::Label(label) = &backend.widgets[&label_id] else {
            panic!("expected Label");
        };
        assert_eq!(label.xalign(), 0.0);
        assert_eq!(label.halign(), gtk::Align::Start);

        // 4. SplitPane start child gets navigation-sidebar styling.
        let split_id = create(&mut backend, 404, WidgetKind::SplitPane, None);
        let left_col = create(&mut backend, 405, WidgetKind::Container, None);
        let right_col = create(&mut backend, 406, WidgetKind::Container, None);
        backend.add_child(split_id, left_col).expect("attach left");
        backend
            .add_child(split_id, right_col)
            .expect("attach right");
        let NativeWidget::Container(left_container) = &backend.widgets[&left_col] else {
            panic!("expected Container");
        };
        assert!(left_container.scroller.has_css_class("navigation-sidebar"));
        assert!(left_container.content.has_css_class("navigation-sidebar"));

        // 5. Button in vertical container keeps natural width and does not stretch full width.
        let form_box = create(&mut backend, 407, WidgetKind::Container, None);
        backend
            .set_container_direction(form_box, ContainerDirection::Vertical)
            .expect("vertical");
        let btn = create(&mut backend, 408, WidgetKind::Button, Some("Apply"));
        backend.add_child(form_box, btn).expect("attach btn");
        backend.set_size(btn, 500, 36).expect("set_size 500x36");
        let button_widget = match &backend.widgets[&btn] {
            NativeWidget::Button(b) => b.clone(),
            _ => panic!("expected Button"),
        };
        assert_eq!(button_widget.width_request(), -1);
        assert_eq!(button_widget.height_request(), 36);
        assert_eq!(button_widget.halign(), gtk::Align::Start);

        backend
            .set_layout_size(btn, 500, 36, false, false)
            .expect("set_layout_size");
        assert_eq!(button_widget.width_request(), -1);
        assert_eq!(button_widget.height_request(), 36);
        assert_eq!(button_widget.halign(), gtk::Align::Start);
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn rich_text_creation_and_attributes() {
        let mut backend = backend();
        let id = create(&mut backend, 701, WidgetKind::RichText, Some("Hello World"));
        let NativeWidget::RichText(view) = backend.widgets.get(&id).unwrap() else {
            panic!("expected RichText");
        };
        assert_eq!(view.view.wrap_mode(), gtk::WrapMode::WordChar);
        let buffer = view.view.buffer();
        let (start, end) = buffer.bounds();
        assert_eq!(buffer.text(&start, &end, true), "Hello World");
        assert!(box_child_fills_cross_axis(WidgetKind::RichText));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn rich_text_style_tags_and_restyle_stability() {
        let mut backend = backend();
        let id = create(
            &mut backend,
            702,
            WidgetKind::RichText,
            Some("The quick brown fox jumps over the lazy dog"),
        );
        let NativeWidget::RichText(view) = backend.widgets.get(&id).unwrap() else {
            panic!("expected RichText");
        };
        let buffer = view.view.buffer();

        // Place cursor at offset 10 and select 10..15 ("brown")
        let iter_start = buffer.iter_at_offset(10);
        let iter_end = buffer.iter_at_offset(15);
        buffer.select_range(&iter_start, &iter_end);
        let (sel_s, sel_e) = buffer.selection_bounds().expect("selection active");
        assert_eq!(sel_s.offset(), 10);
        assert_eq!(sel_e.offset(), 15);

        let runs1 = vec![
            TextRun::new(
                0..3,
                TextStyle::new()
                    .bold(true)
                    .fg_color(Color::rgb(255, 0, 0))
                    .scale(1.2),
            ),
            TextRun::new(
                4..9,
                TextStyle::new()
                    .italic(true)
                    .bg_color(Color::rgb(200, 200, 200))
                    .strikethrough(true),
            ),
            TextRun::new(
                10..15,
                TextStyle::new()
                    .underline(true)
                    .monospace(true)
                    .link("https://example.com"),
            ),
            TextRun::new(16..19, TextStyle::new().dimmed(true).paragraph_indent(2)),
        ];

        backend
            .set_rich_text_runs(id, &runs1)
            .expect("set rich text runs");

        // Verify tags exist in tag table
        let table = buffer.tag_table();
        assert!(table.size() >= 4, "tags registered in table");

        // Verify text was NOT altered
        let (b_start, b_end) = buffer.bounds();
        assert_eq!(
            buffer.text(&b_start, &b_end, true),
            "The quick brown fox jumps over the lazy dog"
        );

        // Verify selection was preserved during restyle
        let (sel_s_after, sel_e_after) = buffer.selection_bounds().expect("selection preserved");
        assert_eq!(sel_s_after.offset(), 10);
        assert_eq!(sel_e_after.offset(), 15);

        // Verify tags are applied to the text ranges
        let iter_zero = buffer.iter_at_offset(1);
        let tags_at_zero = iter_zero.tags();
        assert!(!tags_at_zero.is_empty(), "tag applied to range 0..3");

        // Second restyle: clear previous and apply new runs
        let runs2 = vec![TextRun::new(
            0..15,
            TextStyle::new().bold(true).monospace(true),
        )];
        backend
            .set_rich_text_runs(id, &runs2)
            .expect("restyle with new runs");

        // Verify text and selection still intact
        let (b_start2, b_end2) = buffer.bounds();
        assert_eq!(
            buffer.text(&b_start2, &b_end2, true),
            "The quick brown fox jumps over the lazy dog"
        );
        let (sel_s2, sel_e2) = buffer
            .selection_bounds()
            .expect("selection preserved after restyle 2");
        assert_eq!(sel_s2.offset(), 10);
        assert_eq!(sel_e2.offset(), 15);

        // Unsupported widget check
        let btn = create(&mut backend, 703, WidgetKind::Button, Some("Click"));
        let err = backend.set_rich_text_runs(btn, &runs2).unwrap_err();
        assert!(matches!(
            err,
            GuiError::UnsupportedWidget("set_rich_text_runs")
        ));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn rich_text_text_changed_event_and_selection() {
        let mut backend = backend();
        let id = create(
            &mut backend,
            704,
            WidgetKind::RichText,
            Some("Initial text"),
        );

        // Test set_text_selection
        backend
            .set_text_selection(id, 2, 7)
            .expect("set text selection");
        let view = match backend.widgets.get(&id).unwrap() {
            NativeWidget::RichText(v) => v.view.clone(),
            _ => panic!("expected RichText"),
        };
        let (s, e) = view.buffer().selection_bounds().expect("selection active");
        assert_eq!(s.offset(), 2);
        assert_eq!(e.offset(), 7);

        // Test set_text
        backend.set_text(id, "Updated text").expect("set text");
        let (start, end) = view.buffer().bounds();
        assert_eq!(view.buffer().text(&start, &end, true), "Updated text");
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn image_clipboard_texture_and_live_selection_round_trip() {
        let mut backend = backend();
        let id = create(&mut backend, 99124, WidgetKind::RichText, Some("🦀 alpha"));
        backend.set_text_selection(id, 2, 7).expect("select");
        assert_eq!(backend.text_selection(id).unwrap(), (2, 7));
        let pixels = vec![255, 0, 0, 255, 0, 255, 0, 255];
        let texture = gtk::gdk::MemoryTexture::new(
            2,
            1,
            gtk::gdk::MemoryFormat::R8g8b8a8,
            &gtk::glib::Bytes::from_owned(pixels.clone()),
            8,
        );
        gtk::gdk::Display::default()
            .expect("display")
            .clipboard()
            .set_texture(&texture);
        let actual = backend
            .paste_image_from_clipboard()
            .expect("read clipboard")
            .expect("texture");
        assert_eq!((actual.width, actual.height), (2, 1));
        assert_eq!(actual.rgba, pixels);
        assert!(matches!(
            backend.set_spell_check(id, true),
            Err(GuiError::UnsupportedCapability(_))
        ));
    }

    /// Punctuation tokens map to GDK key names and Ctrl++ parses as plus key.
    #[test]
    fn to_gtk_accelerator_maps_punctuation_and_plus() {
        assert_eq!(
            to_gtk_accelerator("Ctrl+`"),
            Some("<Primary>grave".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+~"),
            Some("<Primary>asciitilde".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+-"),
            Some("<Primary>minus".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+="),
            Some("<Primary>equal".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl++"),
            Some("<Primary>plus".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+Shift++"),
            Some("<Primary><Shift>plus".to_owned())
        );
        assert_eq!(to_gtk_accelerator("+"), Some("plus".to_owned()));
        assert_eq!(
            to_gtk_accelerator("Ctrl+["),
            Some("<Primary>bracketleft".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+]"),
            Some("<Primary>bracketright".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+\\"),
            Some("<Primary>backslash".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+;"),
            Some("<Primary>semicolon".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+'"),
            Some("<Primary>apostrophe".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+,"),
            Some("<Primary>comma".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+."),
            Some("<Primary>period".to_owned())
        );
        assert_eq!(
            to_gtk_accelerator("Ctrl+/"),
            Some("<Primary>slash".to_owned())
        );
        assert_eq!(to_gtk_accelerator("Ctrl+S"), Some("<Primary>S".to_owned()));
        assert_eq!(to_gtk_accelerator("Alt+F4"), Some("<Alt>F4".to_owned()));
        assert_eq!(to_gtk_accelerator("Esc"), Some("Escape".to_owned()));
        assert_eq!(to_gtk_accelerator("Escape"), Some("Escape".to_owned()));
        assert_eq!(to_gtk_accelerator("Enter"), Some("Return".to_owned()));
        assert_eq!(
            to_gtk_accelerator("Ctrl+Esc"),
            Some("<Primary>Escape".to_owned())
        );
    }

    /// Tests monospace font and placeholder text support on GTK backend.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn gtk_set_monospace_and_placeholder_text() {
        let mut backend = backend();
        let text_input = create(&mut backend, 91054, WidgetKind::TextInput, Some("Input"));
        let text_area = create(&mut backend, 91055, WidgetKind::TextArea, Some("Area"));
        let label = create(&mut backend, 91056, WidgetKind::Label, Some("Label"));
        let button = create(&mut backend, 91057, WidgetKind::Button, Some("Btn"));

        backend
            .set_placeholder_text(text_input, "Search here")
            .unwrap();
        backend.set_monospace(text_input, true).unwrap();
        backend.set_monospace(text_area, true).unwrap();
        backend.set_monospace(label, true).unwrap();
        backend.set_monospace(text_input, false).unwrap();

        assert!(matches!(
            backend.set_monospace(button, true),
            Err(GuiError::UnsupportedWidget("set_monospace"))
        ));
    }

    /// Backend::set_min_size sets size request, records floor, and (0, 0) resets it.
    #[test]
    fn set_min_size_records_floor_and_resets() {
        let mut backend = backend();
        let button = create(&mut backend, 91013, WidgetKind::Button, Some("MinBtn"));
        backend.set_min_size(button, 200, 100).unwrap();
        assert_eq!(backend.min_sizes.get(&button), Some(&(200, 100)));
        backend.set_min_size(button, 0, 0).unwrap();
        assert_eq!(backend.min_sizes.get(&button), None);
        assert!(matches!(
            backend.set_min_size(WidgetId(999999), 10, 10),
            Err(GuiError::WidgetNotFound(999999))
        ));
    }

    /// `tray_bytes_to_pixmap` converts square straight-alpha RGBA to
    /// network byte order ARGB32 pixmap (width, height, data), and refuses non-square or invalid buffers.
    #[test]
    fn tray_bytes_to_pixmap_converts_and_refuses_invalid() {
        // Empty bytes
        assert!(matches!(
            tray_bytes_to_pixmap(&[]),
            Err(GuiError::Backend(_))
        ));

        // Not a multiple of 4
        assert!(matches!(
            tray_bytes_to_pixmap(&[1, 2, 3, 4, 5, 6, 7]),
            Err(GuiError::Backend(_))
        ));

        // Multiple of 4 but non-square (8 bytes = 2 pixels)
        assert!(matches!(
            tray_bytes_to_pixmap(&[0; 8]),
            Err(GuiError::Backend(_))
        ));

        // Side exceeding 256 (257x257 pixels = 264,196 bytes)
        let oversized = vec![0u8; 257 * 257 * 4];
        assert!(matches!(
            tray_bytes_to_pixmap(&oversized),
            Err(GuiError::Backend(_))
        ));

        // Valid 2x2 square straight-alpha RGBA:
        // Pixel 0: R=255, G=0,   B=0,   A=255
        // Pixel 1: R=0,   G=255, B=0,   A=255
        // Pixel 2: R=0,   G=0,   B=255, A=255
        // Pixel 3: R=255, G=255, B=0,   A=128
        let rgba = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 128,
        ];
        let (w, h, argb) = tray_bytes_to_pixmap(&rgba).expect("valid 2x2 RGBA raster");
        assert_eq!(w, 2);
        assert_eq!(h, 2);
        // KDE SNI network byte order ARGB32: [A, R, G, B]
        let expected_argb = vec![
            255, 255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 128, 255, 255, 0,
        ];
        assert_eq!(argb, expected_argb);
    }

    /// `set_tray_icon_icon_impl` updates icon_bytes, refuses invalid payloads
    /// transactionally, restores default on None, and reports WidgetNotFound for unknown ID.
    #[test]
    fn tray_icon_set_icon_swaps_pixels_and_refuses_invalid() {
        if gtk::init().is_err() {
            return;
        }
        std::env::set_var("NATIVE_GUI_FORCE_STATUS_NOTIFIER_HOST", "1");

        let mut backend = GtkBackend::new(&format!(
            "dev.native_gui.tests.t{}.tray",
            std::process::id()
        ));
        let initial_red = [255, 0, 0, 255].repeat(4);
        let spec = TrayIconSpec::new(TrayIconId(701), "Tray Icon Test")
            .with_icon_bytes(initial_red.clone());

        backend
            .create_tray_icon_impl(&spec)
            .expect("create tray icon");
        assert_eq!(
            backend.tray_icon_bytes(TrayIconId(701)),
            Some(Some(initial_red.clone()))
        );

        // 1. Swap pixels to blue
        let blue = [0, 0, 255, 255].repeat(4);
        backend
            .set_tray_icon_icon_impl(TrayIconId(701), Some(blue.clone()))
            .expect("swap icon pixels to blue");
        assert_eq!(
            backend.tray_icon_bytes(TrayIconId(701)),
            Some(Some(blue.clone()))
        );

        // 2. Refusal with invalid payload leaves state unchanged (transactional)
        let refusal =
            backend.set_tray_icon_icon_impl(TrayIconId(701), Some(vec![1, 2, 3, 4, 5, 6, 7]));
        assert!(matches!(refusal, Err(GuiError::Backend(_))));
        assert_eq!(
            backend.tray_icon_bytes(TrayIconId(701)),
            Some(Some(blue.clone()))
        );

        // 3. None restores default
        backend
            .set_tray_icon_icon_impl(TrayIconId(701), None)
            .expect("restore default");
        assert_eq!(backend.tray_icon_bytes(TrayIconId(701)), Some(None));

        // 4. Missing ID returns WidgetNotFound
        assert!(matches!(
            backend.set_tray_icon_icon_impl(TrayIconId(9999), None),
            Err(GuiError::WidgetNotFound(9999))
        ));

        backend
            .destroy_tray_icon_impl(TrayIconId(701))
            .expect("destroy tray icon");
        assert_eq!(backend.tray_icon_bytes(TrayIconId(701)), None);

        std::env::remove_var("NATIVE_GUI_FORCE_STATUS_NOTIFIER_HOST");
    }

    /// Verify `Backend::apply_row_delta` native implementation for `DataGrid`:
    /// Insert, Update, Remove, Move, and Reorder operations.
    #[cfg(feature = "widgets-data")]
    fn verify_apply_row_delta_data_grid_crud_and_reorder() {
        use native_gui_core::widgets::{RowKey, RowOp, RowSet};

        let mut backend = backend();
        let id = create(&mut backend, 910, WidgetKind::DataGrid, None);

        let initial_rows = std::sync::Arc::new(vec![
            vec!["1".to_owned(), "Alice".to_owned()],
            vec!["2".to_owned(), "Bob".to_owned()],
            vec!["3".to_owned(), "Charlie".to_owned()],
        ]);
        backend
            .set_data_grid_rows(id, initial_rows)
            .expect("initial grid rows");

        let (model_rc, area) = match backend.widgets.get(&id).unwrap() {
            NativeWidget::DataGrid(g) => (Rc::clone(&g.model), g.area.clone()),
            _ => panic!("expected DataGrid"),
        };
        assert_eq!(model_rc.borrow().as_ref().unwrap().row_count(), 3);
        assert_eq!(area.content_height(), 72);

        // 1. Insert at index 1
        let insert_op = RowOp::Insert {
            index: 1,
            row: RowSet::new(15, &["1.5", "Alex"]),
        };
        backend
            .apply_row_delta(id, &[insert_op])
            .expect("insert row delta");
        {
            let model = model_rc.borrow();
            let m = model.as_ref().unwrap();
            assert_eq!(m.row_count(), 4);
            assert_eq!(m.value_at(0, 1), "Alice");
            assert_eq!(m.value_at(1, 1), "Alex");
            assert_eq!(m.value_at(2, 1), "Bob");
            assert_eq!(m.value_at(3, 1), "Charlie");
        }
        assert_eq!(area.content_height(), 96);

        // 2. Update at index 2 (Bob -> Robert)
        let update_op = RowOp::Update {
            index: 2,
            row: RowSet::new(2, &["2", "Robert"]),
        };
        backend
            .apply_row_delta(id, &[update_op])
            .expect("update row delta");
        {
            let model = model_rc.borrow();
            let m = model.as_ref().unwrap();
            assert_eq!(m.row_count(), 4);
            assert_eq!(m.value_at(2, 1), "Robert");
        }

        // 3. Remove at index 0 (key 1)
        let remove_op = RowOp::Remove {
            index: 0,
            key: RowKey(1),
        };
        backend
            .apply_row_delta(id, &[remove_op])
            .expect("remove row delta");
        {
            let model = model_rc.borrow();
            let m = model.as_ref().unwrap();
            assert_eq!(m.row_count(), 3);
            assert_eq!(m.value_at(0, 1), "Alex");
            assert_eq!(m.value_at(1, 1), "Robert");
            assert_eq!(m.value_at(2, 1), "Charlie");
        }
        assert_eq!(area.content_height(), 72);

        // 4. Move from index 2 to index 0 (Charlie moves to top)
        let move_op = RowOp::Move {
            from_index: 2,
            to_index: 0,
            key: RowKey(3),
        };
        backend
            .apply_row_delta(id, &[move_op])
            .expect("move row delta");
        {
            let model = model_rc.borrow();
            let m = model.as_ref().unwrap();
            assert_eq!(m.row_count(), 3);
            assert_eq!(m.value_at(0, 1), "Charlie");
            assert_eq!(m.value_at(1, 1), "Alex");
            assert_eq!(m.value_at(2, 1), "Robert");
        }

        // 5. Reorder with permutation [2, 0, 1] -> Robert, Charlie, Alex
        let reorder_op = RowOp::Reorder {
            order: vec![2, 0, 1],
        };
        backend
            .apply_row_delta(id, &[reorder_op])
            .expect("reorder row delta");
        {
            let model = model_rc.borrow();
            let m = model.as_ref().unwrap();
            assert_eq!(m.row_count(), 3);
            assert_eq!(m.value_at(0, 1), "Robert");
            assert_eq!(m.value_at(1, 1), "Charlie");
            assert_eq!(m.value_at(2, 1), "Alex");
        }
    }

    /// Verify `Backend::apply_row_delta` incremental updates on `DataList`.
    #[cfg(feature = "widgets-data")]
    fn verify_apply_row_delta_data_list_incremental_updates() {
        use native_gui_core::widgets::{RowKey, RowOp, RowSet};

        let mut backend = backend();
        let id = create(&mut backend, 911, WidgetKind::DataList, None);

        backend
            .set_data_list_items(
                id,
                &["Alpha".to_owned(), "Bravo".to_owned(), "Charlie".to_owned()],
            )
            .expect("seed items");

        let list = backend.widgets[&id].list_box().cloned().expect("list box");
        assert_eq!(
            row_contents(&list),
            vec![vec!["Alpha"], vec!["Bravo"], vec!["Charlie"]]
        );

        // 1. Insert at index 1
        backend
            .apply_row_delta(
                id,
                &[RowOp::Insert {
                    index: 1,
                    row: RowSet::new(15, &["Avocado"]),
                }],
            )
            .expect("insert");
        assert_eq!(
            row_contents(&list),
            vec![
                vec!["Alpha"],
                vec!["Avocado"],
                vec!["Bravo"],
                vec!["Charlie"]
            ]
        );

        // 2. Update at index 2 (Bravo -> Blueberry)
        backend
            .apply_row_delta(
                id,
                &[RowOp::Update {
                    index: 2,
                    row: RowSet::new(20, &["Blueberry"]),
                }],
            )
            .expect("update");
        assert_eq!(
            row_contents(&list),
            vec![
                vec!["Alpha"],
                vec!["Avocado"],
                vec!["Blueberry"],
                vec!["Charlie"]
            ]
        );

        // 3. Remove at index 0
        backend
            .apply_row_delta(
                id,
                &[RowOp::Remove {
                    index: 0,
                    key: RowKey(1),
                }],
            )
            .expect("remove");
        assert_eq!(
            row_contents(&list),
            vec![vec!["Avocado"], vec!["Blueberry"], vec!["Charlie"]]
        );

        // 4. Move from index 2 to index 0
        backend
            .apply_row_delta(
                id,
                &[RowOp::Move {
                    from_index: 2,
                    to_index: 0,
                    key: RowKey(3),
                }],
            )
            .expect("move");
        assert_eq!(
            row_contents(&list),
            vec![vec!["Charlie"], vec!["Avocado"], vec!["Blueberry"]]
        );

        // 5. Reorder [1, 2, 0] -> Avocado, Blueberry, Charlie
        backend
            .apply_row_delta(
                id,
                &[RowOp::Reorder {
                    order: vec![1, 2, 0],
                }],
            )
            .expect("reorder");
        assert_eq!(
            row_contents(&list),
            vec![vec!["Avocado"], vec!["Blueberry"], vec!["Charlie"]]
        );
    }

    /// Verify `Backend::apply_row_delta` incremental updates on columned `ListView`.
    #[cfg(feature = "widgets-data")]
    fn verify_apply_row_delta_list_view_columned_incremental_updates() {
        use native_gui_core::widgets::{RowKey, RowOp, RowSet};

        let mut backend = backend();
        let id = create(&mut backend, 912, WidgetKind::ListView, None);

        let cols = vec![
            ColumnSpec::new("ID").with_width(80),
            ColumnSpec::new("Color").with_width(120),
        ];
        backend.set_list_columns(id, &cols).expect("set columns");
        backend
            .set_list_rows(
                id,
                &[
                    vec!["1".to_owned(), "Red".to_owned()],
                    vec!["2".to_owned(), "Green".to_owned()],
                    vec!["3".to_owned(), "Blue".to_owned()],
                ],
            )
            .expect("set rows");

        let list = backend.widgets[&id].list_box().cloned().expect("list box");
        assert_eq!(
            row_contents(&list),
            vec![vec!["1", "Red"], vec!["2", "Green"], vec!["3", "Blue"],]
        );
        assert!(list.row_at_index(0).unwrap().header().is_some());

        // 1. Insert at index 0
        backend
            .apply_row_delta(
                id,
                &[RowOp::Insert {
                    index: 0,
                    row: RowSet::new(10, &["0", "Black"]),
                }],
            )
            .expect("insert");
        assert_eq!(
            row_contents(&list),
            vec![
                vec!["0", "Black"],
                vec!["1", "Red"],
                vec!["2", "Green"],
                vec!["3", "Blue"],
            ]
        );
        assert!(list.row_at_index(0).unwrap().header().is_some());
        assert!(list.row_at_index(1).unwrap().header().is_none());

        // 2. Update at index 1
        backend
            .apply_row_delta(
                id,
                &[RowOp::Update {
                    index: 1,
                    row: RowSet::new(1, &["1", "Crimson"]),
                }],
            )
            .expect("update");
        assert_eq!(
            row_contents(&list),
            vec![
                vec!["0", "Black"],
                vec!["1", "Crimson"],
                vec!["2", "Green"],
                vec!["3", "Blue"],
            ]
        );

        // 3. Remove at index 0
        backend
            .apply_row_delta(
                id,
                &[RowOp::Remove {
                    index: 0,
                    key: RowKey(10),
                }],
            )
            .expect("remove");
        assert_eq!(
            row_contents(&list),
            vec![vec!["1", "Crimson"], vec!["2", "Green"], vec!["3", "Blue"],]
        );
        assert!(list.row_at_index(0).unwrap().header().is_some());

        // 4. Move index 2 to index 0 (Blue moves to top)
        backend
            .apply_row_delta(
                id,
                &[RowOp::Move {
                    from_index: 2,
                    to_index: 0,
                    key: RowKey(3),
                }],
            )
            .expect("move");
        assert_eq!(
            row_contents(&list),
            vec![vec!["3", "Blue"], vec!["1", "Crimson"], vec!["2", "Green"],]
        );
        assert!(list.row_at_index(0).unwrap().header().is_some());
        assert!(list.row_at_index(1).unwrap().header().is_none());

        // 5. Reorder [2, 0, 1] -> Green, Blue, Crimson
        backend
            .apply_row_delta(
                id,
                &[RowOp::Reorder {
                    order: vec![2, 0, 1],
                }],
            )
            .expect("reorder");
        assert_eq!(
            row_contents(&list),
            vec![vec!["2", "Green"], vec!["3", "Blue"], vec!["1", "Crimson"],]
        );
        assert!(list.row_at_index(0).unwrap().header().is_some());
    }

    /// Verify `Backend::apply_row_delta` error paths for missing/unsupported widgets.
    fn verify_apply_row_delta_unsupported_widget_and_not_found() {
        let mut backend = backend();
        let button_id = create(&mut backend, 913, WidgetKind::Button, Some("Click"));

        // Missing widget returns WidgetNotFound
        assert!(matches!(
            backend.apply_row_delta(WidgetId(9999), &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));

        // Unsupported widget returns UnsupportedWidget
        assert!(matches!(
            backend.apply_row_delta(button_id, &[]),
            Err(GuiError::UnsupportedWidget("apply_row_delta"))
        ));
    }

    /// Verify `Backend::apply_row_delta` native implementation across DataGrid, DataList, and
    /// ListView.
    #[test]
    fn gtk_backend_apply_row_delta_contract() {
        #[cfg(feature = "widgets-data")]
        {
            verify_apply_row_delta_data_grid_crud_and_reorder();
            verify_apply_row_delta_data_list_incremental_updates();
            verify_apply_row_delta_list_view_columned_incremental_updates();
        }
        verify_apply_row_delta_unsupported_widget_and_not_found();
    }

    /// Verify all feature-gated `Backend` stubs honor `WidgetNotFound` before
    /// `UnsupportedWidget` under `--no-default-features`, single-feature slices, and `full`.
    #[test]
    fn gtk_backend_feature_stubs_check_widget_not_found_before_unsupported_b1718() {
        let mut backend = backend();
        let missing = WidgetId(9999);
        let button_id = create(&mut backend, 914, WidgetKind::Button, Some("Button"));

        let grid_model = || {
            Box::new(native_gui_core::widgets::SimpleDataGridModel { rows: Vec::new() })
                as Box<dyn native_gui_core::widgets::DataGridModel>
        };
        let empty_rows = std::sync::Arc::new(Vec::new());
        let color_data = ColorDialogData::default();
        let font_data = FontDialogData::new(native_gui_core::FontDescriptor::new("Sans", 12.0));
        let scene = CanvasScene::new(100.0, 100.0);
        let surface = CanvasSurface::from_rgba(1, 1, vec![0; 4]).expect("surface");

        // Missing widget must always yield WidgetNotFound(9999), never UnsupportedWidget.
        assert!(matches!(
            backend.set_combo_box_items(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_tab_items(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_selected_indices(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_list_items(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_list_columns(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_list_rows(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.apply_row_delta(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_grid_rows(missing, std::sync::Arc::clone(&empty_rows)),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_grid_model(missing, grid_model()),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_grid_row_height(missing, 0, 24),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_grid_col_width(missing, 0, 120),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_grid_frozen_panes(missing, 0, 0),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_data_grid_selection(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_tree_items(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_text_completion_items(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_rich_text_runs(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_rich_text_images(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_placeholder_text(missing, "hint"),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_file_chooser_mode(missing, FileChooserMode::OpenFile),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_color_dialog_data(missing, &color_data),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_font_dialog_data(missing, &font_data),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_calendar_selected_dates(missing, &[]),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.draw_demo_cube(missing),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_canvas_scene(missing, &scene),
            Err(GuiError::WidgetNotFound(9999))
        ));
        assert!(matches!(
            backend.set_canvas_surface(missing, &surface),
            Err(GuiError::WidgetNotFound(9999))
        ));

        // Existing incompatible widget yields UnsupportedWidget (or UnsupportedCapability for
        // data_grid_metrics when `widgets-data` is enabled).
        assert!(matches!(
            backend.set_combo_box_items(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_combo_box_items"))
        ));
        assert!(matches!(
            backend.set_tab_items(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_tab_items"))
        ));
        assert!(matches!(
            backend.set_selected_indices(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_selected_indices"))
        ));
        assert!(matches!(
            backend.set_data_list_items(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_data_list_items"))
        ));
        assert!(matches!(
            backend.set_list_columns(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_list_columns"))
        ));
        assert!(matches!(
            backend.set_list_rows(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_list_rows"))
        ));
        assert!(matches!(
            backend.apply_row_delta(button_id, &[]),
            Err(GuiError::UnsupportedWidget("apply_row_delta"))
        ));
        assert!(matches!(
            backend.set_data_grid_rows(button_id, empty_rows),
            Err(GuiError::UnsupportedWidget("set_data_grid_rows"))
        ));
        assert!(matches!(
            backend.set_data_grid_model(button_id, grid_model()),
            Err(GuiError::UnsupportedWidget("set_data_grid_model"))
        ));
        #[cfg(feature = "widgets-data")]
        assert!(matches!(
            backend.set_data_grid_row_height(button_id, 0, 24),
            Err(GuiError::UnsupportedCapability(ref cap)) if cap == "data_grid_metrics"
        ));
        #[cfg(not(feature = "widgets-data"))]
        assert!(matches!(
            backend.set_data_grid_row_height(button_id, 0, 24),
            Err(GuiError::UnsupportedWidget("set_data_grid_row_height"))
        ));
        assert!(matches!(
            backend.set_data_grid_col_width(button_id, 0, 120),
            Err(GuiError::UnsupportedWidget("set_data_grid_col_width"))
        ));
        assert!(matches!(
            backend.set_data_grid_frozen_panes(button_id, 0, 0),
            Err(GuiError::UnsupportedWidget("set_data_grid_frozen_panes"))
        ));
        assert!(matches!(
            backend.set_data_grid_selection(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_data_grid_selection"))
        ));
        assert!(matches!(
            backend.set_tree_items(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_tree_items"))
        ));
        assert!(matches!(
            backend.set_text_completion_items(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_text_completion_items"))
        ));
        assert!(matches!(
            backend.set_rich_text_runs(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_rich_text_runs"))
        ));
        assert!(matches!(
            backend.set_rich_text_images(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_rich_text_images"))
        ));
        assert!(matches!(
            backend.set_placeholder_text(button_id, "hint"),
            Err(GuiError::UnsupportedWidget("set_placeholder_text"))
        ));
        assert!(matches!(
            backend.set_file_chooser_mode(button_id, FileChooserMode::OpenFile),
            Err(GuiError::UnsupportedWidget("set_file_chooser_mode"))
        ));
        assert!(matches!(
            backend.set_color_dialog_data(button_id, &color_data),
            Err(GuiError::UnsupportedWidget("set_color_dialog_data"))
        ));
        assert!(matches!(
            backend.set_font_dialog_data(button_id, &font_data),
            Err(GuiError::UnsupportedWidget("set_font_dialog_data"))
        ));
        assert!(matches!(
            backend.set_calendar_selected_dates(button_id, &[]),
            Err(GuiError::UnsupportedWidget("set_calendar_selected_dates"))
        ));
        assert!(matches!(
            backend.draw_demo_cube(button_id),
            Err(GuiError::UnsupportedWidget("draw_demo_cube"))
        ));
        assert!(matches!(
            backend.set_canvas_scene(button_id, &scene),
            Err(GuiError::UnsupportedWidget("set_canvas_scene"))
        ));
        assert!(matches!(
            backend.set_canvas_surface(button_id, &surface),
            Err(GuiError::UnsupportedWidget("set_canvas_surface"))
        ));
    }

    /// Verify GTK4 `ColorDialog` widget creation and data setter contract.
    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn gtk_backend_color_dialog_contract() {
        let mut backend = backend();
        let missing_id = WidgetId(999);
        let data = ColorDialogData::new(Rgba::rgb(255, 0, 0));
        assert!(matches!(
            backend.set_color_dialog_data(missing_id, &data),
            Err(GuiError::WidgetNotFound(999))
        ));

        let button_id = create(
            &mut backend,
            101,
            WidgetKind::Button,
            Some("Regular Button"),
        );
        assert!(matches!(
            backend.set_color_dialog_data(button_id, &data),
            Err(GuiError::UnsupportedWidget("set_color_dialog_data"))
        ));

        let color_id = create(
            &mut backend,
            102,
            WidgetKind::ColorDialog,
            Some("Choose color…"),
        );
        let widget = backend.widgets.get(&color_id).expect("color dialog exists");
        assert_eq!(widget.kind(), WidgetKind::ColorDialog);

        assert!(backend.set_color_dialog_data(color_id, &data).is_ok());
        let stored = backend
            .color_dialog_data
            .borrow()
            .get(&color_id)
            .cloned()
            .expect("stored color data");
        assert_eq!(stored.initial, Rgba::rgb(255, 0, 0));
    }

    /// Verify GTK4 `FontDialog` widget creation and data setter contract.
    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn gtk_backend_font_dialog_contract() {
        let mut backend = backend();
        let missing_id = WidgetId(999);
        let data = FontDialogData::new(FontDescriptor::new("Sans", 14.0));
        assert!(matches!(
            backend.set_font_dialog_data(missing_id, &data),
            Err(GuiError::WidgetNotFound(999))
        ));

        let label_id = create(&mut backend, 201, WidgetKind::Label, Some("Label"));
        assert!(matches!(
            backend.set_font_dialog_data(label_id, &data),
            Err(GuiError::UnsupportedWidget("set_font_dialog_data"))
        ));

        let font_id = create(
            &mut backend,
            202,
            WidgetKind::FontDialog,
            Some("Choose font…"),
        );
        let widget = backend.widgets.get(&font_id).expect("font dialog exists");
        assert_eq!(widget.kind(), WidgetKind::FontDialog);

        assert!(backend.set_font_dialog_data(font_id, &data).is_ok());
        let stored = backend
            .font_dialog_data
            .borrow()
            .get(&font_id)
            .cloned()
            .expect("stored font data");
        assert_eq!(stored.initial.family, "Sans");
        assert_eq!(stored.initial.size_pt, 14.0);
    }

    #[test]
    fn test_gtk_window_capabilities_and_refusals() {
        let mut backend = GtkBackend::new("org.native_gui.test.window_caps");
        let caps = backend.window_capabilities();
        assert!(caps.undecorated, "GTK4 supports undecorated windows");
        assert!(caps.transient_ownership, "GTK4 supports set_transient_for");
        assert!(
            caps.uniform_translucency,
            "GTK4 supports window set_opacity"
        );
        assert!(!caps.always_on_top, "GTK4 does not expose always_on_top");
        assert!(
            !caps.shape_rounded,
            "GTK4 window manager manages border shapes"
        );
        assert!(
            !caps.anchored_popups,
            "GTK popups use separate popover lane"
        );

        // Rejection on unknown widget
        let unknown_id = WidgetId(9100);
        let opts = WindowOptions::default();
        assert!(matches!(
            backend.set_window_options(unknown_id, &opts),
            Err(GuiError::WidgetNotFound(9100))
        ));

        // Rejection on non-window widget
        let btn_id = create(&mut backend, 9101, WidgetKind::Button, Some("Click"));
        assert!(matches!(
            backend.set_window_options(btn_id, &opts),
            Err(GuiError::UnsupportedWidget("set_window_options"))
        ));

        // Refusal of always-on-top
        let win_id = create(
            &mut backend,
            9102,
            WidgetKind::Window,
            Some("Extended Window"),
        );
        let top_opts = WindowOptions {
            stacking: Stacking::AlwaysOnTop,
            ..Default::default()
        };
        assert!(matches!(
            backend.set_window_options(win_id, &top_opts),
            Err(GuiError::UnsupportedCapability(cap)) if cap == "window_always_on_top"
        ));

        // Refusal of rounded shape
        let shape_opts = WindowOptions {
            shape: WindowShape::Rounded { radius: 8 },
            ..Default::default()
        };
        assert!(matches!(
            backend.set_window_options(win_id, &shape_opts),
            Err(GuiError::UnsupportedCapability(cap)) if cap == "window_shape_rounded"
        ));

        // Dismiss popup
        assert!(backend.dismiss_popup(win_id).is_ok());
    }

    #[test]
    fn test_gtk_window_options_application() {
        let mut backend = GtkBackend::new("org.native_gui.test.window_options");
        let parent_win = create(
            &mut backend,
            9110,
            WidgetKind::Window,
            Some("Parent Window"),
        );
        let child_win = create(&mut backend, 9111, WidgetKind::Window, Some("Child Window"));

        let opts = WindowOptions {
            transient_for: Some(parent_win),
            decorations: false,
            opacity: 0.85,
            ..Default::default()
        };

        assert!(backend.set_window_options(child_win, &opts).is_ok());
        let recorded = backend.window_options(child_win).expect("recorded options");
        assert_eq!(recorded.transient_for, Some(parent_win));
        assert!(!recorded.decorations);
        assert!((recorded.opacity - 0.85).abs() < f32::EPSILON);

        // Verify transient parent link
        assert_eq!(backend.transient_parents.get(&child_win), Some(&parent_win));

        // Verify removing window clears options and transient link
        assert!(backend.remove(child_win).is_ok());
        assert!(backend.window_options(child_win).is_none());
        assert!(!backend.transient_parents.contains_key(&child_win));
    }

    #[test]
    fn test_gtk_timer_capabilities_and_oneshot() {
        let mut backend = GtkBackend::new("org.native_gui.test.timer_oneshot");
        let caps = backend.timer_capabilities();
        assert!(caps.timers);
        assert!(caps.widget_timers);

        let timer_id = TimerId(1001);
        let spec = TimerSpec {
            first_delay: std::time::Duration::from_millis(5),
            interval: None,
            coalesce: true,
        };

        assert!(backend.start_timer(timer_id, spec).is_ok());
        assert!(backend.timers.contains_key(&timer_id));

        // Duplicate timer returns error
        assert!(backend.start_timer(timer_id, spec).is_err());

        // Wait past deadline and poll event
        std::thread::sleep(std::time::Duration::from_millis(15));
        let event = backend.poll_event().expect("poll_event").expect("event");
        match event {
            UiEvent::TimerFired {
                timer,
                elapsed,
                missed,
            } => {
                assert_eq!(timer, timer_id);
                assert!(elapsed >= std::time::Duration::from_millis(5));
                assert_eq!(missed, 0);
            }
            other => panic!("expected TimerFired, got {other:?}"),
        }

        // Oneshot timer is auto-removed
        assert!(!backend.timers.contains_key(&timer_id));

        // Cancelling completed timer fails
        assert!(backend.cancel_timer(timer_id).is_err());
    }

    #[test]
    fn test_gtk_timer_repeating_and_cancel() {
        let mut backend = GtkBackend::new("org.native_gui.test.timer_repeating");
        let timer_id = TimerId(1002);
        let spec = TimerSpec {
            first_delay: std::time::Duration::from_millis(5),
            interval: Some(std::time::Duration::from_millis(5)),
            coalesce: true,
        };

        assert!(backend.start_timer(timer_id, spec).is_ok());

        // Wait and service
        std::thread::sleep(std::time::Duration::from_millis(25));
        backend.service_due_timers().expect("service");
        let event = backend
            .events
            .borrow_mut()
            .pop_front()
            .expect("fired event");
        match event {
            UiEvent::TimerFired { timer, missed, .. } => {
                assert_eq!(timer, timer_id);
                assert!(missed >= 1, "missed ticks coalesced");
            }
            other => panic!("expected TimerFired, got {other:?}"),
        }

        // Repeating timer is still active
        assert!(backend.timers.contains_key(&timer_id));

        // Cancel timer
        assert!(backend.cancel_timer(timer_id).is_ok());
        assert!(!backend.timers.contains_key(&timer_id));
    }

    #[test]
    fn test_gtk_timer_widget_scoped_lifecycle() {
        let mut backend = GtkBackend::new("org.native_gui.test.timer_widget_scope");
        let win = create(&mut backend, 9120, WidgetKind::Window, Some("Timer Host"));

        let timer_remove = TimerId(1003);
        let timer_hide = TimerId(1004);

        let spec = TimerSpec {
            first_delay: std::time::Duration::from_millis(50),
            interval: Some(std::time::Duration::from_millis(50)),
            coalesce: true,
        };

        // Unknown widget rejection
        assert!(backend
            .start_widget_timer(timer_remove, WidgetId(9999), spec, TimerStopPolicy::Remove)
            .is_err());

        // Start Remove policy timer and RemoveOrHide policy timer
        assert!(backend
            .start_widget_timer(timer_remove, win, spec, TimerStopPolicy::Remove)
            .is_ok());
        assert!(backend
            .start_widget_timer(timer_hide, win, spec, TimerStopPolicy::RemoveOrHide)
            .is_ok());

        assert_eq!(backend.timers.len(), 2);

        // Hiding window removes RemoveOrHide timer, keeps Remove timer
        assert!(backend.hide(win).is_ok());
        assert!(backend.timers.contains_key(&timer_remove));
        assert!(!backend.timers.contains_key(&timer_hide));

        // Removing window removes Remove timer
        assert!(backend.remove(win).is_ok());
        assert!(!backend.timers.contains_key(&timer_remove));
    }

    #[test]
    fn test_b1236_gtk_frame_pacing_and_gdk_frame_timings() {
        let mut backend = backend();
        let win = create(&mut backend, 1, WidgetKind::Window, Some("Test"));
        // Prior to being mapped/realized, frame_clock() is None and reports an error
        let pre_show = backend.frame_pacing_timings(win);
        assert!(
            pre_show.is_err(),
            "unmapped window should not have an active frame clock"
        );

        assert!(backend.show(win).is_ok());

        // Request a paint and pump main loop to realize and initiate frame clock
        if let Some(NativeWidget::Window(w)) = backend.widgets.get(&win) {
            w.queue_draw();
            if let Some(clock) = w.frame_clock() {
                clock.request_phase(gtk::gdk::FrameClockPhase::PAINT);
            }
        }

        let context = gtk::glib::MainContext::default();
        for _ in 0..50 {
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let report = backend.frame_pacing_timings(win);
        assert!(
            report.is_ok(),
            "frame_pacing_timings must succeed on shown window: {:?}",
            report.err()
        );
        let report = report.unwrap();
        assert!(report.sample_count > 0, "must collect frame timing samples");
        assert!(report.presented_frames > 0, "must record presented frames");
        assert_eq!(
            report.sample_count,
            report.presented_frames + report.dropped_frames
        );
        assert!(
            report.interval_p50_ms > 0.0,
            "p50 interval must be non-zero"
        );
        assert!(report.current_frame_counter >= 0);
    }

    #[test]
    fn gtk_set_font_applies_and_cleans_up() {
        use gtk::prelude::*;

        let mut backend = backend();
        let baseline_providers = backend.active_css_provider_count();

        let label_id = create(&mut backend, 9201, WidgetKind::Label, Some("Font sample"));
        let desc = native_gui_core::FontDescriptor::new("Sans", 20.0);
        backend
            .set_font(label_id, Some(&desc))
            .expect("set label font");
        assert_eq!(
            backend.active_css_provider_count(),
            baseline_providers + 1,
            "set_font must register one widget CSS provider"
        );
        let font_class = format!("native-gui-wfont-{}", label_id.0);
        assert!(
            backend
                .widgets
                .get(&label_id)
                .unwrap()
                .widget()
                .has_css_class(&font_class),
            "label should gain custom font CSS class"
        );

        backend.set_font(label_id, None).expect("clear label font");
        assert_eq!(
            backend.active_css_provider_count(),
            baseline_providers,
            "clearing set_font(None) must remove CSS provider without leak"
        );
        assert!(!backend
            .widgets
            .get(&label_id)
            .unwrap()
            .widget()
            .has_css_class(&font_class),);

        backend
            .set_font(label_id, Some(&desc))
            .expect("reapply label font");
        assert_eq!(backend.active_css_provider_count(), baseline_providers + 1);
        backend.remove(label_id).expect("remove label");
        assert_eq!(
            backend.active_css_provider_count(),
            baseline_providers,
            "removing widget must drop custom font CSS provider"
        );
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn gtk_row_icons_apply_and_clean_up() {
        use gtk::prelude::*;

        let mut backend = backend();
        let row_icon_tags = |list: &gtk::ListBox| -> Vec<Option<String>> {
            let mut tags = Vec::new();
            let mut child = list.first_child();
            while let Some(c) = child {
                if let Some(row) = c.downcast_ref::<gtk::ListBoxRow>() {
                    tags.push(
                        row.child()
                            .and_then(|content| row_content_icon_tag(&content)),
                    );
                }
                child = c.next_sibling();
            }
            tags
        };

        let list_id = create(&mut backend, 9202, WidgetKind::DataList, None);
        backend
            .set_data_list_items(list_id, &["Home".to_owned(), "notes.txt".to_owned()])
            .expect("set items");
        backend
            .set_row_icons(list_id, &[Some(IconRole::Home), Some(IconRole::File)])
            .expect("set DataList row icons");
        let list = match backend.widgets.get(&list_id).unwrap() {
            NativeWidget::DataList(dl) => dl.list.clone(),
            _ => panic!("expected DataList"),
        };
        assert_eq!(
            row_icon_tags(&list),
            vec![Some("home".to_owned()), Some("file".to_owned())]
        );

        backend
            .set_row_icons(list_id, &[])
            .expect("clear DataList row icons");
        assert_eq!(row_icon_tags(&list), vec![None, None]);

        let grid_id = create(&mut backend, 9203, WidgetKind::ListView, None);
        backend
            .set_list_columns(grid_id, &[ColumnSpec::new("Name"), ColumnSpec::new("Size")])
            .expect("set columns");
        backend
            .set_list_rows(
                grid_id,
                &[
                    vec!["Documents".to_owned(), "-".to_owned()],
                    vec!["budget.csv".to_owned(), "1 KB".to_owned()],
                ],
            )
            .expect("set rows");
        backend
            .set_row_icons(grid_id, &[Some(IconRole::Folder), Some(IconRole::File)])
            .expect("set ListView row icons");
        let grid = match backend.widgets.get(&grid_id).unwrap() {
            NativeWidget::ListView(lv) => lv.list.clone(),
            _ => panic!("expected ListView"),
        };
        assert_eq!(
            row_icon_tags(&grid),
            vec![Some("folder".to_owned()), Some("file".to_owned())]
        );
        backend
            .set_row_icons(grid_id, &[])
            .expect("clear ListView icons");
        assert_eq!(row_icon_tags(&grid), vec![None, None]);
    }
}

/// Typed default for the GTK lane.
///
/// The substrate spike proves the pattern in Mock and on Win32; GTK carries
/// a conservative capability default until its lane verifies real hosting, so a
/// request against GTK never silently pretends to work. The arm uses no GTK
/// APIs, so it compiles for the Linux CI lane from any host.
#[cfg(feature = "property-grid")]
impl native_gui_core::advanced::PropertyGridBackend for GtkBackend {
    fn property_grid_capabilities(&self) -> native_gui_core::advanced::PropertyGridCapabilities {
        native_gui_core::advanced::PropertyGridCapabilities {
            supported: false,
            portable: false,
            engine: None,
            native_editors: false,
            virtualization: false,
        }
    }

    fn bind_property_model(
        &mut self,
        host: native_gui_core::WidgetId,
        _model: &native_gui_core::properties::PropertyModel,
    ) -> native_gui_core::error::GuiResult<()> {
        let _ = host;
        Err(native_gui_core::error::GuiError::UnsupportedCapability(
            "property_grid_gtk_pending".to_owned(),
        ))
    }

    fn set_property_value(
        &mut self,
        host: native_gui_core::WidgetId,
        _id: native_gui_core::properties::PropertyId,
        _value: &native_gui_core::properties::PropertyValue,
    ) -> native_gui_core::error::GuiResult<()> {
        let _ = host;
        Err(native_gui_core::error::GuiError::UnsupportedCapability(
            "property_grid_gtk_pending".to_owned(),
        ))
    }

    fn refresh_property_grid(
        &mut self,
        host: native_gui_core::WidgetId,
    ) -> native_gui_core::error::GuiResult<()> {
        let _ = host;
        Err(native_gui_core::error::GuiError::UnsupportedCapability(
            "property_grid_gtk_pending".to_owned(),
        ))
    }
}
