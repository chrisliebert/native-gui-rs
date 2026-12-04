//! Preview and guarded, journaled batch application.
//!
//! Rules operate on the filename stem, preserving the extension: literal replacement
//! of the stem, prefix, optional appended number, suffix, then extension.
//! Numbering follows selection order.
//! Portable MVP names are ASCII only; Unicode equivalence/case folding is
//! deliberately not approximated. Metadata snapshots are advisory, not stable
//! identities or protection against concurrent pathname replacement.

pub mod guarded;
pub mod shell;

#[allow(unused_imports)]
pub use guarded::{
    AnchoredDirectory, FileIdentity, GuardedRenameEngine, GuardedRenameError, ItemStatus,
    JournalItem, JournalPhase, RecoveryReport, RenameJournal,
};

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

pub const MAX_ENTRIES: usize = 4096;
pub const APPLY_GATE: &str =
    "Create a conflict-free preview, then confirm Apply. No files changed yet.";

pub const KNOWN_DOUBLE_EXTENSIONS: &[&str] =
    &[".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar.z"];

/// Splits a filename into stem and extension:
/// - Known compound extensions (such as `.tar.gz`) are treated as a single extension if preceded by a stem.
/// - Single extensions split at the last `.` that is not the first character.
/// - Dotfiles (e.g. `.bashrc`) and names without dots have an empty extension.
pub fn split_stem_extension(name: &str) -> (&str, &str) {
    for &double_ext in KNOWN_DOUBLE_EXTENSIONS {
        if name.len() > double_ext.len() {
            let suffix_idx = name.len() - double_ext.len();
            if name[suffix_idx..].eq_ignore_ascii_case(double_ext) {
                return (&name[..suffix_idx], &name[suffix_idx..]);
            }
        }
    }
    match name.rfind('.') {
        Some(pos) if pos > 0 => (&name[..pos], &name[pos..]),
        _ => (name, ""),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rules {
    pub prefix: String,
    pub suffix: String,
    pub replacement: Option<(String, String)>,
    pub numbering: Option<Numbering>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbering {
    pub start: u64,
    pub width: usize,
}

impl Rules {
    pub fn destination(&self, source: &str, index: usize) -> Result<String, Error> {
        if self
            .replacement
            .as_ref()
            .is_some_and(|(from, _)| from.is_empty())
        {
            return Err(Error(
                "Literal replacement must have nonempty search text".into(),
            ));
        }
        let (stem, ext) = split_stem_extension(source);
        let replaced_stem = match &self.replacement {
            Some((from, to)) => stem.replace(from, to),
            None => stem.to_owned(),
        };
        let number = match &self.numbering {
            Some(number) => {
                if number.width > 20 {
                    return Err(Error("Number width must be between 0 and 20".into()));
                }
                let value = number
                    .start
                    .checked_add(u64::try_from(index).map_err(|_| Error("Index overflow".into()))?)
                    .ok_or_else(|| Error("Numbering overflow".into()))?;
                format!("{value:0width$}", width = number.width)
            }
            None => String::new(),
        };
        Ok(format!(
            "{}{replaced_stem}{number}{}{ext}",
            self.prefix, self.suffix
        ))
    }
}

pub fn validate_name(name: &str) -> Result<(), Error> {
    let invalid = name.is_empty()
        || name == "."
        || name == ".."
        || name.len() > 255
        || !name.is_ascii()
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|ch| ch.is_ascii_control() || "<>:\"/\\|?*".contains(ch));
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || (base.len() == 4
        && (base.starts_with("COM") || base.starts_with("LPT"))
        && matches!(base.as_bytes()[3], b'1'..=b'9'));
    if invalid || reserved {
        return Err(Error(format!(
            "Invalid portable filename {name:?}: use a non-reserved ASCII basename (1-255 bytes), no separators, controls, <>:\"|?*, or trailing dot/space"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: EntryKind,
    pub len: u64,
    pub modified: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub directory: PathBuf,
    pub entries: Vec<Entry>,
}

fn io_error(action: &str, path: &Path, error: std::io::Error) -> Error {
    Error(format!("{action} {}: {error}", path.display()))
}

fn check_directory_path(directory: &Path) -> Result<(), Error> {
    if !directory.is_absolute() {
        return Err(Error("Choose an absolute directory path".into()));
    }
    let mut ancestor = PathBuf::new();
    for component in directory.components() {
        if matches!(component, Component::ParentDir | Component::CurDir) {
            return Err(Error(
                "Directory path must not contain dot components".into(),
            ));
        }
        ancestor.push(component);
        if matches!(component, Component::Prefix(_)) {
            continue;
        }
        let metadata = fs::symlink_metadata(&ancestor)
            .map_err(|error| io_error("Inspect directory", &ancestor, error))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(Error(format!(
                "Refusing symlink or non-directory component: {}",
                ancestor.display()
            )));
        }
    }
    Ok(())
}

/// Checks cancellation before each directory entry. Only enumerates names and
/// lstat-style metadata; never opens file contents, traverses children or writes.
/// Ancestor checks are advisory: pathname races are handled by the guarded
/// rename engine.
pub fn scan_with_cancel(
    directory: &Path,
    mut cancelled: impl FnMut() -> bool,
) -> Result<Snapshot, Error> {
    if cancelled() {
        return Err(Error("Preview cancelled; no files changed".into()));
    }
    check_directory_path(directory)?;
    let listing =
        fs::read_dir(directory).map_err(|error| io_error("List directory", directory, error))?;
    let mut entries = Vec::new();
    for item in listing {
        if cancelled() {
            return Err(Error("Preview cancelled; no files changed".into()));
        }
        if entries.len() == MAX_ENTRIES {
            return Err(Error(format!(
                "Directory exceeds preview limit of {MAX_ENTRIES} entries"
            )));
        }
        let item = item.map_err(|error| io_error("Read directory entry", directory, error))?;
        let path = item.path();
        let name = item.file_name().into_string().map_err(|_| {
            Error("Directory contains a non-UTF-8 name; preview cannot safely represent it".into())
        })?;
        let metadata =
            fs::symlink_metadata(&path).map_err(|error| io_error("Inspect entry", &path, error))?;
        let kind = if metadata.file_type().is_symlink() {
            EntryKind::Symlink
        } else if metadata.is_file() {
            EntryKind::File
        } else if metadata.is_dir() {
            EntryKind::Directory
        } else {
            EntryKind::Other
        };
        entries.push(Entry {
            name,
            kind,
            len: metadata.len(),
            modified: metadata
                .modified()
                .map_err(|error| io_error("Read metadata", &path, error))?,
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Snapshot {
        directory: directory.to_owned(),
        entries,
    })
}

pub fn scan(directory: &Path) -> Result<Snapshot, Error> {
    scan_with_cancel(directory, || false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub source: String,
    pub destination: String,
    pub conflicts: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Preview {
    pub snapshot: Snapshot,
    pub operations: Vec<Operation>,
    identities: Option<(FileIdentity, HashMap<String, FileIdentity>)>,
}

impl Preview {
    pub fn has_conflicts(&self) -> bool {
        self.operations.iter().any(|op| !op.conflicts.is_empty())
    }

    pub fn has_warnings(&self) -> bool {
        self.operations.iter().any(|op| !op.warnings.is_empty())
    }

    pub fn rows(&self) -> Vec<String> {
        self.operations
            .iter()
            .map(|op| {
                let status = if op.conflicts.is_empty() {
                    if op.source == op.destination {
                        "Unchanged (not applied)".to_owned()
                    } else if !op.warnings.is_empty() {
                        format!(
                            "Warning: {} (preview only; guarded staging required)",
                            op.warnings.join("; ")
                        )
                    } else {
                        "Preview only; guarded staging required".to_owned()
                    }
                } else {
                    op.conflicts.join("; ")
                };
                format!("{} -> {} | {status}", op.source, op.destination)
            })
            .collect()
    }

    /// Detects observable inventory/metadata changes only, NOT stable identity.
    pub fn recheck_advisory(&self) -> Result<(), Error> {
        let current = scan(&self.snapshot.directory)?;
        if current != self.snapshot {
            return Err(Error(
                "Directory inventory/metadata changed; discard preview and rescan".into(),
            ));
        }
        Ok(())
    }

    /// Preflight only; mutation must always use execute_guarded after confirmation.
    pub fn request_apply(&self) -> Result<(), Error> {
        if self.has_conflicts() {
            return Err(Error("Resolve preview conflicts first".into()));
        }
        self.recheck_advisory()?;
        let (directory, identities) = self
            .identities
            .as_ref()
            .ok_or_else(|| Error("Stable identity unavailable; refusing Apply".into()))?;
        if FileIdentity::from_path_no_follow(&self.snapshot.directory)
            .map_err(|e| Error(e.to_string()))?
            != *directory
        {
            return Err(Error("Directory identity changed; rescan".into()));
        }
        for (name, expected) in identities {
            if FileIdentity::from_path_no_follow(&self.snapshot.directory.join(name))
                .map_err(|e| Error(e.to_string()))?
                != *expected
            {
                return Err(Error(format!("Source identity changed: {name}; rescan")));
            }
        }
        Ok(())
    }

    /// Executes the verified conflict-free preview using the guarded rename engine.
    /// Performs atomic no-replace moves, staged swaps/cycles, durable crash journaling,
    /// identity verification, and clean rollback on error or cancellation.
    pub fn execute_guarded(
        &self,
        is_cancelled: impl Fn() -> bool,
    ) -> Result<Vec<(String, String)>, GuardedRenameError> {
        if self.has_conflicts() {
            return Err(GuardedRenameError::Io(
                "Cannot execute plan with unresolved conflicts".into(),
            ));
        }
        self.request_apply()
            .map_err(|e| GuardedRenameError::Io(e.0))?;

        let anchored = AnchoredDirectory::open(&self.snapshot.directory)?;
        if anchored.identity() != self.identities.as_ref().unwrap().0 {
            return Err(GuardedRenameError::DirectoryIdentityMismatch);
        }
        let engine = GuardedRenameEngine::new(&anchored);

        let mappings: Vec<(String, String)> = self
            .operations
            .iter()
            .filter(|op| op.source != op.destination)
            .map(|op| (op.source.clone(), op.destination.clone()))
            .collect();

        engine.execute_batch_expected(
            &mappings,
            &self.identities.as_ref().unwrap().1,
            is_cancelled,
        )
    }
}

pub fn preview(snapshot: Snapshot, selected: &[String], rules: &Rules) -> Result<Preview, Error> {
    let mut targets = Vec::new();
    for (index, source) in selected.iter().enumerate() {
        targets.push((source.clone(), rules.destination(source, index)?));
    }
    preview_targets(snapshot, &targets)
}

/// Explicit mappings also permit swap/cycle planning tests; this does not move
/// anything or promise that a later guarded executor can safely apply the plan.
pub fn preview_targets(snapshot: Snapshot, targets: &[(String, String)]) -> Result<Preview, Error> {
    if targets.is_empty() {
        return Err(Error(
            "Select at least one file in the chosen directory".into(),
        ));
    }
    if targets.len() > MAX_ENTRIES {
        return Err(Error("Selection exceeds preview limit".into()));
    }
    let mut selected = HashMap::new();
    let mut destination_counts = HashMap::new();
    for (source, destination) in targets {
        validate_name(source)?;
        if selected
            .insert(source.as_str(), destination.as_str())
            .is_some()
        {
            return Err(Error(format!("Source selected more than once: {source}")));
        }
        *destination_counts
            .entry(destination.to_ascii_lowercase())
            .or_insert(0usize) += 1;
    }
    let mut occupied: HashMap<String, Vec<&Entry>> = HashMap::new();
    for entry in &snapshot.entries {
        occupied
            .entry(entry.name.to_ascii_lowercase())
            .or_default()
            .push(entry);
    }
    let valid_sources: HashSet<&str> = snapshot
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::File && selected.contains_key(entry.name.as_str()))
        .map(|entry| entry.name.as_str())
        .collect();
    let mut operations = Vec::new();
    for (source, destination) in targets {
        let mut conflicts = Vec::new();
        let mut warnings = Vec::new();
        if let Err(error) = validate_name(destination) {
            conflicts.push(error.to_string());
        }
        match snapshot.entries.iter().find(|entry| entry.name == *source) {
            None => conflicts.push("Source is missing; rescan".into()),
            Some(entry) if entry.kind != EntryKind::File => conflicts.push(
                "Source must be a regular file, never a symlink/directory/special file".into(),
            ),
            Some(_) => {}
        }
        if occupied
            .get(&source.to_ascii_lowercase())
            .is_some_and(|entries| entries.len() > 1)
        {
            conflicts.push("Case-insensitive source ambiguity".into());
        }
        if destination_counts[&destination.to_ascii_lowercase()] > 1 {
            conflicts.push("Case-insensitive duplicate destination".into());
        }
        if let Some(entries) = occupied.get(&destination.to_ascii_lowercase()) {
            for entry in entries {
                let is_self = entry.name == *source && entry.kind == EntryKind::File;
                let vacates = valid_sources.contains(entry.name.as_str())
                    && selected
                        .get(entry.name.as_str())
                        .is_some_and(|target| *target != entry.name);
                if !is_self && !vacates {
                    conflicts.push(format!(
                        "Existing destination {} is not a selected file being vacated",
                        entry.name
                    ));
                }
            }
        }
        // Defence in depth: warn if destination drops or changes the file extension.
        let (_, src_ext) = split_stem_extension(source);
        let (_, dst_ext) = split_stem_extension(destination);
        if !src_ext.is_empty() && !src_ext.eq_ignore_ascii_case(dst_ext) {
            if dst_ext.is_empty() {
                warnings.push(format!("Destination drops file extension '{src_ext}'"));
            } else {
                warnings.push(format!(
                    "Destination changes file extension from '{src_ext}' to '{dst_ext}'"
                ));
            }
        }
        operations.push(Operation {
            source: source.clone(),
            destination: destination.clone(),
            conflicts,
            warnings,
        });
    }
    let identities = (|| -> Result<_, GuardedRenameError> {
        let directory = FileIdentity::from_path_no_follow(&snapshot.directory)?;
        let mut files = HashMap::new();
        for op in &operations {
            files.insert(
                op.source.clone(),
                FileIdentity::from_path_no_follow(&snapshot.directory.join(&op.source))?,
            );
        }
        Ok((directory, files))
    })()
    .ok();
    Ok(Preview {
        snapshot,
        operations,
        identities,
    })
}
