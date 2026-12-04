//! Native download-manager demo: fetch a URL on a worker thread, watch
//! byte/percent progress, cancel, retry, and keep a persisted list of
//! completed downloads (ASYNC-005).
//!
//! The window talks to the std-only demo server from
//! `examples/common/download_manager_core.rs` (three paced files) through a
//! real HTTP client, or to any http(s) URL pasted into the field. The worker
//! never touches `Ui`: it streams `UiProxy` commands and the UI thread drains
//! them on its event loop.
//!
//! The shared model lives in `examples/common/download_manager_core.rs`; the
//! headless counterpart is `examples/mock_download_manager.rs`.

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

#[path = "common/download_manager_core.rs"]
mod download_manager_core;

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

use download_manager_core::{
    spawn_download, CompletedLog, DemoServer, HttpTransport, RunConfig, RunHandle, RunTargets,
};
use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiError, GuiResult, IconRole, LabelWrap, TaskEvent, Ui, UiEvent,
    WidgetId, WidgetKind,
};
use std::path::PathBuf;

#[cfg(any(test, target_arch = "wasm32"))]
fn open_in_os_unsupported(_target: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Opening or revealing local files is not supported in the browser",
    ))
}

fn open_in_os(target: &std::path::Path) -> std::io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        open::that(target)
    }
    #[cfg(target_arch = "wasm32")]
    {
        open_in_os_unsupported(target)
    }
}

#[derive(Clone, Copy)]
struct Ids {
    url_input: WidgetId,
    start: WidgetId,
    cancel: WidgetId,
    retry: WidgetId,
    paste: WidgetId,
    open: WidgetId,
    reveal: WidgetId,
    progress: WidgetId,
    status: WidgetId,
    completed: WidgetId,
}

struct DownloadManagerApp {
    server: Option<DemoServer>,
    dest_dir: PathBuf,
    log_path: PathBuf,
    ids: Option<Ids>,
    running: Option<RunHandle>,
    last_url: Option<String>,
    selected_file: Option<PathBuf>,
}

impl DownloadManagerApp {
    fn new() -> Self {
        Self {
            server: None,
            dest_dir: PathBuf::from("target")
                .join("download-manager-demo")
                .join("downloads"),
            log_path: PathBuf::new(),
            ids: None,
            running: None,
            last_url: None,
            selected_file: None,
        }
    }

    fn completed_target(&self, reveal: bool) -> Option<PathBuf> {
        let path = self.selected_file.as_ref().filter(|p| p.is_file())?;
        Some(if reveal {
            path.parent().unwrap_or(path).to_path_buf()
        } else {
            path.clone()
        })
    }

    fn open_completed_with<B: Backend>(
        &self,
        ui: &mut Ui<B>,
        reveal: bool,
        opener: fn(&std::path::Path) -> std::io::Result<()>,
    ) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        if let Some(target) = self.completed_target(reveal) {
            if let Err(e) = opener(&target) {
                let err_str = e.to_string();
                let short_err = if err_str.chars().count() > 80 {
                    let truncated: String = err_str.chars().take(79).collect();
                    format!("{truncated}…")
                } else {
                    err_str.clone()
                };
                ui.set_text(ids.status, &format!("Open failed: {short_err}"))?;
                let _ = ui.set_tooltip(ids.status, &err_str);
            }
        } else {
            ui.set_text(ids.status, "Select an existing completed download first")?;
        }
        Ok(())
    }

    /// Starts one run for `url` and flips the buttons into the busy state.
    fn start_run<B: Backend>(&mut self, ui: &mut Ui<B>, url: &str) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        if let Some(run) = self.running.take() {
            run.stop();
        }
        std::fs::create_dir_all(&self.dest_dir)
            .map_err(|error| GuiError::Backend(format!("destination folder: {error}")))?;
        let proxy = ui.task_proxy();
        let handle = spawn_download(
            Box::new(HttpTransport::new()),
            RunConfig {
                url: url.to_owned(),
                dest_dir: self.dest_dir.clone(),
                log_path: self.log_path.clone(),
                targets: RunTargets {
                    list: ids.completed,
                    status: ids.status,
                    progress: ids.progress,
                },
            },
            proxy,
        );
        self.running = Some(handle);
        self.last_url = Some(url.to_owned());
        ui.set_enabled(ids.start, false)?;
        ui.set_enabled(ids.cancel, true)?;
        ui.set_enabled(ids.retry, false)?;
        ui.set_value(ids.progress, 0)?;
        let short_url = if url.chars().count() > 60 {
            let truncated: String = url.chars().take(59).collect();
            format!("{truncated}…")
        } else {
            url.to_owned()
        };
        ui.set_text(ids.status, &format!("Downloading {short_url} — starting…"))?;
        let _ = ui.set_tooltip(ids.status, url);
        Ok(())
    }
}

impl<B: Backend> App<B> for DownloadManagerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Download manager"))?;
        ui.set_size(window, 780, 640)?;
        ui.set_min_size(window, 640, 480)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.set_container_padding(root, 12)?;
        ui.set_container_gap(root, 8)?;

        let url_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(url_row, ContainerDirection::Horizontal)?;
        ui.attach(root, url_row)?;

        let url_label = ui.create(WidgetKind::Label, Some("URL:"))?;
        ui.attach(url_row, url_label)?;
        ui.set_size(url_label, 60, 22)?;

        let url_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(url_row, url_input)?;
        ui.set_min_size(url_input, 320, 28)?;
        ui.set_flex_grow(url_input, 1.0)?;

        let start = ui.create(WidgetKind::Button, Some("Download"))?;
        ui.attach(url_row, start)?;
        ui.set_size(start, 100, 28)?;
        ui.set_icon(start, Some(IconRole::Play))?;

        let hint = ui.create(
            WidgetKind::Label,
            Some(download_manager_core::DOWNLOAD_HINT),
        )?;
        ui.set_label_wrap(hint, LabelWrap::Word)?;
        ui.attach(root, hint)?;

        let progress = ui.create(WidgetKind::ProgressBar, None)?;
        ui.attach(root, progress)?;
        ui.set_min_size(progress, 0, 22)?;

        let status = ui.create(WidgetKind::Label, Some("Idle — press Download to start."))?;
        ui.set_label_wrap(status, LabelWrap::Word)?;
        ui.attach(root, status)?;

        let button_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(button_row, ContainerDirection::Horizontal)?;
        ui.attach(root, button_row)?;

        let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(button_row, cancel)?;
        ui.set_size(cancel, 100, 28)?;
        ui.set_icon(cancel, Some(IconRole::Stop))?;

        let retry = ui.create(WidgetKind::Button, Some("Retry last"))?;
        ui.attach(button_row, retry)?;
        ui.set_size(retry, 110, 28)?;
        // ARTPROV-UI-005 (B-586, B-1149): action icons across download, cancel, and retry.
        ui.set_icon(retry, Some(IconRole::Refresh))?;

        let paste = ui.create(WidgetKind::Button, Some("Paste URL"))?;
        ui.attach(button_row, paste)?;
        ui.set_size(paste, 115, 28)?;
        ui.set_icon(paste, Some(IconRole::Paste))?;
        let open = ui.create(WidgetKind::Button, Some("Open completed"))?;
        ui.attach(button_row, open)?;
        ui.set_size(open, 145, 28)?;
        ui.set_icon(open, Some(IconRole::Open))?;
        let reveal = ui.create(WidgetKind::Button, Some("Reveal completed"))?;
        ui.attach(button_row, reveal)?;
        ui.set_size(reveal, 155, 28)?;
        ui.set_icon(reveal, Some(IconRole::Folder))?;
        let history_label = ui.create(
            WidgetKind::Label,
            Some("Completed downloads (persisted under the app data directory):"),
        )?;
        ui.set_label_wrap(history_label, LabelWrap::Word)?;
        ui.attach(root, history_label)?;

        let completed = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(completed, "Completed downloads")?;
        ui.attach(root, completed)?;
        ui.set_min_size(completed, 480, 300)?;
        ui.set_flex_grow(completed, 1.0)?;

        // The local demo server gives the window something real to fetch.
        let server = DemoServer::start()
            .map_err(|error| GuiError::Backend(format!("demo server: {error}")))?;
        ui.set_text(url_input, &server.url("/payload-1.bin"))?;
        self.server = Some(server);

        let data_dir = ui.app_data_dir()?;
        self.log_path = CompletedLog::default_path(&data_dir);
        let rows = CompletedLog::load(&self.log_path).rows();
        ui.set_data_list_items(completed, &rows)?;

        ui.set_enabled(cancel, false)?;
        ui.set_enabled(retry, false)?;
        ui.set_layout_root(window)?;
        self.ids = Some(Ids {
            url_input,
            start,
            cancel,
            retry,
            paste,
            open,
            reveal,
            progress,
            status,
            completed,
        });

        if std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some() {
            if rows.is_empty() {
                let mut log = CompletedLog::default();
                log.record(download_manager_core::CompletedEntry {
                    url: "http://127.0.0.1/payload-2.bin".to_string(),
                    file_name: "payload-2.bin".to_string(),
                    bytes: 1024 * 1024,
                    completed_at_ms: download_manager_core::SCREENSHOT_COMPLETED_AT_MS
                        .saturating_sub(120_000),
                });
                let _ = log.save(&self.log_path);
                let seeded_rows = log.rows();
                let _ = ui.set_data_list_items(completed, &seeded_rows);
            }
            if let Some(server) = &self.server {
                let url = server.url("/payload-1.bin");
                let _ = self.start_run(ui, &url);
            }
        }

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::Clicked { widget_id } if widget_id == ids.paste => {
                match ui.backend_mut().clipboard_text() {
                    Ok(Some(text)) => ui.set_text(ids.url_input, text.trim())?,
                    Ok(None) => {
                        ui.set_text(ids.status, "Clipboard is empty")?;
                        let _ = ui.set_tooltip(ids.status, "Clipboard is empty");
                    }
                    Err(e) => {
                        let err_str = e.to_string();
                        let short_err = if err_str.chars().count() > 80 {
                            let truncated: String = err_str.chars().take(79).collect();
                            format!("{truncated}…")
                        } else {
                            err_str.clone()
                        };
                        ui.set_text(ids.status, &format!("Paste failed: {short_err}"))?;
                        let _ = ui.set_tooltip(ids.status, &err_str);
                    }
                }
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } if widget_id == ids.completed => {
                self.selected_file = index.and_then(|index| {
                    CompletedLog::load(&self.log_path)
                        .entries()
                        .get(index)
                        .filter(|e| {
                            std::path::Path::new(&e.file_name).components().count() == 1
                                && !e.file_name.starts_with('.')
                        })
                        .map(|e| self.dest_dir.join(&e.file_name))
                });
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.open || widget_id == ids.reveal => {
                self.open_completed_with(ui, widget_id == ids.reveal, open_in_os)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.start => {
                let url = ui
                    .widget(ids.url_input)
                    .and_then(|spec| spec.text.clone())
                    .unwrap_or_default();
                let url = url.trim().to_owned();
                if url.is_empty() {
                    ui.set_text(ids.status, "Enter a URL first.")?;
                } else {
                    self.start_run(ui, &url)?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.cancel => {
                if let Some(run) = &self.running {
                    run.cancel();
                    ui.set_text(ids.status, "Cancelling — the partial file will be removed…")?;
                    ui.set_enabled(ids.cancel, false)?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.retry => {
                if let Some(url) = self.last_url.clone() {
                    self.start_run(ui, &url)?;
                }
            }
            UiEvent::Task(TaskEvent::Finished { task })
            | UiEvent::Task(TaskEvent::Failed { task, .. })
                if self.running.as_ref().map(|run| run.token.id()) == Some(task) =>
            {
                if let Some(run) = self.running.take() {
                    let _ = run.join();
                }
                self.selected_file = None; // completion prepends history rows; require a fresh selection
                ui.set_enabled(ids.start, true)?;
                ui.set_enabled(ids.cancel, false)?;
                ui.set_enabled(ids.retry, self.last_url.is_some())?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }

    fn finish(&mut self) {
        if let Some(run) = self.running.take() {
            run.stop();
        }
        if let Some(server) = self.server.take() {
            server.shutdown();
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
    let tour = showcase_utils::download_manager_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsDownloadManager",
            "Download manager",
            showcase::Showcased::from_env(showcase_utils::ShowcaseDownloadManagerApp::new(), tour),
        );
    }

    platform_backend::run_app(
        "NativeGuiRsDownloadManager",
        "Download manager",
        DownloadManagerApp::new(),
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

    /// `NATIVE_GUI_SCREENSHOT_MODE` is process-wide, and the app, the demo
    /// server and the worker all read it. Tests run on parallel threads, so
    /// every test that builds the app or runs a download holds this lock;
    /// otherwise the screenshot test's variable leaks into a real download,
    /// which then holds at 25% or seeds a fake history row.
    static SCREENSHOT_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn screenshot_env_lock() -> std::sync::MutexGuard<'static, ()> {
        SCREENSHOT_ENV
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Sets `NATIVE_GUI_SCREENSHOT_MODE` and clears it on drop, even when the
    /// test panics.
    struct ScreenshotModeVar;

    impl ScreenshotModeVar {
        fn set() -> Self {
            std::env::set_var("NATIVE_GUI_SCREENSHOT_MODE", "1");
            Self
        }
    }

    impl Drop for ScreenshotModeVar {
        fn drop(&mut self) {
            std::env::remove_var("NATIVE_GUI_SCREENSHOT_MODE");
        }
    }

    fn wait(app: &mut DownloadManagerApp, ui: &mut Ui<MockBackend>) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.running.is_some() {
            let mut events = Vec::new();
            ui.dispatch_events(|e| events.push(e)).unwrap();
            for event in events {
                app.update(ui, event).unwrap();
            }
            assert!(
                std::time::Instant::now() < deadline,
                "local download timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    #[test]
    fn paste_retry_failure_and_completed_open_reveal_targets() {
        let _env = screenshot_env_lock();
        let root = std::env::temp_dir().join(format!("suite-download-{}", std::process::id()));
        let mut ui = Ui::new(MockBackend::default());
        let mut app = DownloadManagerApp::new();
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        app.dest_dir = root.join("downloads");
        app.log_path = root.join("completed.json");
        let url = app.server.as_ref().unwrap().url("/missing.bin");
        ui.backend_mut()
            .set_clipboard_text(&format!("  {url}\n"))
            .unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.paste,
            },
        )
        .unwrap();
        assert_eq!(
            ui.widget(ids.url_input).unwrap().text.as_deref(),
            Some(url.as_str())
        );
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.start,
            },
        )
        .unwrap();
        wait(&mut app, &mut ui);
        assert!(ui
            .widget(ids.status)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("Failed"));
        assert_eq!(ui.widget(ids.retry).unwrap().enabled, Some(true));
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.retry,
            },
        )
        .unwrap();
        wait(&mut app, &mut ui);
        assert_eq!(app.last_url.as_deref(), Some(url.as_str()));
        let url = app.server.as_ref().unwrap().url("/payload-2.bin");
        ui.set_text(ids.url_input, &url).unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.start,
            },
        )
        .unwrap();
        wait(&mut app, &mut ui);
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.completed,
                index: Some(0),
                selected: None,
            },
        )
        .unwrap();
        let target = app.completed_target(false).unwrap();
        assert!(target.is_file());
        assert_eq!(app.completed_target(true), Some(app.dest_dir.clone()));
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.completed,
                index: None,
                selected: None,
            },
        )
        .unwrap();
        assert!(app.completed_target(false).is_none());
        App::<MockBackend>::finish(&mut app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn label_wrapping_prevents_window_growth() {
        let _env = screenshot_env_lock();
        let mut ui = Ui::new(MockBackend::default());
        let mut app = DownloadManagerApp::new();
        let root = app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();

        // Status label has Word wrap enabled.
        assert_eq!(ui.widget(ids.status).unwrap().label_wrap, LabelWrap::Word);

        // Setting a 300-character error does not change root geometry.
        let long_err = "A".repeat(300);
        ui.set_text(ids.status, &long_err).unwrap();
        assert_eq!(ui.widget(root).unwrap().size, Some((780, 640)));
        App::<MockBackend>::finish(&mut app);
    }

    #[test]
    fn screenshot_mode_download_reports_a_fixed_quarter() {
        let mut ui = Ui::new(MockBackend::default());
        let status = ui.create(WidgetKind::Label, Some("idle")).unwrap();
        let progress = ui.create(WidgetKind::ProgressBar, None).unwrap();
        let list = ui.create(WidgetKind::DataList, None).unwrap();
        let scratch = std::env::temp_dir().join(format!(
            "native_gui_dl_hold_{}_{}",
            std::process::id(),
            download_manager_core::now_ms()
        ));
        let config = download_manager_core::RunConfig {
            url: "http://demo.local/payload-1.bin".to_owned(),
            dest_dir: scratch.join("downloads"),
            log_path: download_manager_core::CompletedLog::default_path(&scratch),
            targets: download_manager_core::RunTargets {
                list,
                status,
                progress,
            },
        };
        let proxy = ui.task_proxy();
        let token = proxy.start_task();
        let worker_token = token.clone();
        let worker_proxy = proxy.clone();
        // 22 chunks of 96 KiB: a quarter falls half-way through the sixth
        // chunk, and the reported count is exactly a quarter regardless.
        let worker = std::thread::spawn(move || {
            let mut transport = download_manager_core::ScriptedTransport::new(vec![
                download_manager_core::ScriptPlan::patterned(96 * 1024, 22),
            ]);
            download_manager_core::run_download_with(
                &mut transport,
                config,
                &worker_proxy,
                &worker_token,
                true,
            )
        });
        let expected = "Downloading payload-1.bin — 25% (528.0 KiB of 2.0 MiB)";
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut reached = false;
        while std::time::Instant::now() < deadline {
            ui.drain_task_commands();
            let text = ui.widget(status).and_then(|spec| spec.text.clone());
            let pct = ui.widget(progress).and_then(|spec| spec.value);
            if text.as_deref() == Some(expected) && pct == Some(25) {
                reached = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(reached, "status never read: {expected}");
        assert_eq!(ui.widget(progress).unwrap().value, Some(25));
        // It holds there until cancelled.
        std::thread::sleep(std::time::Duration::from_millis(100));
        ui.drain_task_commands();
        assert_eq!(ui.widget(progress).unwrap().value, Some(25));
        token.cancel();
        let outcome = worker.join().expect("worker joins");
        assert!(matches!(
            outcome,
            download_manager_core::RunOutcome::Cancelled { .. }
        ));
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn screenshot_mode_starts_download_and_seeds_history() {
        let _env = screenshot_env_lock();
        let _var = ScreenshotModeVar::set();
        let mut ui = Ui::new(MockBackend::default());
        let mut app = DownloadManagerApp::new();
        let _ = app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();

        // Download started immediately in screenshot mode.
        assert!(app.running.is_some());
        assert_eq!(ui.widget(ids.start).unwrap().enabled, Some(false));
        assert_eq!(ui.widget(ids.cancel).unwrap().enabled, Some(true));

        App::<MockBackend>::finish(&mut app);
    }

    #[test]
    fn open_completed_reports_missing_selection_and_unsupported_error() {
        let err = open_in_os_unsupported(std::path::Path::new("payload.bin"))
            .expect_err("browser open must return Unsupported");
        assert_eq!(err.kind(), std::io::ErrorKind::Unsupported);

        let root = std::env::temp_dir().join(format!("dm-open-b1717-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("payload.bin");
        std::fs::write(&file, b"ok").unwrap();

        let mut ui = Ui::new(MockBackend::default());
        let status = ui.create(WidgetKind::Label, Some("idle")).unwrap();
        let mut app = DownloadManagerApp::new();
        app.ids = Some(Ids {
            url_input: status,
            start: status,
            cancel: status,
            retry: status,
            paste: status,
            open: status,
            reveal: status,
            progress: status,
            status,
            completed: status,
        });

        app.open_completed_with(&mut ui, false, open_in_os_unsupported)
            .unwrap();
        assert_eq!(
            ui.widget(status).unwrap().text.as_deref(),
            Some("Select an existing completed download first")
        );

        app.selected_file = Some(file);
        app.open_completed_with(&mut ui, false, open_in_os_unsupported)
            .unwrap();
        let text = ui.widget(status).unwrap().text.as_deref().unwrap();
        assert!(
            text.starts_with("Open failed:") && text.contains("not supported in the browser"),
            "unexpected download open error status: {text}"
        );
        assert_eq!(
            ui.widget(status).unwrap().tooltip.as_deref(),
            Some("Opening or revealing local files is not supported in the browser")
        );

        std::fs::remove_dir_all(root).unwrap();
    }
}
