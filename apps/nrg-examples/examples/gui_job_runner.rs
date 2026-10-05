//! Native job runner and build dashboard demo.
//!
//! Spawns background subprocesses, bounds concurrency, streams stdout/stderr
//! logs with ANSI escape parsing/stripping, and shows per-job status pills and
//! elapsed timers.
//!
//! The shared model lives in `examples/common/job_runner.rs`; the headless
//! counterpart is `examples/mock_job_runner.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/job_runner.rs"]
mod job_runner;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use job_runner::{
    build_job_runner_ui, default_demo_jobs, refresh_job_runner_ui, JobRunner,
};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use nrg::{Ui, UiEvent};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsJobRunner").expect("create backend");
    let mut ui = Ui::new(backend);
    let proxy = ui.task_proxy();

    let mut runner = JobRunner::new(default_demo_jobs(), 2);
    let ids = build_job_runner_ui(&mut ui, &runner).expect("build dashboard UI");

    ui.show(ids.window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NGRS_JOB_RUNNER_AUTOCLOSE_MS (or NGRS_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose) {
            Ok(Some(ev)) => ev,
            Ok(None) => {
                autoclose.report();
                break;
            }
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        // Drain any messages from running workers
        runner.drain_messages(Some(proxy.clone()));

        match event {
            UiEvent::WindowClosed { .. } => {
                runner.stop_all();
                break;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.run_btn => {
                runner.start_all(Some(proxy.clone()));
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.stop_btn => {
                runner.stop_all();
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.clear_btn => {
                runner.reset_all();
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.dec_concurrency_btn => {
                let limit = runner.concurrency_limit.saturating_sub(1);
                runner.set_concurrency_limit(limit);
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.inc_concurrency_btn => {
                let limit = runner.concurrency_limit.saturating_add(1);
                runner.set_concurrency_limit(limit);
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.jobs_list => {
                runner.select(index);
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            UiEvent::Task(_) => {
                let _ = refresh_job_runner_ui(&mut ui, &ids, &runner);
            }
            _ => {}
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
