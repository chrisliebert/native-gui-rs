//! Gallery state: filter/search/sort, selection, paging, viewer and the
//! slideshow machine (PG-110, B-238).

use super::library::{Album, Photo, PhotoId};

/// Rating/favorite lookups the model needs without owning the store.
pub trait RatingLookup {
    fn rating(&self, id: &PhotoId) -> u8;
    fn is_favorite(&self, id: &PhotoId) -> bool;
}

/// A lookup where every photo is unrated and not a favorite.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoRatings;

impl RatingLookup for NoRatings {
    fn rating(&self, _id: &PhotoId) -> u8 {
        0
    }

    fn is_favorite(&self, _id: &PhotoId) -> bool {
        false
    }
}

/// Which photos the grid shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Favorites,
    MinRating(u8),
}

/// Primary sort key; ties fall back to the file name for a stable order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Name,
    Modified,
    Size,
    Rating,
}

/// Viewer fit mode (`1:1` is the natural-size toggle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FitMode {
    #[default]
    Fit,
    Actual,
}

/// Slideshow controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlideshowState {
    pub playing: bool,
    pub interval_secs: u32,
    pub looping: bool,
}

/// Slice of slideshow state carried by the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewerState {
    /// Position in the current visible projection.
    pub index: usize,
    pub fit: FitMode,
    pub slideshow: Option<SlideshowState>,
}

/// What one slideshow timer tick did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideTick {
    /// Advanced to the next position (wrapping when looping).
    Advanced(usize),
    /// The last photo was showing and looping is off; playback stopped.
    Ended,
    /// No slideshow is playing (ignored tick).
    Idle,
}

/// The gallery model: photos plus every piece of interaction state.
#[derive(Debug, Clone, Default)]
pub struct GalleryModel {
    pub photos: Vec<Photo>,
    pub albums: Vec<Album>,
    pub selection: Option<PhotoId>,
    pub filter: Filter,
    pub search: String,
    pub sort: SortKey,
    pub sort_descending: bool,
    /// Requested page; clamped whenever it is read.
    pub page: usize,
    pub viewer: Option<ViewerState>,
}

impl GalleryModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the library after a scan: photos change, a vanished selection
    /// is cleared, paging resets, and the viewer closes (its position was
    /// relative to the old projection).
    pub fn apply_scan(&mut self, photos: Vec<Photo>) {
        self.photos = photos;
        if let Some(selection) = &self.selection {
            if !self.photos.iter().any(|photo| &photo.id == selection) {
                self.selection = None;
            }
        }
        self.page = 0;
        self.viewer = None;
    }

    /// Indices of the photos matching the filter and search, sorted.
    pub fn visible(&self, ratings: &dyn RatingLookup) -> Vec<usize> {
        let needle = self.search.trim().to_lowercase();
        let mut indices: Vec<usize> = self
            .photos
            .iter()
            .enumerate()
            .filter(|(_, photo)| match self.filter {
                Filter::All => true,
                Filter::Favorites => ratings.is_favorite(&photo.id),
                Filter::MinRating(minimum) => ratings.rating(&photo.id) >= minimum,
            })
            .filter(|(_, photo)| {
                needle.is_empty() || photo.file_name().to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect();

        indices.sort_by(|left, right| {
            let left = &self.photos[*left];
            let right = &self.photos[*right];
            let order = match self.sort {
                SortKey::Name => left
                    .file_name()
                    .to_lowercase()
                    .cmp(&right.file_name().to_lowercase()),
                SortKey::Modified => left.modified.cmp(&right.modified),
                SortKey::Size => left.size.cmp(&right.size),
                SortKey::Rating => ratings.rating(&left.id).cmp(&ratings.rating(&right.id)),
            }
            .then_with(|| left.file_name().cmp(&right.file_name()));
            if self.sort_descending {
                order.reverse()
            } else {
                order
            }
        });
        indices
    }

    /// Selection helpers.
    pub fn select(&mut self, id: Option<PhotoId>) {
        self.selection = id;
    }

    pub fn select_visible(&mut self, visible: &[usize], position: usize) {
        self.selection = visible
            .get(position)
            .map(|index| self.photos[*index].id.clone());
    }

    pub fn selected(&self) -> Option<&Photo> {
        let id = self.selection.as_ref()?;
        self.photos.iter().find(|photo| &photo.id == id)
    }

    /// Number of pages for the current library.
    pub fn page_count(&self, tiles_per_page: usize) -> usize {
        super::layout::page_count(self.photos.len(), tiles_per_page)
    }

    /// Clamps the stored page into range.
    pub fn clamp_page(&mut self, tiles_per_page: usize) {
        self.page = super::layout::clamp_page(self.page, self.photos.len(), tiles_per_page);
    }

    /// Indices of the current page within the *visible* projection.
    pub fn page_slice(&self, visible: &[usize], tiles_per_page: usize) -> Vec<usize> {
        let (start, end) = super::layout::page_window(visible.len(), self.page, tiles_per_page);
        visible[start..end].to_vec()
    }

    /// Opens the viewer at a position in the visible projection.
    pub fn open_viewer(&mut self, position: usize, visible_len: usize) {
        if visible_len == 0 {
            return;
        }
        self.viewer = Some(ViewerState {
            index: position.min(visible_len - 1),
            fit: FitMode::Fit,
            slideshow: None,
        });
    }

    pub fn close_viewer(&mut self) {
        self.viewer = None;
    }

    /// Moves the viewer by `delta` positions, wrapping both ways. Returns the
    /// new position, or `None` when no viewer is open.
    pub fn viewer_step(&mut self, delta: isize, visible_len: usize) -> Option<usize> {
        let viewer = self.viewer.as_mut()?;
        if visible_len == 0 {
            return None;
        }
        let len = visible_len as isize;
        let next = (viewer.index as isize + delta).rem_euclid(len);
        viewer.index = next as usize;
        Some(viewer.index)
    }

    /// Toggles the viewer between fit and 1:1.
    pub fn viewer_toggle_fit(&mut self) -> Option<FitMode> {
        let viewer = self.viewer.as_mut()?;
        viewer.fit = match viewer.fit {
            FitMode::Fit => FitMode::Actual,
            FitMode::Actual => FitMode::Fit,
        };
        Some(viewer.fit)
    }

    /// Starts (or restarts) the slideshow with a validated interval; `None`
    /// when no viewer is open.
    pub fn slideshow_start(&mut self, interval_secs: u32, looping: bool) -> Option<()> {
        let viewer = self.viewer.as_mut()?;
        viewer.slideshow = Some(SlideshowState {
            playing: true,
            interval_secs: interval_secs.clamp(1, 60),
            looping,
        });
        Some(())
    }

    pub fn slideshow_stop(&mut self) -> Option<()> {
        let viewer = self.viewer.as_mut()?;
        viewer.slideshow = None;
        Some(())
    }

    pub fn slideshow_playing(&self) -> bool {
        self.viewer
            .and_then(|viewer| viewer.slideshow)
            .map(|slideshow| slideshow.playing)
            .unwrap_or(false)
    }

    /// One timer tick: advances with wrap while looping, stops at the end
    /// otherwise.
    pub fn slideshow_tick(&mut self, visible_len: usize) -> SlideTick {
        let Some(viewer) = self.viewer.as_mut() else {
            return SlideTick::Idle;
        };
        let Some(slideshow) = viewer.slideshow.as_mut() else {
            return SlideTick::Idle;
        };
        if !slideshow.playing || visible_len == 0 {
            return SlideTick::Idle;
        }
        if viewer.index + 1 < visible_len {
            viewer.index += 1;
            SlideTick::Advanced(viewer.index)
        } else if slideshow.looping {
            viewer.index = 0;
            SlideTick::Advanced(0)
        } else {
            slideshow.playing = false;
            SlideTick::Ended
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo_gallery::library::Photo;

    fn photo(name: &str, size: u64, modified: Option<u64>) -> Photo {
        Photo::from_parts(std::path::Path::new(name), size, modified)
    }

    fn model() -> GalleryModel {
        let mut model = GalleryModel::new();
        model.apply_scan(vec![
            photo("/p/bravo.jpg", 30, Some(3)),
            photo("/p/alpha.jpg", 10, Some(1)),
            photo("/p/charlie.png", 20, Some(2)),
        ]);
        model
    }

    fn names(model: &GalleryModel, ratings: &dyn RatingLookup) -> Vec<String> {
        model
            .visible(ratings)
            .into_iter()
            .map(|index| model.photos[index].file_name())
            .collect()
    }

    #[test]
    fn visible_sorts_by_name_by_default() {
        let model = model();
        assert_eq!(
            names(&model, &NoRatings),
            vec!["alpha.jpg", "bravo.jpg", "charlie.png"]
        );
    }

    #[test]
    fn sort_keys_work_ascending_and_descending() {
        let mut model = model();
        model.sort = SortKey::Size;
        assert_eq!(
            names(&model, &NoRatings),
            vec!["alpha.jpg", "charlie.png", "bravo.jpg"]
        );
        model.sort_descending = true;
        assert_eq!(
            names(&model, &NoRatings),
            vec!["bravo.jpg", "charlie.png", "alpha.jpg"]
        );

        model.sort = SortKey::Modified;
        model.sort_descending = false;
        assert_eq!(
            names(&model, &NoRatings),
            vec!["alpha.jpg", "charlie.png", "bravo.jpg"]
        );
    }

    struct Ratings(std::collections::BTreeMap<String, u8>, Vec<String>);

    impl RatingLookup for Ratings {
        fn rating(&self, id: &PhotoId) -> u8 {
            self.0.get(id.as_str()).copied().unwrap_or(0)
        }

        fn is_favorite(&self, id: &PhotoId) -> bool {
            self.1.iter().any(|favorite| favorite == id.as_str())
        }
    }

    #[test]
    fn filter_favorites_and_min_rating() {
        let ratings = Ratings(
            [("/p/bravo.jpg".to_owned(), 4)].into_iter().collect(),
            vec!["/p/charlie.png".to_owned()],
        );
        let mut model = model();

        model.filter = Filter::Favorites;
        assert_eq!(names(&model, &ratings), vec!["charlie.png"]);

        model.filter = Filter::MinRating(4);
        assert_eq!(names(&model, &ratings), vec!["bravo.jpg"]);

        model.filter = Filter::All;
        assert_eq!(names(&model, &ratings).len(), 3);
    }

    #[test]
    fn search_is_case_insensitive_and_ignores_surrounding_space() {
        let mut model = model();
        model.search = "  ALP ".to_owned();
        assert_eq!(names(&model, &NoRatings), vec!["alpha.jpg"]);
        model.search = "jpg".to_owned();
        assert_eq!(names(&model, &NoRatings), vec!["alpha.jpg", "bravo.jpg"]);
    }

    #[test]
    fn apply_scan_prunes_vanished_selection_and_resets_view() {
        let mut model = model();
        model.select(Some(PhotoId("/p/bravo.jpg".to_owned())));
        model.page = 4;
        model.open_viewer(1, 3);
        model.apply_scan(vec![photo("/p/alpha.jpg", 10, Some(1))]);
        assert_eq!(model.selection, None);
        assert_eq!(model.page, 0);
        assert!(model.viewer.is_none());
        assert_eq!(model.photos.len(), 1);

        // A surviving selection stays.
        model.select(Some(PhotoId("/p/alpha.jpg".to_owned())));
        model.apply_scan(vec![photo("/p/alpha.jpg", 10, Some(1))]);
        assert!(model.selected().is_some());
    }

    #[test]
    fn page_slice_clamps_and_selects_by_visible_position() {
        let model = {
            let mut model = GalleryModel::new();
            model.apply_scan(
                (0..10)
                    .map(|index| photo(&format!("/p/{index:02}.jpg"), 1, Some(index)))
                    .collect(),
            );
            model
        };
        let visible = model.visible(&NoRatings);
        assert_eq!(model.page_count(4), 3);
        assert_eq!(model.page_slice(&visible, 4), vec![0, 1, 2, 3]);

        let mut model = model;
        model.page = 9;
        model.clamp_page(4);
        assert_eq!(model.page, 2);
        assert_eq!(model.page_slice(&visible, 4), vec![8, 9]);
    }

    #[test]
    fn viewer_opens_steps_with_wrap_and_toggles_fit() {
        let mut model = model();
        model.open_viewer(0, 3);
        assert_eq!(model.viewer.map(|viewer| viewer.index), Some(0));
        assert_eq!(model.viewer_step(1, 3), Some(1));
        assert_eq!(model.viewer_step(1, 3), Some(2));
        assert_eq!(model.viewer_step(1, 3), Some(0), "wraps forward");
        assert_eq!(model.viewer_step(-1, 3), Some(2), "wraps backward");
        assert_eq!(model.viewer_toggle_fit(), Some(FitMode::Actual));
        assert_eq!(model.viewer_toggle_fit(), Some(FitMode::Fit));
        model.close_viewer();
        assert_eq!(model.viewer_step(1, 3), None);
    }

    #[test]
    fn viewer_ignores_empty_projections() {
        let mut model = model();
        model.open_viewer(4, 0);
        assert!(model.viewer.is_none());
        model.open_viewer(9, 3);
        assert_eq!(
            model.viewer.map(|viewer| viewer.index),
            Some(2),
            "positions clamp to the last photo"
        );
    }

    #[test]
    fn slideshow_advances_stops_and_loops() {
        let mut model = model();
        model.open_viewer(0, 3);
        assert!(model.slideshow_start(5, false).is_some());
        assert!(model.slideshow_playing());
        assert_eq!(model.slideshow_tick(3), SlideTick::Advanced(1));
        assert_eq!(model.slideshow_tick(3), SlideTick::Advanced(2));
        assert_eq!(model.slideshow_tick(3), SlideTick::Ended);
        assert!(!model.slideshow_playing(), "non-looping playback stops");

        assert!(model.slideshow_start(5, true).is_some());
        assert_eq!(
            model.slideshow_tick(3),
            SlideTick::Advanced(0),
            "a looping slideshow wraps from the last photo"
        );
        assert_eq!(model.slideshow_tick(3), SlideTick::Advanced(1));
        assert_eq!(model.slideshow_tick(3), SlideTick::Advanced(2));
        assert_eq!(model.slideshow_tick(3), SlideTick::Advanced(0));
        assert!(model.slideshow_playing(), "looping playback continues");
        model.slideshow_stop();
        assert!(!model.slideshow_playing());
        assert_eq!(model.slideshow_tick(3), SlideTick::Idle);
    }

    #[test]
    fn slideshow_intervals_are_clamped_and_need_a_viewer() {
        let mut model = model();
        assert_eq!(model.slideshow_start(5, true), None, "no viewer open");
        model.open_viewer(0, 3);
        model.slideshow_start(0, true);
        assert_eq!(
            model
                .viewer
                .and_then(|viewer| viewer.slideshow)
                .map(|s| s.interval_secs),
            Some(1)
        );
        model.slideshow_start(600, true);
        assert_eq!(
            model
                .viewer
                .and_then(|viewer| viewer.slideshow)
                .map(|s| s.interval_secs),
            Some(60)
        );
    }
}
