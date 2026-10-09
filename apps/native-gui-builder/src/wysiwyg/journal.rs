//! Autosave journal and crash recovery for the WYSIWYG designer
//! (PLAN-003 / B-294, UX5 "resilience and recovery").
//!
//! The journal stores the last *committed* document plus where it came from,
//! so a kill or crash never loses committed edits. The on-disk format is a
//! versioned wrapper around the exact `.native-gui-design.json` payload produced by
//! [`super::json`]:
//!
//! ```json
//! {
//!   "schema": "native-gui-design-journal",
//!   "version": 1,
//!   "checkpoint": 7,
//!   "designPath": "…/design.native-gui-design.json",
//!   "document": { "schema": "native-gui-design", "version": 1, … }
//! }
//! ```
//!
//! Guarantees:
//! - **Atomic**: writes go to a temp file in the same directory, the previous
//!   journal is kept as `.bak` before the new one replaces it, and a rename
//!   never leaves a torn file — a reader sees the old or the new journal.
//! - **Versioned like the design JSON**: a newer journal version is refused
//!   (and never overwritten) instead of being opened lossily.
//! - **Last good copy**: when the current file is corrupt, the `.bak` copy is
//!   offered instead, marked `from_backup`.
//! - **Debounced**: commits mark the journal dirty; a write is due on the
//!   first opportunity and then at most once per debounce interval until the
//!   shell flushes at rest (`force`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::document::DesignDocument;

/// Journal envelope schema name.
pub const JOURNAL_SCHEMA: &str = "native-gui-design-journal";
/// Journal envelope version (independent of the design schema version).
pub const JOURNAL_VERSION: u32 = 1;
/// File name inside the editor's app-data folder.
pub const JOURNAL_FILE_NAME: &str = "autosave.native-gui-journal.json";
/// Suffix of the last-good copy.
pub const BACKUP_SUFFIX: &str = ".bak";
/// Default coalescing window for journal writes, in milliseconds.
pub const DEFAULT_DEBOUNCE_MS: u64 = 1500;

/// The editor's journal path under an app-data root, mirroring the
/// `native-gui/wysiwyg-editor/` folder the design file uses.
pub fn journal_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir
        .join("native-gui")
        .join("wysiwyg-editor")
        .join(JOURNAL_FILE_NAME)
}

/// One committed editor state: the document, where it was last saved from
/// (`None` = never saved / untitled), and how many commits it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub document: DesignDocument,
    /// Absent means the design was never saved to a file.
    pub design_path: Option<PathBuf>,
    /// Committed-edit counter at snapshot time.
    pub checkpoint: u64,
}

/// A recovered journal (or its last-good backup).
#[derive(Debug, Clone)]
pub struct Recovery {
    pub snapshot: Snapshot,
    /// `true` when the current file was unreadable and the `.bak` copy was
    /// used instead.
    pub from_backup: bool,
}

/// Outcome of inspecting the journal on disk.
#[derive(Debug, Clone)]
pub enum Inspect {
    /// No readable journal exists.
    Missing,
    /// A journal (or its backup) is readable.
    Recovered(Recovery),
    /// The journal was written by a newer version: refused, left untouched.
    RefusedNewer(u32),
}

/// On-disk envelope. The document stays the exact design-JSON value so the
/// same validation path runs on recovery.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonJournal {
    schema: String,
    version: u32,
    checkpoint: u64,
    #[serde(default, rename = "designPath")]
    design_path: Option<String>,
    document: serde_json::Value,
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(BACKUP_SUFFIX);
    PathBuf::from(name)
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Parses a journal file into a snapshot. `Err(reason)` describes why the
/// file cannot be used; the caller decides whether to fall back.
fn parse(source: &str) -> Result<Snapshot, ParseFail> {
    let envelope: JsonJournal = match serde_json::from_str(source) {
        Ok(envelope) => envelope,
        Err(err) => {
            return Err(ParseFail::Corrupt(format!(
                "invalid JSON near line {} column {}",
                err.line(),
                err.column()
            )))
        }
    };
    if envelope.version > JOURNAL_VERSION {
        return Err(ParseFail::Newer(envelope.version));
    }
    if envelope.version < JOURNAL_VERSION || envelope.schema != JOURNAL_SCHEMA {
        return Err(ParseFail::Corrupt(format!(
            "unexpected journal schema/version ({} v{})",
            envelope.schema, envelope.version
        )));
    }
    let document_json = serde_json::to_string(&envelope.document)
        .map_err(|err| ParseFail::Corrupt(format!("document re-serialize: {err}")))?;
    let document = super::json::load(&document_json).map_err(|errors| {
        ParseFail::Corrupt(format!(
            "embedded design invalid: {}",
            errors
                .iter()
                .map(|error| format!("{}: {}", error.path, error.message))
                .collect::<Vec<_>>()
                .join("; ")
        ))
    })?;
    Ok(Snapshot {
        document,
        design_path: envelope.design_path.map(PathBuf::from),
        checkpoint: envelope.checkpoint,
    })
}

enum ParseFail {
    Newer(u32),
    Corrupt(String),
}

fn read_file(source_path: &Path) -> Result<Snapshot, ParseFail> {
    let source = std::fs::read_to_string(source_path)
        .map_err(|err| ParseFail::Corrupt(format!("{}: {err}", source_path.display())))?;
    parse(&source)
}

/// Inspects the journal: current file first, then the last-good backup.
///
/// A newer-version current file is *refused*, never silently replaced by an
/// older backup (migration safety, mirroring `json::load`).
pub fn inspect(path: &Path) -> Inspect {
    match read_file(path) {
        Ok(snapshot) => Inspect::Recovered(Recovery {
            snapshot,
            from_backup: false,
        }),
        Err(ParseFail::Newer(version)) => Inspect::RefusedNewer(version),
        Err(ParseFail::Corrupt(_)) => match read_file(&backup_path(path)) {
            Ok(snapshot) => Inspect::Recovered(Recovery {
                snapshot,
                from_backup: true,
            }),
            Err(ParseFail::Newer(version)) => Inspect::RefusedNewer(version),
            Err(ParseFail::Corrupt(_)) => Inspect::Missing,
        },
    }
}

/// Convenience wrapper: the readable journal, if any.
pub fn read(path: &Path) -> Option<Recovery> {
    match inspect(path) {
        Inspect::Recovered(recovery) => Some(recovery),
        _ => None,
    }
}

/// Writes a snapshot atomically: temp file, previous journal moved to
/// `.bak`, then the rename into place.
///
/// Refuses to overwrite a journal written by a newer version, so running an
/// older build can never destroy newer recovery data.
pub fn write(path: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let document_json = match super::json::save(&snapshot.document) {
        Ok(json) => json,
        Err(errors) => {
            return Err(format!(
                "refusing to journal an invalid document: {}",
                errors
                    .iter()
                    .map(|error| format!("{}: {}", error.path, error.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ))
        }
    };

    if let Ok(source) = std::fs::read_to_string(path) {
        if let Err(ParseFail::Newer(version)) = parse(&source) {
            return Err(format!(
                "refusing to overwrite journal version {version} (this build writes v{JOURNAL_VERSION})"
            ));
        }
    }

    let envelope = JsonJournal {
        schema: JOURNAL_SCHEMA.to_owned(),
        version: JOURNAL_VERSION,
        checkpoint: snapshot.checkpoint,
        design_path: snapshot
            .design_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        document: serde_json::from_str(&document_json)
            .expect("json::save output is always valid JSON"),
    };
    let payload = serde_json::to_string_pretty(&envelope)
        .map_err(|err| format!("journal serialize: {err}"))?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("{}: {err}", parent.display()))?;
        }
    }

    let temp = temp_path(path);
    std::fs::write(&temp, payload).map_err(|err| format!("{}: {err}", temp.display()))?;

    let backup = backup_path(path);
    if path.exists() {
        let _ = std::fs::remove_file(&backup);
        std::fs::rename(path, &backup).map_err(|err| {
            let _ = std::fs::remove_file(&temp);
            format!("{}: {err}", backup.display())
        })?;
    }
    std::fs::rename(&temp, path).map_err(|err| {
        let _ = std::fs::remove_file(&temp);
        format!("{}: {err}", path.display())
    })?;
    Ok(())
}

/// Removes the journal and its last-good backup (used on save, explicit
/// discard, and when the document is replaced by load/reset). Best effort:
/// missing files are fine.
pub fn clear(path: &Path) {
    for candidate in [path.to_path_buf(), backup_path(path), temp_path(path)] {
        let _ = std::fs::remove_file(candidate);
    }
}

/// Debounced writer state owned by the editor shell.
#[derive(Debug)]
pub struct Autosave {
    path: PathBuf,
    design_path: Option<PathBuf>,
    debounce_ms: u64,
    pending: bool,
    last_write_ms: Option<u64>,
    writes: u64,
}

impl Autosave {
    pub fn new(path: PathBuf, design_path: Option<PathBuf>, debounce_ms: u64) -> Self {
        Self {
            path,
            design_path,
            debounce_ms,
            pending: false,
            last_write_ms: None,
            writes: 0,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn design_path(&self) -> Option<&Path> {
        self.design_path.as_deref()
    }

    /// Writes performed by this instance (test observability).
    pub fn writes(&self) -> u64 {
        self.writes
    }

    pub fn has_pending(&self) -> bool {
        self.pending
    }

    /// Marks committed edits since the last write.
    pub fn mark_dirty(&mut self) {
        self.pending = true;
    }

    /// Whether a debounced write is due at `now_ms`.
    pub fn due(&self, now_ms: u64) -> bool {
        if !self.pending {
            return false;
        }
        match self.last_write_ms {
            None => true,
            Some(last) => now_ms.saturating_sub(last) >= self.debounce_ms,
        }
    }

    /// Writes when due (or when `force`d, e.g. the editor is at rest).
    /// `None` = nothing to do. On error the journal stays pending so the
    /// next tick retries.
    pub fn flush(
        &mut self,
        snapshot: &Snapshot,
        now_ms: u64,
        force: bool,
    ) -> Option<Result<(), String>> {
        // Pending gates every write: forced flushes skip the debounce window,
        // never the nothing-to-write case (at-rest ticks run at frame rate).
        if !self.pending {
            return None;
        }
        if !force && !self.due(now_ms) {
            return None;
        }
        match write(&self.path, snapshot) {
            Ok(()) => {
                self.pending = false;
                self.last_write_ms = Some(now_ms);
                self.writes += 1;
                Some(Ok(()))
            }
            Err(err) => Some(Err(err)),
        }
    }

    /// Removes the journal files and drops the pending state (save/discard).
    pub fn clear(&mut self) {
        clear(&self.path);
        self.pending = false;
        self.last_write_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wysiwyg::document::{DesignNode, LayoutProps, NodeId};
    use crate::wysiwyg::journal;
    use native_gui::WidgetKind;
    use std::sync::atomic::{AtomicU32, Ordering};

    static SCRATCH: AtomicU32 = AtomicU32::new(0);

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "native-gui-journal-{tag}-{}-{}",
            std::process::id(),
            SCRATCH.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn sample(checkpoint: u64, text: &str) -> Snapshot {
        let mut document = DesignDocument::new("Journal");
        let root = document.window_node().map(|window| window.id).unwrap();
        let mut node = DesignNode::new(NodeId(0), WidgetKind::Button, Some(root));
        node.props.text = Some(text.to_owned());
        node.layout = LayoutProps::Absolute {
            x: 8,
            y: 8,
            width: 120,
            height: 32,
        };
        document.add_node(node);
        Snapshot {
            document,
            design_path: Some(PathBuf::from("design.native-gui-design.json")),
            checkpoint,
        }
    }

    #[test]
    fn round_trips_with_the_versioned_envelope() {
        let dir = scratch("roundtrip");
        let path = journal::journal_path(&dir);
        let snapshot = sample(3, "Save");
        write(&path, &snapshot).expect("write");

        let source = std::fs::read_to_string(&path).expect("read");
        assert!(source.contains("\"native-gui-design-journal\""));
        assert!(source.contains("\"version\": 1"));
        assert!(source.contains("\"native-gui-design\""));

        let recovery = read(&path).expect("recovery");
        assert!(!recovery.from_backup);
        assert_eq!(recovery.snapshot, snapshot);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn falls_back_to_the_last_good_backup_after_corruption() {
        let dir = scratch("backup");
        let path = journal::journal_path(&dir);
        let first = sample(1, "First");
        let second = sample(2, "Second");
        write(&path, &first).expect("first write");
        write(&path, &second).expect("second write");

        // The current file is corrupted (e.g. a torn non-atomic writer from
        // another tool); the backup still holds the first snapshot.
        std::fs::write(&path, "{ this is not json").expect("corrupt");
        let recovery = read(&path).expect("backup recovery");
        assert!(recovery.from_backup);
        assert_eq!(recovery.snapshot, first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_newer_journal_versions_and_never_overwrites_them() {
        let dir = scratch("newer");
        let path = journal::journal_path(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let newer = r#"{"schema":"native-gui-design-journal","version":99,
            "checkpoint":1,"designPath":null,"document":{}}"#;
        std::fs::write(&path, newer).expect("write newer");

        assert!(matches!(inspect(&path), Inspect::RefusedNewer(99)));
        assert!(read(&path).is_none());

        let err = write(&path, &sample(1, "Mine")).expect_err("must refuse");
        assert!(err.contains("version 99"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_an_invalid_embedded_document() {
        let dir = scratch("invalid-doc");
        let path = journal::journal_path(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Envelope is valid, the embedded design violates the schema.
        std::fs::write(
            &path,
            r#"{"schema":"native-gui-design-journal","version":1,"checkpoint":1,
                "designPath":null,
                "document":{"schema":"native-gui-design","version":1,
                    "window":{"title":"t","width":10,"height":10},
                    "nodes":[{"id":1,"kind":"Wat","parent":null,"props":{},
                        "layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}]}}"#,
        )
        .expect("write invalid doc");
        assert!(matches!(inspect(&path), Inspect::Missing));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_removes_the_journal_and_its_backup() {
        let dir = scratch("clear");
        let path = journal::journal_path(&dir);
        write(&path, &sample(1, "One")).expect("write");
        write(&path, &sample(2, "Two")).expect("write");
        assert!(path.exists() && backup_path(&path).exists());
        clear(&path);
        assert!(!path.exists());
        assert!(!backup_path(&path).exists());
        assert!(read(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debounce_writes_immediately_then_coalesces_until_due() {
        let dir = scratch("debounce");
        let path = journal::journal_path(&dir);
        let mut autosave = Autosave::new(path.clone(), None, DEFAULT_DEBOUNCE_MS);

        autosave.mark_dirty();
        assert!(autosave.due(0), "nothing written yet: first commit is due");
        assert!(autosave
            .flush(&sample(1, "One"), 0, false)
            .expect("due")
            .is_ok());
        assert_eq!(autosave.writes(), 1);
        assert!(!autosave.has_pending());

        autosave.mark_dirty();
        assert!(!autosave.due(DEFAULT_DEBOUNCE_MS - 1), "within the window");
        assert!(autosave
            .flush(&sample(2, "Two"), DEFAULT_DEBOUNCE_MS - 1, false)
            .is_none());
        assert!(autosave.due(DEFAULT_DEBOUNCE_MS), "window elapsed");
        assert!(autosave
            .flush(&sample(2, "Two"), DEFAULT_DEBOUNCE_MS, false)
            .expect("due")
            .is_ok());
        assert_eq!(autosave.writes(), 2);
        assert_eq!(read(&path).expect("latest").snapshot.checkpoint, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forced_flush_writes_without_waiting_and_errors_stay_pending() {
        let dir = scratch("force");
        let path = journal::journal_path(&dir);
        let mut autosave = Autosave::new(path.clone(), None, 60_000);

        // Nothing pending: even a forced flush is a no-op (the native shell
        // force-flushes on every idle tick, so this must never rewrite).
        assert!(autosave.flush(&sample(0, "Idle"), 0, true).is_none());
        assert_eq!(autosave.writes(), 0);
        assert!(!path.exists(), "no journal is created out of nothing");

        autosave.mark_dirty();
        assert!(autosave
            .flush(&sample(1, "At rest"), 10, true)
            .expect("force writes")
            .is_ok());
        assert_eq!(autosave.writes(), 1);
        assert!(!autosave.has_pending());
        assert!(autosave.flush(&sample(1, "At rest"), 20, true).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
