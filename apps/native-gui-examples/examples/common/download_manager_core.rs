//! Backend-agnostic download-manager model for the download-manager example
//! pair (ASYNC-005).
//!
//! One worker thread drives one HTTP GET through a [`Transport`], writes the
//! body to `<destination>.part`, streams coalesced byte/percent progress to
//! the UI thread through a [`UiProxy`], and records completed downloads in a
//! versioned JSON list under the application data directory. Only the shared
//! `Ui`/`UiProxy` API is used — never backend or platform types; the
//! transport stays out of the library.
//!
//! Two transports ship here: [`HttpTransport`] (a real `ureq` client used by
//! the native example, which downloads from the std-only [`DemoServer`]) and
//! [`ScriptedTransport`] (the deterministic double, whose optional
//! [`StreamGate`] lets `mock_download_manager` cancel exactly mid-flight).
//! The client builds **without TLS** on purpose (see the `ureq` entry in
//! `Cargo.toml`): `rustls`/`ring` compile C code, which must not enter the
//! shared dev-dependency graph, so the demo speaks `http://` only.
//!
//! Lifecycle doctrine (B-506/B-530): progress samples are coalescent lossy
//! telemetry (`UiProxy::progress` samples may be dropped under queue
//! pressure), while the final status text, list rows, and completion token
//! are posted losslessly with a bounded deadline.

#![allow(dead_code)]

use native_gui::{TaskCommand, TaskToken, UiProxy, WidgetId};
use std::collections::VecDeque;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Read granularity of the transfer loop (also the HTTP client's buffer).
pub const READ_CHUNK_BYTES: usize = 16 * 1024;
/// Bytes between forced progress samples when the size is unknown.
pub const COALESCE_BYTES: u64 = 32 * 1024;
/// Deadline for the lossless final commit (B-506 bounded-lossless contract).
pub const LOSSLESS_TIMEOUT: Duration = Duration::from_secs(5);
/// Most recent completions kept in the persisted list.
pub const MAX_COMPLETED: usize = 20;
/// Suffix for the in-flight partial file (removed on cancel/failure).
pub const PART_SUFFIX: &str = ".part";
/// Hint shown beside the download URL field in the native example.
#[cfg(feature = "tls")]
pub const DOWNLOAD_HINT: &str =
    "Demo files: /payload-1.bin, /payload-2.bin, /notes.txt. http:// and https:// URLs supported.";
#[cfg(not(feature = "tls"))]
pub const DOWNLOAD_HINT: &str =
    "Demo files: /payload-1.bin, /payload-2.bin, /notes.txt. Any http:// URL works (compile with --features tls for https://).";

// ---------------------------------------------------------------------------
// Transport contract
// ---------------------------------------------------------------------------

/// A transport failure (connection refused, HTTP status, truncated body…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    /// Human-readable failure detail.
    pub message: String,
}

impl TransportError {
    /// Creates an error from any displayable detail.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for TransportError {}

/// A streaming response body.
pub trait DownloadStream: Send {
    /// Total body length when the server advertised one.
    fn total_bytes(&self) -> Option<u64>;
    /// Reads the next chunk; `Ok(None)` means end of body.
    fn read_chunk(&mut self) -> Result<Option<Vec<u8>>, TransportError>;
}

/// Opens URLs into streams. The worker owns one transport per run; the
/// deterministic double implements the same contract for the walkthrough.
pub trait Transport: Send {
    /// Starts a GET for `url`.
    fn get(&mut self, url: &str) -> Result<Box<dyn DownloadStream>, TransportError>;
}

// ---------------------------------------------------------------------------
// Deterministic transport (test double)
// ---------------------------------------------------------------------------

/// One scripted stream reaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptStep {
    /// Emit a body chunk.
    Chunk(Vec<u8>),
    /// Fail the transfer with a message.
    Fail(String),
    /// End the body cleanly (EOF).
    End,
}

/// A deterministic permission gate for one scripted stream.
///
/// The stream blocks before each `Chunk` step until the test calls
/// [`GateHandle::release`], so cancellation lands at a known point instead of
/// being raced by a fast machine-local transfer.
pub struct StreamGate {
    release: mpsc::Receiver<()>,
}

/// Test-side handle of a [`StreamGate`].
pub struct GateHandle {
    release: mpsc::Sender<()>,
}

/// Creates a gate pair: the stream side blocks, the handle side releases.
pub fn stream_gate() -> (GateHandle, StreamGate) {
    let (release_tx, release_rx) = mpsc::channel();
    (
        GateHandle {
            release: release_tx,
        },
        StreamGate {
            release: release_rx,
        },
    )
}

impl GateHandle {
    /// Lets the stream produce one more chunk.
    pub fn release(&self) -> bool {
        self.release.send(()).is_ok()
    }
}

impl StreamGate {
    /// Waits for one permit; a dropped handle or a 10 s stall lets the
    /// transfer proceed so a broken test fails loudly instead of hanging.
    fn pass(&self) {
        let _ = self.release.recv_timeout(Duration::from_secs(10));
    }
}

/// One scripted response: a body plan plus an optional gate.
pub struct ScriptPlan {
    /// Advertised `Content-Length`, when the script wants one.
    pub total: Option<u64>,
    /// The steps the stream replays.
    pub steps: Vec<ScriptStep>,
    /// Optional per-chunk permission gate.
    pub gate: Option<StreamGate>,
    state: VecDeque<ScriptStep>,
}

impl ScriptPlan {
    /// Builds a plan from explicit steps.
    pub fn new(total: Option<u64>, steps: Vec<ScriptStep>) -> Self {
        Self {
            total,
            state: steps.iter().cloned().collect(),
            steps,
            gate: None,
        }
    }

    /// Builds a plan that emits `chunks` and ends, advertising their sum.
    pub fn chunks(chunks: Vec<Vec<u8>>) -> Self {
        let total = chunks.iter().map(|chunk| chunk.len() as u64).sum::<u64>();
        let mut steps: Vec<ScriptStep> = chunks.into_iter().map(ScriptStep::Chunk).collect();
        steps.push(ScriptStep::End);
        Self::new(Some(total), steps)
    }

    /// Builds a plan of `count` deterministic `chunk_bytes` chunks.
    pub fn patterned(chunk_bytes: usize, count: usize) -> Self {
        let chunks = deterministic_bytes(chunk_bytes * count)
            .chunks(chunk_bytes)
            .map(|chunk| chunk.to_vec())
            .collect();
        Self::chunks(chunks)
    }

    /// Attaches a permission gate (the returned handle drives it).
    pub fn with_gate(mut self, gate: StreamGate) -> Self {
        self.gate = Some(gate);
        self
    }

    /// Drops the advertised total (progress degrades to a byte readout).
    pub fn without_total(mut self) -> Self {
        self.total = None;
        self
    }
}

/// The deterministic transport: each `get` serves the next plan, then fails.
pub struct ScriptedTransport {
    plans: VecDeque<ScriptPlan>,
}

impl ScriptedTransport {
    /// Builds a transport from an ordered list of plans.
    pub fn new(plans: Vec<ScriptPlan>) -> Self {
        Self {
            plans: plans.into(),
        }
    }
}

impl Transport for ScriptedTransport {
    fn get(&mut self, _url: &str) -> Result<Box<dyn DownloadStream>, TransportError> {
        match self.plans.pop_front() {
            Some(plan) => Ok(Box::new(ScriptedStream {
                total: plan.total,
                steps: plan.state,
                gate: plan.gate,
            })),
            None => Err(TransportError::new("scripted transport is exhausted")),
        }
    }
}

struct ScriptedStream {
    total: Option<u64>,
    steps: VecDeque<ScriptStep>,
    gate: Option<StreamGate>,
}

impl DownloadStream for ScriptedStream {
    fn total_bytes(&self) -> Option<u64> {
        self.total
    }

    fn read_chunk(&mut self) -> Result<Option<Vec<u8>>, TransportError> {
        match self.steps.pop_front() {
            Some(ScriptStep::Chunk(chunk)) => {
                if let Some(gate) = &self.gate {
                    gate.pass();
                }
                Ok(Some(chunk))
            }
            Some(ScriptStep::Fail(message)) => Err(TransportError::new(message)),
            Some(ScriptStep::End) | None => Ok(None),
        }
    }
}

/// Deterministic body bytes (`i % 251`), shared by the demo server and tests.
pub fn deterministic_bytes(len: usize) -> Vec<u8> {
    (0..len).map(|index| (index % 251) as u8).collect()
}

// ---------------------------------------------------------------------------
// Real transport: ureq client + std-only demo server
// ---------------------------------------------------------------------------

/// The real HTTP transport used by the native example.
pub struct HttpTransport {
    agent: ureq::Agent,
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpTransport {
    /// Creates a client with bounded connect/read timeouts so a stalled
    /// server cannot wedge a worker past its cancellation window.
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(3))
            .timeout_read(Duration::from_secs(10))
            .build();
        Self { agent }
    }
}

impl Transport for HttpTransport {
    fn get(&mut self, url: &str) -> Result<Box<dyn DownloadStream>, TransportError> {
        let response = self.agent.get(url).call().map_err(|error| match error {
            ureq::Error::Status(code, _) => TransportError::new(format!("HTTP status {code}")),
            other => TransportError::new(other.to_string()),
        })?;
        let total = response
            .header("Content-Length")
            .and_then(|value| value.trim().parse::<u64>().ok());
        Ok(Box::new(HttpStream {
            reader: response.into_reader(),
            total,
        }))
    }
}

struct HttpStream {
    reader: Box<dyn Read + Send + Sync + 'static>,
    total: Option<u64>,
}

impl DownloadStream for HttpStream {
    fn total_bytes(&self) -> Option<u64> {
        self.total
    }

    fn read_chunk(&mut self) -> Result<Option<Vec<u8>>, TransportError> {
        let mut buffer = vec![0u8; READ_CHUNK_BYTES];
        match self.reader.read(&mut buffer) {
            Ok(0) => Ok(None),
            Ok(read) => {
                buffer.truncate(read);
                Ok(Some(buffer))
            }
            Err(error) => Err(TransportError::new(format!("read failed: {error}"))),
        }
    }
}

/// Per-connection write granularity of the demo server (also its pacing).
pub const DEMO_CHUNK_BYTES: usize = 32 * 1024;
/// Delay between demo-server chunks so the GUI shows a live progress ramp.
pub const DEMO_CHUNK_DELAY_MS: u64 = 20;

/// One file the demo server serves.
#[derive(Clone)]
pub struct DemoPage {
    /// Request path, e.g. `/payload-1.bin`.
    pub path: String,
    /// Response `Content-Type`.
    pub content_type: String,
    /// Deterministic body bytes.
    pub bytes: Vec<u8>,
}

/// The files the demo server serves: two paced payloads and a small note.
pub fn demo_pages() -> Vec<DemoPage> {
    vec![
        DemoPage {
            path: "/payload-1.bin".to_owned(),
            content_type: "application/octet-stream".to_owned(),
            bytes: deterministic_bytes(20 * 1024 * 1024),
        },
        DemoPage {
            path: "/payload-2.bin".to_owned(),
            content_type: "application/octet-stream".to_owned(),
            bytes: deterministic_bytes(1024 * 1024),
        },
        DemoPage {
            path: "/notes.txt".to_owned(),
            content_type: "text/plain; charset=utf-8".to_owned(),
            bytes: b"native-gui download-manager demo\nserved by a std::net::TcpListener\n"
                .to_vec(),
        },
    ]
}

/// A std-only HTTP server for the native demo (no server dependency).
///
/// Binds an ephemeral `127.0.0.1` port ([`SCREENSHOT_DEMO_PORT`] first under
/// `NATIVE_GUI_SCREENSHOT_MODE`), serves [`demo_pages`] with `Content-Length`
/// and paced body writes, answers everything else with a 404, and shuts down
/// promptly on [`DemoServer::shutdown`].
pub struct DemoServer {
    port: u16,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

/// The port screenshot mode asks for first, so the URL field reads the same
/// on every capture; a busy port falls back to an ephemeral one.
pub const SCREENSHOT_DEMO_PORT: u16 = 47_811;

/// Binds `preferred` when it is free, otherwise an ephemeral localhost port.
fn bind_demo_listener(preferred: Option<u16>) -> io::Result<TcpListener> {
    if let Some(port) = preferred {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(listener);
        }
    }
    TcpListener::bind(("127.0.0.1", 0))
}

impl DemoServer {
    /// Starts the server on an ephemeral localhost port.
    pub fn start() -> io::Result<Self> {
        let screenshot_mode = std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some();
        let listener = bind_demo_listener(screenshot_mode.then_some(SCREENSHOT_DEMO_PORT))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let pages = Arc::new(demo_pages());
        let join = thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let pages = Arc::clone(&pages);
                        thread::spawn(move || {
                            let _ = serve_connection(stream, &pages);
                        });
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(10)),
                }
            }
        });
        Ok(Self {
            port,
            stop,
            join: Some(join),
        })
    }

    /// The ephemeral port the server bound.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Builds the local URL for a served path.
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    /// Stops accepting and joins the accept thread.
    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn serve_connection(mut stream: TcpStream, pages: &[DemoPage]) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") && request.len() < 8192 {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => request.extend_from_slice(&buffer[..read]),
            Err(_) => return Ok(()),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let target = request.split_whitespace().nth(1).unwrap_or("/").to_owned();

    let Some(page) = pages.iter().find(|page| page.path == target) else {
        let body = format!("not found: {target}\n");
        let header = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(header.as_bytes())?;
        stream.write_all(body.as_bytes())?;
        return Ok(());
    };

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        page.content_type,
        page.bytes.len()
    );
    stream.write_all(header.as_bytes())?;
    for chunk in page.bytes.chunks(DEMO_CHUNK_BYTES) {
        // A cancelled client closes the socket; abandon the rest of the file.
        if stream.write_all(chunk).is_err() {
            return Ok(());
        }
        let _ = stream.flush();
        // Screenshot mode reports a fixed progress point without reading the
        // body (see `screenshot_hold_bytes`), so it does not need pacing.
        if std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_none() {
            thread::sleep(Duration::from_millis(DEMO_CHUNK_DELAY_MS));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Progress model
// ---------------------------------------------------------------------------

/// Percent complete when the total is known (`None` = indeterminate).
pub fn percent(received: u64, total: Option<u64>) -> Option<i32> {
    match total {
        None => None,
        Some(0) => Some(100),
        Some(total) => Some(((received.min(total) * 100) / total) as i32),
    }
}

/// Whether a sample should cross the proxy: a byte bucket elapsed or the
/// percent readout changed (keeps the progress bar smooth for known sizes).
pub fn should_sample(
    received: u64,
    last_sample_bytes: u64,
    percent: Option<i32>,
    last_sample_percent: Option<i32>,
) -> bool {
    received.saturating_sub(last_sample_bytes) >= COALESCE_BYTES || percent != last_sample_percent
}

/// Formats a byte count with binary units and one decimal (`1.5 MiB`).
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut unit = 0;
    let mut scaled_tenths = bytes as u128 * 10;
    while scaled_tenths >= 1024 * 10 && unit < UNITS.len() - 1 {
        scaled_tenths /= 1024;
        unit += 1;
    }
    format!(
        "{}.{} {}",
        scaled_tenths / 10,
        scaled_tenths % 10,
        UNITS[unit]
    )
}

/// Formats an epoch-millisecond stamp as `YYYY-MM-DD HH:MM UTC`.
pub fn format_utc_ms(ms: u64) -> String {
    let seconds = ms / 1000;
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    let second_of_day = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        second_of_day / 3600,
        (second_of_day % 3600) / 60
    )
}

/// Days since the Unix epoch to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// A wall-clock epoch stamp in milliseconds.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

/// The fixed completion time screenshot mode records (2026-01-15 09:30 UTC),
/// so captured history rows read the same on every run.
pub const SCREENSHOT_COMPLETED_AT_MS: u64 = 1_768_469_400_000;

/// The time a finished download is stamped with: the wall clock normally,
/// [`SCREENSHOT_COMPLETED_AT_MS`] under `NATIVE_GUI_SCREENSHOT_MODE`.
pub fn completion_stamp_ms() -> u64 {
    completion_stamp_for(std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some())
}

fn completion_stamp_for(screenshot_mode: bool) -> u64 {
    if screenshot_mode {
        SCREENSHOT_COMPLETED_AT_MS
    } else {
        now_ms()
    }
}

/// The share of the download, in percent, screenshot mode reports.
pub const SCREENSHOT_HOLD_PERCENT: u64 = 25;

/// Under screenshot mode the byte count a run with a known total reports
/// (without transferring it), so the progress bar and status line read the same
/// on every capture regardless of timing or backend.
pub fn screenshot_hold_bytes(screenshot_mode: bool, total: Option<u64>) -> Option<u64> {
    match (screenshot_mode, total) {
        (true, Some(total)) if total > 0 => Some(total * SCREENSHOT_HOLD_PERCENT / 100),
        _ => None,
    }
}

/// Status line while the worker connects.
pub fn connecting_line(file_name: &str) -> String {
    format!("Downloading {file_name} — connecting…")
}

/// Status line while bytes flow (percent when the size is known).
pub fn running_line(file_name: &str, received: u64, total: Option<u64>) -> String {
    match percent(received, total) {
        Some(percent) => format!(
            "Downloading {file_name} — {percent}% ({} of {})",
            format_bytes(received),
            format_bytes(total.unwrap_or(received))
        ),
        None => format!(
            "Downloading {file_name} — {} received",
            format_bytes(received)
        ),
    }
}

/// Final status line for a completed transfer.
pub fn completed_line(file_name: &str, bytes: u64) -> String {
    format!("Completed {file_name} — {}", format_bytes(bytes))
}

/// Final status line for a cancelled transfer.
pub fn cancelled_line(file_name: &str, received: u64, total: Option<u64>) -> String {
    match percent(received, total) {
        Some(percent) => format!(
            "Cancelled {file_name} — {percent}% ({} received, partial file removed)",
            format_bytes(received)
        ),
        None => format!(
            "Cancelled {file_name} — {} received (partial file removed)",
            format_bytes(received)
        ),
    }
}

/// Final status line for a failed transfer.
pub fn failed_line(file_name: &str, message: &str, received: u64) -> String {
    if received == 0 {
        format!("Failed {file_name} — {message}")
    } else {
        format!(
            "Failed {file_name} — {message} ({} received, partial file removed)",
            format_bytes(received)
        )
    }
}

// ---------------------------------------------------------------------------
// File naming
// ---------------------------------------------------------------------------

/// Derives a safe file name from a URL (last path segment, sanitized).
pub fn file_name_for_url(url: &str) -> String {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let without_query = without_fragment.split('?').next().unwrap_or("");
    let tail = without_query.rsplit('/').next().unwrap_or("");
    let sanitized = sanitize_file_name(tail);
    if sanitized.is_empty() {
        "download.bin".to_owned()
    } else {
        sanitized
    }
}

/// Maps a URL tail to a portable file name (or `""` when nothing remains).
pub fn sanitize_file_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for character in raw.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_' | '+' | '~') {
            out.push(character);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches(['.', ' ', '_']).to_owned();
    if trimmed.is_empty() || is_reserved_windows_name(&trimmed) {
        return if trimmed.is_empty() {
            String::new()
        } else {
            format!("file-{trimmed}")
        };
    }
    trimmed
}

fn is_reserved_windows_name(name: &str) -> bool {
    let stem = match name.split_once('.') {
        Some((stem, _)) => stem,
        None => name,
    };
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Renames `from` to `to`, retrying briefly on failure. On Windows a virus
/// scanner or the search indexer can hold a just-written file for a few
/// milliseconds, which makes the first rename fail with a sharing violation
/// even though the file is fine.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    const ATTEMPTS: u32 = 6;
    let mut attempt = 1;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if attempt >= ATTEMPTS => return Err(error),
            Err(_) => {
                thread::sleep(Duration::from_millis(25 * u64::from(attempt)));
                attempt += 1;
            }
        }
    }
}

/// Picks a non-clashing name in `dir` (`a.bin`, `a-1.bin`, …).
pub fn unique_name(dir: &Path, base: &str) -> String {
    if !dir.join(base).exists() {
        return base.to_owned();
    }
    let (stem, extension) = split_extension(base);
    for index in 1..1000 {
        let candidate = format!("{stem}-{index}{extension}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{stem}-{}{extension}", now_ms())
}

fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(index) if index > 0 => (&name[..index], &name[index..]),
        _ => (name, ""),
    }
}

/// Appends [`PART_SUFFIX`] without replacing an existing extension.
pub fn part_path(destination: &Path) -> PathBuf {
    let mut path = destination.as_os_str().to_owned();
    path.push(PART_SUFFIX);
    PathBuf::from(path)
}

// ---------------------------------------------------------------------------
// Persisted completed-downloads list
// ---------------------------------------------------------------------------

/// One persisted completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedEntry {
    /// Source URL.
    pub url: String,
    /// Stored file name inside the destination folder.
    pub file_name: String,
    /// Body size in bytes.
    pub bytes: u64,
    /// Completion time (epoch milliseconds).
    pub completed_at_ms: u64,
}

/// The bounded, newest-first completed-downloads list persisted as JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletedLog {
    entries: Vec<CompletedEntry>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CompletedSchema {
    version: u32,
    entries: Vec<CompletedEntrySchema>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CompletedEntrySchema {
    url: String,
    file_name: String,
    bytes: u64,
    completed_at_ms: u64,
}

impl CompletedLog {
    /// The entries, most recent first.
    pub fn entries(&self) -> &[CompletedEntry] {
        &self.entries
    }

    /// Records a completion (same URL + file name replaces, newest first).
    pub fn record(&mut self, entry: CompletedEntry) {
        self.entries.retain(|existing| {
            !(existing.url == entry.url && existing.file_name == entry.file_name)
        });
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_COMPLETED);
    }

    /// Renders the list-widget rows.
    pub fn rows(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| {
                format!(
                    "{} — {} — {}",
                    entry.file_name,
                    format_bytes(entry.bytes),
                    format_utc_ms(entry.completed_at_ms)
                )
            })
            .collect()
    }

    /// The storage path under an application data directory.
    pub fn default_path(data_dir: &Path) -> PathBuf {
        data_dir
            .join("native-gui")
            .join("download-manager")
            .join("completed.json")
    }

    /// Loads the list; missing/unreadable/foreign-version files yield empty.
    pub fn load(file: &Path) -> Self {
        let json = match fs::read_to_string(file) {
            Ok(json) => json,
            Err(_) => return Self::default(),
        };
        match serde_json::from_str::<CompletedSchema>(&json) {
            Ok(schema) if schema.version == 1 => Self {
                entries: schema
                    .entries
                    .into_iter()
                    .take(MAX_COMPLETED)
                    .map(|entry| CompletedEntry {
                        url: entry.url,
                        file_name: entry.file_name,
                        bytes: entry.bytes,
                        completed_at_ms: entry.completed_at_ms,
                    })
                    .collect(),
            },
            _ => Self::default(),
        }
    }

    /// Atomically writes the list (temp file + rename, creates parents).
    pub fn save(&self, file: &Path) -> io::Result<()> {
        let schema = CompletedSchema {
            version: 1,
            entries: self
                .entries
                .iter()
                .map(|entry| CompletedEntrySchema {
                    url: entry.url.clone(),
                    file_name: entry.file_name.clone(),
                    bytes: entry.bytes,
                    completed_at_ms: entry.completed_at_ms,
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&schema)
            .map_err(|error| io::Error::other(error.to_string()))?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        rename_with_retry(&tmp, file)
    }
}

// ---------------------------------------------------------------------------
// Worker run
// ---------------------------------------------------------------------------

/// Widgets one run keeps up to date through the proxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunTargets {
    /// Completed-downloads list (`DataList`).
    pub list: WidgetId,
    /// Status label.
    pub status: WidgetId,
    /// Progress bar (0-100; stays 0 while the size is unknown).
    pub progress: WidgetId,
}

/// Everything one worker run needs besides the transport and proxy.
#[derive(Debug, Clone)]
pub struct RunConfig {
    /// URL to fetch.
    pub url: String,
    /// Folder the finished file lands in.
    pub dest_dir: PathBuf,
    /// Persisted completed-downloads JSON path.
    pub log_path: PathBuf,
    /// Widgets the worker updates through the proxy.
    pub targets: RunTargets,
}

/// Terminal result of one run (also returned by [`RunHandle::join`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunOutcome {
    /// Body stored at `path`.
    Completed {
        /// Final file path.
        path: PathBuf,
        /// Bytes written.
        bytes: u64,
        /// Stored file name.
        file_name: String,
    },
    /// Cancelled cooperatively; the partial file was removed.
    Cancelled {
        /// Bytes received before cancellation.
        received: u64,
        /// Intended file name.
        file_name: String,
    },
    /// Failed; the partial file was removed.
    Failed {
        /// Failure detail.
        message: String,
        /// Bytes received before the failure.
        received: u64,
        /// Intended file name.
        file_name: String,
    },
}

/// Token + join handle for one running download.
pub struct RunHandle {
    /// Cancellation token (also the id carried by the task events).
    pub token: TaskToken,
    join: Option<JoinHandle<RunOutcome>>,
}

impl RunHandle {
    /// Requests cooperative cancellation.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Waits for the worker and returns its outcome.
    pub fn join(mut self) -> Option<RunOutcome> {
        self.join.take().and_then(|join| join.join().ok())
    }

    /// Cancels and waits (window close / test teardown).
    pub fn stop(self) {
        self.cancel();
        let _ = self.join();
    }
}

/// Spawns one download on a worker thread.
pub fn spawn_download(
    transport: Box<dyn Transport>,
    config: RunConfig,
    proxy: UiProxy,
) -> RunHandle {
    let token = proxy.start_task();
    let worker_token = token.clone();
    let join = thread::spawn(move || {
        let mut transport = transport;
        run_download(transport.as_mut(), config, &proxy, &worker_token)
    });
    RunHandle {
        token,
        join: Some(join),
    }
}

enum LoopEnd {
    Completed,
    Cancelled,
    Transport(TransportError),
    Io(io::Error),
}

/// Runs one download to completion on the calling thread.
///
/// Intermediate samples are lossy; the final status/rows/value and the
/// `Finished`/`Failed` token are posted losslessly. A cancelled run reports
/// `Finished` (the [`native_gui::TaskEvent`] contract: the status text
/// distinguishes it), a failed run reports `Failed`.
pub fn run_download(
    transport: &mut dyn Transport,
    config: RunConfig,
    proxy: &UiProxy,
    token: &TaskToken,
) -> RunOutcome {
    let screenshot_mode = std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some();
    run_download_with(transport, config, proxy, token, screenshot_mode)
}

/// [`run_download`] with screenshot mode passed in. In screenshot mode a run
/// with a known size reports [`SCREENSHOT_HOLD_PERCENT`] of it as soon as the
/// response arrives, without reading the body, and waits to be cancelled.
pub fn run_download_with(
    transport: &mut dyn Transport,
    config: RunConfig,
    proxy: &UiProxy,
    token: &TaskToken,
    screenshot_mode: bool,
) -> RunOutcome {
    let RunConfig {
        url,
        dest_dir,
        log_path,
        targets,
    } = config;
    let file_name = file_name_for_url(&url);

    let _ = proxy.set_text(targets.status, connecting_line(&file_name));

    if let Err(error) = fs::create_dir_all(&dest_dir) {
        let message = format!("destination folder: {error}");
        post_outcome(
            proxy,
            token,
            targets,
            failed_line(&file_name, &message, 0),
            0,
            None,
            Some(message.clone()),
        );
        return RunOutcome::Failed {
            message,
            received: 0,
            file_name,
        };
    }

    let mut stream = match transport.get(&url) {
        Ok(stream) => stream,
        Err(error) => {
            let message = error.to_string();
            post_outcome(
                proxy,
                token,
                targets,
                failed_line(&file_name, &message, 0),
                0,
                None,
                Some(message.clone()),
            );
            return RunOutcome::Failed {
                message,
                received: 0,
                file_name,
            };
        }
    };

    let destination = dest_dir.join(unique_name(&dest_dir, &file_name));
    let part = part_path(&destination);
    let mut file = match File::create(&part) {
        Ok(file) => file,
        Err(error) => {
            let message = format!("could not create {}: {error}", part.display());
            post_outcome(
                proxy,
                token,
                targets,
                failed_line(&file_name, &message, 0),
                0,
                None,
                Some(message.clone()),
            );
            return RunOutcome::Failed {
                message,
                received: 0,
                file_name,
            };
        }
    };

    let total = stream.total_bytes();
    let hold_at = screenshot_hold_bytes(screenshot_mode, total);
    let mut received: u64 = 0;
    let mut last_sample_bytes: u64 = 0;
    let mut last_sample_percent = Some(0);

    let end = loop {
        if token.is_cancelled() {
            break LoopEnd::Cancelled;
        }
        if let Some(hold) = hold_at {
            // Screenshot mode: report the fixed quarter right away instead of
            // racing the transfer, then wait to be cancelled. Nothing here
            // depends on how fast the body arrives.
            received = hold;
            let percent = percent(received, total);
            let _ = proxy.set_text(targets.status, running_line(&file_name, received, total));
            if let Some(percent) = percent {
                let _ = proxy.set_value(targets.progress, percent);
                let _ = proxy.progress(token, f64::from(percent));
            }
            while !token.is_cancelled() {
                thread::sleep(Duration::from_millis(25));
            }
            break LoopEnd::Cancelled;
        }
        let chunk = match stream.read_chunk() {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break LoopEnd::Completed,
            Err(error) => break LoopEnd::Transport(error),
        };
        // Cancellation landed while the read was in flight: discard the
        // chunk so the reported byte count is exact.
        if token.is_cancelled() {
            break LoopEnd::Cancelled;
        }
        if let Err(error) = file.write_all(&chunk) {
            break LoopEnd::Io(error);
        }
        received += chunk.len() as u64;
        let percent = percent(received, total);
        if should_sample(received, last_sample_bytes, percent, last_sample_percent) {
            last_sample_bytes = received;
            last_sample_percent = percent;
            let _ = proxy.set_text(targets.status, running_line(&file_name, received, total));
            if let Some(percent) = percent {
                let _ = proxy.set_value(targets.progress, percent);
                let _ = proxy.progress(token, f64::from(percent));
            }
        }
    };

    // Close the `.part` handle before renaming or removing it on desktop OSes;
    // `std::fs::File` does not implement `Drop` on wasm32.
    #[cfg(not(target_arch = "wasm32"))]
    drop(file);

    match end {
        LoopEnd::Completed => {
            if let Err(error) = rename_with_retry(&part, &destination) {
                let message = format!("could not finalize {}: {error}", destination.display());
                let _ = fs::remove_file(&part);
                post_outcome(
                    proxy,
                    token,
                    targets,
                    failed_line(&file_name, &message, received),
                    percent(received, total).unwrap_or(0),
                    None,
                    Some(message.clone()),
                );
                return RunOutcome::Failed {
                    message,
                    received,
                    file_name,
                };
            }
            let mut log = CompletedLog::load(&log_path);
            log.record(CompletedEntry {
                url,
                file_name: file_name.clone(),
                bytes: received,
                completed_at_ms: completion_stamp_ms(),
            });
            let status = match log.save(&log_path) {
                Ok(()) => completed_line(&file_name, received),
                Err(error) => format!(
                    "{} (history not saved: {error})",
                    completed_line(&file_name, received)
                ),
            };
            post_outcome(proxy, token, targets, status, 100, Some(log.rows()), None);
            RunOutcome::Completed {
                path: destination,
                bytes: received,
                file_name,
            }
        }
        LoopEnd::Cancelled => {
            let _ = fs::remove_file(&part);
            post_outcome(
                proxy,
                token,
                targets,
                cancelled_line(&file_name, received, total),
                percent(received, total).unwrap_or(0),
                None,
                None,
            );
            RunOutcome::Cancelled {
                received,
                file_name,
            }
        }
        LoopEnd::Transport(error) => {
            let _ = fs::remove_file(&part);
            let message = error.to_string();
            post_outcome(
                proxy,
                token,
                targets,
                failed_line(&file_name, &message, received),
                percent(received, total).unwrap_or(0),
                None,
                Some(message.clone()),
            );
            RunOutcome::Failed {
                message,
                received,
                file_name,
            }
        }
        LoopEnd::Io(error) => {
            let _ = fs::remove_file(&part);
            let message = format!("write failed: {error}");
            post_outcome(
                proxy,
                token,
                targets,
                failed_line(&file_name, &message, received),
                percent(received, total).unwrap_or(0),
                None,
                Some(message.clone()),
            );
            RunOutcome::Failed {
                message,
                received,
                file_name,
            }
        }
    }
}

/// Posts the lossless final commit: status text, progress value, optional
/// list rows, then exactly one lifecycle token.
#[allow(clippy::too_many_arguments)]
fn post_outcome(
    proxy: &UiProxy,
    token: &TaskToken,
    targets: RunTargets,
    status: String,
    progress_value: i32,
    rows: Option<Vec<String>>,
    failure: Option<String>,
) {
    let _ = proxy.send_lossless(
        TaskCommand::SetText {
            widget_id: targets.status,
            text: status,
        },
        LOSSLESS_TIMEOUT,
    );
    let _ = proxy.send_lossless(
        TaskCommand::SetValue {
            widget_id: targets.progress,
            value: progress_value,
        },
        LOSSLESS_TIMEOUT,
    );
    if let Some(rows) = rows {
        let _ = proxy.send_lossless(
            TaskCommand::SetDataListItems {
                widget_id: targets.list,
                items: rows,
            },
            LOSSLESS_TIMEOUT,
        );
    }
    match failure {
        Some(message) => {
            let _ = proxy.fail_lossless(token, message, LOSSLESS_TIMEOUT);
        }
        None => {
            let _ = proxy.finish_lossless(token, LOSSLESS_TIMEOUT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_handles_unknown_empty_and_clamped_totals() {
        assert_eq!(percent(0, None), None);
        assert_eq!(percent(50, Some(0)), Some(100));
        assert_eq!(percent(0, Some(200)), Some(0));
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(250, Some(200)), Some(100));
    }

    #[test]
    fn sampling_fires_on_byte_buckets_or_percent_changes() {
        // Within the bucket and no percent change: no sample.
        assert!(!should_sample(1024, 0, Some(1), Some(1)));
        // Exactly at the bucket boundary: sample.
        assert!(should_sample(COALESCE_BYTES, 0, Some(12), Some(12)));
        // One byte earlier with an unchanged readout: no sample.
        assert!(!should_sample(COALESCE_BYTES - 1, 0, Some(12), Some(12)));
        // First sample after the opening 0% post: the readout changed.
        assert!(should_sample(COALESCE_BYTES, 0, Some(12), None));
        // Percent changed inside the bucket: sample.
        assert!(should_sample(512, 0, Some(25), Some(12)));
    }

    #[test]
    fn byte_formatting_uses_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MiB");
        assert_eq!(format_bytes(1024 * 1024 - 1), "1023.9 KiB");
    }

    #[test]
    fn utc_formatting_matches_known_epochs() {
        assert_eq!(format_utc_ms(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_utc_ms(951_782_400_000), "2000-02-29 00:00 UTC");
        assert_eq!(format_utc_ms(1_000_000_000_000), "2001-09-09 01:46 UTC");
        assert_eq!(format_utc_ms(1_700_000_000_000), "2023-11-14 22:13 UTC");
    }

    #[test]
    fn screenshot_mode_holds_a_known_download_at_a_quarter() {
        assert_eq!(
            screenshot_hold_bytes(true, Some(20 * 1024 * 1024)),
            Some(5 * 1024 * 1024)
        );
        assert_eq!(screenshot_hold_bytes(true, None), None);
        assert_eq!(screenshot_hold_bytes(true, Some(0)), None);
        assert_eq!(screenshot_hold_bytes(false, Some(1000)), None);
        assert_eq!(
            running_line("payload-1.bin", 5 * 1024 * 1024, Some(20 * 1024 * 1024)),
            "Downloading payload-1.bin — 25% (5.0 MiB of 20.0 MiB)"
        );
    }

    #[test]
    fn demo_listener_prefers_a_free_port_and_falls_back_when_busy() {
        let probe = TcpListener::bind(("127.0.0.1", 0)).expect("probe bind");
        let free = probe.local_addr().expect("probe addr").port();
        drop(probe);
        let first = bind_demo_listener(Some(free)).expect("free port binds");
        assert_eq!(first.local_addr().expect("addr").port(), free);
        let second = bind_demo_listener(Some(free)).expect("busy port falls back");
        assert_ne!(second.local_addr().expect("addr").port(), free);
    }

    #[test]
    fn screenshot_mode_stamps_a_fixed_completion_time() {
        assert_eq!(completion_stamp_for(true), SCREENSHOT_COMPLETED_AT_MS);
        assert_eq!(
            format_utc_ms(SCREENSHOT_COMPLETED_AT_MS),
            "2026-01-15 09:30 UTC"
        );
        assert!(completion_stamp_for(false) > SCREENSHOT_COMPLETED_AT_MS);
    }

    #[test]
    fn file_names_sanitize_urls_and_reserved_names() {
        assert_eq!(file_name_for_url("http://x/a/b.bin?q=1#frag"), "b.bin");
        assert_eq!(file_name_for_url("http://x/trailing/"), "download.bin");
        assert_eq!(file_name_for_url("not a url"), "not_a_url");
        assert_eq!(sanitize_file_name("re:port?.txt"), "re_port_.txt");
        assert_eq!(sanitize_file_name(".."), "");
        assert_eq!(sanitize_file_name("CON"), "file-CON");
        assert_eq!(sanitize_file_name("nul.txt"), "file-nul.txt");
    }

    #[test]
    fn unique_name_never_clashes() {
        let dir = std::env::temp_dir().join(format!("native_gui_dl_unique_{}", now_ms()));
        fs::create_dir_all(&dir).expect("scratch dir");
        assert_eq!(unique_name(&dir, "a.bin"), "a.bin");
        fs::write(dir.join("a.bin"), b"one").expect("first file");
        assert_eq!(unique_name(&dir, "a.bin"), "a-1.bin");
        fs::write(dir.join("a-1.bin"), b"two").expect("second file");
        assert_eq!(unique_name(&dir, "a.bin"), "a-2.bin");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn part_path_keeps_the_extension() {
        assert_eq!(
            part_path(Path::new("C:/downloads/a.bin")),
            PathBuf::from("C:/downloads/a.bin.part")
        );
    }

    #[test]
    fn completed_log_round_trips_and_caps() {
        let dir = std::env::temp_dir().join(format!("native_gui_dl_log_{}", now_ms()));
        let file = dir.join("completed.json");

        let mut log = CompletedLog::default();
        log.record(CompletedEntry {
            url: "http://x/a.bin".to_owned(),
            file_name: "a.bin".to_owned(),
            bytes: 2048,
            completed_at_ms: 0,
        });
        log.record(CompletedEntry {
            url: "http://x/a.bin".to_owned(),
            file_name: "a.bin".to_owned(),
            bytes: 4096,
            completed_at_ms: 60_000,
        });
        assert_eq!(log.entries().len(), 1, "same url+file replaces");
        assert_eq!(log.entries()[0].bytes, 4096);
        assert_eq!(
            log.rows(),
            vec!["a.bin — 4.0 KiB — 1970-01-01 00:01 UTC".to_owned()]
        );

        for index in 0..MAX_COMPLETED + 5 {
            log.record(CompletedEntry {
                url: format!("http://x/{index}.bin"),
                file_name: format!("{index}.bin"),
                bytes: index as u64,
                completed_at_ms: index as u64 * 1000,
            });
        }
        assert_eq!(log.entries().len(), MAX_COMPLETED);

        log.save(&file).expect("save");
        let loaded = CompletedLog::load(&file);
        assert_eq!(loaded, log);
        assert_eq!(
            CompletedLog::load(&dir.join("missing.json")),
            CompletedLog::default()
        );

        fs::write(&file, "{\"version\": 99, \"entries\": []}").expect("foreign version");
        assert_eq!(CompletedLog::load(&file), CompletedLog::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scripted_transport_replays_plans_in_order() {
        let mut transport = ScriptedTransport::new(vec![
            ScriptPlan::chunks(vec![b"aaa".to_vec()]),
            ScriptPlan::new(
                None,
                vec![
                    ScriptStep::Chunk(b"bb".to_vec()),
                    ScriptStep::Fail("boom".to_owned()),
                ],
            ),
        ]);

        let mut first = transport.get("http://x/1").expect("first plan");
        assert_eq!(first.total_bytes(), Some(3));
        assert_eq!(first.read_chunk().expect("chunk"), Some(b"aaa".to_vec()));
        assert_eq!(first.read_chunk().expect("eof"), None);

        let mut second = transport.get("http://x/2").expect("second plan");
        assert_eq!(second.total_bytes(), None);
        assert_eq!(second.read_chunk().expect("chunk"), Some(b"bb".to_vec()));
        assert!(second.read_chunk().is_err());

        assert!(transport.get("http://x/3").is_err(), "exhausted transport");
    }

    #[test]
    fn gate_blocks_until_released() {
        let (handle, gate) = stream_gate();
        let mut stream = ScriptedStream {
            total: None,
            steps: vec![ScriptStep::Chunk(b"x".to_vec())].into(),
            gate: Some(gate),
        };
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            assert!(handle.release());
        });
        assert_eq!(
            stream.read_chunk().expect("gated chunk"),
            Some(b"x".to_vec())
        );
        release.join().expect("release thread");
    }
}
