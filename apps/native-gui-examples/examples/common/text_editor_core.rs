//! Backend-agnostic textpad document model (defense review R-01, backlog
//! B-039; polish pack APP-001, backlog B-274). Pure Rust — no
//! `native-gui` dependency — so the whole document workflow (open, save,
//! dirty tracking, undo/redo, find & replace, recent files) is unit-testable
//! headlessly.
//!
//! The GUI entry point (`gui_text_editor`) stays a thin shell: widgets + event
//! loop; all file and state semantics live here.
//!
//! # Undo model
//!
//! History is **snapshot-based at edit-group granularity**. `set_text` only
//! moves the live text; the shell (or a core action such as replace-all)
//! calls [`Document::commit_edit`] at a group boundary — typically before
//! handling any command, so a burst of typing collapses into one undo step.
//! Dirty state is content-based: the document is dirty exactly when the live
//! text differs from the text it was last saved/opened/created with, so
//! undoing back to the save point clears the flag and redoing away from it
//! restores it.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Sibling temp path used for atomic commits: `<file name>.tmp`, so the
/// rename that publishes the file stays in the same directory
/// (PERSIST-002, B-516).
fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Atomically writes `contents` to `path`: a sibling `.tmp` file is written
/// first and renamed over the target, so a failure or panic mid-write can
/// never corrupt an existing file (PERSIST-002, B-516).
fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let temporary = temp_sibling(path);
    if let Err(error) = fs::write(&temporary, contents) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    match fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// Upper bound on retained undo snapshots (the oldest are dropped first).
pub const MAX_HISTORY: usize = 128;

/// Upper bound on the recent-files list.
pub const MAX_RECENT_FILES: usize = 10;

/// A single textpad document: where it lives, what it says, whether it has
/// unsaved changes, and the edit history behind the current text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    path: Option<PathBuf>,
    text: String,
    /// Content as of the last new/open/save — the clean baseline.
    saved_text: String,
    /// Committed snapshots, oldest first; `history[cursor]` is the committed
    /// state the live text belongs to.
    history: Vec<String>,
    /// Index of the current committed snapshot.
    cursor: usize,
    disk_stamp: Option<(u64, Option<std::time::SystemTime>)>,
}

fn disk_stamp(path: &Path) -> Option<(u64, Option<std::time::SystemTime>)> {
    fs::metadata(path)
        .ok()
        .map(|m| (m.len(), m.modified().ok()))
}

impl Document {
    pub fn new() -> Self {
        Self {
            path: None,
            text: String::new(),
            saved_text: String::new(),
            history: vec![String::new()],
            cursor: 0,
            disk_stamp: None,
        }
    }

    /// The file the document was opened from / last saved to.
    #[allow(dead_code)]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The current text content.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the document has unsaved changes.
    ///
    /// Content-based: undoing back to the saved text makes the document clean
    /// again, and redoing away from it makes it dirty.
    pub fn is_dirty(&self) -> bool {
        self.text != self.saved_text
    }

    /// Character offset of a one-based line (TextArea selections use characters).
    pub fn line_offset(&self, line: usize) -> Option<usize> {
        if line == 0 {
            return None;
        }
        if line == 1 {
            return Some(0);
        }
        let mut seen = 1;
        for (i, c) in self.text.chars().enumerate() {
            if c == '\n' {
                seen += 1;
                if seen == line {
                    return Some(i + 1);
                }
            }
        }
        None
    }

    /// Observe metadata once per polling interval. A declined reload is not
    /// prompted again until another disk change. Missing files never erase text.
    pub fn take_disk_change(&mut self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let stamp = disk_stamp(path);
        if stamp.is_some() && stamp != self.disk_stamp {
            self.disk_stamp = stamp;
            true
        } else {
            false
        }
    }

    pub fn reload(&mut self, discard_dirty: bool) -> Result<bool, String> {
        if self.is_dirty() && !discard_dirty {
            return Ok(false);
        }
        let Some(path) = self.path.clone() else {
            return Ok(false);
        };
        self.open(&path)?;
        Ok(true)
    }

    /// Updates the live text.
    ///
    /// This never touches the undo history by itself; call
    /// [`Document::commit_edit`] at an edit-group boundary (the shell does so
    /// before handling any command, so consecutive keystrokes collapse into a
    /// single undo step).
    pub fn set_text(&mut self, text: String) {
        self.text = text;
    }

    /// Commits the live text as one undo step.
    ///
    /// A no-op when the live text already equals the committed snapshot; a new
    /// edit otherwise drops any redo tail.
    pub fn commit_edit(&mut self) {
        if self.committed_text() == Some(self.text.as_str()) {
            return;
        }
        self.history.truncate(self.cursor + 1);
        self.history.push(self.text.clone());
        self.cursor = self.history.len() - 1;
        while self.history.len() > MAX_HISTORY {
            self.history.remove(0);
            self.cursor = self.cursor.saturating_sub(1);
        }
    }

    /// Whether [`Document::undo`] would change anything.
    pub fn can_undo(&self) -> bool {
        self.cursor > 0 || self.live_differs_from_cursor()
    }

    /// Whether [`Document::redo`] would change anything.
    pub fn can_redo(&self) -> bool {
        !self.live_differs_from_cursor() && self.cursor + 1 < self.history.len()
    }

    /// Moves one edit group back; returns `false` at the oldest snapshot.
    pub fn undo(&mut self) -> bool {
        self.commit_edit();
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.text = self.history[self.cursor].clone();
        true
    }

    /// Moves one edit group forward; returns `false` at the newest snapshot.
    ///
    /// Uncommitted typing counts as a new edit: it truncates the redo tail and
    /// the call reports `false`.
    pub fn redo(&mut self) -> bool {
        if self.live_differs_from_cursor() {
            self.commit_edit();
            return false;
        }
        if self.cursor + 1 >= self.history.len() {
            return false;
        }
        self.cursor += 1;
        self.text = self.history[self.cursor].clone();
        true
    }

    /// Resets to an empty, untitled, clean document with a fresh history.
    pub fn new_document(&mut self) {
        *self = Self::new();
    }

    /// Loads `path` into the document. The document is clean afterwards and
    /// the edit history restarts at the loaded content.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let content = fs::read_to_string(path).map_err(|err| err.to_string())?;
        self.path = Some(path.to_path_buf());
        self.disk_stamp = disk_stamp(path);
        self.text = content.clone();
        self.saved_text = content.clone();
        self.history = vec![content];
        self.cursor = 0;
        Ok(())
    }

    /// Saves to the current path.
    ///
    /// `Ok(None)` means there is no save target yet (the caller should prompt
    /// for one, then use [`Document::save_as`]).
    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        let Some(path) = self.path.clone() else {
            return Ok(None);
        };
        write_atomic(&path, &self.text).map_err(|err| err.to_string())?;
        self.disk_stamp = disk_stamp(&path);
        self.mark_saved();
        Ok(Some(path))
    }

    /// Saves the document to `path` and makes it the new save target.
    pub fn save_as(&mut self, path: &Path) -> Result<PathBuf, String> {
        write_atomic(path, &self.text).map_err(|err| err.to_string())?;
        self.path = Some(path.to_path_buf());
        self.disk_stamp = disk_stamp(path);
        self.mark_saved();
        Ok(path.to_path_buf())
    }

    /// Byte index of the next occurrence of `needle` at or after `from`,
    /// wrapping to the start of the document when the tail has no match.
    ///
    /// `None` for an empty needle, and `None` when nothing matches at all. An
    /// out-of-range or mid-character `from` is treated as "no match in the
    /// tail" (the search still wraps).
    pub fn find_next(&self, needle: &str, from: usize, case_sensitive: bool) -> Option<usize> {
        if needle.is_empty() {
            return None;
        }
        let hay = fold(&self.text, case_sensitive);
        let pat = fold(needle, case_sensitive);
        match find_in(&hay, &pat, from) {
            Some(index) => Some(index),
            None if from > 0 => find_in(&hay, &pat, 0),
            None => None,
        }
    }

    /// Non-overlapping match count for `needle` (for the status line).
    pub fn match_count(&self, needle: &str, case_sensitive: bool) -> usize {
        if needle.is_empty() {
            return 0;
        }
        let hay = fold(&self.text, case_sensitive);
        let pat = fold(needle, case_sensitive);
        let mut count = 0;
        let mut cursor = 0;
        while let Some(index) = find_in(&hay, &pat, cursor) {
            count += 1;
            cursor = index + needle.len();
        }
        count
    }

    /// 1-based ordinal of the match starting at byte `index` (so a status line
    /// can say "match 3 of 7"), or `None` when `index` does not start a match.
    pub fn match_ordinal(&self, needle: &str, index: usize, case_sensitive: bool) -> Option<usize> {
        if needle.is_empty() {
            return None;
        }
        let hay = fold(&self.text, case_sensitive);
        let pat = fold(needle, case_sensitive);
        if index > hay.len() || !hay.is_char_boundary(index) {
            return None;
        }
        let mut ordinal = 0;
        let mut cursor = 0;
        while let Some(found) = find_in(&hay, &pat, cursor) {
            ordinal += 1;
            if found == index {
                return Some(ordinal);
            }
            cursor = found + needle.len();
        }
        None
    }

    /// Replaces the next match at or after `from` (wrapping like
    /// [`Document::find_next`]) and commits the change as one undo step.
    ///
    /// Returns the byte index the replacement landed at.
    pub fn replace_next(
        &mut self,
        needle: &str,
        replacement: &str,
        from: usize,
        case_sensitive: bool,
    ) -> Option<usize> {
        let index = self.find_next(needle, from, case_sensitive)?;
        let mut text = String::with_capacity(self.text.len() + replacement.len());
        text.push_str(&self.text[..index]);
        text.push_str(replacement);
        text.push_str(&self.text[index + needle.len()..]);
        self.text = text;
        self.commit_edit();
        Some(index)
    }

    /// Replaces every non-overlapping match and commits one undo step.
    ///
    /// Returns how many occurrences were replaced; zero leaves the document
    /// (and its history) untouched.
    pub fn replace_all(&mut self, needle: &str, replacement: &str, case_sensitive: bool) -> usize {
        if needle.is_empty() {
            return 0;
        }
        let hay = fold(&self.text, case_sensitive);
        let pat = fold(needle, case_sensitive);
        let mut result = String::with_capacity(self.text.len());
        let mut cursor = 0;
        let mut count = 0;
        while let Some(index) = find_in(&hay, &pat, cursor) {
            result.push_str(&self.text[cursor..index]);
            result.push_str(replacement);
            cursor = index + needle.len();
            count += 1;
        }
        result.push_str(&self.text[cursor..]);
        if count > 0 {
            self.text = result;
            self.commit_edit();
        }
        count
    }

    /// Marks the current text as the clean baseline and commits it as the
    /// newest undo step, so undoing past a save and redoing back to it
    /// restores the clean state.
    fn mark_saved(&mut self) {
        self.commit_edit();
        self.saved_text = self.text.clone();
    }

    fn committed_text(&self) -> Option<&str> {
        self.history.get(self.cursor).map(String::as_str)
    }

    fn live_differs_from_cursor(&self) -> bool {
        self.committed_text() != Some(self.text.as_str())
    }
}

/// Folds ASCII case when `case_sensitive` is false.
///
/// ASCII folding preserves byte length, so offsets found in the folded text
/// index the original text directly. Non-ASCII characters compare exactly.
fn fold(text: &str, case_sensitive: bool) -> Cow<'_, str> {
    if case_sensitive {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.to_ascii_lowercase())
    }
}

/// Next occurrence of `pat` in `hay` at or after `from`, without wrapping.
fn find_in(hay: &str, pat: &str, from: usize) -> Option<usize> {
    if pat.is_empty() || from > hay.len() || !hay.is_char_boundary(from) {
        return None;
    }
    hay[from..].find(pat).map(|offset| from + offset)
}

/// Recent-files (MRU) list with versioned JSON persistence.
///
/// The most recently opened or saved path is first; entries are deduplicated,
/// capped at [`MAX_RECENT_FILES`], and survive restarts. Missing files and
/// unknown schema versions load as an empty list (never an error), mirroring
/// the file manager's bookmarks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentFiles {
    files: Vec<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RecentSchema {
    version: u32,
    files: Vec<String>,
}

impl RecentFiles {
    /// The MRU entries, most recent first.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Whether the list is empty.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// How many entries are retained.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Records `path` as the most recent entry (deduplicated, capped).
    pub fn record(&mut self, path: &Path) {
        let path = path.to_path_buf();
        self.files.retain(|existing| existing != &path);
        self.files.insert(0, path);
        self.files.truncate(MAX_RECENT_FILES);
    }

    /// Drops `path` when present.
    pub fn remove(&mut self, path: &Path) {
        self.files.retain(|existing| existing != path);
    }

    /// Empties the list.
    pub fn clear(&mut self) {
        self.files.clear();
    }

    /// The default storage path under an application data directory.
    pub fn default_path(data_dir: &Path) -> PathBuf {
        data_dir
            .join("native-gui")
            .join("text_editor")
            .join("recent.json")
    }

    /// Loads the list from `file`.
    ///
    /// Missing files, unreadable JSON, and unknown schema versions all yield
    /// an empty list; entries are kept even when the file no longer exists so
    /// a failed open can explain itself.
    pub fn load(file: &Path) -> Self {
        let json = match fs::read_to_string(file) {
            Ok(json) => json,
            Err(_) => return Self::default(),
        };
        match serde_json::from_str::<RecentSchema>(&json) {
            Ok(schema) if schema.version == 1 => Self {
                files: schema
                    .files
                    .into_iter()
                    .take(MAX_RECENT_FILES)
                    .map(PathBuf::from)
                    .collect(),
            },
            _ => Self::default(),
        }
    }

    /// Atomically writes the list to `file` (temp file + rename; creates
    /// parent directories).
    pub fn save(&self, file: &Path) -> io::Result<()> {
        let schema = RecentSchema {
            version: 1,
            files: self
                .files
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
        };
        let json = serde_json::to_string_pretty(&schema)
            .map_err(|err| io::Error::other(err.to_string()))?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, file)
    }
}

#[cfg(test)]
mod test_temp {
    use std::fs;
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    pub(super) fn sanitize_module(module: &str) -> String {
        module
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    }

    pub(super) struct IsolatedTempDir(PathBuf);

    impl IsolatedTempDir {
        pub(super) fn new(tag: &str, module: &str) -> Self {
            let sanitized_module = sanitize_module(module);
            let base = std::env::temp_dir();
            let _ = fs::create_dir_all(&base);
            let pid = std::process::id();
            loop {
                let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                // Include sanitized module_path!() so twin test modules compiling
                // `text_editor_core` (gui_text_editor and showcase_editors) never collide
                // in parallel runs (B-1697, B-1726).
                let path = base.join(format!(
                    "native_gui_text_editor_{tag}_{sanitized_module}_{pid}_{seq}_{nanos}"
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create isolated temp dir {}: {err}", path.display()),
                }
            }
        }

        pub(super) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for IsolatedTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn temp_file(module: &str) -> (test_temp::IsolatedTempDir, PathBuf) {
        let dir = test_temp::IsolatedTempDir::new("core", module);
        let path = dir.path().join("doc.txt");
        (dir, path)
    }

    fn type_and_commit(doc: &mut Document, text: &str) {
        doc.set_text(text.to_owned());
        doc.commit_edit();
    }

    #[test]
    fn new_document_is_empty_and_clean() {
        let doc = Document::new();
        assert_eq!(doc.text(), "");
        assert!(doc.path().is_none());
        assert!(!doc.is_dirty());
        assert!(!doc.can_undo());
        assert!(!doc.can_redo());
    }

    #[test]
    fn set_text_marks_dirty_only_on_change() {
        let mut doc = Document::new();
        doc.set_text("hello".to_owned());
        assert!(doc.is_dirty());
        doc.set_text("hello".to_owned());
        assert!(doc.is_dirty()); // same content, still the one edit
    }

    #[test]
    fn new_document_resets_state() {
        let mut doc = Document::new();
        doc.set_text("draft".to_owned());
        doc.new_document();
        assert_eq!(doc.text(), "");
        assert!(!doc.is_dirty());
        assert!(doc.path().is_none());
    }

    #[test]
    fn save_without_target_returns_none() {
        let mut doc = Document::new();
        doc.set_text("untitled".to_owned());
        assert_eq!(doc.save().unwrap(), None);
    }

    #[test]
    fn save_as_writes_and_clears_dirty() {
        let (_dir, path) = temp_file(module_path!());
        let mut doc = Document::new();
        doc.set_text("content".to_owned());
        doc.save_as(&path).unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(doc.path(), Some(path.as_path()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "content");
    }

    #[test]
    fn open_loads_and_clears_dirty() {
        let (_dir, path) = temp_file(module_path!());
        std::fs::write(&path, "file text").unwrap();
        let mut doc = Document::new();
        doc.set_text("stale".to_owned());
        doc.open(&path).unwrap();
        assert_eq!(doc.text(), "file text");
        assert!(!doc.is_dirty());
        assert_eq!(doc.path(), Some(path.as_path()));
    }

    #[test]
    fn save_round_trips_through_current_path() {
        let (_dir, path) = temp_file(module_path!());
        let mut doc = Document::new();
        doc.set_text("first".to_owned());
        doc.save_as(&path).unwrap();
        doc.set_text("second".to_owned());
        assert!(doc.is_dirty());
        doc.save().unwrap().unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
    }

    /// PERSIST-002 (B-516): a failed write must leave the pre-existing file
    /// exactly as it was and keep the document dirty and on its old target.
    #[test]
    fn failed_save_preserves_the_existing_file_and_dirty_state() {
        let (_dir, path) = temp_file(module_path!());
        std::fs::write(&path, "precious").unwrap();
        let mut doc = Document::new();
        doc.open(&path).unwrap();
        type_and_commit(&mut doc, "replacement");
        assert!(doc.is_dirty());

        // Block the atomic temp slot with a directory so the write fails
        // before the rename could touch the target.
        let temporary = temp_sibling(&path);
        std::fs::create_dir(&temporary).unwrap();
        let error = doc
            .save()
            .expect_err("the blocked temp slot fails the save");
        assert!(!error.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "precious");
        assert!(doc.is_dirty(), "a failed save must stay dirty");
        assert_eq!(doc.path(), Some(path.as_path()));

        // Unblocking the slot lets the same save commit atomically.
        std::fs::remove_dir(&temporary).unwrap();
        doc.save().unwrap().unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "replacement");
        assert!(
            !temporary.exists(),
            "no temp file survives a successful save"
        );
    }

    #[test]
    fn open_missing_file_errors() {
        let mut doc = Document::new();
        let (_dir, missing) = temp_file(module_path!());
        assert!(doc.open(&missing).is_err());
    }

    // --- Undo/redo (APP-001, B-274) ----------------------------------------

    #[test]
    fn typing_bursts_commit_as_one_undo_step() {
        let mut doc = Document::new();
        doc.set_text("h".to_owned());
        doc.set_text("he".to_owned());
        doc.set_text("hel".to_owned());
        doc.commit_edit();
        assert!(doc.can_undo());
        assert!(doc.undo());
        assert_eq!(doc.text(), "");
        assert!(!doc.can_undo());
    }

    #[test]
    fn committed_edits_undo_and_redo_in_order() {
        let mut doc = Document::new();
        type_and_commit(&mut doc, "one");
        type_and_commit(&mut doc, "two");
        type_and_commit(&mut doc, "three");
        assert!(doc.undo());
        assert_eq!(doc.text(), "two");
        assert!(doc.undo());
        assert_eq!(doc.text(), "one");
        assert!(doc.redo());
        assert_eq!(doc.text(), "two");
        assert!(doc.redo());
        assert_eq!(doc.text(), "three");
        assert!(!doc.redo());
    }

    #[test]
    fn typing_after_undo_drops_the_redo_tail() {
        let mut doc = Document::new();
        type_and_commit(&mut doc, "one");
        type_and_commit(&mut doc, "two");
        assert!(doc.undo());
        assert!(doc.can_redo());
        doc.set_text("new".to_owned());
        assert!(!doc.can_redo());
        assert!(!doc.redo(), "redo is refused once new editing started");
        assert_eq!(doc.text(), "new");
        doc.commit_edit();
        assert!(doc.undo());
        assert_eq!(doc.text(), "one");
    }

    #[test]
    fn undo_past_the_save_point_clears_and_redo_restores_dirty() {
        let (_dir, path) = temp_file(module_path!());
        let mut doc = Document::new();
        type_and_commit(&mut doc, "first");
        doc.save_as(&path).unwrap();
        assert!(!doc.is_dirty());

        type_and_commit(&mut doc, "second");
        assert!(doc.is_dirty());
        assert!(doc.undo());
        assert_eq!(doc.text(), "first");
        assert!(!doc.is_dirty(), "undo back to the saved text is clean");
        assert!(doc.redo());
        assert_eq!(doc.text(), "second");
        assert!(doc.is_dirty(), "redo away from the saved text is dirty");
    }

    #[test]
    fn open_and_new_restart_the_history() {
        let (_dir, path) = temp_file(module_path!());
        std::fs::write(&path, "loaded").unwrap();
        let mut doc = Document::new();
        type_and_commit(&mut doc, "scratch");
        doc.open(&path).unwrap();
        assert!(!doc.can_undo());
        assert!(!doc.can_redo());
        assert!(!doc.undo());
        assert_eq!(doc.text(), "loaded");

        type_and_commit(&mut doc, "edited");
        doc.new_document();
        assert!(!doc.can_undo());
        assert_eq!(doc.text(), "");
    }

    #[test]
    fn history_is_bounded_by_max_history() {
        let mut doc = Document::new();
        for index in 0..(MAX_HISTORY + 20) {
            type_and_commit(&mut doc, &format!("step {index}"));
        }
        assert!(doc.history.len() <= MAX_HISTORY);
        // Undoing everything available still lands on a real snapshot, and the
        // live text stays consistent with the cursor.
        while doc.undo() {}
        assert!(doc.text().starts_with("step "));
        assert_eq!(doc.committed_text(), Some(doc.text()));
    }

    // --- Find and replace (APP-001, B-274) ---------------------------------

    #[test]
    fn find_next_finds_wraps_and_respects_case() {
        let mut doc = Document::new();
        doc.set_text("Alpha beta Alpha".to_owned());
        assert_eq!(doc.find_next("Alpha", 0, true), Some(0));
        assert_eq!(doc.find_next("Alpha", 1, true), Some(11));
        assert_eq!(
            doc.find_next("Alpha", 12, true),
            Some(0),
            "search wraps to the start"
        );
        assert_eq!(doc.find_next("alpha", 0, false), Some(0));
        assert_eq!(doc.find_next("alpha", 0, true), None);
        assert_eq!(doc.find_next("", 0, true), None);
        assert_eq!(doc.find_next("missing", 0, true), None);
        assert_eq!(doc.match_count("Alpha", true), 2);
        assert_eq!(doc.match_count("alpha", false), 2);
        assert_eq!(doc.match_count("", true), 0);
    }

    #[test]
    fn match_count_does_not_overlap_matches() {
        let mut doc = Document::new();
        doc.set_text("aaaa".to_owned());
        assert_eq!(doc.match_count("aa", true), 2);
        assert_eq!(doc.find_next("aa", 1, false), Some(1));
    }

    #[test]
    fn match_ordinal_numbers_matches_in_document_order() {
        let mut doc = Document::new();
        doc.set_text("cat dog cat bird cat".to_owned());
        assert_eq!(doc.match_ordinal("cat", 0, true), Some(1));
        assert_eq!(doc.match_ordinal("cat", 8, true), Some(2));
        assert_eq!(doc.match_ordinal("cat", 17, true), Some(3));
        assert_eq!(doc.match_ordinal("cat", 1, true), None, "not a match start");
        assert_eq!(doc.match_ordinal("", 0, true), None);
        assert_eq!(doc.match_ordinal("cat", 999, true), None);
    }

    #[test]
    fn replace_all_replaces_every_match_as_one_undo_step() {
        let mut doc = Document::new();
        type_and_commit(&mut doc, "cat dog cat bird cat");
        assert_eq!(doc.replace_all("cat", "fox", true), 3);
        assert_eq!(doc.text(), "fox dog fox bird fox");
        assert!(doc.is_dirty());
        assert!(doc.undo());
        assert_eq!(doc.text(), "cat dog cat bird cat");

        assert_eq!(doc.replace_all("", "x", true), 0);
        assert_eq!(doc.replace_all("missing", "x", true), 0);
        assert_eq!(doc.text(), "cat dog cat bird cat", "no match is a no-op");
    }

    #[test]
    fn replace_next_replaces_one_match_and_advances() {
        let mut doc = Document::new();
        type_and_commit(&mut doc, "one two one");
        assert_eq!(doc.replace_next("one", "1", 0, true), Some(0));
        assert_eq!(doc.text(), "1 two one");
        assert_eq!(doc.replace_next("one", "1", 1, true), Some(6));
        assert_eq!(doc.text(), "1 two 1");
        assert_eq!(doc.replace_next("one", "1", 0, true), None);
        assert_eq!(doc.match_count("1", true), 2);
    }

    #[test]
    fn find_and_replace_handle_non_ascii_texts() {
        let mut doc = Document::new();
        type_and_commit(&mut doc, "héllo wörld héllo");
        assert_eq!(doc.match_count("héllo", true), 2);
        assert_eq!(doc.find_next("héllo", 1, true), Some(14));
        assert_eq!(doc.replace_all("héllo", "hi", true), 2);
        assert_eq!(doc.text(), "hi wörld hi");
        // Case folding is ASCII-only; non-ASCII compares exactly.
        assert_eq!(doc.match_count("WÖRLD", false), 0);
        assert_eq!(doc.match_count("wörld", false), 1);
    }

    // --- Recent files (APP-001, B-274) -------------------------------------

    #[test]
    fn recent_files_dedupe_move_to_front_and_cap() {
        let mut recent = RecentFiles::default();
        for index in 0..(MAX_RECENT_FILES + 4) {
            recent.record(Path::new(&format!("/tmp/file-{index}.txt")));
        }
        assert_eq!(recent.len(), MAX_RECENT_FILES);
        assert_eq!(
            recent.files().first().unwrap(),
            Path::new(&format!("/tmp/file-{}.txt", MAX_RECENT_FILES + 3))
        );
        assert_eq!(
            recent.files().last().unwrap(),
            Path::new(&format!("/tmp/file-{}.txt", 4)),
            "the oldest entries fall off the end"
        );

        recent.record(Path::new("/tmp/file-5.txt"));
        assert_eq!(recent.len(), MAX_RECENT_FILES, "re-recording never grows");
        assert_eq!(
            recent.files().first().unwrap(),
            Path::new("/tmp/file-5.txt")
        );

        recent.remove(Path::new("/tmp/file-5.txt"));
        assert_eq!(
            recent.files().first().unwrap(),
            Path::new("/tmp/file-13.txt"),
            "removal leaves the next-most-recent entry on top"
        );
        recent.clear();
        assert!(recent.is_empty());
    }

    #[test]
    fn recent_files_round_trip_through_versioned_json() {
        let dir = test_temp::IsolatedTempDir::new("recent", module_path!());
        let file = RecentFiles::default_path(dir.path());
        assert_eq!(
            file,
            dir.path()
                .join("native-gui")
                .join("text_editor")
                .join("recent.json")
        );
        let mut recent = RecentFiles::default();
        recent.record(Path::new("/tmp/one.txt"));
        recent.record(Path::new("/tmp/two.txt"));
        recent.save(&file).unwrap();
        assert!(file.exists(), "save creates the directory tree");

        let loaded = RecentFiles::load(&file);
        assert_eq!(loaded, recent);

        // Missing files and foreign versions load empty instead of failing.
        assert!(RecentFiles::load(&dir.path().join("missing.json")).is_empty());
        std::fs::write(&file, "{\"version\": 99, \"files\": [\"/tmp/three.txt\"]}").unwrap();
        assert!(RecentFiles::load(&file).is_empty());
        std::fs::write(&file, "not json at all").unwrap();
        assert!(RecentFiles::load(&file).is_empty());
    }

    /// B-1697 / B-1726 regression: consecutive/concurrent callers and twin
    /// `#[path]` module mounts must get distinct temp directories and clean them
    /// up on drop.
    #[test]
    fn isolated_temp_dir_isolates_concurrent_and_twin_module_dirs_b1726() {
        let module_tag = test_temp::sanitize_module(module_path!());
        let paths: Vec<PathBuf> = {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    std::thread::spawn(|| {
                        (0..4)
                            .map(|_| {
                                let dir = test_temp::IsolatedTempDir::new("b1726", module_path!());
                                assert!(dir.path().is_dir(), "temp dir must exist on disk");
                                dir
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();

            let mut guards = Vec::new();
            let mut seen = HashSet::new();
            for handle in handles {
                for dir in handle.join().expect("thread join") {
                    let name = dir
                        .path()
                        .file_name()
                        .and_then(|n| n.to_str())
                        .expect("utf-8 temp dir name");
                    assert!(
                        name.contains(&module_tag),
                        "temp dir name {name} must carry module tag {module_tag}"
                    );
                    assert!(
                        seen.insert(dir.path().to_path_buf()),
                        "duplicate temp dir allocated: {}",
                        dir.path().display()
                    );
                    guards.push(dir);
                }
            }

            let twin_a = test_temp::IsolatedTempDir::new(
                "b1726",
                "gui_text_editor::text_editor_core::tests",
            );
            let twin_b = test_temp::IsolatedTempDir::new(
                "b1726",
                "gui_text_editor::showcase_editors::text_editor_core::tests",
            );
            assert_ne!(twin_a.path(), twin_b.path());
            assert!(seen.insert(twin_a.path().to_path_buf()));
            assert!(seen.insert(twin_b.path().to_path_buf()));
            guards.push(twin_a);
            guards.push(twin_b);
            seen.into_iter().collect()
        };

        for path in paths {
            assert!(
                !path.exists(),
                "RAII drop must remove isolated temp dir {}",
                path.display()
            );
        }
    }
}

#[cfg(test)]
mod reload_tests {
    use super::*;
    #[test]
    fn go_to_line_uses_character_offsets() {
        let mut doc = Document::new();
        doc.set_text("é\r\nsecond\n".into());
        assert_eq!(doc.line_offset(0), None);
        assert_eq!(doc.line_offset(2), Some(3));
        assert_eq!(doc.line_offset(3), Some(10));
        assert_eq!(doc.line_offset(4), None);
    }
    #[test]
    fn reload_preserves_dirty_text_until_confirmed_and_missing_file_never_erases() {
        let dir = super::test_temp::IsolatedTempDir::new("reload", module_path!());
        let path = dir.path().join("reload.txt");
        fs::write(&path, "first").unwrap();
        let mut doc = Document::new();
        doc.open(&path).unwrap();
        fs::write(&path, "second longer").unwrap();
        assert!(doc.take_disk_change());
        assert!(!doc.take_disk_change());
        assert!(doc.reload(false).unwrap());
        assert_eq!(doc.text(), "second longer");
        doc.set_text("local edit".into());
        fs::write(&path, "third").unwrap();
        assert!(doc.take_disk_change());
        assert!(!doc.reload(false).unwrap());
        assert_eq!(doc.text(), "local edit");
        assert!(doc.reload(true).unwrap());
        assert_eq!(doc.text(), "third");
        fs::remove_file(&path).unwrap();
        assert!(doc.reload(true).is_err());
        assert_eq!(doc.text(), "third");
    }
}
