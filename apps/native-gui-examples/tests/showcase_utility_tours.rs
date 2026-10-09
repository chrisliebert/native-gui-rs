//! Action showcase tours for utility applications (B-1041).
//!
//! Every documented action of gui_file_manager, gui_batch_renamer,
//! gui_photo_gallery, gui_folder_watcher, and gui_download_manager
//! replays headlessly on Mock, transitions to its expected visible state,
//! and exercises sandboxed fixture datasets.

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_utils.rs"]
#[allow(dead_code)]
mod showcase_utils;

use std::collections::BTreeSet;

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiResult, Ui, UiEvent, WidgetId};
use showcase::Tour;
use showcase_utils::*;

type MockUi = Ui<MockBackend>;

fn text_of(ui: &MockUi, id: WidgetId) -> String {
    ui.widget(id)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn check_expectations<A, F, D>(tour: Tour<A>, mut fresh: F, mut dispatch: D)
where
    F: FnMut(&mut MockUi) -> GuiResult<A>,
    D: FnMut(&mut A, &mut MockUi, UiEvent) -> GuiResult<()>,
{
    let mut seen = BTreeSet::new();
    assert!(!tour.steps.is_empty(), "{}: empty tour", tour.app);
    for step in &tour.steps {
        assert!(
            seen.insert(step.id),
            "{}: duplicate step id '{}'",
            tour.app,
            step.id
        );
        assert!(
            step.id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}: step id '{}' must be kebab-case (it names a PNG)",
            tour.app,
            step.id
        );
        let mut ui = Ui::new(MockBackend::default());
        let mut app = fresh(&mut ui).expect("fresh app build");
        let events = showcase::replay(&mut app, &mut ui, step, &mut dispatch)
            .unwrap_or_else(|err| panic!("{}/{}: replay failed: {err}", tour.app, step.id));
        assert!(
            !events.is_empty()
                || step.id.contains("browse")
                || step.id.contains("scan")
                || step.id.contains("watching")
                || step.id.contains("idle"),
            "{}/{}: dispatched nothing",
            tour.app,
            step.id
        );
        if let Some(expect) = &step.expect {
            let widget = (expect.widget)(&app).expect("expect widget exists");
            let text = text_of(&ui, widget);
            assert!(
                text.contains(expect.contains),
                "{}/{}: expected '{}' in widget {:?}, found '{}'",
                tour.app,
                step.id,
                expect.contains,
                widget,
                text
            );
        }
    }
}

#[test]
fn showcase_utility_fixtures_are_populated() {
    let root = bundled_fixture_root();
    assert!(root.is_dir(), "bundled fixture root must exist: {:?}", root);
    assert!(
        root.join("file_manager").is_dir(),
        "file_manager fixtures must exist"
    );
    assert!(
        root.join("batch_renamer").is_dir(),
        "batch_renamer fixtures must exist"
    );
    assert!(
        root.join("photo_gallery").is_dir(),
        "photo_gallery fixtures must exist"
    );
    assert!(
        root.join("folder_watcher").is_dir(),
        "folder_watcher fixtures must exist"
    );
    assert!(
        root.join("download_manager").is_dir(),
        "download_manager fixtures must exist"
    );
}

#[test]
fn file_manager_tour_replays_with_expected_results() {
    check_expectations(
        file_manager_tour(),
        |ui| {
            let mut app = ShowcaseFileManagerApp::new();
            app.build(ui)?;
            Ok(app)
        },
        |app, ui, event| app.update(ui, event).map(|_| ()),
    );
}

#[test]
fn batch_renamer_tour_replays_with_expected_results() {
    check_expectations(
        batch_renamer_tour(),
        |ui| {
            let mut app = ShowcaseBatchRenamerApp::new();
            app.build(ui)?;
            Ok(app)
        },
        |app, ui, event| app.update(ui, event).map(|_| ()),
    );
}

#[test]
fn photo_gallery_tour_replays_with_expected_results() {
    check_expectations(
        photo_gallery_tour(),
        |ui| {
            let mut app = ShowcasePhotoGalleryApp::new();
            app.build(ui)?;
            Ok(app)
        },
        |app, ui, event| app.update(ui, event).map(|_| ()),
    );
}

#[test]
fn folder_watcher_tour_replays_with_expected_results() {
    check_expectations(
        folder_watcher_tour(),
        |ui| {
            let mut app = ShowcaseFolderWatcherApp::new();
            app.build(ui)?;
            Ok(app)
        },
        |app, ui, event| app.update(ui, event).map(|_| ()),
    );
}

#[test]
fn download_manager_tour_replays_with_expected_results() {
    check_expectations(
        download_manager_tour(),
        |ui| {
            let mut app = ShowcaseDownloadManagerApp::new();
            app.build(ui)?;
            Ok(app)
        },
        |app, ui, event| app.update(ui, event).map(|_| ()),
    );
}

