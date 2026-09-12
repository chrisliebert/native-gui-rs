//! Backend-agnostic background-job model for the background-tasks example pair.
//!
//! Both `gui_background_tasks` and `mock_background_tasks` build on this
//! module; it only uses the shared `Ui`/`UiProxy` API, never backend or
//! platform types. Worker threads post commands through a [`UiProxy`]; the
//! UI thread drains and applies them (`Ui::drain_task_commands`) while it
//! waits for events.
//!
//! The work itself is simulated (bounded sleep per step) so the example stays
//! dependency-free and portable — the threading and command contract is the
//! real subject, not the workload.

#![allow(dead_code)]

use native_gui_rs::{TaskSendError, TaskToken, UiProxy, WidgetId};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// One entry in the jobs list: a named simulated unit of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSpec {
    /// Display name, e.g. `"Index 24,000 files"`.
    pub name: String,
    /// Number of progress steps the worker performs.
    pub steps: u32,
    /// Simulated per-step work time.
    pub delay_ms: u64,
}

impl JobSpec {
    /// Creates a job spec.
    pub fn new(name: &str, steps: u32, delay_ms: u64) -> Self {
        Self {
            name: name.to_owned(),
            steps,
            delay_ms,
        }
    }
}

/// The demo jobs shown by both binaries.
pub fn default_jobs() -> Vec<JobSpec> {
    vec![
        JobSpec::new("Index 24,000 files", 48, 25),
        JobSpec::new("Scan 120 MB archive", 80, 15),
        JobSpec::new("Render 640 tiles", 40, 30),
    ]
}

/// Widgets a worker keeps up to date through the proxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobTargets {
    /// Status label (per-step progress line, then the final outcome).
    pub status: WidgetId,
    /// Progress bar, 0-100.
    pub progress: WidgetId,
}

/// Percent complete for 1-based `step` of `steps`, clamped to 0-100.
///
/// `steps == 0` counts as complete so callers never divide by zero.
pub fn percent(step: u32, steps: u32) -> i32 {
    if steps == 0 {
        return 100;
    }
    let step = step.min(steps) as u64;
    ((step * 100) / steps as u64) as i32
}

/// Status line shown while a job runs.
pub fn status_line(name: &str, step: u32, steps: u32) -> String {
    format!("{name}: {}% ({step}/{steps})", percent(step, steps))
}

/// Final status line, distinguishing completion from cancellation.
pub fn final_line(name: &str, cancelled: bool) -> String {
    if cancelled {
        format!("{name}: cancelled")
    } else {
        format!("{name}: done")
    }
}

/// Posts one step's updates: status text, progress value, and progress event.
pub fn post_step(
    proxy: &UiProxy,
    token: &TaskToken,
    targets: JobTargets,
    spec: &JobSpec,
    step: u32,
) -> Result<(), TaskSendError> {
    let pct = percent(step, spec.steps);
    proxy.set_text(targets.status, status_line(&spec.name, step, spec.steps))?;
    proxy.set_value(targets.progress, pct)?;
    proxy.progress(token, f64::from(pct))
}

/// Runs the whole job on the calling thread until it completes or the token
/// is cancelled, then posts the final status line and `Finished`.
///
/// The headless walkthrough calls this directly (deterministic ordering, no
/// threads); [`spawn_job`] wraps it in a worker thread. Intermediate updates
/// are dropped when the queue is full, and the loop stops quietly once the
/// UI is gone (`TaskSendError::Closed`).
pub fn run_job(proxy: &UiProxy, token: &TaskToken, targets: JobTargets, spec: &JobSpec) {
    let mut step = 0;
    while step < spec.steps {
        if token.is_cancelled() {
            break;
        }
        step += 1;
        if spec.delay_ms > 0 {
            thread::sleep(Duration::from_millis(spec.delay_ms));
        }
        match post_step(proxy, token, targets, spec, step) {
            Ok(()) => {}
            // Drop intermediate updates rather than blocking the worker.
            Err(TaskSendError::Full) => {}
            // The UI is gone: stop quietly (further posts fail closed).
            Err(TaskSendError::Closed) => return,
        }
    }

    let cancelled = token.is_cancelled();
    let _ = proxy.set_text(targets.status, final_line(&spec.name, cancelled));
    let _ = proxy.finish(token);
}

/// Spawns the simulated job on a worker thread.
///
/// The worker only ever touches the [`UiProxy`] and its [`TaskToken`]; it
/// never holds or mutates `Ui`.
pub fn spawn_job(
    proxy: UiProxy,
    token: TaskToken,
    targets: JobTargets,
    spec: JobSpec,
) -> JoinHandle<()> {
    thread::spawn(move || run_job(&proxy, &token, targets, &spec))
}

/// UI-side bookkeeping for one running job.
#[derive(Debug)]
pub struct RunningJob {
    /// The spec the worker is executing.
    pub spec: JobSpec,
    /// Cancellation handle (the worker holds a clone).
    pub token: TaskToken,
    /// Worker handle, joined when the task reports finished/failed.
    pub handle: JoinHandle<()>,
}

impl RunningJob {
    /// Asks the worker to stop at the next step boundary.
    pub fn request_cancel(&self) {
        self.token.cancel();
    }

    /// Returns `true` once cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Waits for the worker thread to exit (it posts `Finished` before
    /// returning, so this is fast once the finish event was observed).
    pub fn join(self) {
        let _ = self.handle.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_reports_progress_and_clamps() {
        assert_eq!(percent(0, 4), 0);
        assert_eq!(percent(1, 4), 25);
        assert_eq!(percent(3, 4), 75);
        assert_eq!(percent(4, 4), 100);
        // Over-shoots clamp to 100 instead of overflowing.
        assert_eq!(percent(9, 4), 100);
        // Degenerate spec: an empty job counts as complete.
        assert_eq!(percent(0, 0), 100);
    }

    #[test]
    fn status_lines_read_well() {
        assert_eq!(status_line("Index", 1, 4), "Index: 25% (1/4)");
        assert_eq!(final_line("Index", false), "Index: done");
        assert_eq!(final_line("Index", true), "Index: cancelled");
    }

    #[test]
    fn running_job_cancel_round_trip() {
        use native_gui_rs::backend::mock::MockBackend;
        use native_gui_rs::{Ui, WidgetKind};

        let mut ui = Ui::new(MockBackend::default());
        let status = ui
            .create(WidgetKind::Label, None)
            .expect("status label should be created");
        let progress = ui
            .create(WidgetKind::ProgressBar, None)
            .expect("progress bar should be created");
        let proxy = ui.task_proxy();
        let token = proxy.start_task();

        // Long enough that the immediate cancel always wins the race.
        let handle = spawn_job(
            proxy,
            token.clone(),
            JobTargets { status, progress },
            JobSpec::new("noop", 1000, 2),
        );
        let job = RunningJob {
            spec: JobSpec::new("noop", 1000, 2),
            token,
            handle,
        };

        assert!(!job.is_cancelled());
        job.request_cancel();
        assert!(job.is_cancelled());
        job.join();

        // The drain applies the final status line and surfaces the finish.
        let report = ui.drain_task_commands();
        assert!(report.total() >= 2, "final text + finished: {report:?}");
        assert_eq!(report.rejected, 0);
        assert_eq!(
            ui.widget(status).and_then(|spec| spec.text.as_deref()),
            Some("noop: cancelled")
        );
    }
}
