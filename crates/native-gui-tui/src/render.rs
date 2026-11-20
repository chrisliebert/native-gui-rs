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
        let style = CellStyle::new(fg, bg);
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

        let child_ids: Vec<WidgetId> = self.children_of(parent.id).to_vec();
        let mut cursor_row = inner.row;
        let mut cursor_col = inner.col;
        // End (exclusive) of the previous sibling along the flow axis. A flex
        // line never overlaps siblings on its main axis, so a laid-out child
        // that would start above/left of its predecessor's last cell is the
        // product of compression or cell rounding, not intent. Pushing it to
        // the next free cell keeps every sibling readable; whatever no longer
        // fits is clipped at the frame edge instead of overprinted (r6b).
        let mut flow_end: Option<usize> = None;
        // Pixel end of the previous sibling in the computed layout.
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

            let natural = self.natural_size(child);
            let (mut width, mut height) = match child.size {
                // A push button is one line of text. Desktop scenes give
                // buttons 24-36 px, which rounds to two rows and left the
                // label on the top row of a half-empty block, so stacked
                // buttons looked uneven and the last one fell off the
                // frame (B-1559). Only a deliberately tall button keeps
                // extra rows.
                Some((w, h)) if child.kind == WidgetKind::Button && h < 40 => (px_to_cols(w), 1),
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
            width = width.max(1);
            height = height.max(1);

            let (mut row, mut col) = match child.position {
                Some((x, y)) => (area.row + px_to_row(y), area.col + px_to_col(x)),
                None => (cursor_row, cursor_col),
            };
            if let (Some(end), Some((x, y)), Some(prev_px_end)) =
                (flow_end, child.position, flow_px_end)
            {
                // Quantize the laid-out gap to the previous sibling rather
                // than the absolute offset: a 44 px key pitch is 5.5 cells,
                // so flooring absolute x made calculator rows ragged, while
                // a uniform 4 px gap maps to the same cell count every time.
                // Vertical gaps floor, so the 6-10 px gaps desktop scenes
                // use do not each burn one of the 22 content rows; horizontal
                // gaps round to the nearest column, so a checkbox keeps its
                // one-cell space before its label.
                if vertical {
                    row = end + px_to_row(y - prev_px_end);
                } else {
                    col = end + px_to_cols_nearest(x - prev_px_end);
                }
            } else if let Some(end) = flow_end {
                if vertical {
                    row = row.max(end);
                } else {
                    col = col.max(end);
                }
            }
            let rect = clamp_rect(Rect::new(row, col, width, height), area);
            if rect.is_empty() {
                continue;
            }

            self.placements.push((parent.id, child_id, rect));
            widgets::draw(self, child, rect);
            flow_end = Some(if vertical {
                rect.bottom()
            } else {
                rect.right()
            });
            flow_px_end = match (child.position, child.size) {
                (Some((x, y)), Some((w, h))) => Some(if vertical { y + h } else { x + w }),
                _ => None,
            };

            if vertical {
                cursor_row = rect.row.saturating_add(rect.height).saturating_add(gap);
            } else {
                cursor_col = rect.col.saturating_add(rect.width).saturating_add(gap);
            }
        }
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
            WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas => (48, 10),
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
    /// Draws one honest labeled row per visible tray request in the reserved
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
        // two never overlap (B-1564).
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
    if extra > 1 && core.chars().count() + 1 <= width {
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

/// Maps a value in `[min, max]` to a 0..=1 fraction.
#[cfg(feature = "widgets-range")]
pub(crate) fn fraction(value: i32, min: i32, max: i32) -> f32 {
    if max <= min {
        return 0.0;
    }
    let clamped = value.clamp(min, max);
    (clamped - min) as f32 / (max - min) as f32
}
