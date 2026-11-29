//! Native photo gallery shell (PG-112, backlog B-240).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The shell is deliberately thin: menus, toolbar, sidebar
//! collections, search/filter/sort controls, the page list, and the status
//! bar forward every intent through `photo_gallery::shell` (the
//! backend-agnostic command layer), which owns the model mutations and the
//! shell text. The paged thumbnail grid landed with B-315, the inspector
//! pane (preview, metadata, rating/favorite controls, filter counts) with
//! B-316, and the full-area viewer plus slideshow (PG-113, keyboard map,
//! controls hiding, bounded polling ticks) with B-241. `NATIVE_GUI_GALLERY_SELF_DEMO`
//! (`viewer` or `slideshow`) opens that pane at startup for capture tooling,
//! and `NATIVE_GUI_GALLERY_FOLDER=<dir>` pins the scanned folder so screenshot runs
//! never scan (or leak) the machine's personal `Pictures` folder.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_utils.rs"]
mod showcase_utils;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use showcase_utils::file_manager_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/photo_gallery/mod.rs"]
mod photo_gallery;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let tour = showcase_utils::photo_gallery_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return;
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        let _ = platform_backend::run_app(
            "NativeGuiRsPhotoGallery",
            "Photo Gallery",
            showcase::Showcased::from_env(showcase_utils::ShowcasePhotoGalleryApp::new(), tour),
        );
        return;
    }

    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use native_gui::{
        Backend, Color, ContainerDirection, FileChooserMode, IconRole, ImageFit, RowSet, TaskEvent,
        Ui, UiEvent, WidgetId, WidgetKind,
    };
    use photo_gallery::dnd::{self, DropPlan};
    use photo_gallery::library::{PhotoId, PhotoSource, RealPhotoSource, ScanOutcome};
    use photo_gallery::ratings::{RatingsStore, StoreLoad};
    use photo_gallery::shell::{self, ShellCommand, ShellState};
    use photo_gallery::state::{FitMode, RatingLookup, SlideTick, SortKey};
    use photo_gallery::thumbs::{ThumbOutcome, ThumbnailCache, ThumbnailPool, MAX_WORKERS};

    /// One user intent collected from the event loop.
    enum Action {
        OpenRequested,
        ChooserPicked(PathBuf),
        Rescan,
        PrevPage,
        NextPage,
        FirstPage,
        LastPage,
        FilterIndex(usize),
        SortIndex(usize),
        SetDescending(bool),
        ShowRecentlyModified,
        PlaceIndex(usize),
        CollectionRow(usize),
        SelectTile(usize),
        SetTileFit(ImageFit),
        /// Rating for the selection (`0` clears it).
        Rate(u8),
        /// Favorite flag for the selection (explicit value: the checkbox
        /// syncs programmatically and must not echo back as a toggle).
        SetFavorite(bool),
        /// Viewer/slideshow or grid-navigation command (PG-113).
        Shell(ShellCommand),
        /// `Ctrl+F`: moves focus to the search input.
        FocusSearch,
        DrainThumbnails,
        Search(String),
        About,
        /// The main window was resized (B-810): re-fit the tile grid.
        Resized(i32, i32),
        /// The user moved the gallery/inspector divider.
        SplitPaneMoved(i32, i32),
        /// Files or folders dropped from the OS (Explorer, Files, Finder).
        Dropped(Vec<PathBuf>),
    }

    /// The responsive tile grid (B-810): a `MAX_GRID_ROWS` x
    /// `MAX_GRID_COLUMNS` pool of row containers and `Image` tiles created
    /// once, of which the slice that fits the live grid viewport is active.
    struct TileGrid {
        rows: Vec<WidgetId>,
        pool: Vec<Vec<WidgetId>>,
        fit: photo_gallery::layout::TileGridFit,
        /// Row-major active tiles; index `i` shows page slot `i`.
        active: Vec<WidgetId>,
    }

    impl TileGrid {
        /// Activates `fit`: shows its rows, resizes every tile to the fitted
        /// tile size, and hides the pool tiles outside the fitted shape.
        fn apply<B: Backend>(&mut self, ui: &mut Ui<B>, fit: photo_gallery::layout::TileGridFit) {
            let resize = fit.tile != self.fit.tile;
            let width = fit.tile.0 as i32;
            let height = fit.tile.1 as i32;
            self.active.clear();
            for (row_index, row) in self.rows.iter().enumerate() {
                // Keep the row itself at the tile height. If it expands to
                // the whole grid viewport, GTK distributes the spare height
                // across rows and leaves large blank bands between photos.
                // Its width stays flexible so GTK can honor divider drags.
                let _ = ui.set_min_size(*row, 0, height.max(1));
                let _ = if row_index < fit.rows {
                    ui.show(*row)
                } else {
                    ui.hide(*row)
                };
                for (column, tile) in self.pool[row_index].iter().enumerate() {
                    if resize {
                        // Fixed tile size prevents the last tile from stretching across spare columns (B-1473).
                        let _ = ui.set_min_size(*tile, width.max(1), height.max(1));
                        let _ = ui.set_size(*tile, width.max(1), height.max(1));
                        let _ = ui.set_flex_grow(*tile, 0.0);
                    }
                    if row_index < fit.rows && column < fit.columns {
                        self.active.push(*tile);
                    } else {
                        let _ = ui.hide(*tile);
                    }
                }
            }
            self.fit = fit;
        }
    }

    /// Runs the window's layout and re-fits the tile grid and viewer image
    /// to the space it computed (B-810). Tile sizes feed back into the
    /// layout, so the fit is iterated to a fixed point (two or three passes
    /// in practice). Returns true when the grid shape changed and the page
    /// must be re-rendered.
    #[allow(clippy::too_many_arguments)]
    fn relayout<B: Backend>(
        ui: &mut Ui<B>,
        window: WidgetId,
        size: (i32, i32),
        split_pane: WidgetId,
        split_ratio: u8,
        inspector: WidgetId,
        grid: WidgetId,
        tile_grid: &mut TileGrid,
        inspector_preview: WidgetId,
        inspector_preview_size: &mut (i32, i32),
        viewer_pane: WidgetId,
        viewer_image: WidgetId,
        state: &mut ShellState,
        ratings: &dyn RatingLookup,
    ) -> bool {
        let mut shape_changed = false;
        for _ in 0..4 {
            let _ = ui.compute_layout(window, size.0 as f32, size.1 as f32);
            let mut stable = true;
            let computed = |ui: &Ui<B>, id: WidgetId| {
                ui.widget(id)
                    .and_then(|spec| spec.size)
                    .filter(|(width, height)| *width > 0 && *height > 0)
            };
            if let (Some((split_width, split_height)), Some((_, height))) =
                (computed(ui, split_pane), computed(ui, grid))
            {
                // The native SplitPane owns its child allocation. The shared
                // flex tree cannot observe a user's divider drag, so size
                // tiles to the visible first pane: the authored split ratio
                // capped by the inspector's laid-out share (M4). Do not cap
                // against the grid's current content width; that ratcheted
                // the fit down to two narrow columns and left the pane empty.
                let inspector_share = computed(ui, inspector)
                    .map(|(width, _)| width)
                    .filter(|w| *w > 0)
                    .map(|width| width as u32);
                let width = photo_gallery::layout::first_pane_width(
                    split_width as u32,
                    split_ratio,
                    inspector_share,
                    8,
                );
                // Cocoa sizes the grid view from this laid-out grid width, not
                // from the split ratio, so a fit wider than the grid clipped the
                // third tile column. The grid's 456 px floor keeps this cap at
                // three base-size columns, so it cannot ratchet down.
                #[cfg(target_os = "macos")]
                let width = computed(ui, grid)
                    .map(|(grid_width, _)| {
                        width.min((grid_width as u32).max(GRID_MIN_WIDTH as u32))
                    })
                    .unwrap_or(width);
                let fit = photo_gallery::layout::fit_tile_grid(
                    (width, height as u32),
                    shell::TILE_SIZE,
                    shell::TILE_GAP,
                    (shell::MAX_GRID_COLUMNS, shell::MAX_GRID_ROWS),
                );
                if fit != tile_grid.fit {
                    tile_grid.apply(ui, fit);
                    state.set_grid_shape(ratings, fit.columns, fit.tiles_per_page());
                    shape_changed = true;
                    stable = false;
                }

                // The inspector expands as the divider moves. Size its preview
                // image to consume the inspector column's width and scale its
                // height with the available viewport while keeping the metadata
                // and rating controls below it visible.
                let inspector_width = (split_width - width as i32).max(INSPECTOR_MIN_WIDTH);
                let available_height = (split_height - 240).max(150);
                let target_height = ((inspector_width * 3) / 4).clamp(150, available_height);
                let target_size = (inspector_width, target_height);
                if *inspector_preview_size != target_size {
                    let _ = ui.set_size(inspector_preview, inspector_width, target_height);
                    *inspector_preview_size = target_size;
                    stable = false;
                }
            }
            if let (Some((pane_width, _)), Some((image_width, image_height))) =
                (computed(ui, viewer_pane), computed(ui, viewer_image))
            {
                if pane_width != image_width {
                    let _ = ui.set_size(viewer_image, pane_width, image_height);
                    stable = false;
                }
            }
            if stable {
                break;
            }
        }
        shape_changed
    }

    /// Tile colors: every tile gets the neutral cell color and the selection
    /// the accent color (there is no border API, so selection is a
    /// background change).
    /// Below this width, the places/collections sidebar gives its space to
    /// the gallery and inspector panes. The filter combo remains available
    /// in the toolbar while the sidebar is collapsed.
    const COMPACT_WIDTH: i32 = 780;
    const INSPECTOR_MIN_WIDTH: i32 = 260;
    /// Room for three base-size tile columns (148+6+148+6+148).
    const GRID_MIN_WIDTH: i32 = 456;
    const INITIAL_GALLERY_SPLIT_RATIO: u8 = 72;
    const CELL_COLOR: Color = Color::rgb(0x20, 0x24, 0x2A);
    const SELECTED_COLOR: Color = Color::rgb(0x3D, 0x6E, 0xA5);
    /// Inspector preview letterbox while no thumbnail is available.
    const PREVIEW_COLOR: Color = Color::rgb(0x14, 0x17, 0x1C);
    /// Viewer backdrop (PRD 5.4: near-black regardless of theme).
    const VIEWER_BACKDROP: Color = Color::rgb(0x10, 0x10, 0x12);

    /// Re-renders the shell text from the shell state.
    fn refresh_shell<B: Backend>(
        ui: &mut Ui<B>,
        state: &ShellState,
        ratings: &dyn RatingLookup,
        notice: Option<&str>,
        window: WidgetId,
        status: WidgetId,
        page_label: WidgetId,
    ) {
        let _ = ui.set_text(window, &state.title());
        let mut status_text = state.status_line(ratings);
        if let Some(notice) = notice {
            status_text = format!("{notice} · {status_text}");
        }
        let _ = ui.set_text(status, &status_text);
        let _ = ui.set_text(page_label, &state.page_label(ratings));
    }

    /// Creates or returns a placeholder image for unreadable or corrupt photos (B-1473).
    fn ensure_placeholder_image(cache_dir: &Path) -> PathBuf {
        let path = cache_dir.join("placeholder_unreadable.png");
        if !path.exists() {
            let _ = std::fs::create_dir_all(cache_dir);
            let mut img = image::RgbImage::new(160, 120);
            for (x, y, pixel) in img.enumerate_pixels_mut() {
                let mut r = 0x24u8;
                let mut g = 0x28u8;
                let mut b = 0x30u8;
                if x == 0 || x == 159 || y == 0 || y == 119 {
                    r = 0x4A;
                    g = 0x50;
                    b = 0x60;
                }
                if (60..=100).contains(&x) && (40..=80).contains(&y) {
                    let dx = (x as i32 - 80).abs();
                    let dy = (y as i32 - 60).abs();
                    if (dx - dy).abs() <= 2 {
                        r = 0xD9;
                        g = 0x53;
                        b = 0x4F;
                    }
                }
                *pixel = image::Rgb([r, g, b]);
            }
            let _ = img.save(&path);
        }
        path
    }

    /// Renders the current page into the fixed tile grid: binds ids, applies
    /// the fit and selection colors, shows cached thumbnails, and queues the
    /// rest for the pool. Undecodable files receive a placeholder tile (B-1473).
    #[allow(clippy::too_many_arguments)]
    fn render_grid<B: Backend>(
        ui: &mut Ui<B>,
        state: &ShellState,
        ratings: &dyn RatingLookup,
        tiles: &[WidgetId],
        tile_ids: &mut [Option<PhotoId>],
        cache: &ThumbnailCache,
        pool: &ThumbnailPool,
        generation: u64,
        unreadable: &std::collections::BTreeMap<PhotoId, String>,
    ) {
        let positions = state.page_positions(ratings);
        let selected = state.model.selection.clone();
        for (index, tile) in tiles.iter().enumerate() {
            let tile = *tile;
            let Some(position) = positions.get(index) else {
                tile_ids[index] = None;
                let _ = ui.hide(tile);
                continue;
            };
            let photo = &state.model.photos[*position];
            let id = photo.id.clone();
            let _ = ui.set_image_fit(tile, state.tile_fit);
            let color = if selected.as_ref() == Some(&id) {
                SELECTED_COLOR
            } else {
                CELL_COLOR
            };
            let _ = ui.set_background_color(tile, color);
            if tile_ids[index].as_ref() != Some(&id) {
                tile_ids[index] = Some(id.clone());
            }
            if let Some(_reason) = unreadable.get(&id) {
                let placeholder = ensure_placeholder_image(cache.root());
                let _ = ui.set_image_source(tile, &placeholder.display().to_string());
                let _ = ui.show(tile);
            } else {
                match cache.lookup(photo) {
                    Some(path) => {
                        let _ = ui.set_image_source(tile, &path.display().to_string());
                        let _ = ui.show(tile);
                    }
                    None => {
                        let _ = ui.hide(tile);
                        let _ = pool.submit(photo, generation);
                    }
                }
            }
        }
    }

    /// Renders the inspector pane (B-316): the selection preview, metadata
    /// labels, rating stars and favorite state, and the library-wide filter
    /// counts. The preview reuses the PG-111 thumbnail pipeline, so it is
    /// ready whenever the tile thumbnail has been produced.
    #[allow(clippy::too_many_arguments)]
    fn render_inspector<B: Backend>(
        ui: &mut Ui<B>,
        state: &ShellState,
        ratings: &dyn RatingLookup,
        preview: WidgetId,
        preview_id: &mut Option<PhotoId>,
        name_label: WidgetId,
        path_label: WidgetId,
        meta_label: WidgetId,
        stars_label: WidgetId,
        favorite_check: WidgetId,
        counts_labels: &[WidgetId],
        cache: &ThumbnailCache,
        pool: &ThumbnailPool,
        generation: u64,
        unreadable: &std::collections::BTreeMap<PhotoId, String>,
    ) {
        for (label, line) in counts_labels.iter().zip(state.filter_counts_lines(ratings)) {
            let _ = ui.set_text(*label, &line);
        }
        let Some(info) = state.inspector(ratings) else {
            let _ = ui.set_text(name_label, "No selection");
            let _ = ui.set_text(path_label, "");
            let _ = ui.set_text(meta_label, "");
            let _ = ui.set_text(stars_label, "");
            let _ = ui.set_checked(favorite_check, false);
            let _ = ui.hide(preview);
            *preview_id = None;
            return;
        };
        let _ = ui.set_text(name_label, &info.name);
        let _ = ui.set_text(path_label, &info.path);
        let Some(photo) = state.model.selected() else {
            return;
        };
        if let Some(reason) = unreadable.get(&photo.id) {
            let _ = ui.set_text(
                meta_label,
                &format!("{} · Can't open ({reason})", info.size),
            );
            let _ = ui.set_text(stars_label, &format!("{}  {}/5", info.stars, info.rating));
            let _ = ui.set_checked(favorite_check, info.favorite);
            let placeholder = ensure_placeholder_image(cache.root());
            let _ = ui.set_image_source(preview, &placeholder.display().to_string());
            let _ = ui.show(preview);
            *preview_id = Some(photo.id.clone());
            return;
        }
        let _ = ui.set_text(meta_label, &format!("{} · {}", info.size, info.modified));
        let _ = ui.set_text(stars_label, &format!("{}  {}/5", info.stars, info.rating));
        let _ = ui.set_checked(favorite_check, info.favorite);

        if preview_id.as_ref() == Some(&photo.id) {
            return;
        }
        let id = photo.id.clone();
        match cache.lookup(photo) {
            Some(path) => {
                let _ = ui.set_image_source(preview, &path.display().to_string());
                let _ = ui.show(preview);
            }
            None => {
                let _ = ui.hide(preview);
                let _ = pool.submit(photo, generation);
            }
        }
        *preview_id = Some(id);
    }

    /// Widget handles of the viewer pane (PG-113).
    struct ViewerPane {
        pane: WidgetId,
        grid: WidgetId,
        image: WidgetId,
        play: WidgetId,
        label: WidgetId,
        hint: WidgetId,
        error: WidgetId,
        sidebar: WidgetId,
        toolbar: WidgetId,
        controls: WidgetId,
        inspector: WidgetId,
    }

    /// Renders the full-area viewer (PG-113): swaps the grid for the viewer
    /// pane, hides the controls during playback, binds the viewed photo,
    /// applies the fit, and shows the hint/error labels. Returns true when
    /// the backend cannot apply the requested 1:1 fit so the host can return
    /// to fit (GTK has no `ImageFit::None`).
    fn render_viewer<B: Backend>(
        ui: &mut Ui<B>,
        state: &ShellState,
        ratings: &dyn RatingLookup,
        pane: &ViewerPane,
        viewed: &mut Option<PhotoId>,
        error: &mut Option<String>,
    ) -> bool {
        let open = state.viewer_open();
        let _ = if open {
            ui.show(pane.pane)
        } else {
            ui.hide(pane.pane)
        };
        let _ = if open {
            ui.hide(pane.grid)
        } else {
            ui.show(pane.grid)
        };
        let controls = state.controls_visible();
        for widget in [pane.sidebar, pane.toolbar, pane.controls, pane.inspector] {
            let _ = if controls {
                ui.show(widget)
            } else {
                ui.hide(widget)
            };
        }
        let _ = ui.set_text(
            pane.play,
            if state.slideshow_playing() {
                "Pause"
            } else {
                "Play"
            },
        );
        let _ = ui.set_text(pane.label, &state.viewer_label(ratings));
        match state.viewer_hint() {
            Some(hint) => {
                let _ = ui.set_text(pane.hint, hint);
                let _ = ui.show(pane.hint);
            }
            None => {
                let _ = ui.hide(pane.hint);
            }
        }

        let Some(photo) = state.viewer_photo(ratings) else {
            *viewed = None;
            let _ = ui.hide(pane.image);
            let _ = ui.hide(pane.error);
            return false;
        };
        let id = photo.id.clone();
        if viewed.as_ref() != Some(&id) {
            *viewed = Some(id.clone());
            let source = id.path().display().to_string();
            match ui.set_image_source(pane.image, &source) {
                Ok(()) => {
                    *error = None;
                    let _ = ui.show(pane.image);
                }
                Err(problem) => {
                    *error = Some(problem.to_string());
                    let _ = ui.hide(pane.image);
                }
            }
        }
        match error {
            Some(reason) => {
                let _ = ui.set_text(pane.error, &format!("Could not open this photo: {reason}"));
                let _ = ui.show(pane.error);
            }
            None => {
                let _ = ui.hide(pane.error);
            }
        }

        let fit = state.viewer_fit().unwrap_or(FitMode::Fit);
        ui.set_image_fit(pane.image, shell::viewer_image_fit(fit))
            .is_err()
            && fit == FitMode::Actual
    }

    /// Scans `path` into the model and reports a status notice.
    fn scan_folder<B: Backend>(
        ui: &mut Ui<B>,
        state: &mut ShellState,
        path: &Path,
    ) -> Option<String> {
        let token = ui.task_proxy().start_task();
        let (photos, outcome) = RealPhotoSource.collect(path, &token, &mut |_| {});
        let found = photos.len();
        state.model.apply_scan(photos);
        match outcome {
            ScanOutcome::Completed { truncated, .. } if truncated => {
                Some(format!("Library truncated at {found} photos (scan limit)"))
            }
            ScanOutcome::Completed { .. } => None,
            ScanOutcome::Cancelled { .. } => Some(format!("Scan cancelled after {found} photos")),
        }
    }

    let backend =
        platform_backend::make_backend("NativeGuiRsPhotoGallery").expect("create backend");
    let mut ui = Ui::new(backend);

    // --- Shell widgets -------------------------------------------------
    let window = ui
        .create(WidgetKind::Window, Some("Photo Gallery"))
        .expect("create window");
    let root = ui.create(WidgetKind::Container, None).expect("create root");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.set_container_padding(root, 10).expect("root padding");
    ui.set_container_gap(root, 8).expect("root gap");

    // The main row is a plain horizontal container, not a `SplitPane`
    // (B-473): the GTK split pane opens with a ~50 px divider and never
    // re-clamps it to the sidebar's size request, so the places/tree column
    // collapsed to a clipped sliver in every Linux capture. A fixed-width
    // sidebar renders the same on every lane; the library-side split-ratio
    // parity work is tracked separately.
    let main_row = ui
        .create(WidgetKind::Container, None)
        .expect("create main row");
    ui.set_container_direction(main_row, ContainerDirection::Horizontal)
        .expect("main row direction");
    ui.set_container_gap(main_row, 10).expect("main row gap");
    // Resizable panes (B-810): the main row, the content row and the grid
    // column absorb every pixel the window gains; the fixed sizes below are
    // only their starting basis at the default 1100 x 740 window.
    ui.set_flex_grow(main_row, 1.0).expect("main row grows");

    let left = ui
        .create(WidgetKind::Container, None)
        .expect("create left column");
    ui.set_container_direction(left, ContainerDirection::Vertical)
        .expect("left direction");
    ui.set_container_gap(left, 8).expect("left gap");
    // Keep the sidebar's layout box as wide as its fixed-size children;
    // otherwise the flex row can shrink the empty container and place the
    // content column on top of the places list.
    ui.set_min_size(left, 210, 0)
        .expect("sidebar minimum width");

    let places_list = ui
        .create(WidgetKind::DataList, None)
        .expect("create places");
    ui.set_accessible_name(places_list, "Places")
        .expect("name places_list");
    let collections = ui
        .create(WidgetKind::TreeView, None)
        .expect("create collections tree");
    ui.set_accessible_name(collections, "Collections")
        .expect("name collections");
    // Sidebar geometry (B-473): a GTK box gives the column only its minimum
    // width, so without explicit size requests the places/tree column
    // collapsed to a clipped sliver in the Linux captures. 210 px keeps the
    // column inside the 1100 px window alongside the grid and inspector.
    ui.set_size(places_list, 210, 170).expect("places size");
    ui.set_size(collections, 210, 330)
        .expect("collections size");
    ui.set_flex_grow(collections, 1.0)
        .expect("collections fill the sidebar height");

    let content_row = ui
        .create_with(WidgetKind::SplitPane, |spec| {
            // Give the gallery most of the initial width; GTK and Cocoa keep
            // the divider interactive so the inspector can be resized.
            spec.split_ratio = Some(INITIAL_GALLERY_SPLIT_RATIO);
        })
        .expect("create content split");
    ui.set_container_direction(content_row, ContainerDirection::Horizontal)
        .expect("content row direction");
    ui.set_flex_grow(content_row, 1.0)
        .expect("content row grows");
    ui.set_min_size(content_row, 640, 0)
        .expect("content split minimum width");

    let right = ui
        .create(WidgetKind::Container, None)
        .expect("create right column");
    ui.set_container_direction(right, ContainerDirection::Vertical)
        .expect("right direction");
    ui.set_container_gap(right, 10).expect("right gap");
    ui.set_flex_grow(right, 0.72).expect("grid column grows");

    let inspector = ui
        .create(WidgetKind::Container, None)
        .expect("create inspector");
    ui.set_container_direction(inspector, ContainerDirection::Vertical)
        .expect("inspector direction");
    ui.set_container_scroll(inspector, false, true)
        .expect("inspector scrolls vertically");
    ui.set_container_gap(inspector, 8).expect("inspector gap");
    ui.set_flex_grow(inspector, 0.28)
        .expect("inspector follows divider");
    ui.set_min_size(inspector, INSPECTOR_MIN_WIDTH, 0)
        .expect("inspector minimum width");

    let toolbar = ui
        .create(WidgetKind::Container, None)
        .expect("create toolbar");
    ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
        .expect("toolbar direction");
    ui.set_container_gap(toolbar, 8).expect("toolbar gap");
    // The toolbar and control rows keep minimum heights: their content is
    // left-aligned, and the widths follow their contents.
    ui.set_min_size(toolbar, 0, 36).expect("toolbar height");

    let controls = ui
        .create(WidgetKind::Container, None)
        .expect("create controls row");
    ui.set_container_direction(controls, ContainerDirection::Horizontal)
        .expect("controls direction");
    ui.set_container_gap(controls, 8).expect("controls gap");
    ui.set_min_size(controls, 0, 32).expect("controls height");

    // Two control rows (B-461): search + filter and sort + descending. One
    // combined row measured ~824 px, which pushed the whole right column (and
    // the inspector behind it) past the client area; split, the widest row
    // stays under the grid width so every pane fits the 1100 px window.
    let controls_sort = ui
        .create(WidgetKind::Container, None)
        .expect("create sort controls row");
    ui.set_container_direction(controls_sort, ContainerDirection::Horizontal)
        .expect("sort controls direction");
    ui.set_container_gap(controls_sort, 8)
        .expect("sort controls gap");
    ui.set_min_size(controls_sort, 0, 32)
        .expect("sort controls height");

    // The grid stretches across the column and grows into its height; the
    // tile pool is sized to the computed viewport by `relayout` (B-810).
    let grid = ui.create(WidgetKind::Container, None).expect("create grid");
    ui.set_container_direction(grid, ContainerDirection::Vertical)
        .expect("grid direction");
    ui.set_container_scroll(grid, false, true)
        .expect("grid scrolls vertically");
    ui.set_container_gap(grid, shell::TILE_GAP as i32)
        .expect("grid gap");
    ui.set_flex_grow(grid, 1.0).expect("grid grows");

    let mut tile_rows: Vec<WidgetId> = Vec::with_capacity(shell::MAX_GRID_ROWS);
    let mut tile_pool: Vec<Vec<WidgetId>> = Vec::with_capacity(shell::MAX_GRID_ROWS);
    for row_index in 0..shell::MAX_GRID_ROWS {
        let row = ui
            .create(WidgetKind::Container, None)
            .expect("create tile row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("tile row direction");
        ui.set_container_gap(row, shell::TILE_GAP as i32)
            .expect("tile row gap");
        ui.set_min_size(row, 0, shell::TILE_SIZE.1 as i32)
            .expect("tile row minimum height");
        ui.attach(grid, row).expect("attach tile row");
        if row_index >= shell::GRID_ROWS {
            ui.hide(row).expect("spare rows start hidden");
        }
        let mut row_tiles = Vec::with_capacity(shell::MAX_GRID_COLUMNS);
        for _ in 0..shell::MAX_GRID_COLUMNS {
            let tile = ui.create(WidgetKind::Image, None).expect("create tile");
            ui.set_min_size(tile, shell::TILE_SIZE.0 as i32, shell::TILE_SIZE.1 as i32)
                .expect("tile minimum size");
            ui.set_size(tile, shell::TILE_SIZE.0 as i32, shell::TILE_SIZE.1 as i32)
                .expect("tile size");
            ui.set_flex_grow(tile, 0.0).expect("tile fixed size");
            ui.set_focusable(tile, true).expect("tiles opt into focus");
            ui.attach(row, tile).expect("attach tile");
            ui.hide(tile).expect("tiles start hidden");
            row_tiles.push(tile);
        }
        tile_rows.push(row);
        tile_pool.push(row_tiles);
    }
    let mut tile_grid = TileGrid {
        rows: tile_rows,
        active: tile_pool
            .iter()
            .take(shell::GRID_ROWS)
            .flat_map(|row| row.iter().take(shell::GRID_COLUMNS).copied())
            .collect(),
        pool: tile_pool,
        fit: photo_gallery::layout::TileGridFit {
            columns: shell::GRID_COLUMNS,
            rows: shell::GRID_ROWS,
            tile: shell::TILE_SIZE,
        },
    };
    let status = ui
        .create(WidgetKind::Label, Some("Ready"))
        .expect("create status");

    // --- Inspector pane (B-316) ------------------------------------------
    let inspector_title = ui
        .create(WidgetKind::Label, Some("Inspector"))
        .expect("create inspector title");
    let inspector_preview = ui
        .create(WidgetKind::Image, None)
        .expect("create inspector preview");
    let mut inspector_preview_size = (200, 150);
    ui.set_size(inspector_preview, 200, 150)
        .expect("preview size");
    ui.set_image_fit(inspector_preview, ImageFit::Contain)
        .expect("preview fit");
    ui.set_background_color(inspector_preview, PREVIEW_COLOR)
        .expect("preview background");
    ui.set_accessible_name(inspector_preview, "Preview of the selected photo")
        .expect("preview name");
    ui.hide(inspector_preview).expect("preview starts hidden");
    let selected_name = ui
        .create(WidgetKind::Label, Some("No selection"))
        .expect("create selected name");
    let selected_path = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create selected path");
    let selected_meta = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create selected meta");
    let selected_stars = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create selected stars");
    let rating_rows: Vec<WidgetId> = (0..3)
        .map(|_| {
            let row = ui
                .create(WidgetKind::Container, None)
                .expect("create rating row");
            ui.set_container_direction(row, ContainerDirection::Horizontal)
                .expect("rating row direction");
            ui.set_container_gap(row, 4).expect("rating row gap");
            ui.set_min_size(row, 0, 32)
                .expect("rating row minimum height");
            row
        })
        .collect();
    // Compact rating keypad (B-461): the Win32 layout sizes the inspector
    // column from its widest child row, so the five stars and Clear sit in
    // three two-button rows (1 2 / 3 4 / 5 Clear) that fit the narrow column
    // instead of one wide row that pushed the pane past the window edge.
    let rate_buttons: Vec<WidgetId> = (1..=5u8)
        .map(|value| {
            let button = ui
                .create(WidgetKind::Button, Some(&value.to_string()))
                .expect("create rate button");
            ui.set_accessible_name(
                button,
                &format!("Rate {value} star{}", if value == 1 { "" } else { "s" }),
            )
            .expect("rate button name");
            ui.attach(rating_rows[(value as usize - 1) / 2], button)
                .expect("attach rate button");
            button
        })
        .collect();
    let clear_rating = ui
        .create(WidgetKind::Button, Some("Clear"))
        .expect("create clear rating");
    ui.set_accessible_name(clear_rating, "Clear rating")
        .expect("clear rating name");
    ui.set_icon(clear_rating, Some(IconRole::Delete))
        .expect("clear rating icon");
    let favorite_check = ui
        .create(WidgetKind::Checkbox, Some("Favorite"))
        .expect("create favorite");
    ui.set_accessible_name(favorite_check, "Favorite")
        .expect("favorite name");
    // Three single-line counts labels (B-461): each fits the narrow column
    // (the Win32 label measurement is single-line, so a multiline label would
    // clip); together they carry the same totals as the old wide line.
    let counts_labels: Vec<WidgetId> = (0..3)
        .map(|_| {
            let label = ui
                .create(WidgetKind::Label, Some(""))
                .expect("create filter counts");
            ui.set_size(label, 200, 24).expect("counts size");
            ui.set_accessible_name(label, "Filter counts")
                .expect("counts name");
            label
        })
        .collect();
    let interval_combo = ui
        .create(
            WidgetKind::ComboBox,
            Some(&shell::slideshow_interval_label()),
        )
        .expect("create interval combo");
    ui.set_size(interval_combo, 200, 28).expect("interval size");
    ui.set_accessible_name(interval_combo, "Slideshow interval")
        .expect("interval name");
    let loop_check = ui
        .create(WidgetKind::Checkbox, Some("Loop slideshow"))
        .expect("create loop check");
    ui.set_accessible_name(loop_check, "Loop slideshow")
        .expect("loop name");

    // --- Viewer pane (PG-113) -------------------------------------------
    let viewer_pane = ui
        .create(WidgetKind::Container, None)
        .expect("create viewer pane");
    ui.set_container_direction(viewer_pane, ContainerDirection::Vertical)
        .expect("viewer direction");
    ui.set_flex_grow(viewer_pane, 1.0)
        .expect("viewer pane grows");
    let viewer_controls = ui
        .create(WidgetKind::Container, None)
        .expect("create viewer controls");
    ui.set_container_direction(viewer_controls, ContainerDirection::Horizontal)
        .expect("viewer controls direction");
    let viewer_prev = ui
        .create(WidgetKind::Button, Some("←"))
        .expect("create viewer prev");
    ui.set_tooltip(viewer_prev, "← Previous (Left arrow)")
        .expect("prev tooltip");
    ui.set_icon(viewer_prev, Some(IconRole::NavigateBack))
        .expect("prev icon");
    let viewer_play = ui
        .create(WidgetKind::Button, Some("Play"))
        .expect("create viewer play");
    ui.set_tooltip(viewer_play, "Play / pause the slideshow (Space)")
        .expect("play tooltip");
    ui.set_icon(viewer_play, Some(IconRole::Play))
        .expect("play icon");
    let viewer_next = ui
        .create(WidgetKind::Button, Some("→"))
        .expect("create viewer next");
    ui.set_tooltip(viewer_next, "Next (Right arrow)")
        .expect("next tooltip");
    ui.set_icon(viewer_next, Some(IconRole::NavigateForward))
        .expect("next icon");
    let viewer_fit = ui
        .create(WidgetKind::Button, Some("Fit"))
        .expect("create viewer fit");
    ui.set_tooltip(viewer_fit, "Toggle fit / 1:1")
        .expect("fit tooltip");
    let viewer_label = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create viewer label");
    let viewer_image = ui
        .create(WidgetKind::Image, None)
        .expect("create viewer image");
    ui.set_size(viewer_image, 720, 420)
        .expect("viewer image size");
    ui.set_flex_grow(viewer_image, 1.0)
        .expect("viewer image grows");
    ui.set_background_color(viewer_image, VIEWER_BACKDROP)
        .expect("viewer backdrop");
    ui.set_image_fit(viewer_image, ImageFit::Contain)
        .expect("viewer fit");
    ui.set_focusable(viewer_image, true)
        .expect("viewer takes focus");
    ui.set_accessible_name(viewer_image, "Photo viewer")
        .expect("viewer name");
    let viewer_hint = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create viewer hint");
    let viewer_error_label = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create viewer error");
    ui.hide(viewer_hint).expect("hint starts hidden");
    ui.hide(viewer_error_label).expect("error starts hidden");

    let open_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open Folder…"))
        .expect("create open chooser");
    ui.set_file_chooser_mode(open_chooser, FileChooserMode::PickFolder)
        .expect("folder picker");
    ui.set_icon(open_chooser, Some(IconRole::Folder))
        .expect("open icon");
    ui.set_size(open_chooser, 180, 28)
        .expect("open chooser size");
    ui.set_min_size(open_chooser, 180, 28)
        .expect("open chooser min");
    let rescan_btn = ui
        .create(WidgetKind::Button, Some("Rescan"))
        .expect("create rescan");
    ui.set_icon(rescan_btn, Some(IconRole::Refresh))
        .expect("rescan icon");
    ui.set_size(rescan_btn, 96, 28).expect("rescan size");
    ui.set_min_size(rescan_btn, 96, 28).expect("rescan min");
    let prev_btn = ui
        .create(WidgetKind::Button, Some("<"))
        .expect("create prev page");
    ui.set_icon(prev_btn, Some(IconRole::NavigateBack))
        .expect("prev icon");
    ui.set_size(prev_btn, 36, 28).expect("prev size");
    ui.set_min_size(prev_btn, 36, 28).expect("prev min");
    let next_btn = ui
        .create(WidgetKind::Button, Some(">"))
        .expect("create next page");
    ui.set_icon(next_btn, Some(IconRole::NavigateForward))
        .expect("next icon");
    ui.set_size(next_btn, 36, 28).expect("next size");
    ui.set_min_size(next_btn, 36, 28).expect("next min");
    let page_label = ui
        .create(WidgetKind::Label, Some("Page 1 / 1"))
        .expect("create page label");
    ui.set_size(page_label, 120, 24).expect("page label size");
    ui.set_min_size(page_label, 120, 24)
        .expect("page label min");
    let search = ui
        .create(WidgetKind::TextInput, None)
        .expect("create search");
    ui.set_size(search, 200, 24).expect("search size");
    let filter_combo = ui
        .create(WidgetKind::ComboBox, Some(&shell::filter_combo_label()))
        .expect("create filter combo");
    ui.set_size(filter_combo, 140, 24)
        .expect("filter combo size");
    let sort_combo = ui
        .create(WidgetKind::ComboBox, Some(&shell::sort_combo_label()))
        .expect("create sort combo");
    ui.set_size(sort_combo, 140, 24).expect("sort combo size");
    let descending = ui
        .create(WidgetKind::Checkbox, Some("Descending"))
        .expect("create descending");
    ui.set_size(descending, 120, 24).expect("descending size");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, main_row).expect("attach main row");
    ui.attach(root, status).expect("attach status");
    ui.attach(main_row, left).expect("attach left");
    ui.attach(main_row, content_row)
        .expect("attach content row");
    ui.attach(content_row, right).expect("attach right column");
    ui.attach(content_row, inspector).expect("attach inspector");
    ui.attach(left, places_list).expect("attach places");
    ui.attach(left, collections).expect("attach collections");
    ui.attach(right, toolbar).expect("attach toolbar");
    ui.attach(right, controls).expect("attach controls");
    ui.attach(right, controls_sort)
        .expect("attach sort controls");
    ui.attach(right, grid).expect("attach grid");
    // Keep room for three base-size columns (148+6+148+6+148) so Cocoa
    // cannot squeeze the gallery pane down to a two-column fit.
    ui.set_min_size(grid, GRID_MIN_WIDTH, 0)
        .expect("grid min width");
    // Incoming OS drops (Explorer, Files, Finder). Backends without a file
    // drop bridge (Cocoa until its NSDraggingDestination lands) report
    // `UnsupportedCapability`; the gallery then simply has no drop intake.
    for target in [window, grid, places_list, collections] {
        let _ = ui.set_file_drop_target(target, true);
    }
    ui.attach(inspector, inspector_title)
        .expect("attach inspector title");
    ui.attach(inspector, inspector_preview)
        .expect("attach inspector preview");
    ui.attach(inspector, selected_name)
        .expect("attach selected name");
    ui.attach(inspector, selected_path)
        .expect("attach selected path");
    ui.attach(inspector, selected_meta)
        .expect("attach selected meta");
    ui.attach(inspector, selected_stars)
        .expect("attach selected stars");
    for row in &rating_rows {
        ui.attach(inspector, *row).expect("attach rating row");
    }
    ui.attach(rating_rows[2], clear_rating)
        .expect("attach clear rating");
    ui.attach(inspector, favorite_check)
        .expect("attach favorite");
    for label in &counts_labels {
        ui.attach(inspector, *label).expect("attach counts");
    }
    ui.attach(inspector, interval_combo)
        .expect("attach interval");
    ui.attach(inspector, loop_check).expect("attach loop");
    ui.attach(right, viewer_pane).expect("attach viewer pane");
    ui.attach(viewer_pane, viewer_controls)
        .expect("attach viewer controls");
    ui.attach(viewer_controls, viewer_prev)
        .expect("attach viewer prev");
    ui.attach(viewer_controls, viewer_play)
        .expect("attach viewer play");
    ui.attach(viewer_controls, viewer_next)
        .expect("attach viewer next");
    ui.attach(viewer_controls, viewer_fit)
        .expect("attach viewer fit");
    ui.attach(viewer_controls, viewer_label)
        .expect("attach viewer label");
    ui.attach(viewer_pane, viewer_image)
        .expect("attach viewer image");
    ui.attach(viewer_pane, viewer_hint)
        .expect("attach viewer hint");
    ui.attach(viewer_pane, viewer_error_label)
        .expect("attach viewer error");
    ui.attach(toolbar, open_chooser).expect("attach chooser");
    ui.attach(toolbar, rescan_btn).expect("attach rescan");
    ui.attach(toolbar, prev_btn).expect("attach prev");
    ui.attach(toolbar, next_btn).expect("attach next");
    ui.attach(toolbar, page_label).expect("attach page label");
    ui.attach(controls, search).expect("attach search");
    ui.attach(controls, filter_combo).expect("attach filter");
    ui.attach(controls_sort, sort_combo).expect("attach sort");
    ui.attach(controls_sort, descending)
        .expect("attach descending");

    // --- Menu bar ------------------------------------------------------
    let menu = ui.create_menu().expect("create menu");
    let file_menu = ui.add_submenu(menu, "File").expect("add File");
    let mi_open = ui
        .add_menu_item_with_shortcut(file_menu, "Open Folder…", Some("Ctrl+O"))
        .expect("add Open Folder");
    let mi_rescan = ui
        .add_menu_item_with_shortcut(file_menu, "Rescan", Some("Ctrl+R"))
        .expect("add Rescan");
    let mi_close = ui.add_menu_item(file_menu, "Close").expect("add Close");
    let view_menu = ui.add_submenu(menu, "View").expect("add View");
    let mi_all = ui
        .add_menu_item(view_menu, "All Photos")
        .expect("add All Photos");
    let mi_favorites = ui
        .add_menu_item(view_menu, "Favorites")
        .expect("add Favorites");
    let mi_top_rated = ui
        .add_menu_item(view_menu, "Top Rated (4+)")
        .expect("add Top Rated");
    let mi_recent = ui
        .add_menu_item(view_menu, "Recently Modified")
        .expect("add Recently Modified");
    let mi_sort_name = ui
        .add_menu_item(view_menu, "Sort by Name")
        .expect("add Sort by Name");
    let mi_sort_modified = ui
        .add_menu_item(view_menu, "Sort by Modified")
        .expect("add Sort by Modified");
    let mi_sort_size = ui
        .add_menu_item(view_menu, "Sort by Size")
        .expect("add Sort by Size");
    let mi_sort_rating = ui
        .add_menu_item(view_menu, "Sort by Rating")
        .expect("add Sort by Rating");
    let mi_descending = ui
        .add_menu_item(view_menu, "Newest First")
        .expect("add Newest First");
    let mi_ascending = ui
        .add_menu_item(view_menu, "Oldest First")
        .expect("add Oldest First");
    let mi_fit_cover = ui
        .add_menu_item(view_menu, "Tile Fit: Cover")
        .expect("add Tile Fit Cover");
    let mi_fit_contain = ui
        .add_menu_item(view_menu, "Tile Fit: Contain")
        .expect("add Tile Fit Contain");
    let mi_fit_fill = ui
        .add_menu_item(view_menu, "Tile Fit: Fill")
        .expect("add Tile Fit Fill");
    let mi_viewer = ui
        .add_menu_item(view_menu, "Open Viewer")
        .expect("add Open Viewer");
    let mi_slideshow = ui
        .add_menu_item(view_menu, "Toggle Slideshow")
        .expect("add Toggle Slideshow");
    let mi_viewer_fit = ui
        .add_menu_item(view_menu, "Toggle Fit: Fit / 1:1")
        .expect("add Toggle Fit");
    let mi_slide_2 = ui
        .add_menu_item(view_menu, "Slideshow: 2 s")
        .expect("add Slideshow 2 s");
    let mi_slide_5 = ui
        .add_menu_item(view_menu, "Slideshow: 5 s")
        .expect("add Slideshow 5 s");
    let mi_slide_10 = ui
        .add_menu_item(view_menu, "Slideshow: 10 s")
        .expect("add Slideshow 10 s");
    let mi_slide_loop = ui
        .add_menu_item(view_menu, "Loop Slideshow")
        .expect("add Loop Slideshow");
    let go_menu = ui.add_submenu(menu, "Go").expect("add Go");
    let mi_prev = ui
        .add_menu_item(go_menu, "Previous Page")
        .expect("add Previous Page");
    let mi_next = ui
        .add_menu_item(go_menu, "Next Page")
        .expect("add Next Page");
    let mi_first = ui
        .add_menu_item(go_menu, "First Page")
        .expect("add First Page");
    let mi_last = ui
        .add_menu_item(go_menu, "Last Page")
        .expect("add Last Page");
    let help_menu = ui.add_submenu(menu, "Help").expect("add Help");
    let mi_about = ui.add_menu_item(help_menu, "About").expect("add About");
    ui.attach_menu_to_window(window, menu).expect("attach menu");

    ui.set_layout_root(window).expect("register layout root");
    ui.set_size(window, 1100, 740).expect("set size");

    // --- Persistence + initial state ------------------------------------
    let store_path = ui
        .app_data_dir()
        .map(|dir| {
            dir.join("native-gui")
                .join("photo-gallery")
                .join("gallery.json")
        })
        .unwrap_or_else(|_| PathBuf::from("gallery.json"));
    let (mut store, mut notice) = match RatingsStore::load_from(&store_path) {
        StoreLoad::Loaded(store) => (store, None),
        StoreLoad::Missing => (RatingsStore::new(), None),
        StoreLoad::ForeignVersion(version) => (
            RatingsStore::new(),
            Some(format!(
                "Ratings file uses schema v{version}; starting a fresh store"
            )),
        ),
        StoreLoad::Invalid(error) => (
            RatingsStore::new(),
            Some(format!("Ratings file ignored ({error})")),
        ),
    };

    let thumbs_dir = store_path
        .parent()
        .map(|dir| dir.join("thumbs"))
        .unwrap_or_else(|| PathBuf::from("thumbs"));
    let cache = ThumbnailCache::new(thumbs_dir);
    let proxy = ui.task_proxy();
    let pool = ThumbnailPool::start(
        cache.clone(),
        MAX_WORKERS,
        proxy.clone(),
        proxy.start_task(),
    );
    let thumb_signal = pool.signal().id();
    let mut generation: u64 = 1;
    // The pool starts at generation 0; adopt the shell's first generation so
    // the initial batch of thumbnails drains as fresh (B-473) instead of
    // being discarded as stale - `fresh_results` drops older generations and
    // the grid would stay hidden while the status line counted the photos.
    pool.set_generation(generation);
    let mut unreadable: std::collections::BTreeMap<PhotoId, String> =
        std::collections::BTreeMap::new();
    let mut tile_ids: Vec<Option<PhotoId>> = vec![None; tile_grid.active.len()];
    let mut inspector_preview_id: Option<PhotoId> = None;
    let mut viewed_photo: Option<PhotoId> = None;
    let mut viewer_error: Option<String> = None;
    let mut slideshow_deadline: Option<Instant> = None;
    let viewer_pane_ids = ViewerPane {
        pane: viewer_pane,
        grid,
        image: viewer_image,
        play: viewer_play,
        label: viewer_label,
        hint: viewer_hint,
        error: viewer_error_label,
        sidebar: left,
        toolbar,
        controls,
        inspector,
    };

    let places = shell::places();
    let row_sets: Vec<RowSet> = places
        .iter()
        .enumerate()
        .map(|(idx, place)| RowSet::new(idx as u64 + 1, &[place.name]))
        .collect();
    let _ = ui.set_rows_keyed(places_list, &row_sets);
    let _ = ui.set_tree_items(collections, &shell::collection_items());

    let mut state = ShellState::new(shell::DEFAULT_TILES_PER_PAGE);
    state.model.sort = match store.settings.sort.as_str() {
        "modified" => SortKey::Modified,
        "size" => SortKey::Size,
        "rating" => SortKey::Rating,
        _ => SortKey::Name,
    };
    state.model.sort_descending = store.settings.sort_descending;
    state.slideshow_interval = store.settings.slide_interval_secs.clamp(1, 60);
    state.slideshow_loop = store.settings.loop_slideshow;
    let _ = ui.set_selected_index(filter_combo, shell::filter_index(state.model.filter));
    let _ = ui.set_selected_index(sort_combo, shell::sort_index(state.model.sort));
    let _ = ui.set_checked(descending, state.model.sort_descending);
    let _ = ui.set_selected_index(
        interval_combo,
        shell::interval_index(state.slideshow_interval),
    );
    let _ = ui.set_checked(loop_check, state.slideshow_loop);

    // Capture-tooling hook: `NATIVE_GUI_GALLERY_FOLDER=<dir>` overrides the
    // persisted folder *and* the `Pictures` fallback, so screenshot runs
    // never scan (or leak) the machine's personal photo folders.
    let capture_root = std::env::var_os("NATIVE_GUI_GALLERY_FOLDER")
        .map(PathBuf::from)
        .filter(|path| path.is_dir());
    let initial_root: Option<PathBuf> = capture_root.or_else(|| {
        store
            .last_folder
            .as_ref()
            .map(PathBuf::from)
            .filter(|path| path.is_dir())
            .or_else(|| dirs::picture_dir().filter(|path| path.is_dir()))
            .or_else(|| dirs::home_dir().filter(|path| path.is_dir()))
    });
    if let Some(root_path) = initial_root {
        let scan_notice = scan_folder(&mut ui, &mut state, &root_path);
        state.root = Some(root_path);
        notice = scan_notice.or(notice);
    }
    // Smoke hook: `NATIVE_GUI_GALLERY_SELF_DEMO=viewer` opens the viewer and
    // `=slideshow` starts playback after the initial scan, so capture tooling
    // can evidence the PG-113 pane without input automation.
    match std::env::var("NATIVE_GUI_GALLERY_SELF_DEMO").as_deref() {
        Ok("viewer") => {
            let _ = state.apply(&store, ShellCommand::OpenViewer);
        }
        Ok("slideshow") => {
            let _ = state.apply(&store, ShellCommand::OpenViewer);
            let _ = state.apply(&store, ShellCommand::ToggleSlideshow);
        }
        _ => {}
    }
    // Fit the tile grid to the default window before the first render
    // (B-810), so the first page already uses the whole grid viewport.
    let mut window_size = (1100, 740);
    let mut compact_layout = window_size.0 < COMPACT_WIDTH;
    let mut gallery_split_ratio = INITIAL_GALLERY_SPLIT_RATIO;
    render_viewer(
        &mut ui,
        &state,
        &store,
        &viewer_pane_ids,
        &mut viewed_photo,
        &mut viewer_error,
    );
    relayout(
        &mut ui,
        window,
        window_size,
        content_row,
        gallery_split_ratio,
        inspector,
        grid,
        &mut tile_grid,
        inspector_preview,
        &mut inspector_preview_size,
        viewer_pane,
        viewer_image,
        &mut state,
        &store,
    );
    tile_ids = vec![None; tile_grid.active.len()];
    refresh_shell(
        &mut ui,
        &state,
        &store,
        notice.as_deref(),
        window,
        status,
        page_label,
    );
    render_grid(
        &mut ui,
        &state,
        &store,
        &tile_grid.active,
        &mut tile_ids,
        &cache,
        &pool,
        generation,
        &unreadable,
    );
    render_inspector(
        &mut ui,
        &state,
        &store,
        inspector_preview,
        &mut inspector_preview_id,
        selected_name,
        selected_path,
        selected_meta,
        selected_stars,
        favorite_check,
        &counts_labels,
        &cache,
        &pool,
        generation,
        &unreadable,
    );

    // --- Event loop -----------------------------------------------------
    let should_exit = Rc::new(std::cell::Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    let pending: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
    // Deterministic startup focus (B-473): GTK hands the initial keyboard
    // focus to the first focusable widget, and a single-selection list box
    // selects its first row when it gains focus. Left alone, the places list
    // receives that focus, emits a `SelectionChanged` shaped exactly like a
    // user click, and the app immediately navigates away from the folder it
    // just scanned. Steering focus to the search input first keeps the
    // pinned capture folder (and every `NATIVE_GUI_GALLERY_FOLDER` run) stable.
    let _ = ui.focus(search);
    let _ = ui.compute_layout(window, window_size.0 as f32, window_size.1 as f32);
    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_PHOTO_GALLERY_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !should_exit.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        let pending_loop = Rc::clone(&pending);
        let places_snapshot = places.clone();
        let tiles_snapshot = tile_grid.active.clone();
        let rate_buttons_snapshot = rate_buttons.clone();
        ui.dispatch_events(|event| {
            let mut actions = pending_loop.borrow_mut();
            match event {
                UiEvent::Clicked { widget_id } => {
                    if widget_id == rescan_btn {
                        actions.push(Action::Rescan);
                    } else if widget_id == prev_btn {
                        actions.push(Action::PrevPage);
                    } else if widget_id == next_btn {
                        actions.push(Action::NextPage);
                    } else if let Some(index) =
                        tiles_snapshot.iter().position(|id| *id == widget_id)
                    {
                        actions.push(Action::SelectTile(index));
                    } else if let Some(value) =
                        rate_buttons_snapshot.iter().position(|id| *id == widget_id)
                    {
                        actions.push(Action::Rate((value + 1) as u8));
                    } else if widget_id == clear_rating {
                        actions.push(Action::Rate(0));
                    } else if widget_id == viewer_prev {
                        actions.push(Action::Shell(ShellCommand::ViewerPrev));
                    } else if widget_id == viewer_next {
                        actions.push(Action::Shell(ShellCommand::ViewerNext));
                    } else if widget_id == viewer_play {
                        actions.push(Action::Shell(ShellCommand::ToggleSlideshow));
                    } else if widget_id == viewer_fit {
                        actions.push(Action::Shell(ShellCommand::ToggleViewerFit));
                    }
                }
                UiEvent::Activated { widget_id, .. } => {
                    if let Some(index) = tiles_snapshot.iter().position(|id| *id == widget_id) {
                        actions.push(Action::SelectTile(index));
                    }
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    selected,
                    index,
                } => {
                    if widget_id == open_chooser {
                        if let Some(path) = selected.filter(|path| !path.is_empty()) {
                            actions.push(Action::ChooserPicked(PathBuf::from(path)));
                        }
                    } else if widget_id == filter_combo {
                        if let Some(index) = index {
                            actions.push(Action::FilterIndex(index));
                        }
                    } else if widget_id == sort_combo {
                        if let Some(index) = index {
                            actions.push(Action::SortIndex(index));
                        }
                    } else if widget_id == places_list {
                        if let Some(index) = index {
                            actions.push(Action::PlaceIndex(index));
                        }
                    } else if widget_id == collections {
                        if let Some(index) = index {
                            actions.push(Action::CollectionRow(index));
                        }
                    } else if widget_id == interval_combo {
                        if let Some(index) = index {
                            actions.push(Action::Shell(ShellCommand::SetSlideshowInterval(
                                shell::interval_for_index(index),
                            )));
                        }
                    }
                }
                UiEvent::Toggled { widget_id, checked } => {
                    if widget_id == descending {
                        actions.push(Action::SetDescending(checked));
                    } else if widget_id == favorite_check {
                        actions.push(Action::SetFavorite(checked));
                    } else if widget_id == loop_check {
                        actions.push(Action::Shell(ShellCommand::SetSlideshowLoop(checked)));
                    }
                }
                UiEvent::TextChanged { widget_id, text } => {
                    if widget_id == search {
                        actions.push(Action::Search(text));
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    if item_id == mi_open {
                        actions.push(Action::OpenRequested);
                    } else if item_id == mi_rescan {
                        actions.push(Action::Rescan);
                    } else if item_id == mi_close {
                        should_exit.set(true);
                    } else if item_id == mi_all {
                        actions.push(Action::FilterIndex(0));
                    } else if item_id == mi_favorites {
                        actions.push(Action::FilterIndex(1));
                    } else if item_id == mi_top_rated {
                        actions.push(Action::FilterIndex(3));
                    } else if item_id == mi_recent {
                        actions.push(Action::ShowRecentlyModified);
                    } else if item_id == mi_sort_name {
                        actions.push(Action::SortIndex(0));
                    } else if item_id == mi_sort_modified {
                        actions.push(Action::SortIndex(1));
                    } else if item_id == mi_sort_size {
                        actions.push(Action::SortIndex(2));
                    } else if item_id == mi_sort_rating {
                        actions.push(Action::SortIndex(3));
                    } else if item_id == mi_descending {
                        actions.push(Action::SetDescending(true));
                    } else if item_id == mi_ascending {
                        actions.push(Action::SetDescending(false));
                    } else if item_id == mi_fit_cover {
                        actions.push(Action::SetTileFit(ImageFit::Cover));
                    } else if item_id == mi_fit_contain {
                        actions.push(Action::SetTileFit(ImageFit::Contain));
                    } else if item_id == mi_fit_fill {
                        actions.push(Action::SetTileFit(ImageFit::Fill));
                    } else if item_id == mi_viewer {
                        actions.push(Action::Shell(ShellCommand::OpenViewer));
                    } else if item_id == mi_slideshow {
                        actions.push(Action::Shell(ShellCommand::ToggleSlideshow));
                    } else if item_id == mi_viewer_fit {
                        actions.push(Action::Shell(ShellCommand::ToggleViewerFit));
                    } else if item_id == mi_slide_2 {
                        actions.push(Action::Shell(ShellCommand::SetSlideshowInterval(2)));
                    } else if item_id == mi_slide_5 {
                        actions.push(Action::Shell(ShellCommand::SetSlideshowInterval(5)));
                    } else if item_id == mi_slide_10 {
                        actions.push(Action::Shell(ShellCommand::SetSlideshowInterval(10)));
                    } else if item_id == mi_slide_loop {
                        actions.push(Action::Shell(ShellCommand::SetSlideshowLoop(
                            !state.slideshow_loop,
                        )));
                    } else if item_id == mi_prev {
                        actions.push(Action::PrevPage);
                    } else if item_id == mi_next {
                        actions.push(Action::NextPage);
                    } else if item_id == mi_first {
                        actions.push(Action::FirstPage);
                    } else if item_id == mi_last {
                        actions.push(Action::LastPage);
                    } else if item_id == mi_about {
                        actions.push(Action::About);
                    }
                }
                UiEvent::KeyDown {
                    widget_id,
                    key,
                    ctrl,
                    ..
                } => {
                    if let Some(nav) = shell::nav_key(&key, ctrl) {
                        match nav {
                            shell::NavKey::OpenFolder => actions.push(Action::OpenRequested),
                            shell::NavKey::Rescan => actions.push(Action::Rescan),
                            shell::NavKey::FocusSearch => actions.push(Action::FocusSearch),
                            _ => {
                                let focused = tiles_snapshot.contains(&widget_id)
                                    || widget_id == viewer_image;
                                if focused {
                                    match state.key_command(nav) {
                                        Some(shell::KeyCommand::Rate(value)) => {
                                            actions.push(Action::Rate(value));
                                        }
                                        Some(shell::KeyCommand::ToggleFavorite) => {
                                            let favorite = state
                                                .model
                                                .selection
                                                .as_ref()
                                                .map(|id| store.is_favorite(id))
                                                .unwrap_or(false);
                                            actions.push(Action::SetFavorite(!favorite));
                                        }
                                        Some(shell::KeyCommand::Shell(command)) => {
                                            actions.push(Action::Shell(command));
                                        }
                                        None => {}
                                    }
                                }
                            }
                        }
                    }
                }
                UiEvent::Task(TaskEvent::Progress { task, .. })
                | UiEvent::Task(TaskEvent::Finished { task })
                    if task == thumb_signal =>
                {
                    actions.push(Action::DrainThumbnails);
                }
                UiEvent::WindowClosed { widget_id } if widget_id == window => {
                    should_exit.set(true);
                }
                UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } if widget_id == window && width > 0 && height > 0 => {
                    actions.push(Action::Resized(width, height));
                }
                UiEvent::SplitPaneMoved {
                    widget_id,
                    position,
                    extent,
                } if widget_id == content_row && extent > 0 => {
                    actions.push(Action::SplitPaneMoved(position, extent));
                }
                UiEvent::FilesDropped { paths, .. } => {
                    actions.push(Action::Dropped(dnd::files_dropped_to_paths(&paths)));
                }
                UiEvent::UrlsDropped { urls, .. } => {
                    let paths = dnd::file_urls_to_paths(&urls);
                    if !paths.is_empty() {
                        actions.push(Action::Dropped(paths));
                    }
                }
                _ => {}
            }
        })
        .expect("dispatch should succeed");

        let actions: Vec<Action> = pending.borrow_mut().drain(..).collect();
        let mut dirty = false;
        let mut shell_dirty = false;
        let mut inspector_dirty = false;
        let mut viewer_dirty = false;
        let mut sync_controls = false;
        let mut relayout_pending = false;
        let mut reveal_pending = false;
        for action in actions {
            match action {
                Action::Resized(width, height) => {
                    window_size = (width, height);
                    let next_compact_layout = width < COMPACT_WIDTH;
                    if next_compact_layout != compact_layout {
                        let _ = if next_compact_layout {
                            ui.hide(places_list)
                        } else {
                            ui.show(places_list)
                        };
                        let _ = if next_compact_layout {
                            ui.hide(collections)
                        } else {
                            ui.show(collections)
                        };
                        let _ = ui.set_min_size(left, if next_compact_layout { 0 } else { 210 }, 0);
                        compact_layout = next_compact_layout;
                    }
                    relayout_pending = true;
                }
                Action::SplitPaneMoved(position, extent) => {
                    let ratio = (position.saturating_mul(100) / extent).clamp(1, 99) as u8;
                    if ratio != gallery_split_ratio {
                        gallery_split_ratio = ratio;
                        relayout_pending = true;
                    }
                }
                Action::OpenRequested => {
                    let _ = ui.activate(open_chooser);
                }
                Action::About => {
                    notice = Some(
                        "native-gui photo gallery (PG-110..PG-112); headless walkthrough: mock_photo_gallery"
                            .to_owned(),
                    );
                    dirty = true;
                }
                Action::ChooserPicked(path) => {
                    notice = None;
                    unreadable.clear();
                    state.unreadable_count = 0;
                    let effects = state.apply(&store, ShellCommand::OpenFolder(path));
                    if let Some(root_path) = effects.scan {
                        notice = scan_folder(&mut ui, &mut state, &root_path);
                        generation += 1;
                        pool.set_generation(generation);
                    }
                    dirty = true;
                    sync_controls = true;
                }
                Action::Dropped(paths) => {
                    let drop = dnd::classify_drop(&paths, Path::is_dir);
                    let plan = dnd::plan_drop(&drop, state.root.as_deref(), None);
                    let mut report = None;
                    let (command, select) = match &plan {
                        DropPlan::Open { folder, select, .. } => (
                            Some(ShellCommand::OpenFolder(folder.clone())),
                            select.clone(),
                        ),
                        DropPlan::CopyInto { dest, images } => {
                            let copied = dnd::copy_images_into(dest, images);
                            let select = copied.copied.clone();
                            report = Some(copied);
                            (Some(ShellCommand::Rescan), select)
                        }
                        DropPlan::Nothing => (None, Vec::new()),
                    };
                    let mut scan_notice = None;
                    if let Some(command) = command {
                        let effects = state.apply(&store, command);
                        if let Some(root_path) = effects.scan {
                            scan_notice = scan_folder(&mut ui, &mut state, &root_path);
                            generation += 1;
                            pool.set_generation(generation);
                        }
                        state.select_paths(&store, &select);
                        sync_controls = true;
                        inspector_dirty = true;
                    }
                    notice = match (dnd::drop_notice(&drop, &plan, report.as_ref()), scan_notice) {
                        (Some(a), Some(b)) => Some(format!("{a}. {b}")),
                        (a, b) => a.or(b),
                    };
                    dirty = true;
                }
                Action::Rescan => {
                    notice = None;
                    unreadable.clear();
                    state.unreadable_count = 0;
                    let effects = state.apply(&store, ShellCommand::Rescan);
                    if let Some(root_path) = effects.scan {
                        notice = scan_folder(&mut ui, &mut state, &root_path);
                        generation += 1;
                        pool.set_generation(generation);
                    }
                    dirty = true;
                }
                Action::PlaceIndex(index) => {
                    if let Some(place) = places_snapshot.get(index) {
                        let path = place.path.clone();
                        notice = None;
                        unreadable.clear();
                        state.unreadable_count = 0;
                        let effects = state.apply(&store, ShellCommand::OpenFolder(path));
                        if let Some(root_path) = effects.scan {
                            notice = scan_folder(&mut ui, &mut state, &root_path);
                            generation += 1;
                            pool.set_generation(generation);
                        }
                        dirty = true;
                        sync_controls = true;
                    }
                }
                Action::CollectionRow(row) => {
                    if let Some(collection) = shell::collection_for_row(row) {
                        dirty |= state.apply(&store, collection.command()).dirty;
                        sync_controls = true;
                    }
                }
                Action::FilterIndex(index) => {
                    let command = ShellCommand::SetFilter(shell::filter_for_index(index));
                    dirty |= state.apply(&store, command).dirty;
                    sync_controls = true;
                }
                Action::SortIndex(index) => {
                    let command = ShellCommand::SetSort(shell::sort_for_index(index));
                    dirty |= state.apply(&store, command).dirty;
                    sync_controls = true;
                }
                Action::SetDescending(descending) => {
                    let command = ShellCommand::SetSortDescending(descending);
                    dirty |= state.apply(&store, command).dirty;
                }
                Action::ShowRecentlyModified => {
                    dirty |= state
                        .apply(&store, ShellCommand::ShowRecentlyModified)
                        .dirty;
                    sync_controls = true;
                }
                Action::PrevPage => dirty |= state.apply(&store, ShellCommand::PrevPage).dirty,
                Action::NextPage => dirty |= state.apply(&store, ShellCommand::NextPage).dirty,
                Action::FirstPage => dirty |= state.apply(&store, ShellCommand::FirstPage).dirty,
                Action::LastPage => dirty |= state.apply(&store, ShellCommand::LastPage).dirty,
                Action::SelectTile(index) => {
                    dirty |= state
                        .apply(&store, ShellCommand::SelectPageRow(index))
                        .dirty;
                }
                Action::SetTileFit(fit) => {
                    dirty |= state.apply(&store, ShellCommand::SetTileFit(fit)).dirty;
                }
                Action::Shell(command) => {
                    let settings_changed = matches!(
                        command,
                        ShellCommand::SetSlideshowInterval(_) | ShellCommand::SetSlideshowLoop(_)
                    );
                    let was_open = state.viewer_open();
                    let effects = state.apply(&store, command);
                    dirty |= effects.dirty;
                    viewer_dirty |= effects.viewer;
                    shell_dirty |= effects.viewer;
                    if !was_open && state.viewer_open() {
                        let _ = ui.focus(viewer_image);
                    }
                    if settings_changed {
                        sync_controls = true;
                        slideshow_deadline = None;
                    }
                    if !state.slideshow_playing() {
                        slideshow_deadline = None;
                    }
                }
                Action::FocusSearch => {
                    let _ = ui.focus(search);
                }
                Action::Rate(value) => {
                    let effects = state.rate_selection(&mut store, value);
                    if effects.changed {
                        dirty |= effects.dirty;
                        shell_dirty = true;
                        inspector_dirty = true;
                        let name = state
                            .model
                            .selected()
                            .map(|photo| photo.file_name())
                            .unwrap_or_default();
                        let rating = state
                            .model
                            .selection
                            .as_ref()
                            .map(|id| store.rating(id))
                            .unwrap_or(0);
                        notice = Some(if rating == 0 {
                            format!("{name}: rating cleared")
                        } else {
                            format!(
                                "{name}: {rating} star{}",
                                if rating == 1 { "" } else { "s" }
                            )
                        });
                        if let Err(error) = store.save_to(&store_path) {
                            notice = Some(format!("Could not save ratings ({error})"));
                        }
                    }
                }
                Action::SetFavorite(favorite) => {
                    let effects = state.set_favorite_selection(&mut store, favorite);
                    if effects.changed {
                        dirty |= effects.dirty;
                        shell_dirty = true;
                        inspector_dirty = true;
                        let name = state
                            .model
                            .selected()
                            .map(|photo| photo.file_name())
                            .unwrap_or_default();
                        notice = Some(if favorite {
                            format!("{name}: added to favorites")
                        } else {
                            format!("{name}: removed from favorites")
                        });
                        if let Err(error) = store.save_to(&store_path) {
                            notice = Some(format!("Could not save ratings ({error})"));
                        }
                    }
                }
                Action::DrainThumbnails => {
                    reveal_pending = true;
                    for result in pool.fresh_results() {
                        match result.outcome {
                            ThumbOutcome::Ready(path) => {
                                if let Some(index) = tile_ids
                                    .iter()
                                    .position(|id| id.as_ref() == Some(&result.id))
                                {
                                    let tile = tile_grid.active[index];
                                    let _ = ui.set_image_source(tile, &path.display().to_string());
                                    let _ = ui.show(tile);
                                }
                                if state.model.selection.as_ref() == Some(&result.id) {
                                    let _ = ui.set_image_source(
                                        inspector_preview,
                                        &path.display().to_string(),
                                    );
                                    let _ = ui.show(inspector_preview);
                                    inspector_preview_id = Some(result.id.clone());
                                }
                                if state.viewer_photo(&store).map(|photo| &photo.id)
                                    == Some(&result.id)
                                {
                                    viewer_error = None;
                                    viewer_dirty = true;
                                }
                            }
                            ThumbOutcome::Failed(reason) => {
                                let newly_failed = !unreadable.contains_key(&result.id);
                                unreadable.insert(result.id.clone(), reason.clone());
                                if newly_failed {
                                    state.unreadable_count = unreadable.len();
                                    dirty = true;
                                }
                                if let Some(index) = tile_ids
                                    .iter()
                                    .position(|id| id.as_ref() == Some(&result.id))
                                {
                                    let tile = tile_grid.active[index];
                                    let placeholder = ensure_placeholder_image(cache.root());
                                    let _ = ui
                                        .set_image_source(tile, &placeholder.display().to_string());
                                    let _ = ui.show(tile);
                                }
                                if state.model.selection.as_ref() == Some(&result.id) {
                                    let placeholder = ensure_placeholder_image(cache.root());
                                    let _ = ui.set_image_source(
                                        inspector_preview,
                                        &placeholder.display().to_string(),
                                    );
                                    let _ = ui.show(inspector_preview);
                                    inspector_preview_id = Some(result.id.clone());
                                }
                                if state.viewer_photo(&store).map(|photo| &photo.id)
                                    == Some(&result.id)
                                {
                                    viewer_error = Some(reason);
                                    viewer_dirty = true;
                                }
                            }
                            ThumbOutcome::Cancelled => {}
                        }
                    }
                }
                Action::Search(text) => {
                    dirty |= state.apply(&store, ShellCommand::SetSearch(text)).dirty;
                    sync_controls = true;
                }
            }
        }

        if sync_controls {
            let _ = ui.set_selected_index(filter_combo, shell::filter_index(state.model.filter));
            let _ = ui.set_selected_index(sort_combo, shell::sort_index(state.model.sort));
            let _ = ui.set_checked(descending, state.model.sort_descending);
            let _ = ui.set_selected_index(
                interval_combo,
                shell::interval_index(state.slideshow_interval),
            );
            let _ = ui.set_checked(loop_check, state.slideshow_loop);
            if state.model.search.is_empty() {
                let _ = ui.set_text(search, "");
            }
        }

        // Slideshow timing (PG-113): the UI loop polls a deadline; prompt
        // background wake-ups on GTK/Cocoa depend on B-199, so the bounded
        // polling fallback documented in the PRD stays in place.
        if state.slideshow_playing() {
            let now = Instant::now();
            let due = match slideshow_deadline {
                Some(deadline) => now >= deadline,
                None => true,
            };
            if due {
                match state.tick_slideshow(&store) {
                    SlideTick::Advanced(_) | SlideTick::Ended => {
                        viewer_dirty = true;
                        shell_dirty = true;
                    }
                    SlideTick::Idle => {}
                }
                slideshow_deadline =
                    Some(now + Duration::from_secs(u64::from(state.slideshow_interval())));
            }
        } else {
            slideshow_deadline = None;
        }

        let mut unsupported_fit = false;
        if dirty || viewer_dirty {
            unsupported_fit = render_viewer(
                &mut ui,
                &state,
                &store,
                &viewer_pane_ids,
                &mut viewed_photo,
                &mut viewer_error,
            );
            if unsupported_fit {
                state.toggle_viewer_fit();
                notice = Some("1:1 is not supported on this backend; showing fit".to_owned());
            }
        }
        // A resize, or the grid/viewer swap, changes the space the grid and
        // the viewer image get (B-810).
        if (relayout_pending || viewer_dirty)
            && relayout(
                &mut ui,
                window,
                window_size,
                content_row,
                gallery_split_ratio,
                inspector,
                grid,
                &mut tile_grid,
                inspector_preview,
                &mut inspector_preview_size,
                viewer_pane,
                viewer_image,
                &mut state,
                &store,
            )
        {
            tile_ids = vec![None; tile_grid.active.len()];
            dirty = true;
        }
        if dirty {
            render_grid(
                &mut ui,
                &state,
                &store,
                &tile_grid.active,
                &mut tile_ids,
                &cache,
                &pool,
                generation,
                &unreadable,
            );
        }
        if dirty || inspector_dirty || viewer_dirty {
            render_inspector(
                &mut ui,
                &state,
                &store,
                inspector_preview,
                &mut inspector_preview_id,
                selected_name,
                selected_path,
                selected_meta,
                selected_stars,
                favorite_check,
                &counts_labels,
                &cache,
                &pool,
                generation,
                &unreadable,
            );
        }
        if dirty || shell_dirty || viewer_dirty || unsupported_fit {
            refresh_shell(
                &mut ui,
                &state,
                &store,
                notice.as_deref(),
                window,
                status,
                page_label,
            );
        }
        // Tiles and the preview appear (`show`) once their thumbnails land;
        // a hidden widget is laid out at 0 x 0, so run an incremental pass to
        // hand the revealed widgets their fitted size again (B-810).
        if dirty || reveal_pending || inspector_dirty || viewer_dirty || relayout_pending {
            let _ = ui.compute_layout(window, window_size.0 as f32, window_size.1 as f32);
        }
    }

    pool.cancel_all();
    pool.shutdown();

    // Persist ratings/settings on exit.
    store.last_folder = state.root.as_ref().map(|root| root.display().to_string());
    store.settings.sort = shell::SORT_LABELS[shell::sort_index(state.model.sort)].to_lowercase();
    store.settings.sort_descending = state.model.sort_descending;
    store.settings.slide_interval_secs = state.slideshow_interval;
    store.settings.loop_slideshow = state.slideshow_loop;
    let _ = store.save_to(&store_path);
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
