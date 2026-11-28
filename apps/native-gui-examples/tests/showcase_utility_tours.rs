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
mod showcase_utils;

use std::collections::BTreeSet;

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};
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

/// Up from Documents lists the root and moves the Places highlight to Root,
/// instead of leaving Documents highlighted over the root listing.
#[test]
fn file_manager_up_returns_to_root_and_highlights_root_place() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = ShowcaseFileManagerApp::new();
    app.build(&mut ui).expect("build file manager");
    let ids = app.ids().clone();
    for event in [
        UiEvent::SelectionChanged {
            widget_id: ids.places_list,
            selected: Some("Documents".into()),
            index: Some(1),
        },
        UiEvent::Clicked {
            widget_id: ids.btn_up,
        },
    ] {
        app.update(&mut ui, event).expect("dispatch");
    }
    assert_eq!(app.model.current_dir(), app.root_dir.as_path());
    assert_eq!(
        ui.widget(ids.places_list).expect("places").selected_index,
        Some(0),
        "Places must highlight Root after Up"
    );
    assert!(ui
        .widget(ids.status)
        .and_then(|spec| spec.text.as_deref())
        .is_some_and(|text| text.starts_with("5 entries")));
}

/// The status line names the grid row the user picked, as listed, not
/// whatever text the selection event carried.
#[test]
fn file_manager_selection_status_matches_the_listed_row() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = ShowcaseFileManagerApp::new();
    app.build(&mut ui).expect("build file manager");
    let ids = app.ids().clone();
    for event in [
        UiEvent::SelectionChanged {
            widget_id: ids.places_list,
            selected: Some("Documents".into()),
            index: Some(1),
        },
        UiEvent::SelectionChanged {
            widget_id: ids.file_grid,
            selected: Some("stale label".into()),
            index: Some(0),
        },
    ] {
        app.update(&mut ui, event).expect("dispatch");
    }
    let listed = ui.widget(ids.file_grid).expect("grid").data_list_items[0].clone();
    let status = ui
        .widget(ids.status)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert_eq!(status, format!("Selected: {listed}"));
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
fn photo_gallery_layout_keeps_sidebar_and_rating_rows_separate() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Photo Gallery"))
        .unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    let main_row = ui.create(WidgetKind::Container, None).unwrap();
    let sidebar = ui.create(WidgetKind::Container, None).unwrap();
    let places = ui.create(WidgetKind::DataList, None).unwrap();
    let collections = ui.create(WidgetKind::TreeView, None).unwrap();
    let content_row = ui.create(WidgetKind::Container, None).unwrap();
    let gallery = ui.create(WidgetKind::Container, None).unwrap();
    let inspector = ui.create(WidgetKind::Container, None).unwrap();

    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(root, 10).unwrap();
    ui.set_container_direction(main_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(main_row, 10).unwrap();
    ui.set_flex_grow(main_row, 1.0).unwrap();
    ui.set_container_direction(sidebar, ContainerDirection::Vertical)
        .unwrap();
    ui.set_min_size(sidebar, 210, 0).unwrap();
    ui.set_size(places, 210, 170).unwrap();
    ui.set_size(collections, 210, 330).unwrap();
    ui.set_container_direction(content_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(content_row, 12).unwrap();
    ui.set_flex_grow(content_row, 1.0).unwrap();
    ui.set_container_direction(gallery, ContainerDirection::Vertical)
        .unwrap();
    ui.set_flex_grow(gallery, 1.0).unwrap();
    ui.set_size(inspector, 226, 620).unwrap();
    ui.set_container_direction(inspector, ContainerDirection::Vertical)
        .unwrap();

    ui.attach(window, root).unwrap();
    ui.attach(root, main_row).unwrap();
    ui.attach(main_row, sidebar).unwrap();
    ui.attach(sidebar, places).unwrap();
    ui.attach(sidebar, collections).unwrap();
    ui.attach(main_row, content_row).unwrap();
    ui.attach(content_row, gallery).unwrap();
    ui.attach(content_row, inspector).unwrap();
    let mut rating_rows = Vec::new();
    for _ in 0..3 {
        let row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_container_gap(row, 4).unwrap();
        ui.set_min_size(row, 0, 32).unwrap();
        ui.attach(inspector, row).unwrap();
        rating_rows.push(row);
    }

    ui.set_layout_root(window).unwrap();
    ui.compute_layout(window, 1100.0, 740.0).unwrap();

    let sidebar_rect = ui.layout_rect(sidebar).unwrap();
    let content_rect = ui.layout_rect(content_row).unwrap();
    assert!(sidebar_rect.width >= 210.0);
    assert!(
        content_rect.x >= sidebar_rect.x + sidebar_rect.width + 10.0,
        "sidebar {sidebar_rect:?} overlaps content {content_rect:?}"
    );
    let rows: Vec<_> = rating_rows
        .iter()
        .map(|id| ui.layout_rect(*id).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    for pair in rows.windows(2) {
        assert!(
            pair[1].y >= pair[0].y + pair[0].height,
            "rating rows overlap: {:?} and {:?}",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn photo_gallery_inspector_preview_resizes_with_split_ratio() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Photo Gallery"))
        .unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    let main_row = ui.create(WidgetKind::Container, None).unwrap();
    let content_row = ui.create(WidgetKind::SplitPane, None).unwrap();
    let gallery = ui.create(WidgetKind::Container, None).unwrap();
    let inspector = ui.create(WidgetKind::Container, None).unwrap();
    let preview = ui.create(WidgetKind::Image, None).unwrap();

    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(root, 10).unwrap();
    ui.set_container_direction(main_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_flex_grow(main_row, 1.0).unwrap();
    ui.set_container_direction(content_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_flex_grow(content_row, 1.0).unwrap();
    ui.set_container_direction(gallery, ContainerDirection::Vertical)
        .unwrap();
    ui.set_flex_grow(gallery, 0.72).unwrap();
    ui.set_container_direction(inspector, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_scroll(inspector, false, true).unwrap();
    ui.set_flex_grow(inspector, 0.28).unwrap();
    ui.set_min_size(inspector, 190, 0).unwrap();
    ui.set_size(preview, 200, 150).unwrap();

    ui.attach(window, root).unwrap();
    ui.attach(root, main_row).unwrap();
    ui.attach(main_row, content_row).unwrap();
    ui.attach(content_row, gallery).unwrap();
    ui.attach(content_row, inspector).unwrap();
    ui.attach(inspector, preview).unwrap();

    ui.set_layout_root(window).unwrap();
    ui.compute_layout(window, 1100.0, 740.0).unwrap();

    let split_width = 1080;
    let split_height = 720;
    let gallery_ratio = 30u8;
    let grid_width = (split_width as u32 * u32::from(gallery_ratio) / 100).max(1) as i32;
    let inspector_width = (split_width - grid_width).max(190);
    let available_height = (split_height - 240).max(150);
    let target_height = ((inspector_width * 3) / 4).clamp(150, available_height);

    assert!(inspector_width > 500);
    assert!(target_height > 300);

    ui.set_size(preview, inspector_width, target_height)
        .unwrap();
    ui.compute_layout(window, 1100.0, 740.0).unwrap();

    let preview_rect = ui.layout_rect(preview).unwrap();
    assert_eq!(preview_rect.width as i32, inspector_width);
    assert_eq!(preview_rect.height as i32, target_height);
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

#[test]
fn folder_watcher_showcase_label_excludes_dynamic_temp_pid() {
    let mut ui_a = Ui::new(MockBackend::default());
    let mut app_a = ShowcaseFolderWatcherApp::new();
    app_a
        .build(&mut ui_a)
        .expect("build first showcase watcher");
    let label_a = ui_a
        .text(app_a.ids().folder_label)
        .expect("read first label")
        .to_owned();

    let (folder_b, label_b) = std::thread::spawn(|| {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = ShowcaseFolderWatcherApp::new();
        app.build(&mut ui).expect("build threaded showcase watcher");
        let label = ui
            .text(app.ids().folder_label)
            .expect("read threaded label")
            .to_owned();
        (app.folder.clone(), label)
    })
    .join()
    .expect("spawned watcher thread should finish");

    assert_eq!(label_a, "Watching: utility_fixtures/folder_watcher");
    assert_eq!(label_a, label_b);
    assert!(app_a.folder.is_dir() && folder_b.is_dir());
    assert_ne!(app_a.folder, folder_b);
}
