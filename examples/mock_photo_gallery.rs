//! Headless walkthrough for the photo gallery core (PG-110/PG-111/PG-114,
//! B-238/B-239/B-242) — the GH-048 proof of the workflow.
//!
//! Runs with default features in CI and covers scanning (filtering,
//! per-photo progress, cancellation), sorting/filtering (including search
//! within a filter), selection stability, paging, the viewer and slideshow
//! machines, the versioned ratings store (round-trip, pruning, foreign and
//! invalid-file containment), the grid math, and the thumbnail cache/queue
//! (production, cache hits and invalidation, failure containment, coalescing,
//! stale-generation rejection), and the shell grid layer (paging, tile
//! selection, tile fit).

#[path = "common/photo_gallery/mod.rs"]
mod photo_gallery;

use std::path::Path;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::Ui;
use photo_gallery::layout;
use photo_gallery::library::{
    MockPhotoSource, Photo, PhotoId, PhotoSource, ScanOutcome, SourceMetadata,
};
use photo_gallery::ratings::{RatingsStore, StoreLoad};
use photo_gallery::shell::{self, ShellCommand, ShellState};
use photo_gallery::state::{Filter, FitMode, GalleryModel, SlideTick, SortKey};
use photo_gallery::thumbs::{
    produce_thumbnail, write_fixture_png, ThumbOutcome, ThumbnailCache, ThumbnailPool,
};

fn main() {
    let mut results: Vec<(&str, bool)> = Vec::new();

    // Fixture: two supported photos, one text file, one hidden image.
    let mut source = MockPhotoSource::new();
    source.insert(
        "/photos/a.jpg",
        SourceMetadata {
            size: 10,
            modified: Some(1),
        },
    );
    source.insert(
        "/photos/b.png",
        SourceMetadata {
            size: 20,
            modified: Some(2),
        },
    );
    source.insert(
        "/photos/notes.txt",
        SourceMetadata {
            size: 1,
            modified: None,
        },
    );
    source.insert(
        "/photos/.secret.png",
        SourceMetadata {
            size: 5,
            modified: None,
        },
    );

    let mut ui = Ui::new(MockBackend::default());
    let proxy = ui.task_proxy();
    let token = proxy.start_task();

    // 1. Scan filters by extension and skips hidden entries.
    let mut scan_progress = Vec::new();
    let outcome = source.scan(Path::new("/photos"), &token, &mut |count| {
        scan_progress.push(count);
    });
    results.push((
        "scan finds only supported, non-hidden photos",
        outcome
            == ScanOutcome::Completed {
                photos: 2,
                truncated: false,
            },
    ));
    results.push((
        "scan reports progress once per photo",
        scan_progress == vec![1, 2],
    ));

    // 2. Cancellation stops the walk.
    token.cancel();
    let cancelled = source.scan(Path::new("/photos"), &token, &mut |_| {});
    results.push((
        "a cancelled token stops the scan",
        matches!(cancelled, ScanOutcome::Cancelled { .. }),
    ));

    // 3. Model projection, filtering, sorting.
    let mut model = GalleryModel::new();
    model.apply_scan(vec![
        Photo::from_parts(Path::new("/photos/b.png"), 20, Some(2)),
        Photo::from_parts(Path::new("/photos/a.jpg"), 10, Some(1)),
    ]);
    let mut ratings = RatingsStore::new();
    ratings.set_rating(&PhotoId("/photos/a.jpg".to_owned()), 5);
    ratings.set_favorite(&PhotoId("/photos/b.png".to_owned()), true);

    let names = |model: &GalleryModel, ratings: &RatingsStore| -> Vec<String> {
        model
            .visible(ratings)
            .into_iter()
            .map(|index| model.photos[index].file_name())
            .collect()
    };
    results.push((
        "default sort is by file name",
        names(&model, &ratings) == vec!["a.jpg", "b.png"],
    ));

    model.sort = SortKey::Size;
    model.sort_descending = true;
    results.push((
        "size-descending sort reorders the grid",
        names(&model, &ratings) == vec!["b.png", "a.jpg"],
    ));

    model.sort = SortKey::Rating;
    model.sort_descending = false;
    results.push((
        "rating sort follows the stored ratings",
        names(&model, &ratings) == vec!["b.png", "a.jpg"],
    ));

    model.sort = SortKey::Name;
    model.sort_descending = false;
    model.filter = Filter::Favorites;
    results.push((
        "the favorites filter uses stored identity",
        names(&model, &ratings) == vec!["b.png"],
    ));
    model.filter = Filter::MinRating(5);
    results.push((
        "the rating filter uses stored ratings",
        names(&model, &ratings) == vec!["a.jpg"],
    ));
    model.filter = Filter::Favorites;
    model.search = "png".to_owned();
    let narrowed = names(&model, &ratings);
    model.search = "jpg".to_owned();
    let emptied_by_search = names(&model, &ratings).is_empty();
    model.search.clear();
    model.filter = Filter::All;
    results.push((
        "search narrows within the active filter",
        narrowed == vec!["b.png"] && emptied_by_search,
    ));

    // 4. Selection survives sorting and is pruned by rescans.
    model.select(Some(PhotoId("/photos/a.jpg".to_owned())));
    model.sort = SortKey::Size;
    results.push((
        "selection is an id, not a row index",
        model.selected().map(|photo| photo.file_name()) == Some("a.jpg".to_owned()),
    ));
    model.apply_scan(vec![Photo::from_parts(
        Path::new("/photos/b.png"),
        20,
        Some(2),
    )]);
    results.push((
        "a rescan prunes a vanished selection",
        model.selection.is_none(),
    ));

    // 5. Paging clamps into range.
    model.apply_scan(
        (0..10)
            .map(|index| Photo::from_parts(Path::new(&format!("/photos/{index:02}.jpg")), 1, None))
            .collect(),
    );
    let visible = model.visible(&ratings);
    let first_page = model.page_slice(&visible, 4);
    model.page = 99;
    model.clamp_page(4);
    results.push((
        "page requests clamp to the last page",
        model.page == 2 && model.page_slice(&visible, 4).len() == 2 && first_page.len() == 4,
    ));

    // 6. Viewer navigation wraps; slideshow advances and stops.
    model.open_viewer(0, visible.len());
    let stepped = model.viewer_step(-1, visible.len());
    results.push((
        "viewer navigation wraps backwards",
        stepped == Some(visible.len() - 1),
    ));
    results.push((
        "viewer toggles between fit and 1:1",
        model.viewer_toggle_fit() == Some(FitMode::Actual)
            && model.viewer_toggle_fit() == Some(FitMode::Fit),
    ));
    // Restart from the first photo: the wrap test above left the viewer on
    // the last one, where a non-looping slideshow ends immediately.
    model.open_viewer(0, visible.len());
    model.slideshow_start(5, false);
    let mut ticks = 0;
    loop {
        match model.slideshow_tick(visible.len()) {
            SlideTick::Advanced(_) => ticks += 1,
            SlideTick::Ended => break,
            SlideTick::Idle => break,
        }
        if ticks > visible.len() {
            break;
        }
    }
    results.push((
        "a non-looping slideshow advances to the end and stops",
        ticks == visible.len() - 1 && !model.slideshow_playing(),
    ));
    model.open_viewer(0, visible.len());
    model.slideshow_start(5, true);
    let mut advanced = 0;
    let mut wrapped = false;
    for _ in 0..visible.len() {
        match model.slideshow_tick(visible.len()) {
            SlideTick::Advanced(next) => {
                advanced += 1;
                wrapped |= next == 0;
            }
            _ => break,
        }
    }
    results.push((
        "a looping slideshow wraps back to the first photo",
        advanced == visible.len() && wrapped && model.slideshow_playing(),
    ));

    // 7. Ratings store round-trips and prunes.
    let file = std::env::temp_dir()
        .join(format!("ngrs-gallery-walkthrough-{}", std::process::id()))
        .join("library.json");
    let _ = std::fs::remove_dir_all(file.parent().expect("parent"));
    ratings.save_to(&file).expect("save ratings");
    let loaded = match RatingsStore::load_from(&file) {
        StoreLoad::Loaded(store) => store,
        other => {
            eprintln!("unexpected load outcome: {other:?}");
            std::process::exit(1);
        }
    };
    results.push((
        "the ratings store round-trips through disk",
        loaded == ratings,
    ));
    let pruned = {
        let mut store = loaded;
        store.prune_missing()
    };
    results.push(("missing-file pruning drops both entries", pruned == 2));

    // 7b. Store error containment: foreign versions and invalid files.
    let broken = file.with_file_name("broken.json");
    std::fs::write(&broken, "{\"version\": 99}").expect("write foreign");
    let foreign = matches!(
        RatingsStore::load_from(&broken),
        StoreLoad::ForeignVersion(99)
    );
    std::fs::write(&broken, "not json").expect("write invalid");
    let invalid = matches!(RatingsStore::load_from(&broken), StoreLoad::Invalid(_));
    results.push((
        "foreign-version and invalid stores are contained",
        foreign && invalid,
    ));
    let _ = std::fs::remove_dir_all(file.parent().expect("parent"));

    // 8. Grid math.
    let shape = layout::grid_shape((415, 209), (100, 100), 4);
    results.push((
        "grid math fits a page window",
        shape.columns == 4 && shape.tiles_per_page == 8,
    ));

    // 9. Thumbnail pipeline: cold cache, produced thumbnail, then a hit.
    let thumb_root =
        std::env::temp_dir().join(format!("ngrs-gallery-thumbs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&thumb_root);
    let thumb_source = thumb_root.join("wide.png");
    write_fixture_png(&thumb_source, 400, 120).expect("thumbnail fixture");
    let thumb_photo = Photo::from_parts(
        &thumb_source,
        std::fs::metadata(&thumb_source)
            .map(|meta| meta.len())
            .unwrap_or(0),
        Some(9),
    );
    let cache = ThumbnailCache::new(thumb_root.join("cache"));
    let fresh = proxy.start_task();
    let cold = cache.lookup(&thumb_photo).is_none();
    let produced = matches!(
        produce_thumbnail(&thumb_photo, &cache, &fresh),
        ThumbOutcome::Ready(_)
    );
    let hit = cache.lookup(&thumb_photo).is_some()
        && matches!(
            produce_thumbnail(&thumb_photo, &cache, &fresh),
            ThumbOutcome::Ready(_)
        );
    results.push((
        "thumbnails are produced once and then served from cache",
        cold && produced && hit,
    ));
    let changed = Photo::from_parts(
        &thumb_source,
        std::fs::metadata(&thumb_source)
            .map(|meta| meta.len())
            .unwrap_or(0)
            + 1,
        Some(9),
    );
    results.push((
        "thumbnail cache invalidates on metadata change",
        cache.lookup(&changed).is_none(),
    ));

    // 10. Decode failures are contained (typed reason, no cache entry).
    let missing = Photo::from_parts(&thumb_root.join("missing.jpg"), 1, Some(9));
    results.push((
        "thumbnail decode failures stay contained",
        matches!(
            produce_thumbnail(&missing, &cache, &fresh),
            ThumbOutcome::Failed(_)
        ) && cache.lookup(&missing).is_none(),
    ));

    // 11. Queue-only pool: coalescing and stale-generation rejection.
    let pool = ThumbnailPool::start(cache.clone(), 0, proxy.clone(), fresh.clone());
    pool.set_generation(1);
    let first = pool.submit(&thumb_photo, 1);
    let coalesced = !pool.submit(&thumb_photo, 1);
    let stale_rejected = !pool.submit(&thumb_photo, 0);
    pool.shutdown();
    results.push((
        "the thumbnail queue coalesces and rejects stale generations",
        first && coalesced && stale_rejected,
    ));
    let _ = std::fs::remove_dir_all(&thumb_root);

    // 12. The shell grid layer pages, selects by tile, and tracks the fit.
    let mut shell_state = ShellState::new(shell::DEFAULT_TILES_PER_PAGE);
    shell_state.model.apply_scan(
        (0..14)
            .map(|index| {
                Photo::from_parts(
                    Path::new(&format!("/grid/{index:02}.jpg")),
                    index + 1,
                    Some(index),
                )
            })
            .collect(),
    );
    let first_page = shell_state.page_positions(&ratings).len() == shell::DEFAULT_TILES_PER_PAGE
        && shell_state.page_names(&ratings).first().map(String::as_str) == Some("00.jpg");
    shell_state.apply(&ratings, ShellCommand::SelectPageRow(1));
    let selected = shell_state.model.selected().map(Photo::file_name) == Some("01.jpg".to_owned());
    shell_state.apply(&ratings, ShellCommand::NextPage);
    let paged = shell_state.page_positions(&ratings).len() == 2
        && shell_state.page_label(&ratings) == "Page 2 / 2";
    shell_state.apply(
        &ratings,
        ShellCommand::SetTileFit(native_gui_rs::ImageFit::Contain),
    );
    let fit = shell_state.tile_fit == native_gui_rs::ImageFit::Contain;
    results.push((
        "the shell grid pages, selects by tile, and tracks the tile fit",
        first_page && selected && paged && fit,
    ));

    // 13. The inspector pane: metadata, rating edits, and filter counts (B-316).
    let mut inspector_state = ShellState::new(10);
    inspector_state.model.apply_scan(vec![
        Photo::from_parts(Path::new("/shots/one.jpg"), 2048, Some(0)),
        Photo::from_parts(
            Path::new("/shots/two.png"),
            3 * 1024 * 1024,
            Some(1_700_000_000),
        ),
    ]);
    inspector_state.apply(&ratings, ShellCommand::SelectPageRow(0));
    let info = inspector_state
        .inspector(&ratings)
        .expect("selection snapshot");
    results.push((
        "the inspector reports the selected photo's metadata",
        info.name == "one.jpg"
            && info.path == "/shots/one.jpg"
            && info.size == "2.0 KB"
            && info.modified == "1970-01-01 00:00 UTC"
            && info.stars == "☆☆☆☆☆",
    ));

    let mut inspector_ratings = RatingsStore::new();
    let rated = inspector_state.rate_selection(&mut inspector_ratings, 2);
    let counts = inspector_state.filter_counts(&inspector_ratings);
    let snapshot = inspector_state
        .inspector(&inspector_ratings)
        .expect("rated snapshot");
    results.push((
        "rating edits update the store, the stars, and the filter counts",
        rated.changed
            && !rated.dirty
            && counts.five == 0
            && counts.two_plus == 1
            && snapshot.rating == 2
            && snapshot.stars == "★★☆☆☆",
    ));

    let no_selection = !ShellState::new(10)
        .rate_selection(&mut inspector_ratings, 5)
        .changed;
    let favorited = inspector_state.set_favorite_selection(&mut inspector_ratings, true);
    inspector_state.apply(
        &inspector_ratings,
        ShellCommand::SetFilter(Filter::Favorites),
    );
    let filtered = inspector_state.page_positions(&inspector_ratings).len() == 1;
    let rescored = inspector_state.rate_selection(&mut inspector_ratings, 5);
    results.push((
        "favorites and rating edits update reading filters",
        no_selection && favorited.changed && filtered && rescored.changed && rescored.dirty,
    ));

    let inspector_file = std::env::temp_dir().join(format!(
        "ngrs-gallery-inspector-{}.json",
        std::process::id()
    ));
    let saved = inspector_ratings.save_to(&inspector_file).is_ok();
    let reloaded = matches!(
        RatingsStore::load_from(&inspector_file),
        StoreLoad::Loaded(store)
            if store.ratings.get("/shots/one.jpg").copied() == Some(5)
    );
    results.push((
        "inspector rating edits round-trip through the store file",
        saved && reloaded,
    ));
    let _ = std::fs::remove_file(&inspector_file);

    let passed = results.iter().filter(|(_, ok)| *ok).count();
    let failed = results.len() - passed;
    for (name, ok) in &results {
        println!("  [{}] {name}", if *ok { "pass" } else { "fail" });
    }
    println!(
        "mock_photo_gallery {} — {} scenario(s), {} passed, {} failed",
        if failed == 0 { "PASS" } else { "FAIL" },
        results.len(),
        passed,
        failed
    );
    if failed > 0 {
        std::process::exit(1);
    }
}
