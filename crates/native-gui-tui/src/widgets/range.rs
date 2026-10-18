//! Range-family renderers: Slider, SpinBox, and ProgressBar.

use native_gui_core::{LabelAlignment, WidgetSpec};

use crate::render::{fit, fraction, Painter, Rect, MUTED_FG};

/// Draws a `Slider` as `text [====----] value`.
pub(crate) fn draw_slider(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let value = spec
        .value
        .unwrap_or_else(|| spec.range.map(|r| r.0).unwrap_or(0));
    let min = spec.range.map(|r| r.0).unwrap_or(0);
    let max = spec.range.map(|r| r.1).unwrap_or(100);
    let prefix = spec
        .text
        .as_deref()
        .map(|text| format!("{text} "))
        .unwrap_or_default();
    let suffix = format!(" {value}");
    let reserve = prefix.chars().count() + suffix.chars().count() + 2;
    let bar_width = rect.width.saturating_sub(reserve).max(1);
    let filled = (fraction(value, min, max) * bar_width as f32).round() as usize;

    let row = rect.row + rect.height.saturating_sub(1) / 2;
    let mut col = rect.col;
    col += painter.put_str(row, col, &prefix, style, rect.width);
    if col >= rect.right() {
        return;
    }
    painter.put_str(row, col, "[", style, 1);
    col += 1;
    for index in 0..bar_width {
        if col >= rect.right() {
            return;
        }
        let (ch, cell_style) = if index < filled {
            ('=', style.with_bold(true))
        } else {
            ('-', style.with_fg(MUTED_FG))
        };
        painter.grid.put(row, col, ch, cell_style);
        col += 1;
    }
    if col < rect.right() {
        painter.put_str(row, col, "]", style, 1);
        col += 1;
    }
    painter.put_str(row, col, &suffix, style, rect.right().saturating_sub(col));
}

/// Draws a `SpinBox` as `text [ - value + ]`.
pub(crate) fn draw_spin_box(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let value = spec.value.unwrap_or(0);
    let prefix = spec
        .text
        .as_deref()
        .map(|text| format!("{text}: "))
        .unwrap_or_default();
    let mut line = format!("{prefix}[ - {value} + ]");
    if let Some((min, max)) = spec.range {
        line.push_str(&format!(" {min}..{max}"));
    }
    painter.put_line(
        rect,
        rect.height.saturating_sub(1) / 2,
        &fit(&line, rect.width),
        style,
        LabelAlignment::Left,
    );
}

/// Draws a `ProgressBar` as `[####----] 50%`.
pub(crate) fn draw_progress_bar(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let min = spec.range.map(|r| r.0).unwrap_or(0);
    let max = spec.range.map(|r| r.1).unwrap_or(100);
    let value = spec.value.unwrap_or(min);
    let percent = (fraction(value, min, max) * 100.0).round() as i32;
    let suffix = format!(" {percent}%");
    let reserve = suffix.chars().count() + 2;
    let bar_width = rect.width.saturating_sub(reserve).max(1);
    let filled = (fraction(value, min, max) * bar_width as f32).round() as usize;

    let row = rect.row + rect.height.saturating_sub(1) / 2;
    let mut col = rect.col;
    painter.put_str(row, col, "[", style, 1);
    col += 1;
    for index in 0..bar_width {
        if col >= rect.right() {
            return;
        }
        let (ch, cell_style) = if index < filled {
            ('#', painter.accent_style(spec))
        } else {
            ('-', style.with_fg(MUTED_FG))
        };
        painter.grid.put(row, col, ch, cell_style);
        col += 1;
    }
    if col < rect.right() {
        painter.put_str(row, col, "]", style, 1);
        col += 1;
    }
    painter.put_str(row, col, &suffix, style, rect.right().saturating_sub(col));
}
