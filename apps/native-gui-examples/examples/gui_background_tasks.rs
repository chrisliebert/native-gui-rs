//! Native background-tasks demo: worker threads report progress through a
//! `UiProxy` without ever touching `Ui`.
//!
//! Pick a simulated job, press Start, and watch the worker post progress
//! commands that the UI thread drains on its normal event loop. Cancel stops
//! the worker cooperatively at the next step boundary.
//!
//! The shared model lives in `examples/common/background_jobs.rs`; the
//! headless counterpart is `examples/mock_background_tasks.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/background_jobs.rs"]
mod background_jobs;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use background_jobs::{
    default_jobs, spawn_job_with_history, status_line, HistoryList, JobSpec, JobTargets, RunningJob,
};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{ContainerDirection, IconRole, TaskEvent, Ui, UiEvent, WidgetId, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
type AppUi = Ui<platform_backend::NativeBackend>;

/// Log lines kept visible at once.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const LOG_LINES: usize = 7;

/// Pushes the capped event log into the log widget.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn refresh_log(ui: &mut AppUi, log_widget: WidgetId, lines: &[String]) {
    let start = lines.len().saturating_sub(LOG_LINES);
    let text = lines[start..].join("\n");
    let _ = ui.set_text(log_widget, &text);
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsBackgroundTasks").expect("create backend");
    let mut ui = Ui::new(backend);

    let jobs = default_jobs();
    let proxy = ui.task_proxy();

    let window = ui
        .create(WidgetKind::Window, Some("Background tasks"))
        .expect("window should be created");
    ui.set_size(window, 660, 470).expect("size window");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root should be vertical");
    ui.set_flex_grow(root, 1.0).expect("root should grow");
    ui.attach(window, root).expect("attach root");

    let intro = ui
        .create(
            WidgetKind::Label,
            Some("Workers post commands through UiProxy; the UI thread drains them while it waits for events."),
        )
        .expect("intro label should be created");
    ui.attach(root, intro).expect("attach intro");
    ui.set_position(intro, 16, 12).expect("position intro");
    ui.set_min_size(intro, 620, 24).expect("size intro");

    let jobs_list = ui
        .create(WidgetKind::DataList, None)
        .expect("jobs list should be created");
    ui.set_accessible_name(jobs_list, "Jobs")
        .expect("name jobs_list");
    ui.attach(root, jobs_list).expect("attach jobs list");
    ui.set_position(jobs_list, 16, 48)
        .expect("position jobs list");
    ui.set_min_size(jobs_list, 300, 180)
        .expect("size jobs list");
    ui.set_flex_grow(jobs_list, 1.0)
        .expect("jobs list should grow");
    let names: Vec<String> = jobs.iter().map(|job| job.name.clone()).collect();
    ui.set_data_list_items(jobs_list, &names)
        .expect("populate jobs list");
    ui.set_selected_index(jobs_list, 0)
        .expect("preselect first job");

    let status = ui
        .create(WidgetKind::Label, Some("idle"))
        .expect("status label should be created");
    ui.attach(root, status).expect("attach status");
    ui.set_position(status, 332, 48).expect("position status");
    ui.set_min_size(status, 304, 24).expect("size status");

    let progress = ui
        .create(WidgetKind::ProgressBar, None)
        .expect("progress bar should be created");
    ui.attach(root, progress).expect("attach progress");
    ui.set_position(progress, 332, 80)
        .expect("position progress");
    ui.set_min_size(progress, 304, 24).expect("size progress");

    let start_button = ui
        .create(WidgetKind::Button, Some("Start"))
        .expect("start button should be created");
    ui.attach(root, start_button).expect("attach start button");
    ui.set_position(start_button, 332, 120)
        .expect("position start button");
    ui.set_min_size(start_button, 140, 32)
        .expect("size start button");
    ui.set_icon(start_button, Some(IconRole::Play))
        .expect("start button icon");

    let cancel_button = ui
        .create(WidgetKind::Button, Some("Cancel"))
        .expect("cancel button should be created");
    ui.attach(root, cancel_button)
        .expect("attach cancel button");
    ui.set_position(cancel_button, 496, 120)
        .expect("position cancel button");
    ui.set_min_size(cancel_button, 140, 32)
        .expect("size cancel button");
    ui.set_icon(cancel_button, Some(IconRole::Stop))
        .expect("cancel button icon");
    ui.set_enabled(cancel_button, false)
        .expect("disable cancel button");

    let log_widget = ui
        .create(WidgetKind::TextArea, Some("Select a job and press Start."))
        .expect("log should be created");
    ui.attach(root, log_widget).expect("attach log");
    ui.set_position(log_widget, 16, 344).expect("position log");
    ui.set_min_size(log_widget, 620, 100).expect("size log");
    ui.set_flex_grow(log_widget, 1.0).expect("log should grow");

    let history_list = ui
        .create(WidgetKind::DataList, None)
        .expect("history list should be created");
    ui.set_accessible_name(history_list, "History")
        .expect("name history_list");
    ui.attach(root, history_list).expect("attach history list");
    ui.set_position(history_list, 332, 164)
        .expect("position history list");
    ui.set_min_size(history_list, 304, 120)
        .expect("size history list");
    ui.set_flex_grow(history_list, 0.6)
        .expect("history should grow");

    let targets = JobTargets { status, progress };
    let history = HistoryList::new(history_list, ["Run history".to_owned()]);
    ui.set_data_list_items(history_list, &history.rows())
        .expect("seed history list");
    let mut running: Option<RunningJob> = None;
    let mut selected = 0usize;
    let mut log_lines = vec!["Select a job and press Start.".to_owned()];
    let apply_layout = |ui: &mut AppUi, width: i32, height: i32| {
        let content_width = (width - 32).max(580);
        let left_width = ((content_width - 16) / 2).max(260);
        let right_x = 16 + left_width + 16;
        let right_width = (content_width - left_width - 16).max(260);
        let middle_height = (height - 210).max(180);
        let log_y = 48 + middle_height + 16;
        let log_height = (height - log_y - 24).max(100);
        let _ = ui.set_size(intro, content_width, 24);
        let _ = ui.set_size(jobs_list, left_width, middle_height);
        let _ = ui.set_size(status, right_width, 24);
        let _ = ui.set_size(progress, right_width, 24);
        let _ = ui.set_position(status, right_x, 48);
        let _ = ui.set_position(progress, right_x, 80);
        let _ = ui.set_position(start_button, right_x, 120);
        let _ = ui.set_position(cancel_button, right_x + 164, 120);
        let _ = ui.set_position(history_list, right_x, 164);
        let _ = ui.set_size(history_list, right_width, (middle_height - 116).max(120));
        let _ = ui.set_position(log_widget, 16, log_y);
        let _ = ui.set_size(log_widget, content_width, log_height);
    };
    apply_layout(&mut ui, 660, 470);

    ui.set_layout_root(window)
        .expect("register resize layout root");
    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_BACKGROUND_TASKS_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose) {
            Ok(Some(event)) => event,
            Ok(None) => {
                autoclose.report();
                break;
            }
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        match event {
            UiEvent::WindowClosed { .. } => {
                // Cancel and join before exiting so no worker outlives the UI.
                if let Some(job) = running.take() {
                    job.request_cancel();
                    job.join();
                }
                break;
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == jobs_list => {
                if index < jobs.len() {
                    selected = index;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == start_button => {
                if running.is_none() {
                    let spec = jobs
                        .get(selected)
                        .cloned()
                        .unwrap_or_else(|| JobSpec::new("job", 10, 25));
                    let token = proxy.start_task();
                    let _ = ui.set_text(status, &status_line(&spec.name, 0, spec.steps));
                    let _ = ui.set_enabled(start_button, false);
                    let _ = ui.set_enabled(cancel_button, true);
                    log_lines.push(format!("start {}", spec.name));
                    refresh_log(&mut ui, log_widget, &log_lines);
                    let handle = spawn_job_with_history(
                        proxy.clone(),
                        token.clone(),
                        targets,
                        spec.clone(),
                        Some(history.clone()),
                    );
                    running = Some(RunningJob {
                        spec,
                        token,
                        handle,
                    });
                } else {
                    log_lines.push("a job is already running".to_owned());
                    refresh_log(&mut ui, log_widget, &log_lines);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == cancel_button => {
                if let Some(job) = &running {
                    job.request_cancel();
                    log_lines.push(format!("cancel requested for {}", job.spec.name));
                    refresh_log(&mut ui, log_widget, &log_lines);
                }
            }
            UiEvent::Task(TaskEvent::Progress { .. }) => {
                // Widgets are already updated by the worker's own commands;
                // the lifecycle event is informational for apps that want to
                // keep their own progress state.
            }
            UiEvent::WindowResized { width, height, .. } if width > 0 && height > 0 => {
                apply_layout(&mut ui, width, height);
            }
            UiEvent::Task(TaskEvent::Finished { task }) => {
                if let Some(job) = running.take() {
                    if job.token.id() == task {
                        let cancelled = job.is_cancelled();
                        log_lines.push(if cancelled {
                            format!("finished {} (cancelled)", job.spec.name)
                        } else {
                            format!("finished {}", job.spec.name)
                        });
                        job.join();
                        let _ = ui.set_enabled(start_button, true);
                        let _ = ui.set_enabled(cancel_button, false);
                    } else {
                        // Stale completion for an older task: ignore it.
                        log_lines.push(format!("ignored stale completion {task}"));
                        running = Some(job);
                    }
                    refresh_log(&mut ui, log_widget, &log_lines);
                }
            }
            UiEvent::Task(TaskEvent::Failed { task, message }) => {
                if let Some(job) = running.take() {
                    if job.token.id() == task {
                        log_lines.push(format!("failed {}: {message}", job.spec.name));
                        job.join();
                        let _ = ui.set_enabled(start_button, true);
                        let _ = ui.set_enabled(cancel_button, false);
                    } else {
                        running = Some(job);
                    }
                    refresh_log(&mut ui, log_widget, &log_lines);
                }
            }
            _ => {}
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
