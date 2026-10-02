//! Left-column and shell layout geometry for the WYSIWYG visual designer (backlog B-660).
//!
//! Provides proportional heights, non-overlapping bounds, and container
//! geometry for the left pane controls:
//! - Palette `DataList` (available widget kinds)
//! - Widget Tree `DataList` (document node hierarchy)
//! - Recents `DataList` (recent design files or placeholder notice)

use native_gui_rs::{Backend, ContainerDirection, GuiResult, Ui, WidgetId};

/// Proportional ratios for the left-column lists within available height.
pub const PALETTE_HEIGHT_RATIO: f32 = 0.45;
pub const TREE_HEIGHT_RATIO: f32 = 0.35;
#[allow(dead_code)]
pub const RECENTS_HEIGHT_RATIO: f32 = 0.20;

/// Uniform spacing between list controls in the left column.
pub const LEFT_COL_GAP: i32 = 6;

/// Default shell vertical chrome heights.
pub const TOOLBAR_HEIGHT: i32 = 36;
pub const TABS_HEIGHT: i32 = 30;
pub const STATUS_HEIGHT: i32 = 24;

/// Computed bounds and offsets for the left-column list controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftColLayout {
    pub palette_height: i32,
    pub tree_height: i32,
    pub recents_height: i32,
    pub palette_y: i32,
    pub tree_y: i32,
    pub recents_y: i32,
}

impl LeftColLayout {
    /// Computes proportional heights and vertical offsets for the palette, tree,
    /// and recents lists given the total available height of `left_col`.
    pub fn compute(left_height: i32) -> Self {
        let total_gaps = 2 * LEFT_COL_GAP;
        let available = (left_height - total_gaps).max(60);
        let palette_h = ((available as f32) * PALETTE_HEIGHT_RATIO).round() as i32;
        let tree_h = ((available as f32) * TREE_HEIGHT_RATIO).round() as i32;
        let recents_h = (available - palette_h - tree_h).max(20);

        let palette_y = 0;
        let tree_y = palette_h + LEFT_COL_GAP;
        let recents_y = tree_y + tree_h + LEFT_COL_GAP;

        Self {
            palette_height: palette_h,
            tree_height: tree_h,
            recents_height: recents_h,
            palette_y,
            tree_y,
            recents_y,
        }
    }
}

/// Applies proportional non-overlapping bounds to the left column's list controls.
pub fn apply_left_col_layout<B: Backend>(
    ui: &mut Ui<B>,
    left_col: WidgetId,
    palette: WidgetId,
    tree_list: WidgetId,
    recents_list: WidgetId,
    left_width: i32,
    left_height: i32,
) -> GuiResult<LeftColLayout> {
    let _ = ui.set_container_direction(left_col, ContainerDirection::Vertical);
    let _ = ui.set_container_gap(left_col, LEFT_COL_GAP);

    let layout = LeftColLayout::compute(left_height);

    ui.set_size(palette, left_width, layout.palette_height)?;
    ui.set_position(palette, 0, layout.palette_y)?;

    ui.set_size(tree_list, left_width, layout.tree_height)?;
    ui.set_position(tree_list, 0, layout.tree_y)?;

    ui.set_size(recents_list, left_width, layout.recents_height)?;
    ui.set_position(recents_list, 0, layout.recents_y)?;

    Ok(layout)
}

/// Computes the left column width and split height for a given window size.
pub fn compute_split_dimensions(window_width: i32, window_height: i32) -> (i32, i32, i32, i32) {
    let status_y = (window_height - STATUS_HEIGHT).max(TOOLBAR_HEIGHT + TABS_HEIGHT + 60);
    let split_y = TOOLBAR_HEIGHT + TABS_HEIGHT;
    let split_h = (status_y - split_y).max(100);

    let divider = 8;
    let left_w = ((window_width - divider) / 2).max(180);
    let right_w = (window_width - left_w - divider).max(180);

    (left_w, right_w, split_y, split_h)
}
