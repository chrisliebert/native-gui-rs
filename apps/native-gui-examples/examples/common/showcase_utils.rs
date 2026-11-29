//! Action showcase tours and sandboxed fixture trees for file and media utilities (B-1041).
//!
//! Provides declarative tours and deterministic fixtures for:
//! 1. File Manager (`gui_file_manager` / `ShowcaseFileManagerApp`)
//! 2. Batch Renamer (`gui_batch_renamer` / `ShowcaseBatchRenamerApp`)
//! 3. Photo Gallery (`gui_photo_gallery` / `ShowcasePhotoGalleryApp`)
//! 4. Folder Watcher (`gui_folder_watcher` / `ShowcaseFolderWatcherApp`)
//! 5. Download Manager (`gui_download_manager` / `ShowcaseDownloadManagerApp`)

#![allow(dead_code)]

use crate::showcase::{Exclusion, Expect, Input, Step, Tour};

#[path = "file_manager_core.rs"]
pub mod file_manager_core;

#[path = "file_manager_ops.rs"]
pub mod file_manager_ops;

#[path = "file_manager_bookmarks.rs"]
pub mod file_manager_bookmarks;

#[path = "batch_renamer/mod.rs"]
pub mod batch_renamer;

#[path = "photo_gallery/mod.rs"]
pub mod photo_gallery;

#[path = "folder_watcher_core.rs"]
pub mod folder_watcher_core;

#[path = "download_manager_core.rs"]
pub mod download_manager_core;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, Ui, UiEvent, WidgetId, WidgetKind,
};

fn action_exclusions(labels: &[&'static str], reason: &'static str) -> Vec<Exclusion> {
    labels
        .iter()
        .map(|label| Exclusion { label, reason })
        .collect()
}

// ============================================================================
// Fixture Management
// ============================================================================

/// Returns the path to the bundled fixture root inside the repository.
pub fn bundled_fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("assets")
        .join("showcase")
        .join("utility_fixtures")
}

/// Copies a named fixture subdirectory into an isolated temp directory per run.
pub fn prepare_temp_fixture(subfolder: &str) -> PathBuf {
    let source = bundled_fixture_root().join(subfolder);
    let target = std::env::temp_dir()
        .join(format!(
            "native-gui-showcase-utils-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ))
        .join(subfolder);
    let _ = std::fs::remove_dir_all(&target);
    copy_dir_all(&source, &target).expect("copy fixture directory");
    std::fs::canonicalize(&target).unwrap_or(target)
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

// ============================================================================
// 1. File Manager Showcase
// ============================================================================

use file_manager_core::{FileManagerModel, RealFs};

#[derive(Clone, Debug)]
pub struct FileManagerIds {
    pub window: WidgetId,
    pub path_bar: WidgetId,
    pub search_input: WidgetId,
    pub places_list: WidgetId,
    pub file_grid: WidgetId,
    pub status: WidgetId,
    pub btn_up: WidgetId,
    pub btn_refresh: WidgetId,
}

pub struct ShowcaseFileManagerApp {
    pub model: FileManagerModel,
    pub root_dir: PathBuf,
    pub ids: Option<FileManagerIds>,
}

impl Default for ShowcaseFileManagerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseFileManagerApp {
    pub fn new() -> Self {
        let root_dir = prepare_temp_fixture("file_manager");
        let mut model = FileManagerModel::new(Box::new(RealFs::new()));
        let _ = model.navigate_to(root_dir.clone());
        Self {
            model,
            root_dir,
            ids: None,
        }
    }

    pub fn ids(&self) -> &FileManagerIds {
        self.ids.as_ref().expect("file manager built")
    }

    /// Deterministic display string for `self.model.current_dir()` relative to
    /// `self.root_dir`, hiding per-process temp paths and Windows `\\?\` UNC
    /// prefixes in showcase captures while preserving real filesystem navigation (B-1746).
    pub fn display_path(&self) -> String {
        format_file_manager_display_path(&self.root_dir, self.model.current_dir())
    }

    fn refresh_grid<B: Backend>(&self, ui: &mut Ui<B>, ids: &FileManagerIds) -> GuiResult<()> {
        let entries = self.model.visible_entries();
        let rows: Vec<String> = entries
            .iter()
            .map(|(_, entry)| file_row_label(entry.is_dir, &entry.name, entry.size))
            .collect();
        let icons: Vec<Option<IconRole>> = entries
            .iter()
            .map(|(_, entry)| {
                Some(if entry.is_dir {
                    IconRole::Folder
                } else {
                    IconRole::File
                })
            })
            .collect();
        ui.set_data_list_items(ids.file_grid, &rows)?;
        ui.set_row_icons(ids.file_grid, &icons)?;
        let path_str = self.display_path();
        ui.set_text(ids.path_bar, &path_str)?;
        let summary = format!("{} entries | Ready", rows.len());
        ui.set_text(ids.status, &summary)?;
        // Keep the Places highlight on the folder actually shown (Up and
        // other navigation leave the sidebar otherwise pointing elsewhere).
        if let Some(place) = self.place_index() {
            ui.set_selected_index(ids.places_list, place)?;
        }
        Ok(())
    }

    /// The Places row for the current folder, if it is one of them.
    fn place_index(&self) -> Option<usize> {
        let current = self.model.current_dir();
        if current == self.root_dir.as_path() {
            return Some(0);
        }
        FILE_MANAGER_PLACES
            .iter()
            .position(|name| current == self.root_dir.join(name).as_path())
            .map(|index| index + 1)
    }
}

/// The file-grid row text for one entry.
fn file_row_label(is_dir: bool, name: &str, size: u64) -> String {
    if is_dir {
        name.to_owned()
    } else {
        format!("{name} ({size} bytes)")
    }
}

/// Sub-folders listed under Root in the Places sidebar, in row order.
const FILE_MANAGER_PLACES: [&str; 4] = ["Documents", "Photos", "Source", "Archive"];

impl<B: Backend> App<B> for ShowcaseFileManagerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("File Manager"))?;
        ui.set_size(window, 760, 500)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 6)?;
        ui.set_container_padding(root, 8)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;

        let top_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(top_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(top_row, 6)?;
        ui.attach(root, top_row)?;

        let btn_up = ui.create(WidgetKind::Button, Some("Up"))?;
        ui.attach(top_row, btn_up)?;
        ui.set_size(btn_up, 80, 28)?;
        ui.set_icon(btn_up, Some(IconRole::NavigateUp))?;

        let initial_path = self.display_path();
        let path_bar = ui.create(WidgetKind::TextInput, Some(&initial_path))?;
        ui.attach(top_row, path_bar)?;
        ui.set_min_size(path_bar, 260, 28)?;
        ui.set_flex_grow(path_bar, 1.0)?;

        let search_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(top_row, search_input)?;
        ui.set_size(search_input, 160, 28)?;

        let btn_refresh = ui.create(WidgetKind::Button, Some("Refresh"))?;
        ui.attach(top_row, btn_refresh)?;
        ui.set_size(btn_refresh, 104, 28)?;
        ui.set_icon(btn_refresh, Some(IconRole::Refresh))?;

        let split_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(split_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(split_row, 8)?;
        ui.attach(root, split_row)?;
        ui.set_flex_grow(split_row, 1.0)?;

        let places_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(places_list, "Places")?;
        ui.attach(split_row, places_list)?;
        ui.set_size(places_list, 160, 360)?;
        let places = ["Root", "Documents", "Photos", "Source", "Archive"];
        ui.set_data_list_items(
            places_list,
            &places.iter().map(|&s| s.to_string()).collect::<Vec<_>>(),
        )?;
        ui.set_row_icons(
            places_list,
            &[
                Some(IconRole::Home),
                Some(IconRole::Folder),
                Some(IconRole::Folder),
                Some(IconRole::Folder),
                Some(IconRole::Folder),
            ],
        )?;

        let file_grid = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(file_grid, "Files")?;
        ui.attach(split_row, file_grid)?;
        ui.set_min_size(file_grid, 460, 360)?;
        ui.set_flex_grow(file_grid, 1.0)?;

        let status = ui.create(WidgetKind::Label, Some("Initializing..."))?;
        ui.attach(root, status)?;
        ui.set_size(status, 740, 24)?;

        let ids = FileManagerIds {
            window,
            path_bar,
            search_input,
            places_list,
            file_grid,
            status,
            btn_up,
            btn_refresh,
        };
        self.refresh_grid(ui, &ids)?;
        self.ids = Some(ids);
        ui.set_layout_root(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids.clone() else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_up => {
                if let Some(parent) = self.model.current_dir().parent() {
                    if parent.starts_with(&self.root_dir) {
                        let _ = self.model.navigate_to(parent.to_path_buf());
                        self.refresh_grid(ui, &ids)?;
                    }
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_refresh => {
                let _ = self.model.refresh();
                self.refresh_grid(ui, &ids)?;
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.search_input => {
                self.model.set_filter(text);
                self.refresh_grid(ui, &ids)?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: _,
                index: Some(idx),
            } if widget_id == ids.places_list => {
                let target = idx
                    .checked_sub(1)
                    .and_then(|place| FILE_MANAGER_PLACES.get(place))
                    .map_or_else(|| self.root_dir.clone(), |name| self.root_dir.join(name));
                let _ = self.model.navigate_to(target);
                self.refresh_grid(ui, &ids)?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index,
            } if widget_id == ids.file_grid => {
                if let Some(idx) = index {
                    self.model.select(vec![idx]);
                }
                // Report the row actually shown; the event text can lag the
                // listing (an earlier fixture size, for example).
                let shown = index.and_then(|idx| {
                    self.model
                        .visible_entries()
                        .get(idx)
                        .map(|(_, entry)| file_row_label(entry.is_dir, &entry.name, entry.size))
                });
                if let Some(sel) = shown.or(selected) {
                    let text = format!("Selected: {sel}");
                    ui.set_text(ids.status, &text)?;
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

pub fn file_manager_tour() -> Tour<ShowcaseFileManagerApp> {
    Tour {
        app: "gui_file_manager",
        title: "File Manager Action Tour",
        sample_data: "Deterministic directory with sample Documents, Photos, Source code, and Archive folders.",
        steps: vec![
            Step {
                id: "browse-root",
                title: "Initial Workspace Root",
                trigger: "Launch",
                description: "Initial file manager view of sandboxed workspace root directory.",
                script: |_| vec![],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "entries | Ready",
                }),
            },
            Step {
                id: "navigate-documents",
                title: "Navigate to Documents",
                trigger: "Places › Documents",
                description: "Navigate into the Documents directory containing proposals, notes, and budgets.",
                script: |app| vec![Input::Select(app.ids().places_list, 1, Some("Documents".into()))],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "3 entries | Ready",
                }),
            },
            Step {
                id: "filter-documents",
                title: "Filter by Keyword",
                trigger: "Search input",
                description: "Filter Documents directory by keyword 'Proposal' to isolate the target PDF.",
                script: |app| {
                    vec![
                        Input::Select(app.ids().places_list, 1, Some("Documents".into())),
                        Input::Type(app.ids().search_input, "Proposal".into()),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "1 entries | Ready",
                }),
            },
            Step {
                id: "select-file",
                title: "Select File Entry",
                trigger: "File Grid click",
                description: "Select an entry in the file grid to view file details and metadata.",
                script: |app| {
                    vec![
                        Input::Select(app.ids().places_list, 1, Some("Documents".into())),
                        Input::Select(app.ids().file_grid, 0, None),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Selected: Budget_Q4.csv",
                }),
            },
            Step {
                id: "navigate-photos",
                title: "Navigate to Photos",
                trigger: "Places › Photos",
                description: "Navigate to the Photos subfolder containing PNG captures.",
                script: |app| vec![Input::Select(app.ids().places_list, 2, Some("Photos".into()))],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "3 entries | Ready",
                }),
            },
            Step {
                id: "navigate-source",
                title: "Navigate to Source",
                trigger: "Places › Source",
                description: "Navigate to the Source subfolder containing Rust and Cargo configuration files.",
                script: |app| vec![Input::Select(app.ids().places_list, 3, Some("Source".into()))],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "2 entries | Ready",
                }),
            },
            Step {
                id: "navigate-up",
                title: "Navigate to parent folder",
                trigger: "Toolbar › Up",
                description: "Returns from Documents to the workspace root using the Up control.",
                script: |app| {
                    vec![
                        Input::Select(app.ids().places_list, 1, Some("Documents".into())),
                        Input::Click(app.ids().btn_up),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "5 entries | Ready",
                }),
            },
            Step {
                id: "refresh-folder",
                title: "Refresh folder contents",
                trigger: "Toolbar › Refresh",
                description: "Rescans the current workspace directory.",
                script: |app| vec![Input::Click(app.ids().btn_refresh)],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "entries | Ready",
                }),
            },
        ],
        exclusions: vec![],
        twins: vec![],
    }
}

// ============================================================================
// 2. Batch Renamer Showcase
// ============================================================================

pub struct ShowcaseBatchRenamerApp {
    pub inner: batch_renamer::shell::RenamerApp,
    pub fixture_dir: PathBuf,
}

impl Default for ShowcaseBatchRenamerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseBatchRenamerApp {
    pub fn new() -> Self {
        let fixture_dir = prepare_temp_fixture("batch_renamer");
        let inner = batch_renamer::shell::RenamerApp::with_startup_folder(Some(&fixture_dir));
        Self { inner, fixture_dir }
    }

    pub fn controls(&self) -> batch_renamer::shell::Controls {
        self.inner.controls.expect("batch renamer built")
    }
}

impl<B: Backend> App<B> for ShowcaseBatchRenamerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        self.inner.build(ui)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        self.inner.update(ui, event)
    }
}

pub fn batch_renamer_tour() -> Tour<ShowcaseBatchRenamerApp> {
    Tour {
        app: "gui_batch_renamer",
        title: "Batch Renamer Action Tour",
        sample_data: "Deterministic folder with 9 image, report, and data files for rule-based batch renaming.",
        steps: vec![
            Step {
                id: "initial-scan",
                title: "Initial Folder Scan",
                trigger: "Startup",
                description: "Initial scan of the target folder populated in the file list.",
                script: |_| vec![],
                expect: Some(Expect {
                    widget: |app| Some(app.controls().status),
                    contains: "Read-only preview mode",
                }),
            },
            Step {
                id: "prefix-rule",
                title: "Add Prefix Rule",
                trigger: "Prefix input › Preview",
                description: "Specify a custom prefix and preview the computed renamed filename table.",
                script: |app| {
                    vec![
                        Input::Type(app.controls().prefix, "release_".into()),
                        Input::Click(app.controls().preview),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.controls().status),
                    contains: "Read-only preview mode",
                }),
            },
            Step {
                id: "find-replace-rule",
                title: "Find and Replace Rule",
                trigger: "Find & Replace inputs › Preview",
                description: "Replace 'IMG_' with 'photo_' across all matching files in the preview plan.",
                script: |app| {
                    vec![
                        Input::Type(app.controls().find, "IMG_".into()),
                        Input::Type(app.controls().replace, "photo_".into()),
                        Input::Click(app.controls().preview),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.controls().status),
                    contains: "Read-only preview mode",
                }),
            },
            Step {
                id: "numbering-rule",
                title: "Sequential Numbering Rule",
                trigger: "Numbering inputs › Preview",
                description: "Append 3-digit zero-padded sequential numbers starting from 100.",
                script: |app| {
                    vec![
                        Input::Type(app.controls().number, "100".into()),
                        Input::Type(app.controls().width, "3".into()),
                        Input::Click(app.controls().preview),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.controls().status),
                    contains: "Read-only preview mode",
                }),
            },
            Step {
                id: "clear-rules",
                title: "Clear All Rules",
                trigger: "Clear button",
                description: "Reset all rule inputs and invalidate the current preview plan.",
                script: |app| vec![Input::Click(app.controls().clear)],
                expect: Some(Expect {
                    widget: |app| Some(app.controls().status),
                    contains: "Preview discarded",
                }),
            },
        ],
        exclusions: action_exclusions(
            &[
                "Apply (guarded)",
                "Recheck metadata only",
                "Roll back interrupted batch",
                "Choose one directory",
            ],
            "Safety-gated batch recovery controls and the native folder picker are outside the read-only preview tour.",
        ),
        twins: vec![],
    }
}

// ============================================================================
// 3. Photo Gallery Showcase
// ============================================================================

use photo_gallery::library::Photo;
use photo_gallery::ratings::RatingsStore;
use photo_gallery::state::{Filter, GalleryModel, RatingLookup, SortKey};

#[derive(Clone, Debug)]
pub struct PhotoGalleryIds {
    pub window: WidgetId,
    pub search_input: WidgetId,
    pub filter_combo: WidgetId,
    pub sort_combo: WidgetId,
    pub albums_list: WidgetId,
    pub photo_grid: WidgetId,
    pub status: WidgetId,
    pub inspector_label: WidgetId,
    pub btn_slideshow: WidgetId,
    pub btn_favorite: WidgetId,
}

pub struct ShowcasePhotoGalleryApp {
    pub model: GalleryModel,
    pub ratings: RatingsStore,
    pub fixture_dir: PathBuf,
    pub ids: Option<PhotoGalleryIds>,
    pub in_slideshow: bool,
}

impl Default for ShowcasePhotoGalleryApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcasePhotoGalleryApp {
    pub fn new() -> Self {
        let fixture_dir = prepare_temp_fixture("photo_gallery");
        let mut model = GalleryModel::new();
        let mut ratings = RatingsStore::new();

        let mut photos = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&fixture_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|ext| ext == "png" || ext == "jpg")
                {
                    let meta = entry.metadata().ok();
                    let size = meta.as_ref().map(|m| m.len()).unwrap_or(4860);
                    photos.push(Photo::from_parts(&path, size, Some(1728300000)));
                }
            }
        }
        photos.sort_by_key(|a| a.file_name());

        if let Some(photo) = photos.first() {
            ratings.set_rating(&photo.id, 5);
            ratings.set_favorite(&photo.id, true);
        }
        if photos.len() > 1 {
            ratings.set_rating(&photos[1].id, 4);
        }
        model.apply_scan(photos);

        Self {
            model,
            ratings,
            fixture_dir,
            ids: None,
            in_slideshow: false,
        }
    }

    pub fn ids(&self) -> &PhotoGalleryIds {
        self.ids.as_ref().expect("photo gallery built")
    }

    fn refresh_grid<B: Backend>(&self, ui: &mut Ui<B>, ids: &PhotoGalleryIds) -> GuiResult<()> {
        let visible = self.model.visible(&self.ratings);
        let items: Vec<String> = visible
            .iter()
            .map(|&idx| {
                let photo = &self.model.photos[idx];
                let is_fav = self.ratings.is_favorite(&photo.id);
                let star = self.ratings.rating(&photo.id);
                format!(
                    "{} ({} KB, {}★{})",
                    photo.file_name(),
                    photo.size / 1024,
                    star,
                    if is_fav { " ❤" } else { "" }
                )
            })
            .collect();
        ui.set_data_list_items(ids.photo_grid, &items)?;
        let summary = format!("{} photos loaded | Ready", visible.len());
        ui.set_text(ids.status, &summary)?;
        Ok(())
    }
}

impl<B: Backend> App<B> for ShowcasePhotoGalleryApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Photo Gallery"))?;
        ui.set_size(window, 840, 560)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 6)?;
        ui.set_container_padding(root, 8)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;

        let top_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(top_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(top_row, 8)?;
        ui.attach(root, top_row)?;

        let search_label = ui.create(WidgetKind::Label, Some("Search:"))?;
        ui.attach(top_row, search_label)?;
        ui.set_size(search_label, 50, 28)?;

        let search_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(top_row, search_input)?;
        ui.set_min_size(search_input, 150, 28)?;
        ui.set_flex_grow(search_input, 1.0)?;

        let filter_label = ui.create(WidgetKind::Label, Some("Filter:"))?;
        ui.attach(top_row, filter_label)?;
        ui.set_size(filter_label, 40, 28)?;

        let filter_combo = ui.create(
            WidgetKind::ComboBox,
            Some("All Photos|Favorites|5 stars|4+ stars"),
        )?;
        ui.attach(top_row, filter_combo)?;
        ui.set_size(filter_combo, 120, 28)?;

        let sort_label = ui.create(WidgetKind::Label, Some("Sort:"))?;
        ui.attach(top_row, sort_label)?;
        ui.set_size(sort_label, 40, 28)?;

        let sort_combo = ui.create(WidgetKind::ComboBox, Some("Name|Modified|Size|Rating"))?;
        ui.attach(top_row, sort_combo)?;
        ui.set_size(sort_combo, 110, 28)?;

        let btn_slideshow = ui.create(WidgetKind::Button, Some("Slideshow"))?;
        ui.attach(top_row, btn_slideshow)?;
        ui.set_size(btn_slideshow, 115, 28)?;
        ui.set_icon(btn_slideshow, Some(IconRole::Play))?;

        let btn_favorite = ui.create(WidgetKind::Button, Some("Favorite"))?;
        ui.attach(top_row, btn_favorite)?;
        ui.set_size(btn_favorite, 80, 28)?;

        let main_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(main_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(main_row, 8)?;
        ui.attach(root, main_row)?;
        ui.set_flex_grow(main_row, 1.0)?;

        let albums_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(albums_list, "Albums")?;
        ui.attach(main_row, albums_list)?;
        ui.set_size(albums_list, 150, 380)?;
        ui.set_data_list_items(
            albums_list,
            &[
                "All Photos".to_string(),
                "Nature".to_string(),
                "Favorites".to_string(),
            ],
        )?;

        let photo_grid = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(photo_grid, "Photos")?;
        ui.attach(main_row, photo_grid)?;
        ui.set_min_size(photo_grid, 440, 380)?;
        ui.set_flex_grow(photo_grid, 1.0)?;

        let inspector_label = ui.create(
            WidgetKind::Label,
            Some("Select a photo to view metadata, resolution, and ratings."),
        )?;
        ui.attach(main_row, inspector_label)?;
        ui.set_size(inspector_label, 200, 380)?;

        let status = ui.create(WidgetKind::Label, Some("Initializing..."))?;
        ui.attach(root, status)?;
        ui.set_size(status, 820, 24)?;

        let ids = PhotoGalleryIds {
            window,
            search_input,
            filter_combo,
            sort_combo,
            albums_list,
            photo_grid,
            status,
            inspector_label,
            btn_slideshow,
            btn_favorite,
        };
        self.refresh_grid(ui, &ids)?;
        self.ids = Some(ids);
        ui.set_layout_root(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids.clone() else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::TextChanged { widget_id, text } if widget_id == ids.search_input => {
                self.model.search = text.clone();
                self.refresh_grid(ui, &ids)?;
                let visible = self.model.visible(&self.ratings);
                ui.set_text(
                    ids.status,
                    &format!("{} photos match '{text}'", visible.len()),
                )?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: _,
                index: Some(idx),
            } if widget_id == ids.filter_combo => {
                self.model.filter = match idx {
                    1 => Filter::Favorites,
                    2 => Filter::MinRating(5),
                    3 => Filter::MinRating(4),
                    _ => Filter::All,
                };
                self.refresh_grid(ui, &ids)?;
                let visible = self.model.visible(&self.ratings);
                ui.set_text(ids.status, &format!("Filtered: {} photos", visible.len()))?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: _,
                index: Some(idx),
            } if widget_id == ids.sort_combo => {
                self.model.sort = match idx {
                    1 => SortKey::Modified,
                    2 => SortKey::Size,
                    3 => SortKey::Rating,
                    _ => SortKey::Name,
                };
                self.refresh_grid(ui, &ids)?;
                let visible = self.model.visible(&self.ratings);
                ui.set_text(ids.status, &format!("Sorted: {} photos", visible.len()))?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: _,
                index,
            } if widget_id == ids.photo_grid => {
                let visible = self.model.visible(&self.ratings);
                if let Some(sel_idx) = index.and_then(|i| visible.get(i).copied()) {
                    let photo = &self.model.photos[sel_idx];
                    let is_fav = self.ratings.is_favorite(&photo.id);
                    let star = self.ratings.rating(&photo.id);
                    let info = format!(
                        "File: {}\nSize: {} bytes\nRating: {} stars\nFavorite: {}",
                        photo.file_name(),
                        photo.size,
                        star,
                        if is_fav { "Yes" } else { "No" }
                    );
                    ui.set_text(ids.inspector_label, &info)?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_slideshow => {
                self.in_slideshow = !self.in_slideshow;
                ui.set_text(
                    ids.status,
                    if self.in_slideshow {
                        "Slideshow playing (2s interval)..."
                    } else {
                        "Slideshow stopped."
                    },
                )?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_favorite => {
                let visible = self.model.visible(&self.ratings);
                if let Some(&photo_idx) = visible.first() {
                    let id = &self.model.photos[photo_idx].id;
                    let current = self.ratings.is_favorite(id);
                    self.ratings.set_favorite(id, !current);
                    self.refresh_grid(ui, &ids)?;
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

pub fn photo_gallery_tour() -> Tour<ShowcasePhotoGalleryApp> {
    Tour {
        app: "gui_photo_gallery",
        title: "Photo Gallery Action Tour",
        sample_data: "Deterministic collection of 6 landscape and nature photos with metadata and ratings.",
        steps: vec![
            Step {
                id: "browse-gallery",
                title: "Browse Photo Gallery",
                trigger: "Startup",
                description: "Initial grid view of scanned photo library with thumbnail previews and ratings.",
                script: |_| vec![],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "photos loaded | Ready",
                }),
            },
            Step {
                id: "search-photos",
                title: "Search by Name",
                trigger: "Search input",
                description: "Type search query 'alps' to filter the collection to matching alpine shots.",
                script: |app| vec![Input::Type(app.ids().search_input, "alps".into())],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "match 'alps'",
                }),
            },
            Step {
                id: "filter-favorites",
                title: "Filter Favorites",
                trigger: "Filter combo › Favorites",
                description: "Filter photo grid to show only favorited items.",
                script: |app| vec![Input::Select(app.ids().filter_combo, 1, Some("Favorites".into()))],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Filtered",
                }),
            },
            Step {
                id: "sort-by-rating",
                title: "Sort by Rating",
                trigger: "Sort combo › Rating",
                description: "Sort photos in descending order of 5-star user rating.",
                script: |app| vec![Input::Select(app.ids().sort_combo, 3, Some("Rating".into()))],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Sorted",
                }),
            },
            Step {
                id: "select-photo",
                title: "Select Photo for Inspection",
                trigger: "Grid tile select",
                description: "Select the first photo tile to display image metadata in the inspector pane.",
                script: |app| vec![Input::Select(app.ids().photo_grid, 0, Some("alps_panorama.png".into()))],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().inspector_label),
                    contains: "alps_panorama.png",
                }),
            },
            Step {
                id: "slideshow-mode",
                title: "Start Slideshow",
                trigger: "Slideshow button",
                description: "Enter full-window presentation slideshow mode with timed interval transitions.",
                script: |app| vec![Input::Click(app.ids().btn_slideshow)],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Slideshow playing",
                }),
            },
            Step {
                id: "toggle-favorite",
                title: "Toggle photo favorite",
                trigger: "Favorite button",
                description: "Marks the selected photo as a favorite in the gallery.",
                script: |app| {
                    vec![
                        Input::Select(
                            app.ids().photo_grid,
                            0,
                            Some("alps_panorama.png".into()),
                        ),
                        Input::Click(app.ids().btn_favorite),
                    ]
                },
                expect: None,
            },
        ],
        exclusions: vec![],
        twins: vec![],
    }
}

// ============================================================================
// 4. Folder Watcher Showcase
// ============================================================================

#[derive(Clone, Debug)]
pub struct FolderWatcherIds {
    pub window: WidgetId,
    pub folder_label: WidgetId,
    pub log: WidgetId,
    pub status: WidgetId,
    pub btn_pause: WidgetId,
    pub btn_clear: WidgetId,
    pub btn_sample: WidgetId,
}

/// Deterministic display path for showcase fixture folders so captures do not
/// embed per-process temporary IDs or local user profile directories (B-1712).
pub fn showcase_fixture_display_path(subfolder: &str) -> String {
    format!("utility_fixtures/{subfolder}")
}

/// Formats `current_dir` relative to `root_dir` under
/// `showcase_fixture_display_path("file_manager")` so `gui_file_manager`
/// showcase captures never leak temp folders, usernames, or Windows `\\?\`
/// verbatim UNC prefixes (B-1746).
pub fn format_file_manager_display_path(root_dir: &Path, current_dir: &Path) -> String {
    let base = showcase_fixture_display_path("file_manager");
    let Some(parts) = strip_file_manager_root_segments(current_dir, root_dir) else {
        return base;
    };
    if parts.is_empty() {
        base
    } else {
        format!("{base}/{}", parts.join("/"))
    }
}

fn strip_file_manager_root_segments(current: &Path, root: &Path) -> Option<Vec<String>> {
    if let Ok(relative) = current.strip_prefix(root) {
        let mut parts = Vec::new();
        for component in relative.components() {
            match component {
                std::path::Component::Normal(part) => {
                    parts.push(part.to_string_lossy().into_owned());
                }
                std::path::Component::ParentDir => return None,
                std::path::Component::CurDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_) => {}
            }
        }
        return Some(parts);
    }

    let current_str = current.to_str()?;
    let root_str = root.to_str()?;
    let (current_anchored, current_segments) = split_cross_platform_segments(current_str)?;
    let (root_anchored, root_segments) = split_cross_platform_segments(root_str)?;
    if (!root_anchored && root_segments.is_empty())
        || current_anchored != root_anchored
        || current_segments.len() < root_segments.len()
    {
        return None;
    }

    let prefix_matches = root_segments
        .iter()
        .zip(current_segments.iter())
        .enumerate()
        .all(|(idx, (root_part, current_part))| {
            *root_part == *current_part
                || (idx == 0 && is_same_windows_drive(root_part, current_part))
        });
    if !prefix_matches {
        return None;
    }

    Some(
        current_segments[root_segments.len()..]
            .iter()
            .map(|part| (*part).to_owned())
            .collect(),
    )
}

fn split_cross_platform_segments(path: &str) -> Option<(bool, Vec<&str>)> {
    let (anchored, stripped) = if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        (true, unc)
    } else {
        let s = path.strip_prefix(r"\\?\").unwrap_or(path);
        (s.starts_with('/') || s.starts_with('\\'), s)
    };
    let mut segments = Vec::new();
    for part in stripped.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        segments.push(part);
    }
    Some((anchored, segments))
}

fn is_same_windows_drive(a: &str, b: &str) -> bool {
    let bytes_a = a.as_bytes();
    let bytes_b = b.as_bytes();
    bytes_a.len() == 2
        && bytes_b.len() == 2
        && bytes_a[1] == b':'
        && bytes_b[1] == b':'
        && bytes_a[0].is_ascii_alphabetic()
        && bytes_a[0].eq_ignore_ascii_case(&bytes_b[0])
}

pub struct ShowcaseFolderWatcherApp {
    pub folder: PathBuf,
    pub paused: Arc<AtomicBool>,
    pub ids: Option<FolderWatcherIds>,
    pub sample_counter: usize,
}

impl Default for ShowcaseFolderWatcherApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseFolderWatcherApp {
    pub fn new() -> Self {
        let folder = prepare_temp_fixture("folder_watcher");
        Self {
            folder,
            paused: Arc::new(AtomicBool::new(false)),
            ids: None,
            sample_counter: 0,
        }
    }

    pub fn ids(&self) -> &FolderWatcherIds {
        self.ids.as_ref().expect("folder watcher built")
    }
}

impl<B: Backend> App<B> for ShowcaseFolderWatcherApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Folder Watcher"))?;
        ui.set_size(window, 720, 460)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 6)?;
        ui.set_container_padding(root, 8)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;

        let folder_label = ui.create(
            WidgetKind::Label,
            Some(&format!(
                "Watching: {}",
                showcase_fixture_display_path("folder_watcher")
            )),
        )?;
        ui.attach(root, folder_label)?;

        let log = ui.create(
            WidgetKind::TextArea,
            Some("[added] service_config.json\n[added] access.log\n[added] state.lock"),
        )?;
        ui.attach(root, log)?;
        ui.set_min_size(log, 480, 260)?;
        ui.set_flex_grow(log, 1.0)?;

        let button_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(button_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(button_row, 8)?;
        ui.attach(root, button_row)?;

        let btn_pause = ui.create(WidgetKind::Button, Some("Pause"))?;
        ui.attach(button_row, btn_pause)?;
        ui.set_size(btn_pause, 100, 30)?;
        ui.set_icon(btn_pause, Some(IconRole::Stop))?;

        let btn_clear = ui.create(WidgetKind::Button, Some("Clear"))?;
        ui.attach(button_row, btn_clear)?;
        ui.set_size(btn_clear, 100, 30)?;
        ui.set_icon(btn_clear, Some(IconRole::Delete))?;

        let btn_sample = ui.create(WidgetKind::Button, Some("Add sample file"))?;
        ui.attach(button_row, btn_sample)?;
        ui.set_size(btn_sample, 150, 30)?;
        ui.set_icon(btn_sample, Some(IconRole::File))?;

        let status = ui.create(WidgetKind::Label, Some("Watching — active"))?;
        ui.attach(root, status)?;

        let ids = FolderWatcherIds {
            window,
            folder_label,
            log,
            status,
            btn_pause,
            btn_clear,
            btn_sample,
        };
        self.ids = Some(ids);
        ui.set_layout_root(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids.clone() else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_pause => {
                let paused = !self.paused.load(Ordering::SeqCst);
                self.paused.store(paused, Ordering::SeqCst);
                ui.set_text(ids.btn_pause, if paused { "Resume" } else { "Pause" })?;
                ui.set_text(
                    ids.status,
                    if paused {
                        "Paused — new events are dropped"
                    } else {
                        "Watching — active"
                    },
                )?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_clear => {
                ui.set_text(ids.log, "")?;
                ui.set_text(ids.status, "Log cleared — watcher active")?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_sample => {
                self.sample_counter += 1;
                let name = format!("sample_{:03}.txt", self.sample_counter);
                let _ = std::fs::write(self.folder.join(&name), b"sample change");
                let current = ui
                    .widget(ids.log)
                    .and_then(|w| w.text.clone())
                    .unwrap_or_default();
                let updated = if current.is_empty() {
                    format!("[added] {name}")
                } else {
                    format!("{current}\n[added] {name}")
                };
                ui.set_text(ids.log, &updated)?;
                ui.set_text(ids.status, &format!("Added sample file {name}"))?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

pub fn folder_watcher_tour() -> Tour<ShowcaseFolderWatcherApp> {
    Tour {
        app: "gui_folder_watcher",
        title: "Folder Watcher Action Tour",
        sample_data: "Deterministic directory with initial log/config/lock files and debounced change streaming.",
        steps: vec![
            Step {
                id: "initial-watching",
                title: "Initial Directory Watch",
                trigger: "Startup",
                description: "Watch live filesystem events streamed into the activity log.",
                script: |_| vec![],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Watching",
                }),
            },
            Step {
                id: "add-sample-file",
                title: "Add Sample File",
                trigger: "Add sample file button",
                description: "Simulate a live file creation in the target directory and observe event log update.",
                script: |app| vec![Input::Click(app.ids().btn_sample)],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Added sample file",
                }),
            },
            Step {
                id: "pause-watcher",
                title: "Pause Watch Stream",
                trigger: "Pause button",
                description: "Pause event polling stream so incoming file modifications are safely dropped.",
                script: |app| vec![Input::Click(app.ids().btn_pause)],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Paused",
                }),
            },
            Step {
                id: "resume-watcher",
                title: "Resume Watch Stream",
                trigger: "Resume button",
                description: "Resume background filesystem monitoring stream.",
                script: |app| {
                    vec![
                        Input::Click(app.ids().btn_pause),
                        Input::Click(app.ids().btn_pause),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Watching",
                }),
            },
            Step {
                id: "clear-log",
                title: "Clear Activity Log",
                trigger: "Clear button",
                description: "Purge all historical lines from the activity text area.",
                script: |app| vec![Input::Click(app.ids().btn_clear)],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Log cleared",
                }),
            },
        ],
        exclusions: vec![],
        twins: vec![],
    }
}

// ============================================================================
// 5. Download Manager Showcase
// ============================================================================

#[derive(Clone, Debug)]
pub struct DownloadManagerIds {
    pub window: WidgetId,
    pub url_input: WidgetId,
    pub btn_start: WidgetId,
    pub btn_cancel: WidgetId,
    pub btn_retry: WidgetId,
    pub progress: WidgetId,
    pub status: WidgetId,
    pub completed: WidgetId,
}

pub struct ShowcaseDownloadManagerApp {
    pub fixture_dir: PathBuf,
    pub ids: Option<DownloadManagerIds>,
    pub is_downloading: bool,
    pub last_url: Option<String>,
}

impl Default for ShowcaseDownloadManagerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseDownloadManagerApp {
    pub fn new() -> Self {
        let fixture_dir = prepare_temp_fixture("download_manager");
        Self {
            fixture_dir,
            ids: None,
            is_downloading: false,
            last_url: None,
        }
    }

    pub fn ids(&self) -> &DownloadManagerIds {
        self.ids.as_ref().expect("download manager built")
    }
}

impl<B: Backend> App<B> for ShowcaseDownloadManagerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Download Manager"))?;
        ui.set_size(window, 780, 640)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 6)?;
        ui.set_container_padding(root, 8)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;

        let url_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(url_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(url_row, 6)?;
        ui.attach(root, url_row)?;

        let url_label = ui.create(WidgetKind::Label, Some("URL:"))?;
        ui.attach(url_row, url_label)?;
        ui.set_size(url_label, 60, 22)?;

        let url_input = ui.create(
            WidgetKind::TextInput,
            Some("http://127.0.0.1:8080/payload-1.bin"),
        )?;
        ui.attach(url_row, url_input)?;
        ui.set_min_size(url_input, 320, 28)?;
        ui.set_flex_grow(url_input, 1.0)?;

        let btn_start = ui.create(WidgetKind::Button, Some("Download"))?;
        ui.attach(url_row, btn_start)?;
        ui.set_size(btn_start, 112, 28)?;
        ui.set_icon(btn_start, Some(IconRole::Play))?;

        let hint = ui.create(
            WidgetKind::Label,
            Some(download_manager_core::DOWNLOAD_HINT),
        )?;
        ui.attach(root, hint)?;

        let progress = ui.create(WidgetKind::ProgressBar, None)?;
        ui.attach(root, progress)?;
        ui.set_min_size(progress, 0, 22)?;

        let status = ui.create(WidgetKind::Label, Some("Idle — press Download to start."))?;
        ui.attach(root, status)?;

        let button_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(button_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(button_row, 8)?;
        ui.attach(root, button_row)?;

        let btn_cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(button_row, btn_cancel)?;
        ui.set_size(btn_cancel, 100, 28)?;
        ui.set_icon(btn_cancel, Some(IconRole::Stop))?;

        let btn_retry = ui.create(WidgetKind::Button, Some("Retry last"))?;
        ui.attach(button_row, btn_retry)?;
        ui.set_size(btn_retry, 110, 28)?;
        ui.set_icon(btn_retry, Some(IconRole::Refresh))?;

        let history_label = ui.create(
            WidgetKind::Label,
            Some("Completed downloads (persisted under the app data directory):"),
        )?;
        ui.attach(root, history_label)?;

        let completed = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(completed, "Completed downloads")?;
        ui.attach(root, completed)?;
        ui.set_min_size(completed, 480, 280)?;
        ui.set_flex_grow(completed, 1.0)?;
        ui.set_data_list_items(
            completed,
            &[
                "payload-1.bin (42.0 KB) — completed".to_string(),
                "payload-2.bin (18.5 KB) — completed".to_string(),
                "release_notes.txt (1.2 KB) — completed".to_string(),
            ],
        )?;

        ui.set_enabled(btn_cancel, false)?;
        ui.set_enabled(btn_retry, false)?;

        let ids = DownloadManagerIds {
            window,
            url_input,
            btn_start,
            btn_cancel,
            btn_retry,
            progress,
            status,
            completed,
        };
        self.ids = Some(ids);
        ui.set_layout_root(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids.clone() else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_start => {
                self.is_downloading = true;
                self.last_url = Some("http://127.0.0.1:8080/payload-1.bin".into());
                ui.set_enabled(ids.btn_start, false)?;
                ui.set_enabled(ids.btn_cancel, true)?;
                ui.set_enabled(ids.btn_retry, false)?;
                ui.set_value(ids.progress, 45)?;
                ui.set_text(
                    ids.status,
                    "Downloading payload-1.bin — 45% (18.9 KB / 42.0 KB)",
                )?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_cancel => {
                self.is_downloading = false;
                ui.set_enabled(ids.btn_start, true)?;
                ui.set_enabled(ids.btn_cancel, false)?;
                ui.set_enabled(ids.btn_retry, true)?;
                ui.set_value(ids.progress, 0)?;
                ui.set_text(ids.status, "Cancelled — partial download removed.")?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.btn_retry => {
                self.is_downloading = true;
                ui.set_enabled(ids.btn_start, false)?;
                ui.set_enabled(ids.btn_cancel, true)?;
                ui.set_enabled(ids.btn_retry, false)?;
                ui.set_value(ids.progress, 45)?;
                ui.set_text(
                    ids.status,
                    "Downloading payload-1.bin — 45% (18.9 KB / 42.0 KB)",
                )?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(item),
                index: _,
            } if widget_id == ids.completed => {
                ui.set_text(ids.status, &format!("Selected history: {item}"))?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

pub fn download_manager_tour() -> Tour<ShowcaseDownloadManagerApp> {
    Tour {
        app: "gui_download_manager",
        title: "Download Manager Action Tour",
        sample_data: "Deterministic downloads directory and completed history with simulated byte/percent progress.",
        steps: vec![
            Step {
                id: "idle-state",
                title: "Idle State",
                trigger: "Startup",
                description: "Initial download manager window awaiting target URL and download trigger.",
                script: |_| vec![],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Idle",
                }),
            },
            Step {
                id: "start-download",
                title: "Start Download",
                trigger: "Download button",
                description: "Start HTTP transfer stream with percentage progress and byte counter.",
                script: |app| vec![Input::Click(app.ids().btn_start)],
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Downloading",
                }),
            },
            Step {
                id: "cancel-download",
                title: "Cancel Transfer",
                trigger: "Cancel button",
                description: "Cancel active download, discard partially downloaded .part payload, and enable retry.",
                script: |app| {
                    vec![
                        Input::Click(app.ids().btn_start),
                        Input::Click(app.ids().btn_cancel),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Cancelled",
                }),
            },
            Step {
                id: "retry-download",
                title: "Retry Download",
                trigger: "Retry last button",
                description: "Resume or retry last failed or cancelled download URL from scratch.",
                script: |app| {
                    vec![
                        Input::Click(app.ids().btn_start),
                        Input::Click(app.ids().btn_cancel),
                        Input::Click(app.ids().btn_retry),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Downloading",
                }),
            },
            Step {
                id: "history-selection",
                title: "Select History Entry",
                trigger: "Completed list click",
                description: "Select past completed download record from the persisted log.",
                script: |app| {
                    vec![Input::Select(
                        app.ids().completed,
                        0,
                        Some("payload-1.bin (42.0 KB) — completed".into()),
                    )]
                },
                expect: Some(Expect {
                    widget: |app| Some(app.ids().status),
                    contains: "Selected history",
                }),
            },
        ],
        exclusions: vec![],
        twins: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    #[test]
    fn file_manager_display_path_strips_temp_and_unc_prefixes_b1746() {
        let win_root = Path::new(
            r"\\?\C:\Users\cbert\AppData\Local\Temp\native-gui-showcase-utils-2960-ThreadId(1)\file_manager",
        );
        assert_eq!(
            format_file_manager_display_path(win_root, win_root),
            "utility_fixtures/file_manager"
        );

        let win_docs = Path::new(
            r"\\?\C:\Users\cbert\AppData\Local\Temp\native-gui-showcase-utils-2960-ThreadId(1)\file_manager\Documents",
        );
        assert_eq!(
            format_file_manager_display_path(win_root, win_docs),
            "utility_fixtures/file_manager/Documents"
        );

        let non_verbatim_nested = Path::new(
            r"C:\Users\cbert\AppData\Local\Temp\native-gui-showcase-utils-2960-ThreadId(1)\file_manager\Source\nested",
        );
        assert_eq!(
            format_file_manager_display_path(win_root, non_verbatim_nested),
            "utility_fixtures/file_manager/Source/nested"
        );

        let unix_root = Path::new("/tmp/native-gui-showcase-utils-229254-ThreadId(1)/file_manager");
        let unix_photos =
            Path::new("/tmp/native-gui-showcase-utils-229254-ThreadId(1)/file_manager/Photos");
        assert_eq!(
            format_file_manager_display_path(unix_root, unix_photos),
            "utility_fixtures/file_manager/Photos"
        );

        let outside = Path::new(r"\\?\C:\Users\cbert\Desktop\secret");
        assert_eq!(
            format_file_manager_display_path(win_root, outside),
            "utility_fixtures/file_manager"
        );

        let win_sibling = Path::new(
            r"\\?\C:\Users\cbert\AppData\Local\Temp\native-gui-showcase-utils-2960-ThreadId(1)\file_manager_other\Documents",
        );
        assert_eq!(
            format_file_manager_display_path(win_root, win_sibling),
            "utility_fixtures/file_manager"
        );

        let win_non_verbatim_sibling = Path::new(
            r"C:\Users\cbert\AppData\Local\Temp\native-gui-showcase-utils-2960-ThreadId(1)\file_manager_other",
        );
        assert_eq!(
            format_file_manager_display_path(win_root, win_non_verbatim_sibling),
            "utility_fixtures/file_manager"
        );

        let unix_sibling = Path::new(
            "/tmp/native-gui-showcase-utils-229254-ThreadId(1)/file_manager_other/Photos",
        );
        assert_eq!(
            format_file_manager_display_path(unix_root, unix_sibling),
            "utility_fixtures/file_manager"
        );
    }

    #[test]
    fn file_manager_showcase_path_bar_hides_temp_and_unc_across_navigation_b1746() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = ShowcaseFileManagerApp::new();
        app.build(&mut ui).expect("build showcase file manager");
        let ids = app.ids().clone();

        let assert_clean_path_bar = |ui: &Ui<MockBackend>, expected: &str| {
            let shown = ui.text(ids.path_bar).expect("path_bar text");
            assert_eq!(shown, expected);
            assert!(
                !shown.contains(r"\\?\")
                    && !shown.contains("native-gui-showcase-utils")
                    && !shown.contains("Temp")
                    && !shown.contains("/tmp"),
                "path_bar must not leak temp or UNC path: {shown}"
            );
        };

        // Initial browse-root state keeps real current_dir while showing deterministic fixture path.
        assert_eq!(app.model.current_dir(), app.root_dir.as_path());
        assert_clean_path_bar(&ui, "utility_fixtures/file_manager");
        assert!(
            !ui.widget(ids.file_grid)
                .expect("file_grid")
                .data_list_items
                .is_empty(),
            "root directory listing must remain populated"
        );

        // Navigate into Documents subfolder.
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.places_list,
                selected: Some("Documents".into()),
                index: Some(1),
            },
        )
        .expect("select Documents");
        assert_eq!(app.model.current_dir(), app.root_dir.join("Documents"));
        assert_clean_path_bar(&ui, "utility_fixtures/file_manager/Documents");
        assert!(ui
            .widget(ids.file_grid)
            .expect("file_grid")
            .data_list_items
            .iter()
            .any(|row| row.contains("Budget_Q4.csv")));

        // Navigate Up back to root.
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_up,
            },
        )
        .expect("click Up");
        assert_eq!(app.model.current_dir(), app.root_dir.as_path());
        assert_clean_path_bar(&ui, "utility_fixtures/file_manager");

        // Refresh keeps deterministic root display.
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.btn_refresh,
            },
        )
        .expect("click Refresh");
        assert_eq!(app.model.current_dir(), app.root_dir.as_path());
        assert_clean_path_bar(&ui, "utility_fixtures/file_manager");

        // Second thread builds with distinct temp folder on disk yet identical path_bar text.
        let (other_root, other_path_bar) = std::thread::spawn(|| {
            let mut ui2 = Ui::new(MockBackend::default());
            let mut app2 = ShowcaseFileManagerApp::new();
            app2.build(&mut ui2).expect("build threaded file manager");
            let text = ui2
                .text(app2.ids().path_bar)
                .expect("threaded path_bar")
                .to_owned();
            (app2.root_dir.clone(), text)
        })
        .join()
        .expect("spawned showcase file manager thread should finish");

        assert_ne!(app.root_dir, other_root);
        assert_eq!(other_path_bar, "utility_fixtures/file_manager");
    }

    #[test]
    fn file_manager_showcase_uses_row_icons_instead_of_dir_prefix() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = ShowcaseFileManagerApp::new();
        app.build(&mut ui).expect("build file manager");
        let ids = app.ids();

        let places = ui.widget(ids.places_list).expect("places_list");
        assert_eq!(places.row_icons.first(), Some(&Some(IconRole::Home)));
        assert!(places.row_icons[1..]
            .iter()
            .all(|icon| *icon == Some(IconRole::Folder)));

        let grid = ui.widget(ids.file_grid).expect("file_grid");
        assert!(
            grid.data_list_items
                .iter()
                .all(|item| !item.contains("[DIR]")),
            "directory rows should use native ArtProvider icons instead of [DIR]: {:?}",
            grid.data_list_items
        );
        let docs_pos = grid
            .data_list_items
            .iter()
            .position(|item| item == "Documents")
            .expect("Documents folder in grid");
        let readme_pos = grid
            .data_list_items
            .iter()
            .position(|item| item.starts_with("README.txt"))
            .expect("README.txt file in grid");
        assert_eq!(grid.row_icons[docs_pos], Some(IconRole::Folder));
        assert_eq!(grid.row_icons[readme_pos], Some(IconRole::File));
    }
}
