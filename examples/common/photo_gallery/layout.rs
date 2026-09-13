//! Tile-grid math for the photo gallery (PG-110, B-238).
//!
//! Pure geometry: how many tiles fit in a viewport, which slice of the photo
//! list a page shows, and where one tile sits. The shell feeds these numbers
//! to real widget positions; keeping them here makes every rule testable.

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
pub fn content_size(
    photo_count: usize,
    columns: usize,
    tile: (u32, u32),
    gap: u32,
) -> (u32, u32) {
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
    (
        column as u32 * (tile.0 + gap),
        row as u32 * (tile.1 + gap),
    )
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
}
