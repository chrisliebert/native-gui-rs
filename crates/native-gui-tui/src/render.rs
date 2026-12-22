//! Headless frame composition: a tiny flow layout over the cell grid.
//!
//! The renderer deliberately owns its own cell-space layout instead of the
//! shared pixel layout pass. A TUI frame is deterministic, needs no windowing
//! system, and remains useful when `Ui` never runs a native layout cycle.

use std::collections::{HashMap, HashSet};

use native_gui_core::{
    Color, ContainerDirection, LabelAlignment, LabelWrap, MenuId, WidgetId, WidgetKind, WidgetSpec,
};

use crate::grid::{CellGrid, CellStyle, CELL_HEIGHT_PX, CELL_WIDTH_PX};
use crate::widgets;
use crate::{RetainedDataGridModel, TuiMenu, TuiTrayPlaceholder};

/// Accent background used for selected rows, tabs, and calendar dates.
pub(crate) const ACCENT_BG: Color = Color::rgb(0x2f, 0x81, 0xf7);
/// Muted foreground used for placeholders and empty-state text.
pub(crate) const MUTED_FG: Color = Color::rgb(0x78, 0x80, 0x88);

/// Immutable widget state the renderer reads.
pub(crate) struct RenderContext<'a> {
    pub(crate) widgets: &'a HashMap<WidgetId, WidgetSpec>,
    pub(crate) children: &'a HashMap<WidgetId, Vec<WidgetId>>,
    pub(crate) hidden: &'a HashSet<WidgetId>,
    pub(crate) roots: &'a [WidgetId],
    pub(crate) min_sizes: &'a HashMap<WidgetId, (i32, i32)>,
    pub(crate) menus: &'a HashMap<MenuId, TuiMenu>,
    pub(crate) window_menus: &'a HashMap<WidgetId, Vec<MenuId>>,
    pub(crate) context_menus: &'a HashMap<WidgetId, MenuId>,
    #[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
    pub(crate) data_grid_models: &'a HashMap<WidgetId, RetainedDataGridModel>,
    #[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
    pub(crate) data_grid_row_heights: &'a HashMap<(WidgetId, usize), i32>,
    #[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
    pub(crate) data_grid_col_widths: &'a HashMap<(WidgetId, usize), i32>,
    #[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
    pub(crate) data_grid_frozen_panes: &'a HashMap<WidgetId, (usize, usize)>,
    #[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
    pub(crate) data_grid_selection: &'a HashMap<WidgetId, Vec<(usize, usize)>>,
    #[allow(dead_code)]
    pub(crate) demo_cubes: &'a HashSet<WidgetId>,
    #[allow(dead_code)]
    pub(crate) gpu_fallbacks: &'a HashSet<WidgetId>,
    /// Visible tray requests rendered as capability placeholders.
    pub(crate) tray_placeholders: &'a [TuiTrayPlaceholder],
}

/// A cell-space rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
}

impl Rect {
    /// Creates a rectangle.
    pub(crate) const fn new(row: usize, col: usize, width: usize, height: usize) -> Self {
        Self {
            row,
            col,
            width,
            height,
        }
    }

    /// Returns true when the rectangle covers no cells.
    pub(crate) const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Shrinks the rectangle by `amount` cells on every side.
    pub(crate) const fn inset(self, amount: usize) -> Self {
        self.inset_xy(amount, amount)
    }

    /// Shrinks the rectangle by a horizontal and vertical amount.
    pub(crate) const fn inset_xy(self, x: usize, y: usize) -> Self {
        Self {
            row: self.row.saturating_add(y),
            col: self.col.saturating_add(x),
            width: self.width.saturating_sub(x.saturating_mul(2)),
            height: self.height.saturating_sub(y.saturating_mul(2)),
        }
    }

    /// Right edge as an exclusive column.
    pub(crate) const fn right(self) -> usize {
        self.col.saturating_add(self.width)
    }

    /// Bottom edge as an exclusive row.
    pub(crate) const fn bottom(self) -> usize {
        self.row.saturating_add(self.height)
    }
}

/// Converts a logical x/width in pixels to a cell column (floor).
pub(crate) fn px_to_col(px: i32) -> usize {
    (px.max(0) as usize) / CELL_WIDTH_PX as usize
}

/// Converts a logical y/height in pixels to a cell row (floor).
pub(crate) fn px_to_row(px: i32) -> usize {
    (px.max(0) as usize) / CELL_HEIGHT_PX as usize
}

/// Converts a logical width in pixels to a cell count, rounding up.
pub(crate) fn px_to_cols(px: i32) -> usize {
    let px = px.max(0) as usize;
    px.div_ceil(CELL_WIDTH_PX as usize)
}

/// Converts a logical height in pixels to a cell count, rounding up.
pub(crate) fn px_to_rows(px: i32) -> usize {
    let px = px.max(0) as usize;
    px.div_ceil(CELL_HEIGHT_PX as usize)
}

/// Converts a laid-out height in pixels to the nearest whole cell row count
/// (halves round down).
///
/// Desktop-authored rows are 20-28 px tall; rounding those up to two cell
/// rows doubled every single-line label and field in a compressed 80x24
/// frame. Snapping to the nearest row keeps one-line widgets on one row,
/// and [`Painter::draw_children`]'s flow guard keeps the snapped siblings
/// from overlapping.
pub(crate) fn px_to_rows_nearest(px: i32) -> usize {
    let px = px.max(0) as usize;
    let cell = CELL_HEIGHT_PX as usize;
    (px + cell / 2 - 1) / cell
}

/// Converts a laid-out width in pixels to the nearest whole cell column count
/// (halves round down); the horizontal twin of [`px_to_rows_nearest`].
pub(crate) fn px_to_cols_nearest(px: i32) -> usize {
    let px = px.max(0) as usize;
    let cell = CELL_WIDTH_PX as usize;
    (px + cell / 2 - 1) / cell
}

/// Number of footer rows reserved for visible tray placeholders.
fn tray_placeholder_rows(count: usize, rows: usize) -> usize {
    count.saturating_mul(2).min(rows)
}

/// Paints one frame from a [`RenderContext`] and returns it with every flow placement the painter made,
/// as `(parent, child, rect)` in cell space.
///
/// Tests and diagnostics use the placements to prove that no two siblings
/// were given overlapping cells (overprint), which the pixels alone cannot
/// show reliably.
pub(crate) fn render_with_placements(
    ctx: &RenderContext<'_>,
    rows: usize,
    cols: usize,
) -> (CellGrid, Vec<(WidgetId, WidgetId, Rect)>) {
    let mut painter = Painter {
        ctx,
        grid: CellGrid::new(rows, cols),
        placements: Vec::new(),
    };
    for &root in ctx.roots {
        if ctx.hidden.contains(&root) {
            continue;
        }
        let Some(spec) = ctx.widgets.get(&root) else {
            continue;
        };
        if spec.kind != WidgetKind::Window {
            continue;
        }
        let rect = painter.window_rect(spec);
        if !rect.is_empty() {
            painter.draw_window(spec, rect);
        }
    }
    painter.draw_tray_placeholders();
    (painter.grid, painter.placements)
}

/// Drawing surface handed to the per-kind renderers.
pub(crate) struct Painter<'c, 'a> {
    pub(crate) ctx: &'c RenderContext<'a>,
    pub(crate) grid: CellGrid,
    /// Flow placements made by [`Painter::draw_children`]: `(parent, child, rect)`.
    pub(crate) placements: Vec<(WidgetId, WidgetId, Rect)>,
}

impl<'c, 'a> Painter<'c, 'a> {
    /// Writes `text` clipped to `max_width` cells.
    pub(crate) fn put_str(
        &mut self,
        row: usize,
        col: usize,
        text: &str,
        style: CellStyle,
        max_width: usize,
    ) -> usize {
        if row >= self.grid.rows() || col >= self.grid.cols() {
            return 0;
        }
        let limit = col.saturating_add(max_width).min(self.grid.cols());
        let mut written = 0;
        for (offset, ch) in text.chars().enumerate() {
            let target = col + offset;
            if target >= limit {
                break;
            }
            self.grid.put(row, target, ch, style);
            written += 1;
        }
        written
    }

    /// Fills a rectangle with spaces using `style` as the background.
    pub(crate) fn fill(&mut self, rect: Rect, style: CellStyle) {
        self.grid
            .fill(rect.row, rect.col, rect.width, rect.height, style);
    }

    /// Returns the base style for a widget.
    pub(crate) fn style_for(&self, spec: &WidgetSpec) -> CellStyle {
        let bg = spec
            .background_color
            .map(adapt_terminal_background)
            .unwrap_or(CellStyle::DEFAULT.bg);
        let fg = readable_foreground(bg);
        let mut style = CellStyle::new(fg, bg);
        if let Some(font) = &spec.font {
            if matches!(
                font.weight,
                native_gui_core::FontWeight::Semibold
                    | native_gui_core::FontWeight::Bold
                    | native_gui_core::FontWeight::Black
            ) {
                style = style.with_bold(true);
            }
        }
        if spec.enabled == Some(false) {
            style.with_fg(MUTED_FG)
        } else {
            style
        }
    }

    /// Returns an accent (selection) style derived from `spec`.
    pub(crate) fn accent_style(&self, spec: &WidgetSpec) -> CellStyle {
        let _ = spec;
        CellStyle::new(Color::rgb(0xff, 0xff, 0xff), ACCENT_BG).with_bold(true)
    }

    /// Returns a muted style derived from `spec`.
    pub(crate) fn muted_style(&self, spec: &WidgetSpec) -> CellStyle {
        self.style_for(spec).with_fg(MUTED_FG)
    }

    /// Writes `text` on one row inside `rect`, honoring alignment and clipping.
    pub(crate) fn put_line(
        &mut self,
        rect: Rect,
        offset: usize,
        text: &str,
        style: CellStyle,
        alignment: LabelAlignment,
    ) {
        if rect.is_empty() || offset >= rect.height {
            return;
        }
        let row = rect.row + offset;
        let col = aligned_col(rect, text, alignment);
        self.put_clipped(rect, row, col, text, style);
    }

    /// Writes `text` at `(row, col)` clipped to `rect`.
    pub(crate) fn put_clipped(
        &mut self,
        rect: Rect,
        row: usize,
        col: usize,
        text: &str,
        style: CellStyle,
    ) {
        if row < rect.row || row >= rect.bottom() || col >= rect.right() {
            return;
        }
        let max_width = rect.right().saturating_sub(col);
        self.put_str(row, col, text, style, max_width);
    }

    /// Draws a border, optionally replacing part of the top edge with a title.
    pub(crate) fn draw_box(&mut self, rect: Rect, style: CellStyle, title: Option<&str>) {
        if rect.width < 2 || rect.height < 2 {
            return;
        }
        self.draw_border(rect, style);
        if let Some(title) = title {
            if rect.width > 4 {
                self.fill(Rect::new(rect.row, rect.col + 1, rect.width - 2, 1), style);
                self.put_str(
                    rect.row,
                    rect.col + 2,
                    title,
                    style.with_bold(true),
                    rect.width.saturating_sub(3),
                );
            }
        }
    }

    /// Draws one child widget inside `rect`.
    #[cfg_attr(not(feature = "widgets-containers"), allow(dead_code))]
    pub(crate) fn draw_child(&mut self, child_id: WidgetId, rect: Rect) {
        if rect.is_empty() || self.ctx.hidden.contains(&child_id) {
            return;
        }
        let Some(child) = self.ctx.widgets.get(&child_id) else {
            return;
        };
        if child.kind == WidgetKind::Window {
            return;
        }
        widgets::draw(self, child, rect);
    }

    /// Returns the ordered children of `widget_id`.
    pub(crate) fn children_of(&self, widget_id: WidgetId) -> &'a [WidgetId] {
        self.ctx
            .children
            .get(&widget_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Lays out and draws the children of `parent` inside `area`.
    pub(crate) fn draw_children(&mut self, parent: &WidgetSpec, area: Rect) {
        if area.is_empty() {
            return;
        }
        let vertical = parent.container_direction != Some(ContainerDirection::Horizontal);
        let padding_x = px_to_cols(parent.container_padding.unwrap_or(0));
        let padding_y = px_to_rows(parent.container_padding.unwrap_or(0));
        let gap = if vertical {
            px_to_rows(parent.container_gap.unwrap_or(0))
        } else {
            px_to_cols(parent.container_gap.unwrap_or(0))
        };
        let inner = area.inset_xy(padding_x, padding_y);
        if inner.is_empty() {
            return;
        }

        if vertical {
            self.draw_vertical_children(parent, area, inner, gap);
        } else {
            self.draw_horizontal_children(parent, area, inner, gap);
        }
    }

    fn base_child_size(&self, child: &WidgetSpec) -> (usize, usize) {
        let natural = self.natural_size(child);
        let (width, height) = match child.size {
            // A push button is one line of text. Desktop scenes give
            // buttons 24-36 px, which rounds to two rows and left the
            // label on the top row of a half-empty block, so stacked
            // buttons looked uneven and the last one fell off the
            // frame. Only a deliberately tall button keeps
            // extra rows.
            Some((w, h)) if child.kind == WidgetKind::Button && h < 40 => (px_to_cols(w), 1),
            #[cfg(feature = "widgets-pickers")]
            Some((w, h)) if child.kind == WidgetKind::FileChooserDialog && h < 40 => {
                (px_to_cols(w), 1)
            }
            Some((w, h)) => (px_to_cols(w), px_to_rows_nearest(h)),
            None => {
                let (min_width, min_height) =
                    self.ctx.min_sizes.get(&child.id).copied().unwrap_or((0, 0));
                (
                    natural.0.max(px_to_cols(min_width)),
                    natural.1.max(px_to_rows(min_height)),
                )
            }
        };
        (width.max(1), height.max(1))
    }

    fn draw_vertical_children(&mut self, parent: &WidgetSpec, area: Rect, inner: Rect, gap: usize) {
        struct VertPlan<'a> {
            child: &'a WidgetSpec,
            col: usize,
            width: usize,
            base_h: usize,
            extra_h: usize,
            auto_wrap: bool,
            is_toolbar_wrap: bool,
            gap_before: usize,
            raw_row: usize,
        }

        let child_ids: Vec<WidgetId> = self.children_of(parent.id).to_vec();
        let mut items: Vec<VertPlan<'_>> = Vec::new();
        let mut cursor_row = inner.row;
        let mut flow_end: Option<usize> = None;
        let mut flow_px_end: Option<i32> = None;

        for child_id in child_ids {
            if self.ctx.hidden.contains(&child_id) {
                continue;
            }
            let Some(child) = self.ctx.widgets.get(&child_id) else {
                continue;
            };
            if child.kind == WidgetKind::Window {
                continue;
            }

            let (width, mut base_h) = self.base_child_size(child);
            #[cfg(feature = "widgets-pickers")]
            if child.kind == WidgetKind::FileChooserDialog
                && parent.container_scroll_vertical
                && base_h > 3
            {
                // Scrollable forms do not flex-shrink children (issue #94); keep
                // inline pickers compact at 3 rows so they render the inline
                // degraded-capability badge instead of a 7-row dialog block.
                base_h = 3;
            }
            let (raw_row, col) = match child.position {
                Some((x, y)) => (area.row + px_to_row(y), area.col + px_to_col(x)),
                None => (cursor_row, inner.col),
            };
            let gap_before = if let (Some(_), Some((_, y)), Some(prev_px_end)) =
                (flow_end, child.position, flow_px_end)
            {
                px_to_row(y - prev_px_end)
            } else if flow_end.is_some() {
                raw_row.saturating_sub(flow_end.unwrap_or(raw_row))
            } else {
                0
            };

            let avail_w = width.min(area.right().saturating_sub(col)).max(1);
            let mut desired_h = base_h;
            let mut auto_wrap = false;
            let mut is_toolbar_wrap = false;
            if child.kind == WidgetKind::Label && child.label_wrap == LabelWrap::None && base_h == 1
            {
                if let Some(ref text) = child.text {
                    if text.lines().any(|line| line.chars().count() > avail_w) {
                        let wrapped_h = wrap_lines(text, avail_w, LabelWrap::WordChar).len().max(1);
                        if wrapped_h > 1 {
                            desired_h = wrapped_h;
                            auto_wrap = true;
                        }
                    }
                }
            } else if child.kind == WidgetKind::Container
                && child.container_direction == Some(ContainerDirection::Horizontal)
            {
                let child_pad_x = px_to_cols(child.container_padding.unwrap_or(0));
                let child_pad_y = px_to_rows(child.container_padding.unwrap_or(0));
                let child_gap = px_to_cols(child.container_gap.unwrap_or(0));
                let child_area = Rect::new(0, col, avail_w, inner.height);
                let child_inner = child_area.inset_xy(child_pad_x, child_pad_y);
                if !child_inner.is_empty() {
                    let plan =
                        self.plan_horizontal_children(child, child_area, child_inner, child_gap);
                    if plan.rows > base_h {
                        desired_h = plan.rows;
                        is_toolbar_wrap = true;
                    }
                }
            }

            let start_row = flow_end.map_or(raw_row, |end| end + gap_before);
            flow_end = Some(start_row.saturating_add(base_h));
            flow_px_end = match (child.position, child.size) {
                (Some((_x, y)), Some((_w, h))) => Some(y + h),
                _ => None,
            };
            cursor_row = start_row.saturating_add(base_h).saturating_add(gap);

            items.push(VertPlan {
                child,
                col,
                width,
                base_h,
                extra_h: desired_h.saturating_sub(base_h),
                auto_wrap,
                is_toolbar_wrap,
                gap_before,
                raw_row,
            });
        }

        if items.is_empty() {
            return;
        }

        let base_bottom = flow_end.unwrap_or(inner.row);
        let mut spare_rows = area.bottom().saturating_sub(base_bottom);
        let mut effective_h: Vec<usize> = items.iter().map(|it| it.base_h).collect();

        // Grant wrapped labels and wrapped toolbars spare vertical space first so
        // lines that overflow 76-80 columns wrap instead of clipping on the right.
        for (idx, item) in items.iter().enumerate() {
            if item.extra_h == 0 {
                continue;
            }
            if spare_rows > 0 {
                let take = item.extra_h.min(spare_rows);
                effective_h[idx] += take;
                spare_rows -= take;
                continue;
            }
            // If a wrapped horizontal toolbar still needs extra rows and a tall
            // scrollable/text widget sits below it, borrow from that tall widget so
            // footer/status rows below do not fall off the bottom border.
            if item.is_toolbar_wrap {
                let mut need = item.extra_h;
                for other_idx in (idx + 1)..items.len() {
                    if need == 0 {
                        break;
                    }
                    if is_tall_flex_widget(items[other_idx].child.kind)
                        && effective_h[other_idx] >= 8
                    {
                        let avail = effective_h[other_idx] - 6;
                        let borrow = need.min(avail);
                        effective_h[other_idx] -= borrow;
                        effective_h[idx] += borrow;
                        need -= borrow;
                    }
                }
            }
        }

        let mut next_end: Option<usize> = None;
        for (idx, item) in items.iter().enumerate() {
            let row = next_end.map_or(item.raw_row, |end| end + item.gap_before);
            let rect = clamp_rect(Rect::new(row, item.col, item.width, effective_h[idx]), area);
            if rect.is_empty() {
                continue;
            }
            self.placements.push((parent.id, item.child.id, rect));
            if item.auto_wrap && effective_h[idx] > 1 {
                widgets::draw_label_with_wrap(self, item.child, rect, LabelWrap::WordChar);
            } else {
                widgets::draw(self, item.child, rect);
            }
            next_end = Some(rect.bottom());
        }
    }

    fn draw_horizontal_children(
        &mut self,
        parent: &WidgetSpec,
        area: Rect,
        inner: Rect,
        gap: usize,
    ) {
        let plan = self.plan_horizontal_children(parent, area, inner, gap);
        let max_row = plan.entries.iter().map(|e| e.row_offset).max().unwrap_or(0);
        let row_h = if max_row > 0 { 1 } else { area.height };
        for entry in plan.entries {
            let Some(child) = self.ctx.widgets.get(&entry.child_id) else {
                continue;
            };
            let child_h = if max_row > 0 { row_h } else { entry.height };
            let rect = clamp_rect(
                Rect::new(
                    entry.base_row + entry.row_offset,
                    entry.col,
                    entry.width,
                    child_h,
                ),
                area,
            );
            if rect.is_empty() {
                continue;
            }
            self.placements.push((parent.id, entry.child_id, rect));
            widgets::draw(self, child, rect);
        }
    }

    fn plan_horizontal_children(
        &self,
        parent: &WidgetSpec,
        area: Rect,
        inner: Rect,
        gap: usize,
    ) -> HorizontalPlan {
        let child_ids: Vec<WidgetId> = self.children_of(parent.id).to_vec();
        let mut items: Vec<HorizItem<'_>> = Vec::new();
        let mut cursor_col = inner.col;
        let mut flow_end: Option<usize> = None;
        let mut flow_px_end: Option<i32> = None;
        let mut prev_progress: Option<i32> = None;

        for child_id in child_ids {
            if self.ctx.hidden.contains(&child_id) {
                continue;
            }
            let Some(child) = self.ctx.widgets.get(&child_id) else {
                continue;
            };
            if child.kind == WidgetKind::Window {
                continue;
            }
            // In TUI, ProgressBar already prints ` NN%` at the end of its bar;
            // elide an immediately following sibling Label that repeats `NN%`
            // so horizontal header rows do not render `25%  25`.
            if child.kind == WidgetKind::Label {
                if let Some(pct) = prev_progress {
                    if child
                        .text
                        .as_deref()
                        .map(str::trim)
                        .is_some_and(|t| t == format!("{pct}%"))
                    {
                        continue;
                    }
                }
            }
            prev_progress = progress_percent_value(child);

            let (width, height) = self.base_child_size(child);
            let (row, mut col) = match child.position {
                Some((x, y)) => (area.row + px_to_row(y), area.col + px_to_col(x)),
                None => (inner.row, cursor_col),
            };
            let gap_before = if let (Some(end), Some((x, _y)), Some(prev_px_end)) =
                (flow_end, child.position, flow_px_end)
            {
                let g = px_to_cols_nearest(x - prev_px_end);
                col = end + g;
                g
            } else if let Some(end) = flow_end {
                let target = col.max(end);
                let g = target.saturating_sub(end);
                col = target;
                g
            } else {
                0
            };

            flow_end = Some(col.saturating_add(width));
            flow_px_end = match (child.position, child.size) {
                (Some((x, _y)), Some((w, _h))) => Some(x + w),
                _ => None,
            };
            cursor_col = col.saturating_add(width).saturating_add(gap);

            items.push(HorizItem {
                child,
                row,
                col,
                width,
                height,
                gap_before,
            });
        }

        if items.is_empty() {
            return HorizontalPlan {
                entries: Vec::new(),
                rows: 0,
            };
        }

        let natural_right = items
            .last()
            .map(|it| it.col.saturating_add(it.width))
            .unwrap_or(area.col);
        if natural_right <= area.right() {
            let entries = items
                .into_iter()
                .map(|it| HorizontalEntry {
                    child_id: it.child.id,
                    base_row: it.row,
                    row_offset: 0,
                    col: it.col,
                    width: it.width,
                    height: it.height,
                })
                .collect();
            return HorizontalPlan { entries, rows: 1 };
        }

        // Row overflows `area.right()`: recover space before any trailing item
        // is truncated to fragments like `C...`, `PA...`, or `RE...`.
        let mut widths: Vec<usize> = items.iter().map(|it| it.width).collect();
        let mut gaps: Vec<usize> = items.iter().map(|it| it.gap_before).collect();
        let mut lead_col = items[0].col;
        let soft_mins: Vec<usize> = items
            .iter()
            .map(|it| horizontal_soft_min(self, it.child, it.width, it.height))
            .collect();
        let strict_mins: Vec<usize> = items
            .iter()
            .map(|it| horizontal_strict_min(self, it.child, it.width, it.height))
            .collect();

        let span = |l: usize, ws: &[usize], gs: &[usize]| -> usize {
            (l - area.col) + ws.iter().sum::<usize>() + gs.iter().skip(1).sum::<usize>()
        };

        let mut overflow = span(lead_col, &widths, &gaps).saturating_sub(area.width);
        if overflow > 0 && lead_col > inner.col {
            let trim = (lead_col - inner.col).min(overflow);
            lead_col -= trim;
            overflow -= trim;
        }
        if overflow > 0 {
            overflow = shrink_widths_to_mins(&mut widths, &soft_mins, overflow);
        }
        if overflow > 0 {
            for g in gaps.iter_mut().skip(1) {
                if overflow == 0 {
                    break;
                }
                if *g > 1 {
                    let drop = (*g - 1).min(overflow);
                    *g -= drop;
                    overflow -= drop;
                }
            }
        }

        if overflow == 0 {
            let entries = pack_single_horizontal_row(&items, lead_col, &widths, &gaps);
            return HorizontalPlan { entries, rows: 1 };
        }

        let all_buttons = items.iter().all(|it| it.child.kind == WidgetKind::Button);
        if all_buttons {
            // Pure-button toolbars keep full `[ Label ]` button readability by
            // wrapping excess buttons onto a second row instead of cramping labels.
            let entries = wrap_horizontal_buttons(&items, area, inner, &widths, gap);
            let rows = entries.iter().map(|e| e.row_offset + 1).max().unwrap_or(1);
            return HorizontalPlan { entries, rows };
        }

        // Mixed rows (e.g. input/picker + action buttons) squeeze down to strict
        // compact button/input widths on one row so lists below keep their rows.
        overflow = shrink_widths_to_mins(&mut widths, &strict_mins, overflow);
        if overflow > 0 {
            for g in gaps.iter_mut().skip(1) {
                if overflow == 0 {
                    break;
                }
                let drop = (*g).min(overflow);
                *g -= drop;
                overflow -= drop;
            }
        }
        let entries = pack_single_horizontal_row(&items, lead_col, &widths, &gaps);
        HorizontalPlan { entries, rows: 1 }
    }

    /// Natural cell size of a widget before explicit size overrides apply.
    pub(crate) fn natural_size(&self, spec: &WidgetSpec) -> (usize, usize) {
        match spec.kind {
            WidgetKind::Window => (self.grid.cols().max(1), self.grid.rows().max(1)),
            WidgetKind::Container => self.flow_children_size(spec),
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => {
                let (width, height) = self.flow_children_size(spec);
                (width.saturating_add(2), height.max(1).saturating_add(2))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs => {
                let strip = spec
                    .tab_items
                    .iter()
                    .map(|tab| tab.chars().count() + 2)
                    .sum::<usize>()
                    .max(8);
                let mut max_child_w = 0usize;
                let mut max_child_h = 0usize;
                for child_id in self.children_of(spec.id) {
                    if self.ctx.hidden.contains(child_id) {
                        continue;
                    }
                    if let Some(child) = self.ctx.widgets.get(child_id) {
                        let (child_w, child_h) = match child.size {
                            Some((w, h)) => (px_to_cols(w), px_to_rows(h)),
                            None => self.natural_size(child),
                        };
                        max_child_w = max_child_w.max(child_w);
                        max_child_h = max_child_h.max(child_h);
                    }
                }
                (strip.max(max_child_w), max_child_h.max(1).saturating_add(2))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => {
                let mut width = 0usize;
                let mut height = 0usize;
                for child_id in self.children_of(spec.id) {
                    if let Some(child) = self.ctx.widgets.get(child_id) {
                        let (child_w, child_h) = match child.size {
                            Some((w, h)) => (px_to_cols(w), px_to_rows(h)),
                            None => self.natural_size(child),
                        };
                        width = width.saturating_add(child_w);
                        height = height.max(child_h);
                    }
                }
                (width.saturating_add(1).max(6), height.max(3))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => (10, 1),
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => (240 / 10, 1),
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea => (28, 6),
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox | WidgetKind::RadioButton | WidgetKind::ComboBox => {
                let text = spec.text.as_deref().unwrap_or("");
                (text.chars().count().max(6) + 16, 1)
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => {
                let text = spec.text.as_deref().unwrap_or("");
                (text.chars().count().max(6) + 16, 1)
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar => {
                let text = spec.text.as_deref().unwrap_or("");
                (text.chars().count().max(6) + 16, 1)
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                let text = spec.text.as_deref().unwrap_or("");
                let url = spec.link_url.as_deref().unwrap_or("");
                (text.chars().count() + url.chars().count() + 3, 1)
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView => {
                let rows = spec.list_rows.len().max(spec.data_list_items.len());
                let width = spec
                    .list_columns
                    .iter()
                    .map(|column| column.title.chars().count())
                    .sum::<usize>()
                    .max(
                        spec.list_rows
                            .iter()
                            .flatten()
                            .map(|cell| cell.chars().count())
                            .max()
                            .unwrap_or(0),
                    );
                (
                    width.max(8).saturating_add(4),
                    rows.max(1).saturating_add(2),
                )
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList => {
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
                let width = rows
                    .iter()
                    .map(|row| row.chars().count())
                    .max()
                    .unwrap_or(0);
                (width.max(8).saturating_add(2), rows.len().max(1))
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => {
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
                let width = rows
                    .iter()
                    .map(|row| row.chars().count())
                    .max()
                    .unwrap_or(0);
                (width.max(8).saturating_add(5), rows.len().max(1))
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView => {
                let mut rows: Vec<String> = spec
                    .tree_items
                    .iter()
                    .flat_map(|item| item.indented_rows())
                    .collect();
                if rows.is_empty() {
                    if let Some(ref text) = spec.text {
                        rows.extend(text.lines().filter(|l| !l.is_empty()).map(str::to_owned));
                    }
                }
                let width = rows
                    .iter()
                    .map(|row| row.chars().count())
                    .max()
                    .unwrap_or(0);
                (width.max(10).saturating_add(2), rows.len().max(1))
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => {
                let rows = spec.data_grid_rows.len();
                let columns = spec
                    .data_grid_rows
                    .iter()
                    .map(Vec::len)
                    .max()
                    .unwrap_or(0)
                    .max(1);
                let height: usize = (0..rows)
                    .map(|row| {
                        let px = self
                            .ctx
                            .data_grid_row_heights
                            .get(&(spec.id, row))
                            .copied()
                            .unwrap_or(CELL_HEIGHT_PX as i32);
                        px_to_rows(px).max(1)
                    })
                    .sum();
                (
                    columns.saturating_mul(8).max(24),
                    height.max(1).saturating_add(2),
                )
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => (22, 9),
            WidgetKind::Toolbar => {
                let width = spec
                    .toolbar_items
                    .iter()
                    .map(|item| match item {
                        native_gui_core::ToolbarItem::Tool(tool) => tool.label.chars().count() + 5,
                        native_gui_core::ToolbarItem::Separator => 1,
                    })
                    .sum::<usize>();
                let height =
                    if spec.toolbar_orientation == native_gui_core::ToolbarOrientation::Vertical {
                        spec.toolbar_items.len()
                    } else {
                        1
                    };
                (width.max(8), height.max(1))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => (28, 7),
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog | WidgetKind::ColorDialog | WidgetKind::FontDialog => {
                (48, 7)
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas => (24, 10),
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => (48, 10),
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => (24, 8),
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText => {
                let lines = text_lines(spec.text.as_deref().unwrap_or(""));
                let width = lines
                    .iter()
                    .map(|line| line.chars().count())
                    .max()
                    .unwrap_or(1);
                (width.max(8), lines.len().max(1))
            }
            WidgetKind::Label => {
                let lines = text_lines(spec.text.as_deref().unwrap_or(""));
                let width = lines
                    .iter()
                    .map(|line| line.chars().count())
                    .max()
                    .unwrap_or(1);
                (width.max(1), lines.len().max(1))
            }
            WidgetKind::Button => {
                let text = spec.text.as_deref().unwrap_or("");
                let icon_width = spec
                    .icon
                    .map(|role| role.as_str().chars().count() + 3)
                    .unwrap_or(0);
                (text.chars().count().max(1) + icon_width + 4, 1)
            }
            _ => {
                let label = widgets::kind_label(spec.kind);
                (label.chars().count().max(1) + 2, 1)
            }
        }
    }

    /// Natural size of a container's children flow plus its padding and gap.
    fn flow_children_size(&self, spec: &WidgetSpec) -> (usize, usize) {
        let vertical = spec.container_direction != Some(ContainerDirection::Horizontal);
        let gap = if vertical {
            px_to_rows(spec.container_gap.unwrap_or(0))
        } else {
            px_to_cols(spec.container_gap.unwrap_or(0))
        };
        let mut width = 0usize;
        let mut height = 0usize;
        let mut count = 0usize;
        for child_id in self.children_of(spec.id) {
            if self.ctx.hidden.contains(child_id) {
                continue;
            }
            let Some(child) = self.ctx.widgets.get(child_id) else {
                continue;
            };
            let (child_w, child_h) = match child.size {
                Some((w, h)) => (px_to_cols(w), px_to_rows(h)),
                None => self.natural_size(child),
            };
            if vertical {
                width = width.max(child_w);
                height = height.saturating_add(child_h);
            } else {
                width = width.saturating_add(child_w);
                height = height.max(child_h);
            }
            count += 1;
        }
        if count == 0 {
            return (1, 1);
        }
        let padding_x = px_to_cols(spec.container_padding.unwrap_or(0));
        let padding_y = px_to_rows(spec.container_padding.unwrap_or(0));
        if vertical {
            (
                width.saturating_add(padding_x * 2),
                height
                    .saturating_add(gap.saturating_mul(count.saturating_sub(1)))
                    .saturating_add(padding_y * 2),
            )
        } else {
            (
                width
                    .saturating_add(gap.saturating_mul(count.saturating_sub(1)))
                    .saturating_add(padding_x * 2),
                height.saturating_add(padding_y * 2),
            )
        }
    }

    /// Draws a window frame and its child flow.
    /// Draws one labeled row per visible tray request in the reserved
    /// footer at the bottom of the frame.
    ///
    /// The TUI lane has no OS notification area, so the footer is the visible
    /// evidence of a typed degradation rather than a simulated tray.
    pub(crate) fn draw_tray_placeholders(&mut self) {
        if self.ctx.tray_placeholders.is_empty() {
            return;
        }
        let row_count = tray_placeholder_rows(self.ctx.tray_placeholders.len(), self.grid.rows());
        // Sit the footer immediately under the window, not at the bottom of a
        // taller capture grid. window_rect already reserves these rows so the
        // two never overlap.
        let start_row = self
            .ctx
            .roots
            .iter()
            .find_map(|&id| {
                let spec = self.ctx.widgets.get(&id)?;
                if spec.kind != WidgetKind::Window {
                    return None;
                }
                Some(self.window_rect(spec).bottom())
            })
            .unwrap_or_else(|| self.grid.rows().saturating_sub(row_count))
            .min(self.grid.rows().saturating_sub(row_count));
        let label_style =
            CellStyle::new(Color::rgb(0xff, 0xd7, 0x8a), Color::rgb(0x2a, 0x1f, 0x14))
                .with_bold(true);
        let detail_style = CellStyle::new(MUTED_FG, Color::rgb(0x2a, 0x1f, 0x14));
        for (index, placeholder) in self.ctx.tray_placeholders.iter().enumerate() {
            let row = start_row + index * 2;
            if row >= self.grid.rows() {
                break;
            }
            self.grid.fill(row, 0, self.grid.cols(), 1, label_style);
            self.grid.put_str(row, 0, &placeholder.label(), label_style);
            let detail_row = row + 1;
            if detail_row < self.grid.rows() {
                self.grid
                    .fill(detail_row, 0, self.grid.cols(), 1, detail_style);
                self.grid
                    .put_str(detail_row, 0, &placeholder.detail(), detail_style);
            }
        }
    }

    pub(crate) fn draw_window(&mut self, spec: &WidgetSpec, rect: Rect) {
        let style = self.style_for(spec);
        self.fill(rect, style);

        if rect.width < 2 || rect.height < 2 {
            let title = spec.text.as_deref().unwrap_or("Native GUI TUI");
            self.put_str(rect.row, rect.col, title, style.with_bold(true), rect.width);
            return;
        }

        let border_style = CellStyle::new(Color::rgb(0x6e, 0x76, 0x81), style.bg);
        self.draw_border(rect, border_style);

        let title = spec.text.as_deref().unwrap_or("Native GUI TUI");
        // White on the accent blue, not near-black: dark caption text on this
        // bar failed contrast in every TUI capture (review T4).
        let bar_style = CellStyle::new(Color::rgb(0xff, 0xff, 0xff), Color::rgb(0x2f, 0x81, 0xf7));
        let bar_width = rect.width.saturating_sub(2);
        if bar_width > 0 {
            self.fill(Rect::new(rect.row, rect.col + 1, bar_width, 1), bar_style);
            let title_limit = bar_width.saturating_sub(1);
            self.put_str(
                rect.row,
                rect.col + 2,
                title,
                bar_style.with_bold(true),
                title_limit,
            );
        }

        let mut content = rect.inset(1);
        if widgets::menus::draw_menu_bar(
            self,
            Rect::new(content.row, content.col, content.width, 1),
            spec.id,
        ) {
            content = Rect::new(
                content.row + 1,
                content.col,
                content.width,
                content.height.saturating_sub(1),
            );
        }
        if content.height > 1
            && widgets::menus::draw_context_hint(
                self,
                Rect::new(content.bottom() - 1, content.col, content.width, 1),
                spec.id,
            )
        {
            content = Rect::new(
                content.row,
                content.col,
                content.width,
                content.height.saturating_sub(1),
            );
        }
        self.draw_children(spec, content);
    }

    /// Draws a one-cell ASCII border around `rect`.
    pub(crate) fn draw_border(&mut self, rect: Rect, style: CellStyle) {
        if rect.width < 2 || rect.height < 2 {
            return;
        }
        let right = rect.right() - 1;
        let bottom = rect.bottom() - 1;
        for col in rect.col + 1..right {
            self.grid.put(rect.row, col, '-', style);
            self.grid.put(bottom, col, '-', style);
        }
        for row in rect.row + 1..bottom {
            self.grid.put(row, rect.col, '|', style);
            self.grid.put(row, right, '|', style);
        }
        self.grid.put(rect.row, rect.col, '+', style);
        self.grid.put(rect.row, right, '+', style);
        self.grid.put(bottom, rect.col, '+', style);
        self.grid.put(bottom, right, '+', style);
    }

    /// Returns the window rectangle in cell space.
    fn window_rect(&self, spec: &WidgetSpec) -> Rect {
        let (col, row) = match spec.position {
            Some((x, y)) => (px_to_col(x), px_to_row(y)),
            None => (0, 0),
        };
        let tray_rows = tray_placeholder_rows(self.ctx.tray_placeholders.len(), self.grid.rows());
        let available_w = self.grid.cols().saturating_sub(col);
        let available_h = self
            .grid
            .rows()
            .saturating_sub(tray_rows)
            .saturating_sub(row);
        let (width, height) = match spec.size {
            Some((w, h)) => (px_to_cols(w), px_to_rows(h)),
            None => (available_w, available_h),
        };
        Rect::new(row, col, width.min(available_w), height.min(available_h))
    }
}

/// Splits text into the lines a label shows before wrapping.
pub(crate) fn text_lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

/// Wraps `text` to `width` columns according to `wrap`.
pub(crate) fn wrap_lines(text: &str, width: usize, wrap: LabelWrap) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }
    match wrap {
        LabelWrap::None => text_lines(text),
        LabelWrap::Char => text
            .split('\n')
            .flat_map(|line| {
                let chars: Vec<char> = line.chars().collect();
                if chars.is_empty() {
                    return vec![String::new()];
                }
                chars
                    .chunks(width)
                    .map(|chunk| chunk.iter().collect())
                    .collect()
            })
            .collect(),
        LabelWrap::Word | LabelWrap::WordChar => {
            let break_words = wrap == LabelWrap::WordChar;
            let mut out = Vec::new();
            for paragraph in text.split('\n') {
                wrap_paragraph(paragraph, width, break_words, &mut out);
            }
            out
        }
    }
}

fn wrap_paragraph(paragraph: &str, width: usize, break_words: bool, out: &mut Vec<String>) {
    if paragraph.is_empty() {
        out.push(String::new());
        return;
    }
    let mut current = String::new();
    for word in paragraph.split_whitespace() {
        let word_len = word.chars().count();
        if current.is_empty() {
            if word_len <= width || !break_words {
                current.push_str(word);
            } else {
                let chars: Vec<char> = word.chars().collect();
                for chunk in chars.chunks(width) {
                    out.push(chunk.iter().collect());
                }
            }
        } else if current.chars().count() + 1 + word_len <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            out.push(std::mem::take(&mut current));
            if word_len <= width || !break_words {
                current.push_str(word);
            } else {
                let chars: Vec<char> = word.chars().collect();
                for chunk in chars.chunks(width) {
                    out.push(chunk.iter().collect());
                }
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
}

/// Clamps `rect` so it stays inside `bounds`.
pub(crate) fn clamp_rect(rect: Rect, bounds: Rect) -> Rect {
    if bounds.is_empty() || rect.is_empty() {
        return Rect::new(bounds.row, bounds.col, 0, 0);
    }
    if rect.row >= bounds.bottom() || rect.col >= bounds.right() {
        return Rect::new(bounds.row, bounds.col, 0, 0);
    }
    let row = rect.row.max(bounds.row);
    let col = rect.col.max(bounds.col);
    let width = rect.right().min(bounds.right()) - col;
    let height = rect.bottom().min(bounds.bottom()) - row;
    Rect::new(row, col, width, height)
}

/// Remaps near-white / light-grey chrome fills to the dark cell palette.
///
/// Desktop scenes often paint the window or a root container white. Honouring
/// that on a dark terminal washed out the frame and left text-area glyphs on
/// a dark default background (black bars on a light fill). Colourful
/// backgrounds (the background-colors widget, swatches) are kept.
pub(crate) fn adapt_terminal_background(color: Color) -> Color {
    let r = color.r as f32;
    let g = color.g as f32;
    let b = color.b as f32;
    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let sat = if max <= 0.0 { 0.0 } else { (max - min) / max };
    if lum > 180.0 && sat < 0.25 {
        CellStyle::DEFAULT.bg
    } else {
        color
    }
}

/// Picks a legible foreground for `background`.
pub(crate) fn readable_foreground(background: Color) -> Color {
    let luminance =
        0.299 * background.r as f32 + 0.587 * background.g as f32 + 0.114 * background.b as f32;
    if luminance > 150.0 {
        Color::rgb(0x1a, 0x1a, 0x1a)
    } else {
        Color::rgb(0xe6, 0xe6, 0xe6)
    }
}

/// Returns the alignment column for `text` inside `rect`.
pub(crate) fn aligned_col(rect: Rect, text: &str, alignment: LabelAlignment) -> usize {
    let text_width = text.chars().count();
    match alignment {
        LabelAlignment::Left => rect.col,
        LabelAlignment::Center => rect
            .col
            .saturating_add(rect.width.saturating_sub(text_width) / 2),
        LabelAlignment::Right => rect
            .col
            .saturating_add(rect.width.saturating_sub(text_width)),
    }
}

/// Truncates `text` to `width` cells, appending at most one `…` when it
/// does not fit. A second pass (or a cell that was already ellipsized)
/// must not turn `"EM…"` into `"EM……"`.
pub(crate) fn fit(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let core = text.trim_end_matches('…');
    let text_count = text.chars().count();
    let extra = text_count - core.chars().count();
    if text_count <= width && extra <= 1 {
        return text.to_owned();
    }
    if width == 1 {
        return "…".to_owned();
    }
    if extra > 1 && core.chars().count() < width {
        let mut out = core.to_owned();
        out.push('…');
        return out;
    }
    let mut out: String = core.chars().take(width - 1).collect();
    if !out.ends_with('…') {
        out.push('…');
    }
    out
}

struct HorizItem<'a> {
    child: &'a WidgetSpec,
    row: usize,
    col: usize,
    width: usize,
    height: usize,
    gap_before: usize,
}

struct HorizontalEntry {
    child_id: WidgetId,
    base_row: usize,
    row_offset: usize,
    col: usize,
    width: usize,
    height: usize,
}

struct HorizontalPlan {
    entries: Vec<HorizontalEntry>,
    rows: usize,
}

fn is_tall_flex_widget(kind: WidgetKind) -> bool {
    match kind {
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextArea | WidgetKind::RichText => true,
        #[cfg(feature = "widgets-data")]
        WidgetKind::ListView
        | WidgetKind::TreeView
        | WidgetKind::DataGrid
        | WidgetKind::DataList => true,
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas => true,
        _ => false,
    }
}

fn progress_percent_value(spec: &WidgetSpec) -> Option<i32> {
    #[cfg(feature = "widgets-range")]
    if spec.kind == WidgetKind::ProgressBar {
        let min = spec.range.map(|r| r.0).unwrap_or(0);
        let max = spec.range.map(|r| r.1).unwrap_or(100);
        let value = spec.value.unwrap_or(min);
        return Some((fraction(value, min, max) * 100.0).round() as i32);
    }
    let _ = spec;
    None
}

fn button_text_width(spec: &WidgetSpec) -> usize {
    let text_len = spec.text.as_deref().unwrap_or("").chars().count();
    let icon_w = spec
        .icon
        .map(|role| role.as_str().chars().count() + 3)
        .unwrap_or(0);
    (text_len + icon_w).max(1)
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(unused_variables))]
fn horizontal_soft_min(
    painter: &Painter<'_, '_>,
    child: &WidgetSpec,
    base_w: usize,
    base_h: usize,
) -> usize {
    match child.kind {
        WidgetKind::Button => button_text_width(child) + 4,
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FileChooserDialog if base_h <= 2 => {
            let action_len = crate::widgets::pickers::compact_file_chooser_action(child)
                .chars()
                .count();
            (action_len + 8).min(17).min(base_w.max(10))
        }
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextInput => base_w.min(12),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::ComboBox => painter.natural_size(child).0.min(base_w).max(8),
        #[cfg(feature = "widgets-range")]
        WidgetKind::ProgressBar => base_w.min(14),
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider | WidgetKind::SpinBox => {
            painter.natural_size(child).0.min(base_w).max(10)
        }
        _ => painter.natural_size(child).0.min(base_w).max(1),
    }
}

#[cfg_attr(not(feature = "widgets-pickers"), allow(unused_variables))]
fn horizontal_strict_min(
    painter: &Painter<'_, '_>,
    child: &WidgetSpec,
    base_w: usize,
    base_h: usize,
) -> usize {
    match child.kind {
        WidgetKind::Button => button_text_width(child) + 2,
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FileChooserDialog if base_h <= 2 => 15.min(
            crate::widgets::pickers::compact_file_chooser_action(child)
                .chars()
                .count()
                + 8,
        ),
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextInput => base_w.min(8),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::ComboBox => 8.min(base_w).max(6),
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar => base_w.min(10),
        _ => horizontal_soft_min(painter, child, base_w, base_h),
    }
}

fn shrink_widths_to_mins(widths: &mut [usize], mins: &[usize], mut overflow: usize) -> usize {
    while overflow > 0 {
        let mut best_idx = None;
        let mut best_slack = 0usize;
        for (idx, (&w, &m)) in widths.iter().zip(mins.iter()).enumerate() {
            let slack = w.saturating_sub(m);
            if slack > best_slack {
                best_slack = slack;
                best_idx = Some(idx);
            }
        }
        let Some(idx) = best_idx else {
            break;
        };
        widths[idx] -= 1;
        overflow -= 1;
    }
    overflow
}

fn pack_single_horizontal_row(
    items: &[HorizItem<'_>],
    lead_col: usize,
    widths: &[usize],
    gaps: &[usize],
) -> Vec<HorizontalEntry> {
    let mut entries = Vec::with_capacity(items.len());
    let mut col = lead_col;
    for (idx, it) in items.iter().enumerate() {
        if idx > 0 {
            col = col.saturating_add(gaps[idx]);
        }
        entries.push(HorizontalEntry {
            child_id: it.child.id,
            base_row: it.row,
            row_offset: 0,
            col,
            width: widths[idx],
            height: it.height,
        });
        col = col.saturating_add(widths[idx]);
    }
    entries
}

fn wrap_horizontal_buttons(
    items: &[HorizItem<'_>],
    area: Rect,
    inner: Rect,
    widths: &[usize],
    gap: usize,
) -> Vec<HorizontalEntry> {
    let row_gap = gap.max(1);
    let mut entries = Vec::with_capacity(items.len());
    let mut row_offset = 0usize;
    let mut col = inner.col;
    let mut first_in_row = true;

    for (idx, it) in items.iter().enumerate() {
        let w = widths[idx]
            .max(button_text_width(it.child) + 4)
            .min(area.width)
            .max(1);
        let needed = if first_in_row { w } else { row_gap + w };
        if !first_in_row && col.saturating_add(needed) > area.right() {
            row_offset += 1;
            col = inner.col;
            first_in_row = true;
        }
        if !first_in_row {
            col = col.saturating_add(row_gap);
        }
        entries.push(HorizontalEntry {
            child_id: it.child.id,
            base_row: it.row,
            row_offset,
            col,
            width: w,
            height: 1,
        });
        col = col.saturating_add(w);
        first_in_row = false;
    }
    entries
}

/// Maps a value in `[min, max]` to a 0..=1 fraction.
#[cfg(feature = "widgets-range")]
pub(crate) fn fraction(value: i32, min: i32, max: i32) -> f32 {
    if max <= min {
        return 0.0;
    }
    let clamped = value.clamp(min, max);
    (clamped - min) as f32 / (max - min) as f32
}

#[cfg(test)]
mod fit_tests {
    use super::fit;

    #[test]
    fn fit_leaves_short_text_alone() {
        assert_eq!(fit("hello", 10), "hello");
        assert_eq!(fit("hello", 5), "hello");
    }

    #[test]
    fn fit_adds_a_single_ellipsis() {
        assert_eq!(fit("hello", 4), "hel…");
        assert_eq!(fit("hello", 1), "…");
        assert_eq!(fit("hello", 0), "");
    }

    #[test]
    fn fit_does_not_stack_ellipses() {
        assert_eq!(fit("EM…", 4), "EM…");
        assert_eq!(fit("EM…", 3), "EM…");
        assert_eq!(fit("EM……", 4), "EM…");
        assert_eq!(fit("alice.johnson@example.com", 4), "ali…");
        // A line already ellipsized in each cell must not gain a second
        // trailing ellipsis when the row is one cell too wide.
        let line = "1 | AL… | EM…";
        let out = fit(line, line.chars().count() - 1);
        assert!(!out.contains("……"), "double ellipsis in {out:?}");
        assert!(
            out.chars().filter(|c| *c == '…').count() <= line.chars().filter(|c| *c == '…').count(),
            "added an extra ellipsis: {out:?}"
        );
    }
}
