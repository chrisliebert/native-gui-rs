//! Containers-family renderers: Separator, GroupBox, SplitPane, AlertDialog,
//! Toolbar, and the Calendar month grid.

#[cfg(feature = "widgets-containers")]
use native_gui_core::AlertLevel;
#[cfg(feature = "widgets-pickers")]
use native_gui_core::{CalendarDate, CalendarFirstDayOfWeek};
use native_gui_core::{LabelAlignment, ToolDisplay, ToolbarItem, ToolbarOrientation, WidgetSpec};

#[cfg(feature = "widgets-pickers")]
use crate::render::fit;
#[cfg(feature = "widgets-containers")]
use crate::render::{wrap_lines, MUTED_FG};
use crate::render::{Painter, Rect};

/// Draws a horizontal or vertical `Separator`.
#[cfg(feature = "widgets-containers")]
pub(crate) fn draw_separator(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.muted_style(spec);
    if rect.width >= rect.height {
        let row = rect.row + rect.height.saturating_sub(1) / 2;
        for col in rect.col..rect.right() {
            painter.grid.put(row, col, '-', style);
        }
    } else {
        let col = rect.col + rect.width.saturating_sub(1) / 2;
        for row in rect.row..rect.bottom() {
            painter.grid.put(row, col, '|', style);
        }
    }
}

/// Draws a `GroupBox` with a titled border around its flow children.
#[cfg(feature = "widgets-containers")]
pub(crate) fn draw_group_box(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    painter.draw_box(rect, style.with_fg(MUTED_FG), spec.text.as_deref());
    let inner = rect.inset(1);
    if painter.children_of(spec.id).is_empty() {
        painter.put_line(
            inner,
            0,
            "(group)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
    } else {
        painter.draw_children(spec, inner);
    }
}

/// Draws a `SplitPane` with a divider and two child panes.
#[cfg(feature = "widgets-containers")]
pub(crate) fn draw_split_pane(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.muted_style(spec);
    let ratio = spec.split_ratio.unwrap_or(50).clamp(1, 99) as usize;
    let children: Vec<_> = painter.children_of(spec.id).to_vec();
    if rect.width < 3 || rect.height < 3 {
        painter.draw_children(spec, rect);
        return;
    }

    if rect.width >= rect.height {
        let divider = rect.col + (rect.width * ratio / 100).clamp(1, rect.width - 2);
        for row in rect.row..rect.bottom() {
            painter.grid.put(row, divider, '|', style);
        }
        let left = Rect::new(rect.row, rect.col, divider - rect.col, rect.height);
        let right = Rect::new(
            rect.row,
            divider + 1,
            rect.right().saturating_sub(divider + 1),
            rect.height,
        );
        draw_pane(painter, spec, children.first().copied(), left, "(pane 1)");
        draw_pane(painter, spec, children.get(1).copied(), right, "(pane 2)");
    } else {
        let divider = rect.row + (rect.height * ratio / 100).clamp(1, rect.height - 2);
        for col in rect.col..rect.right() {
            painter.grid.put(divider, col, '-', style);
        }
        let top = Rect::new(rect.row, rect.col, rect.width, divider - rect.row);
        let bottom = Rect::new(
            divider + 1,
            rect.col,
            rect.width,
            rect.bottom().saturating_sub(divider + 1),
        );
        draw_pane(painter, spec, children.first().copied(), top, "(pane 1)");
        draw_pane(painter, spec, children.get(1).copied(), bottom, "(pane 2)");
    }
}

#[cfg(feature = "widgets-containers")]
fn draw_pane(
    painter: &mut Painter<'_, '_>,
    spec: &WidgetSpec,
    child: Option<native_gui_core::WidgetId>,
    rect: Rect,
    empty: &str,
) {
    if rect.is_empty() {
        return;
    }
    match child {
        Some(child) => painter.draw_child(child, rect),
        None => painter.put_line(
            rect,
            0,
            empty,
            painter.muted_style(spec),
            LabelAlignment::Left,
        ),
    }
}

/// Draws an `AlertDialog` as a bordered alert with a level badge and message.
#[cfg(feature = "widgets-containers")]
pub(crate) fn draw_alert_dialog(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let level = spec.alert_level.unwrap_or(AlertLevel::Info);
    let level_name = match level {
        AlertLevel::Info => "Info",
        AlertLevel::Warning => "Warning",
        AlertLevel::Error => "Error",
    };
    let title = format!("AlertDialog [{level_name}]");
    painter.draw_box(rect, style.with_fg(MUTED_FG), Some(&title));

    let inner = rect.inset(1);
    if inner.is_empty() {
        return;
    }
    let body = spec
        .text
        .clone()
        .or_else(|| spec.accessibility.description.clone())
        .unwrap_or_else(|| "(no message)".to_owned());
    let lines = wrap_lines(&body, inner.width, spec.label_wrap);
    // With a single inner row the message wins over the [ OK ] button: an
    // alert squeezed to three rows in a small capture window otherwise
    // showed an empty box (r7).
    let body_height = if inner.height == 1 {
        1
    } else {
        inner.height - 1
    };
    for (offset, line) in lines.iter().take(body_height).enumerate() {
        painter.put_line(inner, offset, line, style, LabelAlignment::Left);
    }
    if inner.height > 1 {
        painter.put_line(
            inner,
            inner.height - 1,
            "[ OK ]",
            painter.accent_style(spec),
            LabelAlignment::Left,
        );
    }
}

/// Draws a `Toolbar` in its requested orientation.
pub(crate) fn draw_toolbar(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    if spec.toolbar_items.is_empty() {
        painter.put_line(
            rect,
            0,
            "(toolbar)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }
    let vertical = spec.toolbar_orientation == ToolbarOrientation::Vertical;
    let mut row = rect.row;
    let mut col = rect.col;
    for item in &spec.toolbar_items {
        let (text, entry_style) = match item {
            ToolbarItem::Separator => {
                if vertical {
                    ("-".repeat(rect.width), painter.muted_style(spec))
                } else {
                    ("|".to_owned(), painter.muted_style(spec))
                }
            }
            ToolbarItem::Tool(tool) => {
                if !tool.visible {
                    continue;
                }
                let mut label = tool.label.clone();
                if tool.display == ToolDisplay::IconOnly {
                    label = format!("[{label}]");
                }
                if tool.checkable {
                    label = if tool.checked {
                        format!("[x {label}]")
                    } else {
                        format!("[ {label} ]")
                    };
                } else {
                    label = format!("[ {label} ]");
                }
                if tool.dropdown {
                    label.push('v');
                }
                let style = if tool.enabled {
                    painter.style_for(spec)
                } else {
                    painter.muted_style(spec)
                };
                (label, style)
            }
        };
        if vertical {
            if row >= rect.bottom() {
                break;
            }
            painter.put_str(row, rect.col, &text, entry_style, rect.width);
            row += 1;
        } else {
            if col >= rect.right() {
                break;
            }
            let need = text.chars().count();
            let remain = rect.right() - col;
            // Don't start a tool that cannot fit; show ".." if anything remains.
            if need > remain {
                if remain >= 2 {
                    painter.put_str(row, col, "..", entry_style, remain);
                }
                break;
            }
            let written = painter.put_str(row, col, &text, entry_style, remain);
            col = col.saturating_add(written).saturating_add(1);
        }
    }
}

/// Draws a `Calendar` month grid; highlights recorded selected dates.
#[cfg(feature = "widgets-pickers")]
pub(crate) fn draw_calendar(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let selected_date = spec
        .calendar_selected_dates
        .first()
        .copied()
        .or_else(|| spec.date_value.as_deref().and_then(parse_iso_date))
        .unwrap_or_else(today_utc);

    let title = format!("{} {}", month_name(selected_date.month), selected_date.year);
    painter.put_line(
        rect,
        0,
        &fit(&title, rect.width),
        style.with_bold(true),
        LabelAlignment::Left,
    );

    if rect.height < 3 || rect.width < 21 {
        let label = format!(
            "Calendar {:04}-{:02}-{:02}",
            selected_date.year, selected_date.month, selected_date.day
        );
        painter.put_line(
            rect,
            1.min(rect.height.saturating_sub(1)),
            &fit(&label, rect.width),
            style,
            LabelAlignment::Left,
        );
        return;
    }

    let monday_first = matches!(
        spec.calendar_first_day_of_week,
        CalendarFirstDayOfWeek::Monday
    );
    let headers = if monday_first {
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
    } else {
        ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
    };
    let mut col = rect.col;
    for header in headers {
        painter.put_str(rect.row + 1, col, header, style.with_bold(true), 3);
        col += 3;
    }

    let first_weekday = weekday_sun0(selected_date.year, selected_date.month, 1);
    let offset = if monday_first {
        (first_weekday + 6) % 7
    } else {
        first_weekday
    };
    let days = CalendarDate::days_in_month(selected_date.year, selected_date.month);
    let selected: Vec<CalendarDate> = if spec.calendar_selected_dates.is_empty() {
        vec![selected_date]
    } else {
        spec.calendar_selected_dates.clone()
    };

    for (cell, day) in (offset..).zip(1..=days) {
        let row = rect.row + 2 + cell / 7;
        let col = rect.col + (cell % 7) * 3;
        if row >= rect.bottom() || col + 2 > rect.right() {
            break;
        }
        let date = CalendarDate::new(selected_date.year, selected_date.month, day);
        let is_selected = selected.contains(&date);
        let style = if is_selected {
            painter.accent_style(spec)
        } else {
            style
        };
        painter.put_str(row, col, &format!("{day:>2} "), style, 3);
    }
}

#[cfg(feature = "widgets-pickers")]
fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

#[cfg(feature = "widgets-pickers")]
fn parse_iso_date(text: &str) -> Option<CalendarDate> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let date = CalendarDate::new(year, month, day);
    date.is_valid().then_some(date)
}

#[cfg(feature = "widgets-pickers")]
fn today_utc() -> CalendarDate {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    civil_from_days((seconds / 86_400) as i64)
}

/// Converts days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
#[cfg(feature = "widgets-pickers")]
fn civil_from_days(days: i64) -> CalendarDate {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year_of_era = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year_of_era + if month <= 2 { 1 } else { 0 };
    CalendarDate::new(year as i32, month as u32, day as u32)
}

/// Sunday-based weekday (0 = Sunday) via Zeller's congruence.
#[cfg(feature = "widgets-pickers")]
fn weekday_sun0(year: i32, month: u32, day: u32) -> usize {
    let (year, month) = if month < 3 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    let k = year.rem_euclid(100);
    let j = year.div_euclid(100);
    let h = (day as i32 + (13 * (month as i32 + 1)) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
    // h: 0 = Saturday, 1 = Sunday, ...; convert to 0 = Sunday.
    ((h + 6) % 7) as usize
}
