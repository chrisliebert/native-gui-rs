//! Native photo gallery shell (PG-112, backlog B-240).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The shell is deliberately thin: menus, toolbar, sidebar
//! collections, search/filter/sort controls, the page list, and the status
//! bar forward every intent through `photo_gallery::shell` (the
//! backend-agnostic command layer), which owns the model mutations and the
//! chrome text. The paged thumbnail grid landed with B-315 and the inspector
//! pane (preview, metadata, rating/favorite controls, filter counts) with
//! B-316.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/photo_gallery/mod.rs"]
mod photo_gallery;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use native_gui_rs::{
        Backend, Color, ContainerDirection, FileChooserMode, ImageFit, TaskEvent, Ui, UiEvent,
        WidgetId, WidgetKind,
    };
    use photo_gallery::library::{PhotoId, PhotoSource, RealPhotoSource, ScanOutcome};
    use photo_gallery::ratings::{RatingsStore, StoreLoad};
    use photo_gallery::shell::{self, ShellCommand, ShellState};
    use photo_gallery::state::{RatingLookup, SortKey};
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
        DrainThumbnails,
        Search(String),
        About,
    }

    /// Tile colors: every tile gets the neutral cell color and the selection
    /// the accent color (there is no border API, so selection is a
    /// background change).
    const CELL_COLOR: Color = Color::rgb(0x20, 0x24, 0x2A);
    const SELECTED_COLOR: Color = Color::rgb(0x3D, 0x6E, 0xA5);
    /// Inspector preview letterbox while no thumbnail is available.
    const PREVIEW_COLOR: Color = Color::rgb(0x14, 0x17, 0x1C);

    /// Re-renders the chrome text from the shell state.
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

    /// Renders the current page into the fixed tile grid: binds ids, applies
    /// the fit and selection colors, shows cached thumbnails, and queues the
    /// rest for the pool.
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
                let _ = ui.hide(tile);
            }
            match cache.lookup(photo) {
                Some(path) => {
                    let _ = ui.set_image_source(tile, &path.display().to_string());
                    let _ = ui.show(tile);
                }
                None => {
                    let _ = pool.submit(photo, generation);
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
        counts_label: WidgetId,
        cache: &ThumbnailCache,
        pool: &ThumbnailPool,
        generation: u64,
    ) {
        let _ = ui.set_text(counts_label, &state.filter_counts_summary(ratings));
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
        let _ = ui.set_text(meta_label, &format!("{} · {}", info.size, info.modified));
        let _ = ui.set_text(stars_label, &format!("{}  {}/5", info.stars, info.rating));
        let _ = ui.set_checked(favorite_check, info.favorite);

        let Some(photo) = state.model.selected() else {
            return;
        };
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
    let split = ui
        .create(WidgetKind::SplitPane, None)
        .expect("create split");
    let left = ui
        .create(WidgetKind::Container, None)
        .expect("create left column");
    ui.set_container_direction(left, ContainerDirection::Vertical)
        .expect("left direction");
    let places_list = ui
        .create(WidgetKind::DataList, None)
        .expect("create places");
    let collections = ui
        .create(WidgetKind::TreeView, None)
        .expect("create collections tree");
    let right = ui
        .create(WidgetKind::Container, None)
        .expect("create right column");
    ui.set_container_direction(right, ContainerDirection::Vertical)
        .expect("right direction");
    let content_row = ui
        .create(WidgetKind::Container, None)
        .expect("create content row");
    ui.set_container_direction(content_row, ContainerDirection::Horizontal)
        .expect("content row direction");
    let inspector = ui
        .create(WidgetKind::Container, None)
        .expect("create inspector");
    ui.set_container_direction(inspector, ContainerDirection::Vertical)
        .expect("inspector direction");
    let toolbar = ui
        .create(WidgetKind::Container, None)
        .expect("create toolbar");
    ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
        .expect("toolbar direction");
    let controls = ui
        .create(WidgetKind::Container, None)
        .expect("create controls row");
    ui.set_container_direction(controls, ContainerDirection::Horizontal)
        .expect("controls direction");
    let grid = ui.create(WidgetKind::Container, None).expect("create grid");
    ui.set_container_direction(grid, ContainerDirection::Vertical)
        .expect("grid direction");
    ui.set_container_scroll(grid, false, true)
        .expect("grid scrolls vertically");
    let mut tiles: Vec<WidgetId> = Vec::with_capacity(shell::DEFAULT_TILES_PER_PAGE);
    for _ in 0..shell::GRID_ROWS {
        let row = ui
            .create(WidgetKind::Container, None)
            .expect("create tile row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("tile row direction");
        ui.attach(grid, row).expect("attach tile row");
        for _ in 0..shell::GRID_COLUMNS {
            let tile = ui.create(WidgetKind::Image, None).expect("create tile");
            ui.set_size(tile, 160, 120).expect("tile size");
            ui.set_focusable(tile, true).expect("tiles opt into focus");
            ui.attach(row, tile).expect("attach tile");
            ui.hide(tile).expect("tiles start hidden");
            tiles.push(tile);
        }
    }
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
    ui.set_size(inspector_preview, 320, 240)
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
    let rating_row = ui
        .create(WidgetKind::Container, None)
        .expect("create rating row");
    ui.set_container_direction(rating_row, ContainerDirection::Horizontal)
        .expect("rating row direction");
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
            ui.attach(rating_row, button).expect("attach rate button");
            button
        })
        .collect();
    let clear_rating = ui
        .create(WidgetKind::Button, Some("Clear"))
        .expect("create clear rating");
    ui.set_accessible_name(clear_rating, "Clear rating")
        .expect("clear rating name");
    let favorite_check = ui
        .create(WidgetKind::Checkbox, Some("Favorite"))
        .expect("create favorite");
    ui.set_accessible_name(favorite_check, "Favorite")
        .expect("favorite name");
    let counts_label = ui
        .create(WidgetKind::Label, Some(""))
        .expect("create filter counts");
    ui.set_accessible_name(counts_label, "Filter counts")
        .expect("counts name");

    let open_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open Folder…"))
        .expect("create open chooser");
    ui.set_file_chooser_mode(open_chooser, FileChooserMode::PickFolder)
        .expect("folder picker");
    let rescan_btn = ui
        .create(WidgetKind::Button, Some("Rescan"))
        .expect("create rescan");
    let prev_btn = ui
        .create(WidgetKind::Button, Some("<"))
        .expect("create prev page");
    let next_btn = ui
        .create(WidgetKind::Button, Some(">"))
        .expect("create next page");
    let page_label = ui
        .create(WidgetKind::Label, Some("Page 1 / 1"))
        .expect("create page label");
    let search = ui
        .create(WidgetKind::TextInput, None)
        .expect("create search");
    let filter_combo = ui
        .create(WidgetKind::ComboBox, Some(&shell::filter_combo_label()))
        .expect("create filter combo");
    let sort_combo = ui
        .create(WidgetKind::ComboBox, Some(&shell::sort_combo_label()))
        .expect("create sort combo");
    let descending = ui
        .create(WidgetKind::Checkbox, Some("Descending"))
        .expect("create descending");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, split).expect("attach split");
    ui.attach(root, status).expect("attach status");
    ui.attach(split, left).expect("attach left");
    ui.attach(split, content_row).expect("attach content row");
    ui.attach(content_row, right).expect("attach right column");
    ui.attach(content_row, inspector).expect("attach inspector");
    ui.attach(left, places_list).expect("attach places");
    ui.attach(left, collections).expect("attach collections");
    ui.attach(right, toolbar).expect("attach toolbar");
    ui.attach(right, controls).expect("attach controls");
    ui.attach(right, grid).expect("attach grid");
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
    ui.attach(inspector, rating_row).expect("attach rating row");
    ui.attach(rating_row, clear_rating)
        .expect("attach clear rating");
    ui.attach(inspector, favorite_check)
        .expect("attach favorite");
    ui.attach(inspector, counts_label).expect("attach counts");
    ui.attach(toolbar, open_chooser).expect("attach chooser");
    ui.attach(toolbar, rescan_btn).expect("attach rescan");
    ui.attach(toolbar, prev_btn).expect("attach prev");
    ui.attach(toolbar, next_btn).expect("attach next");
    ui.attach(toolbar, page_label).expect("attach page label");
    ui.attach(controls, search).expect("attach search");
    ui.attach(controls, filter_combo).expect("attach filter");
    ui.attach(controls, sort_combo).expect("attach sort");
    ui.attach(controls, descending).expect("attach descending");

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
    ui.set_size(window, 1100, 700).expect("set size");

    // --- Persistence + initial state ------------------------------------
    let store_path = ui
        .app_data_dir()
        .map(|dir| {
            dir.join("native-gui-rs")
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
    let mut tile_ids: Vec<Option<PhotoId>> = vec![None; tiles.len()];
    let mut inspector_preview_id: Option<PhotoId> = None;

    let places = shell::places();
    let _ = ui.set_data_list_items(
        places_list,
        &places
            .iter()
            .map(|place| place.name.to_owned())
            .collect::<Vec<_>>(),
    );
    let _ = ui.set_tree_items(collections, &shell::collection_items());

    let mut state = ShellState::new(shell::DEFAULT_TILES_PER_PAGE);
    state.model.sort = match store.settings.sort.as_str() {
        "modified" => SortKey::Modified,
        "size" => SortKey::Size,
        "rating" => SortKey::Rating,
        _ => SortKey::Name,
    };
    state.model.sort_descending = store.settings.sort_descending;
    let _ = ui.set_selected_index(filter_combo, shell::filter_index(state.model.filter));
    let _ = ui.set_selected_index(sort_combo, shell::sort_index(state.model.sort));
    let _ = ui.set_checked(descending, state.model.sort_descending);

    let initial_root: Option<PathBuf> = store
        .last_folder
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .or_else(|| dirs::picture_dir().filter(|path| path.is_dir()))
        .or_else(|| dirs::home_dir().filter(|path| path.is_dir()));
    if let Some(root_path) = initial_root {
        let scan_notice = scan_folder(&mut ui, &mut state, &root_path);
        state.root = Some(root_path);
        notice = scan_notice.or(notice);
    }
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
        &tiles,
        &mut tile_ids,
        &cache,
        &pool,
        generation,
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
        counts_label,
        &cache,
        &pool,
        generation,
    );

    // --- Event loop -----------------------------------------------------
    let should_exit = Rc::new(std::cell::Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || should_exit_close.set(true))
        .expect("register close callback");

    let pending: Rc<RefCell<Vec<Action>>> = Rc::new(RefCell::new(Vec::new()));
    ui.show(window).expect("show window");

    while !should_exit.get() {
        let pending_loop = Rc::clone(&pending);
        let places_snapshot = places.clone();
        let tiles_snapshot = tiles.clone();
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
                    }
                }
                UiEvent::Toggled { widget_id, checked } => {
                    if widget_id == descending {
                        actions.push(Action::SetDescending(checked));
                    } else if widget_id == favorite_check {
                        actions.push(Action::SetFavorite(checked));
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
                UiEvent::Task(TaskEvent::Progress { task, .. }) if task == thumb_signal => {
                    actions.push(Action::DrainThumbnails);
                }
                UiEvent::WindowClosed { widget_id } => {
                    if widget_id == window {
                        should_exit.set(true);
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
        let mut sync_controls = false;
        for action in actions {
            match action {
                Action::OpenRequested => {
                    let _ = ui.activate(open_chooser);
                }
                Action::About => {
                    notice = Some(
                        "native-gui-rs photo gallery (PG-110..PG-112); headless walkthrough: mock_photo_gallery"
                            .to_owned(),
                    );
                    dirty = true;
                }
                Action::ChooserPicked(path) => {
                    notice = None;
                    let effects = state.apply(&store, ShellCommand::OpenFolder(path));
                    if let Some(root_path) = effects.scan {
                        notice = scan_folder(&mut ui, &mut state, &root_path);
                        generation += 1;
                        pool.set_generation(generation);
                    }
                    dirty = true;
                    sync_controls = true;
                }
                Action::Rescan => {
                    notice = None;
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
                    for result in pool.fresh_results() {
                        if let ThumbOutcome::Ready(path) = result.outcome {
                            if let Some(index) = tile_ids
                                .iter()
                                .position(|id| id.as_ref() == Some(&result.id))
                            {
                                let _ =
                                    ui.set_image_source(tiles[index], &path.display().to_string());
                                let _ = ui.show(tiles[index]);
                            }
                            if state.model.selection.as_ref() == Some(&result.id) {
                                let _ = ui.set_image_source(
                                    inspector_preview,
                                    &path.display().to_string(),
                                );
                                let _ = ui.show(inspector_preview);
                                inspector_preview_id = Some(result.id.clone());
                            }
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
            if state.model.search.is_empty() {
                let _ = ui.set_text(search, "");
            }
        }
        if dirty || shell_dirty {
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
        if dirty {
            render_grid(
                &mut ui,
                &state,
                &store,
                &tiles,
                &mut tile_ids,
                &cache,
                &pool,
                generation,
            );
        }
        if dirty || inspector_dirty {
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
                counts_label,
                &cache,
                &pool,
                generation,
            );
        }
    }

    pool.cancel_all();
    pool.shutdown();

    // Persist ratings/settings on exit.
    store.last_folder = state.root.as_ref().map(|root| root.display().to_string());
    store.settings.sort = shell::SORT_LABELS[shell::sort_index(state.model.sort)].to_lowercase();
    store.settings.sort_descending = state.model.sort_descending;
    let _ = store.save_to(&store_path);
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires Linux with --features gtk-backend or Windows with --features windows-backend"
    );
}
