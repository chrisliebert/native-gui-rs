//! Tile-grid math and viewer zoom/pan coordinate pipeline for the photo gallery (PG-110, PG-117, B-238, B-607).
//!
//! Pure geometry:
//! 1. Tile grid math: how many tiles fit in a viewport, which slice of the photo
//!    list a page shows, and where one tile sits.
//! 2. Viewer zoom and pan (PG-117): discrete zoom ladder (25%..800%), affine
//!    forward/inverse coordinate transformations, focal-point invariance, drag-pan
//!    physics, damage rect translation, and boundary viewport clamping.
//!
//! Keeping these calculations here makes every rule testable headlessly.

/// Grid shape for a viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridShape {
    pub columns: usize,
    pub tiles_per_page: usize,
}

/// Tiles that fit along one axis: at least one, `gap` between tiles.
pub fn tiles_along(available: u32, tile: u32, gap: u32) -> usize {
    if tile == 0 {
        return 1;
    }
    let count = (available + gap) / (tile + gap);
    count.max(1) as usize
}

/// Columns that fit horizontally.
pub fn columns_for(available_width: u32, tile_width: u32, gap: u32) -> usize {
    tiles_along(available_width, tile_width, gap)
}

/// Rows that fit vertically.
pub fn rows_for(available_height: u32, tile_height: u32, gap: u32) -> usize {
    tiles_along(available_height, tile_height, gap)
}

/// Full grid shape for a viewport and tile size.
pub fn grid_shape(viewport: (u32, u32), tile: (u32, u32), gap: u32) -> GridShape {
    let columns = columns_for(viewport.0, tile.0, gap);
    let rows = rows_for(viewport.1, tile.1, gap);
    GridShape {
        columns,
        tiles_per_page: (columns * rows).max(1),
    }
}

/// Responsive tile grid for a live viewport (B-810): how many columns and
/// rows of tiles the grid shows and the tile size that spreads those columns
/// across the full viewport width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileGridFit {
    pub columns: usize,
    pub rows: usize,
    pub tile: (u32, u32),
}

impl TileGridFit {
    pub fn tiles_per_page(&self) -> usize {
        (self.columns * self.rows).max(1)
    }
}

/// Fits a tile grid into `viewport`: as many `base_tile`-wide columns as fit
/// (capped at `max.0`), tiles widened to consume the leftover width while
/// keeping the base aspect ratio, then as many rows of that height as fit
/// (capped at `max.1`). The resulting grid never exceeds the viewport except
/// when even one tile row is taller than it.
pub fn fit_tile_grid(
    viewport: (u32, u32),
    base_tile: (u32, u32),
    gap: u32,
    max: (usize, usize),
) -> TileGridFit {
    let (base_width, base_height) = (base_tile.0.max(1), base_tile.1.max(1));
    let columns = columns_for(viewport.0, base_width, gap).clamp(1, max.0.max(1));
    let gaps = gap.saturating_mul(columns as u32 - 1);
    let tile_width = (viewport.0.saturating_sub(gaps) / columns as u32).max(1);
    let tile_height =
        ((u64::from(tile_width) * u64::from(base_height)) / u64::from(base_width)).max(1) as u32;
    let rows = rows_for(viewport.1, tile_height, gap).clamp(1, max.1.max(1));
    TileGridFit {
        columns,
        rows,
        tile: (tile_width, tile_height),
    }
}

/// Visible width of the gallery's first split pane, used to fit tiles.
///
/// `inspector_width` is the laid-out inspector when known. The tile grid's
/// current content width must not be used as a cap: min'ing against it
/// ratchets the grid down to a narrow column and never lets it grow into
/// leftover space.
pub fn first_pane_width(
    split_width: u32,
    split_ratio: u8,
    inspector_width: Option<u32>,
    sash: u32,
) -> u32 {
    let ratio_width =
        ((u64::from(split_width) * u64::from(split_ratio.min(100))) / 100).max(1) as u32;
    let pane_width = inspector_width
        .filter(|width| *width > 0)
        .map(|inspector| {
            split_width
                .saturating_sub(inspector)
                .saturating_sub(sash)
                .max(1)
        })
        .unwrap_or(ratio_width);
    ratio_width.min(pane_width).max(1)
}

/// Number of pages needed for `photo_count` photos (an empty library is one
/// empty page).
pub fn page_count(photo_count: usize, tiles_per_page: usize) -> usize {
    let per_page = tiles_per_page.max(1);
    photo_count.div_ceil(per_page).max(1)
}

/// Clamps a requested page into the valid range.
pub fn clamp_page(page: usize, photo_count: usize, tiles_per_page: usize) -> usize {
    page.min(page_count(photo_count, tiles_per_page).saturating_sub(1))
}

/// Half-open `[start, end)` slice of the photo list for `page`, clamped.
pub fn page_window(photo_count: usize, page: usize, tiles_per_page: usize) -> (usize, usize) {
    let per_page = tiles_per_page.max(1);
    let page = clamp_page(page, photo_count, per_page);
    let start = (page * per_page).min(photo_count);
    let end = (start + per_page).min(photo_count);
    (start, end)
}

/// Content size of the full grid (all pages) for scroll extents.
pub fn content_size(photo_count: usize, columns: usize, tile: (u32, u32), gap: u32) -> (u32, u32) {
    let columns = columns.max(1);
    let rows = photo_count.div_ceil(columns);
    if rows == 0 {
        return (0, 0);
    }
    let width = columns as u32 * tile.0 + (columns as u32 - 1) * gap;
    let height = rows as u32 * tile.1 + (rows as u32 - 1) * gap;
    (width, height)
}

/// Top-left position of tile `index` inside the grid.
pub fn tile_position(index: usize, columns: usize, tile: (u32, u32), gap: u32) -> (u32, u32) {
    let columns = columns.max(1);
    let column = index % columns;
    let row = index / columns;
    (column as u32 * (tile.0 + gap), row as u32 * (tile.1 + gap))
}

// ---------------------------------------------------------------------------
// PG-117: Photo Gallery Viewer Zoom and Pan on Canvas (B-607, B-245)
// ---------------------------------------------------------------------------

/// Minimum allowable zoom scale factor (25%, PG-117 section 3.1).
pub const MIN_ZOOM: f64 = 0.25;

/// Maximum allowable zoom scale factor (800%, PG-117 section 3.1).
pub const MAX_ZOOM: f64 = 8.00;

/// Natural 100% (1:1) scale factor.
pub const ZOOM_100_PERCENT: f64 = 1.00;

/// Default zoom factor when viewing an image.
pub const DEFAULT_ZOOM: f64 = 1.00;

/// Discrete zoom scale ladder (PG-117 section 3.1).
///
/// Prevents blurred bilinear resampling artifacts at irrational zoom levels.
pub const ZOOM_LADDER: [f64; 11] = [
    0.25, 0.3333, 0.50, 0.6667, 1.00, 1.50, 2.00, 3.00, 4.00, 6.00, 8.00,
];

/// Zoom percentages corresponding to the ladder steps.
pub const ZOOM_PERCENTAGES: [f64; 11] = [
    25.0, 33.3, 50.0, 66.7, 100.0, 150.0, 200.0, 300.0, 400.0, 600.0, 800.0,
];

/// Recommended canvas sampling filter mode for a given scale factor (PG-117 section 3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasFilterMode {
    AreaBoxAveraging,
    Bilinear,
    Nearest,
}

/// Canvas capabilities bitfield for zoom/pan fallback negotiation (PG-117 section 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CanvasCapabilities {
    pub affine_transforms: bool,
    pub image_resources: bool,
    pub subpixel_blit: bool,
}

impl CanvasCapabilities {
    pub const FULL: Self = Self {
        affine_transforms: true,
        image_resources: true,
        subpixel_blit: true,
    };

    pub const NONE: Self = Self {
        affine_transforms: false,
        image_resources: false,
        subpixel_blit: false,
    };

    /// Returns whether this backend supports hardware-accelerated zoom and pan.
    pub fn supports_zoom_pan(&self) -> bool {
        self.affine_transforms && self.image_resources
    }
}

/// Validates whether the backend canvas capabilities support hardware zoom and pan (PG-117 section 7.1).
///
/// Returns `Err("canvas_affine_transforms")` if affine transforms are unsupported (PG117-014).
pub fn validate_zoom_pan_capabilities(caps: CanvasCapabilities) -> Result<(), &'static str> {
    if !caps.affine_transforms {
        Err("canvas_affine_transforms")
    } else {
        Ok(())
    }
}

/// Returns the recommended filter mode for a zoom step index in `ZOOM_LADDER` (PG-117 section 3.1).
pub fn step_filter_mode(index: usize) -> CanvasFilterMode {
    match index {
        0 => CanvasFilterMode::AreaBoxAveraging,
        1 => CanvasFilterMode::Bilinear,
        2 => CanvasFilterMode::Bilinear, // Bilinear / Box Averaging
        3 => CanvasFilterMode::Bilinear,
        4 => CanvasFilterMode::Nearest, // 1:1 Direct Blit
        5 => CanvasFilterMode::Bilinear,
        6 => CanvasFilterMode::Bilinear, // Nearest or Bilinear
        7 => CanvasFilterMode::Bilinear, // Nearest or Bilinear
        _ => CanvasFilterMode::Nearest,  // Pixel grid for >= 400%
    }
}

/// Returns the recommended filter mode for an arbitrary scale factor.
pub fn filter_mode_for_scale(scale: f64) -> CanvasFilterMode {
    let index = nearest_zoom_index(scale);
    step_filter_mode(index)
}

/// Clamps a scale factor to the allowed range `[MIN_ZOOM, MAX_ZOOM]`.
pub fn clamp_zoom_scale(scale: f64) -> f64 {
    scale.clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Finds the nearest index in `ZOOM_LADDER` for a given scale factor.
pub fn nearest_zoom_index(scale: f64) -> usize {
    let mut best_idx = 0;
    let mut best_diff = (scale - ZOOM_LADDER[0]).abs();
    for (idx, &step) in ZOOM_LADDER.iter().enumerate().skip(1) {
        let diff = (scale - step).abs();
        if diff < best_diff {
            best_diff = diff;
            best_idx = idx;
        }
    }
    best_idx
}

/// Next higher scale factor in `ZOOM_LADDER`, clamped to `MAX_ZOOM` (800%, PG117-005, PG117-007).
pub fn zoom_in_scale(current: f64) -> f64 {
    for &step in &ZOOM_LADDER {
        if step > current + 1e-4 {
            return step;
        }
    }
    MAX_ZOOM
}

/// Next lower scale factor in `ZOOM_LADDER`, clamped to `MIN_ZOOM` (25%, PG117-006, PG117-007).
pub fn zoom_out_scale(current: f64) -> f64 {
    for &step in ZOOM_LADDER.iter().rev() {
        if step < current - 1e-4 {
            return step;
        }
    }
    MIN_ZOOM
}

/// Computes forward affine coordinate transformation from document space `(u, v)`
/// to viewport screen space `(x_s, y_s)` (PG-117 section 2.2, PG117-001..003):
///
/// x_s = z * u + pan_x
/// y_s = z * v + pan_y
pub fn forward_transform(image_pt: (f64, f64), scale: f64, pan: (f64, f64)) -> (f64, f64) {
    (scale * image_pt.0 + pan.0, scale * image_pt.1 + pan.1)
}

/// Computes inverse affine coordinate transformation from viewport screen space `(x_s, y_s)`
/// to document image space `(u, v)` (PG-117 section 2.3, PG117-004):
///
/// u = (x_s - pan_x) / z
/// v = (y_s - pan_y) / z
pub fn inverse_transform(screen_pt: (f64, f64), scale: f64, pan: (f64, f64)) -> (f64, f64) {
    if scale.abs() < 1e-9 {
        (0.0, 0.0)
    } else {
        ((screen_pt.0 - pan.0) / scale, (screen_pt.1 - pan.1) / scale)
    }
}

/// Computes the 3x3 forward affine transformation matrix (PG-117 section 2.2):
///
/// [ z   0   pan_x ]
/// [ 0   z   pan_y ]
/// [ 0   0     1   ]
pub fn affine_matrix_3x3(scale: f64, pan: (f64, f64)) -> [[f64; 3]; 3] {
    [[scale, 0.0, pan.0], [0.0, scale, pan.1], [0.0, 0.0, 1.0]]
}

/// Computes standard 2D affine 6-tuple `[m11, m12, m21, m22, dx, dy]`:
/// `[scale, 0.0, 0.0, scale, pan_x, pan_y]`.
pub fn affine_matrix_2x3(scale: f64, pan: (f64, f64)) -> [f64; 6] {
    [scale, 0.0, 0.0, scale, pan.0, pan.1]
}

/// Calculates the new pan offset required to keep a focal point (e.g. mouse cursor)
/// invariant when changing scale from `old_scale` to `new_scale` (PG-117 section 3.2, PG117-008):
///
/// u0 = (px - pan_x_old) / z_old
/// v0 = (py - pan_y_old) / z_old
/// pan_x_new = px - z_new * u0
/// pan_y_new = py - z_new * v0
pub fn pan_for_focal_zoom(
    cursor: (f64, f64),
    old_scale: f64,
    new_scale: f64,
    old_pan: (f64, f64),
) -> (f64, f64) {
    if old_scale.abs() < 1e-9 {
        return old_pan;
    }
    let (u0, v0) = inverse_transform(cursor, old_scale, old_pan);
    let pan_x = cursor.0 - new_scale * u0;
    let pan_y = cursor.1 - new_scale * v0;
    (pan_x, pan_y)
}

/// Applies a pointer drag delta to a base pan offset (PG-117 section 4.1, PG117-009):
///
/// pan_x = pan_x_base + dx
/// pan_y = pan_y_base + dy
pub fn apply_pan_delta(base_pan: (f64, f64), delta: (f64, f64)) -> (f64, f64) {
    (base_pan.0 + delta.0, base_pan.1 + delta.1)
}

/// Clamps pan along a single dimension according to PG-117 section 4.2:
///
/// - When `scaled_len >= view_len`: clamped to `[view_len - scaled_len, 0]`.
/// - When `scaled_len < view_len`: locked to center `(view_len - scaled_len) / 2`.
pub fn clamp_pan_axis(pan: f64, view_len: f64, img_len: f64, scale: f64) -> f64 {
    if view_len <= 0.0 || img_len <= 0.0 {
        return 0.0;
    }
    let scaled_len = img_len * scale;
    if scaled_len >= view_len {
        let min_pan = view_len - scaled_len;
        let max_pan = 0.0;
        pan.clamp(min_pan, max_pan)
    } else {
        (view_len - scaled_len) / 2.0
    }
}

/// Clamps 2D pan offsets to maintain boundary invariants (PG-117 section 4.2, PG117-010, PG117-011).
pub fn clamp_pan(
    pan: (f64, f64),
    viewport_size: (f64, f64),
    image_size: (f64, f64),
    scale: f64,
) -> (f64, f64) {
    (
        clamp_pan_axis(pan.0, viewport_size.0, image_size.0, scale),
        clamp_pan_axis(pan.1, viewport_size.1, image_size.1, scale),
    )
}

/// Computes the scale factor and centered pan offset to fit the entire image
/// within the viewport (PG-117 section 3.3, PG117-013).
///
/// z_fit = min(W_view / W_img, H_view / H_img), centered along both axes.
pub fn zoom_to_fit(viewport_size: (f64, f64), image_size: (f64, f64)) -> (f64, (f64, f64)) {
    if image_size.0 <= 0.0
        || image_size.1 <= 0.0
        || viewport_size.0 <= 0.0
        || viewport_size.1 <= 0.0
    {
        return (DEFAULT_ZOOM, (0.0, 0.0));
    }
    let z_fit = (viewport_size.0 / image_size.0).min(viewport_size.1 / image_size.1);
    let pan = clamp_pan((0.0, 0.0), viewport_size, image_size, z_fit);
    (z_fit, pan)
}

/// Computes scale (1.00) and clamped pan offset for Actual Size 1:1 view (PG-117 section 3.3, PG117-012).
pub fn reset_actual_size(
    viewport_size: (f64, f64),
    image_size: (f64, f64),
    current_pan: (f64, f64),
) -> (f64, (f64, f64)) {
    let scale = ZOOM_100_PERCENT;
    let pan = clamp_pan(current_pan, viewport_size, image_size, scale);
    (scale, pan)
}

/// Projects a document-space damage rectangle `[u1, v1, u2, v2]` into screen space
/// and clamps it to viewport boundaries `[0, 0, W_view, H_view]` (PG-117 section 6.2).
///
/// Returns `None` if the damage rectangle is completely outside the viewport.
pub fn damage_rect_to_screen(
    doc_rect: (f64, f64, f64, f64),
    scale: f64,
    pan: (f64, f64),
    viewport_size: (f64, f64),
) -> Option<(f64, f64, f64, f64)> {
    let (u1, v1, u2, v2) = doc_rect;
    let (u_min, u_max) = if u1 <= u2 { (u1, u2) } else { (u2, u1) };
    let (v_min, v_max) = if v1 <= v2 { (v1, v2) } else { (v2, v1) };

    let screen_x1 = scale * u_min + pan.0;
    let screen_x2 = scale * u_max + pan.0;
    let screen_y1 = scale * v_min + pan.1;
    let screen_y2 = scale * v_max + pan.1;

    let clamped_x1 = screen_x1.clamp(0.0, viewport_size.0);
    let clamped_x2 = screen_x2.clamp(0.0, viewport_size.0);
    let clamped_y1 = screen_y1.clamp(0.0, viewport_size.1);
    let clamped_y2 = screen_y2.clamp(0.0, viewport_size.1);

    if clamped_x1 >= clamped_x2 || clamped_y1 >= clamped_y2 {
        None
    } else {
        Some((clamped_x1, clamped_y1, clamped_x2, clamped_y2))
    }
}

/// Comprehensive viewer zoom and pan state machine (PG-117).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewerZoomPan {
    pub scale: f64,
    pub pan_x: f64,
    pub pan_y: f64,
}

impl Default for ViewerZoomPan {
    fn default() -> Self {
        Self {
            scale: DEFAULT_ZOOM,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl ViewerZoomPan {
    /// Creates a new zoom/pan state with given scale and pan offsets.
    pub fn new(scale: f64, pan: (f64, f64)) -> Self {
        Self {
            scale: clamp_zoom_scale(scale),
            pan_x: pan.0,
            pan_y: pan.1,
        }
    }

    /// Identity state: 100% scale and (0, 0) pan.
    pub fn identity() -> Self {
        Self::default()
    }

    /// Pan offsets as a tuple `(pan_x, pan_y)`.
    pub fn pan(&self) -> (f64, f64) {
        (self.pan_x, self.pan_y)
    }

    /// Converts document image coordinates to screen coordinates.
    pub fn forward(&self, doc_point: (f64, f64)) -> (f64, f64) {
        forward_transform(doc_point, self.scale, self.pan())
    }

    /// Converts screen coordinates to document image coordinates.
    pub fn inverse(&self, screen_point: (f64, f64)) -> (f64, f64) {
        inverse_transform(screen_point, self.scale, self.pan())
    }

    /// 2D affine 6-tuple `[scale, 0, 0, scale, pan_x, pan_y]`.
    pub fn matrix_2x3(&self) -> [f64; 6] {
        affine_matrix_2x3(self.scale, self.pan())
    }

    /// 3x3 affine transformation matrix.
    pub fn matrix_3x3(&self) -> [[f64; 3]; 3] {
        affine_matrix_3x3(self.scale, self.pan())
    }

    /// Clamps current pan according to viewport and image sizes.
    pub fn clamp(&mut self, viewport_size: (f64, f64), image_size: (f64, f64)) {
        let (cx, cy) = clamp_pan(self.pan(), viewport_size, image_size, self.scale);
        self.pan_x = cx;
        self.pan_y = cy;
    }

    /// Applies pointer drag delta and clamps to viewport boundaries (PG117-009).
    pub fn drag_pan(
        &mut self,
        delta: (f64, f64),
        viewport_size: (f64, f64),
        image_size: (f64, f64),
    ) {
        let unconstrained = apply_pan_delta(self.pan(), delta);
        let (cx, cy) = clamp_pan(unconstrained, viewport_size, image_size, self.scale);
        self.pan_x = cx;
        self.pan_y = cy;
    }

    /// Steps zoom in to next ladder step around a focal point, clamping pan.
    pub fn zoom_in_around(
        &mut self,
        focal_point: (f64, f64),
        viewport_size: (f64, f64),
        image_size: (f64, f64),
    ) {
        let target_scale = zoom_in_scale(self.scale);
        self.set_scale_around(target_scale, focal_point, viewport_size, image_size);
    }

    /// Steps zoom out to previous ladder step around a focal point, clamping pan.
    pub fn zoom_out_around(
        &mut self,
        focal_point: (f64, f64),
        viewport_size: (f64, f64),
        image_size: (f64, f64),
    ) {
        let target_scale = zoom_out_scale(self.scale);
        self.set_scale_around(target_scale, focal_point, viewport_size, image_size);
    }

    /// Sets scale around focal point and clamps pan to viewport boundaries (PG117-008).
    pub fn set_scale_around(
        &mut self,
        new_scale: f64,
        focal_point: (f64, f64),
        viewport_size: (f64, f64),
        image_size: (f64, f64),
    ) {
        let clamped_scale = clamp_zoom_scale(new_scale);
        let new_pan = pan_for_focal_zoom(focal_point, self.scale, clamped_scale, self.pan());
        self.scale = clamped_scale;
        let (cx, cy) = clamp_pan(new_pan, viewport_size, image_size, self.scale);
        self.pan_x = cx;
        self.pan_y = cy;
    }

    /// Resets scale to 1.00 (Actual Size) and re-evaluates boundary clamping (PG117-012).
    pub fn reset_actual_size(&mut self, viewport_size: (f64, f64), image_size: (f64, f64)) {
        let (scale, pan) = reset_actual_size(viewport_size, image_size, self.pan());
        self.scale = scale;
        self.pan_x = pan.0;
        self.pan_y = pan.1;
    }

    /// Computes zoom-to-fit scale and centers image in viewport (PG117-013).
    pub fn zoom_to_fit(&mut self, viewport_size: (f64, f64), image_size: (f64, f64)) {
        let (scale, pan) = zoom_to_fit(viewport_size, image_size);
        self.scale = scale;
        self.pan_x = pan.0;
        self.pan_y = pan.1;
    }

    /// Resets transform to identity on photo swap or pane close (PG117-015).
    pub fn reset(&mut self) {
        *self = Self::identity();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_follow_the_tile_formula() {
        // 4px gap, 100px tiles: 4 fit in 415 (4*100 + 3*4 = 412), 5 need 516.
        assert_eq!(columns_for(415, 100, 4), 4);
        assert_eq!(columns_for(412, 100, 4), 4);
        assert_eq!(columns_for(411, 100, 4), 3);
        assert_eq!(columns_for(0, 100, 4), 1, "empty viewport still shows one");
        assert_eq!(columns_for(100, 0, 4), 1, "zero tile fallback");
    }

    #[test]
    fn grid_shape_multiplies_the_axes() {
        let shape = grid_shape((415, 209), (100, 100), 4);
        assert_eq!(shape.columns, 4);
        assert_eq!(shape.tiles_per_page, 8);
    }

    #[test]
    fn page_counts_and_clamps() {
        assert_eq!(page_count(0, 8), 1, "empty library keeps one page");
        assert_eq!(page_count(8, 8), 1);
        assert_eq!(page_count(9, 8), 2);
        assert_eq!(clamp_page(5, 9, 8), 1);
        assert_eq!(clamp_page(0, 0, 8), 0);
    }

    #[test]
    fn page_windows_are_half_open_and_clamped() {
        assert_eq!(page_window(9, 0, 8), (0, 8));
        assert_eq!(page_window(9, 1, 8), (8, 9));
        assert_eq!(page_window(9, 7, 8), (8, 9), "overflow clamps to last page");
        assert_eq!(page_window(0, 0, 8), (0, 0));
    }

    #[test]
    fn content_size_covers_every_row() {
        assert_eq!(content_size(0, 4, (100, 100), 4), (0, 0));
        assert_eq!(content_size(9, 4, (100, 100), 4), (412, 308));
        assert_eq!(content_size(8, 4, (100, 50), 0), (400, 100));
    }

    #[test]
    fn tile_positions_wrap_by_columns() {
        assert_eq!(tile_position(0, 4, (100, 100), 4), (0, 0));
        assert_eq!(tile_position(3, 4, (100, 100), 4), (312, 0));
        assert_eq!(tile_position(4, 4, (100, 100), 4), (0, 104));
        assert_eq!(tile_position(9, 4, (100, 100), 4), (104, 208));
    }

    #[test]
    fn fit_tile_grid_fills_the_viewport_width_and_grows_with_it() {
        // The 1100 px window's grid: four 160x120 tiles.
        let small = fit_tile_grid((658, 390), (160, 120), 6, (10, 8));
        assert_eq!((small.columns, small.rows), (4, 3));
        assert_eq!(small.tile, (160, 120));
        assert_eq!(small.tiles_per_page(), 12);

        // A much wider/taller viewport gains columns and rows, and the tiles
        // absorb the leftover width instead of leaving a dead strip.
        let large = fit_tile_grid((1350, 800), (160, 120), 6, (10, 8));
        assert_eq!(large.columns, 8);
        let used = large.columns as u32 * large.tile.0 + 6 * (large.columns as u32 - 1);
        assert!(used <= 1350 && 1350 - used < large.columns as u32);
        assert_eq!(large.tile.1, large.tile.0 * 3 / 4);
        let height = large.rows as u32 * large.tile.1 + 6 * (large.rows as u32 - 1);
        assert!(height <= 800);
        assert!(large.tiles_per_page() > small.tiles_per_page());
    }

    #[test]
    fn first_pane_width_uses_the_visible_inspector_share() {
        // 880 px split (1100 px window minus sidebar and gap), 72/28 ratio,
        // 8 px sash, 260 px inspector: the first pane is min(72%, remainder).
        let width = first_pane_width(880, 72, Some(260), 8);
        assert_eq!(width, 612);
        let fit = fit_tile_grid((width, 500), (148, 111), 6, (10, 8));
        assert_eq!(fit.columns, 4);
        assert!(fit.rows >= 3, "rows {}", fit.rows);
        assert!(fit.tiles_per_page() >= 12);
    }

    #[test]
    fn first_pane_width_does_not_ratchet_to_a_narrow_grid() {
        // A stale 2-column content width (~380) must not cap the viewport.
        let pane = first_pane_width(880, 72, Some(278), 8);
        assert_eq!(pane, 880 - 278 - 8);
        assert!(pane > 380);
        let fit = fit_tile_grid((pane, 500), (148, 111), 6, (10, 8));
        assert!(fit.columns >= 3, "columns {}", fit.columns);
    }

    #[test]
    fn first_pane_width_falls_back_to_the_ratio_without_an_inspector() {
        assert_eq!(first_pane_width(880, 72, None, 8), 633);
        assert_eq!(first_pane_width(880, 72, Some(0), 8), 633);
    }

    #[test]
    fn fit_tile_grid_respects_caps_and_tiny_viewports() {
        let capped = fit_tile_grid((5000, 5000), (160, 120), 6, (10, 8));
        assert_eq!((capped.columns, capped.rows), (10, 8));
        let tiny = fit_tile_grid((50, 10), (160, 120), 6, (10, 8));
        assert_eq!((tiny.columns, tiny.rows), (1, 1));
        assert_eq!(tiny.tile, (50, 37));
        let empty = fit_tile_grid((0, 0), (160, 120), 6, (10, 8));
        assert_eq!(empty.tiles_per_page(), 1);
        assert_eq!(empty.tile, (1, 1));
    }

    #[test]
    fn pg117_001_identity_transform() {
        // PG117-001 (Identity Transform at 100%): At 100% zoom with zero pan,
        // image coordinate (100, 100) maps exactly to screen coordinate (100, 100).
        let screen = forward_transform((100.0, 100.0), 1.0, (0.0, 0.0));
        assert_eq!(screen, (100.0, 100.0));
    }

    #[test]
    fn pg117_002_scaling_math_200() {
        // PG117-002 (Scaling Math 200%): At 200% zoom (z = 2.0) with zero pan,
        // image coordinate (50, 40) maps to screen coordinate (100, 80).
        let screen = forward_transform((50.0, 40.0), 2.0, (0.0, 0.0));
        assert_eq!(screen, (100.0, 80.0));
    }

    #[test]
    fn pg117_003_translation_math() {
        // PG117-003 (Translation Math): At z = 1.0 with pan = (20, -10),
        // image coordinate (0, 0) maps to (20, -10).
        let screen = forward_transform((0.0, 0.0), 1.0, (20.0, -10.0));
        assert_eq!(screen, (20.0, -10.0));
    }

    #[test]
    fn pg117_004_inverse_coordinate_transform() {
        // PG117-004 (Inverse Coordinate Transform): For any valid scale z in [0.25, 8.00]
        // and pan (pan_x, pan_y), M^{-1}(M(u, v)) == (u, v) within epsilon < 10^{-6}.
        let scales = [0.25, 0.3333, 0.5, 0.6667, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0];
        let test_points = [(0.0, 0.0), (12.5, 34.2), (1024.0, 768.0), (4000.0, 3000.0)];
        let pans = [(0.0, 0.0), (50.0, -30.0), (-250.0, -400.0)];

        for &z in &scales {
            for &pan in &pans {
                for &pt in &test_points {
                    let screen = forward_transform(pt, z, pan);
                    let inverted = inverse_transform(screen, z, pan);
                    assert!(
                        (inverted.0 - pt.0).abs() < 1e-6,
                        "scale {z}, pan {pan:?}, pt {pt:?}, got inverted.0 {}",
                        inverted.0
                    );
                    assert!(
                        (inverted.1 - pt.1).abs() < 1e-6,
                        "scale {z}, pan {pan:?}, pt {pt:?}, got inverted.1 {}",
                        inverted.1
                    );
                }
            }
        }
    }

    #[test]
    fn pg117_005_discrete_zoom_ladder_forward() {
        // PG117-005 (Discrete Zoom Ladder Forward): Triggering zoom in from 100%
        // selects exactly 150%, then 200%, up to 800% max.
        let mut z = 1.00;
        let expected = [1.50, 2.00, 3.00, 4.00, 6.00, 8.00];
        for exp in expected {
            z = zoom_in_scale(z);
            assert_eq!(z, exp);
        }
    }

    #[test]
    fn pg117_006_discrete_zoom_ladder_backward() {
        // PG117-006 (Discrete Zoom Ladder Backward): Triggering zoom out from 100%
        // selects exactly 66.7%, 50%, 33.3%, down to 25% min.
        let mut z = 1.00;
        let expected = [0.6667, 0.50, 0.3333, 0.25];
        for exp in expected {
            z = zoom_out_scale(z);
            assert_eq!(z, exp);
        }
    }

    #[test]
    fn pg117_007_zoom_clamping_limits() {
        // PG117-007 (Zoom Clamping Limits): Repeated zoom in requests at 800%
        // remain clamped at 800%; repeated zoom out requests at 25% remain clamped at 25%.
        assert_eq!(zoom_in_scale(8.00), 8.00);
        assert_eq!(zoom_in_scale(10.00), 8.00);
        assert_eq!(zoom_out_scale(0.25), 0.25);
        assert_eq!(zoom_out_scale(0.10), 0.25);
    }

    #[test]
    fn pg117_008_focal_point_invariance() {
        // PG117-008 (Focal Point Invariance): Zooming from 100% to 200% around
        // cursor (300, 200) preserves the underlying image pixel directly beneath (300, 200).
        let cursor = (300.0, 200.0);
        let old_scale = 1.00;
        let old_pan = (50.0, -20.0);
        let new_scale = 2.00;

        let pixel_before = inverse_transform(cursor, old_scale, old_pan);
        let new_pan = pan_for_focal_zoom(cursor, old_scale, new_scale, old_pan);
        let pixel_after = inverse_transform(cursor, new_scale, new_pan);

        assert!((pixel_after.0 - pixel_before.0).abs() < 1e-9);
        assert!((pixel_after.1 - pixel_before.1).abs() < 1e-9);

        // Also test through ViewerZoomPan state
        let mut zp = ViewerZoomPan::new(old_scale, old_pan);
        let doc_pt = zp.inverse(cursor);
        zp.set_scale_around(new_scale, cursor, (1000.0, 800.0), (2000.0, 1500.0));
        let screen_pt = zp.forward(doc_pt);
        assert!((screen_pt.0 - cursor.0).abs() < 1e-9);
        assert!((screen_pt.1 - cursor.1).abs() < 1e-9);
    }

    #[test]
    fn pg117_009_pointer_drag_pan_delta() {
        // PG117-009 (Pointer Drag Pan Delta): Dragging pointer by (+45, -30) pixels
        // updates pan_x and pan_y by exactly +45 and -30 before clamping.
        let base_pan = (100.0, 50.0);
        let delta = (45.0, -30.0);
        let updated = apply_pan_delta(base_pan, delta);
        assert_eq!(updated, (145.0, 20.0));
    }

    #[test]
    fn pg117_010_boundary_clamping_large_image() {
        // PG117-010 (Boundary Clamping Large Image): For an image scaled larger than
        // the viewport, pan_x cannot exceed 0 (left boundary) and cannot decrease
        // below W_view - W_scaled (right boundary).
        let viewport = (800.0, 600.0);
        let image = (1000.0, 900.0);
        let scale = 1.0;
        // W_view - W_scaled = 800 - 1000 = -200
        // H_view - H_scaled = 600 - 900 = -300

        // Panned too far right (image edge leaves left viewport edge)
        let clamped1 = clamp_pan((50.0, 100.0), viewport, image, scale);
        assert_eq!(clamped1, (0.0, 0.0));

        // Panned too far left (image edge leaves right viewport edge)
        let clamped2 = clamp_pan((-300.0, -400.0), viewport, image, scale);
        assert_eq!(clamped2, (-200.0, -300.0));

        // Valid pan within bounds
        let clamped3 = clamp_pan((-100.0, -150.0), viewport, image, scale);
        assert_eq!(clamped3, (-100.0, -150.0));
    }

    #[test]
    fn pg117_011_centering_small_image() {
        // PG117-011 (Centering Small Image): For an image scaled smaller than
        // the viewport, pan offsets are locked to (W_view - W_scaled)/2 and (H_view - H_scaled)/2.
        let viewport = (800.0, 600.0);
        let image = (400.0, 300.0);
        let scale = 1.0;
        // expected pan: (800 - 400)/2 = 200, (600 - 300)/2 = 150

        let clamped = clamp_pan((999.0, -999.0), viewport, image, scale);
        assert_eq!(clamped, (200.0, 150.0));
    }

    #[test]
    fn pg117_012_reset_to_actual_size() {
        // PG117-012 (Reset to Actual Size): Triggering Actual Size (Ctrl + 0)
        // sets z = 1.00 and re-evaluates boundary clamping.
        let viewport = (800.0, 600.0);
        let image = (400.0, 300.0);
        let (scale, pan) = reset_actual_size(viewport, image, (0.0, 0.0));
        assert_eq!(scale, 1.00);
        assert_eq!(pan, (200.0, 150.0));

        let mut zp = ViewerZoomPan::new(4.0, (-1000.0, -800.0));
        zp.reset_actual_size(viewport, image);
        assert_eq!(zp.scale, 1.00);
        assert_eq!(zp.pan(), (200.0, 150.0));
    }

    #[test]
    fn pg117_013_reset_to_fit() {
        // PG117-013 (Reset to Fit): Triggering Zoom to Fit computes
        // z_fit = min(W_view/W_img, H_view/H_img) and centers the image.
        let viewport = (800.0, 600.0);
        let wide_image = (1600.0, 600.0);
        let (scale, pan) = zoom_to_fit(viewport, wide_image);
        assert_eq!(scale, 0.50);
        // Scaled size is 800 x 300; centered horizontally: (800-800)/2 = 0; vertically: (600-300)/2 = 150
        assert_eq!(pan, (0.0, 150.0));

        let tall_image = (400.0, 1200.0);
        let (scale_tall, pan_tall) = zoom_to_fit(viewport, tall_image);
        assert_eq!(scale_tall, 0.50);
        // Scaled size is 200 x 600; centered horizontally: (800-200)/2 = 300; vertically: (600-600)/2 = 0
        assert_eq!(pan_tall, (300.0, 0.0));
    }

    #[test]
    fn pg117_014_capability_fallback_refusal() {
        // PG117-014 (Capability Fallback Refusal): Calling set_canvas_transform
        // on a backend reporting affine_transforms == false returns GuiError::UnsupportedCapability.
        let headless_caps = CanvasCapabilities {
            affine_transforms: false,
            image_resources: true,
            subpixel_blit: false,
        };
        assert_eq!(
            validate_zoom_pan_capabilities(headless_caps),
            Err("canvas_affine_transforms")
        );
        assert!(!headless_caps.supports_zoom_pan());

        let native_caps = CanvasCapabilities::FULL;
        assert!(validate_zoom_pan_capabilities(native_caps).is_ok());
        assert!(native_caps.supports_zoom_pan());
    }

    #[test]
    fn pg117_015_resource_lifecycle_cleanup() {
        // PG117-015 (Resource Lifecycle Cleanup): Swapping the viewed photo
        // calls release_image_resource on the previous resource ID and zeroes
        // out the previous transform.
        let mut zp = ViewerZoomPan::new(3.0, (-150.0, -80.0));
        assert_ne!(zp, ViewerZoomPan::identity());
        zp.reset();
        assert_eq!(zp, ViewerZoomPan::identity());
        assert_eq!(zp.scale, 1.0);
        assert_eq!(zp.pan(), (0.0, 0.0));
    }

    #[test]
    fn damage_rect_projection_and_clamping() {
        let viewport = (800.0, 600.0);
        let scale = 2.0;
        let pan = (100.0, 50.0);

        // Sub-rect in image space: [10, 10, 50, 50]
        // Scaled: [20, 20, 100, 100] + pan (100, 50) => [120, 70, 200, 150]
        let screen_damage = damage_rect_to_screen((10.0, 10.0, 50.0, 50.0), scale, pan, viewport);
        assert_eq!(screen_damage, Some((120.0, 70.0, 200.0, 150.0)));

        // Damage rect completely off-screen
        let offscreen = damage_rect_to_screen((500.0, 500.0, 600.0, 600.0), scale, pan, viewport);
        assert_eq!(offscreen, None);
    }

    #[test]
    fn filter_mode_selection_rules() {
        assert_eq!(step_filter_mode(0), CanvasFilterMode::AreaBoxAveraging); // 25%
        assert_eq!(step_filter_mode(1), CanvasFilterMode::Bilinear); // 33.3%
        assert_eq!(step_filter_mode(4), CanvasFilterMode::Nearest); // 100% (1:1)
        assert_eq!(step_filter_mode(8), CanvasFilterMode::Nearest); // 400%
        assert_eq!(step_filter_mode(10), CanvasFilterMode::Nearest); // 800%

        assert_eq!(filter_mode_for_scale(1.0), CanvasFilterMode::Nearest);
        assert_eq!(
            filter_mode_for_scale(0.25),
            CanvasFilterMode::AreaBoxAveraging
        );
        assert_eq!(filter_mode_for_scale(1.5), CanvasFilterMode::Bilinear);
        assert_eq!(filter_mode_for_scale(8.0), CanvasFilterMode::Nearest);
    }

    #[test]
    fn matrix_representations() {
        let zp = ViewerZoomPan::new(2.0, (10.0, -20.0));
        assert_eq!(zp.matrix_2x3(), [2.0, 0.0, 0.0, 2.0, 10.0, -20.0]);
        assert_eq!(
            zp.matrix_3x3(),
            [[2.0, 0.0, 10.0], [0.0, 2.0, -20.0], [0.0, 0.0, 1.0],]
        );
    }
}
