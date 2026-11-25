//! Bounded log-viewer foundation, not a shipped native live-tail application.
//!
#![allow(dead_code)]
//! Records are newline terminated; whitespace-prefixed lines continue the
//! previous record. EOF keeps an unfinished physical line for the next poll.
//! Oversized/invalid UTF-8 lines are rejected, not lossily decoded. Continuations
//! exceeding the entry budget mark the retained entry incomplete.
//!
//! The std-only source detects shorter files and changed creation-time/prefix
//! fingerprints. Portable verified file identity (B-738) is supported via
//! `FileIdentity` (device + inode on Unix, volume + file index on Windows).
//! No native shell is supplied until portable end-of-viewport/anchor guarantees land (B-737).
//! Worker cancellation interrupts its condition-variable wait, not an OS file
//! read/open. The small-file lane does not certify hung network filesystems or
//! a pathname replaced with a special file between metadata and open.
//!
//! Large files are windowed, never slurped: open (and every reset) seeds from
//! the tail by scanning backward in `READ_BYTES` chunks for enough newlines to
//! fill the ring, then follows from there. `Nav` re-windows by seeking (start,
//! older page, newer page, follow tail). Only the ring, one read chunk, one
//! backward-scan chunk, and `RING_ENTRIES` line-start offsets are retained;
//! there is no whole-file read, line index, or mmap. Filters apply to the
//! loaded window only.

pub mod identity;
pub use identity::FileIdentity;
pub mod shell;

use std::collections::VecDeque;
use std::fs::{File, Metadata};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TrySendError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

pub const ENTRY_BYTES: usize = 4096;
pub const READ_BYTES: usize = 4096;
pub const RING_ENTRIES: usize = 256;
pub const QUEUED_FRAMES: usize = 128;
pub const FILTER_BYTES: usize = 256;
const PREFIX_BYTES: usize = 64;

/// Replaces C0 control characters (except `\t` and `\n`) and DEL with visible
/// symbols from Unicode Control Pictures (U+2400 block) or U+FFFD (B-1455).
pub fn sanitize_c0_char(c: char) -> char {
    match c {
        '\t' | '\n' => c,
        '\x00'..='\x1f' => char::from_u32(0x2400 + c as u32).unwrap_or('\u{FFFD}'),
        '\x7f' => '\u{2421}', // ␡
        _ => c,
    }
}

/// Sanitizes a log line so that embedded NUL bytes and C0 control characters are
/// replaced by visible symbols, preventing backend rejection (e.g. B-1160 / B-1455).
pub fn sanitize_line(text: &str) -> String {
    if !text
        .chars()
        .any(|c| (c.is_ascii_control() && c != '\t' && c != '\n') || c == '\0')
    {
        return text.to_string();
    }
    text.chars().map(sanitize_c0_char).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warn,
    Error,
}

impl Severity {
    fn classify(text: &str) -> Self {
        let word = text.split_whitespace().next().unwrap_or("");
        match word {
            "ERROR" | "[ERROR]" => Self::Error,
            "WARN" | "[WARN]" | "WARNING" => Self::Warn,
            _ => Self::Info,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    Line {
        epoch: u64,
        text: String,
    },
    Rejected {
        epoch: u64,
        reason: &'static str,
    },
    Reset {
        epoch: u64,
        partial_bytes: usize,
    },
    /// The source re-windowed (navigation); retained rows belong to the old window.
    Window {
        epoch: u64,
        start: u64,
        following: bool,
    },
}

/// Navigation request that re-windows a source by seeking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// First `RING_ENTRIES` complete lines from byte 0.
    Start,
    /// The `RING_ENTRIES` lines before the current window start.
    Older,
    /// The `RING_ENTRIES` lines after the current window end.
    Newer,
    /// Re-seed from EOF and keep following appended lines.
    FollowTail,
}

/// Byte window currently shown from the source file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    pub file_len: u64,
    /// Start of the oldest retained line.
    pub start: u64,
    /// End of the newest complete line consumed.
    pub end: u64,
    pub following: bool,
    pub lines: usize,
}

#[derive(Clone, Debug)]
pub struct Envelope {
    pub generation: u64,
    pub sequence: u64,
    pub frame: Frame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub epoch: u64,
    pub severity: Severity,
    pub text: String,
    pub incomplete: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub evicted: u64,
    pub rejected_lines: u64,
    pub oversized_continuations: u64,
    pub queue_dropped: u64,
    pub stale: u64,
    pub resets: u64,
    pub discarded_partial_bytes: u64,
}

#[derive(Debug)]
pub struct Model {
    generation: u64,
    last_sequence: Option<u64>,
    next_id: u64,
    rows: VecDeque<Entry>,
    visible: Vec<u64>,
    filter: String,
    severity: Option<Severity>,
    selected: Option<u64>,
    can_continue: bool,
    pub counters: Counters,
    pub notice: Option<String>,
}

impl Model {
    pub fn new(generation: u64) -> Self {
        Self {
            generation,
            last_sequence: None,
            next_id: 1,
            rows: VecDeque::new(),
            visible: Vec::new(),
            filter: String::new(),
            severity: None,
            selected: None,
            can_continue: false,
            counters: Counters::default(),
            notice: None,
        }
    }

    pub fn change_source(&mut self, generation: u64) -> io::Result<()> {
        if generation <= self.generation {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "generation must increase",
            ));
        }
        self.generation = generation;
        self.last_sequence = None;
        self.rows.clear();
        self.visible.clear();
        self.selected = None;
        self.can_continue = false;
        self.counters.queue_dropped = 0;
        self.notice = None;
        Ok(())
    }

    pub fn apply(&mut self, envelope: Envelope) {
        if envelope.generation != self.generation
            || self
                .last_sequence
                .is_some_and(|last| envelope.sequence <= last)
        {
            self.counters.stale += 1;
            return;
        }
        let expected = self.last_sequence.map_or(0, |last| last + 1);
        if envelope.sequence != expected {
            self.mark_incomplete();
            self.can_continue = false;
            self.notice =
                Some("Queue gap: subsequent continuation starts a new incomplete entry".into());
        }
        self.last_sequence = Some(envelope.sequence);
        match envelope.frame {
            Frame::Reset { partial_bytes, .. } => {
                if partial_bytes > 0 {
                    self.mark_incomplete();
                }
                self.can_continue = false;
                self.counters.resets += 1;
                self.counters.discarded_partial_bytes += partial_bytes as u64;
                self.notice = Some(format!(
                    "Source reset; discarded {partial_bytes} partial bytes"
                ));
            }
            Frame::Window {
                start, following, ..
            } => {
                self.rows.clear();
                self.visible.clear();
                self.selected = None;
                self.can_continue = false;
                self.notice = Some(if following {
                    format!("Following tail from byte {start}")
                } else {
                    format!("Showing window from byte {start}")
                });
            }
            Frame::Rejected { reason, .. } => {
                self.mark_incomplete();
                self.can_continue = false;
                self.counters.rejected_lines += 1;
                self.notice = Some(reason.into());
            }
            Frame::Line { epoch, text } => {
                let text = sanitize_line(&text);
                if text.len() > ENTRY_BYTES {
                    self.mark_incomplete();
                    self.can_continue = false;
                    self.counters.rejected_lines += 1;
                    self.notice = Some("Entry exceeds byte limit".into());
                    return;
                }
                let continuation = text.starts_with(char::is_whitespace);
                if continuation
                    && self.can_continue
                    && self.rows.back().is_some_and(|entry| entry.epoch == epoch)
                {
                    let entry = self.rows.back_mut().expect("checked above");
                    if entry.text.len() + 1 + text.len() <= ENTRY_BYTES {
                        entry.text.push('\n');
                        entry.text.push_str(&text);
                    } else {
                        entry.incomplete = true;
                        self.counters.oversized_continuations += 1;
                        self.notice =
                            Some("Continuation omitted: entry byte budget reached".into());
                    }
                } else {
                    if self.rows.len() == RING_ENTRIES {
                        let evicted = self.rows.pop_front().expect("full ring").id;
                        self.counters.evicted += 1;
                        if self.selected == Some(evicted) {
                            self.selected = None;
                            self.notice = Some(format!("Selected entry {evicted} evicted"));
                        }
                    }
                    self.rows.push_back(Entry {
                        id: self.next_id,
                        epoch,
                        severity: Severity::classify(&text),
                        text,
                        incomplete: continuation,
                    });
                    self.next_id += 1;
                    self.can_continue = true;
                }
                self.rebuild_visible();
            }
        }
    }

    pub fn set_filter(&mut self, literal: &str, severity: Option<Severity>) -> io::Result<()> {
        if literal.len() > FILTER_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "filter exceeds byte limit",
            ));
        }
        self.filter = literal.into();
        self.severity = severity;
        self.rebuild_visible();
        Ok(())
    }

    fn rebuild_visible(&mut self) {
        self.visible = self
            .rows
            .iter()
            .filter(|entry| {
                self.severity
                    .is_none_or(|severity| severity == entry.severity)
                    && entry.text.contains(&self.filter)
            })
            .map(|entry| entry.id)
            .collect();
    }

    fn mark_incomplete(&mut self) {
        if let Some(entry) = self.rows.back_mut() {
            entry.incomplete = true;
        }
    }

    pub fn rows(&self) -> &VecDeque<Entry> {
        &self.rows
    }
    pub fn visible_ids(&self) -> &[u64] {
        &self.visible
    }
    pub fn selected(&self) -> Option<&Entry> {
        self.rows
            .iter()
            .find(|entry| Some(entry.id) == self.selected)
    }

    /// Returns the currently selected entry only if it passes active filters.
    pub fn selected_visible(&self) -> Option<&Entry> {
        self.selected()
            .filter(|entry| self.visible.contains(&entry.id))
    }

    pub fn select_visible(&mut self, index: Option<usize>) -> io::Result<()> {
        self.selected = match index {
            None => None,
            Some(index) => Some(*self.visible.get(index).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "selection index out of range")
            })?),
        };
        Ok(())
    }

    pub fn copy_details(&self) -> io::Result<String> {
        let entry = self
            .selected()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no retained selection"))?;
        Ok(if entry.incomplete {
            format!("[INCOMPLETE entry {}]\n{}", entry.id, entry.text)
        } else {
            entry.text.clone()
        })
    }

    pub fn retained_text_bytes(&self) -> usize {
        self.rows.iter().map(|entry| entry.text.len()).sum()
    }
}

pub struct TailSource {
    path: PathBuf,
    file: File,
    identity: Option<FileIdentity>,
    verify_identity: bool,
    created: Option<SystemTime>,
    prefix: Vec<u8>,
    offset: u64,
    epoch: u64,
    partial: Vec<u8>,
    line_bytes: usize,
    oversized: bool,
    /// Remaining complete lines to read in a browse window; `None` follows.
    budget: Option<usize>,
    /// Start offsets of retained lines (bounded by `RING_ENTRIES`).
    line_starts: VecDeque<u64>,
    window_end: u64,
    /// Snapshot boundary for loading a window (not a limit on live following).
    fill_end: u64,
    file_len: u64,
    bytes_read: u64,
}

/// Walk backward in fixed-size chunks to locate the last `lines` complete
/// physical lines before `end`, including any unterminated suffix. Even a
/// pathological long line uses constant memory; no full-file index is built.
fn scan_back(file: &mut File, end: u64, lines: usize, read: &mut u64) -> io::Result<u64> {
    let mut pos = end;
    let mut found = 0;
    let mut chunk = [0u8; READ_BYTES];
    while pos > 0 {
        let from = pos.saturating_sub(READ_BYTES as u64);
        let len = (pos - from) as usize;
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(&mut chunk[..len])?;
        *read += len as u64;
        for i in (0..len).rev() {
            if chunk[i] == b'\n' {
                if found == lines {
                    return Ok(from + i as u64 + 1);
                }
                found += 1;
            }
        }
        pos = from;
    }
    Ok(0)
}

fn regular_file(path: &Path) -> io::Result<(File, Metadata)> {
    // Reject special files before opening: a FIFO open could block cancellation.
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "source must be a regular file",
        ));
    }
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "opened source is not a regular file",
        ));
    }
    Ok((file, metadata))
}

fn prefix(file: &mut File, size: usize, read: &mut u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = vec![0; size];
    let mut used = 0;
    while used < size {
        let count = file.read(&mut bytes[used..])?;
        if count == 0 {
            break;
        }
        used += count;
    }
    bytes.truncate(used);
    *read += used as u64;
    Ok(bytes)
}

impl TailSource {
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        Self::open_internal(path.into(), false)
    }

    pub fn open_verified(path: impl Into<PathBuf>) -> io::Result<Self> {
        Self::open_internal(path.into(), true)
    }

    fn open_internal(path: PathBuf, verify: bool) -> io::Result<Self> {
        let (mut file, metadata) = regular_file(&path)?;
        let mut bytes_read = 0;
        let prefix = prefix(&mut file, PREFIX_BYTES, &mut bytes_read)?;
        let identity = if verify {
            FileIdentity::from_file(&file)
                .ok()
                .filter(|id| id.is_supported())
        } else {
            None
        };
        let verify_identity = verify && identity.is_some();
        let mut source = Self {
            path,
            file,
            identity,
            verify_identity,
            created: metadata.created().ok(),
            prefix,
            offset: 0,
            epoch: 0,
            partial: Vec::with_capacity(ENTRY_BYTES),
            line_bytes: 0,
            oversized: false,
            budget: None,
            line_starts: VecDeque::with_capacity(RING_ENTRIES),
            window_end: 0,
            fill_end: metadata.len(),
            file_len: metadata.len(),
            bytes_read,
        };
        source.seed_tail()?;
        Ok(source)
    }

    /// Clear line state and start reading complete lines at `start`.
    fn rewind(&mut self, start: u64, budget: Option<usize>) {
        self.offset = start;
        self.window_end = start;
        self.partial.clear();
        self.line_bytes = 0;
        self.oversized = false;
        self.fill_end = self.file_len;
        self.budget = budget;
        self.line_starts.clear();
    }

    /// Position at the last `RING_ENTRIES` complete lines (plus any partial).
    fn seed_tail(&mut self) -> io::Result<()> {
        let end = self.file.metadata()?.len();
        self.file_len = end;
        let start = scan_back(&mut self.file, end, RING_ENTRIES, &mut self.bytes_read)?;
        self.rewind(start, None);
        Ok(())
    }

    /// Re-window by seeking. Returns the frame that tells the model to clear.
    pub fn navigate(&mut self, nav: Nav) -> io::Result<Frame> {
        self.file_len = self.file.metadata()?.len();
        match nav {
            Nav::FollowTail => self.seed_tail()?,
            Nav::Start => self.rewind(0, Some(RING_ENTRIES)),
            Nav::Older => {
                let end = self.window().start;
                let start = scan_back(&mut self.file, end, RING_ENTRIES, &mut self.bytes_read)?;
                self.rewind(start, Some(RING_ENTRIES));
                if end > 0 {
                    self.fill_end = end;
                }
            }
            Nav::Newer => {
                let end = self.window_end.min(self.file_len);
                if end == self.file_len {
                    // At EOF keep the last page instead of clearing it.
                    let start = self.window().start.min(end);
                    self.rewind(start, Some(RING_ENTRIES));
                    self.fill_end = end;
                } else {
                    self.rewind(end, Some(RING_ENTRIES));
                }
            }
        }
        self.epoch += 1;
        Ok(Frame::Window {
            epoch: self.epoch,
            start: self.offset,
            following: self.budget.is_none(),
        })
    }

    /// Current byte window; computed from bounded bookkeeping only.
    pub fn window(&self) -> WindowInfo {
        WindowInfo {
            file_len: self.file_len,
            start: self.line_starts.front().copied().unwrap_or(self.window_end),
            end: self.window_end,
            following: self.budget.is_none(),
            lines: self.line_starts.len(),
        }
    }

    /// True while the initial tail or a requested window is still loading.
    pub fn filling(&self) -> bool {
        self.budget != Some(0) && self.offset < self.fill_end
    }

    /// Total bytes read from disk by this source (open, scans, polls, prefixes).
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    pub fn identity_verified(&self) -> bool {
        self.verify_identity && self.identity.is_some()
    }

    pub fn file_identity(&self) -> Option<FileIdentity> {
        self.identity
    }

    pub fn partial_bytes(&self) -> usize {
        self.partial.len()
    }

    pub fn poll(&mut self) -> io::Result<Vec<Frame>> {
        let (mut candidate, metadata) = regular_file(&self.path)?;
        let current_prefix = prefix(&mut candidate, self.prefix.len(), &mut self.bytes_read)?;
        let created = metadata.created().ok();
        let prefix_changed = current_prefix != self.prefix;

        let reset = if self.identity_verified() {
            let candidate_id = FileIdentity::from_file(&candidate).ok();
            let identity_changed = candidate_id.is_none() || candidate_id != self.identity;
            let truncated = metadata.len() < self.file_len;
            identity_changed || truncated || prefix_changed
        } else {
            metadata.len() < self.file_len
                || prefix_changed
                || (created.is_some() && self.created.is_some() && created != self.created)
        };
        let mut frames = Vec::new();
        if reset {
            self.epoch += 1;
            frames.push(Frame::Reset {
                epoch: self.epoch,
                partial_bytes: self.line_bytes,
            });
            self.created = created;
            if self.verify_identity {
                self.identity = FileIdentity::from_file(&candidate)
                    .ok()
                    .filter(|id| id.is_supported());
            }
            self.prefix = prefix(&mut candidate, PREFIX_BYTES, &mut self.bytes_read)?;
            self.file = candidate;
            // Re-seed from the new tail; never replay a vanished prefix.
            self.seed_tail()?;
        }
        self.file_len = metadata.len();
        if self.budget == Some(0) {
            return Ok(frames);
        }
        self.file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = [0; READ_BYTES];
        let limit = if self.budget.is_some() {
            self.fill_end
                .saturating_sub(self.offset)
                .min(READ_BYTES as u64) as usize
        } else {
            READ_BYTES
        };
        let count = self.file.read(&mut bytes[..limit])?;
        self.bytes_read += count as u64;
        let chunk_start = self.offset;
        self.offset += count as u64;
        // Extend only through already consumed bytes, never an unconsumed suffix.
        if self.prefix.len() < PREFIX_BYTES {
            let size = PREFIX_BYTES.min(self.offset as usize);
            self.prefix = prefix(&mut self.file, size, &mut self.bytes_read)?;
        }
        for (index, byte) in bytes[..count].iter().enumerate() {
            if *byte == b'\n' {
                if self.oversized {
                    frames.push(Frame::Rejected {
                        epoch: self.epoch,
                        reason: "Physical line exceeds byte limit",
                    });
                } else {
                    if self.partial.last() == Some(&b'\r') {
                        self.partial.pop();
                    }
                    match String::from_utf8(std::mem::take(&mut self.partial)) {
                        Ok(text) => frames.push(Frame::Line {
                            epoch: self.epoch,
                            text: sanitize_line(&text),
                        }),
                        Err(_) => frames.push(Frame::Rejected {
                            epoch: self.epoch,
                            reason: "Invalid UTF-8 physical line",
                        }),
                    }
                }
                self.partial.clear();
                self.line_bytes = 0;
                self.oversized = false;
                let next = chunk_start + index as u64 + 1;
                // Retain exactly one start per complete physical line.
                if self.line_starts.len() == RING_ENTRIES {
                    self.line_starts.pop_front();
                }
                self.line_starts.push_back(self.window_end);
                self.window_end = next;
                if let Some(left) = self.budget.as_mut() {
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        // Browse window full: stop exactly after this line.
                        self.offset = next;
                        break;
                    }
                }
            } else {
                self.line_bytes = self.line_bytes.saturating_add(1);
                if self.partial.len() < ENTRY_BYTES {
                    self.partial.push(*byte);
                } else {
                    self.oversized = true;
                }
            }
        }
        Ok(frames)
    }
}

#[derive(Default)]
struct Control {
    cancelled: bool,
    paused: bool,
    nav: Option<Nav>,
}

#[derive(Clone, Debug, Default)]
pub struct WorkerStatus {
    pub error: Option<String>,
    pub finished: bool,
    pub partial_bytes: usize,
    pub identity_verified: bool,
    pub paused: bool,
    pub window: WindowInfo,
    pub bytes_read: u64,
}

pub struct Worker {
    receiver: Receiver<Envelope>,
    control: Arc<(Mutex<Control>, Condvar)>,
    dropped: Arc<AtomicU64>,
    status: Arc<Mutex<WorkerStatus>>,
    alive: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    generation: u64,
}

impl Worker {
    pub fn spawn(path: PathBuf, generation: u64, interval: Duration) -> io::Result<Self> {
        Self::spawn_internal(path, generation, interval, false)
    }

    pub fn spawn_verified(path: PathBuf, generation: u64, interval: Duration) -> io::Result<Self> {
        Self::spawn_internal(path, generation, interval, true)
    }

    fn spawn_internal(
        path: PathBuf,
        generation: u64,
        interval: Duration,
        verified: bool,
    ) -> io::Result<Self> {
        if interval.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "poll interval must be positive",
            ));
        }
        let (sender, receiver) = mpsc::sync_channel(QUEUED_FRAMES);
        let control = Arc::new((Mutex::new(Control::default()), Condvar::new()));
        let dropped = Arc::new(AtomicU64::new(0));
        let status = Arc::new(Mutex::new(WorkerStatus::default()));
        let alive = Arc::new(AtomicBool::new(true));
        let worker_control = control.clone();
        let worker_dropped = dropped.clone();
        let worker_status = status.clone();
        let worker_alive = alive.clone();
        let join = thread::Builder::new()
            .name("log-tail".into())
            .spawn(move || {
                let result = (|| -> io::Result<()> {
                    let mut source = if verified {
                        TailSource::open_verified(path)?
                    } else {
                        TailSource::open(path)?
                    };
                    worker_status
                        .lock()
                        .expect("log status poisoned")
                        .identity_verified = source.identity_verified();
                    let mut sequence = 0;
                    let mut loading_window = true;
                    'poll: loop {
                        let (lock, wake) = &*worker_control;
                        let mut state = lock.lock().expect("log control poisoned");
                        // A browse window still filling keeps reading while paused.
                        while state.paused
                            && !state.cancelled
                            && state.nav.is_none()
                            && !source.filling()
                        {
                            worker_status.lock().expect("log status poisoned").paused = true;
                            state = wake.wait(state).expect("log control poisoned");
                        }
                        worker_status.lock().expect("log status poisoned").paused = false;
                        if state.cancelled {
                            return Ok(());
                        }
                        let nav = state.nav.take();
                        drop(state);
                        let mut frames = Vec::new();
                        if let Some(nav) = nav {
                            loading_window = true;
                            frames.push(source.navigate(nav)?);
                        }
                        let polled_frames = match source.poll() {
                            Ok(frames) => frames,
                            Err(e)
                                if e.kind() == io::ErrorKind::NotFound
                                    || e.kind() == io::ErrorKind::PermissionDenied =>
                            {
                                // B-1443: During log rotation (rename-then-recreate), the file is
                                // momentarily absent or locked while the new file is being written.
                                // Treat as temporarily empty so the worker thread survives the
                                // rotation gap and catches the new file on the next poll tick.
                                Vec::new()
                            }
                            Err(e) => return Err(e),
                        };
                        frames.extend(polled_frames);
                        loading_window |= frames.iter().any(|f| matches!(f, Frame::Reset { .. }));
                        let idle = frames.is_empty();
                        let mut status = worker_status.lock().expect("log status poisoned");
                        status.partial_bytes = source.partial_bytes();
                        status.identity_verified = source.identity_verified();
                        status.window = source.window();
                        status.bytes_read = source.bytes_read();
                        drop(status);
                        for frame in frames {
                            if lock.lock().expect("log control poisoned").cancelled {
                                return Ok(());
                            }
                            let envelope = Envelope {
                                generation,
                                sequence,
                                frame,
                            };
                            sequence += 1;
                            let mut pending = envelope;
                            loop {
                                match sender.try_send(pending) {
                                    Ok(()) => break,
                                    Err(TrySendError::Full(envelope)) if loading_window => {
                                        // Backpressure for finite windows: never silently lose
                                        // a page or its Window/Reset marker to the small queue.
                                        pending = envelope;
                                        let state = lock.lock().expect("log control poisoned");
                                        if state.cancelled {
                                            return Ok(());
                                        }
                                        if state.nav.is_some() {
                                            continue 'poll;
                                        }
                                        let _guard = wake
                                            .wait_timeout(
                                                state,
                                                interval.min(Duration::from_millis(20)),
                                            )
                                            .expect("log control poisoned");
                                    }
                                    Err(TrySendError::Full(_)) => {
                                        worker_dropped.fetch_add(1, Ordering::Relaxed);
                                        break;
                                    }
                                    Err(TrySendError::Disconnected(_)) => return Ok(()),
                                }
                            }
                        }
                        loading_window &= source.filling();
                        if idle {
                            let state = lock.lock().expect("log control poisoned");
                            if !state.cancelled && !state.paused && state.nav.is_none() {
                                let _guard = wake
                                    .wait_timeout(state, interval)
                                    .expect("log control poisoned");
                            }
                        }
                    }
                })();
                let mut status = worker_status.lock().expect("log status poisoned");
                if let Err(error) = result {
                    status.error = Some(error.to_string().chars().take(512).collect());
                }
                status.finished = true;
                worker_alive.store(false, Ordering::Release);
            })?;
        Ok(Self {
            receiver,
            control,
            dropped,
            status,
            alive,
            join: Some(join),
            generation,
        })
    }

    /// Pause is acknowledged at the next bounded poll; queued frames remain.
    /// The offset is retained, so resume catches up (subject to queue/ring caps).
    pub fn pause(&self, paused: bool) {
        self.control.0.lock().expect("log control poisoned").paused = paused;
        self.control.1.notify_all();
    }

    /// Ask the worker to re-window; applied at the next bounded poll, even while paused.
    pub fn navigate(&self, nav: Nav) {
        self.control.0.lock().expect("log control poisoned").nav = Some(nav);
        self.control.1.notify_all();
    }

    pub fn drain(&self, model: &mut Model, budget: usize) -> usize {
        if self.generation == model.generation {
            model.counters.queue_dropped = self.dropped.load(Ordering::Relaxed);
        }
        let mut count = 0;
        for envelope in self.receiver.try_iter().take(budget.min(QUEUED_FRAMES)) {
            model.apply(envelope);
            count += 1;
        }
        self.control.1.notify_all();
        count
    }

    pub fn status(&self) -> WorkerStatus {
        self.status.lock().expect("log status poisoned").clone()
    }

    pub fn is_running(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn cancel(&self) {
        self.control
            .0
            .lock()
            .expect("log control poisoned")
            .cancelled = true;
        self.control.1.notify_all();
    }

    pub fn stop(mut self) -> thread::Result<()> {
        self.cancel();
        self.join.take().expect("worker join handle").join()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
        if let Some(join) = self.join.take() {
            if join.join().is_err() {
                eprintln!("log-tail worker panicked during cleanup");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitizer_replaces_nul_and_c0_controls() {
        assert_eq!(sanitize_line("clean text"), "clean text");
        assert_eq!(sanitize_line("with\ttab\nnewline"), "with\ttab\nnewline");
        assert_eq!(sanitize_line("mid\0nul"), "mid\u{2400}nul");
        assert_eq!(sanitize_line("\0start"), "\u{2400}start");
        assert_eq!(sanitize_line("end\0"), "end\u{2400}");
        assert_eq!(sanitize_line("multi\0\0nul"), "multi\u{2400}\u{2400}nul");
        assert_eq!(sanitize_line("bell\x07"), "bell\u{2407}");
        assert_eq!(sanitize_line("del\x7f"), "del\u{2421}");
        assert_eq!(sanitize_line("esc\x1b"), "esc\u{241b}");
    }
}
