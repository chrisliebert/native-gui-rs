//! Renderers for the foundational widget kinds: Container, Label, Button,
//! and the generic placeholder used until a kind has a dedicated renderer.

use native_gui_core::{Color, LabelAlignment, WidgetSpec};

use crate::grid::CellStyle;
use crate::render::{aligned_col, fit, wrap_lines, Painter, Rect};

pub(crate) const BUTTON_FG: Color = Color::rgb(0xf5, 0xf8, 0xff);
pub(crate) const BUTTON_BG: Color = Color::rgb(0x2b, 0x3d, 0x57);
const PLACEHOLDER_FG: Color = Color::rgb(0xc9, 0xa2, 0x27);

/// Draws a `Container`: optional background, then its flow children.
pub(crate) fn draw_container(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    // A childless, colored container only a few pixels tall is a divider
    // rule. Filling a whole 16 px cell row with it painted a thick empty
    // bar (example browser's orange rule), so draw it as a one-pixel line
    // over whatever the parent already painted (B-1560).
    if let (Some(color), Some((_, height))) = (spec.background_color, spec.size) {
        if height <= 8 && painter.children_of(spec.id).is_empty() {
            for col in rect.col..rect.right() {
                let bg = painter
                    .grid
                    .cell(rect.row, col)
                    .map_or(CellStyle::DEFAULT.bg, |cell| cell.style.bg);
                let style = CellStyle::new(color, bg).with_underline(true);
                painter.grid.put(rect.row, col, ' ', style);
            }
            return;
        }
    }
    if spec.background_color.is_some() {
        painter.fill(rect, painter.style_for(spec));
    }
    painter.draw_children(spec, rect);
}

/// Draws a `Label`, honoring alignment and wrapping.
pub(crate) fn draw_label(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    draw_label_with_wrap(painter, spec, rect, spec.label_wrap);
}

/// Draws a `Label` with an explicit wrapping mode (allowing vertical layout
/// passes to wrap overflowing single-line labels when free rows exist below).
pub(crate) fn draw_label_with_wrap(
    painter: &mut Painter<'_, '_>,
    spec: &WidgetSpec,
    rect: Rect,
    wrap: native_gui_core::LabelWrap,
) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    if spec.background_color.is_some() {
        painter.fill(rect, style);
    }
    let text = spec.text.as_deref().unwrap_or("");
    let lines = wrap_lines(text, rect.width, wrap);
    for (offset, line) in lines.iter().take(rect.height).enumerate() {
        let row = rect.row + offset;
        // A line wider than its cell box ends in "…" plus one blank cell
        // instead of running straight into the next widget's text, which
        // printed SQLite Explorer's header as "READ-ONLY DATADB:" (B-1558).
        let line = if line.chars().count() > rect.width && rect.width > 3 {
            fit(line, rect.width - 1)
        } else {
            line.clone()
        };
        let col = aligned_col(rect, &line, spec.label_alignment);
        write_clipped(painter, row, col, &line, style, rect);
    }
}

/// Draws a `Button` as a bracketed, centered label.
pub(crate) fn draw_button(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let base = painter.style_for(spec);
    let style = if spec.background_color.is_some() {
        base
    } else {
        CellStyle::new(BUTTON_FG, BUTTON_BG).with_bold(true)
    };
    painter.fill(rect, style);

    let text = spec.text.as_deref().unwrap_or("");
    // The lane has no native button art, so an icon request renders as its
    // stable role identifier in a labeled text stand-in (B-1217).
    let labelled;
    let text = match spec.icon {
        Some(role) => {
            labelled = format!("({}) {text}", role.as_str());
            labelled.as_str()
        }
        None => text,
    };
    let row = rect.row + rect.height.saturating_sub(1) / 2;
    if rect.width >= 4 {
        painter.put_str(row, rect.col, "[", style, 1);
        painter.put_str(row, rect.right() - 1, "]", style, 1);
        let inner_width = rect.width.saturating_sub(2);
        // Mid-word cuts like "CA" look like a broken label; ellipsize so a
        // squeezed button still reads as a button.
        let display = fit(text, inner_width);
        let text_width = display.chars().count();
        let col = rect.col + 1 + inner_width.saturating_sub(text_width) / 2;
        write_clipped(painter, row, col, &display, style, rect);
    } else if rect.width >= 1 {
        let display = fit(text, rect.width);
        write_clipped(painter, row, rect.col, &display, style, rect);
    }
}

/// Draws a typed placeholder for a kind that has no dedicated renderer yet.
pub(crate) fn draw_placeholder(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter
        .style_for(spec)
        .with_fg(PLACEHOLDER_FG)
        .with_bold(true);
    painter.fill(rect, style);
    let label = format!("[{}]", crate::widgets::kind_label(spec.kind));
    write_clipped(painter, rect.row, rect.col, &label, style, rect);
}

/// Writes text clipped to `rect` (not merely to the grid).
fn write_clipped(
    painter: &mut Painter<'_, '_>,
    row: usize,
    col: usize,
    text: &str,
    style: CellStyle,
    rect: Rect,
) {
    if row < rect.row || row >= rect.bottom() || col >= rect.right() {
        return;
    }
    let max_width = rect.right().saturating_sub(col);
    painter.put_str(row, col, text, style, max_width);
}

/// Returns the default label alignment for a kind.
#[allow(dead_code)]
pub(crate) fn default_alignment(kind: native_gui_core::WidgetKind) -> LabelAlignment {
    match kind {
        native_gui_core::WidgetKind::Button => LabelAlignment::Center,
        _ => LabelAlignment::Left,
    }
}
