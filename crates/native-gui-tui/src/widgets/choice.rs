//! Choice-family renderers: Checkbox, RadioButton, ComboBox, and Tabs.

use native_gui_core::{LabelAlignment, WidgetSpec};

use crate::grid::CellStyle;
use crate::render::{fit, Painter, Rect, MUTED_FG};

/// Draws a `Checkbox` as `[x] label`.
pub(crate) fn draw_checkbox(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let checked = spec.checked.unwrap_or(false);
    let mark = if checked { "[x]" } else { "[ ]" };
    let text = spec.text.as_deref().unwrap_or("");
    let line = if text.is_empty() {
        mark.to_owned()
    } else {
        format!("{mark} {text}")
    };
    painter.put_line(
        rect,
        middle_row(rect),
        &fit(&line, rect.width),
        style,
        LabelAlignment::Left,
    );
}

/// Draws a `RadioButton` as `(o) label`.
pub(crate) fn draw_radio_button(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let checked = spec.checked.unwrap_or(false);
    let mark = if checked { "(o)" } else { "( )" };
    let text = spec.text.as_deref().unwrap_or("");
    let line = if text.is_empty() {
        mark.to_owned()
    } else {
        format!("{mark} {text}")
    };
    painter.put_line(
        rect,
        middle_row(rect),
        &fit(&line, rect.width),
        style,
        LabelAlignment::Left,
    );
}

/// Draws a `ComboBox` as `[selected v]`.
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
    let body = Rect::new(rect.row + 1, rect.col, rect.width, rect.height - 1);
    let muted = CellStyle::new(MUTED_FG, style.bg);
    painter.draw_box(body, muted, None);
    let inner = body.inset(1);
    let children = painter.children_of(spec.id);
    if children.is_empty() {
        let label = if spec.tab_items.is_empty() {
            "(tab content)"
        } else {
            "(empty tab)"
        };
        painter.put_line(inner, 0, label, muted, LabelAlignment::Left);
    } else {
        // Tab body displays the active tab page's child widget (or first child if out of range).
        let active_child_id = children.get(selected).copied().or_else(|| children.first().copied());
        if let Some(child_id) = active_child_id {
            if !painter.ctx.hidden.contains(&child_id) {
                if let Some(child) = painter.ctx.widgets.get(&child_id) {
                    if child.kind == native_gui_core::WidgetKind::Container {
                        painter.draw_children(child, inner);
                    } else {
                        crate::widgets::draw(painter, child, inner);
                    }
                }
            }
        }
    }
}

/// Vertical center row for a one-line control.
fn middle_row(rect: Rect) -> usize {
    rect.height.saturating_sub(1) / 2
}
