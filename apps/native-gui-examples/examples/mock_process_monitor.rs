//! Headless walkthrough for the process-monitor example pair (default
//! features, CI-runnable).
//!
//! Drives the scripted process double plus one real child through the
//! `UiProxy` contract — log capping, status transitions, cooperative
//! cancellation (while output flows and while it is quiet), spawn-failure
//! reporting, and teardown — the scenarios `gui_process_monitor` exposes
//! interactively.

#[path = "common/process_monitor.rs"]
mod process_monitor;

use native_gui::backend::mock::MockBackend;
use native_gui::{TaskEvent, Ui, UiEvent, WidgetKind};
use process_monitor::{
    demo_command, demo_command_line, err, final_line, out, run_process, sample_command,
    scripted_job_tree, shell_command, spawn_run, start_run, CommandSpec, KillRefusal, ProcessPlan,
    ProcessTargets, RunEnd, RunningProcess, ScriptedJobPids, ScriptedStep, CANCEL_POLL, LOG_LINES,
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
    proxy: native_gui::UiProxy,
    targets: ProcessTargets,
}

impl Fixture {
    fn new() -> Self {
        let mut ui = Ui::new(MockBackend::default());
        let status = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("status label should be created");
        let log = ui
            .create(WidgetKind::TextArea, None)
            .expect("log should be created");
        let proxy = ui.task_proxy();
        Fixture {
            ui,
            proxy,
            targets: ProcessTargets {
                status,
                log,
                tree: None,
            },
        }
    }

    fn status_text(&self) -> Option<String> {
        self.ui
            .widget(self.targets.status)
            .and_then(|spec| spec.text.clone())
    }

    fn log_text(&self) -> Option<String> {
        self.ui
            .widget(self.targets.log)
            .and_then(|spec| spec.text.clone())
    }

    /// Collects queued task events without blocking.
    fn drain_events(&mut self) -> Vec<UiEvent> {
        let mut events = Vec::new();
        while let Ok(Some(event)) = self.ui.poll_event() {
            events.push(event);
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
    let demo = demo_command();
    harness.check(
        !demo_command_line().is_empty() && !demo.program.is_empty(),
        "the demo command line is prefilled and runnable",
    );
    harness.check(
        demo.display().contains("line one"),
        "the demo command renders its full command line",
    );
    let wrapped = shell_command("echo hi");
    harness.check(
        wrapped.args.len() == 2 && (wrapped.args[0] == "/C" || wrapped.args[0] == "-c"),
        "shell_command wraps one line in the platform shell",
    );
    harness.check(
        final_line(&RunEnd::Exited(Some(0)), 2) == "exited 0 — 2 line(s)"
            && final_line(&RunEnd::Exited(Some(9)), 2) == "exited 9 (failed) — 2 line(s)"
            && final_line(&RunEnd::CANCELLED, 0) == "cancelled — 0 line(s)"
            && final_line(&RunEnd::Exited(None), 1) == "terminated by signal — 1 line(s)"
            && final_line(&RunEnd::SpawnFailed("boom".to_owned()), 0) == "spawn failed: boom",
        "final_line covers clean, failed, signal, cancelled, and spawn-failure outcomes",
    );

    // 2. Queued posts stay inert until the drain.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let plan = ProcessPlan::Scripted(vec![out("alpha"), err("beta"), ScriptedStep::Exit(0)]);
    let end = run_process(&fixture.proxy, &token, fixture.targets, &plan);
    harness.check(
        end == RunEnd::Exited(Some(0)),
        "inline scripted run reports a clean exit",
    );
    harness.check(
        fixture.log_text().is_none() && fixture.status_text().as_deref() == Some("idle"),
        "queued log and status posts do not touch widgets before the drain",
    );
    fixture.ui.drain_task_commands();
    harness.check(
        fixture.log_text().as_deref() == Some("out | alpha\nerr | beta"),
        "the log renders stream tags line by line",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("exited 0 — 2 line(s)"),
        "the final status line reports the outcome and line count",
    );
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })],
        "a completed run emits exactly one Finished event",
    );

    // 3. Log capping keeps the tail.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let mut steps: Vec<ScriptedStep> = (0..20).map(|i| out(&format!("line {i:02}"))).collect();
    steps.push(ScriptedStep::Exit(0));
    run_process(
        &fixture.proxy,
        &token,
        fixture.targets,
        &ProcessPlan::Scripted(steps),
    );
    fixture.ui.drain_task_commands();
    let log = fixture.log_text().expect("log text");
    let lines: Vec<&str> = log.lines().collect();
    harness.check(
        lines.len() == LOG_LINES
            && lines.first() == Some(&"out | line 08")
            && lines.last() == Some(&"out | line 19"),
        "the log keeps only the capped tail of a chatty run",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("exited 0 — 20 line(s)"),
        "the status line still counts every captured line",
    );

    // 4. A real child process: two lines and a nonzero exit code.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let end = run_process(
        &fixture.proxy,
        &token,
        fixture.targets,
        &ProcessPlan::Real(sample_command()),
    );
    harness.check(
        end == RunEnd::Exited(Some(3)),
        "a real child's exit code propagates to RunEnd",
    );
    fixture.ui.drain_task_commands();
    let log = fixture.log_text().expect("log text");
    harness.check(
        log.contains("out-a") && log.contains("out-b") && log.lines().count() == 2,
        "a real child's stdout lines reach the log",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("exited 3 (failed) — 2 line(s)"),
        "a nonzero exit is flagged as failed on the status line",
    );

    // 5. Spawn failures are typed, not panics.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let end = run_process(
        &fixture.proxy,
        &token,
        fixture.targets,
        &ProcessPlan::Real(CommandSpec::new(
            "native-gui-definitely-missing-program",
            &[],
        )),
    );
    harness.check(
        matches!(end, RunEnd::SpawnFailed(_)),
        "a missing program reports SpawnFailed, not a panic",
    );
    fixture.ui.drain_task_commands();
    let status = fixture.status_text().expect("status text");
    harness.check(
        status.starts_with("spawn failed: "),
        "the status line explains the spawn failure",
    );
    harness.check(
        fixture.drain_events()
            == vec![UiEvent::Task(TaskEvent::Failed {
                task: token.id(),
                message: status,
            })],
        "a spawn failure emits one Failed event carrying the message",
    );

    // 6. Cancellation before the first line.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    token.cancel();
    let end = run_process(
        &fixture.proxy,
        &token,
        fixture.targets,
        &ProcessPlan::Scripted(vec![out("never"), ScriptedStep::Exit(0)]),
    );
    fixture.ui.drain_task_commands();
    harness.check(
        end == RunEnd::CANCELLED && fixture.log_text().is_none(),
        "a pre-cancelled run stops before consuming any line",
    );
    harness.check(
        fixture.status_text().as_deref() == Some("cancelled — 0 line(s)"),
        "a pre-cancelled run reports the cancelled status line",
    );

    // 7. Cancellation while output flows on a worker thread.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let plan = ProcessPlan::Scripted(vec![
        out("first"),
        ScriptedStep::Wait(Duration::from_millis(250)),
        out("second"),
        ScriptedStep::Exit(0),
    ]);
    let running = RunningProcess {
        token: token.clone(),
        handle: spawn_run(fixture.proxy.clone(), token.clone(), fixture.targets, plan),
        control: None,
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while fixture.log_text().is_none() && Instant::now() < deadline {
        let _ = fixture.ui.drain_task_commands();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.check(
        fixture.log_text().as_deref() == Some("out | first"),
        "the worker streams the first line before cancellation",
    );
    running.request_cancel();
    harness.check(
        running.is_cancelled(),
        "RunningProcess cancels cooperatively",
    );
    harness.check(
        running.join() == RunEnd::CANCELLED,
        "the worker reports Cancelled after the stop",
    );
    fixture.ui.drain_task_commands();
    let status = fixture.status_text().expect("status text");
    harness.check(
        status.starts_with("cancelled — "),
        "the final status line marks the run as cancelled",
    );
    let log = fixture.log_text().expect("log text");
    harness.check(
        log == "out | first" || log == "out | first\nout | second",
        "no lines are fabricated or reordered around the cancel",
    );
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })],
        "a cancelled run still emits exactly one completion event",
    );

    // 8. Cancellation while the child is quiet (poll-timeout path).
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let running = RunningProcess {
        token: token.clone(),
        handle: spawn_run(
            fixture.proxy.clone(),
            token.clone(),
            fixture.targets,
            ProcessPlan::Scripted(vec![
                ScriptedStep::Wait(Duration::from_millis(400)),
                out("late"),
                ScriptedStep::Exit(0),
            ]),
        ),
        control: None,
    };
    running.request_cancel();
    harness.check(
        running.join() == RunEnd::CANCELLED,
        "cancellation interrupts the quiet-output wait path",
    );
    fixture.ui.drain_task_commands();
    let status = fixture.status_text().expect("status text");
    harness.check(
        status.starts_with("cancelled — ")
            && (status == "cancelled — 0 line(s)" || status == "cancelled — 1 line(s)"),
        "a quiet-output cancel still reports a cancelled outcome",
    );
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })],
        "the quiet-output cancel emits one completion event",
    );

    // 9. Teardown: the worker stops quietly when the Ui is gone.
    let fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let plan = ProcessPlan::Scripted(
        (0..100)
            .flat_map(|i| {
                [
                    out(&format!("tick {i}")),
                    ScriptedStep::Wait(Duration::from_millis(20)),
                ]
            })
            .collect(),
    );
    let handle = spawn_run(fixture.proxy.clone(), token, fixture.targets, plan);
    let started = Instant::now();
    drop(fixture.ui);
    let outcome = handle.join().expect("worker should not panic");
    harness.check(
        outcome == RunEnd::CANCELLED && started.elapsed() < Duration::from_secs(5),
        "teardown stops the worker promptly and quietly",
    );

    // 10. The cancelling side sees prompt stop for a real child too.
    let mut fixture = Fixture::new();
    let token = fixture.proxy.start_task();
    let running = start_run(
        fixture.proxy.clone(),
        token.clone(),
        fixture.targets,
        ProcessPlan::Real(demo_command()),
    );
    // Give the child a moment to spawn, then cancel it mid-run.
    let deadline = Instant::now() + Duration::from_secs(5);
    while fixture.status_text().as_deref() != Some("running — 1 line(s)")
        && Instant::now() < deadline
    {
        let _ = fixture.ui.drain_task_commands();
        std::thread::sleep(Duration::from_millis(5));
    }
    running.request_cancel();
    let outcome = running.join();
    harness.check(
        matches!(outcome, RunEnd::Cancelled { signaled } if signaled >= 1),
        "a real child's job tree is killed and reported as cancelled",
    );
    fixture.ui.drain_task_commands();
    let status = fixture.status_text().expect("status text");
    harness.check(
        status.starts_with("cancelled — "),
        "the real-child cancel writes the cancelled status line",
    );
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })],
        "the real-child cancel emits one completion event",
    );
    harness.check(
        CANCEL_POLL <= Duration::from_millis(100),
        "the cancellation poll interval stays responsive",
    );

    // 11. Scripted multi-process tree: kill one child, then kill the tree.
    let mut fixture = Fixture::new();
    let tree_list = fixture
        .ui
        .create(WidgetKind::DataList, None)
        .expect("tree list should be created");
    fixture.targets.tree = Some(tree_list);
    let token = fixture.proxy.start_task();
    let running = start_run(
        fixture.proxy.clone(),
        token.clone(),
        fixture.targets,
        ProcessPlan::ScriptedTree {
            steps: vec![out("building"), ScriptedStep::Wait(Duration::from_secs(30))],
            tree: scripted_job_tree(),
            deny: vec![],
        },
    );
    let control = running
        .control
        .clone()
        .expect("scripted tree exposes control");
    let deadline = Instant::now() + Duration::from_secs(5);
    while fixture
        .ui
        .widget(tree_list)
        .map_or(0, |spec| spec.data_list_items.len())
        != 5
        && Instant::now() < deadline
    {
        let _ = fixture.ui.drain_task_commands();
        std::thread::sleep(Duration::from_millis(5));
    }
    let rows = fixture
        .ui
        .widget(tree_list)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default();
    let p = ScriptedJobPids::current();
    harness.check(
        rows.len() == 5
            && rows[0] == format!("{}  sh  (ppid {})", p.root, p.launcher)
            && rows[2].starts_with(&format!("    {}", p.rustc_a)),
        "the live job tree is posted with indentation",
    );
    harness.check(
        control.kill(p.unrelated) == Err(KillRefusal::NotInJob(p.unrelated))
            && control.kill(1).is_err(),
        "kills outside the launched job (or of PID 1) are refused",
    );
    let killed = control.kill(p.tail).expect("tail is in the job");
    let remaining: Vec<u32> = control.refresh().iter().map(|row| row.pid).collect();
    harness.check(
        killed.signaled == 1 && remaining == vec![p.root, p.cargo, p.rustc_a, p.rustc_b],
        "Kill removes exactly the selected child",
    );
    let tree_kill = control.kill_tree(p.root).expect("root is in the job");
    harness.check(
        tree_kill.signaled == 4 && control.refresh().is_empty(),
        "Kill tree removes the root and every descendant",
    );
    let end = running.join();
    fixture.ui.drain_task_commands();
    let expected_status = format!(
        "killed tree of PID {} (sh) via scripted kill — 4 process(es) signaled — 1 line(s)",
        p.root
    );
    harness.check(
        matches!(&end, RunEnd::Killed(report) if report.tree)
            && fixture.status_text().as_deref() == Some(expected_status.as_str()),
        "the run ends as a tree kill with the signaled count on the status line",
    );
    harness.check(
        fixture.drain_events() == vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })],
        "a killed run emits one completion event",
    );

    println!();
    if harness.failures == 0 {
        println!(
            "mock_process_monitor PASS — {} scenarios",
            harness.scenarios
        );
    } else {
        println!(
            "mock_process_monitor FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
