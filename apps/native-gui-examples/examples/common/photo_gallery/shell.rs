//! Shell command/state layer for the photo gallery (PG-112, B-240).
//!
//! The native shells (`gui_photo_gallery`) forward every user intent - menu
//! items, toolbar buttons, sidebar collections, the page list, search and
//! filter controls - through [`ShellState::apply`]. The state layer owns the
//! folder root, the paging math and the shell text (title, status line, page
//! label, page rows) so the whole command surface is testable without a
//! display, per AGENTS.md.
//!
//! Scanning stays in the host: `apply` returns a [`ShellEffects`] whose
//! `scan` field is the folder to (re)scan with the real or mock source.

use std::path::{Path, PathBuf};

use native_gui::{ImageFit, TreeItem};

use super::layout;
use super::library::{Photo, PhotoId};
use super::ratings::MAX_RATING;
use super::state::{Filter, FitMode, GalleryModel, RatingLookup, SlideTick, SortKey};

/// Grid shape the native shell lays out at the default window size (B-315):
/// `GRID_ROWS` row containers of `GRID_COLUMNS` `Image` tiles each. The live
/// shape follows the window (B-810): see [`ShellState::set_grid_shape`].
pub const GRID_COLUMNS: usize = 4;
pub const GRID_ROWS: usize = 3;

/// Upper bounds of the responsive grid (B-810): the native shell creates a
/// `MAX_GRID_COLUMNS` x `MAX_GRID_ROWS` tile pool once and shows the slice
/// that fits the current viewport.
pub const MAX_GRID_COLUMNS: usize = 10;
pub const MAX_GRID_ROWS: usize = 8;

/// Base tile size and spacing of the grid; tiles widen from this base to
/// fill the viewport width (B-810).
pub const TILE_SIZE: (u32, u32) = (148, 111);
pub const TILE_GAP: u32 = 6;

/// Tiles per page the native shell reserves for the grid (a 4 x 3 tile page
/// at the default window size).
pub const DEFAULT_TILES_PER_PAGE: usize = GRID_COLUMNS * GRID_ROWS;

/// One user intent from the shell controls.
#[derive(Debug, Clone, PartialEq)]
pub enum ShellCommand {
    /// Open a folder from the file chooser or a sidebar place.
    OpenFolder(PathBuf),
    /// Open `model.albums[index]` (sidebar album tree).
    OpenAlbum(usize),
    /// Re-scan the current root.
    Rescan,
    NextPage,
    PrevPage,
    FirstPage,
    LastPage,
    /// Select row `row` of the current page list (0-based).
    SelectPageRow(usize),
    SetSearch(String),
    SetFilter(Filter),
    SetSort(SortKey),
    SetSortDescending(bool),
    /// The "Recently Modified" collection: modified time, newest first.
    ShowRecentlyModified,
    /// Tile fit mode for the thumbnail grid (B-315).
    SetTileFit(ImageFit),
    /// Opens the full-area viewer at the selection (PG-113).
    OpenViewer,
    /// `Esc`: exits the slideshow first; otherwise closes the viewer and
    /// returns to the viewed photo.
    ViewerEscape,
    ViewerPrev,
    ViewerNext,
    ViewerFirst,
    ViewerLast,
    /// Toggles the viewer between fit and 1:1.
    ToggleViewerFit,
    /// Starts the slideshow at the current photo, or stops it while playing.
    ToggleSlideshow,
    SetSlideshowInterval(u32),
    SetSlideshowLoop(bool),
    /// Grid navigation: moves the selection by `delta` visible positions.
    MoveSelection(isize),
    SelectFirst,
    SelectLast,
    /// `Esc` on the grid: clears the search first, then the selection.
    ClearSearchOrSelection,
}

/// What `apply` wants the host shell to do beyond re-rendering.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShellEffects {
    /// Folder to (re)scan; the host owns the `PhotoSource` and cancel token.
    pub scan: Option<PathBuf>,
    /// True when the visible projection, page, or selection could have moved.
    pub dirty: bool,
    /// True when the viewer/slideshow pane needs re-rendering (PG-113).
    pub viewer: bool,
}

/// Mutable ratings contract the inspector drives (B-316). `RatingsStore`
/// implements it; `apply` keeps reading through [`RatingLookup`] only.
pub trait RatingEdit: RatingLookup {
    /// Sets the rating for `id` (`0` clears it, values clamp to
    /// `MAX_RATING`).
    fn set_rating(&mut self, id: &PhotoId, rating: u8);
    /// Sets or clears the favorite flag for `id`.
    fn set_favorite(&mut self, id: &PhotoId, favorite: bool);
}

/// What an inspector rating or favorite edit changed (B-316).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RatingEffects {
    /// The store was written; the host should persist and refresh the
    /// inspector.
    pub changed: bool,
    /// The visible projection can differ because the current filter or sort
    /// reads ratings; the host should re-render the grid too.
    pub dirty: bool,
}

/// Sidebar collections: read-only views over the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    AllPhotos,
    Favorites,
    TopRated,
    RecentlyModified,
}

impl Collection {
    pub const ALL: [Collection; 4] = [
        Collection::AllPhotos,
        Collection::Favorites,
        Collection::TopRated,
        Collection::RecentlyModified,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Collection::AllPhotos => "All Photos",
            Collection::Favorites => "Favorites",
            Collection::TopRated => "Top Rated (4+)",
            Collection::RecentlyModified => "Recently Modified",
        }
    }

    pub fn command(self) -> ShellCommand {
        match self {
            Collection::AllPhotos => ShellCommand::SetFilter(Filter::All),
            Collection::Favorites => ShellCommand::SetFilter(Filter::Favorites),
            Collection::TopRated => ShellCommand::SetFilter(Filter::MinRating(4)),
            Collection::RecentlyModified => ShellCommand::ShowRecentlyModified,
        }
    }
}

/// Root label of the collections tree.
pub const COLLECTION_ROOT: &str = "Collections";

/// Tree contents for the collections sidebar: one root with one child per
/// collection.
pub fn collection_items() -> Vec<TreeItem> {
    let mut root = TreeItem::new(COLLECTION_ROOT);
    for collection in Collection::ALL {
        root = root.with_child(TreeItem::new(collection.label()));
    }
    vec![root]
}

/// Row position of `collection` in the flattened collections tree.
pub fn collection_row(collection: Collection) -> usize {
    Collection::ALL
        .iter()
        .position(|candidate| *candidate == collection)
        .map(|index| index + 1)
        .unwrap_or(0)
}

/// Collection for a flattened tree row, or `None` for the root.
pub fn collection_for_row(row: usize) -> Option<Collection> {
    row.checked_sub(1)
        .and_then(|index| Collection::ALL.get(index).copied())
}

/// One sidebar "place" (Pictures, Desktop, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub name: &'static str,
    pub path: PathBuf,
}

/// Existing well-known folders for the places list (deduplicated, in menu
/// order).
pub fn places() -> Vec<Place> {
    let candidates = [
        ("Pictures", dirs::picture_dir()),
        ("Desktop", dirs::desktop_dir()),
        ("Downloads", dirs::download_dir()),
        ("Home", dirs::home_dir()),
    ];
    let mut places: Vec<Place> = Vec::new();
    for (name, path) in candidates {
        let Some(path) = path else { continue };
        if !path.is_dir() {
            continue;
        }
        if places.iter().any(|place| place.path == path) {
            continue;
        }
        places.push(Place { name, path });
    }
    places
}

/// Filter combo labels, in index order, used verbatim for the ComboBox
/// creation label (`a|b|...`).
pub const FILTER_LABELS: [&str; 6] = [
    "All Photos",
    "Favorites",
    "5 stars",
    "4+ stars",
    "3+ stars",
    "2+ stars",
];

/// Sort combo labels, in index order.
pub const SORT_LABELS: [&str; 4] = ["Name", "Modified", "Size", "Rating"];

/// ComboBox creation label for the filter combo.
pub fn filter_combo_label() -> String {
    FILTER_LABELS.join("|")
}

/// ComboBox creation label for the sort combo.
pub fn sort_combo_label() -> String {
    SORT_LABELS.join("|")
}

/// Filter for a combo position; out-of-range falls back to `All`.
pub fn filter_for_index(index: usize) -> Filter {
    match index {
        1 => Filter::Favorites,
        2 => Filter::MinRating(5),
        3 => Filter::MinRating(4),
        4 => Filter::MinRating(3),
        5 => Filter::MinRating(2),
        _ => Filter::All,
    }
}

/// Combo position for a filter; ratings the combo cannot express fall back
/// to `All Photos` (index 0).
pub fn filter_index(filter: Filter) -> usize {
    match filter {
        Filter::All => 0,
        Filter::Favorites => 1,
        Filter::MinRating(5) => 2,
        Filter::MinRating(4) => 3,
        Filter::MinRating(3) => 4,
        Filter::MinRating(2) => 5,
        Filter::MinRating(_) => 0,
    }
}

/// Sort key for a combo position; out-of-range falls back to `Name`.
pub fn sort_for_index(index: usize) -> SortKey {
    match index {
        1 => SortKey::Modified,
        2 => SortKey::Size,
        3 => SortKey::Rating,
        _ => SortKey::Name,
    }
}

/// Combo position for a sort key.
pub fn sort_index(sort: SortKey) -> usize {
    match sort {
        SortKey::Name => 0,
        SortKey::Modified => 1,
        SortKey::Size => 2,
        SortKey::Rating => 3,
    }
}

/// Slideshow interval choices (seconds) for the inspector combo and the
/// View menu (PG-113).
pub const SLIDESHOW_INTERVALS: [u32; 3] = [2, 5, 10];

/// ComboBox creation label for the interval combo (`2 s|5 s|10 s`).
pub fn slideshow_interval_label() -> String {
    SLIDESHOW_INTERVALS
        .iter()
        .map(|seconds| format!("{seconds} s"))
        .collect::<Vec<_>>()
        .join("|")
}

/// Interval for a combo position; out-of-range falls back to the default 5 s.
pub fn interval_for_index(index: usize) -> u32 {
    SLIDESHOW_INTERVALS.get(index).copied().unwrap_or(5)
}

/// Combo position for an interval; unknown values fall back to 5 s.
pub fn interval_index(interval: u32) -> usize {
    SLIDESHOW_INTERVALS
        .iter()
        .position(|seconds| *seconds == interval)
        .unwrap_or(1)
}

/// Viewer fit mode to the portable image fit: `Fit` letterboxes the photo
/// and `Actual` shows it at natural size (1:1).
pub fn viewer_image_fit(fit: FitMode) -> ImageFit {
    match fit {
        FitMode::Fit => ImageFit::Contain,
        FitMode::Actual => ImageFit::None,
    }
}

/// Read-only snapshot the inspector pane renders for the selection (B-316).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectorInfo {
    pub name: String,
    pub path: String,
    /// Formatted file size (`2.0 KB`).
    pub size: String,
    /// Formatted modified time (`2023-11-14 22:13 UTC` or `unknown`).
    pub modified: String,
    pub rating: u8,
    /// Filled and empty stars (`★★★★☆`).
    pub stars: String,
    pub favorite: bool,
}

impl InspectorInfo {
    /// Accessible announcement for the pane (GH-047):
    /// `"a.jpg, 4 stars, favorite"`.
    pub fn announcement(&self) -> String {
        let mut text = format!(
            "{}, {} star{}",
            self.name,
            self.rating,
            if self.rating == 1 { "" } else { "s" }
        );
        if self.favorite {
            text.push_str(", favorite");
        }
        text
    }
}

/// Library-wide counts for the filter combo positions (B-316 inspector
/// counts; the same positions as `FILTER_LABELS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilterCounts {
    pub all: usize,
    pub favorites: usize,
    pub five: usize,
    pub four_plus: usize,
    pub three_plus: usize,
    pub two_plus: usize,
}

impl FilterCounts {
    /// Count for a combo position; out-of-range falls back to `All`.
    pub fn for_index(self, index: usize) -> usize {
        match index {
            1 => self.favorites,
            2 => self.five,
            3 => self.four_plus,
            4 => self.three_plus,
            5 => self.two_plus,
            _ => self.all,
        }
    }
}

/// Human-readable file size (binary units, one decimal above bytes).
pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Formats a modified time (epoch seconds) as `YYYY-MM-DD HH:MM UTC`;
/// `None` reports `unknown` so the inspector never invents a date.
pub fn format_modified(modified: Option<u64>) -> String {
    match modified {
        Some(seconds) => format_epoch_utc(seconds),
        None => "unknown".to_owned(),
    }
}

/// Dependency-free civil-date conversion (the gallery has no chrono).
fn format_epoch_utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let seconds_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60
    )
}

/// Howard Hinnant's `civil_from_days`: days since 1970-01-01 to `(y, m, d)`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Filled and empty stars for a rating (`0..=MAX_RATING`, clamped).
pub fn rating_stars(rating: u8) -> String {
    let filled = rating.min(MAX_RATING) as usize;
    let mut stars = String::with_capacity(MAX_RATING as usize);
    for index in 0..MAX_RATING as usize {
        stars.push(if index < filled { '★' } else { '☆' });
    }
    stars
}

/// Normalized navigation keys shared by the grid, viewer, and slideshow
/// (PRD section 5.6). [`nav_key`] produces them from the per-backend key
/// names: Win32 reports `U+00XX` virtual-key codes and GTK reports GDK key
/// names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavKey {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Space,
    Escape,
    Home,
    End,
    PageUp,
    PageDown,
    /// `0`-`5`: rating keys (`0` clears the rating).
    Digit(u8),
    Favorite,
    Rescan,
    OpenFolder,
    FocusSearch,
}

/// Normalizes a backend key name to a [`NavKey`]. `ctrl` disambiguates the
/// accelerator keys (`Ctrl+O`, `Ctrl+R`, `Ctrl+F`).
pub fn nav_key(key: &str, ctrl: bool) -> Option<NavKey> {
    match key {
        "U+0025" | "Left" => Some(NavKey::Left),
        "U+0027" | "Right" => Some(NavKey::Right),
        "U+0026" | "Up" => Some(NavKey::Up),
        "U+0028" | "Down" => Some(NavKey::Down),
        "U+000D" | "Return" | "KP_Enter" => Some(NavKey::Enter),
        "U+0020" | "space" => Some(NavKey::Space),
        "U+001B" | "Escape" => Some(NavKey::Escape),
        "U+0024" | "Home" => Some(NavKey::Home),
        "U+0023" | "End" => Some(NavKey::End),
        "U+0021" | "Page_Up" => Some(NavKey::PageUp),
        "U+0022" | "Page_Down" => Some(NavKey::PageDown),
        "U+0074" | "F5" => Some(NavKey::Rescan),
        "U+0030" | "0" => Some(NavKey::Digit(0)),
        "U+0031" | "1" => Some(NavKey::Digit(1)),
        "U+0032" | "2" => Some(NavKey::Digit(2)),
        "U+0033" | "3" => Some(NavKey::Digit(3)),
        "U+0034" | "4" => Some(NavKey::Digit(4)),
        "U+0035" | "5" => Some(NavKey::Digit(5)),
        "U+0046" | "f" | "F" => Some(if ctrl {
            NavKey::FocusSearch
        } else {
            NavKey::Favorite
        }),
        "U+004F" | "o" | "O" if ctrl => Some(NavKey::OpenFolder),
        "U+0052" | "r" | "R" if ctrl => Some(NavKey::Rescan),
        _ => None,
    }
}

/// One key-driven intent (PG-113). Store-backed intents (`Rate`,
/// `ToggleFavorite`) are applied by the host through
/// [`ShellState::rate_selection`] / [`ShellState::set_favorite_selection`].
#[derive(Debug, Clone, PartialEq)]
pub enum KeyCommand {
    Shell(ShellCommand),
    Rate(u8),
    ToggleFavorite,
}

/// The shell's shared state: the gallery model, the open folder, and the
/// page size.
#[derive(Debug, Clone, Default)]
pub struct ShellState {
    pub model: GalleryModel,
    pub root: Option<PathBuf>,
    pub tiles_per_page: usize,
    /// Columns of the live grid; `Up`/`Down` move by one row (B-810).
    pub columns: usize,
    /// Fit mode applied to every grid tile (cover crops to fill the tile).
    pub tile_fit: ImageFit,
    /// Count of unreadable / corrupt files discovered during thumbnail loading (B-1473).
    pub unreadable_count: usize,
    /// Slideshow interval used by the next start (PG-113).
    pub slideshow_interval: u32,
    /// Whether the slideshow loops when it reaches the end.
    pub slideshow_loop: bool,
    /// True after a non-looping slideshow reached the last photo.
    pub end_of_album: bool,
}

impl ShellState {
    pub fn new(tiles_per_page: usize) -> Self {
        Self {
            model: GalleryModel::new(),
            root: None,
            tiles_per_page: tiles_per_page.max(1),
            columns: GRID_COLUMNS,
            tile_fit: ImageFit::Cover,
            unreadable_count: 0,
            slideshow_interval: 5,
            slideshow_loop: true,
            end_of_album: false,
        }
    }

    /// Applies one command; see [`ShellEffects`] for what the host must do
    /// next.
    pub fn apply(&mut self, ratings: &dyn RatingLookup, command: ShellCommand) -> ShellEffects {
        let mut effects = ShellEffects::default();
        match command {
            ShellCommand::OpenFolder(path) => self.begin_scan(path, &mut effects),
            ShellCommand::OpenAlbum(index) => {
                if let Some(album) = self.model.albums.get(index) {
                    let root = album.root.clone();
                    self.begin_scan(root, &mut effects);
                }
            }
            ShellCommand::Rescan => {
                if let Some(root) = self.root.clone() {
                    effects.scan = Some(root);
                    effects.dirty = true;
                }
            }
            ShellCommand::NextPage => {
                let before = self.model.page;
                self.model.page = before.saturating_add(1);
                self.clamp_page_visible(ratings);
                effects.dirty = self.model.page != before;
            }
            ShellCommand::PrevPage => {
                let before = self.model.page;
                self.model.page = before.saturating_sub(1);
                effects.dirty = self.model.page != before;
            }
            ShellCommand::FirstPage => {
                effects.dirty = self.model.page != 0;
                self.model.page = 0;
            }
            ShellCommand::LastPage => {
                let last = self.visible_page_count(ratings).saturating_sub(1);
                effects.dirty = self.model.page != last;
                self.model.page = last;
            }
            ShellCommand::SelectPageRow(row) => {
                effects.dirty = self.select_page_row(ratings, row);
            }
            ShellCommand::SetSearch(text) => {
                self.model.search = text;
                self.reset_projection();
                effects.dirty = true;
            }
            ShellCommand::SetFilter(filter) => {
                self.model.filter = filter;
                self.reset_projection();
                effects.dirty = true;
            }
            ShellCommand::SetSort(sort) => {
                self.model.sort = sort;
                self.clamp_page_visible(ratings);
                effects.dirty = true;
            }
            ShellCommand::SetSortDescending(descending) => {
                self.model.sort_descending = descending;
                self.clamp_page_visible(ratings);
                effects.dirty = true;
            }
            ShellCommand::ShowRecentlyModified => {
                self.model.sort = SortKey::Modified;
                self.model.sort_descending = true;
                self.clamp_page_visible(ratings);
                effects.dirty = true;
            }
            ShellCommand::SetTileFit(fit) => {
                self.tile_fit = fit;
                effects.dirty = true;
            }
            ShellCommand::OpenViewer => {
                effects.viewer = self.open_viewer_at_selection(ratings);
            }
            ShellCommand::ViewerEscape => {
                effects.viewer = self.viewer_escape(ratings);
            }
            ShellCommand::ViewerPrev => {
                effects.viewer = self.viewer_step(ratings, -1);
            }
            ShellCommand::ViewerNext => {
                effects.viewer = self.viewer_step(ratings, 1);
            }
            ShellCommand::ViewerFirst => {
                effects.viewer = self.viewer_jump(ratings, false);
            }
            ShellCommand::ViewerLast => {
                effects.viewer = self.viewer_jump(ratings, true);
            }
            ShellCommand::ToggleViewerFit => {
                effects.viewer = self.toggle_viewer_fit();
            }
            ShellCommand::ToggleSlideshow => {
                effects.viewer = self.toggle_slideshow(ratings);
            }
            ShellCommand::SetSlideshowInterval(seconds) => {
                effects.dirty = self.set_slideshow_interval(seconds);
            }
            ShellCommand::SetSlideshowLoop(looping) => {
                effects.dirty = self.set_slideshow_loop(looping);
            }
            ShellCommand::MoveSelection(delta) => {
                effects.dirty = self.move_selection(ratings, delta);
            }
            ShellCommand::SelectFirst => {
                effects.dirty = self.select_edge(ratings, false);
            }
            ShellCommand::SelectLast => {
                effects.dirty = self.select_edge(ratings, true);
            }
            ShellCommand::ClearSearchOrSelection => {
                effects.dirty = self.clear_search_or_selection();
            }
        }
        effects
    }

    /// Starts a folder switch: remembers the root, clears the projection
    /// controls, and asks the host to scan.
    fn begin_scan(&mut self, path: PathBuf, effects: &mut ShellEffects) {
        self.root = Some(path.clone());
        self.unreadable_count = 0;
        self.model.search.clear();
        self.model.filter = Filter::All;
        self.reset_projection();
        effects.scan = Some(path);
        effects.dirty = true;
    }

    fn reset_projection(&mut self) {
        self.model.page = 0;
    }

    /// Clamps the stored page against the *visible* projection (filter and
    /// search can leave fewer pages than the library has).
    fn clamp_page_visible(&mut self, ratings: &dyn RatingLookup) {
        let visible = self.model.visible(ratings).len();
        self.model.page = layout::clamp_page(self.model.page, visible, self.tiles_per_page);
    }

    /// Number of pages in the visible projection.
    pub fn visible_page_count(&self, ratings: &dyn RatingLookup) -> usize {
        layout::page_count(self.model.visible(ratings).len(), self.tiles_per_page)
    }

    /// Indices into `model.photos` of the photos on the current page.
    pub fn page_positions(&self, ratings: &dyn RatingLookup) -> Vec<usize> {
        let visible = self.model.visible(ratings);
        let (start, end) = layout::page_window(visible.len(), self.model.page, self.tiles_per_page);
        visible[start..end].to_vec()
    }

    /// File names for the current page rows (the shell's page list; the grid
    /// replaces these with Image tiles in B-315).
    pub fn page_names(&self, ratings: &dyn RatingLookup) -> Vec<String> {
        self.page_positions(ratings)
            .into_iter()
            .map(|index| self.model.photos[index].file_name())
            .collect()
    }

    /// Selects row `row` of the current page; returns whether the selection
    /// moved.
    pub fn select_page_row(&mut self, ratings: &dyn RatingLookup, row: usize) -> bool {
        let visible = self.model.visible(ratings);
        let (start, end) = layout::page_window(visible.len(), self.model.page, self.tiles_per_page);
        if start + row >= end {
            return false;
        }
        let Some(index) = visible.get(start + row) else {
            return false;
        };
        let id = self.model.photos[*index].id.clone();
        if self.model.selection.as_ref() == Some(&id) {
            return false;
        }
        self.model.selection = Some(id);
        true
    }

    /// Inspector snapshot for the current selection (B-316); `None` when
    /// nothing is selected.
    pub fn inspector(&self, ratings: &dyn RatingLookup) -> Option<InspectorInfo> {
        let photo = self.model.selected()?;
        let rating = ratings.rating(&photo.id);
        Some(InspectorInfo {
            name: photo.file_name(),
            path: photo.id.0.clone(),
            size: format_size(photo.size),
            modified: format_modified(photo.modified),
            rating,
            stars: rating_stars(rating),
            favorite: ratings.is_favorite(&photo.id),
        })
    }

    /// Applies a rating (`0` clears it) to the selection. Without a selection
    /// or without a value change this is a no-op.
    pub fn rate_selection(&mut self, ratings: &mut dyn RatingEdit, rating: u8) -> RatingEffects {
        let Some(id) = self.model.selection.clone() else {
            return RatingEffects::default();
        };
        let rating = rating.min(MAX_RATING);
        if ratings.rating(&id) == rating {
            return RatingEffects::default();
        }
        ratings.set_rating(&id, rating);
        RatingEffects {
            changed: true,
            dirty: self.projection_reads_ratings(),
        }
    }

    /// Sets the favorite flag on the selection (explicit value so a
    /// programmatic checkbox sync cannot echo back as a toggle).
    pub fn set_favorite_selection(
        &mut self,
        ratings: &mut dyn RatingEdit,
        favorite: bool,
    ) -> RatingEffects {
        let Some(id) = self.model.selection.clone() else {
            return RatingEffects::default();
        };
        if ratings.is_favorite(&id) == favorite {
            return RatingEffects::default();
        }
        ratings.set_favorite(&id, favorite);
        RatingEffects {
            changed: true,
            dirty: self.projection_reads_ratings(),
        }
    }

    /// Library-wide counts per filter position (B-316); search is ignored so
    /// the counts describe the whole library like the sidebar collections.
    pub fn filter_counts(&self, ratings: &dyn RatingLookup) -> FilterCounts {
        let count = |predicate: &dyn Fn(&PhotoId) -> bool| {
            self.model
                .photos
                .iter()
                .filter(|photo| predicate(&photo.id))
                .count()
        };
        let rating_at_least = |minimum: u8| count(&|id: &PhotoId| ratings.rating(id) >= minimum);
        FilterCounts {
            all: self.model.photos.len(),
            favorites: count(&|id: &PhotoId| ratings.is_favorite(id)),
            five: rating_at_least(5),
            four_plus: rating_at_least(4),
            three_plus: rating_at_least(3),
            two_plus: rating_at_least(2),
        }
    }

    /// Filter-count lines for the inspector (B-461): three single-line
    /// strings, each short enough for the narrow inspector column (the Win32
    /// label measurement is single-line, so a wrapped block would clip).
    /// Joined with ` · ` they reproduce
    /// [`ShellState::filter_counts_summary`] exactly.
    pub fn filter_counts_lines(&self, ratings: &dyn RatingLookup) -> [String; 3] {
        let counts = self.filter_counts(ratings);
        [
            format!("All {} · Favorites {}", counts.all, counts.favorites),
            format!("5★ {} · 4★+ {}", counts.five, counts.four_plus),
            format!("3★+ {} · 2★+ {}", counts.three_plus, counts.two_plus),
        ]
    }

    /// Compact filter-count summary for the inspector label.
    pub fn filter_counts_summary(&self, ratings: &dyn RatingLookup) -> String {
        self.filter_counts_lines(ratings).join(" · ")
    }

    /// True when the current filter or sort reads ratings, so an edit can
    /// move photos into or out of the visible projection.
    fn projection_reads_ratings(&self) -> bool {
        !matches!(self.model.filter, Filter::All) || self.model.sort == SortKey::Rating
    }

    /// True when the full-area viewer is open (PG-113).
    pub fn viewer_open(&self) -> bool {
        self.model.viewer.is_some()
    }

    /// 1-based viewer position and projection length: `(42, 310)`.
    pub fn viewer_position(&self, ratings: &dyn RatingLookup) -> Option<(usize, usize)> {
        let viewer = self.model.viewer?;
        let len = self.model.visible(ratings).len();
        if len == 0 {
            return None;
        }
        Some((viewer.index.min(len - 1) + 1, len))
    }

    /// Photo currently shown by the viewer.
    pub fn viewer_photo(&self, ratings: &dyn RatingLookup) -> Option<&Photo> {
        let viewer = self.model.viewer?;
        let visible = self.model.visible(ratings);
        let index = *visible.get(viewer.index)?;
        self.model.photos.get(index)
    }

    /// Viewer overlay text: `IMG_1234.jpg — 42 / 310`.
    pub fn viewer_label(&self, ratings: &dyn RatingLookup) -> String {
        let name = self
            .viewer_photo(ratings)
            .map(Photo::file_name)
            .unwrap_or_default();
        match self.viewer_position(ratings) {
            Some((position, len)) => format!("{name} — {position} / {len}"),
            None => name,
        }
    }

    /// `42 / 310` for the status line while the viewer is open.
    pub fn viewer_position_label(&self, ratings: &dyn RatingLookup) -> Option<String> {
        self.viewer_position(ratings)
            .map(|(position, len)| format!("{position} / {len}"))
    }

    /// Current viewer fit mode.
    pub fn viewer_fit(&self) -> Option<FitMode> {
        self.model.viewer.map(|viewer| viewer.fit)
    }

    /// True while the slideshow timer runs.
    pub fn slideshow_playing(&self) -> bool {
        self.model.slideshow_playing()
    }

    /// Interval of the running slideshow, or the pending setting.
    pub fn slideshow_interval(&self) -> u32 {
        self.model
            .viewer
            .and_then(|viewer| viewer.slideshow)
            .map(|slideshow| slideshow.interval_secs)
            .unwrap_or(self.slideshow_interval)
    }

    /// Status indicator while playing: `▶ 5 s`.
    pub fn slideshow_indicator(&self) -> Option<String> {
        self.slideshow_playing()
            .then(|| format!("▶ {} s", self.slideshow_interval()))
    }

    /// `End of album — Space to replay` after a non-looping slideshow ended.
    pub fn viewer_hint(&self) -> Option<&'static str> {
        self.end_of_album
            .then_some("End of album — Space to replay")
    }

    /// The sidebar, toolbar, controls, and inspector hide during playback.
    pub fn controls_visible(&self) -> bool {
        !self.slideshow_playing()
    }

    /// Opens the viewer at the selection (or the first photo). No-op when a
    /// viewer is already open or the projection is empty.
    pub fn open_viewer_at_selection(&mut self, ratings: &dyn RatingLookup) -> bool {
        if self.model.viewer.is_some() {
            return false;
        }
        let visible = self.model.visible(ratings);
        if visible.is_empty() {
            return false;
        }
        let position = self
            .model
            .selection
            .as_ref()
            .and_then(|id| {
                visible
                    .iter()
                    .position(|index| &self.model.photos[*index].id == id)
            })
            .unwrap_or(0);
        self.model.open_viewer(position, visible.len());
        self.sync_selection_to_viewer(ratings);
        self.end_of_album = false;
        true
    }

    /// Keeps the grid selection tracking the viewed photo (PRD 5.4: rating
    /// keys act on the current photo in the viewer and slideshow).
    fn sync_selection_to_viewer(&mut self, ratings: &dyn RatingLookup) {
        let Some(viewer) = self.model.viewer else {
            return;
        };
        let visible = self.model.visible(ratings);
        if let Some(index) = visible.get(viewer.index) {
            self.model.selection = Some(self.model.photos[*index].id.clone());
        }
    }

    /// Closes the viewer, selecting the viewed photo and rendering its page.
    pub fn close_viewer_to_selection(&mut self, ratings: &dyn RatingLookup) -> bool {
        let Some(viewer) = self.model.viewer.take() else {
            return false;
        };
        let visible = self.model.visible(ratings);
        if let Some(index) = visible.get(viewer.index) {
            let id = self.model.photos[*index].id.clone();
            self.model.selection = Some(id);
            self.model.page = layout::clamp_page(
                viewer.index / self.tiles_per_page,
                visible.len(),
                self.tiles_per_page,
            );
        }
        self.end_of_album = false;
        true
    }

    /// `Esc`: exits a playing slideshow first, otherwise closes the viewer.
    pub fn viewer_escape(&mut self, ratings: &dyn RatingLookup) -> bool {
        if self.model.viewer.is_none() {
            return false;
        }
        if self.model.slideshow_playing() {
            self.model.slideshow_stop();
            self.end_of_album = false;
            return true;
        }
        self.close_viewer_to_selection(ratings)
    }

    /// Steps the viewer by `delta` with wrap-around; a running slideshow
    /// pauses first (PRD 5.5).
    pub fn viewer_step(&mut self, ratings: &dyn RatingLookup, delta: isize) -> bool {
        if self.model.viewer.is_none() {
            return false;
        }
        if self.model.slideshow_playing() {
            self.model.slideshow_stop();
        }
        self.end_of_album = false;
        let before = self.model.viewer.map(|viewer| viewer.index);
        let len = self.model.visible(ratings).len();
        let stepped = self.model.viewer_step(delta, len);
        self.sync_selection_to_viewer(ratings);
        stepped.is_some() && stepped != before
    }

    /// Jumps the viewer to the first or last photo; pauses a running
    /// slideshow.
    pub fn viewer_jump(&mut self, ratings: &dyn RatingLookup, last: bool) -> bool {
        if self.model.viewer.is_none() {
            return false;
        }
        if self.model.slideshow_playing() {
            self.model.slideshow_stop();
        }
        self.end_of_album = false;
        let len = self.model.visible(ratings).len();
        if len == 0 {
            return false;
        }
        let target = if last { len - 1 } else { 0 };
        let before = self.model.viewer.map(|viewer| viewer.index);
        if let Some(viewer) = self.model.viewer.as_mut() {
            viewer.index = target;
        }
        self.sync_selection_to_viewer(ratings);
        before != Some(target)
    }

    /// Toggles the viewer between fit and 1:1.
    pub fn toggle_viewer_fit(&mut self) -> bool {
        self.model.viewer_toggle_fit().is_some()
    }

    /// Toggles the slideshow: starts at the current photo (opening the
    /// viewer when needed) or stops while playing. After a non-looping
    /// slideshow ended, replay restarts from the first photo.
    pub fn toggle_slideshow(&mut self, ratings: &dyn RatingLookup) -> bool {
        if self.model.slideshow_playing() {
            self.model.slideshow_stop();
            self.end_of_album = false;
            return true;
        }
        if self.model.viewer.is_none() && !self.open_viewer_at_selection(ratings) {
            return false;
        }
        if self.end_of_album {
            if let Some(viewer) = self.model.viewer.as_mut() {
                viewer.index = 0;
            }
        }
        self.end_of_album = false;
        let started = self
            .model
            .slideshow_start(self.slideshow_interval, self.slideshow_loop)
            .is_some();
        self.sync_selection_to_viewer(ratings);
        started
    }

    /// Applies one slideshow timer tick; the end-of-album hint follows the
    /// `Ended` tick.
    pub fn tick_slideshow(&mut self, ratings: &dyn RatingLookup) -> SlideTick {
        let len = self.model.visible(ratings).len();
        let tick = self.model.slideshow_tick(len);
        match tick {
            SlideTick::Ended => self.end_of_album = true,
            SlideTick::Advanced(_) => {
                self.end_of_album = false;
                self.sync_selection_to_viewer(ratings);
            }
            SlideTick::Idle => {}
        }
        tick
    }

    /// Sets the slideshow interval; a running slideshow restarts with it.
    pub fn set_slideshow_interval(&mut self, seconds: u32) -> bool {
        let seconds = seconds.clamp(1, 60);
        if seconds == self.slideshow_interval {
            return false;
        }
        self.slideshow_interval = seconds;
        if self.model.slideshow_playing() {
            self.model.slideshow_start(seconds, self.slideshow_loop);
        }
        true
    }

    /// Sets the slideshow loop flag; a running slideshow restarts with it.
    pub fn set_slideshow_loop(&mut self, looping: bool) -> bool {
        if looping == self.slideshow_loop {
            return false;
        }
        self.slideshow_loop = looping;
        if self.model.slideshow_playing() {
            self.model.slideshow_start(self.slideshow_interval, looping);
        }
        true
    }

    /// Moves the grid selection by `delta` visible positions (clamped) and
    /// renders the page that contains it.
    pub fn move_selection(&mut self, ratings: &dyn RatingLookup, delta: isize) -> bool {
        let visible = self.model.visible(ratings);
        if visible.is_empty() {
            return false;
        }
        let current = self.model.selection.as_ref().and_then(|id| {
            visible
                .iter()
                .position(|index| &self.model.photos[*index].id == id)
        });
        let target = match current {
            Some(position) => {
                (position as isize + delta).clamp(0, visible.len() as isize - 1) as usize
            }
            None => 0,
        };
        let id = self.model.photos[visible[target]].id.clone();
        if self.model.selection.as_ref() == Some(&id) {
            return false;
        }
        self.model.selection = Some(id);
        self.model.page = layout::clamp_page(
            target / self.tiles_per_page,
            visible.len(),
            self.tiles_per_page,
        );
        true
    }

    /// Adopts a new live grid shape after a window resize (B-810). The page
    /// is re-derived so the selected photo stays on screen (or, without a
    /// selection, the photo that led the old page). Returns whether the shape
    /// changed and the grid must be re-rendered.
    pub fn set_grid_shape(
        &mut self,
        ratings: &dyn RatingLookup,
        columns: usize,
        tiles_per_page: usize,
    ) -> bool {
        let columns = columns.max(1);
        let tiles_per_page = tiles_per_page.max(1);
        if self.columns == columns && self.tiles_per_page == tiles_per_page {
            return false;
        }
        let visible = self.model.visible(ratings);
        let anchor = self
            .model
            .selection
            .as_ref()
            .and_then(|id| {
                visible
                    .iter()
                    .position(|index| &self.model.photos[*index].id == id)
            })
            .unwrap_or_else(|| self.model.page.saturating_mul(self.tiles_per_page.max(1)));
        self.columns = columns;
        self.tiles_per_page = tiles_per_page;
        self.model.page =
            layout::clamp_page(anchor / tiles_per_page, visible.len(), tiles_per_page);
        true
    }

    /// Selects the first or last visible photo (`Home`/`End`).
    pub fn select_edge(&mut self, ratings: &dyn RatingLookup, last: bool) -> bool {
        let visible = self.model.visible(ratings);
        if visible.is_empty() {
            return false;
        }
        let target = if last { visible.len() - 1 } else { 0 };
        let id = self.model.photos[visible[target]].id.clone();
        if self.model.selection.as_ref() == Some(&id) {
            return false;
        }
        self.model.selection = Some(id);
        self.model.page = layout::clamp_page(
            target / self.tiles_per_page,
            visible.len(),
            self.tiles_per_page,
        );
        true
    }

    /// Selects the first of `paths` that is visible and pages to it (used
    /// after a drag-and-drop open or copy). Returns whether one was found.
    pub fn select_paths(&mut self, ratings: &dyn RatingLookup, paths: &[PathBuf]) -> bool {
        let visible = self.model.visible(ratings);
        for path in paths {
            let id = PhotoId::from_path(path);
            if let Some(position) = visible
                .iter()
                .position(|&index| self.model.photos[index].id == id)
            {
                self.model.selection = Some(id);
                self.model.page = layout::clamp_page(
                    position / self.tiles_per_page,
                    visible.len(),
                    self.tiles_per_page,
                );
                return true;
            }
        }
        false
    }

    /// `Esc` on the grid: clears the search first, then the selection.
    pub fn clear_search_or_selection(&mut self) -> bool {
        if !self.model.search.is_empty() {
            self.model.search.clear();
            self.reset_projection();
            return true;
        }
        self.model.selection.take().is_some()
    }

    /// Maps a normalized key to an intent for the current mode: the viewer
    /// when it is open, otherwise the grid. Accelerators (`Ctrl+O`,
    /// `Ctrl+R`, `Ctrl+F`) are host-level actions and return `None`.
    pub fn key_command(&self, key: NavKey) -> Option<KeyCommand> {
        if self.model.viewer.is_some() {
            return match key {
                NavKey::Left => Some(KeyCommand::Shell(ShellCommand::ViewerPrev)),
                NavKey::Right => Some(KeyCommand::Shell(ShellCommand::ViewerNext)),
                NavKey::Home => Some(KeyCommand::Shell(ShellCommand::ViewerFirst)),
                NavKey::End => Some(KeyCommand::Shell(ShellCommand::ViewerLast)),
                NavKey::Space => Some(KeyCommand::Shell(ShellCommand::ToggleSlideshow)),
                NavKey::Escape => Some(KeyCommand::Shell(ShellCommand::ViewerEscape)),
                NavKey::Digit(rating) => Some(KeyCommand::Rate(rating)),
                NavKey::Favorite => Some(KeyCommand::ToggleFavorite),
                _ => None,
            };
        }
        match key {
            NavKey::Left => Some(KeyCommand::Shell(ShellCommand::MoveSelection(-1))),
            NavKey::Right => Some(KeyCommand::Shell(ShellCommand::MoveSelection(1))),
            NavKey::Up => Some(KeyCommand::Shell(ShellCommand::MoveSelection(
                -(self.columns.max(1) as isize),
            ))),
            NavKey::Down => Some(KeyCommand::Shell(ShellCommand::MoveSelection(
                self.columns.max(1) as isize,
            ))),
            NavKey::Home => Some(KeyCommand::Shell(ShellCommand::SelectFirst)),
            NavKey::End => Some(KeyCommand::Shell(ShellCommand::SelectLast)),
            NavKey::PageUp => Some(KeyCommand::Shell(ShellCommand::PrevPage)),
            NavKey::PageDown => Some(KeyCommand::Shell(ShellCommand::NextPage)),
            NavKey::Enter => Some(KeyCommand::Shell(ShellCommand::OpenViewer)),
            NavKey::Escape => Some(KeyCommand::Shell(ShellCommand::ClearSearchOrSelection)),
            NavKey::Digit(rating) => Some(KeyCommand::Rate(rating)),
            NavKey::Favorite => Some(KeyCommand::ToggleFavorite),
            _ => None,
        }
    }

    /// Page indicator for the toolbar: `Page 2 / 5`.
    pub fn page_label(&self, ratings: &dyn RatingLookup) -> String {
        let count = self.visible_page_count(ratings);
        let visible = self.model.visible(ratings).len();
        let page = layout::clamp_page(self.model.page, visible, self.tiles_per_page);
        format!("Page {} / {}", page + 1, count)
    }

    /// Window title: the application name plus the open folder.
    pub fn title(&self) -> String {
        match &self.root {
            Some(root) => {
                let folder = root
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| root.display().to_string());
                format!("Photo Gallery - {folder}")
            }
            None => "Photo Gallery".to_owned(),
        }
    }

    /// Status bar text: totals, the current page, and the selection.
    pub fn status_line(&self, ratings: &dyn RatingLookup) -> String {
        if self.root.is_none() && self.model.photos.is_empty() {
            return "No folder open - use File > Open Folder (Ctrl+O)".to_owned();
        }
        // "Shown" is the number of tiles on the current page, not the
        // number of photos that match the filter (those are still counted
        // in the leading "{n} photos" total and in the page label).
        let shown = self.page_positions(ratings).len();
        let unreadable_str = if self.unreadable_count > 0 {
            format!(" · {} unreadable", self.unreadable_count)
        } else {
            String::new()
        };
        let mut status = format!(
            "{} photos · {} shown{unreadable_str} · {}",
            self.model.photos.len(),
            shown,
            self.page_label(ratings)
        );
        if let Some(photo) = self.model.selected() {
            status.push_str(&format!(" · {} selected", photo.file_name()));
        }
        if let Some(indicator) = self.slideshow_indicator() {
            status.push_str(&format!(" · {indicator}"));
        }
        if let Some(position) = self.viewer_position_label(ratings) {
            status.push_str(&format!(" · {position}"));
        }
        status
    }

    /// True when `path` is the open root (used by tests and the host).
    pub fn root_is(&self, path: &Path) -> bool {
        self.root.as_deref() == Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo_gallery::library::{Album, Photo, PhotoId};
    use std::collections::{BTreeMap, BTreeSet};

    fn photo(name: &str, size: u64, modified: Option<u64>) -> Photo {
        Photo::from_parts(Path::new(name), size, modified)
    }

    /// Ten photos named `00.jpg`..`09.jpg` (sizes ascending, mtimes ascending).
    fn state() -> ShellState {
        let mut state = ShellState::new(4);
        state.root = Some(PathBuf::from("/photos"));
        state.model.apply_scan(
            (0..10)
                .map(|index| photo(&format!("/photos/{index:02}.jpg"), index + 1, Some(index)))
                .collect(),
        );
        state
    }

    #[derive(Default)]
    struct Ratings(BTreeMap<String, u8>, BTreeSet<String>);

    impl RatingLookup for Ratings {
        fn rating(&self, id: &PhotoId) -> u8 {
            self.0.get(id.as_str()).copied().unwrap_or(0)
        }

        fn is_favorite(&self, id: &PhotoId) -> bool {
            self.1.iter().any(|favorite| favorite == id.as_str())
        }
    }

    impl RatingEdit for Ratings {
        fn set_rating(&mut self, id: &PhotoId, rating: u8) {
            let rating = rating.min(MAX_RATING);
            if rating == 0 {
                self.0.remove(id.as_str());
            } else {
                self.0.insert(id.0.clone(), rating);
            }
        }

        fn set_favorite(&mut self, id: &PhotoId, favorite: bool) {
            if favorite {
                self.1.insert(id.0.clone());
            } else {
                self.1.remove(id.as_str());
            }
        }
    }

    #[test]
    fn set_grid_shape_keeps_the_selection_visible_and_rows_follow_columns() {
        // B-810: a window resize changes the live grid shape.
        let ratings = Ratings::default();
        let mut state = state();
        assert_eq!(state.columns, GRID_COLUMNS);
        assert!(!state.set_grid_shape(&ratings, GRID_COLUMNS, 4));

        state.model.page = 1;
        state.apply(&ratings, ShellCommand::SelectPageRow(3));
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("07.jpg".to_owned())
        );

        // Growing to a 3x3 page keeps photo 07 on screen (page 2 of 9-tile pages).
        assert!(state.set_grid_shape(&ratings, 3, 9));
        assert_eq!((state.columns, state.tiles_per_page), (3, 9));
        assert_eq!(state.model.page, 0);
        assert!(state.page_names(&ratings).contains(&"07.jpg".to_owned()));
        assert_eq!(
            state.key_command(NavKey::Down),
            Some(KeyCommand::Shell(ShellCommand::MoveSelection(3)))
        );

        // Shrinking to 2-tile pages lands on the page holding the selection.
        assert!(state.set_grid_shape(&ratings, 1, 2));
        assert_eq!(state.model.page, 3);
        assert!(state.page_names(&ratings).contains(&"07.jpg".to_owned()));

        // Without a selection the photo that led the old page stays visible.
        state.model.selection = None;
        assert!(state.set_grid_shape(&ratings, 5, 5));
        assert_eq!(state.model.page, 1);
        assert!(state.page_names(&ratings).contains(&"06.jpg".to_owned()));
    }

    #[test]
    fn open_folder_resets_projection_and_requests_a_scan() {
        let mut state = state();
        state.model.search = "00".to_owned();
        state.model.filter = Filter::Favorites;
        state.model.page = 2;
        let effects = state.apply(&Ratings::default(), ShellCommand::OpenFolder("/new".into()));
        assert_eq!(effects.scan, Some(PathBuf::from("/new")));
        assert!(effects.dirty);
        assert_eq!(state.root, Some(PathBuf::from("/new")));
        assert!(state.model.search.is_empty());
        assert_eq!(state.model.filter, Filter::All);
        assert_eq!(state.model.page, 0);
        assert!(state.root_is(Path::new("/new")));
    }

    #[test]
    fn open_album_scans_the_album_root_and_ignores_missing_rows() {
        let mut state = state();
        state.model.albums = vec![Album::new("Vacation", "/albums/vacation")];
        let effects = state.apply(&Ratings::default(), ShellCommand::OpenAlbum(0));
        assert_eq!(effects.scan, Some(PathBuf::from("/albums/vacation")));
        let effects = state.apply(&Ratings::default(), ShellCommand::OpenAlbum(3));
        assert_eq!(effects, ShellEffects::default(), "no such album: no-op");
    }

    #[test]
    fn rescan_reuses_the_root_and_no_ops_without_one() {
        let mut state = state();
        let effects = state.apply(&Ratings::default(), ShellCommand::Rescan);
        assert_eq!(effects.scan, Some(PathBuf::from("/photos")));
        assert!(effects.dirty);

        let mut fresh = ShellState::new(4);
        let effects = fresh.apply(&Ratings::default(), ShellCommand::Rescan);
        assert_eq!(effects, ShellEffects::default());
    }

    #[test]
    fn paging_commands_clamp_and_report_dirt() {
        let mut state = state();
        let ratings = Ratings::default();
        assert_eq!(state.page_label(&ratings), "Page 1 / 3");

        let effects = state.apply(&ratings, ShellCommand::PrevPage);
        assert!(!effects.dirty, "already on the first page");

        let effects = state.apply(&ratings, ShellCommand::NextPage);
        assert!(effects.dirty);
        assert_eq!(state.model.page, 1);

        let effects = state.apply(&ratings, ShellCommand::NextPage);
        assert!(effects.dirty);
        assert_eq!(state.model.page, 2);
        assert_eq!(state.page_label(&ratings), "Page 3 / 3");

        let effects = state.apply(&ratings, ShellCommand::NextPage);
        assert!(!effects.dirty, "clamped at the last page");
        assert_eq!(state.model.page, 2);

        state.apply(&ratings, ShellCommand::FirstPage);
        assert_eq!(state.model.page, 0);
        state.apply(&ratings, ShellCommand::LastPage);
        assert_eq!(state.model.page, 2);
        assert_eq!(state.page_label(&ratings), "Page 3 / 3");
    }

    #[test]
    fn select_page_row_selects_by_visible_position() {
        let mut state = state();
        let ratings = Ratings::default();
        assert!(state.apply(&ratings, ShellCommand::SelectPageRow(0)).dirty);
        assert_eq!(
            state.model.selection,
            Some(PhotoId("/photos/00.jpg".to_owned()))
        );
        assert!(state.apply(&ratings, ShellCommand::SelectPageRow(3)).dirty);
        assert_eq!(
            state.model.selection,
            Some(PhotoId("/photos/03.jpg".to_owned()))
        );
        assert!(
            !state.apply(&ratings, ShellCommand::SelectPageRow(3)).dirty,
            "re-selecting the same row is not dirty"
        );
        assert!(
            !state.apply(&ratings, ShellCommand::SelectPageRow(9)).dirty,
            "rows beyond the page are ignored"
        );
        assert!(
            !state.apply(&ratings, ShellCommand::SelectPageRow(4)).dirty,
            "the next page's first row is not on this page"
        );

        // Page 2 row 0 is photo 04.
        state.apply(&ratings, ShellCommand::NextPage);
        assert!(state.apply(&ratings, ShellCommand::SelectPageRow(0)).dirty);
        assert_eq!(
            state.model.selection,
            Some(PhotoId("/photos/04.jpg".to_owned()))
        );
    }

    #[test]
    fn selection_is_tracked_per_page_and_survives_filtering() {
        let mut state = state();
        let ratings = Ratings(
            [("/photos/02.jpg".to_owned(), 5)].into_iter().collect(),
            BTreeSet::new(),
        );
        state.apply(&ratings, ShellCommand::SelectPageRow(2));
        assert!(
            state
                .apply(&ratings, ShellCommand::SetFilter(Filter::MinRating(5)))
                .dirty
        );
        assert_eq!(state.model.page, 0, "filtering returns to the first page");
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("02.jpg".to_owned()),
            "the selection still resolves through the filter"
        );
    }

    #[test]
    fn search_resets_the_page_and_names_follow_the_projection() {
        let mut state = state();
        let ratings = Ratings::default();
        state.apply(&ratings, ShellCommand::LastPage);
        assert_eq!(state.model.page, 2);

        let effects = state.apply(&ratings, ShellCommand::SetSearch("01".to_owned()));
        assert!(effects.dirty);
        assert_eq!(state.model.page, 0);
        assert_eq!(state.page_names(&ratings), vec!["01.jpg".to_owned()]);
        assert!(!state.apply(&ratings, ShellCommand::NextPage).dirty);

        state.apply(&ratings, ShellCommand::SetSearch(String::new()));
        assert_eq!(
            state.page_names(&ratings),
            vec!["00.jpg", "01.jpg", "02.jpg", "03.jpg"],
            "clearing the search restores the first page"
        );
    }

    #[test]
    fn sort_commands_toggle_descending_and_recent_first() {
        let mut state = state();
        let ratings = Ratings::default();
        state.apply(&ratings, ShellCommand::SetSort(SortKey::Size));
        assert_eq!(state.page_names(&ratings)[0], "00.jpg");
        state.apply(&ratings, ShellCommand::SetSortDescending(true));
        assert_eq!(state.page_names(&ratings)[0], "09.jpg");

        state.apply(&ratings, ShellCommand::ShowRecentlyModified);
        assert_eq!(state.model.sort, SortKey::Modified);
        assert!(state.model.sort_descending);
        assert_eq!(state.page_names(&ratings)[0], "09.jpg");
    }

    #[test]
    fn collections_map_to_filter_and_sort_commands() {
        assert_eq!(collection_for_row(0), None, "root row has no collection");
        assert_eq!(
            collection_for_row(1),
            Some(Collection::AllPhotos),
            "first child is All Photos"
        );
        assert_eq!(collection_row(Collection::AllPhotos), 1);
        assert_eq!(
            collection_for_row(3),
            Some(Collection::TopRated),
            "children follow Collection::ALL order"
        );
        assert_eq!(
            Collection::TopRated.command(),
            ShellCommand::SetFilter(Filter::MinRating(4))
        );
        assert_eq!(
            Collection::RecentlyModified.command(),
            ShellCommand::ShowRecentlyModified
        );
        assert_eq!(
            collection_for_row(9),
            None,
            "beyond the tree: no collection"
        );

        let items = collection_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, COLLECTION_ROOT);
        assert_eq!(items[0].children.len(), Collection::ALL.len());

        let mut state = state();
        let ratings = Ratings(
            [("/photos/05.jpg".to_owned(), 5)].into_iter().collect(),
            BTreeSet::new(),
        );
        state.apply(&ratings, Collection::TopRated.command());
        assert_eq!(state.page_names(&ratings), vec!["05.jpg".to_owned()]);
    }

    #[test]
    fn filtering_can_shrink_the_page_count_and_page_label() {
        let mut state = state();
        let ratings = Ratings(
            [("/photos/05.jpg".to_owned(), 5)].into_iter().collect(),
            BTreeSet::new(),
        );
        state.apply(&ratings, ShellCommand::LastPage);
        assert_eq!(state.model.page, 2);

        let effects = state.apply(&ratings, ShellCommand::SetFilter(Filter::MinRating(5)));
        assert!(effects.dirty);
        assert_eq!(state.model.page, 0, "the filter resets to the first page");
        assert_eq!(state.visible_page_count(&ratings), 1);
        assert_eq!(state.page_label(&ratings), "Page 1 / 1");
        assert!(!state.apply(&ratings, ShellCommand::NextPage).dirty);

        state.apply(&ratings, ShellCommand::SetFilter(Filter::All));
        assert_eq!(state.visible_page_count(&ratings), 3);
    }

    #[test]
    fn status_line_and_title_report_the_shell_state() {
        let empty = ShellState::new(4);
        assert_eq!(
            empty.status_line(&Ratings::default()),
            "No folder open - use File > Open Folder (Ctrl+O)"
        );
        assert_eq!(empty.title(), "Photo Gallery");

        let mut state = state();
        let ratings = Ratings::default();
        assert_eq!(
            state.status_line(&ratings),
            "10 photos · 4 shown · Page 1 / 3"
        );
        state.apply(&ratings, ShellCommand::SelectPageRow(1));
        assert_eq!(
            state.status_line(&ratings),
            "10 photos · 4 shown · Page 1 / 3 · 01.jpg selected"
        );
        state.apply(&ratings, ShellCommand::SetFilter(Filter::MinRating(5)));
        assert_eq!(
            state.status_line(&ratings),
            "10 photos · 0 shown · Page 1 / 1 · 01.jpg selected"
        );
        assert_eq!(state.title(), "Photo Gallery - photos");

        // B-1473: Unreadable count reported when greater than 0
        state.unreadable_count = 2;
        state.apply(&ratings, ShellCommand::SetFilter(Filter::All));
        assert_eq!(
            state.status_line(&ratings),
            "10 photos · 4 shown · 2 unreadable · Page 1 / 3 · 01.jpg selected"
        );
    }

    #[test]
    fn tile_fit_defaults_to_cover_and_set_tile_fit_updates_it() {
        let mut state = state();
        assert_eq!(state.tile_fit, ImageFit::Cover, "tiles fill their cells");
        let effects = state.apply(
            &Ratings::default(),
            ShellCommand::SetTileFit(ImageFit::Contain),
        );
        assert!(effects.dirty);
        assert_eq!(state.tile_fit, ImageFit::Contain);
        assert_eq!(
            DEFAULT_TILES_PER_PAGE,
            GRID_COLUMNS * GRID_ROWS,
            "the grid constant and page size agree"
        );
    }

    #[test]
    fn filter_and_sort_indices_round_trip() {
        for index in 0..FILTER_LABELS.len() {
            assert_eq!(
                filter_index(filter_for_index(index)),
                index,
                "filter combo index {index} round-trips"
            );
        }
        assert_eq!(
            filter_index(Filter::MinRating(1)),
            0,
            "unrepresentable ratings fall back to All Photos"
        );
        for index in 0..SORT_LABELS.len() {
            assert_eq!(
                sort_index(sort_for_index(index)),
                index,
                "sort combo index {index} round-trips"
            );
        }
        assert_eq!(filter_combo_label(), FILTER_LABELS.join("|"));
        assert_eq!(sort_combo_label(), SORT_LABELS.join("|"));
    }

    #[test]
    fn inspector_reports_metadata_stars_and_favorite() {
        let mut state = state();
        let mut ratings = Ratings::default();
        assert_eq!(state.inspector(&ratings), None, "no selection: no snapshot");

        state.apply(&ratings, ShellCommand::SelectPageRow(1));
        let info = state.inspector(&ratings).expect("selection snapshot");
        assert_eq!(info.name, "01.jpg");
        assert_eq!(info.path, "/photos/01.jpg");
        assert_eq!(info.size, "2 B");
        assert_eq!(info.modified, "1970-01-01 00:00 UTC");
        assert_eq!(info.rating, 0);
        assert_eq!(info.stars, "☆☆☆☆☆");
        assert!(!info.favorite);
        assert_eq!(info.announcement(), "01.jpg, 0 stars");

        ratings.0.insert("/photos/01.jpg".to_owned(), 4);
        ratings.1.insert("/photos/01.jpg".to_owned());
        let info = state.inspector(&ratings).expect("rated snapshot");
        assert_eq!(info.rating, 4);
        assert_eq!(info.stars, "★★★★☆");
        assert!(info.favorite);
        assert_eq!(info.announcement(), "01.jpg, 4 stars, favorite");
    }

    #[test]
    fn rating_and_favorite_edits_update_the_store_and_respect_projection() {
        let mut state = state();
        let mut ratings = Ratings::default();
        assert_eq!(
            state.rate_selection(&mut ratings, 3),
            RatingEffects::default(),
            "no selection: rating is a no-op"
        );
        assert_eq!(
            state.set_favorite_selection(&mut ratings, true),
            RatingEffects::default(),
            "no selection: favorite is a no-op"
        );

        state.apply(&ratings, ShellCommand::SelectPageRow(2));
        let effects = state.rate_selection(&mut ratings, 3);
        assert!(
            effects.changed && !effects.dirty,
            "All + name sort ignores ratings, so the grid is not dirtied"
        );
        assert_eq!(ratings.0.get("/photos/02.jpg"), Some(&3));
        assert_eq!(
            state.rate_selection(&mut ratings, 3),
            RatingEffects::default(),
            "re-rating to the same value is not a change"
        );
        assert_eq!(
            state.inspector(&ratings).map(|info| info.stars),
            Some("★★★☆☆".to_owned())
        );

        let favorited = state.set_favorite_selection(&mut ratings, true);
        assert!(favorited.changed && !favorited.dirty);
        assert!(ratings.1.contains("/photos/02.jpg"));
        assert_eq!(
            state.set_favorite_selection(&mut ratings, true),
            RatingEffects::default(),
            "setting the same favorite value is not a change"
        );

        state.apply(&ratings, ShellCommand::SetSort(SortKey::Rating));
        let effects = state.rate_selection(&mut ratings, 5);
        assert!(
            effects.changed && effects.dirty,
            "rating-sorted projections depend on the edit"
        );
        let effects = state.rate_selection(&mut ratings, 0);
        assert!(effects.changed && effects.dirty, "clearing is a change");
        assert_eq!(ratings.0.get("/photos/02.jpg"), None);

        state.apply(&ratings, ShellCommand::SetFilter(Filter::Favorites));
        let effects = state.set_favorite_selection(&mut ratings, false);
        assert!(
            effects.changed && effects.dirty,
            "favorites-filtered projections depend on favorite edits"
        );
        assert!(!ratings.1.contains("/photos/02.jpg"));
    }

    #[test]
    fn filter_counts_track_the_store_and_format_a_summary() {
        let state = state();
        let mut ratings = Ratings::default();
        let counts = state.filter_counts(&ratings);
        assert_eq!(counts.all, 10);
        assert_eq!(counts.favorites, 0);
        assert_eq!(counts.five, 0);
        assert_eq!(counts.four_plus, 0);
        assert_eq!(counts.three_plus, 0);
        assert_eq!(counts.two_plus, 0);
        assert_eq!(
            state.filter_counts_summary(&ratings),
            "All 10 · Favorites 0 · 5★ 0 · 4★+ 0 · 3★+ 0 · 2★+ 0"
        );

        ratings.0.insert("/photos/00.jpg".to_owned(), 5);
        ratings.0.insert("/photos/01.jpg".to_owned(), 4);
        ratings.0.insert("/photos/02.jpg".to_owned(), 2);
        ratings.1.insert("/photos/03.jpg".to_owned());
        let counts = state.filter_counts(&ratings);
        assert_eq!(counts.five, 1);
        assert_eq!(counts.four_plus, 2);
        assert_eq!(counts.three_plus, 2);
        assert_eq!(counts.two_plus, 3);
        assert_eq!(counts.favorites, 1);
        assert_eq!(counts.for_index(1), 1);
        assert_eq!(counts.for_index(2), 1);
        assert_eq!(counts.for_index(5), 3);
        assert_eq!(counts.for_index(9), 10, "out-of-range falls back to All");
        assert_eq!(
            state.filter_counts_summary(&ratings),
            "All 10 · Favorites 1 · 5★ 1 · 4★+ 2 · 3★+ 2 · 2★+ 3"
        );
    }

    #[test]
    fn filter_count_lines_are_three_short_single_lines_that_join_to_the_summary() {
        // B-461: the inspector renders three single-line labels that fit a
        // narrow column; the single-line summary is the same information
        // joined with the separator, so the two forms can never drift.
        let state = state();
        let mut ratings = Ratings::default();
        ratings.0.insert("/photos/00.jpg".to_owned(), 5);
        ratings.1.insert("/photos/01.jpg".to_owned());

        let lines = state.filter_counts_lines(&ratings);
        assert_eq!(lines[0], "All 10 · Favorites 1");
        assert_eq!(lines[1], "5★ 1 · 4★+ 1");
        assert_eq!(lines[2], "3★+ 1 · 2★+ 1");
        assert!(lines.iter().all(|line| !line.contains('\n')));
        assert_eq!(lines.join(" · "), state.filter_counts_summary(&ratings));
    }

    #[test]
    fn size_modified_and_star_formatters_are_stable() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(2048), "2.0 KB");
        assert_eq!(format_size(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(format_size(2 * 1024 * 1024 * 1024), "2.0 GB");

        assert_eq!(format_modified(None), "unknown");
        assert_eq!(format_modified(Some(0)), "1970-01-01 00:00 UTC");
        assert_eq!(format_modified(Some(1_700_000_000)), "2023-11-14 22:13 UTC");

        assert_eq!(rating_stars(0), "☆☆☆☆☆");
        assert_eq!(rating_stars(3), "★★★☆☆");
        assert_eq!(rating_stars(5), "★★★★★");
        assert_eq!(rating_stars(9), "★★★★★", "out-of-range clamps");
    }

    #[test]
    fn viewer_opens_at_the_selection_steps_with_wrap_and_escapes_back() {
        let mut state = state();
        let ratings = Ratings::default();
        assert_eq!(state.viewer_position(&ratings), None);
        assert!(!state.viewer_escape(&ratings), "no viewer: Esc is a no-op");

        state.apply(&ratings, ShellCommand::SelectPageRow(2));
        let effects = state.apply(&ratings, ShellCommand::OpenViewer);
        assert!(effects.viewer && !effects.dirty, "viewer state changed");
        assert!(state.viewer_open());
        assert_eq!(state.viewer_position(&ratings), Some((3, 10)));
        assert_eq!(state.viewer_label(&ratings), "02.jpg — 3 / 10");
        assert_eq!(state.viewer_fit(), Some(FitMode::Fit));
        assert!(
            !state.apply(&ratings, ShellCommand::OpenViewer).viewer,
            "already open: no change"
        );

        assert!(state.viewer_step(&ratings, 1));
        assert_eq!(state.viewer_label(&ratings), "03.jpg — 4 / 10");
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("03.jpg".to_owned()),
            "the selection tracks the viewer so rating keys act on it"
        );
        assert!(state.viewer_step(&ratings, -3));
        assert_eq!(
            state.viewer_label(&ratings),
            "00.jpg — 1 / 10",
            "steps wrap both ways"
        );
        assert!(state.viewer_jump(&ratings, true));
        assert_eq!(state.viewer_position(&ratings), Some((10, 10)));
        assert!(state.viewer_step(&ratings, 1));
        assert_eq!(
            state.viewer_label(&ratings),
            "00.jpg — 1 / 10",
            "next wraps at the end"
        );
        assert!(state.toggle_viewer_fit());
        assert_eq!(state.viewer_fit(), Some(FitMode::Actual));
        assert!(state.toggle_viewer_fit());
        assert_eq!(state.viewer_fit(), Some(FitMode::Fit));

        let effects = state.apply(&ratings, ShellCommand::ViewerEscape);
        assert!(effects.viewer);
        assert!(!state.viewer_open());
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("00.jpg".to_owned()),
            "closing selects the viewed photo"
        );
        assert_eq!(state.model.page, 0, "and renders its page");
        assert!(!state.viewer_escape(&ratings), "closing twice is a no-op");
    }

    #[test]
    fn slideshow_toggles_ticks_and_reports_the_end_of_the_album() {
        let mut state = state();
        let ratings = Ratings::default();
        assert_eq!(state.slideshow_indicator(), None);
        assert!(state.viewer_hint().is_none());

        assert!(
            state.toggle_slideshow(&ratings),
            "starts from nothing after opening the viewer"
        );
        assert!(state.viewer_open());
        assert!(state.slideshow_playing());
        assert_eq!(state.slideshow_interval(), 5);
        assert_eq!(state.slideshow_indicator().as_deref(), Some("▶ 5 s"));
        assert!(!state.controls_visible(), "controls hide during playback");

        assert_eq!(state.tick_slideshow(&ratings), SlideTick::Advanced(1));
        assert_eq!(state.viewer_position(&ratings), Some((2, 10)));
        assert!(
            state.viewer_step(&ratings, 1),
            "stepping works while playing"
        );
        assert!(!state.slideshow_playing(), "navigation pauses playback");
        assert!(state.controls_visible());

        state.set_slideshow_loop(false);
        state.viewer_jump(&ratings, true);
        assert!(state.toggle_slideshow(&ratings));
        assert_eq!(
            state.tick_slideshow(&ratings),
            SlideTick::Ended,
            "non-looping slideshow ends at the last photo"
        );
        assert!(!state.slideshow_playing());
        assert_eq!(state.viewer_hint(), Some("End of album — Space to replay"));

        assert!(state.toggle_slideshow(&ratings), "Space replays");
        assert_eq!(
            state.viewer_position(&ratings),
            Some((1, 10)),
            "replay restarts from the first photo"
        );
        assert!(state.viewer_hint().is_none());

        state.set_slideshow_loop(true);
        state.viewer_jump(&ratings, true);
        assert!(state.toggle_slideshow(&ratings));
        assert_eq!(
            state.tick_slideshow(&ratings),
            SlideTick::Advanced(0),
            "looping slideshow wraps"
        );
        assert!(
            state.viewer_escape(&ratings),
            "Esc exits the slideshow first"
        );
        assert!(!state.slideshow_playing());
        assert!(state.viewer_open());
        assert!(
            state.viewer_escape(&ratings),
            "a second Esc closes the viewer"
        );
        assert!(!state.viewer_open());
    }

    #[test]
    fn slideshow_interval_and_loop_setters_restart_a_running_slideshow() {
        let mut state = state();
        let ratings = Ratings::default();
        assert_eq!(state.slideshow_interval, 5);
        assert_eq!(slideshow_interval_label(), "2 s|5 s|10 s");
        assert_eq!(interval_index(2), 0);
        assert_eq!(interval_index(9), 1, "unknown intervals fall back to 5 s");
        assert_eq!(interval_for_index(2), 10);
        assert_eq!(interval_for_index(9), 5);
        assert!(state.set_slideshow_interval(2));
        assert!(!state.set_slideshow_interval(2), "same value: no change");
        assert!(state.toggle_slideshow(&ratings));
        assert!(state.set_slideshow_interval(10));
        assert_eq!(state.slideshow_interval(), 10, "restarts with the interval");
        assert!(state.set_slideshow_loop(false));
        assert_eq!(state.slideshow_interval(), 10, "loop change keeps it");
        assert!(!state.set_slideshow_loop(false), "same value: no change");
    }

    #[test]
    fn grid_keys_move_the_selection_and_clear_state() {
        let mut state = state();
        let ratings = Ratings::default();
        state.apply(&ratings, ShellCommand::SelectPageRow(0));
        assert_eq!(
            state.key_command(NavKey::Right),
            Some(KeyCommand::Shell(ShellCommand::MoveSelection(1)))
        );
        state.apply(&ratings, ShellCommand::MoveSelection(1));
        state.apply(&ratings, ShellCommand::MoveSelection(1));
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("02.jpg".to_owned())
        );

        state.apply(&ratings, ShellCommand::MoveSelection(GRID_COLUMNS as isize));
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("06.jpg".to_owned()),
            "down moves a grid row"
        );
        assert_eq!(state.model.page, 1, "and renders the next page");
        state.apply(
            &ratings,
            ShellCommand::MoveSelection(-(GRID_COLUMNS as isize)),
        );
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("02.jpg".to_owned())
        );
        assert_eq!(state.model.page, 0);

        assert!(state.select_edge(&ratings, true));
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("09.jpg".to_owned())
        );
        assert_eq!(state.model.page, 2);
        assert!(state.select_edge(&ratings, false));
        assert_eq!(
            state.model.selected().map(Photo::file_name),
            Some("00.jpg".to_owned())
        );
        assert!(!state.move_selection(&ratings, -1), "clamped at the start");

        state.model.search = "0".to_owned();
        assert!(state.clear_search_or_selection(), "Esc clears the search");
        assert!(state.model.search.is_empty());
        assert!(state.model.selection.is_some());
        assert!(state.clear_search_or_selection(), "then the selection");
        assert!(state.model.selection.is_none());
        assert!(!state.clear_search_or_selection(), "then nothing");
    }

    #[test]
    fn navigation_keys_normalize_across_backends() {
        assert_eq!(nav_key("U+0025", false), Some(NavKey::Left));
        assert_eq!(nav_key("Left", false), Some(NavKey::Left));
        assert_eq!(nav_key("U+0027", false), Some(NavKey::Right));
        assert_eq!(nav_key("U+0026", false), Some(NavKey::Up));
        assert_eq!(nav_key("Down", false), Some(NavKey::Down));
        assert_eq!(nav_key("U+000D", false), Some(NavKey::Enter));
        assert_eq!(nav_key("Return", false), Some(NavKey::Enter));
        assert_eq!(nav_key("space", false), Some(NavKey::Space));
        assert_eq!(nav_key("Escape", false), Some(NavKey::Escape));
        assert_eq!(nav_key("Home", false), Some(NavKey::Home));
        assert_eq!(nav_key("U+0023", false), Some(NavKey::End));
        assert_eq!(nav_key("Page_Up", false), Some(NavKey::PageUp));
        assert_eq!(nav_key("U+0022", false), Some(NavKey::PageDown));
        assert_eq!(nav_key("U+0035", false), Some(NavKey::Digit(5)));
        assert_eq!(nav_key("3", false), Some(NavKey::Digit(3)));
        assert_eq!(nav_key("U+0046", false), Some(NavKey::Favorite));
        assert_eq!(nav_key("f", false), Some(NavKey::Favorite));
        assert_eq!(nav_key("f", true), Some(NavKey::FocusSearch));
        assert_eq!(nav_key("U+004F", true), Some(NavKey::OpenFolder));
        assert_eq!(nav_key("o", false), None, "Ctrl+O only");
        assert_eq!(nav_key("U+0074", false), Some(NavKey::Rescan));
        assert_eq!(nav_key("F5", false), Some(NavKey::Rescan));
        assert_eq!(nav_key("z", false), None);
    }

    #[test]
    fn key_commands_follow_the_viewer_and_grid_modes() {
        let mut state = state();
        let ratings = Ratings::default();
        assert_eq!(
            state.key_command(NavKey::Enter),
            Some(KeyCommand::Shell(ShellCommand::OpenViewer))
        );
        assert_eq!(
            state.key_command(NavKey::PageDown),
            Some(KeyCommand::Shell(ShellCommand::NextPage))
        );

        state.open_viewer_at_selection(&ratings);
        assert_eq!(
            state.key_command(NavKey::Left),
            Some(KeyCommand::Shell(ShellCommand::ViewerPrev))
        );
        assert_eq!(
            state.key_command(NavKey::Space),
            Some(KeyCommand::Shell(ShellCommand::ToggleSlideshow))
        );
        assert_eq!(
            state.key_command(NavKey::Digit(4)),
            Some(KeyCommand::Rate(4))
        );
        assert_eq!(
            state.key_command(NavKey::Favorite),
            Some(KeyCommand::ToggleFavorite)
        );
        assert_eq!(
            state.key_command(NavKey::Up),
            None,
            "vertical keys do not apply in the viewer"
        );
        assert_eq!(
            state.key_command(NavKey::OpenFolder),
            None,
            "accelerators are host-level actions"
        );
    }

    #[test]
    fn status_line_reports_the_viewer_and_slideshow() {
        let mut state = state();
        let ratings = Ratings::default();
        state.apply(&ratings, ShellCommand::SelectPageRow(0));
        state.apply(&ratings, ShellCommand::OpenViewer);
        assert_eq!(
            state.status_line(&ratings),
            "10 photos · 4 shown · Page 1 / 3 · 00.jpg selected · 1 / 10"
        );
        state.toggle_slideshow(&ratings);
        assert_eq!(
            state.status_line(&ratings),
            "10 photos · 4 shown · Page 1 / 3 · 00.jpg selected · ▶ 5 s · 1 / 10"
        );
    }
}
