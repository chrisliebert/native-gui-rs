//! Text-family renderers: TextInput, TextArea, LinkLabel, and RichText.

use native_gui_core::{LabelAlignment, TextStyle, WidgetSpec};

use crate::grid::CellStyle;
use crate::render::{fit, wrap_lines, Painter, Rect, MUTED_FG};

/// Draws a single-line `TextInput` with placeholder and selection support.
pub(crate) fn draw_text_input(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let has_text = spec.text.as_deref().is_some_and(|text| !text.is_empty());
    let text = if has_text {
        let raw = spec.text.clone().unwrap_or_default();
        if spec.password_mode {
            "\u{2022}".repeat(raw.chars().count())
        } else {
            raw
        }
    } else {
        spec.placeholder_text.clone().unwrap_or_default()
    };
    let text_style = if has_text {
        style
    } else {
        painter.muted_style(spec)
    };

    let row = rect.row + rect.height.saturating_sub(1) / 2;
    let inner_width = rect.width.saturating_sub(5);
    let shown = fit(&text, inner_width);
    painter.put_str(row, rect.col, "[ ", style, 2);
    let start_col = rect.col + 2;
    for (index, ch) in shown.chars().enumerate() {
        let selected = spec
            .text_selection
            .is_some_and(|(start, end)| index >= start && index < end);
        let cell_style = if selected {
            text_style.with_underline(true)
        } else {
            text_style
        };
        painter.grid.put(row, start_col + index, ch, cell_style);
    }
    let mut col = start_col + shown.chars().count();
    if col < rect.right().saturating_sub(2) {
        painter.put_str(row, col, "|", style, 1);
        col += 1;
    }
    if rect.width >= 2 {
        painter.put_str(row, rect.right() - 2, " ]", style, 2);
    }
    let _ = col;
}

/// Draws a bordered multi-line `TextArea`.
pub(crate) fn draw_text_area(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    // Fill the whole area first so glyphs and empty cells share one
    // background. Drawing only the text cells left black per-line blocks on
    // whatever the parent had painted (review T6).
    painter.fill(rect, style);
    painter.draw_box(rect, style.with_fg(MUTED_FG), None);
    let inner = rect.inset(1);
    if inner.is_empty() {
        return;
    }
    let has_text = spec.text.as_deref().is_some_and(|text| !text.is_empty());
    let text = if has_text {
        let raw = spec.text.clone().unwrap_or_default();
        if spec.password_mode {
            "\u{2022}".repeat(raw.chars().count())
        } else {
            raw
        }
    } else {
        spec.placeholder_text.clone().unwrap_or_default()
    };
    let text_style = if has_text {
        style
    } else {
        painter.muted_style(spec)
    };
    if text.is_empty() {
        painter.put_line(
            inner,
            0,
            "(empty)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }
    let lines = wrap_lines(&text, inner.width, spec.label_wrap);
    for (offset, line) in lines.iter().take(inner.height).enumerate() {
        painter.put_line(inner, offset, line, text_style, LabelAlignment::Left);
    }
}

/// Draws a `LinkLabel` with its URL and an underline.
pub(crate) fn draw_link_label(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let text = spec.text.as_deref().unwrap_or("");
    let url = spec.link_url.as_deref().unwrap_or("");
    let line = match (text.is_empty(), url.is_empty()) {
        (false, false) => format!("{text} <{url}>"),
        (false, true) => text.to_owned(),
        (true, false) => url.to_owned(),
        (true, true) => "(link)".to_owned(),
    };
    painter.put_line(
        rect,
        rect.height.saturating_sub(1) / 2,
        &fit(&line, rect.width),
        style.with_underline(true),
        LabelAlignment::Left,
    );
}

/// Draws a `RichText` widget, applying styled runs per character.
pub(crate) fn draw_rich_text(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let base = painter.style_for(spec);
    let text = spec.text.as_deref().unwrap_or("");
    if text.is_empty() && spec.rich_text_runs.is_empty() {
        painter.put_line(
            rect,
            0,
            "(rich text)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }

    let mut row = rect.row;
    let mut col = rect.col;
    for (index, ch) in text.chars().enumerate() {
        if ch == '\n' {
            row += 1;
            col = rect.col;
            if row >= rect.bottom() {
                return;
            }
            continue;
        }
        if col >= rect.right() {
            row += 1;
            col = rect.col;
            if row >= rect.bottom() {
                return;
            }
        }
        let style = run_style(spec, index, base);
        painter.grid.put(row, col, ch, style);
        col += 1;
    }

    if !spec.rich_text_images.is_empty() && row + 1 < rect.bottom() {
        let line = format!("[{} inline image(s)]", spec.rich_text_images.len());
        painter.put_str(row + 1, rect.col, &line, base.with_fg(MUTED_FG), rect.width);
    }
}

fn run_style(spec: &WidgetSpec, index: usize, base: CellStyle) -> CellStyle {
    let style = spec
        .rich_text_runs
        .iter()
        .find(|run| run.range.contains(&index))
        .map(|run| &run.style);
    match style {
        Some(style) => apply_text_style(base, style),
        None => base,
    }
}

fn apply_text_style(base: CellStyle, style: &TextStyle) -> CellStyle {
    let mut cell = base;
    cell.bold |= style.bold || style.italic;
    cell.underline |= style.underline || style.link.is_some();
    if let Some(color) = style.fg_color {
        cell.fg = color;
    }
    if let Some(color) = style.bg_color {
        cell.bg = color;
    }
    if style.dimmed {
        cell.fg = MUTED_FG;
    }
    cell
}
