//! Backend-agnostic notepad document model (defense review R-01, backlog
//! B-039). Pure Rust — no `native_gui_rs` dependency — so the whole document
//! workflow (open, save, dirty tracking) is unit-testable headlessly.
//!
//! The GUI entry point (`gui_notepad`) stays a thin shell: widgets + event
//! loop; all file and state semantics live here.

use std::fs;
use std::path::{Path, PathBuf};

/// A single notepad document: where it lives, what it says, and whether it
/// has unsaved changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    path: Option<PathBuf>,
    text: String,
    dirty: bool,
}

impl Document {
    pub fn new() -> Self {
        Self::default()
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
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Updates the text (marks the document dirty when it actually changed).
    pub fn set_text(&mut self, text: String) {
        if self.text != text {
            self.dirty = true;
        }
        self.text = text;
    }

    /// Resets to an empty, untitled, clean document.
    pub fn new_document(&mut self) {
        self.path = None;
        self.text.clear();
        self.dirty = false;
    }

    /// Loads `path` into the document. The document is clean afterwards.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let content = fs::read_to_string(path).map_err(|err| err.to_string())?;
        self.path = Some(path.to_path_buf());
        self.text = content;
        self.dirty = false;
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
        fs::write(&path, &self.text).map_err(|err| err.to_string())?;
        self.dirty = false;
        Ok(Some(path))
    }

    /// Saves the document to `path` and makes it the new save target.
    pub fn save_as(&mut self, path: &Path) -> Result<PathBuf, String> {
        fs::write(path, &self.text).map_err(|err| err.to_string())?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ngrs_notepad_core_{nanos}.txt"))
    }

    #[test]
    fn new_document_is_empty_and_clean() {
        let doc = Document::new();
        assert_eq!(doc.text(), "");
        assert!(doc.path().is_none());
        assert!(!doc.is_dirty());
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
        let path = temp_file();
        let mut doc = Document::new();
        doc.set_text("content".to_owned());
        doc.save_as(&path).unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(doc.path(), Some(path.as_path()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "content");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn open_loads_and_clears_dirty() {
        let path = temp_file();
        std::fs::write(&path, "file text").unwrap();
        let mut doc = Document::new();
        doc.set_text("stale".to_owned());
        doc.open(&path).unwrap();
        assert_eq!(doc.text(), "file text");
        assert!(!doc.is_dirty());
        assert_eq!(doc.path(), Some(path.as_path()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_round_trips_through_current_path() {
        let path = temp_file();
        let mut doc = Document::new();
        doc.set_text("first".to_owned());
        doc.save_as(&path).unwrap();
        doc.set_text("second".to_owned());
        assert!(doc.is_dirty());
        doc.save().unwrap().unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn open_missing_file_errors() {
        let mut doc = Document::new();
        let missing = temp_file();
        assert!(doc.open(&missing).is_err());
    }
}
