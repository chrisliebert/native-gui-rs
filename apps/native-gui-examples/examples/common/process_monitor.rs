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
#[cfg(test)]
use std::sync::Condvar;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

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
    /// Cancellation was requested; the launched job's whole tree was killed
    /// and `signaled` processes received a termination request.
    Cancelled {
        /// Processes signaled by the cancel's tree kill.
        signaled: usize,
    },
    /// The root child ended because of an explicit Kill / Kill tree action.
    Killed(KillReport),
    /// The process could not be spawned at all.
    SpawnFailed(String),
}

impl RunEnd {
    /// Cancelled with nothing signaled (scripted runs without a tree).
    pub const CANCELLED: RunEnd = RunEnd::Cancelled { signaled: 0 };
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

/// Transcript the demo command produces when it finishes successfully.
///
/// Kept in lockstep with [`demo_command_line`] so the example and the
/// showcase scene never show a command that does not match the log (X3).
pub fn demo_sample_output() -> &'static str {
    "out | line one\n\
out | line two\n\
out | done\n\
err | warning from stderr"
}

/// How many log lines [`demo_sample_output`] contains.
pub fn demo_sample_output_line_count() -> usize {
    demo_sample_output().lines().count()
}

/// A finished-job process tree that matches [`demo_command_line`], used to
/// seed the tree list in the opening/showcase view so it is not empty.
pub fn demo_sample_tree_rows() -> Vec<String> {
    if cfg!(windows) {
        vec![
            "4242  cmd  (ppid 0)".to_owned(),
            "  4243  ping  (ppid 4242)".to_owned(),
        ]
    } else {
        vec![
            "4242  sh  (ppid 1)".to_owned(),
            "  4243  sleep  (ppid 4242)".to_owned(),
        ]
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

// ============================================================================
// Process tree of the launched job
// ============================================================================

/// Pause between the SIGTERM of a Kill tree and the SIGKILL follow-up for
/// anything that is still alive (Unix only; Windows termination is final).
pub const KILL_GRACE: Duration = Duration::from_millis(300);

/// How often the worker refreshes the job's process tree while it runs.
pub const TREE_REFRESH: Duration = Duration::from_millis(500);

/// One process from an OS (or scripted) process-table snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcNode {
    /// Process id.
    pub pid: u32,
    /// Parent process id (0 when unknown).
    pub ppid: u32,
    /// Short executable name.
    pub name: String,
}

impl ProcNode {
    /// Creates a node.
    pub fn new(pid: u32, ppid: u32, name: &str) -> Self {
        Self {
            pid,
            ppid,
            name: name.to_owned(),
        }
    }
}

/// One displayed row of the job tree: a node plus its indentation depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    /// Depth below the job root (root = 0).
    pub depth: usize,
    /// Process id.
    pub pid: u32,
    /// Parent process id.
    pub ppid: u32,
    /// Executable name.
    pub name: String,
}

impl TreeRow {
    /// `"  1234  sleep  (ppid 1233)"`, indented two spaces per level.
    pub fn render(&self) -> String {
        format!(
            "{}{}  {}  (ppid {})",
            "  ".repeat(self.depth),
            self.pid,
            self.name,
            self.ppid
        )
    }
}

/// Builds the pre-order tree rooted at `root` from a flat snapshot. Children
/// are sorted by PID; a missing root yields an empty tree. Cycles (possible
/// in a racy snapshot with reused PIDs) are cut by a visited set.
pub fn build_tree(table: &[ProcNode], root: u32) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    let Some(root_node) = table.iter().find(|node| node.pid == root) else {
        return rows;
    };
    let mut visited = std::collections::HashSet::new();
    let mut stack = vec![(0usize, root_node)];
    while let Some((depth, node)) = stack.pop() {
        if !visited.insert(node.pid) {
            continue;
        }
        rows.push(TreeRow {
            depth,
            pid: node.pid,
            ppid: node.ppid,
            name: node.name.clone(),
        });
        let mut children: Vec<&ProcNode> = table
            .iter()
            .filter(|child| child.ppid == node.pid && child.pid != node.pid)
            .collect();
        children.sort_by_key(|child| std::cmp::Reverse(child.pid));
        stack.extend(children.into_iter().map(|child| (depth + 1, child)));
    }
    rows
}

/// Keeps a contained job navigable after a parent exits. Reparented members
/// remain under the launched root; an exited root is a display-only anchor.
fn anchor_job_members(mut members: Vec<ProcNode>, root: u32) -> Vec<ProcNode> {
    if members.is_empty() {
        return members;
    }
    let pids: std::collections::HashSet<u32> = members.iter().map(|node| node.pid).collect();
    for node in &mut members {
        if node.pid != root && !pids.contains(&node.ppid) {
            node.ppid = root;
        }
    }
    if !pids.contains(&root) {
        members.push(ProcNode::new(root, 0, "exited job root"));
    }
    members
}

/// PIDs of `pid` and all its descendants, children before parents (the
/// order a subtree kill signals them so parents cannot respawn children).
pub fn subtree_pids(table: &[ProcNode], pid: u32) -> Vec<u32> {
    build_tree(table, pid)
        .into_iter()
        .rev()
        .map(|row| row.pid)
        .collect()
}

/// Result of asking the OS to terminate one process (or the whole job).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalOutcome {
    /// The termination request was delivered.
    Signaled,
    /// The OS refused: access denied / not permitted.
    Denied,
    /// The process no longer exists.
    Gone,
    /// Any other failure.
    Failed(String),
}

/// Why a kill was refused before anything was signaled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KillRefusal {
    /// PID 0, PID 1, or this monitor itself.
    Protected(u32),
    /// The PID is not part of the launched job's tree.
    NotInJob(u32),
}

impl KillRefusal {
    /// Status-line text for the refusal.
    pub fn message(&self) -> String {
        match self {
            KillRefusal::Protected(pid) => format!("refused: PID {pid} is protected"),
            KillRefusal::NotInJob(pid) => {
                format!("refused: PID {pid} is not part of the launched job")
            }
        }
    }
}

/// What one Kill / Kill tree did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillReport {
    /// Selected PID.
    pub target: u32,
    /// Selected process name.
    pub name: String,
    /// `true` for Kill tree (target plus descendants).
    pub tree: bool,
    /// How the processes were terminated (`SIGKILL`, `job object`, …).
    pub method: &'static str,
    /// Processes that received the termination request.
    pub signaled: usize,
    /// Processes the OS refused to terminate (permission).
    pub denied: usize,
    /// Processes that were already gone.
    pub gone: usize,
    /// Other errors, verbatim.
    pub errors: Vec<String>,
}

impl KillReport {
    fn new(target: u32, name: &str, tree: bool, method: &'static str) -> Self {
        Self {
            target,
            name: name.to_owned(),
            tree,
            method,
            signaled: 0,
            denied: 0,
            gone: 0,
            errors: Vec::new(),
        }
    }

    fn tally(&mut self, outcome: SignalOutcome) {
        match outcome {
            SignalOutcome::Signaled => self.signaled += 1,
            SignalOutcome::Denied => self.denied += 1,
            SignalOutcome::Gone => self.gone += 1,
            SignalOutcome::Failed(error) => self.errors.push(error),
        }
    }

    /// Status-line summary, e.g.
    /// `killed tree of PID 42 (sh) via SIGTERM→SIGKILL — 3 process(es) signaled`.
    pub fn summary(&self) -> String {
        let what = if self.tree {
            format!("tree of PID {} ({})", self.target, self.name)
        } else {
            format!("PID {} ({})", self.target, self.name)
        };
        let mut text = if self.signaled == 0 && self.denied > 0 {
            format!("access denied killing {what}")
        } else if self.signaled == 0 && self.errors.is_empty() {
            format!("{what} had already exited")
        } else if self.signaled == 0 {
            format!("failed to kill {what}")
        } else {
            format!(
                "killed {what} via {} — {} process(es) signaled",
                self.method, self.signaled
            )
        };
        if self.denied > 0 && self.signaled > 0 {
            text.push_str(&format!(", {} access denied", self.denied));
        }
        if let Some(error) = self.errors.first() {
            text.push_str(&format!(", error: {error}"));
        }
        text
    }
}

/// OS (or scripted) process table plus the termination primitives a job
/// needs. Implementations: Unix (`/proc` or `ps` + `kill(2)` on the process
/// group), Windows (Toolhelp32 + `TerminateProcess` / job object), and the
/// deterministic [`ScriptedTable`].
pub trait ProcessTable: Send + Sync {
    /// A flat snapshot of every visible process.
    fn snapshot(&self) -> Vec<ProcNode>;
    /// Stable process incarnation used by the delayed escalation. Native
    /// Unix tables use the process start time, not its mutable executable name.
    fn identity(&self, pid: u32) -> Option<String> {
        self.snapshot()
            .into_iter()
            .find(|node| node.pid == pid)
            .map(|node| format!("{}:{}", node.ppid, node.name))
    }
    /// Terminates one PID; `graceful` asks for SIGTERM instead of SIGKILL
    /// where the platform distinguishes them.
    fn terminate(&self, pid: u32, graceful: bool) -> SignalOutcome;
    /// Terminates the whole launched job at once (Unix process group or
    /// Windows job object); `None` when no such handle exists.
    fn terminate_job(&self, graceful: bool) -> Option<SignalOutcome>;
    /// `true` when Kill tree sends a graceful signal first and escalates
    /// after [`KILL_GRACE`].
    fn escalates(&self) -> bool;
    /// Human name of the mechanism (`SIGKILL`, `SIGTERM→SIGKILL`, …).
    fn method(&self, tree: bool) -> &'static str;
}

/// Job-scoped kill controller shared by the worker and the UI thread.
///
/// Every kill is validated against the tree rooted at the launched child, so
/// the monitor never touches unrelated system processes, PID 0/1, or itself.
pub struct JobControl {
    root: u32,
    table: Box<dyn ProcessTable>,
    rows: Mutex<Vec<TreeRow>>,
    root_kill: Mutex<Option<KillReport>>,
    cancel_signaled: Mutex<Option<usize>>,
    actions: Mutex<()>,
    #[cfg(test)]
    pending_escalations: (Mutex<usize>, Condvar),
}

#[cfg(test)]
struct EscalationGuard<'a>(&'a JobControl);

#[cfg(test)]
impl Drop for EscalationGuard<'_> {
    fn drop(&mut self) {
        let (mutex, cvar) = &self.0.pending_escalations;
        let mut pending = lock(mutex);
        *pending = pending.saturating_sub(1);
        cvar.notify_all();
    }
}

impl std::fmt::Debug for JobControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobControl")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

impl JobControl {
    /// Wraps `table` for the job rooted at `root`.
    pub fn new(root: u32, table: Box<dyn ProcessTable>) -> Arc<Self> {
        Arc::new(Self {
            root,
            table,
            rows: Mutex::new(Vec::new()),
            root_kill: Mutex::new(None),
            cancel_signaled: Mutex::new(None),
            actions: Mutex::new(()),
            #[cfg(test)]
            pending_escalations: (Mutex::new(0), Condvar::new()),
        })
    }

    /// PID of the launched child (the job root).
    pub fn root_pid(&self) -> u32 {
        self.root
    }

    /// Re-reads the process table and caches the job tree.
    pub fn refresh(&self) -> Vec<TreeRow> {
        let rows = build_tree(&self.table.snapshot(), self.root);
        *lock(&self.rows) = rows.clone();
        rows
    }

    /// The tree from the last [`Self::refresh`].
    pub fn rows(&self) -> Vec<TreeRow> {
        lock(&self.rows).clone()
    }

    /// Row `index` of the last refresh (the list widget's selection).
    pub fn row_at(&self, index: usize) -> Option<TreeRow> {
        lock(&self.rows).get(index).cloned()
    }

    /// Clears the cached tree (the job ended).
    pub fn clear_rows(&self) {
        lock(&self.rows).clear();
    }

    /// The Kill / Kill tree that took the job root down, if any.
    pub fn root_kill(&self) -> Option<KillReport> {
        let _action = lock(&self.actions);
        lock(&self.root_kill).clone()
    }

    /// Validates `pid` against the job tree; returns a fresh snapshot and
    /// the target's row.
    fn check_target(&self, pid: u32) -> Result<(Vec<ProcNode>, TreeRow), KillRefusal> {
        if pid == 0 || pid == 1 || pid == std::process::id() {
            return Err(KillRefusal::Protected(pid));
        }
        let table = self.table.snapshot();
        let row = build_tree(&table, self.root)
            .into_iter()
            .find(|row| row.pid == pid)
            .ok_or(KillRefusal::NotInJob(pid))?;
        Ok((table, row))
    }

    fn record(&self, report: &KillReport) {
        if report.target == self.root && report.signaled > 0 {
            *lock(&self.root_kill) = Some(report.clone());
        }
    }

    /// Kills exactly `pid` (immediately: SIGKILL / `TerminateProcess`).
    pub fn kill(&self, pid: u32) -> Result<KillReport, KillRefusal> {
        let _action = lock(&self.actions);
        let (_, row) = self.check_target(pid)?;
        let mut report = KillReport::new(pid, &row.name, false, self.table.method(false));
        report.tally(self.table.terminate(pid, false));
        self.record(&report);
        Ok(report)
    }

    /// Kills `pid` and every descendant. For the job root this also signals
    /// the whole process group / job object, which catches descendants that
    /// were reparented away from the visible tree.
    pub fn kill_tree(self: &Arc<Self>, pid: u32) -> Result<KillReport, KillRefusal> {
        let _action = lock(&self.actions);
        let (table, row) = self.check_target(pid)?;
        Ok(self.signal_tree(&table, pid, &row.name))
    }

    fn signal_tree(self: &Arc<Self>, table: &[ProcNode], pid: u32, name: &str) -> KillReport {
        let graceful = self.table.escalates();
        let mut report = KillReport::new(pid, name, true, self.table.method(true));
        let members: Vec<(u32, Option<String>)> = build_tree(table, pid)
            .into_iter()
            .rev()
            .filter_map(|row| {
                let identity = self.table.identity(row.pid);
                // The exited-root anchor is not an actual process and must
                // not inflate the number of signaled members.
                if row.pid == self.root && row.name == "exited job root" && identity.is_none() {
                    None
                } else {
                    Some((row.pid, identity))
                }
            })
            .collect();
        let job = if pid == self.root {
            self.table.terminate_job(graceful)
        } else {
            None
        };
        for (member, _) in &members {
            report.tally(self.table.terminate(*member, graceful));
        }
        if let Some(SignalOutcome::Failed(error)) = &job {
            report.errors.push(error.clone());
        }
        if job == Some(SignalOutcome::Signaled) {
            // The group/job signal reached every member atomically, even ones
            // the per-PID pass then found already gone.
            report.signaled = report.signaled.max(members.len() - report.denied);
            report.gone = 0;
        }
        self.record(&report);
        if graceful {
            #[cfg(test)]
            {
                *lock(&self.pending_escalations.0) += 1;
            }
            let control = Arc::clone(self);
            let whole_job = pid == self.root;
            thread::spawn(move || {
                #[cfg(test)]
                let _guard = EscalationGuard(&control);
                thread::sleep(KILL_GRACE);
                if whole_job {
                    let _ = control.table.terminate_job(false);
                }
                for (member, identity) in members {
                    // A PID and executable name can both be recycled. Only
                    // escalate an unchanged process incarnation; the native
                    // termination primitive also rechecks job containment.
                    if identity.is_some() && control.table.identity(member) == identity {
                        let _ = control.table.terminate(member, false);
                    }
                }
            });
        }
        report
    }

    #[cfg(test)]
    fn wait_for_escalations(&self, timeout: Duration) -> bool {
        let (mutex, cvar) = &self.pending_escalations;
        let (pending, _) = cvar
            .wait_timeout_while(lock(mutex), timeout, |pending| *pending > 0)
            .unwrap_or_else(|poison| poison.into_inner());
        *pending == 0
    }

    /// Cancel path: kills the whole job tree once and memoizes how many
    /// processes were signaled, so the UI and the worker can both call it.
    pub fn cancel_job(self: &Arc<Self>) -> usize {
        let mut cancelled = lock(&self.cancel_signaled);
        if let Some(count) = *cancelled {
            return count;
        }
        let _action = lock(&self.actions);
        let table = self.table.snapshot();
        let count = if table.iter().any(|node| node.pid == self.root) {
            let report = self.signal_tree(&table, self.root, "");
            // A cancel is not a Kill: keep it out of `root_kill`.
            *lock(&self.root_kill) = None;
            report.signaled
        } else {
            // The root already exited; still sweep its process group / job.
            match self.table.terminate_job(false) {
                Some(SignalOutcome::Signaled) => 1,
                _ => 0,
            }
        };
        *cancelled = Some(count);
        count
    }

    /// `true` once [`Self::cancel_job`] ran.
    pub fn is_cancelled(&self) -> bool {
        lock(&self.cancel_signaled).is_some()
    }
}

/// Deterministic process table for tests and the headless walkthrough: kills
/// remove nodes, `deny` marks PIDs whose termination fails with access denied.
pub struct ScriptedTable {
    root: u32,
    nodes: Mutex<Vec<ProcNode>>,
    deny: Vec<u32>,
}

impl ScriptedTable {
    /// A table holding `nodes`; the first node is the job root.
    pub fn new(nodes: Vec<ProcNode>, deny: Vec<u32>) -> Self {
        Self {
            root: nodes.first().map_or(0, |node| node.pid),
            nodes: Mutex::new(nodes),
            deny,
        }
    }
}

impl ProcessTable for ScriptedTable {
    fn snapshot(&self) -> Vec<ProcNode> {
        lock(&self.nodes).clone()
    }

    fn terminate(&self, pid: u32, _graceful: bool) -> SignalOutcome {
        if self.deny.contains(&pid) {
            return SignalOutcome::Denied;
        }
        let mut nodes = lock(&self.nodes);
        let before = nodes.len();
        nodes.retain(|node| node.pid != pid);
        if nodes.len() < before {
            SignalOutcome::Signaled
        } else {
            SignalOutcome::Gone
        }
    }

    fn terminate_job(&self, _graceful: bool) -> Option<SignalOutcome> {
        let mut nodes = lock(&self.nodes);
        let job = subtree_pids(&nodes, self.root);
        let deny = &self.deny;
        let before = nodes.len();
        nodes.retain(|node| !job.contains(&node.pid) || deny.contains(&node.pid));
        Some(if nodes.len() < before {
            SignalOutcome::Signaled
        } else if job.iter().any(|pid| deny.contains(pid)) {
            SignalOutcome::Denied
        } else {
            SignalOutcome::Gone
        })
    }

    fn escalates(&self) -> bool {
        false
    }

    fn method(&self, _tree: bool) -> &'static str {
        "scripted kill"
    }
}

/// PIDs for [`scripted_job_tree`]. `JobControl` refuses to signal PID 0, PID 1,
/// or the current process, so the defaults (4100-4104, launcher 4000, and the
/// unrelated 777 used by tests) shift when they would collide with
/// `std::process::id()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptedJobPids {
    pub launcher: u32,
    pub root: u32,
    pub cargo: u32,
    pub rustc_a: u32,
    pub rustc_b: u32,
    pub tail: u32,
    pub unrelated: u32,
}

impl ScriptedJobPids {
    /// Process-wide fixture PIDs for this run.
    pub fn current() -> Self {
        static PIDS: OnceLock<ScriptedJobPids> = OnceLock::new();
        *PIDS.get_or_init(|| Self::for_process(std::process::id()))
    }

    /// Choose fixture PIDs that do not include `self_pid`.
    pub fn for_process(self_pid: u32) -> Self {
        const DEFAULT: ScriptedJobPids = ScriptedJobPids {
            launcher: 4000,
            root: 4100,
            cargo: 4101,
            rustc_a: 4102,
            rustc_b: 4103,
            tail: 4104,
            unrelated: 777,
        };
        if DEFAULT.contains(self_pid) {
            ScriptedJobPids {
                launcher: 54000,
                root: 54100,
                cargo: 54101,
                rustc_a: 54102,
                rustc_b: 54103,
                tail: 54104,
                unrelated: 50777,
            }
        } else {
            DEFAULT
        }
    }

    fn contains(self, pid: u32) -> bool {
        pid == self.launcher
            || pid == self.root
            || pid == self.cargo
            || pid == self.rustc_a
            || pid == self.rustc_b
            || pid == self.tail
            || pid == self.unrelated
    }
}

/// The scripted multi-process job the walkthroughs kill: a shell running a
/// build with two compiler children plus a log tail.
pub fn scripted_job_tree() -> Vec<ProcNode> {
    let p = ScriptedJobPids::current();
    vec![
        ProcNode::new(p.root, p.launcher, "sh"),
        ProcNode::new(p.cargo, p.root, "cargo"),
        ProcNode::new(p.rustc_a, p.cargo, "rustc"),
        ProcNode::new(p.rustc_b, p.cargo, "rustc"),
        ProcNode::new(p.tail, p.root, "tail"),
    ]
}

#[cfg(unix)]
mod unix_sys {
    use super::{ProcNode, ProcessTable, SignalOutcome};

    extern "C" {
        // libc `kill(2)`; std already links libc on every Unix target.
        fn kill(pid: i32, sig: i32) -> i32;
        fn getpgid(pid: i32) -> i32;
    }

    const SIGKILL: i32 = 9;
    const SIGTERM: i32 = 15;
    const EPERM: i32 = 1;
    const ESRCH: i32 = 3;

    fn send(pid: i32, sig: i32) -> SignalOutcome {
        // SAFETY: `kill` takes plain integers and has no memory-safety
        // preconditions; callers never pass 0 or -1 (which would target our
        // own group or every process): `pid` is a validated job PID (> 1) or
        // the negated PGID of the job (< -1).
        let rc = unsafe { kill(pid, sig) };
        if rc == 0 {
            return SignalOutcome::Signaled;
        }
        let error = std::io::Error::last_os_error();
        match error.raw_os_error() {
            Some(EPERM) => SignalOutcome::Denied,
            Some(ESRCH) => SignalOutcome::Gone,
            _ => SignalOutcome::Failed(error.to_string()),
        }
    }

    /// Unix table: the child leads its own process group (`process_group(0)`
    /// at spawn), so `pgid == root pid`.
    pub struct UnixTable {
        pub pgid: i32,
    }

    impl ProcessTable for UnixTable {
        fn snapshot(&self) -> Vec<ProcNode> {
            let members = snapshot()
                .into_iter()
                .filter(|node| {
                    // SAFETY: getpgid accepts a positive PID. The child was
                    // created as leader of this private process group.
                    i32::try_from(node.pid)
                        .ok()
                        .is_some_and(|pid| pid > 1 && unsafe { getpgid(pid) } == self.pgid)
                })
                .collect();
            super::anchor_job_members(members, self.pgid as u32)
        }

        fn identity(&self, pid: u32) -> Option<String> {
            #[cfg(target_os = "linux")]
            {
                let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
                // The suffix starts at field 3 (state); starttime is field 22.
                stat.get(stat.rfind(')')? + 1..)?
                    .split_whitespace()
                    .nth(19)
                    .map(str::to_owned)
            }
            #[cfg(not(target_os = "linux"))]
            {
                let output = std::process::Command::new("ps")
                    .args(["-p", &pid.to_string(), "-o", "lstart="])
                    .output()
                    .ok()?;
                let started = String::from_utf8(output.stdout).ok()?.trim().to_owned();
                (!started.is_empty()).then_some(started)
            }
        }

        fn terminate(&self, pid: u32, graceful: bool) -> SignalOutcome {
            match i32::try_from(pid) {
                Ok(pid) if pid > 1 => {
                    // Revalidate containment immediately before signaling. A stale
                    // tree row must never authorize a PID outside this job.
                    // SAFETY: getpgid accepts a plain positive PID.
                    let group = unsafe { getpgid(pid) };
                    if group == -1 {
                        return SignalOutcome::Gone;
                    }
                    if group != self.pgid {
                        return SignalOutcome::Failed(format!(
                            "PID {pid} left the launched process group"
                        ));
                    }
                    send(pid, if graceful { SIGTERM } else { SIGKILL })
                }
                _ => SignalOutcome::Failed(format!("refusing to signal PID {pid}")),
            }
        }

        fn terminate_job(&self, graceful: bool) -> Option<SignalOutcome> {
            if self.pgid <= 1 {
                return None;
            }
            Some(send(-self.pgid, if graceful { SIGTERM } else { SIGKILL }))
        }

        fn escalates(&self) -> bool {
            true
        }

        fn method(&self, tree: bool) -> &'static str {
            if tree {
                "SIGTERM→SIGKILL"
            } else {
                "SIGKILL"
            }
        }
    }

    /// Parses one `/proc/<pid>/stat` line: `pid (comm) state ppid …`. The
    /// command may itself contain spaces or parentheses, so split at the
    /// last `)`.
    pub fn parse_stat(line: &str) -> Option<ProcNode> {
        let open = line.find('(')?;
        let close = line.rfind(')')?;
        let pid = line[..open].trim().parse().ok()?;
        let name = line.get(open + 1..close)?.to_owned();
        let mut rest = line.get(close + 1..)?.split_whitespace();
        let _state = rest.next()?;
        let ppid = rest.next()?.parse().ok()?;
        Some(ProcNode { pid, ppid, name })
    }

    /// Parses `ps -A -o pid=,ppid=,comm=` output.
    pub fn parse_ps(text: &str) -> Vec<ProcNode> {
        text.lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let pid = parts.next()?.parse().ok()?;
                let ppid = parts.next()?.parse().ok()?;
                let comm = parts.collect::<Vec<_>>().join(" ");
                let name = comm.rsplit('/').next().unwrap_or(&comm).to_owned();
                Some(ProcNode { pid, ppid, name })
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    pub fn snapshot() -> Vec<ProcNode> {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_digit())
            })
            .filter_map(|entry| std::fs::read_to_string(entry.path().join("stat")).ok())
            .filter(|line| {
                !line
                    .rsplit(')')
                    .next()
                    .unwrap_or("")
                    .trim_start()
                    .starts_with('Z')
            })
            .filter_map(|line| parse_stat(&line))
            .collect()
    }

    /// macOS / BSD: no `/proc`, so ask the base-system `ps` (no new crates,
    /// no private libproc bindings).
    #[cfg(not(target_os = "linux"))]
    pub fn snapshot() -> Vec<ProcNode> {
        std::process::Command::new("ps")
            .args(["-A", "-o", "pid=,ppid=,stat=,comm="])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .filter_map(|line| {
                        let mut fields = line.split_whitespace();
                        let pid = fields.next()?.parse().ok()?;
                        let ppid = fields.next()?.parse().ok()?;
                        if fields.next()?.starts_with('Z') {
                            return None;
                        }
                        let comm = fields.collect::<Vec<_>>().join(" ");
                        let name = comm.rsplit('/').next().unwrap_or(&comm).to_owned();
                        Some(ProcNode { pid, ppid, name })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(windows)]
mod win_sys {
    use super::{ProcNode, ProcessTable, SignalOutcome};
    use std::ffi::c_void;

    type Handle = *mut c_void;

    const TH32CS_SNAPPROCESS: u32 = 0x2;
    const TH32CS_SNAPTHREAD: u32 = 0x4;
    const PROCESS_TERMINATE: u32 = 0x0001;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const THREAD_SUSPEND_RESUME: u32 = 0x0002;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_INVALID_PARAMETER: i32 = 87;
    /// `CreateProcess` flag: start the primary thread suspended.
    pub const CREATE_SUSPENDED: u32 = 0x0000_0004;

    fn invalid(handle: Handle) -> bool {
        handle.is_null() || handle as isize == -1
    }

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    struct ThreadEntry32 {
        dw_size: u32,
        cnt_usage: u32,
        th32_thread_id: u32,
        th32_owner_process_id: u32,
        tp_base_pri: i32,
        tp_delta_pri: i32,
        dw_flags: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> Handle;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
        fn IsProcessInJob(process: Handle, job: Handle, result: *mut i32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn TerminateProcess(process: Handle, exit_code: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry32W) -> i32;
        fn Thread32First(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn Thread32Next(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn OpenThread(access: u32, inherit: i32, tid: u32) -> Handle;
        fn ResumeThread(thread: Handle) -> u32;
    }

    /// Owned job-object handle.
    pub struct Job(Handle);

    // SAFETY: a job-object HANDLE is a kernel handle usable from any thread;
    // the wrapper only passes it to thread-safe Win32 calls and closes it once
    // in Drop.
    unsafe impl Send for Job {}
    // SAFETY: see `Send`; no interior state besides the immutable handle.
    unsafe impl Sync for Job {}

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a valid handle owned by this wrapper and
            // closed exactly once here. KILL_ON_JOB_CLOSE is not set, so
            // closing does not terminate anything.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    /// Creates a job and assigns the (suspended) child to it.
    pub fn assign_new_job(process: Handle) -> Option<Job> {
        // SAFETY: null attributes and name are documented as valid
        // (default security, anonymous job).
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if invalid(job) {
            return None;
        }
        let job = Job(job);
        // SAFETY: both handles are valid: `job` was just created and
        // `process` is the live `std::process::Child` handle.
        let ok = unsafe { AssignProcessToJobObject(job.0, process) };
        (ok != 0).then_some(job)
    }

    /// Resumes every thread of `pid` (the child was created suspended).
    pub fn resume_process(pid: u32) -> std::io::Result<()> {
        // SAFETY: plain flags; the returned handle is checked and closed.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if invalid(snapshot) {
            return Err(std::io::Error::last_os_error());
        }
        let mut resumed = 0;
        // SAFETY: ThreadEntry32 is plain-old-data; all-zero is a valid value.
        let mut entry: ThreadEntry32 = unsafe { std::mem::zeroed() };
        entry.dw_size = std::mem::size_of::<ThreadEntry32>() as u32;
        // SAFETY: `snapshot` is valid and `entry` is a correctly sized,
        // writable THREADENTRY32 with `dwSize` set.
        let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while more {
            if entry.th32_owner_process_id == pid {
                // SAFETY: plain arguments; the handle is checked and closed.
                let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32_thread_id) };
                if !invalid(thread) {
                    // SAFETY: `thread` is a valid handle with
                    // THREAD_SUSPEND_RESUME access; closed right after.
                    let previous = unsafe { ResumeThread(thread) };
                    unsafe {
                        CloseHandle(thread);
                    }
                    if previous != u32::MAX {
                        resumed += 1;
                    }
                }
            }
            // SAFETY: same snapshot/entry invariants as Thread32First.
            more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        // SAFETY: `snapshot` is valid and closed once.
        unsafe {
            CloseHandle(snapshot);
        }
        if resumed == 0 {
            Err(std::io::Error::other(
                "no thread of the child could be resumed",
            ))
        } else {
            Ok(())
        }
    }

    /// Toolhelp32 process snapshot.
    pub fn snapshot() -> Vec<ProcNode> {
        let mut nodes = Vec::new();
        // SAFETY: plain flags; the returned handle is checked and closed.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if invalid(snapshot) {
            return nodes;
        }
        // SAFETY: ProcessEntry32W is plain-old-data; all-zero is valid.
        let mut entry: ProcessEntry32W = unsafe { std::mem::zeroed() };
        entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        // SAFETY: `snapshot` is valid and `entry` is a correctly sized,
        // writable PROCESSENTRY32W with `dwSize` set.
        let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
        while more {
            let len = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            nodes.push(ProcNode {
                pid: entry.th32_process_id,
                ppid: entry.th32_parent_process_id,
                name: String::from_utf16_lossy(&entry.sz_exe_file[..len]),
            });
            // SAFETY: same snapshot/entry invariants as Process32FirstW.
            more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
        }
        // SAFETY: `snapshot` is valid and closed once.
        unsafe {
            CloseHandle(snapshot);
        }
        nodes
    }

    /// Windows table: Toolhelp32 tree + `TerminateProcess`, with the job
    /// object as the whole-tree fast path.
    pub struct WinTable {
        pub root: u32,
        pub job: Option<Job>,
    }

    impl ProcessTable for WinTable {
        fn snapshot(&self) -> Vec<ProcNode> {
            let Some(job) = &self.job else {
                return Vec::new();
            };
            let members = snapshot()
                .into_iter()
                .filter(|node| {
                    // Query a handle, not a parent-PID heuristic: members remain
                    // in this job object even when their original parent exits.
                    let process =
                        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, node.pid) };
                    if invalid(process) {
                        return false;
                    }
                    let mut in_job = 0;
                    let ok = unsafe { IsProcessInJob(process, job.0, &mut in_job) };
                    unsafe {
                        CloseHandle(process);
                    }
                    ok != 0 && in_job != 0
                })
                .collect();
            super::anchor_job_members(members, self.root)
        }

        fn terminate(&self, pid: u32, _graceful: bool) -> SignalOutcome {
            // SAFETY: plain arguments; the handle is checked and closed.
            let process = unsafe {
                OpenProcess(
                    PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                    0,
                    pid,
                )
            };
            if invalid(process) {
                let error = std::io::Error::last_os_error();
                return match error.raw_os_error() {
                    Some(ERROR_ACCESS_DENIED) => SignalOutcome::Denied,
                    Some(ERROR_INVALID_PARAMETER) => SignalOutcome::Gone,
                    _ => SignalOutcome::Failed(error.to_string()),
                };
            }
            if let Some(job) = &self.job {
                let mut in_job = 0i32;
                // SAFETY: both handles are valid; `in_job` is a writable BOOL.
                let ok = unsafe { IsProcessInJob(process, job.0, &mut in_job) };
                if ok == 0 || in_job == 0 {
                    // A Toolhelp parent PID can be stale (recycled PIDs):
                    // never terminate something outside our job.
                    // SAFETY: valid handle, closed once.
                    unsafe {
                        CloseHandle(process);
                    }
                    return SignalOutcome::Failed(format!(
                        "PID {pid} is not in the job object (recycled PID?)"
                    ));
                }
            }
            // SAFETY: `process` is valid with PROCESS_TERMINATE access.
            let ok = unsafe { TerminateProcess(process, 1) };
            let outcome = if ok != 0 {
                SignalOutcome::Signaled
            } else {
                let error = std::io::Error::last_os_error();
                match error.raw_os_error() {
                    Some(ERROR_ACCESS_DENIED) => SignalOutcome::Denied,
                    _ => SignalOutcome::Failed(error.to_string()),
                }
            };
            // SAFETY: valid handle, closed once.
            unsafe {
                CloseHandle(process);
            }
            outcome
        }

        fn terminate_job(&self, _graceful: bool) -> Option<SignalOutcome> {
            let job = self.job.as_ref()?;
            // SAFETY: `job.0` is a valid job handle owned by `Job`.
            let ok = unsafe { TerminateJobObject(job.0, 1) };
            Some(if ok != 0 {
                SignalOutcome::Signaled
            } else {
                SignalOutcome::Failed(std::io::Error::last_os_error().to_string())
            })
        }

        fn escalates(&self) -> bool {
            false
        }

        fn method(&self, tree: bool) -> &'static str {
            if tree && self.job.is_some() {
                "job object + TerminateProcess"
            } else {
                "TerminateProcess"
            }
        }
    }
}

/// Spawns `spec` so its whole tree can be killed later: a new process group
/// on Unix, a job object (assigned while suspended) on Windows.
fn spawn_job_child(spec: &CommandSpec) -> std::io::Result<(Child, Box<dyn ProcessTable>)> {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
        let child = command.spawn()?;
        let pgid = i32::try_from(child.id()).unwrap_or(0);
        Ok((child, Box::new(unix_sys::UnixTable { pgid })))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use std::os::windows::process::CommandExt;
        command.creation_flags(win_sys::CREATE_SUSPENDED);
        let mut child = command.spawn()?;
        let Some(job) = win_sys::assign_new_job(child.as_raw_handle()) else {
            // Fail closed: never run an uncontained child when assignment
            // fails (for example under a restrictive parent job).
            let error = std::io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        };
        if let Err(error) = win_sys::resume_process(child.id()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        let root = child.id();
        Ok((
            child,
            Box::new(win_sys::WinTable {
                root,
                job: Some(job),
            }),
        ))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let child = command.spawn()?;
        Ok((child, Box::new(ScriptedTable::new(Vec::new(), Vec::new()))))
    }
}

// ============================================================================
// Process sources
// ============================================================================

/// A running process (real child or scripted double) that yields output lines.
pub trait ProcessSource: Send {
    /// Waits up to `timeout` for the next line, end, or quiet period.
    fn next_line(&mut self, timeout: Duration) -> NextLine;

    /// Stops the source: kills the launched job's whole tree and reaps the
    /// child. Safe to call once after cancellation; later polls report
    /// [`NextLine::Ended`].
    fn stop(&mut self);

    /// The final exit code; call after [`NextLine::Ended`]. `None` means the
    /// platform reported no code.
    fn exit_code(&mut self) -> Option<i32>;

    /// The job's kill controller, when the source has a process tree.
    fn control(&self) -> Option<Arc<JobControl>> {
        None
    }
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
    control: Arc<JobControl>,
    lines: Receiver<OutputLine>,
    readers: Vec<JoinHandle<()>>,
    /// Set once the root child exited while descendants may still hold the
    /// pipes open (e.g. only the shell was killed).
    root_exited: bool,
    disconnected: bool,
    ended: bool,
}

impl ProcessSource for RealProcess {
    fn next_line(&mut self, timeout: Duration) -> NextLine {
        if self.ended {
            return NextLine::Ended;
        }
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            self.root_exited = true;
        }
        let received = if self.disconnected {
            // recv_timeout returns immediately after disconnection.
            thread::sleep(timeout);
            Err(RecvTimeoutError::Disconnected)
        } else {
            self.lines.recv_timeout(timeout)
        };
        match received {
            Ok(line) => NextLine::Line(line),
            Err(error) => {
                self.disconnected |= error == RecvTimeoutError::Disconnected;
                // A shell can exit before its children (or close its pipes
                // while still running). Keep the launched job controllable
                // until every contained member has exited.
                if self.root_exited && self.control.refresh().is_empty() {
                    self.ended = true;
                    NextLine::Ended
                } else {
                    NextLine::Timeout
                }
            }
        }
    }

    fn stop(&mut self) {
        self.control.cancel_job();
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.ended = true;
    }

    fn exit_code(&mut self) -> Option<i32> {
        self.ended = true;
        let status = self.child.wait().ok();
        if self.disconnected {
            for reader in self.readers.drain(..) {
                let _ = reader.join();
            }
        } else {
            // A surviving descendant still owns the pipe; detach the readers
            // instead of blocking on them.
            self.readers.clear();
        }
        status.and_then(|status| status.code())
    }

    fn control(&self) -> Option<Arc<JobControl>> {
        Some(Arc::clone(&self.control))
    }
}

/// Spawns a real child for `spec` with piped stdout/stderr, in its own
/// process group (Unix) or job object (Windows).
pub fn spawn_process(spec: &CommandSpec) -> std::io::Result<Box<dyn ProcessSource>> {
    let (mut child, table) = spawn_job_child(spec)?;
    let control = JobControl::new(child.id(), table);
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
        control,
        lines,
        readers,
        root_exited: false,
        disconnected: false,
        ended: false,
    }))
}

/// Deterministic double: replays scripted lines without any child process.
///
/// A script that ends without [`ScriptedStep::Exit`] reports exit code 0.
/// With a scripted tree ([`ProcessPlan::ScriptedTree`]) the run also ends
/// (no exit code) as soon as the root node is killed.
pub struct ScriptedProcess {
    steps: VecDeque<ScriptedStep>,
    ended: bool,
    code: Option<i32>,
    killed: bool,
    waiting_until: Option<Instant>,
    control: Option<Arc<JobControl>>,
}

impl ScriptedProcess {
    /// Creates a double that replays `steps` in order.
    pub fn new(steps: Vec<ScriptedStep>) -> Self {
        Self {
            steps: steps.into(),
            ended: false,
            code: None,
            killed: false,
            waiting_until: None,
            control: None,
        }
    }

    /// Creates a double with a fake process tree (first node = job root).
    pub fn with_tree(steps: Vec<ScriptedStep>, tree: Vec<ProcNode>, deny: Vec<u32>) -> Self {
        let root = tree.first().map_or(0, |node| node.pid);
        let mut process = Self::new(steps);
        process.control = Some(JobControl::new(
            root,
            Box::new(ScriptedTable::new(tree, deny)),
        ));
        process
    }

    fn root_dead(&self) -> bool {
        self.control.as_ref().is_some_and(|control| {
            !control
                .table
                .snapshot()
                .iter()
                .any(|node| node.pid == control.root)
        })
    }
}

impl ProcessSource for ScriptedProcess {
    fn next_line(&mut self, timeout: Duration) -> NextLine {
        if self.ended {
            return NextLine::Ended;
        }
        if self.root_dead() {
            self.killed = true;
            self.ended = true;
            return NextLine::Ended;
        }
        if let Some(until) = self.waiting_until {
            let now = Instant::now();
            if now < until {
                thread::sleep((until - now).min(timeout));
                if Instant::now() < until {
                    return NextLine::Timeout;
                }
            }
            self.waiting_until = None;
        }
        while let Some(step) = self.steps.pop_front() {
            match step {
                ScriptedStep::Line(stream, text) => {
                    return NextLine::Line(OutputLine::new(stream, &text));
                }
                ScriptedStep::Wait(delay) => {
                    if !delay.is_zero() {
                        // Interruptible wait: poll in `timeout` slices so a
                        // cancel or kill is observed promptly.
                        self.waiting_until = Some(Instant::now() + delay);
                        return self.next_line(timeout);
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
        if let Some(control) = &self.control {
            control.cancel_job();
        }
        self.ended = true;
    }

    fn exit_code(&mut self) -> Option<i32> {
        self.ended = true;
        if self.killed {
            None
        } else {
            Some(self.code.unwrap_or(0))
        }
    }

    fn control(&self) -> Option<Arc<JobControl>> {
        self.control.clone()
    }
}

/// What a worker should run: a real command or a scripted double.
#[derive(Debug, Clone)]
pub enum ProcessPlan {
    /// A real child process.
    Real(CommandSpec),
    /// A deterministic scripted run (headless walkthroughs and tests).
    Scripted(Vec<ScriptedStep>),
    /// A scripted run with a fake multi-process tree that can be killed.
    ScriptedTree {
        /// Output steps.
        steps: Vec<ScriptedStep>,
        /// Fake process table; the first node is the job root.
        tree: Vec<ProcNode>,
        /// PIDs whose termination fails with access denied.
        deny: Vec<u32>,
    },
}

impl ProcessPlan {
    /// Spawns the plan's source.
    pub fn spawn(&self) -> std::io::Result<Box<dyn ProcessSource>> {
        match self {
            ProcessPlan::Real(spec) => spawn_process(spec),
            ProcessPlan::Scripted(steps) => Ok(Box::new(ScriptedProcess::new(steps.clone()))),
            ProcessPlan::ScriptedTree { steps, tree, deny } => Ok(Box::new(
                ScriptedProcess::with_tree(steps.clone(), tree.clone(), deny.clone()),
            )),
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
    /// Optional list widget showing the live job tree.
    pub tree: Option<WidgetId>,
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
        RunEnd::Cancelled { signaled: 0 } => format!("cancelled — {lines} line(s)"),
        RunEnd::Cancelled { signaled } => {
            format!("cancelled — {lines} line(s), {signaled} process(es) signaled")
        }
        RunEnd::Killed(report) => format!("{} — {lines} line(s)", report.summary()),
        RunEnd::SpawnFailed(message) => format!("spawn failed: {message}"),
    }
}

fn post_tree(proxy: &UiProxy, targets: ProcessTargets, rows: &[TreeRow]) {
    if let Some(tree) = targets.tree {
        let _ = proxy.set_data_list_items(tree, rows.iter().map(TreeRow::render));
    }
}

/// Runs `plan` to completion on the calling thread, posting capped log text
/// and the status line through `proxy`; returns how it ended.
///
/// Cancellation kills the launched job's whole tree (process group / job
/// object) as soon as the token is observed, every [`CANCEL_POLL`] at the
/// latest; the outcome is [`RunEnd::Cancelled`]. Intermediate posts are
/// dropped when the queue is full, and the run stops quietly once the UI is
/// gone ([`TaskSendError::Closed`]).
pub fn run_process(
    proxy: &UiProxy,
    token: &TaskToken,
    targets: ProcessTargets,
    plan: &ProcessPlan,
) -> RunEnd {
    run_source(proxy, token, targets, plan.spawn())
}

fn run_source(
    proxy: &UiProxy,
    token: &TaskToken,
    targets: ProcessTargets,
    spawned: std::io::Result<Box<dyn ProcessSource>>,
) -> RunEnd {
    let mut source = match spawned {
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
    let control = source.control();

    let mut display: Vec<String> = Vec::new();
    let mut total = 0usize;
    let mut cancelled = false;
    let mut last_refresh: Option<Instant> = None;

    loop {
        if token.is_cancelled() {
            cancelled = true;
            source.stop();
            break;
        }
        if let Some(control) = &control {
            if last_refresh.is_none_or(|at| at.elapsed() >= TREE_REFRESH) {
                last_refresh = Some(Instant::now());
                post_tree(proxy, targets, &control.refresh());
            }
        }
        match source.next_line(CANCEL_POLL) {
            NextLine::Line(line) => {
                total += 1;
                display.push(line.render());
                if display.len() > LOG_LINES {
                    display.remove(0);
                }
                if proxy.set_text(targets.log, display.join("\n")) == Err(TaskSendError::Closed) {
                    // The Ui is gone: kill the job tree and stop quietly.
                    source.stop();
                    return RunEnd::CANCELLED;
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

    let code = source.exit_code();
    let end = if cancelled {
        RunEnd::Cancelled {
            signaled: control.as_ref().map_or(0, |control| control.cancel_job()),
        }
    } else if let Some(report) = control.as_ref().and_then(|control| control.root_kill()) {
        RunEnd::Killed(report)
    } else {
        RunEnd::Exited(code)
    };
    if let Some(control) = &control {
        control.clear_rows();
        post_tree(proxy, targets, &[]);
    }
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

/// Spawns the child on the calling thread (so its kill controller is
/// available immediately) and runs it on a worker thread; the join handle
/// yields the outcome.
pub fn spawn_run(
    proxy: UiProxy,
    token: TaskToken,
    targets: ProcessTargets,
    plan: ProcessPlan,
) -> JoinHandle<RunEnd> {
    start_run(proxy, token, targets, plan).handle
}

/// Like [`spawn_run`], returning the full [`RunningProcess`] bookkeeping
/// including the job's kill controller.
pub fn start_run(
    proxy: UiProxy,
    token: TaskToken,
    targets: ProcessTargets,
    plan: ProcessPlan,
) -> RunningProcess {
    let spawned = plan.spawn();
    let control = spawned.as_ref().ok().and_then(|source| source.control());
    let worker_token = token.clone();
    let handle = thread::spawn(move || run_source(&proxy, &worker_token, targets, spawned));
    RunningProcess {
        token,
        handle,
        control,
    }
}

/// UI-side bookkeeping for one running process.
#[derive(Debug)]
pub struct RunningProcess {
    /// Cancellation handle (the worker holds a clone).
    pub token: TaskToken,
    /// Worker handle, joined when the task reports finished/failed.
    pub handle: JoinHandle<RunEnd>,
    /// Kill controller for the launched job, when it has a process tree.
    pub control: Option<Arc<JobControl>>,
}

impl RunningProcess {
    /// Cancels the run: kills the job's whole tree right away (so no
    /// descendant is orphaned) and tells the worker to wrap up.
    pub fn request_cancel(&self) {
        self.token.cancel();
        if let Some(control) = &self.control {
            control.cancel_job();
        }
    }

    /// Returns `true` once cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Waits for the worker thread and returns its outcome.
    pub fn join(self) -> RunEnd {
        self.handle.join().unwrap_or(RunEnd::CANCELLED)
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
        assert_eq!(final_line(&RunEnd::CANCELLED, 4), "cancelled — 4 line(s)");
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
            control: None,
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
        assert_eq!(running.join(), RunEnd::CANCELLED);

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
        assert_eq!(outcome, RunEnd::CANCELLED);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "worker should stop promptly after teardown"
        );
    }

    fn job() -> Vec<ProcNode> {
        scripted_job_tree()
    }

    fn pids() -> ScriptedJobPids {
        ScriptedJobPids::current()
    }

    fn scripted_control(deny: Vec<u32>) -> Arc<JobControl> {
        let p = pids();
        let mut table = job();
        // Unrelated system processes in the same snapshot.
        table.push(ProcNode::new(1, 0, "init"));
        table.push(ProcNode::new(p.launcher, 1, "launcher"));
        table.push(ProcNode::new(p.unrelated, 1, "unrelated"));
        JobControl::new(p.root, Box::new(ScriptedTable::new(table, deny)))
    }

    #[test]
    fn scripted_job_pids_avoid_the_protected_current_process() {
        let shifted = ScriptedJobPids::for_process(4100);
        assert_ne!(shifted.root, 4100);
        assert!(!shifted.contains(4100));
        assert!(!shifted.contains(777));
        let defaults = ScriptedJobPids::for_process(12);
        assert_eq!(defaults.root, 4100);
        assert_eq!(defaults.unrelated, 777);
        assert_eq!(shifted, ScriptedJobPids::for_process(777));
    }

    #[test]
    fn tree_building_orders_and_indents_the_job() {
        let p = pids();
        let mut table = job();
        table.push(ProcNode::new(p.unrelated, 1, "unrelated"));
        let rows = build_tree(&table, p.root);
        let rendered: Vec<String> = rows.iter().map(TreeRow::render).collect();
        assert_eq!(
            rendered,
            vec![
                format!("{}  sh  (ppid {})", p.root, p.launcher),
                format!("  {}  cargo  (ppid {})", p.cargo, p.root),
                format!("    {}  rustc  (ppid {})", p.rustc_a, p.cargo),
                format!("    {}  rustc  (ppid {})", p.rustc_b, p.cargo),
                format!("  {}  tail  (ppid {})", p.tail, p.root),
            ]
        );
        assert!(build_tree(&table, 9999).is_empty(), "missing root, no tree");
        // A cycle (recycled PIDs) terminates.
        let cyclic = vec![ProcNode::new(10, 11, "a"), ProcNode::new(11, 10, "b")];
        assert_eq!(build_tree(&cyclic, 10).len(), 2);
    }

    #[test]
    fn subtree_lists_children_before_parents() {
        let p = pids();
        assert_eq!(
            subtree_pids(&job(), p.cargo),
            vec![p.rustc_b, p.rustc_a, p.cargo]
        );
        assert_eq!(subtree_pids(&job(), p.tail), vec![p.tail]);
        let all = subtree_pids(&job(), p.root);
        assert_eq!(all.len(), 5);
        assert_eq!(all.last(), Some(&p.root));
    }

    #[test]
    fn kills_outside_the_job_or_protected_pids_are_refused() {
        let control = scripted_control(vec![]);
        let p = pids();
        assert_eq!(
            control.kill(p.unrelated),
            Err(KillRefusal::NotInJob(p.unrelated))
        );
        assert_eq!(
            control.kill_tree(p.launcher),
            Err(KillRefusal::NotInJob(p.launcher))
        );
        assert_eq!(control.kill(1), Err(KillRefusal::Protected(1)));
        assert_eq!(control.kill(0), Err(KillRefusal::Protected(0)));
        assert_eq!(
            control.kill(std::process::id()),
            Err(KillRefusal::Protected(std::process::id()))
        );
        assert!(KillRefusal::NotInJob(777).message().contains("not part of"));
        // Nothing was touched.
        assert_eq!(control.refresh().len(), 5);
    }

    #[test]
    fn mock_kill_removes_one_node_and_kill_tree_removes_descendants() {
        let control = scripted_control(vec![]);
        let p = pids();
        let report = control.kill(p.rustc_a).expect("in job");
        assert_eq!((report.signaled, report.tree), (1, false));
        assert_eq!(
            report.summary(),
            format!(
                "killed PID {} (rustc) via scripted kill — 1 process(es) signaled",
                p.rustc_a
            )
        );
        let remaining: Vec<u32> = control.refresh().iter().map(|r| r.pid).collect();
        assert_eq!(remaining, vec![p.root, p.cargo, p.rustc_b, p.tail]);
        assert!(control.root_kill().is_none(), "root still alive");

        let report = control.kill_tree(p.cargo).expect("in job");
        assert_eq!((report.signaled, report.tree), (2, true));
        let remaining: Vec<u32> = control.refresh().iter().map(|r| r.pid).collect();
        assert_eq!(remaining, vec![p.root, p.tail]);

        let report = control.kill_tree(p.root).expect("root");
        assert_eq!(report.signaled, 2);
        assert!(control.refresh().is_empty());
        assert_eq!(control.root_kill(), Some(report));
        // Unrelated processes survive.
        assert_eq!(
            control.kill(p.unrelated),
            Err(KillRefusal::NotInJob(p.unrelated))
        );
    }

    #[test]
    fn access_denied_is_reported() {
        let p = pids();
        let control = scripted_control(vec![p.rustc_b]);
        let report = control.kill(p.rustc_b).expect("in job");
        assert_eq!((report.signaled, report.denied), (0, 1));
        assert_eq!(
            report.summary(),
            format!("access denied killing PID {} (rustc)", p.rustc_b)
        );
        let report = control.kill_tree(p.cargo).expect("in job");
        assert_eq!((report.signaled, report.denied), (2, 1));
        assert!(report
            .summary()
            .ends_with("2 process(es) signaled, 1 access denied"));
    }

    #[test]
    fn killing_the_scripted_root_ends_the_run_as_killed() {
        let mut fixture = Fixture::new();
        let tree = fixture
            .ui
            .create(WidgetKind::DataList, None)
            .expect("tree list");
        fixture.targets.tree = Some(tree);
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::ScriptedTree {
            steps: vec![out("building"), ScriptedStep::Wait(Duration::from_secs(30))],
            tree: job(),
            deny: vec![],
        };
        let running = start_run(fixture.proxy.clone(), token, fixture.targets, plan);
        let control = running.control.clone().expect("scripted tree has control");
        let deadline = Instant::now() + Duration::from_secs(5);
        while control.rows().len() != 5 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        let p = pids();
        control.kill(p.rustc_b).expect("child kill");
        let report = control.kill_tree(p.root).expect("tree kill");
        assert_eq!(report.signaled, 4);
        let started = Instant::now();
        match running.join() {
            RunEnd::Killed(end) => assert_eq!(end, report),
            other => panic!("expected Killed, got {other:?}"),
        }
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "kill is immediate"
        );
        fixture.ui.drain_task_commands();
        let status = fixture.status_text().expect("status");
        assert_eq!(
            status,
            format!(
                "killed tree of PID {} (sh) via scripted kill — 4 process(es) signaled — 1 line(s)",
                p.root
            )
        );
    }

    #[test]
    fn cancel_kills_the_scripted_tree() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::ScriptedTree {
            steps: vec![ScriptedStep::Wait(Duration::from_secs(30))],
            tree: job(),
            deny: vec![],
        };
        let running = start_run(fixture.proxy.clone(), token, fixture.targets, plan);
        let control = running.control.clone().expect("control");
        running.request_cancel();
        assert_eq!(running.join(), RunEnd::Cancelled { signaled: 5 });
        assert!(control.refresh().is_empty(), "no orphans left");
        fixture.ui.drain_task_commands();
        assert_eq!(
            fixture.status_text().as_deref(),
            Some("cancelled — 0 line(s), 5 process(es) signaled")
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn proc_stat_parsing_handles_odd_names() {
        let node = unix_sys::parse_stat("123 (a (b) c) S 45 123 123 0 -1").expect("parse");
        assert_eq!(node, ProcNode::new(123, 45, "a (b) c"));
        let nodes = unix_sys::parse_ps("  1     0 /sbin/launchd\n 52     1 /usr/bin/my app\n");
        assert_eq!(nodes[1], ProcNode::new(52, 1, "my app"));
    }

    #[cfg(unix)]
    fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + WORKER_TIMEOUT;
        loop {
            if condition() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Real processes: `sh -c` with two `sleep` grandchildren. Cancel must
    /// reap the whole tree, not just the shell.
    #[cfg(unix)]
    #[test]
    fn real_cancel_leaves_no_orphans() {
        let fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::Real(shell_command("sleep 30 & sleep 30 & echo up; wait"));
        let running = start_run(fixture.proxy.clone(), token, fixture.targets, plan);
        let control = running.control.clone().expect("real job control");
        assert!(wait_for(|| control.refresh().len() >= 3), "tree populated");
        let pids: Vec<u32> = control.rows().iter().map(|r| r.pid).collect();
        running.request_cancel();
        match running.join() {
            RunEnd::Cancelled { signaled } => assert!(signaled >= 3, "signaled {signaled}"),
            other => panic!("expected Cancelled, got {other:?}"),
        }
        // Zombies awaiting their (re)parent's reap count as dead.
        let alive = |pid: &u32| {
            std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()
                .and_then(|stat| {
                    stat.rsplit(')')
                        .next()
                        .map(|r| !r.trim_start().starts_with('Z'))
                })
                .unwrap_or(false)
        };
        assert!(
            wait_for(|| !pids.iter().any(alive)),
            "descendants survived cancel: {pids:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn real_kill_child_then_kill_tree() {
        let mut fixture = Fixture::new();
        let token = fixture.proxy.start_task();
        let plan = ProcessPlan::Real(shell_command("sleep 30 & sleep 31 & wait"));
        let running = start_run(fixture.proxy.clone(), token, fixture.targets, plan);
        let control = running.control.clone().expect("control");
        assert!(wait_for(|| control.refresh().len() == 3), "tree populated");
        let child = control.rows()[1].clone();
        assert_eq!(child.name, "sleep");
        let report = control.kill(child.pid).expect("descendant kill");
        assert_eq!((report.signaled, report.method), (1, "SIGKILL"));
        assert!(
            wait_for(|| control.refresh().len() == 2),
            "one sleep killed"
        );
        let report = control.kill_tree(control.root_pid()).expect("tree kill");
        assert_eq!(report.signaled, 2);
        match running.join() {
            RunEnd::Killed(end) => assert!(end.tree),
            other => panic!("expected Killed, got {other:?}"),
        }
        fixture.ui.drain_task_commands();
        let status = fixture.status_text().expect("status");
        assert!(
            status.starts_with("killed tree of PID"),
            "status {status:?}"
        );
    }
    #[cfg(unix)]
    #[test]
    fn closed_output_pipes_do_not_hide_a_running_child() {
        let mut source = spawn_process(&shell_command("exec 1>&- 2>&-; sleep 30"))
            .expect("spawn contained test child");
        let results: Vec<_> = (0..3)
            .map(|_| source.next_line(Duration::from_millis(50)))
            .collect();
        // Always clean up our own job before asserting (including failures).
        source.stop();
        assert!(
            results.iter().all(|result| *result == NextLine::Timeout),
            "closed pipes must not report completion: {results:?}"
        );
    }

    struct EscalationGate {
        generation: String,
        gate_open: bool,
        worker_entered: bool,
        worker_identity_checks: usize,
    }

    /// Shared synchronization state for escalation worker tests: synchronous
    /// `kill_tree` setup runs on `test_thread`, while the background escalation
    /// worker's `identity()` checks run off-thread and can be deterministically
    /// gated without modifying `KILL_GRACE`.
    struct EscalationShared {
        test_thread: thread::ThreadId,
        gate: Mutex<EscalationGate>,
        cvar: Condvar,
        signals: Mutex<Vec<(u32, bool)>>,
    }

    impl EscalationShared {
        fn new(generation: &str) -> Arc<Self> {
            Arc::new(Self {
                test_thread: thread::current().id(),
                gate: Mutex::new(EscalationGate {
                    generation: generation.to_owned(),
                    gate_open: true,
                    worker_entered: false,
                    worker_identity_checks: 0,
                }),
                cvar: Condvar::new(),
                signals: Mutex::new(Vec::new()),
            })
        }

        fn hold_workers(&self) {
            let mut gate = lock(&self.gate);
            gate.gate_open = false;
            gate.worker_entered = false;
        }

        fn release_workers(&self) {
            let mut gate = lock(&self.gate);
            gate.gate_open = true;
            self.cvar.notify_all();
        }

        fn set_generation(&self, generation: &str) {
            let mut gate = lock(&self.gate);
            gate.generation = generation.to_owned();
        }

        fn wait_for_worker_entry(&self, timeout: Duration) -> bool {
            let (gate, _) = self
                .cvar
                .wait_timeout_while(lock(&self.gate), timeout, |g| !g.worker_entered)
                .unwrap_or_else(|poison| poison.into_inner());
            gate.worker_entered
        }

        fn wait_past_grace_window(&self, started: Instant) {
            assert!(
                self.wait_for_worker_entry(WORKER_TIMEOUT),
                "escalation worker should reach incarnation recheck"
            );
            let past_legacy_window = KILL_GRACE + Duration::from_millis(150);
            if let Some(remaining) = past_legacy_window.checked_sub(started.elapsed()) {
                thread::sleep(remaining);
            }
            assert!(
                started.elapsed() > KILL_GRACE + Duration::from_millis(100),
                "worker should be held past the legacy KILL_GRACE + 100ms window"
            );
        }

        fn worker_identity_checks(&self) -> usize {
            lock(&self.gate).worker_identity_checks
        }

        fn signals(&self) -> Vec<(u32, bool)> {
            lock(&self.signals).clone()
        }
    }

    struct EscalationTable {
        shared: Arc<EscalationShared>,
    }

    impl ProcessTable for EscalationTable {
        fn snapshot(&self) -> Vec<ProcNode> {
            scripted_job_tree()
        }

        fn identity(&self, _pid: u32) -> Option<String> {
            if thread::current().id() == self.shared.test_thread {
                return Some(lock(&self.shared.gate).generation.clone());
            }
            let mut gate = lock(&self.shared.gate);
            gate.worker_entered = true;
            self.shared.cvar.notify_all();
            let (mut gate, _) = self
                .shared
                .cvar
                .wait_timeout_while(gate, WORKER_TIMEOUT, |g| !g.gate_open)
                .unwrap_or_else(|poison| poison.into_inner());
            gate.worker_identity_checks += 1;
            Some(gate.generation.clone())
        }

        fn terminate(&self, pid: u32, graceful: bool) -> SignalOutcome {
            lock(&self.shared.signals).push((pid, graceful));
            SignalOutcome::Signaled
        }

        fn terminate_job(&self, _graceful: bool) -> Option<SignalOutcome> {
            None
        }

        fn escalates(&self) -> bool {
            true
        }

        fn method(&self, _tree: bool) -> &'static str {
            "test escalation"
        }
    }

    #[test]
    fn escalation_only_signals_unchanged_process_incarnations() {
        let shared = EscalationShared::new("original start time");
        let p = pids();
        let control = JobControl::new(
            p.root,
            Box::new(EscalationTable {
                shared: Arc::clone(&shared),
            }),
        );
        // Gate Phase 1's worker until the generation update completes, then
        // wait deterministically for the worker to finish its rechecks before
        // Phase 2 runs.
        shared.hold_workers();
        control.kill_tree(p.cargo).expect("subtree");
        shared.set_generation("different start time");
        shared.release_workers();
        assert!(
            control.wait_for_escalations(WORKER_TIMEOUT),
            "changed-incarnation escalation worker should finish"
        );
        assert_eq!(
            shared.worker_identity_checks(),
            3,
            "first escalation worker should recheck every subtree member"
        );
        {
            let signals = shared.signals();
            assert_eq!(signals.len(), 3);
            assert!(signals.iter().all(|(_, graceful)| *graceful));
        }
        // This time identities stay unchanged: every subtree member receives
        // the hard follow-up after the grace period.
        control
            .kill_tree(p.cargo)
            .expect("same-incarnation subtree");
        assert!(
            control.wait_for_escalations(WORKER_TIMEOUT),
            "same-incarnation escalation worker should finish"
        );
        assert_eq!(
            shared.worker_identity_checks(),
            6,
            "second escalation worker should recheck every subtree member"
        );
        let signals = shared.signals();
        assert_eq!(signals.len(), 9);
        assert!(signals[3..6].iter().all(|(_, graceful)| *graceful));
        assert!(signals[6..].iter().all(|(_, graceful)| !*graceful));
    }

    #[test]
    fn escalation_wait_tolerates_scheduler_jitter_past_grace_window() {
        let shared = EscalationShared::new("original start time");
        let p = pids();
        let control = JobControl::new(
            p.root,
            Box::new(EscalationTable {
                shared: Arc::clone(&shared),
            }),
        );

        // Phase 1: delay worker past KILL_GRACE + 100ms before releasing.
        shared.hold_workers();
        let phase1_started = Instant::now();
        control.kill_tree(p.cargo).expect("subtree");
        shared.set_generation("different start time");
        shared.wait_past_grace_window(phase1_started);
        assert_eq!(shared.signals().len(), 3);
        shared.release_workers();
        assert!(
            control.wait_for_escalations(WORKER_TIMEOUT),
            "delayed phase 1 escalation worker should finish"
        );
        assert_eq!(shared.worker_identity_checks(), 3);
        assert_eq!(shared.signals().len(), 3);

        // Phase 2: delay worker past KILL_GRACE + 100ms; before release the
        // signal count is still 6 (the CI race state), and after release
        // wait_for_escalations observes all 9 signals.
        shared.hold_workers();
        let phase2_started = Instant::now();
        control
            .kill_tree(p.cargo)
            .expect("same-incarnation subtree");
        shared.wait_past_grace_window(phase2_started);
        assert_eq!(shared.signals().len(), 6);
        shared.release_workers();
        assert!(
            control.wait_for_escalations(WORKER_TIMEOUT),
            "delayed phase 2 escalation worker should finish"
        );
        assert_eq!(shared.worker_identity_checks(), 6);
        let signals = shared.signals();
        assert_eq!(signals.len(), 9);
        assert!(signals[3..6].iter().all(|(_, graceful)| *graceful));
        assert!(signals[6..].iter().all(|(_, graceful)| !*graceful));
    }
    #[test]
    fn reparented_job_members_keep_an_exited_root_anchor() {
        let p = pids();
        let members = vec![
            ProcNode::new(p.rustc_a, 1, "rustc"),
            ProcNode::new(p.rustc_b, p.rustc_a, "helper"),
        ];
        let anchored = anchor_job_members(members, p.root);
        let rows = build_tree(&anchored, p.root);
        assert_eq!(
            rows.iter()
                .map(|row| (row.pid, row.depth))
                .collect::<Vec<_>>(),
            vec![(p.root, 0), (p.rustc_a, 1), (p.rustc_b, 2)]
        );
        assert_eq!(rows[0].name, "exited job root");
        assert!(anchor_job_members(Vec::new(), p.root).is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn single_root_kill_keeps_descendants_visible_and_cancellable() {
        let mut source = spawn_process(&shell_command("sleep 30 & echo ready; wait")).unwrap();
        let control = source.control().unwrap();
        let populated = wait_for(|| control.refresh().len() == 2);
        if !populated {
            source.stop();
            panic!("contained child did not start");
        }
        let child = control
            .rows()
            .into_iter()
            .find(|row| row.pid != control.root_pid())
            .unwrap();
        let result = control.kill(control.root_pid());
        // Poll/reap the dead root without ending the surviving job.
        let mut ended = false;
        for _ in 0..3 {
            ended |= source.next_line(Duration::from_millis(50)) == NextLine::Ended;
        }
        let rows = control.refresh();
        source.stop();
        assert!(result.is_ok());
        assert!(!ended, "descendants keep the job monitor alive");
        assert!(rows.iter().any(|row| row.pid == child.pid));
        assert_eq!(rows[0].name, "exited job root");
        assert!(
            wait_for(|| control.refresh().is_empty()),
            "cancel removes orphaned members"
        );
    }
}
