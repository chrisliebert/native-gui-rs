//! Native photo gallery shell (PG-112, backlog B-240).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The shell is deliberately thin: menus, toolbar, sidebar
//! collections, search/filter/sort controls, the page list, and the status
//! bar forward every intent through `photo_gallery::shell` (the
//! backend-agnostic command layer), which owns the model mutations and the
//! chrome text. The paged thumbnail grid and the inspector land with B-315.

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
        Backend, ContainerDirection, FileChooserMode, Ui, UiEvent, WidgetId, WidgetKind,
    };
    use photo_gallery::library::{PhotoSource, RealPhotoSource, ScanOutcome};
    use photo_gallery::ratings::{RatingsStore, StoreLoad};
    use photo_gallery::shell::{self, ShellCommand, ShellState};
    use photo_gallery::state::{RatingLookup, SortKey};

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
        SelectRow(usize),
        Search(String),
        About,
    }

    /// Re-renders the chrome text and page rows from the shell state.
    fn refresh_shell<B: Backend>(
        ui: &mut Ui<B>,
        state: &ShellState,
        ratings: &dyn RatingLookup,
        notice: Option<&str>,
        window: WidgetId,
        page_list: WidgetId,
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
        let _ = ui.set_data_list_items(page_list, &state.page_names(ratings));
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
    let page_list = ui
        .create(WidgetKind::DataList, None)
        .expect("create page list");
    let status = ui
        .create(WidgetKind::Label, Some("Ready"))
        .expect("create status");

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
    ui.attach(split, right).expect("attach right");
    ui.attach(left, places_list).expect("attach places");
    ui.attach(left, collections).expect("attach collections");
    ui.attach(right, toolbar).expect("attach toolbar");
    ui.attach(right, controls).expect("attach controls");
    ui.attach(right, page_list).expect("attach page list");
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
        page_list,
        status,
        page_label,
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
                    } else if widget_id == page_list {
                        if let Some(index) = index {
                            actions.push(Action::SelectRow(index));
                        }
                    }
                }
                UiEvent::Toggled { widget_id, checked } => {
                    if widget_id == descending {
                        actions.push(Action::SetDescending(checked));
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
                    }
                    dirty = true;
                    sync_controls = true;
                }
                Action::Rescan => {
                    notice = None;
                    let effects = state.apply(&store, ShellCommand::Rescan);
                    if let Some(root_path) = effects.scan {
                        notice = scan_folder(&mut ui, &mut state, &root_path);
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
                Action::SelectRow(row) => {
                    dirty |= state.apply(&store, ShellCommand::SelectPageRow(row)).dirty;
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
        if dirty {
            refresh_shell(
                &mut ui,
                &state,
                &store,
                notice.as_deref(),
                window,
                page_list,
                status,
                page_label,
            );
        }
    }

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
