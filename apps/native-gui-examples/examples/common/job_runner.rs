//! Backend-agnostic job runner & build dashboard core model, queue, and UI.
//!
//! Provides:
//! - Job model with typed status pills, elapsed timers, and log buffers.
//! - Runner queue with bounded concurrency limit.
//! - ANSI escape code parsing (`parse_ansi`, `ansi_to_text_runs`) and clean stripping (`strip_ansi`).
//! - Subprocess execution supporting both real processes and deterministic simulated scripts (seeded demo fixtures).
//! - Reusable UI layout definition for native and mock backends.

#![allow(dead_code)]

use native_gui::{
    Color, ContainerDirection, GuiResult, IconRole, MenuItemId, TaskToken, TextRun, TextStyle, Ui,
    UiProxy, WidgetId, WidgetKind,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Which stream an output line was produced on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamKind {
    Stdout,
    Stderr,
    System,
}

impl StreamKind {
    /// Short tag used when formatting log lines.
    pub fn tag(self) -> &'static str {
        match self {
            StreamKind::Stdout => "out",
            StreamKind::Stderr => "err",
            StreamKind::System => "sys",
        }
    }
}

/// One captured output line in a job's log buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Source stream.
    pub stream: StreamKind,
    /// Clean line text with ANSI escapes stripped.
    pub text: String,
    /// Original raw line with ANSI escape sequences preserved.
    pub raw: String,
    /// Elapsed duration from the job's start time when this line arrived.
    pub offset: Duration,
}

impl LogEntry {
    /// Creates a log entry, automatically stripping ANSI escapes for `text`.
    pub fn new(stream: StreamKind, raw: &str, offset: Duration) -> Self {
        let text = strip_ansi(raw);
        Self {
            stream,
            text,
            raw: raw.to_owned(),
            offset,
        }
    }

    /// Formats the log entry as `"[stream] text"`.
    pub fn formatted(&self) -> String {
        format!("[{}] {}", self.stream.tag(), self.text)
    }
}

/// Strips all ANSI CSI and OSC escape sequences from `input`.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if let Some(&next) = chars.peek() {
                if next == '[' {
                    chars.next(); // consume '['
                                  // CSI sequence ends on a byte in 0x40..=0x7E
                    for c in chars.by_ref() {
                        if (0x40..=0x7e).contains(&(c as u32)) {
                            break;
                        }
                    }
                } else if next == ']' {
                    chars.next(); // consume ']'
                                  // OSC sequence ends on BEL (0x07) or ST (ESC \)
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// A parsed span of text with associated ANSI styling attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsiSpan {
    pub text: String,
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

/// Converts an ANSI 256-color index to a RGB [`Color`].
pub fn ansi_256_to_color(code: u8) -> Color {
    match code {
        0 => Color::rgb(0, 0, 0),
        1 => Color::rgb(205, 49, 49),
        2 => Color::rgb(13, 188, 121),
        3 => Color::rgb(229, 229, 16),
        4 => Color::rgb(36, 114, 200),
        5 => Color::rgb(188, 63, 188),
        6 => Color::rgb(17, 168, 205),
        7 => Color::rgb(229, 229, 229),
        8 => Color::rgb(102, 102, 102),
        9 => Color::rgb(241, 76, 76),
        10 => Color::rgb(35, 209, 139),
        11 => Color::rgb(245, 245, 67),
        12 => Color::rgb(59, 142, 234),
        13 => Color::rgb(214, 112, 214),
        14 => Color::rgb(41, 184, 219),
        15 => Color::rgb(255, 255, 255),
        16..=231 => {
            let n = code - 16;
            let r_idx = n / 36;
            let g_idx = (n % 36) / 6;
            let b_idx = n % 6;
            let to_val = |idx| if idx == 0 { 0 } else { 55 + idx * 40 };
            Color::rgb(to_val(r_idx), to_val(g_idx), to_val(b_idx))
        }
        232..=255 => {
            let gray = 8 + (code - 232) * 10;
            Color::rgb(gray, gray, gray)
        }
    }
}

/// Parses text containing ANSI escape sequences into styled [`AnsiSpan`]s.
pub fn parse_ansi(input: &str) -> Vec<AnsiSpan> {
    let mut spans = Vec::new();
    let mut current_text = String::new();

    let mut fg: Option<Color> = None;
    let mut bg: Option<Color> = None;
    let mut bold = false;
    let mut dim = false;
    let mut italic = false;
    let mut underline = false;

    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next(); // consume '['
            let mut params_str = String::new();
            let mut final_char = 'm';
            for c in chars.by_ref() {
                if (0x40..=0x7e).contains(&(c as u32)) {
                    final_char = c;
                    break;
                }
                params_str.push(c);
            }

            if final_char == 'm' {
                // Flush text before style changes
                if !current_text.is_empty() {
                    spans.push(AnsiSpan {
                        text: std::mem::take(&mut current_text),
                        fg,
                        bg,
                        bold,
                        dim,
                        italic,
                        underline,
                    });
                }

                let params: Vec<u32> = if params_str.is_empty() {
                    vec![0]
                } else {
                    params_str
                        .split(';')
                        .filter_map(|s| s.parse::<u32>().ok())
                        .collect()
                };

                let mut idx = 0;
                while idx < params.len() {
                    let code = params[idx];
                    match code {
                        0 => {
                            fg = None;
                            bg = None;
                            bold = false;
                            dim = false;
                            italic = false;
                            underline = false;
                        }
                        1 => bold = true,
                        2 => dim = true,
                        3 => italic = true,
                        4 => underline = true,
                        22 => {
                            bold = false;
                            dim = false;
                        }
                        23 => italic = false,
                        24 => underline = false,
                        30 => fg = Some(Color::rgb(0, 0, 0)),
                        31 => fg = Some(Color::rgb(205, 49, 49)),
                        32 => fg = Some(Color::rgb(13, 188, 121)),
                        33 => fg = Some(Color::rgb(229, 229, 16)),
                        34 => fg = Some(Color::rgb(36, 114, 200)),
                        35 => fg = Some(Color::rgb(188, 63, 188)),
                        36 => fg = Some(Color::rgb(17, 168, 205)),
                        37 => fg = Some(Color::rgb(229, 229, 229)),
                        38 => {
                            if idx + 4 < params.len() && params[idx + 1] == 2 {
                                fg = Some(Color::rgb(
                                    params[idx + 2] as u8,
                                    params[idx + 3] as u8,
                                    params[idx + 4] as u8,
                                ));
                                idx += 4;
                            } else if idx + 2 < params.len() && params[idx + 1] == 5 {
                                fg = Some(ansi_256_to_color(params[idx + 2] as u8));
                                idx += 2;
                            }
                        }
                        39 => fg = None,
                        40 => bg = Some(Color::rgb(0, 0, 0)),
                        41 => bg = Some(Color::rgb(205, 49, 49)),
                        42 => bg = Some(Color::rgb(13, 188, 121)),
                        43 => bg = Some(Color::rgb(229, 229, 16)),
                        44 => bg = Some(Color::rgb(36, 114, 200)),
                        45 => bg = Some(Color::rgb(188, 63, 188)),
                        46 => bg = Some(Color::rgb(17, 168, 205)),
                        47 => bg = Some(Color::rgb(229, 229, 229)),
                        48 => {
                            if idx + 4 < params.len() && params[idx + 1] == 2 {
                                bg = Some(Color::rgb(
                                    params[idx + 2] as u8,
                                    params[idx + 3] as u8,
                                    params[idx + 4] as u8,
                                ));
                                idx += 4;
                            } else if idx + 2 < params.len() && params[idx + 1] == 5 {
                                bg = Some(ansi_256_to_color(params[idx + 2] as u8));
                                idx += 2;
                            }
                        }
                        49 => bg = None,
                        90 => fg = Some(Color::rgb(102, 102, 102)),
                        91 => fg = Some(Color::rgb(241, 76, 76)),
                        92 => fg = Some(Color::rgb(35, 209, 139)),
                        93 => fg = Some(Color::rgb(245, 245, 67)),
                        94 => fg = Some(Color::rgb(59, 142, 234)),
                        95 => fg = Some(Color::rgb(214, 112, 214)),
                        96 => fg = Some(Color::rgb(41, 184, 219)),
                        97 => fg = Some(Color::rgb(255, 255, 255)),
                        100 => bg = Some(Color::rgb(102, 102, 102)),
                        101 => bg = Some(Color::rgb(241, 76, 76)),
                        102 => bg = Some(Color::rgb(35, 209, 139)),
                        103 => bg = Some(Color::rgb(245, 245, 67)),
                        104 => bg = Some(Color::rgb(59, 142, 234)),
                        105 => bg = Some(Color::rgb(214, 112, 214)),
                        106 => bg = Some(Color::rgb(41, 184, 219)),
                        107 => bg = Some(Color::rgb(255, 255, 255)),
                        _ => {}
                    }
                    idx += 1;
                }
            }
        } else if ch == '\x1b' && chars.peek() == Some(&']') {
            chars.next();
            while let Some(c) = chars.next() {
                if c == '\x07' {
                    break;
                }
                if c == '\x1b' && chars.peek() == Some(&'\\') {
                    chars.next();
                    break;
                }
            }
        } else if ch == '\x1b' {
            chars.next();
        } else {
            current_text.push(ch);
        }
    }

    if !current_text.is_empty() {
        spans.push(AnsiSpan {
            text: current_text,
            fg,
            bg,
            bold,
            dim,
            italic,
            underline,
        });
    }

    spans
}

/// Converts an ANSI string into clean text plus styled [`TextRun`]s.
pub fn ansi_to_text_runs(input: &str) -> (String, Vec<TextRun>) {
    let spans = parse_ansi(input);
    let mut full_text = String::new();
    let mut runs = Vec::new();

    for span in spans {
        let start = full_text.len();
        full_text.push_str(&span.text);
        let end = full_text.len();

        if span.fg.is_some()
            || span.bg.is_some()
            || span.bold
            || span.dim
            || span.italic
            || span.underline
        {
            let mut style = TextStyle::new();
            style.bold = span.bold;
            style.dimmed = span.dim;
            style.italic = span.italic;
            style.underline = span.underline;
            style.monospace = true;
            style.fg_color = span.fg;
            style.bg_color = span.bg;
            runs.push(TextRun::new(start..end, style));
        }
    }

    (full_text, runs)
}

/// Formats a [`Duration`] as a readable elapsed timer string.
pub fn format_duration(d: Duration) -> String {
    let total_secs = d.as_secs_f64();
    if total_secs < 60.0 {
        format!("{:.1}s", total_secs)
    } else {
        let mins = (total_secs / 60.0).floor() as u64;
        let secs = total_secs % 60.0;
        format!("{}m {:04.1}s", mins, secs)
    }
}

/// Lifecycle status for a configured job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobStatus {
    /// Visual status pill string.
    pub fn pill(self) -> &'static str {
        match self {
            JobStatus::Pending => "[⏳ PENDING]",
            JobStatus::Running => "[▶ RUNNING]",
            JobStatus::Succeeded => "[✔ PASS]",
            JobStatus::Failed => "[✖ FAIL]",
            JobStatus::Cancelled => "[⊘ CANCEL]",
        }
    }

    /// Whether this job has reached a terminal outcome.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            JobStatus::Succeeded | JobStatus::Failed | JobStatus::Cancelled
        )
    }

    /// Whether this job is currently running.
    pub fn is_running(self) -> bool {
        matches!(self, JobStatus::Running)
    }

    /// Whether this job is queued pending execution.
    pub fn is_pending(self) -> bool {
        matches!(self, JobStatus::Pending)
    }
}

/// Unique numerical identifier for a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub usize);

/// Configured job specification and execution state.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: JobId,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub is_simulated: bool,
    simulation_override: Option<bool>,
    pub status: JobStatus,
    pub start_time: Option<Instant>,
    pub duration: Duration,
    pub exit_code: Option<i32>,
    pub log_buffer: Vec<LogEntry>,
    pub max_log_lines: usize,
}

impl Job {
    /// Creates a new job with `Pending` status.
    pub fn new(id: JobId, name: &str, command: &str, args: &[&str]) -> Self {
        Self {
            id,
            name: name.to_owned(),
            command: command.to_owned(),
            args: args.iter().map(|s| s.to_string()).collect(),
            is_simulated: false,
            simulation_override: None,
            status: JobStatus::Pending,
            start_time: None,
            duration: Duration::ZERO,
            exit_code: None,
            log_buffer: Vec::new(),
            max_log_lines: 1000,
        }
    }

    /// Creates a seeded simulated demo job with canned execution output.
    pub fn new_simulated(id: JobId, name: &str, command: &str, args: &[&str]) -> Self {
        let mut job = Self::new(id, name, command, args);
        job.is_simulated = true;
        job.simulation_override = Some(true);
        job
    }

    /// Current elapsed execution duration. Freezes once the job reaches a terminal state.
    pub fn elapsed(&self) -> Duration {
        match self.status {
            JobStatus::Pending => Duration::ZERO,
            JobStatus::Running => self.start_time.map_or(Duration::ZERO, |t| t.elapsed()),
            JobStatus::Succeeded | JobStatus::Failed | JobStatus::Cancelled => self.duration,
        }
    }

    /// Formatted elapsed timer string.
    pub fn formatted_elapsed(&self) -> String {
        format_duration(self.elapsed())
    }

    /// Table row representation for display in `DataList`.
    pub fn display_row(&self) -> String {
        let cmd_display = if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.args.join(" "))
        };
        let tag = if self.is_simulated {
            " [simulated]"
        } else {
            ""
        };
        let name_col = format!("{}{}", self.name, tag);
        format!(
            "#{:<2} {:<26} {:<10} {:>5}  {}",
            self.id.0,
            name_col,
            self.status.pill(),
            self.formatted_elapsed(),
            cmd_display
        )
    }

    /// Appends a line to the job's log buffer.
    pub fn append_log(&mut self, stream: StreamKind, raw: &str) {
        let offset = self.elapsed();
        let entry = LogEntry::new(stream, raw, offset);
        self.log_buffer.push(entry);
        if self.log_buffer.len() > self.max_log_lines {
            let overflow = self.log_buffer.len() - self.max_log_lines;
            self.log_buffer.drain(0..overflow);
        }
    }

    /// Formatted text of all accumulated log lines.
    pub fn full_log_text(&self) -> String {
        if self.log_buffer.is_empty() {
            return String::new();
        }
        let body = self
            .log_buffer
            .iter()
            .map(|e| e.formatted())
            .collect::<Vec<_>>()
            .join("\n");
        if self.is_simulated {
            format!("[simulated] demo execution (canned fixtures; not a real command run)\n{body}")
        } else {
            body
        }
    }

    /// Resets the job to `Pending` state, clearing logs and timers.
    pub fn reset(&mut self) {
        self.status = JobStatus::Pending;
        self.start_time = None;
        self.duration = Duration::ZERO;
        self.exit_code = None;
        self.log_buffer.clear();
    }
}

/// One step in a scripted/simulated run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptStep {
    pub delay: Duration,
    pub stream: StreamKind,
    pub line: String,
}

impl ScriptStep {
    pub fn new(delay_ms: u64, stream: StreamKind, line: &str) -> Self {
        Self {
            delay: Duration::from_millis(delay_ms),
            stream,
            line: line.to_owned(),
        }
    }
}

/// Messages emitted from background workers to the runner coordinator.
#[derive(Debug, Clone)]
pub enum JobMessage {
    Started {
        job_id: JobId,
    },
    Output {
        job_id: JobId,
        stream: StreamKind,
        line: String,
    },
    Completed {
        job_id: JobId,
        exit_code: i32,
        duration: Duration,
    },
    Failed {
        job_id: JobId,
        error: String,
        duration: Duration,
    },
    Cancelled {
        job_id: JobId,
        duration: Duration,
    },
}

/// Handle to an active worker thread.
pub struct WorkerHandle {
    pub job_id: JobId,
    pub cancel_flag: Arc<AtomicBool>,
    pub join_handle: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    /// Requests cancellation for this worker.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    /// Joins the worker thread.
    pub fn join(mut self) {
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

/// Spawns a real subprocess job with piped output.
pub fn spawn_real_job(
    job_id: JobId,
    command: String,
    args: Vec<String>,
    sender: Sender<JobMessage>,
    cancel_flag: Arc<AtomicBool>,
    proxy: Option<(UiProxy, TaskToken)>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let start = Instant::now();
        let _ = sender.send(JobMessage::Started { job_id });
        if let Some((ref p, ref t)) = proxy {
            let _ = p.progress(t, 0.0);
        }

        let child_res = Command::new(&command)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        let mut child: Child = match child_res {
            Ok(c) => c,
            Err(err) => {
                let _ = sender.send(JobMessage::Failed {
                    job_id,
                    error: err.to_string(),
                    duration: start.elapsed(),
                });
                if let Some((ref p, ref t)) = proxy {
                    let _ = p.fail(t, err.to_string());
                }
                return;
            }
        };

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let (stream_tx, stream_rx) = mpsc::channel::<(StreamKind, String)>();

        let mut reader_handles = Vec::new();
        if let Some(out) = stdout {
            let tx = stream_tx.clone();
            reader_handles.push(thread::spawn(move || {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    if tx.send((StreamKind::Stdout, line)).is_err() {
                        break;
                    }
                }
            }));
        }
        if let Some(err) = stderr {
            let tx = stream_tx.clone();
            reader_handles.push(thread::spawn(move || {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    if tx.send((StreamKind::Stderr, line)).is_err() {
                        break;
                    }
                }
            }));
        }
        drop(stream_tx);

        let mut was_cancelled = false;
        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                was_cancelled = true;
                let _ = child.kill();
                break;
            }

            match stream_rx.recv_timeout(Duration::from_millis(30)) {
                Ok((stream, line)) => {
                    let _ = sender.send(JobMessage::Output {
                        job_id,
                        stream,
                        line,
                    });
                    if let Some((ref p, ref t)) = proxy {
                        let _ = p.progress(t, 0.0);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Check child status
                    if let Ok(Some(_)) = child.try_wait() {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    break;
                }
            }
        }

        // Drain any remaining output
        while let Ok((stream, line)) = stream_rx.try_recv() {
            let _ = sender.send(JobMessage::Output {
                job_id,
                stream,
                line,
            });
        }

        for h in reader_handles {
            let _ = h.join();
        }

        let exit_code = child.wait().ok().and_then(|s| s.code()).unwrap_or(0);
        let duration = start.elapsed();

        if was_cancelled {
            let _ = sender.send(JobMessage::Cancelled { job_id, duration });
        } else {
            let _ = sender.send(JobMessage::Completed {
                job_id,
                exit_code,
                duration,
            });
        }
        if let Some((ref p, ref t)) = proxy {
            let _ = p.finish(t);
        }
    })
}

/// Spawns a deterministic simulated job replaying scripted steps.
pub fn spawn_simulated_job(
    job_id: JobId,
    steps: Vec<ScriptStep>,
    final_exit_code: i32,
    sender: Sender<JobMessage>,
    cancel_flag: Arc<AtomicBool>,
    proxy: Option<(UiProxy, TaskToken)>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let start = Instant::now();
        let _ = sender.send(JobMessage::Started { job_id });
        if let Some((ref p, ref t)) = proxy {
            let _ = p.progress(t, 0.0);
        }

        for step in steps {
            if cancel_flag.load(Ordering::SeqCst) {
                let duration = start.elapsed();
                let _ = sender.send(JobMessage::Cancelled { job_id, duration });
                if let Some((ref p, ref t)) = proxy {
                    let _ = p.finish(t);
                }
                return;
            }

            if step.delay > Duration::ZERO {
                let chunks = (step.delay.as_millis() / 15).max(1);
                let chunk_dur = Duration::from_millis(15);
                for _ in 0..chunks {
                    if cancel_flag.load(Ordering::SeqCst) {
                        let duration = start.elapsed();
                        let _ = sender.send(JobMessage::Cancelled { job_id, duration });
                        if let Some((ref p, ref t)) = proxy {
                            let _ = p.finish(t);
                        }
                        return;
                    }
                    thread::sleep(chunk_dur);
                }
            }

            let _ = sender.send(JobMessage::Output {
                job_id,
                stream: step.stream,
                line: step.line,
            });
            if let Some((ref p, ref t)) = proxy {
                let _ = p.progress(t, 0.0);
            }
        }

        let duration = start.elapsed();
        let _ = sender.send(JobMessage::Completed {
            job_id,
            exit_code: final_exit_code,
            duration,
        });
        if let Some((ref p, ref t)) = proxy {
            let _ = p.finish(t);
        }
    })
}

/// Runner queue coordinating jobs with bounded concurrency.
pub struct JobRunner {
    pub jobs: Vec<Job>,
    pub concurrency_limit: usize,
    pub selected_index: usize,
    pub is_running: bool,
    sender: Sender<JobMessage>,
    receiver: Receiver<JobMessage>,
    workers: HashMap<JobId, WorkerHandle>,
    last_started: Option<JobId>,
    simulated_scripts: HashMap<JobId, (Vec<ScriptStep>, i32)>,
    use_simulated: bool,
}

impl JobRunner {
    /// Creates a new job runner with a bounded concurrency limit.
    pub fn new(jobs: Vec<Job>, concurrency_limit: usize) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            jobs,
            concurrency_limit: concurrency_limit.clamp(1, 16),
            selected_index: 0,
            is_running: false,
            sender,
            receiver,
            workers: HashMap::new(),
            last_started: None,
            simulated_scripts: HashMap::new(),
            use_simulated: false,
        }
    }

    /// Sets whether to use simulated execution for all jobs.
    pub fn set_use_simulated(&mut self, simulated: bool) {
        self.use_simulated = simulated;
    }

    /// Sets a scripted execution sequence for a specific job.
    pub fn set_script(&mut self, job_id: JobId, steps: Vec<ScriptStep>, exit_code: i32) {
        self.simulated_scripts.insert(job_id, (steps, exit_code));
    }

    /// Updates the concurrency limit (clamped to 1..=16).
    pub fn set_concurrency_limit(&mut self, limit: usize) {
        self.concurrency_limit = limit.clamp(1, 16);
    }

    /// Currently selected job, if any.
    pub fn selected_job(&self) -> Option<&Job> {
        self.jobs.get(self.selected_index)
    }

    /// Currently selected job mutably, if any.
    pub fn selected_job_mut(&mut self) -> Option<&mut Job> {
        self.jobs.get_mut(self.selected_index)
    }

    /// Selects a job by its index in the jobs list.
    pub fn select(&mut self, index: usize) {
        if index < self.jobs.len() {
            self.selected_index = index;
        }
    }

    /// Finds a job by its [`JobId`].
    pub fn find_job(&self, id: JobId) -> Option<&Job> {
        self.jobs.iter().find(|j| j.id == id)
    }

    /// Finds a job mutably by its [`JobId`].
    pub fn find_job_mut(&mut self, id: JobId) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    /// Adds a configured job and selects it for editing.
    pub fn add_job(
        &mut self,
        name: &str,
        command: &str,
        args: &str,
    ) -> Result<JobId, &'static str> {
        if self.is_running || self.active_count() > 0 {
            return Err("Wait for running jobs to stop before changing the job list");
        }

        let (name, command, args) = validate_job_config(name, command, args)?;
        let next_id = self
            .jobs
            .iter()
            .map(|job| job.id.0)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("No job identifiers remain")?;
        let mut job = Job::new(JobId(next_id), &name, &command, &[]);
        job.args = args;
        job.is_simulated = false;
        job.simulation_override = Some(false);
        self.jobs.push(job);
        self.selected_index = self.jobs.len() - 1;
        Ok(JobId(next_id))
    }

    /// Replaces the selected job configuration and resets its previous run state.
    pub fn update_selected_job(
        &mut self,
        name: &str,
        command: &str,
        args: &str,
    ) -> Result<(), &'static str> {
        if self.is_running || self.active_count() > 0 {
            return Err("Wait for running jobs to stop before editing a job");
        }

        let (name, command, args) = validate_job_config(name, command, args)?;
        let job = self
            .selected_job_mut()
            .ok_or("Select a job before saving its configuration")?;
        if job.status == JobStatus::Running {
            return Err("A running job cannot be edited");
        }

        job.reset();
        job.name = name;
        job.command = command;
        job.args = args;
        job.is_simulated = false;
        job.simulation_override = Some(false);
        Ok(())
    }

    /// Starts all pending jobs subject to the bounded concurrency limit.
    pub fn start_all(&mut self, proxy: Option<UiProxy>) {
        self.is_running = true;
        self.schedule_pending(proxy);
    }

    pub fn rerun_last(&mut self, proxy: Option<UiProxy>) -> Result<(), &'static str> {
        if self.active_count() > 0 || self.pending_count() > 0 {
            return Err("Finish or clear queued jobs before rerunning");
        }
        let id = self.last_started.ok_or("No job has been started yet")?;
        self.find_job_mut(id)
            .ok_or("Last job no longer exists")?
            .reset();
        self.start_all(proxy);
        Ok(())
    }

    /// Cancels all running jobs and sets pending jobs to Cancelled.
    pub fn stop_all(&mut self) {
        for worker in self.workers.values() {
            worker.cancel();
        }
        for job in &mut self.jobs {
            if job.status == JobStatus::Pending || job.status == JobStatus::Running {
                job.status = JobStatus::Cancelled;
                job.duration = job.elapsed();
            }
        }
        self.is_running = false;
    }

    /// Resets all jobs to `Pending` and clears all logs.
    pub fn reset_all(&mut self) {
        self.stop_all();
        for job in &mut self.jobs {
            job.reset();
        }
    }

    /// Spawns pending jobs while active workers are below `concurrency_limit`.
    pub fn schedule_pending(&mut self, proxy: Option<UiProxy>) {
        if !self.is_running {
            return;
        }

        while self.workers.len() < self.concurrency_limit {
            let next_pending = self
                .jobs
                .iter_mut()
                .find(|j| j.status == JobStatus::Pending);

            let Some(job) = next_pending else {
                break;
            };

            let id = job.id;
            job.status = JobStatus::Running;
            job.start_time = Some(Instant::now());
            let use_simulated = job.simulation_override.unwrap_or(
                job.is_simulated || self.use_simulated || self.simulated_scripts.contains_key(&id),
            );

            let cancel_flag = Arc::new(AtomicBool::new(false));
            let token_opt = proxy.as_ref().map(|p| (p.clone(), p.start_task()));

            let join_handle = if use_simulated {
                let (steps, code) = self.simulated_scripts.get(&id).cloned().unwrap_or_else(|| {
                    (
                        vec![
                            ScriptStep::new(20, StreamKind::Stdout, "Simulated run start"),
                            ScriptStep::new(30, StreamKind::Stdout, "Working..."),
                            ScriptStep::new(20, StreamKind::Stdout, "Done."),
                        ],
                        0,
                    )
                });
                spawn_simulated_job(
                    id,
                    steps,
                    code,
                    self.sender.clone(),
                    Arc::clone(&cancel_flag),
                    token_opt,
                )
            } else {
                spawn_real_job(
                    id,
                    job.command.clone(),
                    job.args.clone(),
                    self.sender.clone(),
                    Arc::clone(&cancel_flag),
                    token_opt,
                )
            };

            self.last_started = Some(id);
            self.workers.insert(
                id,
                WorkerHandle {
                    job_id: id,
                    cancel_flag,
                    join_handle: Some(join_handle),
                },
            );
        }

        if self.workers.is_empty() && self.pending_count() == 0 {
            self.is_running = false;
        }
    }

    /// Drains all pending messages from background workers and applies them.
    pub fn drain_messages(&mut self, proxy: Option<UiProxy>) {
        let mut completed_any = false;
        while let Ok(msg) = self.receiver.try_recv() {
            match msg {
                JobMessage::Started { job_id } => {
                    if let Some(job) = self.find_job_mut(job_id) {
                        job.status = JobStatus::Running;
                        if job.start_time.is_none() {
                            job.start_time = Some(Instant::now());
                        }
                    }
                }
                JobMessage::Output {
                    job_id,
                    stream,
                    line,
                } => {
                    if let Some(job) = self.find_job_mut(job_id) {
                        job.append_log(stream, &line);
                    }
                }
                JobMessage::Completed {
                    job_id,
                    exit_code,
                    duration,
                } => {
                    if let Some(worker) = self.workers.remove(&job_id) {
                        worker.join();
                    }
                    if let Some(job) = self.find_job_mut(job_id) {
                        job.status = if exit_code == 0 {
                            JobStatus::Succeeded
                        } else {
                            JobStatus::Failed
                        };
                        job.duration = duration;
                        job.exit_code = Some(exit_code);
                    }
                    completed_any = true;
                }
                JobMessage::Failed {
                    job_id,
                    error,
                    duration,
                } => {
                    if let Some(worker) = self.workers.remove(&job_id) {
                        worker.join();
                    }
                    if let Some(job) = self.find_job_mut(job_id) {
                        job.status = JobStatus::Failed;
                        job.duration = duration;
                        job.append_log(StreamKind::System, &format!("Spawn failed: {error}"));
                    }
                    completed_any = true;
                }
                JobMessage::Cancelled { job_id, duration } => {
                    if let Some(worker) = self.workers.remove(&job_id) {
                        worker.join();
                    }
                    if let Some(job) = self.find_job_mut(job_id) {
                        job.status = JobStatus::Cancelled;
                        job.duration = duration;
                    }
                    completed_any = true;
                }
            }
        }

        if completed_any && self.is_running {
            self.schedule_pending(proxy);
        }
    }

    /// Number of currently running jobs.
    pub fn active_count(&self) -> usize {
        self.workers.len()
    }

    /// Number of pending jobs.
    pub fn pending_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.status.is_pending()).count()
    }

    /// Number of succeeded jobs.
    pub fn succeeded_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.status == JobStatus::Succeeded)
            .count()
    }

    /// Number of failed jobs.
    pub fn failed_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.status == JobStatus::Failed)
            .count()
    }

    /// Number of cancelled jobs.
    pub fn cancelled_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| j.status == JobStatus::Cancelled)
            .count()
    }

    /// Summary stats text.
    pub fn summary_text(&self) -> String {
        format!(
            "Total: {} | Active: {}/{} | Done: {} | Failed: {} | Pending: {}",
            self.jobs.len(),
            self.active_count(),
            self.concurrency_limit,
            self.succeeded_count(),
            self.failed_count(),
            self.pending_count()
        )
    }

    /// Table rows for all jobs formatted for `DataList`.
    pub fn display_rows(&self) -> Vec<String> {
        self.jobs.iter().map(|j| j.display_row()).collect()
    }
}

/// Default set of demo jobs for the dashboard (seeded simulated fixtures).
pub fn default_demo_jobs() -> Vec<Job> {
    vec![
        Job::new_simulated(JobId(1), "cargo-check", "cargo", &["check", "--lib"]),
        Job::new_simulated(
            JobId(2),
            "cargo-test",
            "cargo",
            &["test", "--lib", "--", "widget"],
        ),
        Job::new_simulated(JobId(3), "clippy-lint", "cargo", &["clippy", "--lib"]),
        Job::new_simulated(JobId(4), "code-format", "cargo", &["fmt", "--", "--check"]),
        Job::new_simulated(JobId(5), "doc-build", "cargo", &["doc", "--no-deps"]),
        Job::new_simulated(
            JobId(6),
            "backlog-check",
            "python3",
            &["scripts/check_backlog.py"],
        ),
    ]
}

/// Simulated demo scripts with rich ANSI color sequences.
pub fn default_simulated_scripts() -> HashMap<JobId, (Vec<ScriptStep>, i32)> {
    let mut map = HashMap::new();
    map.insert(
        JobId(1),
        (
            vec![
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[32m    Checking\x1b[0m Native GUI v1.0.0 (/home/chris/native-gui)",
                ),
                ScriptStep::new(
                    30,
                    StreamKind::Stdout,
                    "\x1b[32m    Finished\x1b[0m `dev` profile [unoptimized + debuginfo] in 0.35s",
                ),
            ],
            0,
        ),
    );
    map.insert(
        JobId(2),
        (
            vec![
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[1;34m    Running\x1b[0m unittests src/lib.rs",
                ),
                ScriptStep::new(
                    25,
                    StreamKind::Stdout,
                    "test widgets::tests::abstractable_widget_types ... \x1b[32mok\x1b[0m",
                ),
                ScriptStep::new(
                    25,
                    StreamKind::Stdout,
                    "test widgets::tests::rich_text_runs_and_style ... \x1b[32mok\x1b[0m",
                ),
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[32mtest result: ok\x1b[0m. 2 passed; 0 failed; finished in 0.04s",
                ),
            ],
            0,
        ),
    );
    map.insert(
        JobId(3),
        (
            vec![
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[32m    Checking\x1b[0m clippy checks",
                ),
                ScriptStep::new(
                    30,
                    StreamKind::Stderr,
                    "\x1b[33mwarning\x1b[0m: item `unused_var` is never read",
                ),
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[32m    Finished\x1b[0m clippy passed with 1 warning",
                ),
            ],
            0,
        ),
    );
    map.insert(
        JobId(4),
        (
            vec![
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[32m    Checking\x1b[0m formatting conventions",
                ),
                ScriptStep::new(
                    20,
                    StreamKind::Stdout,
                    "\x1b[32m    Formatting\x1b[0m 100% clean",
                ),
            ],
            0,
        ),
    );
    map.insert(
        JobId(5),
        (
            vec![
                ScriptStep::new(
                    25,
                    StreamKind::Stdout,
                    "\x1b[32m Documenting\x1b[0m Native GUI v1.0.0",
                ),
                ScriptStep::new(
                    30,
                    StreamKind::Stdout,
                    "\x1b[32m    Finished\x1b[0m dev [unoptimized] target(s) in 0.62s",
                ),
            ],
            0,
        ),
    );
    map.insert(
        JobId(6),
        (
            vec![ScriptStep::new(
                20,
                StreamKind::Stdout,
                "backlog hygiene: 200 rows checked, \x1b[32m0 issue(s)\x1b[0m, 0 warning(s)",
            )],
            0,
        ),
    );
    map
}

fn validate_job_config(
    name: &str,
    command: &str,
    args: &str,
) -> Result<(String, String, Vec<String>), &'static str> {
    let name = name.trim();
    let command = command.trim();
    if name.is_empty() {
        return Err("Enter a job name");
    }
    if command.is_empty() {
        return Err("Enter a command or executable");
    }
    Ok((
        name.to_owned(),
        command.to_owned(),
        args.split_whitespace().map(str::to_owned).collect(),
    ))
}

/// Menu item IDs for the job runner view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobRunnerMenuIds {
    pub mi_new_job: MenuItemId,
    pub mi_add_job: MenuItemId,
    pub mi_save_job: MenuItemId,
    pub mi_exit: MenuItemId,
    pub mi_run: MenuItemId,
    pub mi_stop: MenuItemId,
    pub mi_clear: MenuItemId,
    pub mi_about: MenuItemId,
}

/// Minimum status-bar width that fits every job summary line (B-1403, B-1454).
const STATUS_MIN_WIDTH: i32 = 620;

/// Button and toolbar row height that satisfies GTK4 Adwaita `GtkButton` natural
/// height (~34 px) without clipping bottom borders or overflowing 1040x680 (B-1721).
const TOOLBAR_BUTTON_HEIGHT: i32 = 34;

/// Widget IDs for the job runner view.
#[derive(Debug, Clone, Copy)]
pub struct JobRunnerWidgetIds {
    pub window: WidgetId,
    pub title_label: WidgetId,
    pub stats_label: WidgetId,
    pub run_btn: WidgetId,
    pub copy_log_btn: WidgetId,
    pub save_log_btn: WidgetId,
    pub rerun_btn: WidgetId,
    pub stop_btn: WidgetId,
    pub clear_btn: WidgetId,
    pub dec_concurrency_btn: WidgetId,
    pub concurrency_label: WidgetId,
    pub inc_concurrency_btn: WidgetId,
    pub jobs_header_label: WidgetId,
    pub job_name_input: WidgetId,
    pub job_command_input: WidgetId,
    pub job_args_input: WidgetId,
    pub new_job_btn: WidgetId,
    pub add_job_btn: WidgetId,
    pub save_job_btn: WidgetId,
    pub jobs_list: WidgetId,
    pub log_header_label: WidgetId,
    pub selected_status_label: WidgetId,
    pub log_text_area: WidgetId,
    pub status_label: WidgetId,
    pub menu: JobRunnerMenuIds,
}

/// Builds the dashboard UI layout on any [`Backend`].
pub fn build_job_runner_ui<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    runner: &JobRunner,
) -> GuiResult<JobRunnerWidgetIds> {
    let window = ui.create(WidgetKind::Window, Some("Job Runner & Build Dashboard"))?;
    ui.set_size(window, 1040, 680)?;

    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_container_padding(root, 12)?;
    ui.set_container_gap(root, 8)?;
    ui.set_flex_grow(root, 1.0)?;
    ui.attach(window, root)?;

    // Header row
    let header_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(header_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(header_row, 12)?;
    ui.attach(root, header_row)?;

    let title_label = ui.create(
        WidgetKind::Label,
        Some("native-gui Job Runner & Build Dashboard"),
    )?;
    ui.attach(header_row, title_label)?;
    ui.set_size(title_label, 280, 24)?;

    let stats_label = ui.create(WidgetKind::Label, Some(&runner.summary_text()))?;
    ui.attach(header_row, stats_label)?;
    ui.set_flex_grow(stats_label, 1.0)?;

    let log_actions = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(log_actions, ContainerDirection::Horizontal)?;
    ui.set_container_gap(log_actions, 8)?;
    ui.attach(root, log_actions)?;
    let copy_log_btn = ui.create(WidgetKind::Button, Some("Copy selected log"))?;
    ui.set_size(copy_log_btn, 155, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(copy_log_btn, Some(IconRole::Copy))?;
    ui.attach(log_actions, copy_log_btn)?;
    let save_log_btn = ui.create(WidgetKind::FileChooserDialog, Some("Save selected log"))?;
    ui.set_size(save_log_btn, 155, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_file_chooser_mode(save_log_btn, native_gui::FileChooserMode::SaveFile)?;
    ui.set_icon(save_log_btn, Some(IconRole::Save))?;
    ui.attach(log_actions, save_log_btn)?;
    let rerun_btn = ui.create(WidgetKind::Button, Some("Rerun last job"))?;
    ui.set_size(rerun_btn, 135, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(rerun_btn, Some(IconRole::Refresh))?;
    ui.attach(log_actions, rerun_btn)?;

    // Toolbar row
    let toolbar_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(toolbar_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(toolbar_row, 8)?;
    ui.attach(root, toolbar_row)?;

    let run_btn = ui.create(WidgetKind::Button, Some("Run All"))?;
    ui.attach(toolbar_row, run_btn)?;
    ui.set_size(run_btn, 100, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(run_btn, Some(IconRole::Play))?;

    let stop_btn = ui.create(WidgetKind::Button, Some("Stop All"))?;
    ui.attach(toolbar_row, stop_btn)?;
    ui.set_size(stop_btn, 100, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(stop_btn, Some(IconRole::Stop))?;

    let clear_btn = ui.create(WidgetKind::Button, Some("Clear / Reset"))?;
    ui.attach(toolbar_row, clear_btn)?;
    ui.set_size(clear_btn, 145, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(clear_btn, Some(IconRole::Delete))?;

    let conc_text = format!("Concurrency: {}", runner.concurrency_limit);
    let concurrency_label = ui.create(WidgetKind::Label, Some(&conc_text))?;
    ui.attach(toolbar_row, concurrency_label)?;
    ui.set_size(concurrency_label, 130, TOOLBAR_BUTTON_HEIGHT)?;

    let dec_concurrency_btn = ui.create(WidgetKind::Button, Some("[-]"))?;
    ui.attach(toolbar_row, dec_concurrency_btn)?;
    ui.set_size(dec_concurrency_btn, 36, TOOLBAR_BUTTON_HEIGHT)?;

    let inc_concurrency_btn = ui.create(WidgetKind::Button, Some("[+]"))?;
    ui.attach(toolbar_row, inc_concurrency_btn)?;
    ui.set_size(inc_concurrency_btn, 36, TOOLBAR_BUTTON_HEIGHT)?;

    // Split layout (Left: Jobs List, Right: Log Output)
    let split_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(split_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(split_row, 12)?;
    ui.set_flex_grow(split_row, 1.0)?;
    ui.attach(root, split_row)?;

    // Left Column
    let left_col = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(left_col, ContainerDirection::Vertical)?;
    ui.set_container_gap(left_col, 4)?;
    ui.set_flex_grow(left_col, 1.0)?;
    ui.attach(split_row, left_col)?;

    let jobs_header_label = ui.create(WidgetKind::Label, Some("Configured Jobs:"))?;
    ui.attach(left_col, jobs_header_label)?;
    ui.set_size(jobs_header_label, 200, 20)?;

    let selected_job = runner.selected_job();
    let name_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(name_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(name_row, 6)?;
    ui.attach(left_col, name_row)?;
    let name_label = ui.create(WidgetKind::Label, Some("Name:"))?;
    ui.attach(name_row, name_label)?;
    ui.set_size(name_label, 74, 26)?;
    let job_name_input = ui.create(
        WidgetKind::TextInput,
        selected_job.map(|job| job.name.as_str()),
    )?;
    ui.attach(name_row, job_name_input)?;
    ui.set_flex_grow(job_name_input, 1.0)?;

    let command_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(command_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(command_row, 6)?;
    ui.attach(left_col, command_row)?;
    let command_label = ui.create(WidgetKind::Label, Some("Command:"))?;
    ui.attach(command_row, command_label)?;
    ui.set_size(command_label, 74, 26)?;
    let job_command_input = ui.create(
        WidgetKind::TextInput,
        selected_job.map(|job| job.command.as_str()),
    )?;
    ui.attach(command_row, job_command_input)?;
    ui.set_flex_grow(job_command_input, 1.0)?;

    let args_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(args_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(args_row, 6)?;
    ui.attach(left_col, args_row)?;
    let args_label = ui.create(WidgetKind::Label, Some("Args:"))?;
    ui.attach(args_row, args_label)?;
    ui.set_size(args_label, 74, 26)?;
    ui.set_tooltip(args_label, "Space-separated arguments")?;
    let args_text = selected_job.map_or_else(String::new, |job| job.args.join(" "));
    let job_args_input = ui.create(WidgetKind::TextInput, Some(&args_text))?;
    ui.attach(args_row, job_args_input)?;
    ui.set_flex_grow(job_args_input, 1.0)?;
    ui.set_placeholder_text(job_args_input, "space-separated arguments")?;

    let editor_buttons = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(editor_buttons, ContainerDirection::Horizontal)?;
    ui.set_container_gap(editor_buttons, 6)?;
    ui.attach(left_col, editor_buttons)?;
    let new_job_btn = ui.create(WidgetKind::Button, Some("New"))?;
    ui.set_min_size(new_job_btn, 0, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(new_job_btn, Some(IconRole::New))?;
    ui.attach(editor_buttons, new_job_btn)?;
    let add_job_btn = ui.create(WidgetKind::Button, Some("Add Job"))?;
    ui.set_min_size(add_job_btn, 0, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(add_job_btn, Some(IconRole::New))?;
    ui.attach(editor_buttons, add_job_btn)?;
    let save_job_btn = ui.create(WidgetKind::Button, Some("Save Changes"))?;
    ui.set_min_size(save_job_btn, 0, TOOLBAR_BUTTON_HEIGHT)?;
    ui.set_icon(save_job_btn, Some(IconRole::Save))?;
    ui.attach(editor_buttons, save_job_btn)?;

    let jobs_list = ui.create(WidgetKind::DataList, None)?;
    ui.set_accessible_name(jobs_list, "Jobs")?;
    ui.attach(left_col, jobs_list)?;
    ui.set_min_size(jobs_list, 420, 300)?;
    ui.set_flex_grow(jobs_list, 1.0)?;
    ui.set_data_list_items(jobs_list, &runner.display_rows())?;

    // Right Column
    let right_col = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(right_col, ContainerDirection::Vertical)?;
    ui.set_container_gap(right_col, 4)?;
    ui.set_flex_grow(right_col, 1.0)?;
    ui.attach(split_row, right_col)?;

    let log_header_label = ui.create(WidgetKind::Label, Some("Log Output:"))?;
    ui.attach(right_col, log_header_label)?;
    ui.set_size(log_header_label, 300, 20)?;

    let selected_status_label = ui.create(
        WidgetKind::Label,
        Some("Status: [⏳ PENDING] | Elapsed: 0.0s | Exit: - | Mode: Demo"),
    )?;
    ui.attach(right_col, selected_status_label)?;
    ui.set_min_size(selected_status_label, 0, 24)?;
    ui.set_flex_grow(selected_status_label, 1.0)?;
    let _ = ui.set_label_wrap(selected_status_label, native_gui::LabelWrap::Word);

    let log_text_area = ui.create(WidgetKind::TextArea, Some(""))?;
    ui.attach(right_col, log_text_area)?;
    ui.set_min_size(log_text_area, 380, 370)?;
    ui.set_flex_grow(log_text_area, 1.0)?;

    // Bottom Status Bar
    let initial_status = if runner.jobs.iter().any(|j| j.is_simulated) {
        "Ready. Seeded jobs are simulated; add a job to run a real command."
    } else {
        "Ready."
    };
    let status_label = ui.create(WidgetKind::Label, Some(initial_status))?;
    ui.attach(root, status_label)?;
    // Wide enough for the longest summary ("Running N active jobs (N
    // pending)..." / "Completed: N succeeded, N failed."): a lane that sizes
    // the label from its first text ("Ready.") truncated the completed
    // summary to "Completed: 2 succeeded, 1" (B-1403).
    ui.set_min_size(status_label, STATUS_MIN_WIDTH, 22)?;

    let menu_bar = ui.create_menu()?;
    let file = ui.add_submenu(menu_bar, "File")?;
    let mi_new_job = ui.add_menu_item_with_shortcut(file, "New Job", Some("Ctrl+N"))?;
    let mi_add_job = ui.add_menu_item(file, "Add Job")?;
    let mi_save_job = ui.add_menu_item_with_shortcut(file, "Save Changes", Some("Ctrl+S"))?;
    let mi_exit = ui.add_menu_item_with_shortcut(file, "Exit", Some("Ctrl+Q"))?;
    let run = ui.add_submenu(menu_bar, "Run")?;
    let mi_run = ui.add_menu_item_with_shortcut(run, "Run All", Some("F5"))?;
    let mi_stop = ui.add_menu_item_with_shortcut(run, "Stop All", Some("Esc"))?;
    let mi_clear = ui.add_menu_item(run, "Clear / Reset")?;
    let help = ui.add_submenu(menu_bar, "Help")?;
    let mi_about = ui.add_menu_item(help, "About Job Runner")?;
    ui.attach_menu_to_window(window, menu_bar)?;
    // B-878 / B-1303: re-apply size after attaching menu so the client area
    // is not reduced by the menu bar height on Win32.
    ui.set_size(window, 1040, 680)?;

    let menu = JobRunnerMenuIds {
        mi_new_job,
        mi_add_job,
        mi_save_job,
        mi_exit,
        mi_run,
        mi_stop,
        mi_clear,
        mi_about,
    };

    let ids = JobRunnerWidgetIds {
        window,
        title_label,
        stats_label,
        run_btn,
        copy_log_btn,
        save_log_btn,
        rerun_btn,
        stop_btn,
        clear_btn,
        dec_concurrency_btn,
        concurrency_label,
        inc_concurrency_btn,
        jobs_header_label,
        job_name_input,
        job_command_input,
        job_args_input,
        new_job_btn,
        add_job_btn,
        save_job_btn,
        jobs_list,
        log_header_label,
        selected_status_label,
        log_text_area,
        status_label,
        menu,
    };

    ui.set_layout_root(window)?;
    refresh_job_runner_ui(ui, &ids, runner)?;
    Ok(ids)
}

/// Refreshes all widgets in the job runner UI according to current runner state.
pub fn refresh_job_runner_ui<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    ids: &JobRunnerWidgetIds,
    runner: &JobRunner,
) -> GuiResult<()> {
    ui.set_data_list_items(ids.jobs_list, &runner.display_rows())?;
    ui.set_text(ids.stats_label, &runner.summary_text())?;
    ui.set_text(
        ids.concurrency_label,
        &format!("Concurrency: {}", runner.concurrency_limit),
    )?;

    ui.set_enabled(
        ids.run_btn,
        !runner.is_running && runner.pending_count() > 0,
    )?;
    ui.set_enabled(ids.stop_btn, runner.is_running || runner.active_count() > 0)?;
    ui.set_enabled(ids.clear_btn, !runner.is_running)?;
    let can_edit_jobs = !runner.is_running && runner.active_count() == 0;
    ui.set_enabled(ids.new_job_btn, can_edit_jobs)?;
    ui.set_enabled(ids.add_job_btn, can_edit_jobs)?;
    ui.set_enabled(
        ids.save_job_btn,
        can_edit_jobs && runner.selected_job().is_some(),
    )?;

    let _ = ui.set_menu_item_enabled(
        ids.menu.mi_run,
        !runner.is_running && runner.pending_count() > 0,
    );
    let _ = ui.set_menu_item_enabled(
        ids.menu.mi_stop,
        runner.is_running || runner.active_count() > 0,
    );
    let _ = ui.set_menu_item_enabled(ids.menu.mi_clear, !runner.is_running);
    let _ = ui.set_menu_item_enabled(ids.menu.mi_new_job, can_edit_jobs);
    let _ = ui.set_menu_item_enabled(ids.menu.mi_add_job, can_edit_jobs);
    let _ = ui.set_menu_item_enabled(
        ids.menu.mi_save_job,
        can_edit_jobs && runner.selected_job().is_some(),
    );

    if let Some(job) = runner.selected_job() {
        let sim_badge = if job.is_simulated { " [simulated]" } else { "" };
        let header = format!(
            "Log: #{}{sim_badge} {} {}",
            job.id.0,
            job.name,
            job.status.pill()
        );
        ui.set_text(ids.log_header_label, &header)?;
        let mode_desc = if job.is_simulated {
            " | Mode: Demo"
        } else {
            " | Mode: Real"
        };
        let status_desc = format!(
            "Status: {} | Elapsed: {} | Exit: {}{}",
            job.status.pill(),
            job.formatted_elapsed(),
            job.exit_code.map_or("-".to_string(), |c| c.to_string()),
            mode_desc
        );
        ui.set_text(ids.selected_status_label, &status_desc)?;
        ui.set_text(ids.log_text_area, &job.full_log_text())?;
    } else {
        ui.set_text(ids.log_header_label, "Log Output (No job selected)")?;
        ui.set_text(ids.selected_status_label, "Select a job to view output")?;
        ui.set_text(ids.log_text_area, "")?;
    }

    let status_bar_msg = if runner.is_running {
        format!(
            "Running {} active jobs ({} pending)...",
            runner.active_count(),
            runner.pending_count()
        )
    } else if runner.succeeded_count() + runner.failed_count() > 0 {
        if runner.jobs.iter().any(|j| j.is_simulated) {
            format!(
                "Completed: {} succeeded, {} failed. Seeded jobs are simulated; add a job to run a real command.",
                runner.succeeded_count(),
                runner.failed_count()
            )
        } else {
            format!(
                "Completed: {} succeeded, {} failed.",
                runner.succeeded_count(),
                runner.failed_count()
            )
        }
    } else if runner.jobs.iter().any(|j| j.is_simulated) {
        "Ready. Seeded jobs are simulated; add a job to run a real command.".to_string()
    } else {
        "Ready.".to_string()
    };
    ui.set_text(ids.status_label, &status_bar_msg)?;

    Ok(())
}

/// Loads the selected job's configuration into the editor fields.
pub fn load_selected_job_editor<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    ids: &JobRunnerWidgetIds,
    runner: &JobRunner,
) -> GuiResult<()> {
    if let Some(job) = runner.selected_job() {
        ui.set_text(ids.job_name_input, &job.name)?;
        ui.set_text(ids.job_command_input, &job.command)?;
        ui.set_text(ids.job_args_input, &job.args.join(" "))?;
    } else {
        ui.set_text(ids.job_name_input, "")?;
        ui.set_text(ids.job_command_input, "")?;
        ui.set_text(ids.job_args_input, "")?;
    }
    Ok(())
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    fn finish(runner: &mut JobRunner) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while runner.is_running {
            runner.drain_messages(None);
            assert!(Instant::now() < deadline, "simulated job did not finish");
            thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn rerun_last_starts_only_that_job_and_resets_its_log() {
        let mut runner = JobRunner::new(
            vec![
                Job::new(JobId(1), "one", "fixture", &[]),
                Job::new(JobId(2), "two", "fixture", &[]),
            ],
            1,
        );
        runner.set_use_simulated(true);
        runner.set_script(
            JobId(1),
            vec![ScriptStep::new(0, StreamKind::Stdout, "one output")],
            0,
        );
        runner.set_script(
            JobId(2),
            vec![ScriptStep::new(0, StreamKind::Stderr, "two output")],
            1,
        );
        assert!(runner.rerun_last(None).is_err());
        runner.start_all(None);
        finish(&mut runner);
        assert_eq!(runner.last_started, Some(JobId(2)));
        let first_log = runner.jobs[0].full_log_text();
        runner.rerun_last(None).unwrap();
        finish(&mut runner);
        assert_eq!(runner.jobs[0].full_log_text(), first_log);
        assert_eq!(
            runner.jobs[1].full_log_text().matches("two output").count(),
            1
        );
        assert_eq!(runner.jobs[1].status, JobStatus::Failed);
    }

    /// B-1440: toolbar buttons with IconRole must not duplicate icons with leading literal pictographs,
    /// and log_actions container must have uniform sizing and a non-zero container gap.
    #[test]
    fn test_toolbar_buttons_no_duplicate_glyphs_and_log_actions_gap() {
        use native_gui::backend::mock::MockBackend;
        let mut ui = Ui::new(MockBackend::default());
        let runner = JobRunner::new(Vec::new(), 4);
        let ids = build_job_runner_ui(&mut ui, &runner).expect("build ui");

        let run_spec = ui.widget(ids.run_btn).expect("run button spec");
        assert_eq!(run_spec.text.as_deref(), Some("Run All"));
        assert_eq!(run_spec.icon, Some(IconRole::Play));

        let stop_spec = ui.widget(ids.stop_btn).expect("stop button spec");
        assert_eq!(stop_spec.text.as_deref(), Some("Stop All"));
        assert_eq!(stop_spec.icon, Some(IconRole::Stop));

        let clear_spec = ui.widget(ids.clear_btn).expect("clear button spec");
        assert_eq!(clear_spec.text.as_deref(), Some("Clear / Reset"));
        assert_eq!(clear_spec.icon, Some(IconRole::Delete));

        // B-1440: log_actions container must have a non-zero gap
        let copy_spec = ui.widget(ids.copy_log_btn).expect("copy log button");
        let parent_id = copy_spec.parent.expect("log actions container id");
        let container_spec = ui.widget(parent_id).expect("container spec");
        assert_eq!(
            container_spec.container_gap,
            Some(8),
            "log actions container must have a gap of 8px"
        );
    }

    /// B-1721: Row 1 (`log_actions`) and Row 2 (`toolbar_row`) buttons must keep enough height
    /// for GTK4 Adwaita rendering without clipping or overlapping adjacent rows inside 1040x680.
    #[test]
    fn test_log_actions_and_toolbar_row_height_and_clearance() {
        use native_gui::backend::mock::MockBackend;
        let mut ui = Ui::new(MockBackend::with_natural_sizes());
        let runner = JobRunner::new(default_demo_jobs(), 2);
        let ids = build_job_runner_ui(&mut ui, &runner).expect("build ui");
        ui.show(ids.window).expect("show window");
        ui.compute_layout(ids.window, 1040.0, 680.0)
            .expect("compute layout");

        let log_actions_id = ui
            .widget(ids.copy_log_btn)
            .and_then(|s| s.parent)
            .expect("log_actions parent");
        let toolbar_row_id = ui
            .widget(ids.run_btn)
            .and_then(|s| s.parent)
            .expect("toolbar_row parent");
        let header_row_id = ui
            .widget(ids.title_label)
            .and_then(|s| s.parent)
            .expect("header_row parent");
        let left_col_id = ui
            .widget(ids.jobs_list)
            .and_then(|s| s.parent)
            .expect("left_col parent");
        let split_row_id = ui
            .widget(left_col_id)
            .and_then(|s| s.parent)
            .expect("split_row parent");

        let editor_buttons_id = ui
            .widget(ids.new_job_btn)
            .and_then(|s| s.parent)
            .expect("editor_buttons parent");

        let header_rect = ui.layout_rect(header_row_id).expect("header rect");
        let log_actions_rect = ui.layout_rect(log_actions_id).expect("log_actions rect");
        let toolbar_rect = ui.layout_rect(toolbar_row_id).expect("toolbar_row rect");
        let editor_buttons_rect = ui
            .layout_rect(editor_buttons_id)
            .expect("editor_buttons rect");
        let split_rect = ui.layout_rect(split_row_id).expect("split_row rect");
        let status_rect = ui.layout_rect(ids.status_label).expect("status rect");
        let jobs_list_rect = ui.layout_rect(ids.jobs_list).expect("jobs_list rect");
        let log_text_rect = ui.layout_rect(ids.log_text_area).expect("log_text rect");

        let min_button_h = TOOLBAR_BUTTON_HEIGHT as f32;
        for (name, id, min_w) in [
            ("copy_log_btn", ids.copy_log_btn, 155.0),
            ("save_log_btn", ids.save_log_btn, 155.0),
            ("rerun_btn", ids.rerun_btn, 135.0),
        ] {
            let r = ui.layout_rect(id).expect(name);
            assert!(
                r.width >= min_w,
                "{name} width {} shrunk below {min_w}",
                r.width
            );
            assert!(
                r.height >= min_button_h,
                "B-1721: {name} height {} < {min_button_h} would clip GTK4 Adwaita GtkButton bottom border",
                r.height
            );
            assert!(
                log_actions_rect.height >= r.height,
                "log_actions height {} < {name} height {}",
                log_actions_rect.height,
                r.height
            );
        }

        for (name, id, min_w) in [
            ("run_btn", ids.run_btn, 100.0),
            ("stop_btn", ids.stop_btn, 100.0),
            ("clear_btn", ids.clear_btn, 145.0),
            ("dec_concurrency_btn", ids.dec_concurrency_btn, 36.0),
            ("inc_concurrency_btn", ids.inc_concurrency_btn, 36.0),
        ] {
            let r = ui.layout_rect(id).expect(name);
            assert!(
                r.width >= min_w,
                "{name} width {} shrunk below {min_w}",
                r.width
            );
            assert!(
                r.height >= min_button_h,
                "B-1721: {name} height {} < {min_button_h} would clip GTK4 Adwaita GtkButton bottom border",
                r.height
            );
            assert!(
                toolbar_rect.height >= r.height,
                "toolbar_row height {} < {name} height {}",
                toolbar_rect.height,
                r.height
            );
        }

        for (name, id) in [
            ("new_job_btn", ids.new_job_btn),
            ("add_job_btn", ids.add_job_btn),
            ("save_job_btn", ids.save_job_btn),
        ] {
            let r = ui.layout_rect(id).expect(name);
            assert!(
                r.height >= min_button_h,
                "{name} height {} < {min_button_h}",
                r.height
            );
            assert!(
                editor_buttons_rect.height >= r.height,
                "editor_buttons height {} < {name} height {}",
                editor_buttons_rect.height,
                r.height
            );
        }

        // Verify horizontal clearance within log_actions and toolbar_row.
        let copy_rect = ui.layout_rect(ids.copy_log_btn).expect("copy rect");
        let save_rect = ui.layout_rect(ids.save_log_btn).expect("save rect");
        let rerun_rect = ui.layout_rect(ids.rerun_btn).expect("rerun rect");
        assert!(copy_rect.x + copy_rect.width <= save_rect.x);
        assert!(save_rect.x + save_rect.width <= rerun_rect.x);
        assert!(rerun_rect.x + rerun_rect.width <= log_actions_rect.width);

        let run_rect = ui.layout_rect(ids.run_btn).expect("run rect");
        let stop_rect = ui.layout_rect(ids.stop_btn).expect("stop rect");
        let clear_rect = ui.layout_rect(ids.clear_btn).expect("clear rect");
        let conc_rect = ui
            .layout_rect(ids.concurrency_label)
            .expect("concurrency rect");
        let dec_rect = ui.layout_rect(ids.dec_concurrency_btn).expect("dec rect");
        let inc_rect = ui.layout_rect(ids.inc_concurrency_btn).expect("inc rect");
        assert!(run_rect.x + run_rect.width <= stop_rect.x);
        assert!(stop_rect.x + stop_rect.width <= clear_rect.x);
        assert!(clear_rect.x + clear_rect.width <= conc_rect.x);
        assert!(conc_rect.x + conc_rect.width <= dec_rect.x);
        assert!(dec_rect.x + dec_rect.width <= inc_rect.x);
        assert!(inc_rect.x + inc_rect.width <= toolbar_rect.width);
        assert!(conc_rect.height >= min_button_h);

        assert!(
            header_rect.y + header_rect.height <= log_actions_rect.y,
            "header_row ({header_rect:?}) overlaps log_actions ({log_actions_rect:?})"
        );
        assert!(
            log_actions_rect.y + log_actions_rect.height <= toolbar_rect.y,
            "log_actions ({log_actions_rect:?}) overlaps toolbar_row ({toolbar_rect:?})"
        );
        assert!(
            toolbar_rect.y + toolbar_rect.height <= split_rect.y,
            "toolbar_row ({toolbar_rect:?}) overlaps split_row ({split_rect:?})"
        );
        assert!(
            split_rect.y + split_rect.height <= status_rect.y,
            "split_row ({split_rect:?}) overlaps status_label ({status_rect:?})"
        );
        assert!(
            status_rect.y + status_rect.height <= 680.0,
            "status_label ({status_rect:?}) overflows 680px window height"
        );
        assert!(
            jobs_list_rect.height >= 300.0,
            "jobs_list height {} fell below 300px minimum",
            jobs_list_rect.height
        );
        assert!(
            log_text_rect.height >= 370.0,
            "log_text_area height {} fell below 370px minimum",
            log_text_rect.height
        );
    }

    /// B-1721: Live GTK4 verification that Row 1 (`log_actions`), Row 2 (`toolbar_row`),
    /// and Row 3 (`editor_buttons`) buttons render unclipped inside their container viewports
    /// with zero vertical overlap against sibling rows inside the 1040x680 window.
    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    #[test]
    fn test_gtk_log_actions_and_toolbar_buttons_render_unclipped_without_overlap() {
        use gtk4::prelude::*;
        use native_gui::backend::linux_gtk::GtkBackend;

        fn find_buttons_in(widget: &gtk4::Widget, out: &mut Vec<(String, gtk4::Button)>) {
            if let Ok(btn) = widget.clone().downcast::<gtk4::Button>() {
                let text = btn
                    .label()
                    .map(|s| s.to_string())
                    .or_else(|| find_first_label_text(widget))
                    .unwrap_or_default();
                out.push((text, btn));
                return;
            }
            let mut child = widget.first_child();
            while let Some(c) = child {
                find_buttons_in(&c, out);
                child = c.next_sibling();
            }
        }

        fn find_first_label_text(widget: &gtk4::Widget) -> Option<String> {
            if let Ok(label) = widget.clone().downcast::<gtk4::Label>() {
                return Some(label.text().to_string());
            }
            let mut child = widget.first_child();
            while let Some(c) = child {
                if let Some(t) = find_first_label_text(&c) {
                    return Some(t);
                }
                child = c.next_sibling();
            }
            None
        }

        fn find_widget<W: IsA<gtk4::Widget>>(
            widget: &gtk4::Widget,
            pred: &impl Fn(&W) -> bool,
        ) -> Option<W> {
            if let Ok(typed) = widget.clone().downcast::<W>() {
                if pred(&typed) {
                    return Some(typed);
                }
            }
            let mut child = widget.first_child();
            while let Some(c) = child {
                if let Some(found) = find_widget(&c, pred) {
                    return Some(found);
                }
                child = c.next_sibling();
            }
            None
        }

        fn ancestor_scrolled_window(widget: &gtk4::Widget) -> Option<gtk4::ScrolledWindow> {
            let mut cur = widget.parent();
            while let Some(p) = cur {
                if let Ok(sw) = p.clone().downcast::<gtk4::ScrolledWindow>() {
                    return Some(sw);
                }
                cur = p.parent();
            }
            None
        }

        gtk4::init().expect("init gtk4");
        let mut ui = Ui::new(GtkBackend::new("org.native_gui.job_runner.b1721.test"));
        let runner = JobRunner::new(default_demo_jobs(), 2);
        let ids = build_job_runner_ui(&mut ui, &runner).expect("build ui");
        ui.show(ids.window).expect("show window");
        for _ in 0..40 {
            ui.dispatch_events(|_| {}).expect("dispatch gtk events");
            thread::sleep(Duration::from_millis(10));
        }

        let gtk_window = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|w| w.downcast::<gtk4::Window>().ok())
            .find(|w| {
                w.is_visible() && w.title().as_deref() == Some("Job Runner & Build Dashboard")
            })
            .expect("live GTK4 Job Runner window");

        let mut buttons = Vec::new();
        find_buttons_in(gtk_window.upcast_ref(), &mut buttons);

        let expected_labels = [
            "Copy selected log",
            "Save selected log",
            "Rerun last job",
            "Run All",
            "Stop All",
            "Clear / Reset",
            "[-]",
            "[+]",
            "New",
            "Add Job",
            "Save Changes",
        ];

        let mut row1_scrollers = Vec::new();
        let mut row2_scrollers = Vec::new();
        let mut row3_scrollers = Vec::new();
        let mut failures = Vec::new();

        for label in expected_labels {
            let (_, btn) = buttons
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("missing GTK button {label:?} in {buttons:?}"));
            let (min_h, _, _, _) = btn.measure(gtk4::Orientation::Vertical, btn.width().max(-1));
            let (min_w, _, _, _) = btn.measure(gtk4::Orientation::Horizontal, -1);
            let scroller = ancestor_scrolled_window(btn.upcast_ref())
                .unwrap_or_else(|| panic!("button {label:?} missing parent ScrolledWindow"));
            let bounds = btn
                .compute_bounds(&scroller)
                .expect("compute button bounds in parent scroller");
            let scroller_h = scroller.height();
            let scroller_w = scroller.width();
            let win_bounds = scroller
                .compute_bounds(&gtk_window)
                .expect("compute scroller bounds in window");

            if bounds.height() + 0.5 < min_h as f32 {
                failures.push(format!(
                    "GTK button {label:?} bounds height {} < min_h {min_h}",
                    bounds.height()
                ));
            }
            if bounds.width() + 0.5 < min_w as f32 {
                failures.push(format!(
                    "GTK button {label:?} bounds width {} < min_w {min_w}",
                    bounds.width()
                ));
            }
            if bounds.y() < -0.5 || bounds.y() + bounds.height() > scroller_h as f32 + 0.5 {
                failures.push(format!(
                    "B-1721: GTK button {label:?} vertical bounds {}..{} clipped by parent ScrolledWindow height {scroller_h}",
                    bounds.y(),
                    bounds.y() + bounds.height()
                ));
            }
            if bounds.x() < -0.5 || bounds.x() + bounds.width() > scroller_w as f32 + 0.5 {
                failures.push(format!(
                    "GTK button {label:?} horizontal bounds {}..{} clipped by parent ScrolledWindow width {scroller_w}",
                    bounds.x(),
                    bounds.x() + bounds.width()
                ));
            }

            if matches!(
                label,
                "Copy selected log" | "Save selected log" | "Rerun last job"
            ) {
                row1_scrollers.push(win_bounds);
            } else if matches!(
                label,
                "Run All" | "Stop All" | "Clear / Reset" | "[-]" | "[+]"
            ) {
                row2_scrollers.push(win_bounds);
            } else {
                row3_scrollers.push(win_bounds);
            }
        }

        let row1_bottom = row1_scrollers
            .iter()
            .map(|r| r.y() + r.height())
            .fold(0.0f32, f32::max);
        let row2_top = row2_scrollers
            .iter()
            .map(|r| r.y())
            .fold(f32::INFINITY, f32::min);
        let row2_bottom = row2_scrollers
            .iter()
            .map(|r| r.y() + r.height())
            .fold(0.0f32, f32::max);
        let row3_top = row3_scrollers
            .iter()
            .map(|r| r.y())
            .fold(f32::INFINITY, f32::min);

        let jobs_list_box: gtk4::ListBox =
            find_widget(gtk_window.upcast_ref(), &|_: &gtk4::ListBox| true)
                .expect("live GTK4 jobs_list ListBox");
        let jobs_list_scroller =
            ancestor_scrolled_window(jobs_list_box.upcast_ref()).expect("jobs_list ScrolledWindow");
        let jobs_list_bounds = jobs_list_scroller
            .compute_bounds(&gtk_window)
            .expect("jobs_list bounds");
        let left_col_scroller = ancestor_scrolled_window(jobs_list_scroller.upcast_ref())
            .expect("left_col ScrolledWindow");
        let split_row_scroller = ancestor_scrolled_window(left_col_scroller.upcast_ref())
            .expect("split_row ScrolledWindow");
        let split_row_bounds = split_row_scroller
            .compute_bounds(&gtk_window)
            .expect("split_row bounds");

        let log_text_view: gtk4::TextView =
            find_widget(gtk_window.upcast_ref(), &|_: &gtk4::TextView| true)
                .expect("live GTK4 log_text_area TextView");
        let log_text_scroller = ancestor_scrolled_window(log_text_view.upcast_ref())
            .expect("log_text_area ScrolledWindow");
        let log_text_bounds = log_text_scroller
            .compute_bounds(&gtk_window)
            .expect("log_text_area bounds");

        let status_lbl: gtk4::Label = find_widget(gtk_window.upcast_ref(), &|l: &gtk4::Label| {
            l.text().starts_with("Ready.")
        })
        .expect("live GTK4 footer status_label");
        let status_bounds = status_lbl
            .compute_bounds(&gtk_window)
            .expect("status_label bounds");

        assert!(
            failures.is_empty(),
            "GTK button clipping failures:\n{}",
            failures.join("\n")
        );
        assert!(
            row1_bottom <= row2_top + 0.5,
            "log_actions bottom {row1_bottom} overlaps toolbar_row top {row2_top}"
        );
        assert!(
            row2_bottom <= split_row_bounds.y() + 0.5 && row2_bottom <= row3_top + 0.5,
            "toolbar_row bottom {row2_bottom} overlaps split_row top {} / editor_buttons top {row3_top}",
            split_row_bounds.y()
        );
        assert!(
            jobs_list_bounds.height() >= 300.0 - 0.5,
            "jobs_list height {} fell below 300px minimum",
            jobs_list_bounds.height()
        );
        assert!(
            log_text_bounds.height() >= 370.0 - 0.5,
            "log_text_area height {} fell below 370px minimum",
            log_text_bounds.height()
        );
        assert!(
            split_row_bounds.y() + split_row_bounds.height() <= status_bounds.y() + 0.5,
            "split_row bottom {} overlaps status_label top {}",
            split_row_bounds.y() + split_row_bounds.height(),
            status_bounds.y()
        );
        assert!(
            status_bounds.y() + status_bounds.height() <= gtk_window.height() as f32 + 0.5,
            "status_label bottom {} clipped outside GTK window height {}",
            status_bounds.y() + status_bounds.height(),
            gtk_window.height()
        );
        assert!(
            gtk_window.width() <= 1040 && gtk_window.height() <= 680,
            "GTK window size {}x{} exceeded 1040x680 budget",
            gtk_window.width(),
            gtk_window.height()
        );

        gtk_window.close();
        for _ in 0..10 {
            let _ = ui.dispatch_events(|_| {});
        }
    }
}
