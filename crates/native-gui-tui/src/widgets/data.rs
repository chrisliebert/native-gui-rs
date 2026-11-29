//! Data-family renderers: ListView, DataList, TreeView, and DataGrid.
#![cfg_attr(not(feature = "widgets-data"), allow(dead_code))]

use std::collections::HashSet;

#[cfg(feature = "widgets-choice")]
use native_gui_core::WidgetKind;
use native_gui_core::{IconRole, LabelAlignment, WidgetSpec};

use crate::render::{fit, px_to_cols, Painter, Rect, MUTED_FG};

/// Draws a `ListView` (columned when columns are set, single-column otherwise).
pub(crate) fn draw_list_view(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let selected = selected_rows(spec);
    if spec.list_columns.is_empty() {
        let rows: Vec<String> = spec.data_list_items.clone();
        draw_rows(painter, spec, rect, &rows, &selected);
        return;
    }

    let columns: Vec<String> = spec.list_columns.iter().map(|c| c.title.clone()).collect();
    let rows: Vec<Vec<String>> = spec.list_rows.clone();
    let header = join_cells(&columns, rect.width);
    let style = painter.style_for(spec);
    painter.put_line(
        rect,
        0,
        &header,
        style.with_bold(true).with_underline(true),
        LabelAlignment::Left,
    );
    let separator = "-".repeat(rect.width);
    painter.put_line(
        rect,
        1,
        &separator,
        style.with_fg(MUTED_FG),
        LabelAlignment::Left,
    );
    if rows.is_empty() {
        painter.put_line(
            rect,
            2,
            "(empty list)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }
    for (offset, row) in rows.iter().take(rect.height.saturating_sub(2)).enumerate() {
        let index = offset;
        let icon_prefix = spec
            .row_icons
            .get(index)
            .and_then(|role| *role)
            .map(|role| format!("{} ", row_icon_char(role)))
            .unwrap_or_default();
        let budget = rect.width.saturating_sub(2 + icon_prefix.chars().count());
        let line = format!("{icon_prefix}{}", join_cells(row, budget));
        let row_style = if selected.contains(&index) {
            painter.accent_style(spec)
        } else {
            style
        };
        painter.put_line(
            rect,
            offset + 2,
            &format!(
                "{} {line}",
                if selected.contains(&index) { ">" } else { " " }
            ),
            row_style,
            LabelAlignment::Left,
        );
    }
}

/// Draws a `DataList` as selectable single-column rows.
pub(crate) fn draw_data_list(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let mut rows: Vec<String> = spec.data_list_items.clone();
    if rows.is_empty() {
        if let Some(ref text) = spec.text {
            rows = text
                .split('|')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
    }
    let selected = selected_rows(spec);
    draw_rows(painter, spec, rect, &rows, &selected);
}

/// Draws a `TreeView` from the flattened indented item rows.
pub(crate) fn draw_tree_view(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let mut rows = Vec::new();
    for item in &spec.tree_items {
        rows.extend(item.indented_rows());
    }
    if rows.is_empty() {
        if let Some(ref text) = spec.text {
            for line in text.lines() {
                if !line.is_empty() {
                    rows.push(line.to_owned());
                }
            }
        }
    }
    let selected = selected_rows(spec);
    draw_rows(painter, spec, rect, &rows, &selected);
}

/// Draws a `DataGrid` with headers, separators, and selected cells.
pub(crate) fn draw_data_grid(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let (rows, column_count) = grid_content(painter, spec);
    if rows.is_empty() || column_count == 0 {
        painter.draw_box(rect, style.with_fg(MUTED_FG), None);
        painter.put_line(
            rect.inset(1),
            0,
            "(DataGrid: 0 rows)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }

    let selection: HashSet<(usize, usize)> = painter
        .ctx
        .data_grid_selection
        .get(&spec.id)
        .map(|cells| cells.iter().copied().collect())
        .unwrap_or_default();

    let widths = column_widths(painter, spec, &rows, column_count, rect.width);
    let mut header = grid_header(&widths);
    let frozen = painter
        .ctx
        .data_grid_frozen_panes
        .get(&spec.id)
        .copied()
        .unwrap_or((0, 0));
    if frozen != (0, 0) {
        header.push_str(&format!("  [frozen {}r x {}c]", frozen.0, frozen.1));
    }
    painter.put_line(
        rect,
        0,
        &header,
        style.with_bold(true).with_underline(true),
        LabelAlignment::Left,
    );
    if rect.height > 1 {
        painter.put_line(
            rect,
            1,
            &grid_divider(&widths),
            style.with_fg(MUTED_FG),
            LabelAlignment::Left,
        );
    }

    for (row_index, row) in rows.iter().take(rect.height.saturating_sub(2)).enumerate() {
        let mut line = String::new();
        for (col_index, width) in widths.iter().enumerate() {
            if col_index > 0 {
                line.push_str(" | ");
            }
            let cell = row.get(col_index).map(String::as_str).unwrap_or("");
            let cell = if selection.contains(&(row_index, col_index)) {
                format!("*{cell}")
            } else {
                cell.to_owned()
            };
            line.push_str(&fit(&cell, *width));
            let pad = width.saturating_sub(cell.chars().count().min(*width));
            line.push_str(&" ".repeat(pad));
        }
        let row_style = if selection.iter().any(|(r, _)| *r == row_index) {
            style.with_bold(true)
        } else {
            style
        };
        painter.put_line(
            rect,
            row_index + 2,
            &fit(&line, rect.width),
            row_style,
            LabelAlignment::Left,
        );
    }
}

/// Draws rows with a selection marker and optional empty-state text.
fn draw_rows(
    painter: &mut Painter<'_, '_>,
    spec: &WidgetSpec,
    rect: Rect,
    rows: &[String],
    selected: &HashSet<usize>,
) {
    let style = painter.style_for(spec);
    if rows.is_empty() {
        painter.put_line(
            rect,
            0,
            "(empty list)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }
    for (index, row) in rows.iter().take(rect.height).enumerate() {
        let is_selected = selected.contains(&index);
        let row_style = if is_selected {
            painter.accent_style(spec)
        } else {
            style
        };
        #[cfg(feature = "widgets-choice")]
        let is_multi = spec.kind == WidgetKind::MultiSelect;
        #[cfg(not(feature = "widgets-choice"))]
        let is_multi = false;
        let marker = if is_selected {
            if is_multi {
                "[*]"
            } else {
                ">"
            }
        } else if is_multi {
            "[ ]"
        } else {
            " "
        };
        let icon_prefix = spec
            .row_icons
            .get(index)
            .and_then(|role| *role)
            .map(|role| format!("{} ", row_icon_char(role)))
            .unwrap_or_default();
        painter.put_line(
            rect,
            index,
            &fit(&format!("{marker} {icon_prefix}{row}"), rect.width),
            row_style,
            LabelAlignment::Left,
        );
    }
}

/// Maps a row `IconRole` to the glyph codepoint rasterized by `crate::font`.
fn row_icon_char(role: IconRole) -> char {
    match role {
        IconRole::Folder => '\u{1F4C1}',
        IconRole::Open => '\u{1F4C2}',
        IconRole::File => '\u{1F4C4}',
        _ => IconRole::ALL
            .iter()
            .position(|candidate| *candidate == role)
            .and_then(|idx| char::from_u32(0xE000 + idx as u32))
            .unwrap_or(' '),
    }
}

/// Reads grid rows from a virtual model when present, else from the spec.
fn grid_content(painter: &Painter<'_, '_>, spec: &WidgetSpec) -> (Vec<Vec<String>>, usize) {
    if let Some(model) = painter.ctx.data_grid_models.get(&spec.id) {
        let row_count = model.row_count().min(100);
        let column_count = model.col_count().min(24);
        let rows = (0..row_count)
            .map(|row| {
                (0..column_count)
                    .map(|col| model.value_at(row, col))
                    .collect()
            })
            .collect();
        return (rows, column_count);
    }
    let rows: Vec<Vec<String>> = spec.data_grid_rows.as_ref().clone();
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    (rows, column_count)
}

/// Computes per-column cell widths, honoring explicit widths and `max_width`.
fn column_widths(
    painter: &Painter<'_, '_>,
    spec: &WidgetSpec,
    rows: &[Vec<String>],
    column_count: usize,
    max_width: usize,
) -> Vec<usize> {
    let mut widths: Vec<usize> = (0..column_count)
        .map(|col| {
            painter
                .ctx
                .data_grid_col_widths
                .get(&(spec.id, col))
                .map(|px| px_to_cols(*px))
                .unwrap_or(0)
                .max(3)
        })
        .collect();
    for row in rows {
        for (col, cell) in row.iter().enumerate().take(column_count) {
            widths[col] = widths[col].max(cell.chars().count().min(24));
        }
    }
    let separators = column_count.saturating_sub(1) * 3;
    let mut total: usize = widths.iter().sum::<usize>() + separators;
    while total > max_width {
        let Some((index, _)) = widths.iter().enumerate().max_by_key(|(_, width)| *width) else {
            break;
        };
        if widths[index] <= 3 {
            break;
        }
        widths[index] -= 1;
        total -= 1;
    }
    // If every remaining column is already at the 3-cell floor and the
    // row still overflows the pane, drop trailing columns rather than
    // stacking a second ellipsis on the last cell with a line-level fit.
    while widths.len() > 1 {
        total = widths.iter().sum::<usize>() + widths.len().saturating_sub(1) * 3;
        if total <= max_width {
            break;
        }
        widths.pop();
    }
    widths
}

fn grid_header(widths: &[usize]) -> String {
    let mut line = String::new();
    for (index, width) in widths.iter().enumerate() {
        if index > 0 {
            line.push_str(" | ");
        }
        let name = column_name(index);
        line.push_str(&fit(&name, *width));
        line.push_str(&" ".repeat(width.saturating_sub(name.chars().count().min(*width))));
    }
    line
}

fn grid_divider(widths: &[usize]) -> String {
    widths
        .iter()
        .map(|width| "-".repeat(*width))
        .collect::<Vec<_>>()
        .join("-+-")
}

fn column_name(index: usize) -> String {
    if index < 26 {
        ((b'A' + index as u8) as char).to_string()
    } else {
        format!("C{index}")
    }
}

fn join_cells(cells: &[String], max_width: usize) -> String {
    fit(&cells.join(" | "), max_width)
}

fn selected_rows(spec: &WidgetSpec) -> HashSet<usize> {
    let mut selected: HashSet<usize> = spec.selected_indices.iter().copied().collect();
    if let Some(index) = spec.selected_index {
        selected.insert(index);
    }
    selected
}
