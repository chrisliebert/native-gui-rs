//! Folder watcher demo: a worker thread streams debounced filesystem changes
//! into a live log through `UiProxy` (ASYNC-004). The watcher polls a scratch
//! folder next to `target/`; use the buttons to pause the stream or add a
//! sample file, or create/remove files in the folder with your file manager.
//!
//! The change source, debounce rules, and pause/teardown semantics live in
//! `common/folder_watcher_core.rs`; this shell only wires widgets and events.

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/folder_watcher_core.rs"]
mod folder_watcher_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_utils.rs"]
mod showcase_utils;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use showcase_utils::file_manager_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

use folder_watcher_core::{
    prepare_demo_folder, spawn_pump, write_sample_file, PumpHandle, SnapshotSource,
};
use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, Ui, UiEvent, WidgetId, WidgetKind,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Copy)]
struct Ids {
    window: WidgetId,
    folder_label: WidgetId,
    reveal: WidgetId,
    log: WidgetId,
    status: WidgetId,
    pause: WidgetId,
    clear: WidgetId,
    sample: WidgetId,
}

struct FolderWatcherApp {
    folder: PathBuf,
    paused: Arc<AtomicBool>,
    pump: Option<PumpHandle>,
    ids: Option<Ids>,
    sample_allowed: bool,
}

impl FolderWatcherApp {
    fn new() -> Self {
        let folder = PathBuf::from("target").join("folder-watcher-demo");
        Self {
            folder,
            paused: Arc::new(AtomicBool::new(false)),
            pump: None,
            ids: None,
            sample_allowed: true,
        }
    }
}

impl<B: Backend> App<B> for FolderWatcherApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Folder Watcher"))?;
        ui.set_size(window, 720, 460)?;
        match ui.set_file_drop_target(window, true) {
            Ok(()) | Err(native_gui::GuiError::UnsupportedCapability(_)) => {}
            Err(e) => return Err(e),
        }

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.set_container_padding(root, 12)?;
        ui.set_container_gap(root, 8)?;

        let folder_label = ui.create(
            WidgetKind::Label,
            Some(&format!("Watching: {}", self.folder.display())),
        )?;
        ui.set_min_size(folder_label, 480, 24)?;
        ui.attach(root, folder_label)?;

        let log = ui.create(WidgetKind::TextArea, None)?;
        ui.attach(root, log)?;
        ui.set_min_size(log, 480, 260)?;
        ui.set_flex_grow(log, 1.0)?;

        let button_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(button_row, ContainerDirection::Horizontal)?;
        ui.attach(root, button_row)?;

        let pause = ui.create(WidgetKind::Button, Some("Pause"))?;
        ui.attach(button_row, pause)?;
        ui.set_size(pause, 100, 30)?;
        ui.set_icon(pause, Some(IconRole::Stop))?;
        let clear = ui.create(WidgetKind::Button, Some("Clear"))?;
        ui.attach(button_row, clear)?;
        ui.set_size(clear, 100, 30)?;
        ui.set_icon(clear, Some(IconRole::Delete))?;
        let sample = ui.create(WidgetKind::Button, Some("Add sample file"))?;
        ui.attach(button_row, sample)?;
        ui.set_size(sample, 150, 30)?;
        ui.set_icon(sample, Some(IconRole::File))?;

        let reveal = ui.create(WidgetKind::Button, Some("Reveal folder"))?;
        ui.attach(button_row, reveal)?;
        // Match the icon neighbours' 30 px height so this text-only button
        // does not sit taller in the row (W6).
        ui.set_size(reveal, 130, 30)?;
        ui.set_min_size(reveal, 130, 30)?;
        let status = ui.create(WidgetKind::Label, Some("Starting watcher..."))?;
        ui.attach(root, status)?;

        // Seed the scratch folder so the first poll has something to report.
        prepare_demo_folder(&self.folder)
            .map_err(|error| native_gui::GuiError::Backend(error.to_string()))?;

        let proxy = ui.task_proxy();
        self.pump = Some(spawn_pump(
            Box::new(SnapshotSource::new(self.folder.clone(), POLL_INTERVAL)),
            proxy,
            log,
            status,
            self.paused.clone(),
        ));
        self.ids = Some(Ids {
            window,
            folder_label,
            reveal,
            log,
            status,
            pause,
            clear,
            sample,
        });
        ui.set_layout_root(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::FilesDropped { widget_id, paths } if widget_id == ids.window => {
                if paths.len() != 1 || !std::path::Path::new(&paths[0]).is_dir() {
                    ui.set_text(ids.status, "Drop one existing folder")?;
                } else {
                    if let Some(pump) = self.pump.take() {
                        pump.stop();
                    }
                    self.folder = PathBuf::from(&paths[0]);
                    self.sample_allowed = false;
                    ui.set_enabled(ids.sample, false)?; // never seed or write into a dropped folder
                    ui.set_text(
                        ids.folder_label,
                        &format!("Watching: {}", self.folder.display()),
                    )?;
                    ui.set_text(ids.log, "")?;
                    self.pump = Some(spawn_pump(
                        Box::new(SnapshotSource::new(self.folder.clone(), POLL_INTERVAL)),
                        ui.task_proxy(),
                        ids.log,
                        ids.status,
                        self.paused.clone(),
                    ));
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reveal => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Err(e) = open::that(&self.folder) {
                    ui.set_text(ids.status, &e.to_string())?;
                }
            }

            UiEvent::Clicked { widget_id } if widget_id == ids.pause => {
                let paused = !self.paused.load(Ordering::SeqCst);
                self.paused.store(paused, Ordering::SeqCst);
                ui.set_text(ids.pause, if paused { "Resume" } else { "Pause" })?;
                ui.set_text(
                    ids.status,
                    if paused {
                        "Paused — new events are dropped"
                    } else {
                        "Watching — resuming"
                    },
                )?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.clear => {
                ui.set_text(ids.log, "")?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.sample && self.sample_allowed => {
                if let Err(error) = write_sample_file(&self.folder) {
                    let message = format!("Could not write sample: {error}");
                    ui.set_text(ids.status, &message)?;
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }

    fn finish(&mut self) {
        if let Some(pump) = self.pump.take() {
            pump.stop();
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_utils::folder_watcher_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsFolderWatcher",
            "Folder Watcher",
            showcase::Showcased::from_env(showcase_utils::ShowcaseFolderWatcherApp::new(), tour),
        );
    }

    platform_backend::run_app(
        "NativeGuiRsFolderWatcher",
        "Folder Watcher",
        FolderWatcherApp::new(),
    )
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!("Requires --features gtk-backend, windows-backend, cocoa-backend or tui-backend");
    Ok(())
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    #[test]
    fn folder_drop_switches_watch_without_writing_into_the_folder() {
        let root = std::env::temp_dir().join(format!("suite-watcher-{}", std::process::id()));
        let demo = root.join("demo");
        let target = root.join("user folder é");
        std::fs::create_dir_all(&target).unwrap();
        let mut app = FolderWatcherApp::new();
        app.folder = demo;
        let mut ui = Ui::new(MockBackend::default());
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        app.update(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: ids.window,
                paths: vec![target.to_string_lossy().into()],
            },
        )
        .unwrap();
        assert_eq!(app.folder, target); // also the path Reveal passes to the file browser
        assert_eq!(ui.widget(ids.sample).unwrap().enabled, Some(false));
        assert!(!app.sample_allowed);
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.sample,
            },
        )
        .unwrap(); // stale queued click
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
        app.update(
            &mut ui,
            UiEvent::FilesDropped {
                widget_id: ids.window,
                paths: vec![root.join("missing").to_string_lossy().into()],
            },
        )
        .unwrap();
        assert_eq!(app.folder, target);
        App::<MockBackend>::finish(&mut app);
        std::fs::remove_dir_all(root).unwrap();
    }
}
