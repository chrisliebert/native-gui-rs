//! Driver E2E coverage for utility suite apps, with named captures of
//! dialogs and other views that are not visible on the main window at rest.

#![cfg(feature = "e2e")]

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_utils.rs"]
mod showcase_utils;

#[path = "suite_e2e_support.rs"]
mod suite_e2e_support;

use native_gui::e2e::{Scenario, ScenarioContext};
use native_gui::GuiResult;
#[allow(unused_imports)]
use showcase_utils::*;
use suite_e2e_support::{register_and_run, run_app};

fn file_manager(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseFileManagerApp::new(), "file_manager")
}

fn batch_renamer(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseBatchRenamerApp::new(), "batch_renamer")
}

fn photo_gallery(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcasePhotoGalleryApp::new(), "photo_gallery")
}

fn folder_watcher(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseFolderWatcherApp::new(), "folder_watcher")
}

fn download_manager(ctx: &mut ScenarioContext<'_>) -> GuiResult<()> {
    run_app(ctx, ShowcaseDownloadManagerApp::new(), "download_manager")
}

#[test]
fn utility_suite_apps_have_e2e_coverage_and_named_captures() {
    register_and_run(
        "native-gui-e2e-suite-utility",
        |registry| {
            registry.register(
                Scenario::new("file_manager", file_manager).with_description(
                    "File Manager builds, captures its main window, and any file dialogs",
                ),
            );
            registry.register(
                Scenario::new("batch_renamer", batch_renamer).with_description(
                    "Batch Renamer builds and captures its main window and dialogs",
                ),
            );
            registry.register(
                Scenario::new("photo_gallery", photo_gallery).with_description(
                    "Photo Gallery builds and captures its main window and dialogs",
                ),
            );
            registry.register(
                Scenario::new("folder_watcher", folder_watcher).with_description(
                    "Folder Watcher builds and captures its main window and dialogs",
                ),
            );
            registry.register(
                Scenario::new("download_manager", download_manager).with_description(
                    "Download Manager builds and captures its main window and dialogs",
                ),
            );
        },
        5,
    );
}
