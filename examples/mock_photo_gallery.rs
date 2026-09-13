//! Headless walkthrough for the photo gallery core (PG-110, B-238).
//!
//! Proves the backend-agnostic core headlessly: scanning (including
//! cancellation), filtering/sorting, selection identity, paging, the viewer
//! and slideshow machines, the versioned ratings store, and the grid math.
//! PG-114 expands this into the full GH-048 scenario proof.

#[path = "common/photo_gallery/mod.rs"]
mod photo_gallery;

use std::path::Path;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::Ui;
use photo_gallery::layout;
use photo_gallery::library::{MockPhotoSource, Photo, PhotoId, PhotoSource, ScanOutcome, SourceMetadata};
use photo_gallery::ratings::{RatingsStore, StoreLoad};
use photo_gallery::state::{Filter, GalleryModel, SlideTick, SortKey};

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
    let outcome = source.scan(Path::new("/photos"), &token, &mut |_| {});
    results.push((
        "scan finds only supported, non-hidden photos",
        outcome
            == ScanOutcome::Completed {
                photos: 2,
                truncated: false,
            },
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
    model.filter = Filter::All;

    // 4. Selection survives sorting and is pruned by rescans.
    model.select(Some(PhotoId("/photos/a.jpg".to_owned())));
    model.sort = SortKey::Size;
    results.push((
        "selection is an id, not a row index",
        model.selected().map(|photo| photo.file_name()) == Some("a.jpg".to_owned()),
    ));
    model.apply_scan(vec![Photo::from_parts(Path::new("/photos/b.png"), 20, Some(2))]);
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
    model.page = 99;
    model.clamp_page(4);
    results.push((
        "page requests clamp to the last page",
        model.page == 2 && model.page_slice(&visible, 4).len() == 2,
    ));

    // 6. Viewer navigation wraps; slideshow advances and stops.
    model.open_viewer(0, visible.len());
    let stepped = model.viewer_step(-1, visible.len());
    results.push((
        "viewer navigation wraps backwards",
        stepped == Some(visible.len() - 1),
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
    let _ = std::fs::remove_dir_all(file.parent().expect("parent"));

    // 8. Grid math.
    let shape = layout::grid_shape((415, 209), (100, 100), 4);
    results.push((
        "grid math fits a page window",
        shape.columns == 4 && shape.tiles_per_page == 8,
    ));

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
