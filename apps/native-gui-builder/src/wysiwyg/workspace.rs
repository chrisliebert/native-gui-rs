//! Multi-document builder workspace (PLAN-005 / B-296).
//!
//! The workspace owns one [`EditorShell`] per open document, so every tab
//! keeps its own undo history, selection, dirty flag, and geometry — the
//! per-document state the plan's F11 group ("workspace and persistence")
//! asks for. Alongside the tabs it owns the persisted most-recently-used
//! design list. Every path lives under `Ui::app_data_dir()` (plan section 4:
//! never CWD-relative).
//!
//! Single-journal note: the shared autosave journal (PLAN-003) describes the
//! most recently active document. Switching tabs is the caller's flush point
//! ([`EditorShell::autosave_flush`]) because the workspace has no clock;
//! per-tab journals are a follow-up (see the B-296 row notes).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::document::DesignDocument;
use super::shell::EditorShell;

/// Recents-store schema name.
pub const RECENTS_SCHEMA: &str = "native-gui-design-recents";
/// Recents-store version (independent of the design schema version).
pub const RECENTS_VERSION: u32 = 1;
/// File name inside the editor's app-data folder.
pub const RECENTS_FILE_NAME: &str = "recent-designs.json";
/// How many recent designs the MRU store keeps.
pub const MAX_RECENTS: usize = 10;

/// The persisted most-recently-used design list (PLAN-005).
///
/// The store is a convenience, never a correctness store: a missing or
/// corrupt file loads as an empty list, a newer version is refused without
/// being overwritten, and write failures are reported but never block an
/// open.
#[derive(Debug, Clone)]
pub struct RecentDesigns {
    path: PathBuf,
    entries: Vec<PathBuf>,
}

/// On-disk envelope for the recents list.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonRecents {
    schema: String,
    version: u32,
    entries: Vec<String>,
}

impl RecentDesigns {
    /// The recents-store path under an app-data root, mirroring the
    /// `native-gui/wysiwyg-editor/` folder the design file uses.
    pub fn store_path(app_data_dir: &Path) -> PathBuf {
        app_data_dir
            .join("native-gui")
            .join("wysiwyg-editor")
            .join(RECENTS_FILE_NAME)
    }

    /// Loads the store at `path` (missing, corrupt, or newer files load
    /// empty; a newer file is never rewritten by [`Self::touch`] — see
    /// [`Self::persist`]).
    pub fn load(path: PathBuf) -> Self {
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|source| serde_json::from_str::<JsonRecents>(&source).ok())
            .filter(|json| json.schema == RECENTS_SCHEMA && json.version <= RECENTS_VERSION)
            .map(|json| json.entries.into_iter().map(PathBuf::from).collect())
            .unwrap_or_default();
        let mut recents = Self { path, entries };
        recents.normalize();
        recents
    }

    /// The store's own path (for tests and status lines).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Recent designs, most recent first.
    pub fn entries(&self) -> &[PathBuf] {
        &self.entries
    }

    /// Records `path` as the most recent design and persists the list.
    pub fn touch(&mut self, path: &Path) -> Result<(), String> {
        self.entries.retain(|entry| entry != path);
        self.entries.insert(0, path.to_path_buf());
        self.normalize();
        self.persist()
    }

    /// Forgets one entry (for example a design file that no longer exists).
    pub fn forget(&mut self, path: &Path) -> Result<(), String> {
        self.entries.retain(|entry| entry != path);
        self.persist()
    }

    /// Drops duplicates (keeping the first, most recent, occurrence) and
    /// caps the list at [`MAX_RECENTS`].
    fn normalize(&mut self) {
        let mut seen: HashSet<PathBuf> = HashSet::new();
        self.entries.retain(|entry| seen.insert(entry.clone()));
        self.entries.truncate(MAX_RECENTS);
    }

    /// Atomic write (temp file plus rename), like the journal. A store file
    /// written by a newer build is left untouched: `touch` refuses before
    /// writing.
    fn persist(&self) -> Result<(), String> {
        if let Some(version) = newer_on_disk(&self.path) {
            return Err(format!(
                "recent-designs store was written by a newer build (v{version}); leaving it untouched"
            ));
        }
        let json = serde_json::to_string_pretty(&JsonRecents {
            schema: RECENTS_SCHEMA.to_owned(),
            version: RECENTS_VERSION,
            entries: self
                .entries
                .iter()
                .map(|entry| entry.display().to_string())
                .collect(),
        })
        .map_err(|err| format!("recents serialize: {err}"))?;
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
        }
        let mut temp = self.path.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        std::fs::write(&temp, json).map_err(|error| format!("{}: {error}", temp.display()))?;
        std::fs::rename(&temp, &self.path)
            .map_err(|error| format!("{}: {error}", self.path.display()))
    }
}

/// The envelope version on disk when it is newer than this build supports.
fn newer_on_disk(path: &Path) -> Option<u32> {
    let source = std::fs::read_to_string(path).ok()?;
    let json: JsonRecents = serde_json::from_str(&source).ok()?;
    (json.version > RECENTS_VERSION).then_some(json.version)
}

/// One open document: its editor shell (per-document undo history, selection,
/// and dirty state) plus the tab metadata the workspace needs.
pub struct Tab {
    pub shell: EditorShell,
    /// Where the design was opened from or last saved to (`None` = untitled).
    pub path: Option<PathBuf>,
    /// Display title (file stem, or `Untitled`).
    pub title: String,
}

impl Tab {
    fn fresh(title: &str) -> Self {
        Self {
            shell: EditorShell::new(title),
            path: None,
            title: title.to_owned(),
        }
    }
}

/// The autosave wiring applied to every tab (PLAN-003).
#[derive(Debug, Clone)]
struct JournalSetup {
    path: PathBuf,
    debounce_ms: u64,
}

/// The multi-document workspace: tabs plus the shared MRU store (PLAN-005).
pub struct Workspace {
    tabs: Vec<Tab>,
    active: usize,
    recents: RecentDesigns,
    journal: Option<JournalSetup>,
}

impl Workspace {
    /// A workspace with one fresh untitled document and `recents` loaded.
    pub fn new(recents: RecentDesigns) -> Self {
        Self {
            tabs: vec![Tab::fresh("Untitled")],
            active: 0,
            recents,
            journal: None,
        }
    }

    /// Number of open documents (never zero).
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// True when no document is open (never in practice).
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Index of the active document.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// The active document's editor state.
    pub fn active_shell(&self) -> &EditorShell {
        &self.tabs[self.active].shell
    }

    /// The active document's editor state, mutably.
    pub fn active_shell_mut(&mut self) -> &mut EditorShell {
        &mut self.tabs[self.active].shell
    }

    /// The tab at `index`.
    pub fn tab(&self, index: usize) -> Option<&Tab> {
        self.tabs.get(index)
    }

    /// Tab labels for the tab strip; a trailing `*` marks unsaved changes.
    pub fn tab_titles(&self) -> Vec<String> {
        self.tabs
            .iter()
            .map(|tab| {
                if tab.shell.is_dirty() {
                    format!("{} *", tab.title)
                } else {
                    tab.title.clone()
                }
            })
            .collect()
    }

    /// Activates the tab at `index`. Returns `true` when the active document
    /// changed. Flushing the outgoing document's journal is the caller's job
    /// (it owns the clock).
    pub fn activate(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || index == self.active {
            return false;
        }
        self.active = index;
        true
    }

    /// Adds a fresh untitled document and activates it.
    pub fn new_tab(&mut self, title: &str) -> usize {
        let index = self.tabs.len();
        self.tabs.push(Tab::fresh(title));
        self.active = index;
        self.apply_journal_to_active();
        index
    }

    /// Adds an unsaved design — a first-run template (PLAN-008) — as a new
    /// tab. The tab has no path yet and counts as dirty until it is saved.
    pub fn new_tab_from_document(&mut self, title: &str, document: DesignDocument) -> usize {
        let mut shell = EditorShell::new(title);
        shell.open_unsaved(document);
        self.push_tab(shell, None, title.to_owned())
    }

    /// Adds a prepared shell (recovered autosave) and activates it.
    pub fn push_tab(&mut self, shell: EditorShell, path: Option<PathBuf>, title: String) -> usize {
        let index = self.tabs.len();
        self.tabs.push(Tab { shell, path, title });
        self.active = index;
        self.apply_journal_to_active();
        index
    }

    /// Opens `path` as a new tab and records it as recent. The open never
    /// discards another document, so it needs no dirty guard.
    pub fn open_tab(&mut self, path: &Path) -> Result<usize, String> {
        let title = title_for(path);
        let mut shell = EditorShell::new(&title);
        shell.load_from(path)?;
        let index = self.push_tab(shell, Some(path.to_path_buf()), title);
        // Best-effort MRU: a read-only app-data folder must not block opens.
        let _ = self.recents.touch(path);
        Ok(index)
    }

    /// True when the document at `index` has unsaved committed edits.
    pub fn tab_dirty(&self, index: usize) -> bool {
        self.tabs.get(index).is_some_and(|tab| tab.shell.is_dirty())
    }

    /// True when any open document has unsaved committed edits (exit guard).
    pub fn any_dirty(&self) -> bool {
        self.tabs.iter().any(|tab| tab.shell.is_dirty())
    }

    /// Closes the document at `index`. Closing the last tab leaves a fresh
    /// untitled document, so the editor always has somewhere to draw.
    /// Returns `true` when the active document changed.
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::fresh("Untitled"));
            self.active = 0;
            self.apply_journal_to_active();
            return true;
        }
        if index < self.active {
            self.active -= 1;
            return false;
        }
        if index == self.active {
            self.active = self.active.min(self.tabs.len() - 1);
            self.apply_journal_to_active();
            return true;
        }
        false
    }

    /// Saves the active document: to its own path when it has one, else to
    /// `fallback`. Updates the tab title and path, re-points the journal, and
    /// records the file as recent. Returns the path written.
    pub fn save_active(&mut self, fallback: &Path) -> Result<PathBuf, String> {
        let path = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.path.clone())
            .unwrap_or_else(|| fallback.to_path_buf());
        self.tabs[self.active].shell.save_to(&path)?;
        let title = title_for(&path);
        let tab = &mut self.tabs[self.active];
        tab.path = Some(path.clone());
        tab.title = title;
        self.apply_journal_to_active();
        let _ = self.recents.touch(&path);
        Ok(path)
    }

    /// The MRU store.
    pub fn recents(&self) -> &RecentDesigns {
        &self.recents
    }

    /// Enables the shared autosave journal for the active document and every
    /// document opened later (one journal holds the most recently active
    /// document; the caller flushes before switching tabs).
    pub fn enable_autosave(&mut self, path: PathBuf, debounce_ms: u64) {
        self.journal = Some(JournalSetup { path, debounce_ms });
        self.apply_journal_to_active();
    }

    /// Points the active document's journal at its current design path.
    fn apply_journal_to_active(&mut self) {
        let Some(journal) = self.journal.clone() else {
            return;
        };
        let tab = &mut self.tabs[self.active];
        tab.shell
            .enable_autosave(journal.path, tab.path.clone(), journal.debounce_ms);
    }
}

/// Display title for a design path: the full `.native-gui-design.json` suffix is
/// stripped, so `list.native-gui-design.json` titles as `list`.
fn title_for(path: &Path) -> String {
    const DESIGN_SUFFIX: &str = ".native-gui-design.json";
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = name
        .strip_suffix(DESIGN_SUFFIX)
        .map(str::to_owned)
        .or_else(|| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    if stem.is_empty() {
        "Untitled".to_owned()
    } else {
        stem
    }
}

#[cfg(test)]
mod tests {
    use super::super::commands::EditorCommand;
    use super::super::document::DesignDocument;
    use super::super::json;
    use super::*;
    use native_gui::WidgetKind;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("native-gui-workspace-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn recents_touch_dedupes_orders_and_persists() {
        let dir = temp_dir("recents");
        let store = dir.join(RECENTS_FILE_NAME);
        let mut recents = RecentDesigns::load(store.clone());
        assert!(recents.entries().is_empty(), "a missing store loads empty");

        recents
            .touch(Path::new("/designs/a.json"))
            .expect("touch a");
        recents
            .touch(Path::new("/designs/b.json"))
            .expect("touch b");
        recents
            .touch(Path::new("/designs/a.json"))
            .expect("touch a again");
        assert_eq!(
            recents.entries().to_vec(),
            vec![
                PathBuf::from("/designs/a.json"),
                PathBuf::from("/designs/b.json")
            ],
            "most recent first, no duplicates"
        );

        let reloaded = RecentDesigns::load(store);
        assert_eq!(reloaded.entries(), recents.entries(), "round-trips on disk");
    }

    #[test]
    fn recents_cap_at_the_limit() {
        let dir = temp_dir("cap");
        let mut recents = RecentDesigns::load(dir.join(RECENTS_FILE_NAME));
        for index in 0..(MAX_RECENTS + 3) {
            let path = format!("/designs/{index}.json");
            recents.touch(Path::new(&path)).expect("touch");
        }
        assert_eq!(recents.entries().len(), MAX_RECENTS);
        assert_eq!(
            recents.entries()[0],
            PathBuf::from(format!("/designs/{}.json", MAX_RECENTS + 2))
        );
    }

    #[test]
    fn recents_refuse_corrupt_and_newer_stores() {
        let dir = temp_dir("refuse");
        let store = dir.join(RECENTS_FILE_NAME);
        std::fs::write(&store, "{ not json").expect("corrupt write");
        assert!(RecentDesigns::load(store.clone()).entries().is_empty());

        let newer = r#"{"schema":"native-gui-design-recents","version":99,"entries":["/designs/new.json"]}"#;
        std::fs::write(&store, newer).expect("newer write");
        let mut recents = RecentDesigns::load(store.clone());
        assert!(recents.entries().is_empty(), "a newer store loads empty");
        assert!(
            recents.touch(Path::new("/designs/old.json")).is_err(),
            "a newer store is never overwritten"
        );
        assert_eq!(std::fs::read_to_string(&store).expect("read back"), newer);
    }

    #[test]
    fn tabs_keep_per_document_undo_and_selection_state() {
        let dir = temp_dir("tabs");
        let mut workspace = Workspace::new(RecentDesigns::load(dir.join(RECENTS_FILE_NAME)));
        assert_eq!(workspace.len(), 1);

        // Edit the first document: placement selects the new node and pushes
        // an undoable command.
        workspace.active_shell_mut().arm(WidgetKind::Button);
        let placed = workspace
            .active_shell_mut()
            .pointer_down((40, 24))
            .expect("armed click places");
        let placed_id = match &placed {
            EditorCommand::AddNode { nodes, .. } => nodes[0].id,
            _ => panic!("placement emits AddNode"),
        };
        assert!(workspace.tab_dirty(0));

        // A second document starts clean, empty, and without history.
        let second = workspace.new_tab("Untitled");
        assert_eq!(workspace.active_index(), second);
        assert!(!workspace.tab_dirty(second));
        assert_eq!(
            workspace.active_shell().doc.nodes.len(),
            1,
            "empty document"
        );
        assert!(!workspace.active_shell().history.can_undo());
        assert_eq!(workspace.active_shell().primary(), None);

        // Switching back restores the first document's selection, history,
        // and dirty state (per-document state, PLAN-005).
        assert!(workspace.activate(0));
        assert_eq!(workspace.active_shell().primary(), Some(placed_id));
        assert!(workspace.active_shell().history.can_undo());
        assert!(workspace.tab_dirty(0));
        assert_eq!(workspace.active_shell().doc.nodes.len(), 2);
        assert!(
            !workspace.activate(0),
            "activating the active tab is a no-op"
        );
    }

    #[test]
    fn open_tab_loads_records_recents_and_close_keeps_one_document() {
        let dir = temp_dir("open");
        let store = dir.join(RECENTS_FILE_NAME);
        let first = dir.join("first.native-gui-design.json");
        let second = dir.join("second.native-gui-design.json");
        std::fs::write(
            &first,
            json::save(&DesignDocument::new("First")).expect("save first"),
        )
        .expect("write first");
        std::fs::write(
            &second,
            json::save(&DesignDocument::new("Second")).expect("save second"),
        )
        .expect("write second");

        let mut workspace = Workspace::new(RecentDesigns::load(store.clone()));
        assert_eq!(workspace.open_tab(&first).expect("open first"), 1);
        assert_eq!(workspace.tab_titles()[1], "first", "title is the file stem");
        assert_eq!(workspace.recents().entries()[0], first);
        assert_eq!(workspace.open_tab(&second).expect("open second"), 2);
        assert_eq!(workspace.len(), 3, "untitled + two designs");
        assert_eq!(
            workspace.recents().entries().to_vec(),
            vec![second.clone(), first.clone()],
            "most recent first"
        );
        assert_eq!(
            RecentDesigns::load(store).entries(),
            workspace.recents().entries(),
            "the store persisted"
        );

        // Closing a tab before the active one keeps the active document but
        // shifts its index.
        assert!(!workspace.close_tab(0));
        assert_eq!(workspace.active_index(), 1);
        assert_eq!(workspace.len(), 2);
        // Closing the active tab activates its neighbour.
        assert!(workspace.close_tab(1));
        assert_eq!(workspace.len(), 1);
        assert_eq!(workspace.active_index(), 0);
        // Closing the last document leaves a fresh untitled one.
        assert!(workspace.close_tab(0));
        assert_eq!(workspace.len(), 1);
        assert!(!workspace.tab_dirty(0));
        assert_eq!(workspace.tab_titles().to_vec(), vec!["Untitled".to_owned()]);
        assert_eq!(workspace.active_index(), 0);
    }

    #[test]
    fn save_active_writes_records_and_retitles() {
        let dir = temp_dir("save");
        let fallback = dir.join("default.native-gui-design.json");
        let mut workspace = Workspace::new(RecentDesigns::load(dir.join(RECENTS_FILE_NAME)));
        workspace.active_shell_mut().arm(WidgetKind::Label);
        assert!(workspace
            .active_shell_mut()
            .pointer_down((16, 16))
            .is_some());
        assert!(workspace.any_dirty());

        let written = workspace.save_active(&fallback).expect("save");
        assert_eq!(written, fallback);
        assert!(fallback.exists());
        assert!(!workspace.any_dirty(), "save is the dirty baseline");
        assert_eq!(
            workspace.tab_titles().to_vec(),
            vec!["default".to_owned()],
            "the tab drops the dirty marker and the suffix"
        );
        assert_eq!(
            workspace.recents().entries()[0],
            fallback,
            "saved files become recent"
        );

        // Saving again writes to the tab's own path, not the fallback.
        let other = dir.join("other.native-gui-design.json");
        let written = workspace.save_active(&other).expect("save again");
        assert_eq!(written, fallback);
        assert!(!other.exists());
    }
}
