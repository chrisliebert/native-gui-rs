//! Backend-agnostic folder-watcher model for the folder-watcher example pair
//! (ASYNC-004).
//!
//! A worker thread streams classified filesystem changes through a
//! [`UiProxy`]; the shared [`Debouncer`] coalesces rapid repeats per path so
//! the live log shows one row per logical change, and the pump drops events
//! while paused and after teardown (stale rejection). Only the shared
//! `Ui`/`UiProxy` API is used — never backend or platform types.
//!
//! The change *source* sits behind the [`WatcherSource`] trait: the native
//! example polls a real folder ([`SnapshotSource`], std-only — no watcher
//! crate), while the headless walkthrough replays a deterministic
//! [`ScriptedSource`].

#![allow(dead_code)]

use native_gui::{TaskCommand, TaskToken, UiProxy, WidgetId};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Deadline for worker lifecycle completions (B-506/B-530 lossless contract).
pub const WORKER_TIMEOUT: Duration = Duration::from_secs(5);

/// Debounce window: repeats for the same path inside this window coalesce.
pub const DEBOUNCE_MS: u64 = 400;
/// Live log rows kept at once (older rows scroll away).
pub const LIVE_ROWS: usize = 12;
/// Files the native demo seeds into its scratch folder.
pub const SEED_FILES: usize = 3;

/// Classification of one filesystem change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchKind {
    /// The path appeared.
    Added,
    /// The path disappeared.
    Removed,
    /// The path's metadata or contents changed.
    Modified,
}

impl WatchKind {
    /// Stable tag used in the live log.
    pub fn tag(self) -> &'static str {
        match self {
            WatchKind::Added => "added",
            WatchKind::Removed => "removed",
            WatchKind::Modified => "modified",
        }
    }
}

/// One classified change emitted by a [`WatcherSource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEvent {
    /// Path relative to the watched folder (or the file name).
    pub path: String,
    /// What happened to the path.
    pub kind: WatchKind,
}

impl WatchEvent {
    /// Creates an event for `path`.
    pub fn new(path: &str, kind: WatchKind) -> Self {
        Self {
            path: path.to_owned(),
            kind,
        }
    }
}

/// One live-log row after debouncing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveRow {
    /// Path the row describes.
    pub path: String,
    /// Coalesced classification.
    pub kind: WatchKind,
    /// Logical time of the last event folded into this row.
    pub last_ms: u64,
    /// How many raw events this row folded in (1 = none coalesced).
    pub folded: u32,
}

/// What [`Debouncer::observe`] did with one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObserveOutcome {
    /// A new live row was published.
    Published,
    /// The event folded into the path's open row.
    Coalesced,
    /// Added + Removed inside the window cancelled out; no row changed.
    Cancelled,
    /// The debouncer was stopped; the event is stale and was rejected.
    Stale,
}

/// Running counters shown in the status line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WatchCounters {
    /// Raw events accepted (published or coalesced).
    pub accepted: usize,
    /// Events folded into an open row.
    pub coalesced: usize,
    /// Added+Removed pairs that cancelled out.
    pub cancelled: usize,
    /// Events dropped because the watcher was paused.
    pub paused: usize,
    /// Events rejected after teardown.
    pub stale: usize,
}

impl WatchCounters {
    /// Total raw events the debouncer saw.
    pub fn total(&self) -> usize {
        self.accepted + self.cancelled + self.paused + self.stale
    }
}

/// Debounce engine: folds rapid repeats per path into single live rows.
#[derive(Debug, Clone)]
pub struct Debouncer {
    window_ms: u64,
    cap: usize,
    rows: Vec<LiveRow>,
    counters: WatchCounters,
    stopped: bool,
}

impl Debouncer {
    /// Creates a debouncer with `window_ms` coalescing and a row cap.
    pub fn new(window_ms: u64, cap: usize) -> Self {
        Self {
            window_ms,
            cap: cap.max(1),
            rows: Vec::new(),
            counters: WatchCounters::default(),
            stopped: false,
        }
    }

    /// Live rows, oldest first.
    pub fn rows(&self) -> &[LiveRow] {
        &self.rows
    }

    /// Counters snapshot.
    pub fn counters(&self) -> WatchCounters {
        self.counters
    }

    /// Whether teardown rejected further events.
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Records one event at logical time `now_ms`.
    pub fn observe(&mut self, path: &str, kind: WatchKind, now_ms: u64) -> ObserveOutcome {
        if self.stopped {
            self.counters.stale += 1;
            return ObserveOutcome::Stale;
        }
        if let Some(index) = self.rows.iter().position(|row| {
            row.path == path && now_ms.saturating_sub(row.last_ms) <= self.window_ms
        }) {
            let row = &mut self.rows[index];
            row.last_ms = now_ms;
            row.folded += 1;
            self.counters.coalesced += 1;
            match (row.kind, kind) {
                // Created then gone inside the window: nothing happened.
                (WatchKind::Added, WatchKind::Removed) => {
                    self.rows.remove(index);
                    self.counters.cancelled += 1;
                    return ObserveOutcome::Cancelled;
                }
                // Replaced: the watched path now differs from the old file.
                (WatchKind::Removed, WatchKind::Added) => row.kind = WatchKind::Modified,
                // Creation during the same window keeps the creation label.
                (WatchKind::Added, WatchKind::Modified) => {}
                // Otherwise the latest classification wins.
                (_, latest) => row.kind = latest,
            }
            self.counters.accepted += 1;
            return ObserveOutcome::Coalesced;
        }

        self.rows.push(LiveRow {
            path: path.to_owned(),
            kind,
            last_ms: now_ms,
            folded: 1,
        });
        if self.rows.len() > self.cap {
            self.rows.remove(0);
        }
        self.counters.accepted += 1;
        ObserveOutcome::Published
    }

    /// Records an event dropped because the watcher was paused.
    pub fn note_paused(&mut self) {
        self.counters.paused += 1;
    }

    /// Clears the live rows (counters survive).
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// Marks the watcher stopped; later events count as stale.
    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// Renders the live log, one row per line.
    pub fn render(&self) -> String {
        self.rows
            .iter()
            .map(|row| {
                let suffix = if row.folded > 1 {
                    format!("  (x{})", row.folded)
                } else {
                    String::new()
                };
                format!("{:<9}{}{}", row.kind.tag(), row.path, suffix)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Renders the status line for the current counters.
    pub fn status_text(&self, paused: bool) -> String {
        let counters = self.counters();
        let state = if self.is_stopped() {
            "Stopped"
        } else if paused {
            "Paused"
        } else {
            "Watching"
        };
        format!(
            "{state} — {} change(s), {} coalesced, {} cancelled, {} paused, {} stale",
            counters.accepted,
            counters.coalesced,
            counters.cancelled,
            counters.paused,
            counters.stale
        )
    }
}

/// A source of classified filesystem changes.
pub trait WatcherSource: Send {
    /// Returns the next change, or `None` when the source is exhausted.
    ///
    /// Implementations may block up to their poll interval; callers check
    /// cancellation between events.
    fn next_event(&mut self) -> Option<WatchEvent>;

    /// Installs the flag [`PumpHandle::stop`] raises on teardown.
    ///
    /// Blocking sources must watch it and return `None` within one poll
    /// interval, so teardown never waits on a quiet folder. Sources that
    /// return immediately keep the default no-op.
    fn set_cancel_flag(&mut self, _cancel: Arc<AtomicBool>) {}
}

/// One step of a [`ScriptedSource`]: the deterministic test double.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptedStep {
    /// Emit one classified event.
    Event(String, WatchKind),
    /// End the scripted stream.
    End,
}

/// Deterministic source used by the headless walkthrough.
#[derive(Debug, Clone)]
pub struct ScriptedSource {
    steps: VecDeque<ScriptedStep>,
}

impl ScriptedSource {
    /// Builds a source from explicit steps.
    pub fn new(steps: Vec<ScriptedStep>) -> Self {
        Self {
            steps: steps.into(),
        }
    }

    /// Shorthand for a source that emits `(path, kind)` pairs and ends.
    pub fn events(pairs: &[(&str, WatchKind)]) -> Self {
        let mut steps: Vec<ScriptedStep> = pairs
            .iter()
            .map(|(path, kind)| ScriptedStep::Event((*path).to_owned(), *kind))
            .collect();
        steps.push(ScriptedStep::End);
        Self::new(steps)
    }
}

impl WatcherSource for ScriptedSource {
    fn next_event(&mut self) -> Option<WatchEvent> {
        match self.steps.pop_front() {
            Some(ScriptedStep::Event(path, kind)) => Some(WatchEvent::new(&path, kind)),
            _ => None,
        }
    }
}

/// Fingerprints the files directly inside `folder` as `name -> (len, mtime_ms)`.
pub fn snapshot_folder(folder: &std::path::Path) -> BTreeMap<String, (u64, u64)> {
    let mut map = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return map;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or_default();
        map.insert(name, (metadata.len(), modified));
    }
    map
}

/// Std-only polling source: diffs folder snapshots into classified events.
///
/// Only files directly inside `folder` are watched (subdirectories are
/// reported as their own entry when they appear or disappear), which keeps the
/// demo dependency-free and its output easy to read.
pub struct SnapshotSource {
    folder: PathBuf,
    interval: Duration,
    previous: BTreeMap<String, (u64, u64)>,
    pending: VecDeque<WatchEvent>,
    cancel: Option<Arc<AtomicBool>>,
}

impl SnapshotSource {
    /// Watches `folder`, sampling every `interval`.
    pub fn new(folder: PathBuf, interval: Duration) -> Self {
        Self {
            folder,
            interval: interval.max(Duration::from_millis(50)),
            previous: BTreeMap::new(),
            pending: VecDeque::new(),
            cancel: None,
        }
    }

    /// Whether the pump has asked this source to stop blocking.
    fn cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::SeqCst))
    }

    /// Takes one fingerprint of the watched folder.
    fn snapshot(&self) -> BTreeMap<String, (u64, u64)> {
        snapshot_folder(&self.folder)
    }

    /// Classifies the difference between two snapshots.
    pub fn classify(
        previous: &BTreeMap<String, (u64, u64)>,
        current: &BTreeMap<String, (u64, u64)>,
    ) -> Vec<WatchEvent> {
        let mut events = Vec::new();
        for (name, fingerprint) in current {
            match previous.get(name) {
                None => events.push(WatchEvent::new(name, WatchKind::Added)),
                Some(old) if old != fingerprint => {
                    events.push(WatchEvent::new(name, WatchKind::Modified));
                }
                Some(_) => {}
            }
        }
        for name in previous.keys() {
            if !current.contains_key(name) {
                events.push(WatchEvent::new(name, WatchKind::Removed));
            }
        }
        events
    }
}

impl WatcherSource for SnapshotSource {
    fn next_event(&mut self) -> Option<WatchEvent> {
        if self.cancelled() {
            return None;
        }
        if let Some(event) = self.pending.pop_front() {
            return Some(event);
        }
        loop {
            std::thread::sleep(self.interval);
            if self.cancelled() {
                return None;
            }
            let current = self.snapshot();
            let events = Self::classify(&self.previous, &current);
            self.previous = current;
            if !events.is_empty() {
                self.pending.extend(events);
                return self.pending.pop_front();
            }
        }
    }

    fn set_cancel_flag(&mut self, cancel: Arc<AtomicBool>) {
        self.cancel = Some(cancel);
    }
}

/// Handle for a running pump thread.
pub struct PumpHandle {
    /// Cancellation token shared with the worker.
    pub token: TaskToken,
    /// Flag that wakes a blocking source before the worker is joined.
    cancel: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl PumpHandle {
    /// Requests cancellation and waits for the worker to post `Finished`.
    ///
    /// The source is woken first: a quiet `SnapshotSource` parks in its poll
    /// loop, and without the flag `join` would wait forever (B-1215).
    pub fn stop(mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.token.cancel();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }

    /// Waits for a naturally finished source.
    pub fn join(mut self) {
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Runs `source` on a worker thread, streaming debounced rows through
/// `proxy` into the live-log and status widgets.
///
/// While `paused` is set the worker drops events (counted as `paused`);
/// cancelling the returned token stops it, marks the debouncer stopped (later
/// in-flight events are stale), and posts `Finished`.
pub fn spawn_pump(
    mut source: Box<dyn WatcherSource>,
    proxy: UiProxy,
    log_widget: WidgetId,
    status_widget: WidgetId,
    paused: Arc<AtomicBool>,
) -> PumpHandle {
    let token = proxy.start_task();
    let worker_token = token.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    source.set_cancel_flag(cancel.clone());
    let join = thread::spawn(move || {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(DEBOUNCE_MS, LIVE_ROWS);
        let publish = |debouncer: &Debouncer| {
            let _ = proxy.set_text(log_widget, debouncer.render());
            let _ = proxy.set_text(
                status_widget,
                debouncer.status_text(paused.load(Ordering::SeqCst)),
            );
            let _ = proxy.progress(&worker_token, debouncer.counters().accepted as f64);
        };
        while !worker_token.is_cancelled() {
            let Some(event) = source.next_event() else {
                break;
            };
            if worker_token.is_cancelled() {
                break;
            }
            if paused.load(Ordering::SeqCst) {
                debouncer.note_paused();
            } else {
                debouncer.observe(&event.path, event.kind, start.elapsed().as_millis() as u64);
            }
            publish(&debouncer);
        }
        debouncer.stop();
        let _ = proxy.send_lossless(
            TaskCommand::SetText {
                widget_id: log_widget,
                text: debouncer.render(),
            },
            WORKER_TIMEOUT,
        );
        let _ = proxy.send_lossless(
            TaskCommand::SetText {
                widget_id: status_widget,
                text: debouncer.status_text(paused.load(Ordering::SeqCst)),
            },
            WORKER_TIMEOUT,
        );
        if let Err(err) = proxy.finish_lossless(&worker_token, WORKER_TIMEOUT) {
            eprintln!("folder watcher pump failed to post completion: {err:?}");
        }
    });
    PumpHandle {
        token,
        cancel,
        join: Some(join),
    }
}

/// Creates or refreshes the native demo's scratch folder and returns it.
pub fn prepare_demo_folder(root: &std::path::Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    for index in 1..=SEED_FILES {
        let path = root.join(format!("note-{index}.txt"));
        if !path.exists() {
            std::fs::write(&path, format!("sample {index}\n"))?;
        }
    }
    Ok(root.to_path_buf())
}

/// Writes the next `note-N.txt` into `folder`; returns the file name.
pub fn write_sample_file(folder: &std::path::Path) -> std::io::Result<String> {
    let mut index = SEED_FILES + 1;
    loop {
        let name = format!("note-{index}.txt");
        let path = folder.join(&name);
        if !path.exists() {
            std::fs::write(&path, format!("added at {:?}\n", SystemTime::now()))?;
            return Ok(name);
        }
        index += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::{Ui, WidgetKind};

    #[test]
    fn debouncer_coalesces_repeats_within_the_window() {
        let mut debouncer = Debouncer::new(400, LIVE_ROWS);
        assert_eq!(
            debouncer.observe("a.txt", WatchKind::Added, 0),
            ObserveOutcome::Published
        );
        assert_eq!(
            debouncer.observe("a.txt", WatchKind::Modified, 100),
            ObserveOutcome::Coalesced
        );
        assert_eq!(debouncer.rows().len(), 1);
        assert_eq!(debouncer.rows()[0].kind, WatchKind::Added);
        assert_eq!(debouncer.rows()[0].folded, 2);
        assert_eq!(debouncer.counters().coalesced, 1);
    }

    #[test]
    fn added_then_removed_inside_the_window_cancels() {
        let mut debouncer = Debouncer::new(400, LIVE_ROWS);
        debouncer.observe("temp.txt", WatchKind::Added, 0);
        assert_eq!(
            debouncer.observe("temp.txt", WatchKind::Removed, 200),
            ObserveOutcome::Cancelled
        );
        assert!(debouncer.rows().is_empty());
        assert_eq!(debouncer.counters().cancelled, 1);
    }

    #[test]
    fn removed_then_added_becomes_modified() {
        let mut debouncer = Debouncer::new(400, LIVE_ROWS);
        debouncer.observe("swap.bin", WatchKind::Removed, 0);
        debouncer.observe("swap.bin", WatchKind::Added, 150);
        assert_eq!(debouncer.rows()[0].kind, WatchKind::Modified);
    }

    #[test]
    fn a_new_window_publishes_a_second_row() {
        let mut debouncer = Debouncer::new(400, LIVE_ROWS);
        debouncer.observe("a.txt", WatchKind::Modified, 0);
        assert_eq!(
            debouncer.observe("a.txt", WatchKind::Modified, 900),
            ObserveOutcome::Published
        );
        assert_eq!(debouncer.rows().len(), 2);
    }

    #[test]
    fn rows_are_capped_and_render_classifies() {
        let mut debouncer = Debouncer::new(1, 3);
        for index in 0..5 {
            debouncer.observe(
                &format!("f{index}.txt"),
                WatchKind::Added,
                index as u64 * 10,
            );
        }
        assert_eq!(debouncer.rows().len(), 3);
        let rendered = debouncer.render();
        assert!(rendered.starts_with("added    f2.txt"), "{rendered}");
        assert!(rendered.contains("f4.txt"));
        assert!(!rendered.contains("f0.txt"));
    }

    #[test]
    fn stopped_debouncer_rejects_events_as_stale() {
        let mut debouncer = Debouncer::new(400, LIVE_ROWS);
        debouncer.stop();
        assert_eq!(
            debouncer.observe("late.txt", WatchKind::Added, 0),
            ObserveOutcome::Stale
        );
        assert!(debouncer.rows().is_empty());
        assert_eq!(debouncer.counters().stale, 1);
    }

    #[test]
    fn status_text_reports_pause_and_teardown() {
        let mut debouncer = Debouncer::new(400, LIVE_ROWS);
        debouncer.observe("a.txt", WatchKind::Added, 0);
        assert!(debouncer
            .status_text(false)
            .starts_with("Watching — 1 change"));
        assert!(debouncer.status_text(true).starts_with("Paused"));
        debouncer.stop();
        assert!(debouncer.status_text(false).starts_with("Stopped"));
    }

    #[test]
    fn snapshot_classification_covers_add_remove_modify() {
        let mut previous = BTreeMap::new();
        previous.insert("keep.txt".to_owned(), (1, 10));
        previous.insert("gone.txt".to_owned(), (1, 10));
        let mut current = BTreeMap::new();
        current.insert("keep.txt".to_owned(), (1, 10));
        current.insert("new.txt".to_owned(), (1, 10));
        current.insert("touched.txt".to_owned(), (0, 0));
        previous.insert("touched.txt".to_owned(), (0, 5));

        let mut events = SnapshotSource::classify(&previous, &current);
        events.sort_by(|left, right| left.path.cmp(&right.path));
        assert_eq!(
            events,
            vec![
                WatchEvent::new("gone.txt", WatchKind::Removed),
                WatchEvent::new("new.txt", WatchKind::Added),
                WatchEvent::new("touched.txt", WatchKind::Modified),
            ]
        );
    }

    #[test]
    fn pump_streams_debounced_rows_and_finishes() {
        // The full worker path (source -> debouncer -> proxy) with a scripted
        // source; logical time is real, so events inside one window coalesce.
        let source = ScriptedSource::events(&[
            ("a.txt", WatchKind::Added),
            ("a.txt", WatchKind::Modified),
            ("b.txt", WatchKind::Added),
        ]);
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let _window = ui
            .create(WidgetKind::Window, Some("watcher"))
            .expect("window");
        let log = ui.create(WidgetKind::TextArea, None).expect("log");
        let status = ui.create(WidgetKind::Label, Some("")).expect("status");
        let proxy = ui.task_proxy();
        let paused = Arc::new(AtomicBool::new(false));
        let handle = spawn_pump(Box::new(source), proxy, log, status, paused);
        handle.join();
        ui.drain_task_commands();

        let rendered = ui
            .widget(log)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default();
        assert!(rendered.contains("a.txt"), "{rendered}");
        assert!(rendered.contains("b.txt"), "{rendered}");
        assert!(rendered.contains("(x2)"), "coalesced marker: {rendered}");
        let status_text = ui
            .widget(status)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default();
        assert!(status_text.starts_with("Stopped"), "{status_text}");
        assert!(status_text.contains("3 change(s)"), "{status_text}");
    }
}
