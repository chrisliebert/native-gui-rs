//! Backend-agnostic photo gallery core (PG-110, backlog B-238).
//!
//! The module is the application core for the `gui_photo_gallery` /
//! `mock_photo_gallery` pair. It owns the photo library model (scanning,
//! identity, filter/search/sort, selection, paging, viewer and slideshow
//! state), the versioned ratings/settings store, and the tile-grid math —
//! never a `Ui` or a backend type, so every rule is unit-testable headlessly.
//!
//! Design: `docs/prds/prd-photo-gallery.md` sections 7.2-7.5. The shell (PG-112)
//! and the full walkthrough (PG-114) consume this module.

#![allow(dead_code)]
// The facade re-exports are the module's public surface for PG-112/PG-114;
// the current skeletons import through the submodules directly.
#![allow(unused_imports)]

pub mod dnd;
pub mod layout;
pub mod library;
pub mod ratings;
pub mod shell;
pub mod state;
pub mod thumbs;

pub use layout::{
    clamp_page, columns_for, content_size, fit_tile_grid, grid_shape, page_count, page_window,
    rows_for, tile_position, GridShape, TileGridFit,
};
pub use library::{
    is_supported_image, Album, MockPhotoSource, Photo, PhotoId, PhotoSource, RealPhotoSource,
    ScanOutcome, SourceMetadata, IMAGE_EXTENSIONS, SCAN_ENTRY_LIMIT,
};
pub use ratings::{GallerySettings, RatingsStore, StoreLoad, MAX_RATING, RATINGS_VERSION};
pub use shell::{
    collection_for_row, collection_items, collection_row, filter_combo_label, filter_for_index,
    filter_index, places, sort_combo_label, sort_for_index, sort_index, Collection, Place,
    ShellCommand, ShellEffects, ShellState, COLLECTION_ROOT, DEFAULT_TILES_PER_PAGE, FILTER_LABELS,
    GRID_COLUMNS, GRID_ROWS, SORT_LABELS,
};
pub use state::{
    Filter, FitMode, GalleryModel, NoRatings, RatingLookup, SlideTick, SlideshowState, SortKey,
    ViewerState,
};
pub use thumbs::{
    cache_key, photo_cache_key, produce_thumbnail, write_fixture_png, ThumbOutcome, ThumbResult,
    ThumbnailCache, ThumbnailPool, MAX_WORKERS, THUMB_HEIGHT, THUMB_QUALITY, THUMB_WIDTH,
};
