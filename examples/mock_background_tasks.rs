//! Headless walkthrough for the background-task command proxy (default
//! features, CI-runnable).
//!
//! Drives the `UiProxy` contract from `src/async_ui.rs` through FIFO
//! ordering, bounded-queue overflow, cancellation, teardown, stale-widget
//! rejection, and real worker threads — the scenarios `gui_background_tasks`
//! exposes interactively.

#[path = "common/background_jobs.rs"]
mod background_jobs;

use background_jobs::{
    default_jobs, final_line, percent, post_step, run_job, spawn_job, spawn_job_with_history,
    status_line, HistoryList, JobSpec, JobTargets, RunningJob,
};
use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{
    TaskDrainReport, TaskEvent, TaskSendError, Ui, UiEvent, UiProxy, WidgetKind,
    DEFAULT_TASK_QUEUE_CAPACITY,
};
use std::time::{Duration, Instant};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

/// A minimal UI plus the proxy and worker targets used by the scenarios.
struct Fixture {
    ui: Ui<MockBackend>,
    proxy: UiProxy,
    targets: JobTargets,
}

impl Fixture {
    fn new() -> Self {
        let mut ui = Ui::new(MockBackend::default());
        let status = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("status label should be created");
        let progress = ui
            .create(WidgetKind::ProgressBar, None)
            .expect("progress bar should be created");
        let proxy = ui.task_proxy();
        Fixture {
            ui,
            proxy,
            targets: JobTargets { status, progress },
        }
    }

    fn status_text(&self) -> Option<String> {
        self.ui
            .widget(self.targets.status)
            .and_then(|spec| spec.text.clone())
    }

    fn progress_value(&self) -> Option<i32> {
        self.ui
            .widget(self.targets.progress)
            .and_then(|spec| spec.value)
    }

    fn drain(&mut self) -> TaskDrainReport {
        self.ui.drain_task_commands()
    }

    /// Collects queued task events without blocking.
    fn drain_events(&mut self) -> Vec<UiEvent> {
        let mut events = Vec::new();
        while let Ok(Some(event)) = self.ui.poll_event() {
            events.push(event);
        }
        events
    }

    /// Waits for events until a task reports finished (bounded by `timeout`).
    fn collect_until_finished(&mut self, timeout: Duration) -> Vec<UiEvent> {
        let deadline = Instant::now() + timeout;
        let mut events = Vec::new();
        while Instant::now() < deadline {
            match self.ui.wait_event() {
                Ok(event) => {
                    let finished = matches!(event, UiEvent::Task(TaskEvent::Finished { .. }));
                    events.push(event);
                    if finished {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        events
    }
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    // 1. Pure model helpers.
    harness.check(
        percent(0, 4) == 0
            && percent(1, 4) == 25
            && percent(3, 4) == 75
            && percent(4, 4) == 100
            && percent(9, 4) == 100
            && percent(0, 0) == 100,
        "percent covers boundaries, clamps, and empty jobs",
    );
    harness.check(
        status_line("Index", 1, 4) == "Index: 25% (1/4)",
        "status_line formats the progress line",
    );
    harness.check(
        final_line("Index", true) == "Index: cancelled"
            && final_line("Index", false) == "Index: done",
        "final_line distinguishes cancelled from done",
    );
    let jobs = default_jobs();
    harness.check(
        jobs.len() == 3 && jobs.iter().all(|job| job.steps > 0),
        "default_jobs exposes runnable specs",
    );

    // 2. Task IDs, capacity, and lazy proxy reuse.
    let mut fixture = Fixture::new();
    let first = fixture.proxy.start_task();
    let second = fixture.proxy.start_task();
    let clone = fixture.proxy.clone();
    let third = clone.start_task();
    harness.check(
        first.id().0 == 1 && second.id().0 == 2 && third.id().0 == 3,
        "start_task allocates unique monotonic ids across clones",
    );
    harness.check(
        fixture.proxy.capacity() == DEFAULT_TASK_QUEUE_CAPACITY,
        "queue capacity matches the documented bound",
    );
    let same_channel = fixture.ui.task_proxy();
    let fourth = same_channel.start_task();
    harness.check(
        fourth.id().0 == 4,
        "task_proxy clones share one channel and id counter",
    );

    // 3. Queued commands stay inert until the UI thread drains.
    let spec = JobSpec::new("Index 4 files", 4, 0);
    post_step(&fixture.proxy, &first, fixture.targets, &spec, 1).expect("post step");
    harness.check(
        fixture.status_text().as_deref() == Some("idle") && fixture.progress_value().is_none(),
        "queued commands do not touch widgets before the drain",
    );
    let report = fixture.drain();
    harness.check(
        report
            == TaskDrainReport {
                applied: 3,
                rejected: 0,
            },
        "drain applies one step's three commands",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("Index 4 files: 25% (1/4)"),
        "worker status line lands through SetText",
    );
    harness.check(
        fixture.progress_value() == Some(25),
        "worker progress lands through SetValue",
    );
    harness.check(
        fixture.drain_events()
            == vec![UiEvent::Task(TaskEvent::Progress {
                task: first.id(),
                value: 25.0,
            })],
        "Progress lifecycle event surfaces through poll_event",
    );
    harness.check(
        fixture.ui.poll_event().expect("poll").is_none(),
        "event queue is empty after draining",
    );

    // 4. Full inline run: command count, final state, event stream.
    let run_spec = JobSpec::new("Inline job", 4, 0);
    run_job(&fixture.proxy, &second, fixture.targets, &run_spec);
    let report = fixture.drain();
    harness.check(
        report
            == TaskDrainReport {
                applied: 3 * 4 + 2,
                rejected: 0,
            },
        "inline run posts three commands per step plus final text and finish",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("Inline job: done"),
        "inline run ends with the done line",
    );
    harness.check(
        fixture.progress_value() == Some(100),
        "inline run reaches 100%",
    );
    let events = fixture.drain_events();
    let progress_values: Vec<f64> = events
        .iter()
        .filter_map(|event| match event {
            UiEvent::Task(TaskEvent::Progress { value, .. }) => Some(*value),
            _ => None,
        })
        .collect();
    harness.check(
        progress_values == vec![25.0, 50.0, 75.0, 100.0],
        "event stream reports every step in order",
    );
    harness.check(
        events.last() == Some(&UiEvent::Task(TaskEvent::Finished { task: second.id() })),
        "event stream ends with one Finished for the task",
    );

    // 5. FIFO ordering keeps the last write.
    fixture
        .proxy
        .set_text(fixture.targets.status, "first")
        .expect("post");
    fixture
        .proxy
        .set_text(fixture.targets.status, "second")
        .expect("post");
    let report = fixture.drain();
    harness.check(
        report.applied == 2 && fixture.status_text().as_deref() == Some("second"),
        "FIFO order keeps the last write",
    );

    // 6. Cancellation before the first step.
    let cancel_spec = JobSpec::new("Cancelled job", 50, 0);
    third.cancel();
    run_job(&fixture.proxy, &third, fixture.targets, &cancel_spec);
    let report = fixture.drain();
    harness.check(
        report.applied == 2 && fixture.status_text().as_deref() == Some("Cancelled job: cancelled"),
        "pre-cancelled run posts only the cancelled line and finish",
    );
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: third.id() })],
        "pre-cancelled run emits exactly one completion event",
    );

    // 7. Mid-run cancellation on a real worker thread.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let spec = JobSpec::new("Long job", 2000, 2);
    let job = RunningJob {
        spec: spec.clone(),
        token: token.clone(),
        handle: spawn_job(fixture.proxy.clone(), token.clone(), fixture.targets, spec),
    };

    // Wait until at least one step landed so cancellation is mid-flight.
    let deadline = Instant::now() + Duration::from_secs(5);
    while fixture.progress_value().is_none() && Instant::now() < deadline {
        let _ = fixture.drain();
        std::thread::sleep(Duration::from_millis(5));
    }
    let partial = fixture.progress_value().unwrap_or(-1);
    harness.check(
        (0..100).contains(&partial),
        "worker makes partial progress before cancellation",
    );

    job.request_cancel();
    harness.check(job.is_cancelled(), "RunningJob cancels cooperatively");
    let events = fixture.collect_until_finished(Duration::from_secs(5));
    harness.check(
        events.iter().all(|event| matches!(event, UiEvent::Task(_))),
        "no internal wake markers leak into the event stream",
    );
    harness.check(
        events.last() == Some(&UiEvent::Task(TaskEvent::Finished { task: token.id() })),
        "mid-run cancellation still reports exactly one completion",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("Long job: cancelled"),
        "mid-run cancellation writes the cancelled line",
    );
    let after_cancel = fixture.progress_value().unwrap_or(-1);
    harness.check(
        (0..100).contains(&after_cancel),
        "cancellation never jumps the progress bar to 100%",
    );
    job.join();

    // 8. Real worker thread completing normally.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let spec = JobSpec::new("Fast job", 6, 0);
    let handle = spawn_job(fixture.proxy.clone(), token.clone(), fixture.targets, spec);
    let events = fixture.collect_until_finished(Duration::from_secs(5));
    harness.check(
        events.last() == Some(&UiEvent::Task(TaskEvent::Finished { task: token.id() })),
        "worker thread completion surfaces as a Finished event",
    );
    harness.check(
        fixture.progress_value() == Some(100)
            && fixture.status_text().as_deref() == Some("Fast job: done"),
        "worker thread finishes at 100% with the done line",
    );
    handle.join().expect("worker should join");

    // 9. Duplicate completion is delivered as-is (apps dedupe by task id).
    fixture.proxy.finish(&token).expect("post duplicate");
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })],
        "duplicate completion is delivered as-is",
    );

    // 10. Mutation-only batches apply without synthesizing events.
    let mut fixture = Fixture::new();
    fixture
        .proxy
        .set_value(fixture.targets.progress, 7)
        .expect("post");
    harness.check(
        fixture.ui.poll_event().expect("poll").is_none(),
        "mutation-only posts synthesize no lifecycle events",
    );
    harness.check(
        fixture.progress_value() == Some(7),
        "poll_event applied the queued mutation",
    );

    // 11. Commands for removed widgets are rejected, not fatal.
    let mut fixture = Fixture::new();
    let doomed = fixture.targets.progress;
    fixture.ui.remove(doomed).expect("remove progress bar");
    fixture.proxy.set_value(doomed, 42).expect("post");
    fixture
        .proxy
        .set_text(fixture.targets.status, "kept")
        .expect("post");
    let report = fixture.drain();
    harness.check(
        report
            == TaskDrainReport {
                applied: 1,
                rejected: 1,
            },
        "commands for removed widgets are rejected deterministically",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("kept"),
        "remaining commands still apply after a rejection",
    );

    // 12. Bounded queue reports overflow and recovers after a drain.
    let mut fixture = Fixture::new();
    for _ in 0..DEFAULT_TASK_QUEUE_CAPACITY {
        fixture
            .proxy
            .set_text(fixture.targets.status, "queued")
            .expect("post within bound");
    }
    harness.check(
        fixture.proxy.set_text(fixture.targets.status, "overflow") == Err(TaskSendError::Full),
        "queue overflow is reported, not blocked",
    );
    let report = fixture.drain();
    harness.check(
        report.applied == DEFAULT_TASK_QUEUE_CAPACITY,
        "draining recovers the full queue",
    );
    harness.check(
        fixture
            .proxy
            .set_text(fixture.targets.status, "after drain")
            .is_ok(),
        "posts succeed again after a drain",
    );

    // 13. Teardown: posts fail closed and workers stop.
    let Fixture { ui, proxy, targets } = Fixture::new();
    let token = proxy.start_task();
    drop(ui);
    harness.check(
        proxy.set_text(targets.status, "late") == Err(TaskSendError::Closed),
        "posts fail closed after the Ui is dropped",
    );
    let orphan = spawn_job(
        proxy.clone(),
        token.clone(),
        targets,
        JobSpec::new("orphan", 10, 0),
    );
    orphan.join().expect("worker should exit quietly");
    harness.check(
        proxy.finish(&token) == Err(TaskSendError::Closed),
        "finish is rejected after teardown",
    );

    // 14. Worker-posted collection updates (ASYNC-007 / B-401): background
    // work refreshes a list widget through the same bounded queue as text.
    let mut fixture = Fixture::new();
    let history_list = fixture
        .ui
        .create(WidgetKind::DataList, None)
        .expect("history list should be created");
    let history = HistoryList::new(history_list, ["Run history".to_owned()]);
    fixture
        .ui
        .set_data_list_items(history_list, &history.rows())
        .expect("seed history list");
    let token = fixture.proxy.start_task();
    let handle = spawn_job_with_history(
        fixture.proxy.clone(),
        token.clone(),
        fixture.targets,
        JobSpec::new("History job", 2, 0),
        Some(history.clone()),
    );
    let events = fixture.collect_until_finished(Duration::from_secs(5));
    harness.check(
        events.last() == Some(&UiEvent::Task(TaskEvent::Finished { task: token.id() })),
        "history job reports completion like any other worker",
    );
    handle.join().expect("history worker should join");
    let report = fixture.drain();
    harness.check(
        report.rejected == 0,
        "worker-posted list update is accepted on drain",
    );
    let rows = fixture
        .ui
        .widget(history_list)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default();
    harness.check(
        rows == vec!["Run history".to_owned(), "History job: done".to_owned()],
        "worker-posted rows land through SetDataListItems",
    );

    println!();
    if harness.failures == 0 {
        println!(
            "mock_background_tasks PASS — {} scenarios",
            harness.scenarios
        );
    } else {
        println!(
            "mock_background_tasks FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
