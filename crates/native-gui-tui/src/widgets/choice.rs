//! Choice-family renderers: Checkbox, RadioButton, ComboBox, and Tabs.

#[cfg(any(feature = "widgets-choice", feature = "widgets-containers"))]
use native_gui_core::{LabelAlignment, WidgetSpec};

#[cfg(any(feature = "widgets-choice", feature = "widgets-containers"))]
use crate::grid::CellStyle;
#[cfg(feature = "widgets-choice")]
use crate::render::fit;
#[cfg(any(feature = "widgets-choice", feature = "widgets-containers"))]
use crate::render::MUTED_FG;
#[cfg(any(feature = "widgets-choice", feature = "widgets-containers"))]
use crate::render::{Painter, Rect};

/// Draws a `Checkbox` as `[x] label`.
#[cfg(feature = "widgets-choice")]
pub(crate) fn draw_checkbox(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let checked = spec.checked.unwrap_or(false);
    let mark = if checked { "[x]" } else { "[ ]" };
    let text = spec.text.as_deref().unwrap_or("");
    let line = mark_and_text(mark, text, rect.width);
    painter.put_line(rect, middle_row(rect), &line, style, LabelAlignment::Left);
}

/// Draws a `RadioButton` as `(o) label`.
#[cfg(feature = "widgets-choice")]
pub(crate) fn draw_radio_button(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let checked = spec.checked.unwrap_or(false);
    let mark = if checked { "(o)" } else { "( )" };
    let text = spec.text.as_deref().unwrap_or("");
    let line = mark_and_text(mark, text, rect.width);
    painter.put_line(rect, middle_row(rect), &line, style, LabelAlignment::Left);
}

/// Draws a `ComboBox` as `[selected v]`.
#[cfg(feature = "widgets-choice")]
pub(crate) fn draw_combo_box(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let items: Vec<&str> = if !spec.data_list_items.is_empty() {
        spec.data_list_items.iter().map(String::as_str).collect()
    } else if let Some(ref text) = spec.text {
        text.split('|').collect()
    } else {
        Vec::new()
    };
    let selected = spec
        .selected_index
        .and_then(|index| items.get(index).copied())
        .or_else(|| items.first().copied())
        .unwrap_or("(select)");
    let mut line = format!("[ {selected} v ]");
    if items.len() > 1 {
        line.push_str(&format!(" ({} items)", items.len()));
    }
    painter.put_line(
        rect,
        middle_row(rect),
        &fit(&line, rect.width),
        style,
        LabelAlignment::Left,
    );
}

/// Draws a `Tabs` strip and the selected page body.
#[cfg(feature = "widgets-containers")]
pub(crate) fn draw_tabs(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let selected = spec.selected_index.unwrap_or(0);
    let labels: Vec<String> = if spec.tab_items.is_empty() {
        vec!["(no tabs)".to_owned()]
    } else {
        spec.tab_items.clone()
    };

    let strip = Rect::new(rect.row, rect.col, rect.width, 1);
    painter.fill(strip, style);
    let mut col = strip.col;
    for (index, label) in labels.iter().enumerate() {
        if col >= strip.right() {
            break;
        }
        let is_selected = index == selected && !spec.tab_items.is_empty();
        let text = if is_selected {
            format!("[{label}]")
        } else {
            format!(" {label} ")
        };
        let tab_style = if is_selected {
            painter.accent_style(spec)
        } else {
            style
        };
        let written = painter.put_str(strip.row, col, &text, tab_style, strip.right() - col);
        col = col.saturating_add(written);
    }

    if rect.height <= 1 {
        return;
    }
    let muted = CellStyle::new(MUTED_FG, style.bg);
    let inner = if rect.height < 4 {
        Rect::new(rect.row + 1, rect.col, rect.width, rect.height - 1)
    } else {
        let body = Rect::new(rect.row + 1, rect.col, rect.width, rect.height - 1);
        painter.draw_box(body, muted, None);
        body.inset(1)
    };
    let children = painter.children_of(spec.id);
    if children.is_empty() {
        let label = if spec.tab_items.is_empty() {
            "(tab content)"
        } else {
            "(empty tab)"
        };
        painter.put_line(inner, 0, label, muted, LabelAlignment::Left);
    } else {
        // Tab body displays the active tab page's child widget (or empty tab if out of range).
        let active_child_id = children.get(selected).copied();
        if let Some(child_id) = active_child_id {
            painter.draw_child(child_id, inner);
        } else {
            painter.put_line(inner, 0, "(empty tab)", muted, LabelAlignment::Left);
        }
    }
}

/// `mark label` fitted to `width` cells. The state mark is never truncated:
/// a cell too narrow for the label keeps the bare `[x]` / `(o)` instead of
/// an ellipsized `[..` that hides whether the control is checked (B-1406;
/// the shared showcase pairs a 22 px checkbox with its own text label).
#[cfg(feature = "widgets-choice")]
fn mark_and_text(mark: &str, text: &str, width: usize) -> String {
    let mark_width = mark.chars().count();
    if text.is_empty() || width <= mark_width + 1 {
        return fit(mark, width);
    }
    fit(&format!("{mark} {text}"), width)
}

/// Vertical center row for a one-line control.
#[cfg(feature = "widgets-choice")]
fn middle_row(rect: Rect) -> usize {
    rect.height.saturating_sub(1) / 2
}
