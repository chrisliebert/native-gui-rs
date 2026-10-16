//! Backend-agnostic process-monitor model for the process-monitor example pair.
//!
//! Both `gui_process_monitor` and `mock_process_monitor` build on this module;
//! it only uses the shared `Ui`/`UiProxy` API, never backend or platform types.
//! A worker thread owns the child process, pumps its stdout/stderr lines
//! through a [`ProcessSource`], posts capped log text plus a status line
//! through [`UiProxy`], and reports completion with `finish` (or `fail` when
//! the child could not even be spawned).
//!
//! Spawning lives behind the [`ProcessSource`] trait: the native example runs
//! a real child ([`ProcessPlan::Real`]) while the headless walkthrough replays
//! a deterministic double ([`ProcessPlan::Scripted`]) so no shell or child
//! process is required under test.

#![allow(dead_code)]

use native_gui::{TaskCommand, TaskSendError, TaskToken, UiProxy, WidgetId};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Deadline for worker lifecycle completions (B-506/B-530 lossless contract).
pub const WORKER_TIMEOUT: Duration = Duration::from_secs(5);

/// Log lines kept in the log widget at once (older lines scroll away).
pub const LOG_LINES: usize = 12;

/// How often the worker polls the cancellation token while output is quiet.
pub const CANCEL_POLL: Duration = Duration::from_millis(50);

/// Which stream an output line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    /// The child's standard output.
    Stdout,
    /// The child's standard error.
    Stderr,
}

impl StreamKind {
    /// Short tag used when rendering the log (`out` / `err`).
    pub fn tag(self) -> &'static str {
        match self {
            StreamKind::Stdout => "out",
            StreamKind::Stderr => "err",
        }
    }
}

/// One captured output line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputLine {
    /// Stream the line arrived on.
    pub stream: StreamKind,
    /// Line text without the terminator.
    pub text: String,
}

impl OutputLine {
    /// Creates a line for `text` on `stream`.
    pub fn new(stream: StreamKind, text: &str) -> Self {
        Self {
            stream,
            text: text.to_owned(),
        }
    }

    /// Renders the line as `"out | text"` or `"err | text"`.
    pub fn render(&self) -> String {
        format!("{} | {}", self.stream.tag(), self.text)
    }
}

/// One entry of a scripted run: the headless walkthrough's deterministic double.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptedStep {
    /// Emit one line on a stream.
    Line(StreamKind, String),
    /// Pause before the next step (widens cancellation windows).
    Wait(Duration),
    /// End the run with this exit code.
    Exit(i32),
}

/// Shorthand for [`ScriptedStep::Line`] on stdout.
pub fn out(text: &str) -> ScriptedStep {
    ScriptedStep::Line(StreamKind::Stdout, text.to_owned())
}

/// Shorthand for [`ScriptedStep::Line`] on stderr.
pub fn err(text: &str) -> ScriptedStep {
    ScriptedStep::Line(StreamKind::Stderr, text.to_owned())
}

/// Result of polling a [`ProcessSource`] once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextLine {
    /// A line arrived.
    Line(OutputLine),
    /// No line arrived within the timeout; the process may still be running.
    Timeout,
    /// The source ended (real pipe closed, or the script reached `Exit`).
    Ended,
}

/// How a run ended, as reported on the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    /// The process exited with this code; `None` means no code was reported
    /// (terminated by a signal on Unix-like platforms).
    Exited(Option<i32>),
    /// Cancellation was requested and the source was stopped.
    Cancelled,
    /// The process could not be spawned at all.
    SpawnFailed(String),
}

/// A command line the native example can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// Executable name resolved through `PATH`.
    pub program: String,
    /// Arguments passed verbatim.
    pub args: Vec<String>,
}

impl CommandSpec {
    /// Creates a spec from a program and literal arguments.
    pub fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    /// `program arg arg` rendering for labels and log lines.
    pub fn display(&self) -> String {
        let mut text = self.program.clone();
        for arg in &self.args {
            text.push(' ');
            text.push_str(arg);
        }
        text
    }
}

/// The demo command line the native example prefills in its input field.
///
/// It prints three stdout lines around two short pauses (so Cancel has a real
/// window) and one stderr line, taking about two seconds in total.
pub fn demo_command_line() -> &'static str {
    if cfg!(windows) {
        "echo line one & ping -n 2 127.0.0.1 >NUL & echo line two & ping -n 2 127.0.0.1 >NUL & echo done & echo warning from stderr 1>&2"
    } else {
        "echo line one; sleep 1; echo line two; sleep 1; echo done; echo warning from stderr 1>&2"
    }
}

/// Wraps a user-supplied command line in the platform shell (`cmd /C` or
/// `sh -c`) so the native example can run whatever the user typed.
pub fn shell_command(command_line: &str) -> CommandSpec {
    if cfg!(windows) {
        CommandSpec::new("cmd", &["/C", command_line])
    } else {
        CommandSpec::new("sh", &["-c", command_line])
    }
}

/// The demo command the native example runs on Start.
pub fn demo_command() -> CommandSpec {
    shell_command(demo_command_line())
}

/// A one-shot command used as a real-process integration check by the headless
/// walkthrough: prints two stdout lines and exits with code 3.
pub fn sample_command() -> CommandSpec {
    if cfg!(windows) {
        CommandSpec::new("cmd", &["/C", "echo out-a & echo out-b & exit 3"])
    } else {
        CommandSpec::new("sh", &["-c", "echo out-a; echo out-b; exit 3"])
    }
}

/// A running process (real child or scripted double) that yields output lines.
pub trait ProcessSource: Send {
    /// Waits up to `timeout` for the next line, end, or quiet period.
    fn next_line(&mut self, timeout: Duration) -> NextLine;

    /// Stops the source (kills a real child and reaps it). Safe to call once
    /// after cancellation; later polls report [`NextLine::Ended`].
    fn stop(&mut self);

    /// The final exit code; call after [`NextLine::Ended`]. `None` means the
    /// platform reported no code.
    fn exit_code(&mut self) -> Option<i32>;
}

/// Reads a pipe on its own thread, forwarding whole lines to the worker.
fn pump<R: Read + Send + 'static>(reader: R, stream: StreamKind, sender: Sender<OutputLine>) {
    for line in BufReader::new(reader).lines() {
        match line {
            Ok(text) => {
                if sender.send(OutputLine::new(stream, &text)).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

/// A real child process with piped stdout/stderr, read on dedicated threads so
/// a chatty stream can never deadlock the other one.
struct RealProcess {
    child: Child,
    lines: Receiver<OutputLine>,
    readers: Vec<JoinHandle<()>>,
    ended: bool,
}

impl ProcessSource for RealProcess {
    fn next_line(&mut self, timeout: Duration) -> NextLine {
        if self.ended {
            return NextLine::Ended;
        }
        match self.lines.recv_timeout(timeout) {
            Ok(line) => NextLine::Line(line),
            Err(RecvTimeoutError::Timeout) => NextLine::Timeout,
            Err(RecvTimeoutError::Disconnected) => {
                self.ended = true;
                NextLine::Ended
            }
        }
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.ended = true;
    }

    fn exit_code(&mut self) -> Option<i32> {
        self.ended = true;
        let status = self.child.wait().ok();
        for reader in self.readers.drain(..) {
            let _ = reader.join();
        }
        status.and_then(|status| status.code())
    }
}

/// Spawns a real child for `spec` with piped, non-blocking-free stdout/stderr.
pub fn spawn_process(spec: &CommandSpec) -> std::io::Result<Box<dyn ProcessSource>> {
    let mut child = Command::new(&spec.program)
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (sender, lines) = mpsc::channel();
    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let sender = sender.clone();
        readers.push(thread::spawn(move || {
            pump(stdout, StreamKind::Stdout, sender)
        }));
    }
    if let Some(stderr) = child.stderr.take() {
        let sender = sender.clone();
        readers.push(thread::spawn(move || {
            pump(stderr, StreamKind::Stderr, sender)
        }));
    }
    drop(sender);
    Ok(Box::new(RealProcess {
        child,
        lines,
        readers,
        ended: false,
    }))
}

/// Deterministic double: replays scripted lines without any child process.
///
/// A script that ends without [`ScriptedStep::Exit`] reports exit code 0.
pub struct ScriptedProcess {
    steps: VecDeque<ScriptedStep>,
    ended: bool,
    code: Option<i32>,
}

impl ScriptedProcess {
    /// Creates a double that replays `steps` in order.
    pub fn new(steps: Vec<ScriptedStep>) -> Self {
        Self {
            steps: steps.into(),
            ended: false,
            code: None,
        }
    }
}

impl ProcessSource for ScriptedProcess {
    fn next_line(&mut self, _timeout: Duration) -> NextLine {
        if self.ended {
            return NextLine::Ended;
        }
        while let Some(step) = self.steps.pop_front() {
            match step {
                ScriptedStep::Line(stream, text) => {
                    return NextLine::Line(OutputLine::new(stream, &text));
                }
                ScriptedStep::Wait(delay) => {
                    if !delay.is_zero() {
                        thread::sleep(delay);
                    }
                }
                ScriptedStep::Exit(code) => {
                    self.code = Some(code);
                    self.ended = true;
                    return NextLine::Ended;
                }
            }
        }
        self.ended = true;
        NextLine::Ended
    }

    fn stop(&mut self) {
        self.ended = true;
    }

    fn exit_code(&mut self) -> Option<i32> {
        self.ended = true;
        Some(self.code.unwrap_or(0))
    }
}

/// What a worker should run: a real command or a scripted double.
#[derive(Debug, Clone)]
pub enum ProcessPlan {
    /// A real child process.
    Real(CommandSpec),
    /// A deterministic scripted run (headless walkthroughs and tests).
    Scripted(Vec<ScriptedStep>),
}

impl ProcessPlan {
    fn spawn(&self) -> std::io::Result<Box<dyn ProcessSource>> {
        match self {
            ProcessPlan::Real(spec) => spawn_process(spec),
            ProcessPlan::Scripted(steps) => Ok(Box::new(ScriptedProcess::new(steps.clone()))),
        }
    }
}

/// Widgets a run keeps up to date through the proxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessTargets {
    /// Status label: `running — N line(s)`, then the final outcome.
    pub status: WidgetId,
    /// Log widget: the capped tail of the captured output.
    pub log: WidgetId,
}

/// Status line shown while the process runs.
pub fn running_line(lines: usize) -> String {
    format!("running — {lines} line(s)")
}

/// Final status line, spelling out the outcome and the captured line count.
pub fn final_line(end: &RunEnd, lines: usize) -> String {
    match end {
        RunEnd::Exited(Some(0)) => format!("exited 0 — {lines} line(s)"),
        RunEnd::Exited(Some(code)) => format!("exited {code} (failed) — {lines} line(s)"),
        RunEnd::Exited(None) => format!("terminated by signal — {lines} line(s)"),
        RunEnd::Cancelled => format!("cancelled — {lines} line(s)"),
        RunEnd::SpawnFailed(message) => format!("spawn failed: {message}"),
    }
}

/// Runs `plan` to completion on the calling thread, posting capped log text
/// and the status line through `proxy`; returns how it ended.
///
/// Cancellation is cooperative: the token is checked every [`CANCEL_POLL`]
/// while output is quiet; on cancel the source is stopped and the outcome is
/// [`RunEnd::Cancelled`]. Intermediate posts are dropped when the queue is
/// full, and the run stops quietly once the UI is gone
/// ([`TaskSendError::Closed`]).
pub fn run_process(
    proxy: &UiProxy,
    token: &TaskToken,
    targets: ProcessTargets,
    plan: &ProcessPlan,
) -> RunEnd {
    let mut source = match plan.spawn() {
        Ok(source) => source,
        Err(error) => {
            let end = RunEnd::SpawnFailed(error.to_string());
            let text = final_line(&end, 0);
            let _ = proxy.send_lossless(
                TaskCommand::SetText {
                    widget_id: targets.status,
                    text: text.clone(),
                },
                WORKER_TIMEOUT,
            );
            if let Err(err) = proxy.fail_lossless(token, text, WORKER_TIMEOUT) {
                eprintln!("process monitor failed to post failure: {err:?}");
            }
            return end;
        }
    };

    let mut display: Vec<String> = Vec::new();
    let mut total = 0usize;
    let mut cancelled = false;

    loop {
        if token.is_cancelled() {
            cancelled = true;
            source.stop();
            break;
        }
        match source.next_line(CANCEL_POLL) {
            NextLine::Line(line) => {
                total += 1;
                display.push(line.render());
                if display.len() > LOG_LINES {
                    display.remove(0);
                }
                if proxy.set_text(targets.log, display.join("\n")) == Err(TaskSendError::Closed) {
                    // The Ui is gone: stop quietly without further posts.
                    source.stop();
                    return RunEnd::Cancelled;
                }
                let _ = proxy.set_text(targets.status, running_line(total));
            }
            NextLine::Timeout => {}
            NextLine::Ended => {
                // A cancel that landed while the source was producing its last
                // lines still wins over the natural exit.
                if token.is_cancelled() {
                    cancelled = true;
                    source.stop();
                }
                break;
            }
        }
    }

    let end = if cancelled {
        RunEnd::Cancelled
    } else {
        RunEnd::Exited(source.exit_code())
    };
    let _ = proxy.send_lossless(
        TaskCommand::SetText {
            widget_id: targets.status,
            text: final_line(&end, total),
        },
        WORKER_TIMEOUT,
    );
    if let Err(err) = proxy.finish_lossless(token, WORKER_TIMEOUT) {
        eprintln!("process monitor failed to post completion: {err:?}");
    }
    end
}

/// Spawns the run on a worker thread; the join handle yields the outcome.
pub fn spawn_run(
    proxy: UiProxy,
    token: TaskToken,
    targets: ProcessTargets,
    plan: ProcessPlan,
) -> JoinHandle<RunEnd> {
    thread::spawn(move || run_process(&proxy, &token, targets, &plan))
}

/// UI-side bookkeeping for one running process.
#[derive(Debug)]
pub struct RunningProcess {
    /// Cancellation handle (the worker holds a clone).
    pub token: TaskToken,
    /// Worker handle, joined when the task reports finished/failed.
    pub handle: JoinHandle<RunEnd>,
}

impl RunningProcess {
    /// Asks the worker to stop at the next poll boundary.
    pub fn request_cancel(&self) {
        self.token.cancel();
    }

    /// Returns `true` once cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Waits for the worker thread and returns its outcome.
    pub fn join(self) -> RunEnd {
        self.handle.join().unwrap_or(RunEnd::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::{TaskEvent, Ui, UiEvent, WidgetKind};
    use std::time::Instant;

    struct Fixture {
        ui: Ui<MockBackend>,
        proxy: UiProxy,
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
                targets: ProcessTargets { status, log },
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

        fn drain_events(&mut self) -> Vec<UiEvent> {
            let mut events = Vec::new();
            while let Ok(Some(event)) = self.ui.poll_event() {
                events.push(event);
            }
            events
        }
    }

    #[test]
    fn lines_render_stream_tags() {
        assert_eq!(
            OutputLine::new(StreamKind::Stdout, "hello").render(),
            "out | hello"
        );
        assert_eq!(
            OutputLine::new(StreamKind::Stderr, "uh oh").render(),
            "err | uh oh"
        );
        let spec = CommandSpec::new("cmd", &["/C", "echo hi"]);
        assert_eq!(spec.display(), "cmd /C echo hi");
    }

    #[test]
    fn final_lines_cover_every_outcome() {
        assert_eq!(
            final_line(&RunEnd::Exited(Some(0)), 4),
            "exited 0 — 4 line(s)"
        );
        assert_eq!(
            final_line(&RunEnd::Exited(Some(3)), 4),
            "exited 3 (failed) — 4 line(s)"
        );
        assert_eq!(
            final_line(&RunEnd::Exited(None), 4),
            "terminated by signal — 4 line(s)"
        );
        assert_eq!(final_line(&RunEnd::Cancelled, 4), "cancelled — 4 line(s)");
        let failed = RunEnd::SpawnFailed("boom".to_owned());
        assert_eq!(final_line(&failed, 4), "spawn failed: boom");
        assert_eq!(running_line(0), "running — 0 line(s)");
        assert_eq!(running_line(7), "running — 7 line(s)");
    }

    #[test]
    fn scripted_double_replays_lines_and_exit_code() {
        let mut source = ScriptedProcess::new(vec![
            out("one"),
            err("two"),
            ScriptedStep::Wait(Duration::ZERO),
            out("three"),
            ScriptedStep::Exit(5),
        ]);
        let mut lines = Vec::new();
        loop {
            match source.next_line(Duration::from_millis(1)) {
                NextLine::Line(line) => lines.push(line.render()),
                NextLine::Timeout => unreachable!("scripted double never times out"),
                NextLine::Ended => break,
            }
        }
        assert_eq!(lines, vec!["out | one", "err | two", "out | three"]);
        assert_eq!(source.exit_code(), Some(5));

        // An empty script reports a clean exit.
        let mut empty = ScriptedProcess::new(vec![]);
        assert_eq!(empty.next_line(Duration::from_millis(1)), NextLine::Ended);
        assert_eq!(empty.exit_code(), Some(0));
    }

    #[test]
    fn inline_run_posts_log_and_status_then_finishes() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::Scripted(vec![out("alpha"), err("beta"), ScriptedStep::Exit(0)]);
        let end = run_process(&fixture.proxy, &token, fixture.targets, &plan);
        assert_eq!(end, RunEnd::Exited(Some(0)));

        fixture.ui.drain_task_commands();
        assert_eq!(
            fixture.log_text().as_deref(),
            Some("out | alpha\nerr | beta")
        );
        assert_eq!(
            fixture.status_text().as_deref(),
            Some("exited 0 — 2 line(s)")
        );
        assert_eq!(
            fixture.drain_events(),
            vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })]
        );
    }

    #[test]
    fn log_keeps_only_the_capped_tail() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let mut steps: Vec<ScriptedStep> = (0..20).map(|i| out(&format!("line {i:02}"))).collect();
        steps.push(ScriptedStep::Exit(0));
        let end = run_process(
            &fixture.proxy,
            &token,
            fixture.targets,
            &ProcessPlan::Scripted(steps),
        );
        assert_eq!(end, RunEnd::Exited(Some(0)));

        fixture.ui.drain_task_commands();
        let log = fixture.log_text().expect("log text");
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), LOG_LINES);
        assert_eq!(lines.first(), Some(&"out | line 08"));
        assert_eq!(lines.last(), Some(&"out | line 19"));
        assert_eq!(
            fixture.status_text().as_deref(),
            Some("exited 0 — 20 line(s)")
        );
    }

    #[test]
    fn spawn_failure_surfaces_as_failed_event() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::Real(CommandSpec::new(
            "native-gui-definitely-missing-program",
            &[],
        ));
        let end = run_process(&fixture.proxy, &token, fixture.targets, &plan);
        match &end {
            RunEnd::SpawnFailed(message) => assert!(!message.is_empty()),
            other => panic!("expected SpawnFailed, got {other:?}"),
        }

        fixture.ui.drain_task_commands();
        let status = fixture.status_text().expect("status text");
        assert!(
            status.starts_with("spawn failed: "),
            "status was {status:?}"
        );
        match fixture.drain_events().as_slice() {
            [UiEvent::Task(TaskEvent::Failed { task, message })] => {
                assert_eq!(*task, token.id());
                assert_eq!(message, &status);
            }
            other => panic!("expected one Failed event, got {other:?}"),
        }
    }

    #[test]
    fn cancellation_stops_a_worker_mid_run() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::Scripted(vec![
            out("first"),
            ScriptedStep::Wait(Duration::from_millis(300)),
            out("second"),
            ScriptedStep::Exit(0),
        ]);
        let running = RunningProcess {
            token: token.clone(),
            handle: spawn_run(fixture.proxy.clone(), token.clone(), fixture.targets, plan),
        };

        // Wait until the first line lands through the drain.
        let deadline = Instant::now() + Duration::from_secs(5);
        while fixture.log_text().is_none() && Instant::now() < deadline {
            let _ = fixture.ui.drain_task_commands();
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(fixture.log_text().as_deref(), Some("out | first"));

        running.request_cancel();
        assert!(running.is_cancelled());
        assert_eq!(running.join(), RunEnd::Cancelled);

        fixture.ui.drain_task_commands();
        let status = fixture.status_text().expect("status text");
        // Whether the in-flight `second` line makes it out before the worker
        // observes the cancel is scheduler-dependent; both are legitimate.
        assert!(status.starts_with("cancelled — "), "status was {status:?}");
        let log = fixture.log_text().expect("log text");
        assert!(
            log == "out | first" || log == "out | first\nout | second",
            "log was {log:?}"
        );
        assert_eq!(
            fixture.drain_events(),
            vec![UiEvent::Task(TaskEvent::Finished { task: token.id() })]
        );
    }

    #[test]
    fn real_process_pipes_lines_and_propagates_the_exit_code() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let end = run_process(
            &fixture.proxy,
            &token,
            fixture.targets,
            &ProcessPlan::Real(sample_command()),
        );
        assert_eq!(end, RunEnd::Exited(Some(3)));

        fixture.ui.drain_task_commands();
        let log = fixture.log_text().expect("log text");
        assert!(log.contains("out-a"), "log was {log:?}");
        assert!(log.contains("out-b"), "log was {log:?}");
        assert_eq!(log.lines().count(), 2);
        assert_eq!(
            fixture.status_text().as_deref(),
            Some("exited 3 (failed) — 2 line(s)")
        );
    }

    #[test]
    fn teardown_stops_the_worker_quietly() {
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
        assert_eq!(outcome, RunEnd::Cancelled);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "worker should stop promptly after teardown"
        );
    }
}
