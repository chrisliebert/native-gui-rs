//! Portable guarded filesystem rename engine for B-739 and B-714.
//!
//! Provides:
//! - Stable file and directory identities anchored to verified handles (`FileIdentity`).
//! - Anchored directory handle (`AnchoredDirectory`) rejecting parent/component symlinks.
//! - Atomic same-directory rename-no-replace (`rename_no_replace`), never approximated
//!   with `exists() + rename()`, `hard-link + unlink`, or `remove + rename`.
//! - Pre- and post-rename source identity verification to detect concurrent replacement.
//! - External-race limitations: POSIX lacks an atomic `rename_if_inode_matches` syscall;
//!   source verification is checked immediately before `renameat2` and re-verified at
//!   the destination immediately after. If replaced concurrently, post-check detects
//!   the mismatch. `rename_no_replace` guarantees no destination is ever overwritten.
//! - Staged execution for swaps and cycles using exclusively owned temporary names.
//! - Durable journal (`RenameJournal`) with file and directory flushes for power-loss safety.
//! - Identity-verified compensating recovery and restart.
//! - Explicit cancellation token support with clean rollback.

#![allow(dead_code)]

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::validate_name;

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Stable identity of a filesystem object (file or directory).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileIdentity {
    pub dev: u64,
    pub ino: u64,
}

impl FileIdentity {
    #[cfg(unix)]
    pub fn from_metadata(meta: &fs::Metadata) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        Some(Self {
            dev: meta.dev(),
            ino: meta.ino(),
        })
    }

    #[cfg(not(unix))]
    pub fn from_metadata(_meta: &fs::Metadata) -> Option<Self> {
        None
    }

    #[cfg(windows)]
    pub fn from_file(file: &File) -> io::Result<Self> {
        use std::os::windows::io::AsRawHandle;

        #[repr(C)]
        #[derive(Default)]
        struct ByHandleFileInformation {
            dw_file_attributes: u32,
            ft_creation_time_low: u32,
            ft_creation_time_high: u32,
            ft_last_access_time_low: u32,
            ft_last_access_time_high: u32,
            ft_last_write_time_low: u32,
            ft_last_write_time_high: u32,
            dw_volume_serial_number: u32,
            n_file_size_high: u32,
            n_file_size_low: u32,
            n_number_of_links: u32,
            n_file_index_high: u32,
            n_file_index_low: u32,
        }

        extern "system" {
            fn GetFileInformationByHandle(
                handle: *mut std::ffi::c_void,
                info: *mut ByHandleFileInformation,
            ) -> i32;
        }

        let mut info = ByHandleFileInformation::default();
        let handle = file.as_raw_handle();
        // SAFETY: `handle` is an open OS handle borrowed from `file`;
        // `info` points to a valid, stack-allocated `ByHandleFileInformation` struct.
        let success = unsafe { GetFileInformationByHandle(handle as *mut _, &mut info) };
        if success == 0 {
            return Err(io::Error::last_os_error());
        }
        let file_index = ((info.n_file_index_high as u64) << 32) | (info.n_file_index_low as u64);
        Ok(Self {
            dev: info.dw_volume_serial_number as u64,
            ino: file_index,
        })
    }

    pub fn from_path_no_follow(path: &Path) -> Result<Self, GuardedRenameError> {
        let meta = fs::symlink_metadata(path).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                GuardedRenameError::SourceNotFound(path.display().to_string())
            } else {
                GuardedRenameError::Io(format!("Inspect {}: {e}", path.display()))
            }
        })?;
        if meta.file_type().is_symlink() {
            return Err(GuardedRenameError::SymlinkRejected(path.to_path_buf()));
        }

        #[cfg(unix)]
        {
            Self::from_metadata(&meta).ok_or_else(|| {
                GuardedRenameError::UnsupportedCapability(
                    "File identity not supported on this platform/volume".into(),
                )
            })
        }

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
            const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

            let file = OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(path)
                .map_err(|e| {
                    GuardedRenameError::Io(format!("Open for identity {}: {e}", path.display()))
                })?;
            Self::from_file(&file).map_err(|e| {
                GuardedRenameError::Io(format!("Get identity {}: {e}", path.display()))
            })
        }

        #[cfg(not(any(unix, windows)))]
        {
            Self::from_metadata(&meta).ok_or_else(|| {
                GuardedRenameError::UnsupportedCapability(
                    "File identity not supported on this platform/volume".into(),
                )
            })
        }
    }
}

/// Errors returned by the guarded rename engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuardedRenameError {
    DirectoryNotFound(PathBuf),
    DirectoryNotAbsolute(PathBuf),
    SymlinkRejected(PathBuf),
    InvalidFileName(String),
    SourceNotFound(String),
    DestinationAlreadyExists(String),
    SourceIdentityMismatch {
        expected: FileIdentity,
        actual: Option<FileIdentity>,
        path: PathBuf,
    },
    SourceReplaced(String),
    DirectoryIdentityMismatch,
    CycleRequiresStaging,
    JournalError(String),
    RecoveryFailed(String),
    UnsupportedCapability(String),
    Cancelled,
    Io(String),
}

impl std::fmt::Display for GuardedRenameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DirectoryNotFound(p) => write!(f, "Directory not found: {}", p.display()),
            Self::DirectoryNotAbsolute(p) => {
                write!(f, "Directory path must be absolute: {}", p.display())
            }
            Self::SymlinkRejected(p) => {
                write!(f, "Refusing symlink component or file: {}", p.display())
            }
            Self::InvalidFileName(name) => write!(f, "Invalid file name: {name}"),
            Self::SourceNotFound(name) => write!(f, "Source file not found: {name}"),
            Self::DestinationAlreadyExists(name) => write!(f, "Destination already exists: {name}"),
            Self::SourceIdentityMismatch {
                expected,
                actual,
                path,
            } => {
                write!(
                    f,
                    "Source identity mismatch for {}: expected {expected:?}, actual {actual:?}",
                    path.display()
                )
            }
            Self::SourceReplaced(msg) => write!(f, "Source replaced concurrently: {msg}"),
            Self::DirectoryIdentityMismatch => {
                write!(f, "Directory handle identity changed during operation")
            }
            Self::CycleRequiresStaging => write!(f, "Cycle or swap detected without staging"),
            Self::JournalError(msg) => write!(f, "Journal error: {msg}"),
            Self::RecoveryFailed(msg) => write!(f, "Recovery failed: {msg}"),
            Self::UnsupportedCapability(msg) => write!(f, "Unsupported capability: {msg}"),
            Self::Cancelled => write!(f, "Operation cancelled; state rolled back"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for GuardedRenameError {}

/// Verified directory handle anchored to an open directory descriptor/handle.
#[derive(Debug)]
pub struct AnchoredDirectory {
    path: PathBuf,
    identity: FileIdentity,
    dir_file: File,
}

impl AnchoredDirectory {
    /// Opens and verifies the directory path, ensuring all ancestor components
    /// are regular directories without any symlinks.
    pub fn open(path: &Path) -> Result<Self, GuardedRenameError> {
        if !path.is_absolute() {
            return Err(GuardedRenameError::DirectoryNotAbsolute(path.to_path_buf()));
        }
        let mut ancestor = PathBuf::new();
        for component in path.components() {
            if matches!(component, Component::ParentDir | Component::CurDir) {
                return Err(GuardedRenameError::Io(
                    "Directory path must not contain dot components".into(),
                ));
            }
            ancestor.push(component);
            if matches!(component, Component::Prefix(_)) {
                continue;
            }
            let meta = fs::symlink_metadata(&ancestor).map_err(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    GuardedRenameError::DirectoryNotFound(ancestor.clone())
                } else {
                    GuardedRenameError::Io(format!("Inspect {}: {e}", ancestor.display()))
                }
            })?;
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(GuardedRenameError::SymlinkRejected(ancestor));
            }
        }

        #[cfg(windows)]
        let dir_file = {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
            OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(path)
        }
        .map_err(|e| GuardedRenameError::Io(format!("Open directory {}: {e}", path.display())))?;

        #[cfg(not(windows))]
        let dir_file = File::open(path).map_err(|e| {
            GuardedRenameError::Io(format!("Open directory {}: {e}", path.display()))
        })?;
        let identity = FileIdentity::from_path_no_follow(path)?;

        Ok(Self {
            path: path.to_path_buf(),
            identity,
            dir_file,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn identity(&self) -> FileIdentity {
        self.identity
    }

    /// Verifies that the anchored directory still matches its original identity.
    pub fn verify_identity(&self) -> Result<(), GuardedRenameError> {
        let current = FileIdentity::from_path_no_follow(&self.path)?;
        if current != self.identity {
            return Err(GuardedRenameError::DirectoryIdentityMismatch);
        }
        Ok(())
    }

    /// Flushes directory metadata to disk.
    pub fn sync(&self) -> Result<(), GuardedRenameError> {
        self.dir_file
            .sync_all()
            .map_err(|e| GuardedRenameError::Io(format!("Sync directory: {e}")))
    }

    /// True atomic same-directory rename without replacing an existing destination.
    ///
    /// Linux uses `renameat2(dirfd, ..., dirfd, ..., RENAME_NOREPLACE)`.
    /// macOS uses `renameatx_np(dirfd, ..., dirfd, ..., RENAME_EXCL)`.
    /// Windows uses `MoveFileExW(..., ..., 0)` (which fails on existing destinations).
    ///
    /// Never uses `exists() + rename()`, `hard-link + unlink`, or `remove + rename`.
    pub fn rename_no_replace(
        &self,
        source_name: &str,
        destination_name: &str,
    ) -> Result<(), GuardedRenameError> {
        validate_name(source_name).map_err(|e| GuardedRenameError::InvalidFileName(e.0))?;
        validate_name(destination_name).map_err(|e| GuardedRenameError::InvalidFileName(e.0))?;

        if source_name == destination_name {
            let src_path = self.path.join(source_name);
            if !src_path.exists() {
                return Err(GuardedRenameError::SourceNotFound(source_name.into()));
            }
            return Ok(());
        }

        self.verify_identity()?;

        #[cfg(target_os = "linux")]
        {
            use std::ffi::CString;
            use std::os::unix::io::AsRawFd;
            const RENAME_NOREPLACE: std::os::raw::c_uint = 1;

            extern "C" {
                fn renameat2(
                    olddirfd: std::os::raw::c_int,
                    oldpath: *const std::os::raw::c_char,
                    newdirfd: std::os::raw::c_int,
                    newpath: *const std::os::raw::c_char,
                    flags: std::os::raw::c_uint,
                ) -> std::os::raw::c_int;
            }

            let c_src = CString::new(source_name)
                .map_err(|_| GuardedRenameError::InvalidFileName(source_name.into()))?;
            let c_dst = CString::new(destination_name)
                .map_err(|_| GuardedRenameError::InvalidFileName(destination_name.into()))?;
            let dir_fd = self.dir_file.as_raw_fd();

            let ret = unsafe {
                renameat2(
                    dir_fd,
                    c_src.as_ptr(),
                    dir_fd,
                    c_dst.as_ptr(),
                    RENAME_NOREPLACE,
                )
            };

            if ret == 0 {
                return Ok(());
            }

            let err = io::Error::last_os_error();
            match err.raw_os_error() {
                Some(17) | Some(39) => Err(GuardedRenameError::DestinationAlreadyExists(
                    destination_name.into(),
                )), // EEXIST, ENOTEMPTY
                Some(2) => Err(GuardedRenameError::SourceNotFound(source_name.into())), // ENOENT
                Some(38) | Some(22) => Err(GuardedRenameError::UnsupportedCapability(format!(
                    // ENOSYS, EINVAL
                    "RENAME_NOREPLACE not supported on filesystem: {err}"
                ))),
                _ => Err(GuardedRenameError::Io(err.to_string())),
            }
        }

        #[cfg(target_os = "macos")]
        {
            use std::ffi::CString;
            use std::os::unix::io::AsRawFd;
            const RENAME_EXCL: std::os::raw::c_uint = 0x00000004;

            extern "C" {
                fn renameatx_np(
                    olddirfd: std::os::raw::c_int,
                    oldpath: *const std::os::raw::c_char,
                    newdirfd: std::os::raw::c_int,
                    newpath: *const std::os::raw::c_char,
                    flags: std::os::raw::c_uint,
                ) -> std::os::raw::c_int;
            }

            let c_src = CString::new(source_name)
                .map_err(|_| GuardedRenameError::InvalidFileName(source_name.into()))?;
            let c_dst = CString::new(destination_name)
                .map_err(|_| GuardedRenameError::InvalidFileName(destination_name.into()))?;
            let dir_fd = self.dir_file.as_raw_fd();

            let ret = unsafe {
                renameatx_np(dir_fd, c_src.as_ptr(), dir_fd, c_dst.as_ptr(), RENAME_EXCL)
            };

            if ret == 0 {
                return Ok(());
            }

            let err = io::Error::last_os_error();
            match err.raw_os_error() {
                Some(17) => Err(GuardedRenameError::DestinationAlreadyExists(
                    destination_name.into(),
                )),
                Some(2) => Err(GuardedRenameError::SourceNotFound(source_name.into())),
                Some(78) => Err(GuardedRenameError::UnsupportedCapability(format!(
                    // ENOSYS
                    "renameatx_np not supported: {err}"
                ))),
                _ => Err(GuardedRenameError::Io(err.to_string())),
            }
        }

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::ffi::OsStrExt;

            let src_path: Vec<u16> = self
                .path
                .join(source_name)
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect();
            let dst_path: Vec<u16> = self
                .path
                .join(destination_name)
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect();

            extern "system" {
                fn MoveFileExW(
                    lpExistingFileName: *const u16,
                    lpNewFileName: *const u16,
                    dwFlags: u32,
                ) -> i32;
                fn GetLastError() -> u32;
            }

            let ret = unsafe { MoveFileExW(src_path.as_ptr(), dst_path.as_ptr(), 0) };
            if ret != 0 {
                return Ok(());
            }

            let err = unsafe { GetLastError() };
            match err {
                183 | 80 => Err(GuardedRenameError::DestinationAlreadyExists(
                    destination_name.into(),
                )), // ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS
                2 | 3 => Err(GuardedRenameError::SourceNotFound(source_name.into())), // ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND
                _ => Err(GuardedRenameError::Io(format!("MoveFileExW error {err}"))),
            }
        }

        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            Err(GuardedRenameError::UnsupportedCapability(
                "Atomic rename-no-replace is not supported on this platform".into(),
            ))
        }
    }

    /// Performs a single guarded rename move with source-identity verification before
    /// and destination-identity verification after the move.
    pub fn guarded_rename_step(
        &self,
        source_name: &str,
        destination_name: &str,
        expected_identity: Option<FileIdentity>,
    ) -> Result<FileIdentity, GuardedRenameError> {
        let src_path = self.path.join(source_name);

        // Pre-check: inspect source without following symlinks.
        let meta_before = fs::symlink_metadata(&src_path).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                GuardedRenameError::SourceNotFound(source_name.into())
            } else {
                GuardedRenameError::Io(format!("Inspect {source_name}: {e}"))
            }
        })?;

        if meta_before.file_type().is_symlink() {
            return Err(GuardedRenameError::SymlinkRejected(src_path));
        }
        if !meta_before.is_file() {
            return Err(GuardedRenameError::Io(format!(
                "{source_name} is not a regular file"
            )));
        }

        let identity_before = FileIdentity::from_path_no_follow(&src_path)?;

        if let Some(expected) = expected_identity {
            if expected != identity_before {
                return Err(GuardedRenameError::SourceIdentityMismatch {
                    expected,
                    actual: Some(identity_before),
                    path: src_path,
                });
            }
        }

        // Atomic move without replace.
        self.rename_no_replace(source_name, destination_name)?;

        // Post-check: verify object at destination has identical identity.
        let dst_path = self.path.join(destination_name);
        let meta_after = fs::symlink_metadata(&dst_path).map_err(|e| {
            GuardedRenameError::Io(format!("Inspect destination {destination_name}: {e}"))
        })?;
        if meta_after.file_type().is_symlink() {
            return Err(GuardedRenameError::SymlinkRejected(dst_path));
        }
        let identity_after = FileIdentity::from_path_no_follow(&dst_path)?;

        if identity_after != identity_before {
            return Err(GuardedRenameError::SourceReplaced(format!(
                "Object at {destination_name} has identity {identity_after:?}, expected {identity_before:?}"
            )));
        }

        Ok(identity_after)
    }

    /// Generates a uniquely owned temporary staging name within this directory.
    pub fn generate_stage_name(&self, index: usize) -> Result<String, GuardedRenameError> {
        let pid = std::process::id();
        let nonce = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let name = format!(".native-gui-stage-{pid}-{time}-{index}-{nonce}.tmp");
        validate_name(&name).map_err(|e| GuardedRenameError::InvalidFileName(e.0))?;
        Ok(name)
    }
}

/// Status of an item in the rename journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemStatus {
    Planned,
    Staged,
    Committed,
    RolledBack,
    Failed,
}

/// Detailed item tracked in the durable rename journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalItem {
    pub original_name: String,
    pub stage_name: Option<String>,
    pub destination_name: String,
    pub identity: Option<FileIdentity>,
    pub status: ItemStatus,
}

/// Overall execution phase recorded in the durable rename journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalPhase {
    Planned,
    Staging,
    Commit,
    Completed,
    RollingBack,
    RollbackCompleted,
}

/// Durable journal representing a multi-step guarded batch rename.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameJournal {
    pub phase: JournalPhase,
    pub items: Vec<JournalItem>,
}

impl RenameJournal {
    pub fn new(items: Vec<JournalItem>) -> Self {
        Self {
            phase: JournalPhase::Planned,
            items,
        }
    }

    /// Durably writes and flushes this journal and parent directory to disk.
    pub fn flush_to(
        &self,
        journal_path: &Path,
        dir: &AnchoredDirectory,
    ) -> Result<(), GuardedRenameError> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| GuardedRenameError::JournalError(e.to_string()))?;

        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(journal_path)
            .map_err(|e| {
                GuardedRenameError::JournalError(format!(
                    "Open journal {}: {e}",
                    journal_path.display()
                ))
            })?;

        file.write_all(content.as_bytes())
            .map_err(|e| GuardedRenameError::JournalError(format!("Write journal: {e}")))?;
        file.sync_all()
            .map_err(|e| GuardedRenameError::JournalError(format!("Sync journal: {e}")))?;

        dir.sync()?;
        Ok(())
    }

    /// Reads an existing journal from disk.
    pub fn load_from(journal_path: &Path) -> Result<Self, GuardedRenameError> {
        let content = fs::read_to_string(journal_path)
            .map_err(|e| GuardedRenameError::JournalError(format!("Read journal: {e}")))?;
        serde_json::from_str(&content)
            .map_err(|e| GuardedRenameError::JournalError(format!("Parse journal: {e}")))
    }

    /// Removes the journal and flushes directory.
    pub fn remove_journal(
        journal_path: &Path,
        dir: &AnchoredDirectory,
    ) -> Result<(), GuardedRenameError> {
        if journal_path.exists() {
            fs::remove_file(journal_path)
                .map_err(|e| GuardedRenameError::JournalError(format!("Remove journal: {e}")))?;
            dir.sync()?;
        }
        Ok(())
    }
}

/// Outcome report from crash recovery or rollback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub restored_count: usize,
    pub committed_count: usize,
    pub unhandled_errors: Vec<String>,
}

/// Guarded batch plan executor.
pub struct GuardedRenameEngine<'a> {
    pub directory: &'a AnchoredDirectory,
    pub journal_path: PathBuf,
}

impl<'a> GuardedRenameEngine<'a> {
    pub fn new(directory: &'a AnchoredDirectory) -> Self {
        let journal_path = directory.path().join(".native-gui-rename-journal.json");
        Self {
            directory,
            journal_path,
        }
    }

    /// Plans and executes a batch rename with full crash journaling, staging for
    /// swaps/cycles, destination collision protection, identity verification,
    /// and clean rollback on cancellation or error.
    pub fn execute_batch(
        &self,
        mappings: &[(String, String)],
        is_cancelled: impl Fn() -> bool,
    ) -> Result<Vec<(String, String)>, GuardedRenameError> {
        self.execute_batch_expected(mappings, &std::collections::HashMap::new(), is_cancelled)
    }

    pub fn execute_batch_expected(
        &self,
        mappings: &[(String, String)],
        expected: &std::collections::HashMap<String, FileIdentity>,
        is_cancelled: impl Fn() -> bool,
    ) -> Result<Vec<(String, String)>, GuardedRenameError> {
        if mappings.is_empty() {
            return Ok(Vec::new());
        }
        if self.journal_path.exists() {
            return Err(GuardedRenameError::JournalError(
                "Existing journal requires recovery before a new batch".into(),
            ));
        }

        // 1. Initial validation and identity capture.
        let mut journal_items = Vec::with_capacity(mappings.len());

        for (i, (src, dst)) in mappings.iter().enumerate() {
            validate_name(src).map_err(|e| GuardedRenameError::InvalidFileName(e.0))?;
            validate_name(dst).map_err(|e| GuardedRenameError::InvalidFileName(e.0))?;

            let src_path = self.directory.path().join(src);
            let identity = FileIdentity::from_path_no_follow(&src_path)?;
            if expected.get(src).is_some_and(|id| *id != identity) {
                return Err(GuardedRenameError::SourceReplaced(src.clone()));
            }

            // Stage every changed source, so rollback can vacate *all*
            // committed destinations before restoring original names (including cycles).
            let needs_stage = src != dst;
            let stage_name = if needs_stage {
                Some(self.directory.generate_stage_name(i)?)
            } else {
                None
            };

            journal_items.push(JournalItem {
                original_name: src.clone(),
                stage_name,
                destination_name: dst.clone(),
                identity: Some(identity),
                status: ItemStatus::Planned,
            });
        }

        let mut journal = RenameJournal::new(journal_items);
        journal.flush_to(&self.journal_path, self.directory)?;

        let result = (|| {
            // 2. Stage phase: move items requiring staging into temporary names.
            journal.phase = JournalPhase::Staging;
            journal.flush_to(&self.journal_path, self.directory)?;

            for i in 0..journal.items.len() {
                if is_cancelled() {
                    return Err(GuardedRenameError::Cancelled);
                }

                let stage = journal.items[i].stage_name.clone();
                if let Some(stage_name) = stage {
                    let orig_name = journal.items[i].original_name.clone();
                    let identity = journal.items[i].identity;
                    match self
                        .directory
                        .guarded_rename_step(&orig_name, &stage_name, identity)
                    {
                        Ok(new_id) => {
                            journal.items[i].identity = Some(new_id);
                            journal.items[i].status = ItemStatus::Staged;
                            journal.flush_to(&self.journal_path, self.directory)?;
                        }
                        Err(err) => {
                            return Err(err);
                        }
                    }
                }
            }

            // 3. Commit phase: move items from current location (stage or original) to final destination.
            journal.phase = JournalPhase::Commit;
            journal.flush_to(&self.journal_path, self.directory)?;

            for i in 0..journal.items.len() {
                if is_cancelled() {
                    return Err(GuardedRenameError::Cancelled);
                }

                let current_name = journal.items[i]
                    .stage_name
                    .clone()
                    .unwrap_or_else(|| journal.items[i].original_name.clone());
                let dest_name = journal.items[i].destination_name.clone();
                let identity = journal.items[i].identity;

                if current_name == dest_name {
                    journal.items[i].status = ItemStatus::Committed;
                    continue;
                }

                match self
                    .directory
                    .guarded_rename_step(&current_name, &dest_name, identity)
                {
                    Ok(new_id) => {
                        journal.items[i].identity = Some(new_id);
                        journal.items[i].status = ItemStatus::Committed;
                        journal.flush_to(&self.journal_path, self.directory)?;
                    }
                    Err(err) => {
                        return Err(err);
                    }
                }
            }

            // 4. Completed: clean up journal.
            journal.phase = JournalPhase::Completed;
            RenameJournal::remove_journal(&self.journal_path, self.directory)?;

            let completed: Vec<(String, String)> = mappings.to_vec();
            Ok(completed)
        })();
        if let Err(error) = result {
            self.rollback(&mut journal).map_err(|recovery| {
                GuardedRenameError::RecoveryFailed(format!("{error}; {recovery}"))
            })?;
            return Err(error);
        }
        result
    }

    /// Roll back any staged or committed operations to their original names.
    fn rollback(&self, journal: &mut RenameJournal) -> Result<(), GuardedRenameError> {
        journal.phase = JournalPhase::RollingBack;
        let _ = journal.flush_to(&self.journal_path, self.directory);
        // Phase one: vacate every committed destination back into its unique
        // stage slot. Direct destination -> original rollback breaks swaps.
        for i in 0..journal.items.len() {
            if journal.items[i].status != ItemStatus::Committed {
                continue;
            }
            if journal.items[i].destination_name == journal.items[i].original_name {
                journal.items[i].status = ItemStatus::RolledBack;
                continue;
            }
            if journal.items[i].stage_name.is_none() {
                journal.items[i].stage_name = Some(self.directory.generate_stage_name(i)?);
                journal.flush_to(&self.journal_path, self.directory)?;
            }
            let item = &mut journal.items[i];
            self.directory.guarded_rename_step(
                &item.destination_name,
                item.stage_name.as_ref().unwrap(),
                item.identity,
            )?;
            item.status = ItemStatus::Staged;
            let _ = journal.flush_to(&self.journal_path, self.directory);
        }
        // Phase two: every owned original slot is now vacant.
        for item in &mut journal.items {
            if item.status == ItemStatus::Staged {
                self.directory.guarded_rename_step(
                    item.stage_name.as_ref().unwrap(),
                    &item.original_name,
                    item.identity,
                )?;
                item.status = ItemStatus::RolledBack;
            }
        }
        journal.phase = JournalPhase::RollbackCompleted;
        let _ = journal.flush_to(&self.journal_path, self.directory);
        RenameJournal::remove_journal(&self.journal_path, self.directory)
    }

    /// Recovers or completes an interrupted batch rename using the journal on disk.
    pub fn recover_from_journal(&self) -> Result<RecoveryReport, GuardedRenameError> {
        if !self.journal_path.exists() {
            return Ok(RecoveryReport {
                restored_count: 0,
                committed_count: 0,
                unhandled_errors: Vec::new(),
            });
        }

        let mut journal = RenameJournal::load_from(&self.journal_path)?;
        let mut restored = 0;
        let mut committed = 0;
        // A crash may happen between a move and its status flush. Locate each
        // object by stable identity, never by pathname existence alone.
        for item in &mut journal.items {
            let expected = item.identity.ok_or_else(|| {
                GuardedRenameError::RecoveryFailed("Journal lacks identity".into())
            })?;
            let matches = |name: &str| {
                FileIdentity::from_path_no_follow(&self.directory.path().join(name)).ok()
                    == Some(expected)
            };
            if item.stage_name.as_deref().is_some_and(matches) {
                item.status = ItemStatus::Staged;
                restored += 1;
            } else if item.destination_name != item.original_name && matches(&item.destination_name)
            {
                item.status = ItemStatus::Committed;
                restored += 1;
            } else if matches(&item.original_name) {
                item.status = ItemStatus::Planned;
                committed += 1;
            } else {
                return Err(GuardedRenameError::RecoveryFailed(format!(
                    "Cannot locate original identity for {}",
                    item.original_name
                )));
            }
        }
        self.rollback(&mut journal)?;

        Ok(RecoveryReport {
            restored_count: restored,
            committed_count: committed,
            unhandled_errors: Vec::new(),
        })
    }
}
