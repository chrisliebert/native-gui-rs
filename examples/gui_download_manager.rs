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

#[path = "common/download_manager_core.rs"]
mod download_manager_core;

use download_manager_core::{
    spawn_download, CompletedLog, DemoServer, HttpTransport, RunConfig, RunHandle, RunTargets,
};
use native_gui_rs::app::{self, App, AppFlow};
use native_gui_rs::{
    Backend, GuiError, GuiResult, IconRole, TaskEvent, Ui, UiEvent, WidgetId, WidgetKind,
};
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct Ids {
    url_input: WidgetId,
    start: WidgetId,
    cancel: WidgetId,
    retry: WidgetId,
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
        }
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
        ui.set_text(ids.status, &format!("Downloading {url} — starting…"))?;
        Ok(())
    }
}

impl<B: Backend> App<B> for DownloadManagerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Download manager"))?;
        ui.set_size(window, 780, 640)?;

        let url_label = ui.create(WidgetKind::Label, Some("URL:"))?;
        ui.attach(window, url_label)?;
        ui.set_position(url_label, 16, 12)?;
        ui.set_size(url_label, 60, 22)?;

        let url_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(window, url_input)?;
        ui.set_position(url_input, 16, 36)?;
        ui.set_size(url_input, 640, 28)?;

        let start = ui.create(WidgetKind::Button, Some("Download"))?;
        ui.attach(window, start)?;
        ui.set_position(start, 664, 36)?;
        ui.set_size(start, 100, 28)?;

        let hint = ui.create(
            WidgetKind::Label,
            Some(
                "Demo server files: /payload-1.bin (3 MiB), /payload-2.bin (1 MiB), /notes.txt — or paste any http:// URL (the client builds without TLS).",
            ),
        )?;
        ui.attach(window, hint)?;
        ui.set_position(hint, 16, 72)?;
        ui.set_size(hint, 748, 22)?;

        let progress = ui.create(WidgetKind::ProgressBar, None)?;
        ui.attach(window, progress)?;
        ui.set_position(progress, 16, 100)?;
        ui.set_size(progress, 748, 22)?;

        let status = ui.create(WidgetKind::Label, Some("Idle — press Download to start."))?;
        ui.attach(window, status)?;
        ui.set_position(status, 16, 130)?;
        ui.set_size(status, 748, 22)?;

        let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(window, cancel)?;
        ui.set_position(cancel, 16, 160)?;
        ui.set_size(cancel, 100, 28)?;

        let retry = ui.create(WidgetKind::Button, Some("Retry last"))?;
        ui.attach(window, retry)?;
        ui.set_position(retry, 126, 160)?;
        ui.set_size(retry, 110, 28)?;
        // ARTPROV-UI-005 (B-586): the retry action carries the stock
        // refresh art; Download/Cancel have no shipped role describing them.
        ui.set_icon(retry, Some(IconRole::Refresh))?;

        let history_label = ui.create(
            WidgetKind::Label,
            Some("Completed downloads (persisted under the app data directory):"),
        )?;
        ui.attach(window, history_label)?;
        ui.set_position(history_label, 16, 200)?;
        ui.set_size(history_label, 748, 22)?;

        let completed = ui.create(WidgetKind::DataList, None)?;
        ui.attach(window, completed)?;
        ui.set_position(completed, 16, 226)?;
        ui.set_size(completed, 748, 396)?;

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
        self.ids = Some(Ids {
            url_input,
            start,
            cancel,
            retry,
            progress,
            status,
            completed,
        });
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        match event {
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
                    ui.set_text(
                        ids.status,
                        "Cancelling — the partial file will be removed…",
                    )?;
                    ui.set_enabled(ids.cancel, false)?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.retry => {
                if let Some(url) = self.last_url.clone() {
                    self.start_run(ui, &url)?;
                }
            }
            UiEvent::Task(TaskEvent::Finished { task })
            | UiEvent::Task(TaskEvent::Failed { task, .. }) => {
                if self.running.as_ref().map(|run| run.token.id()) == Some(task) {
                    if let Some(run) = self.running.take() {
                        let _ = run.join();
                    }
                    ui.set_enabled(ids.start, true)?;
                    ui.set_enabled(ids.cancel, false)?;
                    ui.set_enabled(ids.retry, self.last_url.is_some())?;
                }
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

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run("Download manager", DownloadManagerApp::new())
}
