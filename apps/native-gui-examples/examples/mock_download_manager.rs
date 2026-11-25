//! Headless walkthrough for the download-manager example pair (ASYNC-005).
//!
//! Runs the real worker (transport → part file → `UiProxy`) against the
//! deterministic [`ScriptedTransport`] and the real `ureq` transport talking
//! to the std-only demo server, and asserts the observable contract:
//! byte/percent progress, cancel with partial-file cleanup, retry, failure
//! reporting, and the persisted completed-downloads list.

#[path = "common/download_manager_core.rs"]
mod download_manager_core;

use download_manager_core::{
    cancelled_line, completed_line, demo_pages, deterministic_bytes, failed_line, spawn_download,
    stream_gate, CompletedEntry, CompletedLog, DemoServer, HttpTransport, RunConfig, RunOutcome,
    RunTargets, ScriptPlan, ScriptStep, ScriptedTransport,
};
use native_gui::backend::mock::MockBackend;
use native_gui::{TaskEvent, Ui, UiEvent, UiProxy, WidgetKind};
use std::path::PathBuf;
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

/// A minimal Mock UI plus a scratch destination folder and history path.
struct Fixture {
    ui: Ui<MockBackend>,
    proxy: UiProxy,
    targets: RunTargets,
    dest_dir: PathBuf,
    log_path: PathBuf,
    scratch: PathBuf,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let scratch = std::env::temp_dir().join(format!(
            "native_gui_download_walkthrough_{label}_{}",
            download_manager_core::now_ms()
        ));
        let dest_dir = scratch.join("downloads");
        let log_path = CompletedLog::default_path(&scratch);
        let mut ui = Ui::new(MockBackend::default());
        let list = ui
            .create(WidgetKind::DataList, None)
            .expect("completed list should be created");
        let status = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("status label should be created");
        ui.set_label_wrap(status, native_gui::LabelWrap::Word)
            .expect("set label wrap");
        let progress = ui
            .create(WidgetKind::ProgressBar, None)
            .expect("progress bar should be created");
        let rows = CompletedLog::load(&log_path).rows();
        ui.set_data_list_items(list, &rows)
            .expect("seed completed list");
        let proxy = ui.task_proxy();
        Fixture {
            ui,
            proxy,
            targets: RunTargets {
                list,
                status,
                progress,
            },
            dest_dir,
            log_path,
            scratch,
        }
    }

    /// The full run configuration for `url` against this fixture.
    fn config(&self, url: &str) -> RunConfig {
        RunConfig {
            url: url.to_owned(),
            dest_dir: self.dest_dir.clone(),
            log_path: self.log_path.clone(),
            targets: self.targets,
        }
    }

    fn status_text(&self) -> String {
        self.ui
            .widget(self.targets.status)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default()
    }

    fn progress_value(&self) -> Option<i32> {
        self.ui
            .widget(self.targets.progress)
            .and_then(|spec| spec.value)
    }

    fn list_rows(&self) -> Vec<String> {
        self.ui
            .widget(self.targets.list)
            .map(|spec| spec.data_list_items.clone())
            .unwrap_or_default()
    }

    /// Re-applies the persisted history to the list widget (startup path).
    fn reload_list(&mut self) {
        let rows = CompletedLog::load(&self.log_path).rows();
        self.ui
            .set_data_list_items(self.targets.list, &rows)
            .expect("reload list");
    }

    fn drain(&mut self) {
        self.ui.drain_task_commands();
    }

    /// Waits (bounded) for the worker's task lifecycle to finish.
    fn collect_until_finished(&mut self, timeout: Duration) -> Vec<UiEvent> {
        let deadline = Instant::now() + timeout;
        let mut events = Vec::new();
        while Instant::now() < deadline {
            match self.ui.wait_event() {
                Ok(event) => {
                    let finished = matches!(
                        event,
                        UiEvent::Task(TaskEvent::Finished { .. })
                            | UiEvent::Task(TaskEvent::Failed { .. })
                    );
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

    /// Waits (bounded) until the status label contains `needle`.
    fn wait_for_status_contains(&mut self, needle: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.drain();
            if self.status_text().contains(needle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    fn cleanup(&self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

fn progress_values(events: &[UiEvent]) -> Vec<f64> {
    events
        .iter()
        .filter_map(|event| match event {
            UiEvent::Task(TaskEvent::Progress { value, .. }) => Some(*value),
            _ => None,
        })
        .collect()
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    // 1. Happy path over the deterministic transport, with persisted history.
    let mut fixture = Fixture::new("happy");
    let mut seed = CompletedLog::default();
    seed.record(CompletedEntry {
        url: "http://demo.local/earlier.bin".to_owned(),
        file_name: "earlier.bin".to_owned(),
        bytes: 1024,
        completed_at_ms: 0,
    });
    seed.save(&fixture.log_path).expect("seed history");
    fixture.reload_list();
    harness.check(
        fixture.list_rows() == vec!["earlier.bin — 1.0 KiB — 1970-01-01 00:00 UTC".to_owned()],
        "startup list loads the persisted history",
    );

    let run = spawn_download(
        Box::new(ScriptedTransport::new(vec![ScriptPlan::patterned(
            32 * 1024,
            8,
        )])),
        fixture.config("http://demo.local/payload.bin"),
        fixture.proxy.clone(),
    );
    let events = fixture.collect_until_finished(Duration::from_secs(5));
    let outcome = run.join().expect("worker should join");
    fixture.drain();

    harness.check(
        outcome
            == RunOutcome::Completed {
                path: fixture.dest_dir.join("payload.bin"),
                bytes: 262_144,
                file_name: "payload.bin".to_owned(),
            },
        "scripted happy path completes with the exact byte count",
    );
    harness.check(
        std::fs::read(fixture.dest_dir.join("payload.bin"))
            .map(|bytes| bytes == deterministic_bytes(262_144))
            .unwrap_or(false),
        "final file matches the scripted body byte-for-byte",
    );
    harness.check(
        !fixture.dest_dir.join("payload.bin.part").exists(),
        "the .part file is renamed away on success",
    );
    harness.check(
        fixture.status_text() == completed_line("payload.bin", 262_144),
        "status line reports the completion",
    );
    harness.check(
        fixture.progress_value() == Some(100),
        "progress bar lands at 100 after completion",
    );
    harness.check(
        progress_values(&events) == vec![12.0, 25.0, 37.0, 50.0, 62.0, 75.0, 87.0, 100.0],
        "percent samples cross the proxy in order",
    );
    harness.check(
        matches!(
            events.last(),
            Some(UiEvent::Task(TaskEvent::Finished { .. }))
        ),
        "the run ends with exactly one Finished token",
    );
    let rows = fixture.list_rows();
    harness.check(
        rows.len() == 2
            && rows[0].starts_with("payload.bin — 256.0 KiB — ")
            && rows[1] == "earlier.bin — 1.0 KiB — 1970-01-01 00:00 UTC",
        "completed rows are newest-first above the seeded history",
    );
    let persisted = CompletedLog::load(&fixture.log_path);
    harness.check(
        persisted.entries().len() == 2
            && persisted.entries()[0].file_name == "payload.bin"
            && persisted.entries()[0].bytes == 262_144
            && persisted.entries()[1].file_name == "earlier.bin",
        "the completion is persisted to the history file",
    );
    fixture.cleanup();

    // 2. Unknown size: byte readout only, no percent samples.
    let mut fixture = Fixture::new("unknown");
    let run = spawn_download(
        Box::new(ScriptedTransport::new(vec![ScriptPlan::patterned(
            32 * 1024,
            2,
        )
        .without_total()])),
        fixture.config("http://demo.local/tiny.bin"),
        fixture.proxy.clone(),
    );
    let events = fixture.collect_until_finished(Duration::from_secs(5));
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome
            == RunOutcome::Completed {
                path: fixture.dest_dir.join("tiny.bin"),
                bytes: 65_536,
                file_name: "tiny.bin".to_owned(),
            },
        "an unknown-length body still completes",
    );
    harness.check(
        progress_values(&events).is_empty()
            && fixture.progress_value() == Some(100)
            && fixture.status_text() == completed_line("tiny.bin", 65_536),
        "unknown totals skip percent samples but finish at 100",
    );
    fixture.cleanup();

    // 3. Mid-flight cancellation through the stream gate, then retry.
    let mut fixture = Fixture::new("cancel");
    let (gate, stream_gate) = stream_gate();
    let plan = ScriptPlan::patterned(32 * 1024, 4).with_gate(stream_gate);
    let run = spawn_download(
        Box::new(ScriptedTransport::new(vec![plan])),
        fixture.config("http://demo.local/big.bin"),
        fixture.proxy.clone(),
    );
    assert!(gate.release(), "permit the first chunk");
    harness.check(
        fixture.wait_for_status_contains("25%", Duration::from_secs(5)),
        "the first gated chunk lands before cancellation",
    );
    run.cancel();
    for _ in 0..4 {
        let _ = gate.release();
    }
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome
            == RunOutcome::Cancelled {
                received: 32 * 1024,
                file_name: "big.bin".to_owned(),
            },
        "cancellation after the first chunk discards the in-flight read",
    );
    harness.check(
        !fixture.dest_dir.join("big.bin").exists()
            && !fixture.dest_dir.join("big.bin.part").exists(),
        "no final or partial file survives a cancellation",
    );
    harness.check(
        fixture.status_text() == cancelled_line("big.bin", 32 * 1024, Some(128 * 1024)),
        "the cancelled status line reports the partial progress",
    );
    harness.check(
        CompletedLog::load(&fixture.log_path).entries().is_empty(),
        "a cancelled run records nothing in the history",
    );

    let run = spawn_download(
        Box::new(ScriptedTransport::new(vec![ScriptPlan::patterned(
            32 * 1024,
            4,
        )])),
        fixture.config("http://demo.local/big.bin"),
        fixture.proxy.clone(),
    );
    let outcome = run.join().expect("retry should join");
    fixture.drain();
    harness.check(
        outcome
            == RunOutcome::Completed {
                path: fixture.dest_dir.join("big.bin"),
                bytes: 131_072,
                file_name: "big.bin".to_owned(),
            },
        "retry after cancellation completes",
    );
    harness.check(
        fixture.progress_value() == Some(100) && fixture.list_rows().len() == 1,
        "the retried run reaches 100 and records one completion",
    );
    fixture.cleanup();

    // 4. Scripted mid-body failure, then retry over a healthy plan.
    let mut fixture = Fixture::new("failure");
    let plan = ScriptPlan::new(
        Some(128 * 1024),
        vec![
            ScriptStep::Chunk(deterministic_bytes(32 * 1024)),
            ScriptStep::Chunk(deterministic_bytes(32 * 1024)),
            ScriptStep::Fail("connection reset".to_owned()),
        ],
    );
    let run = spawn_download(
        Box::new(ScriptedTransport::new(vec![plan])),
        fixture.config("http://demo.local/flaky.bin"),
        fixture.proxy.clone(),
    );
    let events = fixture.collect_until_finished(Duration::from_secs(5));
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome
            == RunOutcome::Failed {
                message: "connection reset".to_owned(),
                received: 65_536,
                file_name: "flaky.bin".to_owned(),
            },
        "a mid-body transport failure reports its byte count",
    );
    harness.check(
        matches!(
            events.last(),
            Some(UiEvent::Task(TaskEvent::Failed { message, .. })) if message == "connection reset"
        ),
        "the failure crosses the proxy as a Failed token",
    );
    harness.check(
        fixture.status_text() == failed_line("flaky.bin", "connection reset", 65_536)
            && !fixture.dest_dir.join("flaky.bin.part").exists(),
        "the failure status line names the cause and the partial file is gone",
    );

    let run = spawn_download(
        Box::new(ScriptedTransport::new(vec![ScriptPlan::patterned(
            32 * 1024,
            4,
        )])),
        fixture.config("http://demo.local/flaky.bin"),
        fixture.proxy.clone(),
    );
    let outcome = run.join().expect("retry should join");
    fixture.drain();
    harness.check(
        matches!(outcome, RunOutcome::Completed { bytes: 131_072, .. }),
        "retry after a transport failure completes",
    );
    fixture.cleanup();

    // 5. Transport-level open failure (no stream at all).
    let mut fixture = Fixture::new("open");
    let run = spawn_download(
        Box::new(ScriptedTransport::new(Vec::new())),
        fixture.config("http://demo.local/missing.bin"),
        fixture.proxy.clone(),
    );
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome
            == RunOutcome::Failed {
                message: "scripted transport is exhausted".to_owned(),
                received: 0,
                file_name: "missing.bin".to_owned(),
            },
        "an open failure reports zero bytes received",
    );
    harness.check(
        fixture.status_text() == failed_line("missing.bin", "scripted transport is exhausted", 0),
        "the open-failure status line carries the transport detail",
    );
    fixture.cleanup();

    // 6. Real HTTP through the demo server: full fetch, 404, cancel.
    let mut fixture = Fixture::new("http");
    let server = DemoServer::start().expect("demo server binds");
    let pages = demo_pages();
    let notes = pages
        .iter()
        .find(|page| page.path == "/notes.txt")
        .expect("notes page exists");

    let run = spawn_download(
        Box::new(HttpTransport::new()),
        fixture.config(&server.url("/notes.txt")),
        fixture.proxy.clone(),
    );
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome
            == RunOutcome::Completed {
                path: fixture.dest_dir.join("notes.txt"),
                bytes: notes.bytes.len() as u64,
                file_name: "notes.txt".to_owned(),
            },
        "the real HTTP transport completes against the demo server",
    );
    harness.check(
        std::fs::read(fixture.dest_dir.join("notes.txt"))
            .map(|bytes| bytes == notes.bytes)
            .unwrap_or(false),
        "the HTTP-fetched file matches the served body byte-for-byte",
    );

    let run = spawn_download(
        Box::new(HttpTransport::new()),
        fixture.config(&server.url("/missing.bin")),
        fixture.proxy.clone(),
    );
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        matches!(
            outcome,
            RunOutcome::Failed { ref message, received: 0, .. } if message.contains("404")
        ),
        "a 404 surfaces as a Failed run with the status code",
    );

    let payload = pages
        .iter()
        .find(|page| page.path == "/payload-2.bin")
        .expect("payload page exists");
    let run = spawn_download(
        Box::new(HttpTransport::new()),
        fixture.config(&server.url("/payload-2.bin")),
        fixture.proxy.clone(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while fixture.progress_value().is_none() && Instant::now() < deadline {
        fixture.drain();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.check(
        fixture.progress_value().is_some(),
        "live percent samples arrive from the paced demo server",
    );
    run.cancel();
    let outcome = run.join().expect("worker should join");
    fixture.drain();
    harness.check(
        matches!(
            outcome,
            RunOutcome::Cancelled { received, .. } if received < payload.bytes.len() as u64
        ),
        "cancelling a real transfer stops short of the full body",
    );
    harness.check(
        !fixture.dest_dir.join("payload-2.bin").exists()
            && !fixture.dest_dir.join("payload-2.bin.part").exists(),
        "the real-transfer cancellation leaves no files behind",
    );

    // The server keeps serving after a cancelled client disconnects.
    let run = spawn_download(
        Box::new(HttpTransport::new()),
        fixture.config(&server.url("/notes.txt")),
        fixture.proxy.clone(),
    );
    let outcome = run.join().expect("worker should join");
    harness.check(
        matches!(outcome, RunOutcome::Completed { bytes, .. } if bytes == notes.bytes.len() as u64),
        "the demo server survives a cancelled connection",
    );
    server.shutdown();
    fixture.cleanup();

    // 9. B-1469: Long error text wrapping prevents window widening.
    let mut fixture = Fixture::new("label_wrap");
    let status_wrap = fixture
        .ui
        .widget(fixture.targets.status)
        .unwrap()
        .label_wrap;
    harness.check(
        status_wrap == native_gui::LabelWrap::Word,
        "status label wraps with LabelWrap::Word to prevent window growth on long errors",
    );
    let long_error =
        "Download failed: https not supported: no TLS backend is configured. ".repeat(5);
    fixture
        .ui
        .set_text(fixture.targets.status, &long_error)
        .expect("set text");
    harness.check(
        fixture
            .ui
            .widget(fixture.targets.status)
            .unwrap()
            .text
            .as_deref()
            == Some(long_error.as_str()),
        "long error message is accepted on wrapped status label",
    );
    fixture.cleanup();

    println!();
    if harness.failures == 0 {
        println!(
            "mock_download_manager PASS — {} scenarios",
            harness.scenarios
        );
    } else {
        println!(
            "mock_download_manager FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
