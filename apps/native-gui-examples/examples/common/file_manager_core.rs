//! Backend-agnostic core model for the file manager example pair.
//!
//! Both `gui_file_manager` (native) and `mock_file_manager` (headless) drive
//! this module. It deliberately imports nothing from `native-gui`: it is a
//! plain state machine over an [`Fs`] trait, so the complete file-management
//! workflow is testable without a display (PRD story GH-033).
//!
//! # Selection contract
//!
//! [`FileManagerModel::selection`] stores indices into
//! [`FileManagerModel::entries`] — the sorted, unfiltered listing.
//! [`FileManagerModel::visible_entries`] returns `(index, &Entry)` pairs so UI
//! code can map filtered rows back to those stable indices.
//!
//! This module is included by several example crates, each of which uses a
//! different subset (native vs. headless), hence the lint allowance.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// One row of a folder listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    /// File size in bytes; `0` for directories.
    pub size: u64,
    /// Seconds since the Unix epoch, when the platform reports it.
    pub modified: Option<u64>,
}

/// Errors surfaced by the core model and the [`Fs`] implementations.
#[derive(Debug)]
pub enum FsError {
    Io(io::Error),
    NotFound,
    NotADir,
    AlreadyExists,
    InvalidName,
    /// The OS trash rejected the operation (message attached).
    TrashFailed(String),
    NothingSelected,
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FsError::Io(err) => write!(f, "i/o error: {err}"),
            FsError::NotFound => write!(f, "path not found"),
            FsError::NotADir => write!(f, "path is not a directory"),
            FsError::AlreadyExists => write!(f, "an entry with that name already exists"),
            FsError::InvalidName => write!(f, "invalid name"),
            FsError::TrashFailed(msg) => write!(f, "could not move to trash: {msg}"),
            FsError::NothingSelected => write!(f, "nothing selected"),
        }
    }
}

impl std::error::Error for FsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            FsError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for FsError {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            io::ErrorKind::NotFound => FsError::NotFound,
            io::ErrorKind::AlreadyExists => FsError::AlreadyExists,
            io::ErrorKind::NotADirectory => FsError::NotADir,
            _ => FsError::Io(err),
        }
    }
}

/// Extended filesystem metadata queried by properties views (B-828).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsMetadata {
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub permissions: String,
    pub readonly: bool,
}

/// File-system operations used by [`FileManagerModel`].
///
/// The real implementation wraps `std::fs` plus cross-platform helpers
/// (trash, default-app opener, user directories); the mock implementation is
/// an in-memory tree so every workflow runs headlessly in tests and CI.
pub trait Fs {
    fn list(&self, dir: &Path) -> Result<Vec<Entry>, FsError>;
    /// Lists a directory, returning at most `cap` entries plus a flag that is
    /// true when more entries exist than the cap (FS-320, PRD 5.3/8.3). The
    /// default implementation truncates [`Fs::list`]; real file systems
    /// override it to stop reading early so a huge folder stays bounded.
    fn list_capped(&self, dir: &Path, cap: usize) -> Result<(Vec<Entry>, bool), FsError> {
        let mut entries = self.list(dir)?;
        let truncated = entries.len() > cap;
        entries.truncate(cap);
        Ok((entries, truncated))
    }
    fn exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn create_dir(&self, path: &Path) -> Result<(), FsError>;
    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError>;
    /// Move a path to the operating system trash (recoverable deletion).
    fn trash(&self, path: &Path) -> Result<(), FsError>;
    /// Recursively copy `from` to `to`, reporting `(done, total)` byte counts.
    fn copy(
        &self,
        from: &Path,
        to: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), FsError>;
    /// Cancellable variant of [`Fs::copy`]: returns `Ok(false)` when `cancel`
    /// turned true mid-transfer (a partial target is removed best-effort) and
    /// `Ok(true)` when the copy completed. The default implementation ignores
    /// the flag and delegates to [`Fs::copy`], so every existing implementor
    /// keeps its contract while worker threads (B-487) get a cancel seam.
    fn copy_cancellable(
        &self,
        from: &Path,
        to: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> Result<bool, FsError> {
        let _ = cancel;
        self.copy(from, to, on_progress)?;
        Ok(true)
    }
    /// Permanently remove a file or directory tree.
    fn remove_permanently(&self, path: &Path) -> Result<(), FsError>;
    /// Launch the operating system's default handler for a file.
    fn open_with_default(&self, path: &Path) -> Result<(), FsError>;
    /// Launch an application by name or command with the file path (B-828).
    fn open_with_app(&self, path: &Path, app: &str) -> Result<(), FsError>;
    /// Queries extended metadata (item type, size, modified, created, permissions) (B-828).
    fn metadata(&self, path: &Path) -> Result<FsMetadata, FsError>;
    fn home_dir(&self) -> PathBuf;
}

/// Real file system backed by `std::fs` and cross-platform helpers.
#[derive(Default)]
pub struct RealFs;

impl RealFs {
    pub fn new() -> Self {
        Self
    }
}

/// Reads one directory item into an [`Entry`] (shared by the listing paths).
fn read_entry(item: fs::DirEntry) -> Result<Entry, FsError> {
    let file_type = item.file_type()?;
    let metadata = item.metadata().ok();
    let is_dir = file_type.is_dir();
    let (size, modified) = match &metadata {
        Some(meta) if meta.is_file() => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            (meta.len(), modified)
        }
        _ => (0, None),
    };
    Ok(Entry {
        name: item.file_name().to_string_lossy().into_owned(),
        path: item.path(),
        is_dir,
        size,
        modified,
    })
}

/// Returns true if `from` and `to` resolve to the same underlying filesystem entry
/// (for example, case-only renames on case-insensitive filesystems).
fn is_same_file_entry(from: &Path, to: &Path) -> bool {
    if from == to {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (fs::symlink_metadata(from), fs::symlink_metadata(to)) {
            (Ok(m1), Ok(m2)) => m1.dev() == m2.dev() && m1.ino() == m2.ino(),
            _ => false,
        }
    }
    #[cfg(windows)]
    {
        if let (Ok(c1), Ok(c2)) = (fs::canonicalize(from), fs::canonicalize(to)) {
            if c1 == c2 {
                return true;
            }
        }
        use std::fs::OpenOptions;
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let f1 = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(from);
        let f2 = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(to);
        if let (Ok(f1), Ok(f2)) = (f1, f2) {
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
            let mut info1 = ByHandleFileInformation::default();
            let mut info2 = ByHandleFileInformation::default();
            // SAFETY: Borrowed raw handle from open `f1`; pointer to valid stack-allocated ByHandleFileInformation.
            let s1 =
                unsafe { GetFileInformationByHandle(f1.as_raw_handle() as *mut _, &mut info1) };
            // SAFETY: Borrowed raw handle from open `f2`; pointer to valid stack-allocated ByHandleFileInformation.
            let s2 =
                unsafe { GetFileInformationByHandle(f2.as_raw_handle() as *mut _, &mut info2) };
            if s1 != 0 && s2 != 0 {
                return info1.dw_volume_serial_number == info2.dw_volume_serial_number
                    && info1.n_file_index_high == info2.n_file_index_high
                    && info1.n_file_index_low == info2.n_file_index_low;
            }
        }
        false
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

/// Atomically renames `from` to `to` without replacing an existing destination.
///
/// B-1451: `std::fs::rename` replaces destinations on Unix and Windows, causing silent
/// data loss. This helper enforces no-replace semantics at both the filesystem check
/// level and the OS syscall level:
/// - Windows uses `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING` (dwFlags = 0).
/// - Linux uses `renameat2(AT_FDCWD, ..., AT_FDCWD, ..., RENAME_NOREPLACE)`.
/// - macOS uses `renameatx_np(AT_FDCWD, ..., AT_FDCWD, ..., RENAME_EXCL)`.
/// - Other platforms fall back to an existence check followed by `std::fs::rename`.
///
/// Case-only renames of the same entry on case-insensitive filesystems are explicitly
/// detected via [`is_same_file_entry`] and allowed to proceed.
fn rename_no_replace(from: &Path, to: &Path) -> Result<(), FsError> {
    if fs::symlink_metadata(from).is_err() {
        return Err(FsError::NotFound);
    }
    if from == to {
        return Ok(());
    }
    if is_same_file_entry(from, to) {
        // Same entry with different casing on a case-insensitive filesystem.
        fs::rename(from, to)?;
        return Ok(());
    }
    if fs::symlink_metadata(to).is_ok() {
        return Err(FsError::AlreadyExists);
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;

        let src_w: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
        let dst_w: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();

        extern "system" {
            fn MoveFileExW(
                lpExistingFileName: *const u16,
                lpNewFileName: *const u16,
                dwFlags: u32,
            ) -> i32;
            fn GetLastError() -> u32;
        }

        // SAFETY: `src_w` and `dst_w` are null-terminated UTF-16 wide strings valid for the
        // duration of the MoveFileExW call. Passing 0 for dwFlags prevents overwriting an
        // existing destination.
        let ret = unsafe { MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), 0) };
        if ret != 0 {
            return Ok(());
        }

        // SAFETY: Calling GetLastError immediately following a failed Win32 API call.
        let err = unsafe { GetLastError() };
        match err {
            183 | 80 => Err(FsError::AlreadyExists),
            2 | 3 => Err(FsError::NotFound),
            _ => Err(FsError::Io(io::Error::from_raw_os_error(err as i32))),
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        const RENAME_NOREPLACE: std::os::raw::c_uint = 1;
        const AT_FDCWD: std::os::raw::c_int = -100;

        extern "C" {
            fn renameat2(
                olddirfd: std::os::raw::c_int,
                oldpath: *const std::os::raw::c_char,
                newdirfd: std::os::raw::c_int,
                newpath: *const std::os::raw::c_char,
                flags: std::os::raw::c_uint,
            ) -> std::os::raw::c_int;
        }

        let c_src = CString::new(from.as_os_str().as_bytes()).map_err(|_| FsError::InvalidName)?;
        let c_dst = CString::new(to.as_os_str().as_bytes()).map_err(|_| FsError::InvalidName)?;

        // SAFETY: `c_src` and `c_dst` are valid null-terminated C strings; `AT_FDCWD` is the standard Linux constant.
        let ret = unsafe {
            renameat2(
                AT_FDCWD,
                c_src.as_ptr(),
                AT_FDCWD,
                c_dst.as_ptr(),
                RENAME_NOREPLACE,
            )
        };
        if ret == 0 {
            return Ok(());
        }

        let err = io::Error::last_os_error();
        match err.raw_os_error() {
            Some(17) | Some(39) => Err(FsError::AlreadyExists),
            Some(2) => Err(FsError::NotFound),
            Some(38) | Some(22) => {
                // ENOSYS, EINVAL: fallback to check + rename
                if fs::symlink_metadata(to).is_ok() {
                    return Err(FsError::AlreadyExists);
                }
                fs::rename(from, to)?;
                Ok(())
            }
            _ => Err(FsError::Io(err)),
        }
    }

    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        const RENAME_EXCL: std::os::raw::c_uint = 0x00000004;
        const AT_FDCWD: std::os::raw::c_int = -2;

        extern "C" {
            fn renameatx_np(
                olddirfd: std::os::raw::c_int,
                oldpath: *const std::os::raw::c_char,
                newdirfd: std::os::raw::c_int,
                newpath: *const std::os::raw::c_char,
                flags: std::os::raw::c_uint,
            ) -> std::os::raw::c_int;
        }

        let c_src = CString::new(from.as_os_str().as_bytes()).map_err(|_| FsError::InvalidName)?;
        let c_dst = CString::new(to.as_os_str().as_bytes()).map_err(|_| FsError::InvalidName)?;

        // SAFETY: `c_src` and `c_dst` are valid null-terminated C strings; `AT_FDCWD` is the standard macOS constant.
        let ret = unsafe {
            renameatx_np(
                AT_FDCWD,
                c_src.as_ptr(),
                AT_FDCWD,
                c_dst.as_ptr(),
                RENAME_EXCL,
            )
        };
        if ret == 0 {
            return Ok(());
        }

        let err = io::Error::last_os_error();
        match err.raw_os_error() {
            Some(17) => Err(FsError::AlreadyExists),
            Some(2) => Err(FsError::NotFound),
            Some(78) => {
                // ENOSYS: fallback to check + rename
                if fs::symlink_metadata(to).is_ok() {
                    return Err(FsError::AlreadyExists);
                }
                fs::rename(from, to)?;
                Ok(())
            }
            _ => Err(FsError::Io(err)),
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        if fs::symlink_metadata(to).is_ok() {
            return Err(FsError::AlreadyExists);
        }
        fs::rename(from, to)?;
        Ok(())
    }
}

impl Fs for RealFs {
    fn list(&self, dir: &Path) -> Result<Vec<Entry>, FsError> {
        let mut entries = Vec::new();
        for item in fs::read_dir(dir)? {
            entries.push(read_entry(item?)?);
        }
        Ok(entries)
    }

    /// Stops reading once `cap` entries are collected (FS-320): a folder with
    /// hundreds of thousands of entries costs a bounded read, and the flag
    /// lets the UI say the listing was cut at the limit.
    fn list_capped(&self, dir: &Path, cap: usize) -> Result<(Vec<Entry>, bool), FsError> {
        let mut entries = Vec::new();
        let mut truncated = false;
        for item in fs::read_dir(dir)? {
            if entries.len() >= cap {
                truncated = true;
                break;
            }
            entries.push(read_entry(item?)?);
        }
        Ok((entries, truncated))
    }

    fn exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn create_dir(&self, path: &Path) -> Result<(), FsError> {
        fs::create_dir(path)?;
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        rename_no_replace(from, to)
    }

    fn trash(&self, path: &Path) -> Result<(), FsError> {
        // B-1186: `trash` is a desktop-only crate; the Web/TUI lanes report a
        // typed refusal so the shared builder still compiles.
        #[cfg(not(target_arch = "wasm32"))]
        {
            trash::delete(path).map_err(|err| FsError::TrashFailed(err.to_string()))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Err(FsError::TrashFailed(
                "the browser has no OS trash".to_owned(),
            ))
        }
    }

    fn copy(
        &self,
        from: &Path,
        to: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), FsError> {
        if from == to {
            return Err(FsError::AlreadyExists);
        }
        let metadata = fs::metadata(from)?;
        if metadata.is_dir() {
            fs::create_dir_all(to)?;
            for item in fs::read_dir(from)? {
                let item = item?;
                self.copy(&item.path(), &to.join(item.file_name()), on_progress)?;
            }
            Ok(())
        } else {
            let total = metadata.len();
            let mut source = fs::File::open(from)?;
            let mut target = fs::File::create(to)?;
            let mut buffer = [0u8; 64 * 1024];
            let mut done = 0u64;
            loop {
                let read = source.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                target.write_all(&buffer[..read])?;
                done += read as u64;
                on_progress(done, total);
            }
            Ok(())
        }
    }

    fn remove_permanently(&self, path: &Path) -> Result<(), FsError> {
        let metadata = fs::symlink_metadata(path)?;
        if metadata.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn copy_cancellable(
        &self,
        from: &Path,
        to: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> Result<bool, FsError> {
        if from == to {
            return Err(FsError::AlreadyExists);
        }
        if cancel() {
            return Ok(false);
        }
        let metadata = fs::metadata(from)?;
        if metadata.is_dir() {
            fs::create_dir_all(to)?;
            for item in fs::read_dir(from)? {
                let item = item?;
                if !self.copy_cancellable(
                    &item.path(),
                    &to.join(item.file_name()),
                    on_progress,
                    cancel,
                )? {
                    return Ok(false);
                }
            }
            Ok(true)
        } else {
            let total = metadata.len();
            let mut source = fs::File::open(from)?;
            let mut target = fs::File::create(to)?;
            let mut buffer = [0u8; 64 * 1024];
            let mut done = 0u64;
            loop {
                let read = source.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                target.write_all(&buffer[..read])?;
                done += read as u64;
                on_progress(done, total);
                if cancel() {
                    // Leave no half-copied file behind: the caller reports the
                    // cancellation, and a retry starts from a clean target.
                    #[cfg(not(target_arch = "wasm32"))]
                    drop(target);
                    let _ = fs::remove_file(to);
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }

    fn open_with_default(&self, path: &Path) -> Result<(), FsError> {
        // B-1186: `open` spawns a host process and has no wasm32 build.
        #[cfg(not(target_arch = "wasm32"))]
        {
            open::that(path).map_err(FsError::from)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Err(FsError::from(io::Error::new(
                io::ErrorKind::Unsupported,
                "the browser has no default host application",
            )))
        }
    }

    fn open_with_app(&self, path: &Path, app: &str) -> Result<(), FsError> {
        std::process::Command::new(app)
            .arg(path)
            .spawn()
            .map_err(FsError::from)?;
        Ok(())
    }

    fn metadata(&self, path: &Path) -> Result<FsMetadata, FsError> {
        let sym_meta = fs::symlink_metadata(path)?;
        let is_symlink = sym_meta.file_type().is_symlink();
        let meta = if is_symlink {
            fs::metadata(path).unwrap_or(sym_meta)
        } else {
            sym_meta
        };
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let created = meta
            .created()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let readonly = meta.permissions().readonly();
        #[cfg(unix)]
        let permissions = {
            use std::os::unix::fs::PermissionsExt;
            format_unix_permissions(meta.permissions().mode(), is_dir, is_symlink)
        };
        #[cfg(not(unix))]
        let permissions = if readonly {
            "Read-only".to_string()
        } else {
            "Read-write".to_string()
        };
        Ok(FsMetadata {
            is_dir,
            is_symlink,
            size,
            modified,
            created,
            permissions,
            readonly,
        })
    }

    fn home_dir(&self) -> PathBuf {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    }
}

#[cfg(unix)]
fn format_unix_permissions(mode: u32, is_dir: bool, is_symlink: bool) -> String {
    let type_char = if is_symlink {
        'l'
    } else if is_dir {
        'd'
    } else {
        '-'
    };
    let r = |bit: u32| if mode & bit != 0 { 'r' } else { '-' };
    let w = |bit: u32| if mode & bit != 0 { 'w' } else { '-' };
    let x = |bit: u32| if mode & bit != 0 { 'x' } else { '-' };
    format!(
        "{}{}{}{}{}{}{}{}{}{}",
        type_char,
        r(0o400),
        w(0o200),
        x(0o100),
        r(0o040),
        w(0o020),
        x(0o010),
        r(0o004),
        w(0o002),
        x(0o001),
    )
}

#[derive(Debug, Clone)]
enum MockNode {
    File { size: u64, modified: u64 },
    Dir { modified: u64 },
    Symlink { target: PathBuf, modified: u64 },
}

/// In-memory file system for headless tests and the mock example.
///
/// Directories are plain nodes; a directory exists once a node with its exact
/// path is present, and its children are the nodes whose parent equals it.
/// The root `/` always exists.
#[derive(Debug)]
pub struct MockFs {
    nodes: RefCell<HashMap<PathBuf, MockNode>>,
    /// Paths that have been moved to the trash (recorded, not stored).
    pub trashed: RefCell<Vec<PathBuf>>,
    /// Paths opened with the default-app handler (recorded, not launched).
    pub opened: RefCell<Vec<PathBuf>>,
    /// Paths opened with a specific application (recorded, not launched) (B-828).
    pub opened_with: RefCell<Vec<(PathBuf, String)>>,
    /// When `false`, [`Fs::trash`] fails as if the OS trash were unavailable,
    /// exercising the permanent-delete confirmation fallback headlessly.
    pub trash_enabled: bool,
}

impl Default for MockFs {
    fn default() -> Self {
        Self {
            nodes: RefCell::new(HashMap::new()),
            trashed: RefCell::new(Vec::new()),
            opened: RefCell::new(Vec::new()),
            opened_with: RefCell::new(Vec::new()),
            trash_enabled: true,
        }
    }
}

impl MockFs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a directory node. The parent directory must already exist.
    pub fn add_dir(&self, path: &Path) -> Result<(), FsError> {
        self.check_available(path)?;
        self.nodes
            .borrow_mut()
            .insert(path.to_path_buf(), MockNode::Dir { modified: 1 });
        Ok(())
    }

    /// Adds a file node. The parent directory must already exist.
    pub fn add_file(&self, path: &Path, size: u64) -> Result<(), FsError> {
        self.check_available(path)?;
        self.nodes
            .borrow_mut()
            .insert(path.to_path_buf(), MockNode::File { size, modified: 1 });
        Ok(())
    }

    /// Adds a symlink node. The parent directory must already exist (B-828).
    pub fn add_symlink(&self, path: &Path, target: &Path) -> Result<(), FsError> {
        self.check_available(path)?;
        self.nodes.borrow_mut().insert(
            path.to_path_buf(),
            MockNode::Symlink {
                target: target.to_path_buf(),
                modified: 1,
            },
        );
        Ok(())
    }

    /// Returns recorded application launches (B-828).
    pub fn opened_with(&self) -> Vec<(PathBuf, String)> {
        self.opened_with.borrow().clone()
    }

    fn check_available(&self, path: &Path) -> Result<(), FsError> {
        if self.exists(path) {
            return Err(FsError::AlreadyExists);
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !self.exists(parent) {
                return Err(FsError::NotFound);
            }
        }
        Ok(())
    }

    fn children(&self, dir: &Path) -> Vec<PathBuf> {
        self.nodes
            .borrow()
            .keys()
            .filter(|path| path.parent() == Some(dir))
            .cloned()
            .collect()
    }

    fn remove_subtree(&self, path: &Path) -> bool {
        let prefix = path.to_path_buf();
        let keys: Vec<PathBuf> = self
            .nodes
            .borrow()
            .keys()
            .filter(|key| key.starts_with(&prefix))
            .cloned()
            .collect();
        let mut nodes = self.nodes.borrow_mut();
        let mut removed = false;
        for key in keys {
            if nodes.remove(&key).is_some() {
                removed = true;
            }
        }
        removed
    }

    fn copy_subtree(&self, from: &Path, to: &Path, total: &mut u64) -> Result<(), FsError> {
        let node = self
            .nodes
            .borrow()
            .get(from)
            .cloned()
            .ok_or(FsError::NotFound)?;
        match node {
            MockNode::File { size, modified } => {
                self.nodes
                    .borrow_mut()
                    .insert(to.to_path_buf(), MockNode::File { size, modified });
                *total += size;
            }
            MockNode::Dir { modified } => {
                self.nodes
                    .borrow_mut()
                    .insert(to.to_path_buf(), MockNode::Dir { modified });
                for child in self.children(from) {
                    let name = child.file_name().ok_or(FsError::InvalidName)?;
                    self.copy_subtree(&child, &to.join(name), total)?;
                }
            }
            MockNode::Symlink { target, modified } => {
                self.nodes
                    .borrow_mut()
                    .insert(to.to_path_buf(), MockNode::Symlink { target, modified });
            }
        }
        Ok(())
    }
}

impl Fs for MockFs {
    fn list(&self, dir: &Path) -> Result<Vec<Entry>, FsError> {
        if !self.is_dir(dir) {
            return Err(if self.exists(dir) {
                FsError::NotADir
            } else {
                FsError::NotFound
            });
        }
        let nodes = self.nodes.borrow();
        let mut entries = Vec::new();
        for (path, node) in nodes.iter() {
            if path.parent() == Some(dir) {
                entries.push(mock_entry(path, node));
            }
        }
        Ok(entries)
    }

    fn exists(&self, path: &Path) -> bool {
        path.as_os_str().is_empty()
            || path == Path::new("/")
            || self.nodes.borrow().contains_key(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.as_os_str().is_empty()
            || path == Path::new("/")
            || matches!(self.nodes.borrow().get(path), Some(MockNode::Dir { .. }))
    }

    fn create_dir(&self, path: &Path) -> Result<(), FsError> {
        self.add_dir(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        if !self.exists(from) {
            return Err(FsError::NotFound);
        }
        if from == to {
            return Ok(());
        }
        if self.exists(to) {
            return Err(FsError::AlreadyExists);
        }
        let keys: Vec<PathBuf> = self
            .nodes
            .borrow()
            .keys()
            .filter(|key| key.starts_with(from))
            .cloned()
            .collect();
        let mut nodes = self.nodes.borrow_mut();
        for key in keys {
            if let Some(node) = nodes.remove(&key) {
                let suffix = key.strip_prefix(from).unwrap_or_else(|_| Path::new(""));
                nodes.insert(to.join(suffix), node);
            }
        }
        Ok(())
    }

    fn trash(&self, path: &Path) -> Result<(), FsError> {
        if !self.exists(path) {
            return Err(FsError::NotFound);
        }
        if !self.trash_enabled {
            return Err(FsError::TrashFailed("trash unavailable (mock)".to_string()));
        }
        self.remove_subtree(path);
        self.trashed.borrow_mut().push(path.to_path_buf());
        Ok(())
    }

    fn copy(
        &self,
        from: &Path,
        to: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), FsError> {
        if !self.exists(from) {
            return Err(FsError::NotFound);
        }
        if self.exists(to) {
            return Err(FsError::AlreadyExists);
        }
        let mut total = 0u64;
        self.copy_subtree(from, to, &mut total)?;
        on_progress(total, total);
        Ok(())
    }

    fn copy_cancellable(
        &self,
        from: &Path,
        to: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> Result<bool, FsError> {
        // The in-memory copy is instantaneous: poll the flag once so the
        // contract stays testable without timing (the cooperation loop in
        // `paste_into`/`move_into` polls between items as well).
        if cancel() {
            return Ok(false);
        }
        self.copy(from, to, on_progress)?;
        Ok(true)
    }

    fn remove_permanently(&self, path: &Path) -> Result<(), FsError> {
        if !self.exists(path) {
            return Err(FsError::NotFound);
        }
        self.remove_subtree(path);
        Ok(())
    }

    fn open_with_default(&self, path: &Path) -> Result<(), FsError> {
        self.opened.borrow_mut().push(path.to_path_buf());
        Ok(())
    }

    fn open_with_app(&self, path: &Path, app: &str) -> Result<(), FsError> {
        if !self.exists(path) {
            return Err(FsError::NotFound);
        }
        self.opened_with
            .borrow_mut()
            .push((path.to_path_buf(), app.to_string()));
        Ok(())
    }

    fn metadata(&self, path: &Path) -> Result<FsMetadata, FsError> {
        if !self.exists(path) {
            return Err(FsError::NotFound);
        }
        if path == Path::new("/") || path.as_os_str().is_empty() {
            return Ok(FsMetadata {
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: Some(1),
                created: Some(1),
                permissions: "drwxr-xr-x".to_string(),
                readonly: false,
            });
        }
        let nodes = self.nodes.borrow();
        match nodes.get(path) {
            Some(MockNode::File { size, modified }) => Ok(FsMetadata {
                is_dir: false,
                is_symlink: false,
                size: *size,
                modified: Some(*modified),
                created: Some(*modified),
                permissions: "-rw-r--r--".to_string(),
                readonly: false,
            }),
            Some(MockNode::Dir { modified }) => Ok(FsMetadata {
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: Some(*modified),
                created: Some(*modified),
                permissions: "drwxr-xr-x".to_string(),
                readonly: false,
            }),
            Some(MockNode::Symlink { modified, .. }) => Ok(FsMetadata {
                is_dir: false,
                is_symlink: true,
                size: 0,
                modified: Some(*modified),
                created: Some(*modified),
                permissions: "lrwxrwxrwx".to_string(),
                readonly: false,
            }),
            None => {
                if self.is_dir(path) {
                    Ok(FsMetadata {
                        is_dir: true,
                        is_symlink: false,
                        size: 0,
                        modified: Some(1),
                        created: Some(1),
                        permissions: "drwxr-xr-x".to_string(),
                        readonly: false,
                    })
                } else {
                    Err(FsError::NotFound)
                }
            }
        }
    }

    fn home_dir(&self) -> PathBuf {
        PathBuf::from("/home/test")
    }
}

fn mock_entry(path: &Path, node: &MockNode) -> Entry {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match node {
        MockNode::File { size, modified } => Entry {
            name,
            path: path.to_path_buf(),
            is_dir: false,
            size: *size,
            modified: Some(*modified),
        },
        MockNode::Dir { modified } => Entry {
            name,
            path: path.to_path_buf(),
            is_dir: true,
            size: 0,
            modified: Some(*modified),
        },
        MockNode::Symlink { modified, .. } => Entry {
            name,
            path: path.to_path_buf(),
            is_dir: false,
            size: 0,
            modified: Some(*modified),
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardMode {
    Copy,
    Cut,
}

#[derive(Debug, Clone)]
pub struct Clipboard {
    pub mode: ClipboardMode,
    pub sources: Vec<PathBuf>,
}

impl Clipboard {
    /// Drops sources that no longer exist (deleted or moved since the
    /// Copy/Cut) and returns how many were dropped, so the shell can tell the
    /// user instead of the paste failing silently on the first missing entry
    /// (FS-315). The clipboard itself is window-level state: navigation and
    /// tab switches never touch it.
    pub fn drop_stale_sources(&mut self, fs: &dyn Fs) -> usize {
        let before = self.sources.len();
        self.sources.retain(|path| fs.exists(path));
        before - self.sources.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenOutcome {
    EnteredDir,
    Launched(PathBuf),
}

/// Interim listing sort keys (FS-320, GH-020): full DataGrid column sorting
/// waits on the row work (B-031), so the shell exposes name/size/date.
/// Directories always stay first regardless of key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Modified,
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "name",
            SortKey::Size => "size",
            SortKey::Modified => "modified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteOutcome {
    Trashed,
    PermanentlyDeleted,
}

/// Category of a filesystem item (B-828).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemType {
    File,
    Folder,
    Symlink,
}

impl ItemType {
    pub fn label(self) -> &'static str {
        match self {
            ItemType::File => "File",
            ItemType::Folder => "Folder",
            ItemType::Symlink => "Symbolic Link",
        }
    }
}

/// Formats seconds since Unix epoch to `YYYY-MM-DD HH:MM:SS` (B-828).
pub fn format_epoch_seconds(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let time_secs = secs % 86_400;
    let hours = time_secs / 3600;
    let minutes = (time_secs % 3600) / 60;
    let seconds = time_secs % 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02} {hours:02}:{minutes:02}:{seconds:02}")
}

/// Metadata and presentation details for a single filesystem item (B-828).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleProperties {
    pub name: String,
    pub path: PathBuf,
    pub item_type: ItemType,
    pub size: u64,
    pub modified: Option<u64>,
    pub created: Option<u64>,
    pub permissions: String,
    pub readonly: bool,
}

/// Aggregated details for multiple selected items (B-828).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiProperties {
    pub count: usize,
    pub file_count: usize,
    pub folder_count: usize,
    pub total_size: u64,
    pub parent_dir: PathBuf,
}

/// Structured properties data modeled after Thunar and Windows Explorer (B-828).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileProperties {
    Single(SingleProperties),
    Multiple(MultiProperties),
}

impl FileProperties {
    /// Formats the properties into a multi-line human-readable string.
    pub fn format_text(&self) -> String {
        match self {
            FileProperties::Single(p) => {
                let size_str = if p.item_type == ItemType::Folder {
                    "—".to_string()
                } else {
                    format!("{} ({} bytes)", human_size(p.size), p.size)
                };
                let mod_str = p
                    .modified
                    .map(format_epoch_seconds)
                    .unwrap_or_else(|| "—".to_string());
                let cr_str = p
                    .created
                    .map(format_epoch_seconds)
                    .unwrap_or_else(|| "—".to_string());
                let mut lines = vec![
                    format!("Name: {}", p.name),
                    format!("Path: {}", p.path.display()),
                    format!("Type: {}", p.item_type.label()),
                    format!("Size: {}", size_str),
                    format!("Modified: {}", mod_str),
                    format!("Created: {}", cr_str),
                    format!("Permissions: {}", p.permissions),
                ];
                if p.readonly {
                    lines.push("Attributes: Read-only".to_string());
                }
                lines.join("\n")
            }
            FileProperties::Multiple(m) => {
                let size_str = format!("{} ({} bytes)", human_size(m.total_size), m.total_size);
                format!(
                    "Selection: {} items ({} files, {} folders)\nLocation: {}\nTotal size: {}",
                    m.count,
                    m.file_count,
                    m.folder_count,
                    m.parent_dir.display(),
                    size_str,
                )
            }
        }
    }

    pub fn item_count(&self) -> usize {
        match self {
            FileProperties::Single(_) => 1,
            FileProperties::Multiple(m) => m.count,
        }
    }

    pub fn total_size(&self) -> u64 {
        match self {
            FileProperties::Single(p) => p.size,
            FileProperties::Multiple(m) => m.total_size,
        }
    }
}

/// Backend-agnostic state machine for the file manager.
pub struct FileManagerModel {
    fs: Box<dyn Fs>,
    current_dir: PathBuf,
    entries: Vec<Entry>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    selection: Vec<usize>,
    filter: String,
    show_hidden: bool,
    clipboard: Option<Clipboard>,
    path_clipboard: Option<String>,
    /// Active listing sort key (FS-320); directories always sort first.
    sort: SortKey,
    /// True when the directory has more entries than [`LIST_CAP`].
    truncated: bool,
    /// Human-readable result of the last operation (status-bar text).
    pub last_action: String,
}

impl FileManagerModel {
    /// Creates a model rooted at the file system's home directory.
    pub fn new(fs: Box<dyn Fs>) -> Self {
        let current_dir = fs.home_dir();
        let mut model = Self {
            fs,
            current_dir,
            entries: Vec::new(),
            back: Vec::new(),
            forward: Vec::new(),
            selection: Vec::new(),
            filter: String::new(),
            show_hidden: false,
            clipboard: None,
            path_clipboard: None,
            sort: SortKey::Name,
            truncated: false,
            last_action: String::new(),
        };
        if let Err(err) = model.refresh() {
            model.last_action = format!("Cannot open {}: {err}", model.current_dir.display());
        }
        model
    }

    pub fn current_dir(&self) -> &Path {
        &self.current_dir
    }

    /// The sorted, unfiltered listing. Selection indices refer to this slice.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn selection(&self) -> &[usize] {
        &self.selection
    }

    pub fn clipboard(&self) -> Option<&Clipboard> {
        self.clipboard.as_ref()
    }

    /// Clears the clipboard after a completed paste (the async shell applies
    /// the outcome its worker reported, so the model method cannot).
    pub fn clear_clipboard(&mut self) {
        self.clipboard = None;
    }

    /// Re-reads the current directory and re-sorts (directories first, then
    /// the active [`SortKey`]). Listings cap at [`LIST_CAP`] entries
    /// (FS-320); [`Self::listing_truncated`] reports the cut.
    pub fn refresh(&mut self) -> Result<(), FsError> {
        let (mut entries, truncated) = self.fs.list_capped(&self.current_dir, LIST_CAP)?;
        sort_entries(&mut entries, self.sort);
        self.entries = entries;
        self.truncated = truncated;
        self.selection.retain(|index| *index < self.entries.len());
        Ok(())
    }

    /// True when the directory has more entries than [`LIST_CAP`]; the
    /// listing renders the first 10,000 (PRD 5.3/8.3).
    pub fn listing_truncated(&self) -> bool {
        self.truncated
    }

    /// The active listing sort key.
    pub fn sort_key(&self) -> SortKey {
        self.sort
    }

    /// Re-sorts the current listing (GH-020's interim sorting affordance:
    /// column-header toggles wait on the DataGrid row work, B-031). The
    /// selection clears because entry indices change meaning.
    pub fn set_sort(&mut self, key: SortKey) {
        self.sort = key;
        sort_entries(&mut self.entries, key);
        self.selection.clear();
        self.last_action = format!("Sorted by {}", key.label());
    }

    /// Entries after applying the hidden-file and filter rules, paired with
    /// their stable index into [`Self::entries`].
    pub fn visible_entries(&self) -> Vec<(usize, &Entry)> {
        let needle = self.filter.to_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| self.show_hidden || !entry.name.starts_with('.'))
            .filter(|(_, entry)| needle.is_empty() || entry.name.to_lowercase().contains(&needle))
            .collect()
    }

    pub fn set_filter(&mut self, filter: String) {
        self.filter = filter;
        self.selection.clear();
    }

    pub fn set_show_hidden(&mut self, show: bool) {
        self.show_hidden = show;
        self.selection.clear();
    }

    pub fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Navigates back to the file system's home directory.
    pub fn go_home(&mut self) -> Result<(), FsError> {
        let home = self.fs.home_dir();
        self.navigate_to(home)
    }

    /// Navigates to another directory, pushing history.
    pub fn navigate_to(&mut self, dir: PathBuf) -> Result<(), FsError> {
        if !self.fs.is_dir(&dir) {
            return Err(if self.fs.exists(&dir) {
                FsError::NotADir
            } else {
                FsError::NotFound
            });
        }
        self.back.push(self.current_dir.clone());
        self.forward.clear();
        self.current_dir = dir;
        self.selection.clear();
        self.refresh()?;
        // Navigation is visible in the breadcrumbs and the tree; the status
        // line only carries operation results (FS-319).
        self.last_action.clear();
        Ok(())
    }

    pub fn up(&mut self) -> Result<(), FsError> {
        match self.current_dir.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                self.navigate_to(parent.to_path_buf())
            }
            _ => Ok(()),
        }
    }

    pub fn back(&mut self) -> Result<(), FsError> {
        if let Some(previous) = self.back.pop() {
            self.forward.push(self.current_dir.clone());
            self.current_dir = previous;
            self.selection.clear();
            self.refresh()?;
        }
        Ok(())
    }

    pub fn forward(&mut self) -> Result<(), FsError> {
        if let Some(next) = self.forward.pop() {
            self.back.push(self.current_dir.clone());
            self.current_dir = next;
            self.selection.clear();
            self.refresh()?;
        }
        Ok(())
    }

    /// Replaces the selection with the given entry indices (validated).
    pub fn select(&mut self, indices: Vec<usize>) {
        self.selection = indices
            .into_iter()
            .filter(|index| *index < self.entries.len())
            .collect();
    }

    pub fn selected_entries(&self) -> Vec<&Entry> {
        self.selection
            .iter()
            .filter_map(|index| self.entries.get(*index))
            .collect()
    }

    pub fn selection_size(&self) -> u64 {
        self.selected_entries().iter().map(|entry| entry.size).sum()
    }

    pub fn status_text(&self) -> String {
        let shown = self.visible_entries().len();
        let mut text = format!("{} items", self.entries.len());
        if shown != self.entries.len() {
            text.push_str(&format!(" · {shown} shown"));
        }
        if self.truncated {
            text.push_str(&format!(" · first {LIST_CAP} shown (more entries exist)"));
        }
        if !self.selection.is_empty() {
            text.push_str(&format!(
                " · {} selected ({})",
                self.selection.len(),
                human_size(self.selection_size())
            ));
        }
        if !self.last_action.is_empty() {
            text.push_str(&format!(" · {}", self.last_action));
        }
        text
    }

    /// Opens the selection: a lone directory is entered; files launch with
    /// the operating system's default handler.
    pub fn open_selected(&mut self) -> Result<OpenOutcome, FsError> {
        let selected = self.selected_entries();
        if selected.is_empty() {
            return Err(FsError::NothingSelected);
        }
        if selected.len() == 1 && selected[0].is_dir {
            let dir = selected[0].path.clone();
            self.navigate_to(dir)?;
            return Ok(OpenOutcome::EnteredDir);
        }
        let mut first = None;
        for entry in &selected {
            if !entry.is_dir {
                self.fs.open_with_default(&entry.path)?;
                if first.is_none() {
                    first = Some(entry.path.clone());
                }
            }
        }
        match first {
            Some(path) => {
                self.last_action = format!("Opened {}", path.display());
                Ok(OpenOutcome::Launched(path))
            }
            None => Err(FsError::NothingSelected),
        }
    }

    /// Opens one specific path (the search-results view uses this for rows
    /// that do not belong to the current listing): directories are entered,
    /// files launch with the operating system's default handler.
    pub fn open_path(&mut self, path: &Path) -> Result<OpenOutcome, FsError> {
        if self.fs.is_dir(path) {
            self.navigate_to(path.to_path_buf())?;
            return Ok(OpenOutcome::EnteredDir);
        }
        if !self.fs.exists(path) {
            return Err(FsError::NotFound);
        }
        self.fs.open_with_default(path)?;
        self.last_action = format!("Opened {}", path.display());
        Ok(OpenOutcome::Launched(path.to_path_buf()))
    }

    pub fn new_folder(&mut self, name: &str) -> Result<(), FsError> {
        validate_name(name)?;
        let target = self.current_dir.join(name);
        self.fs.create_dir(&target)?;
        self.last_action = format!("Created {}", target.display());
        self.refresh()
    }

    pub fn rename_selected(&mut self, new_name: &str) -> Result<(), FsError> {
        validate_name(new_name)?;
        if self.selection.len() != 1 {
            return Err(FsError::NothingSelected);
        }
        let entry = self
            .entries
            .get(self.selection[0])
            .ok_or(FsError::NothingSelected)?;
        let target = entry
            .path
            .parent()
            .unwrap_or(&self.current_dir)
            .join(new_name);
        if target != entry.path
            && self.fs.exists(&target)
            && !is_same_file_entry(&entry.path, &target)
        {
            return Err(FsError::AlreadyExists);
        }
        self.fs.rename(&entry.path, &target)?;
        self.last_action = format!("Renamed to {new_name}");
        self.refresh()
    }

    /// Renames a specific path (used by the confirm prompt flow).
    pub fn rename_path(&mut self, from: &Path, new_name: &str) -> Result<(), FsError> {
        validate_name(new_name)?;
        let target = from.parent().ok_or(FsError::InvalidName)?.join(new_name);
        if target != from && self.fs.exists(&target) && !is_same_file_entry(from, &target) {
            return Err(FsError::AlreadyExists);
        }
        self.fs.rename(from, &target)?;
        self.last_action = format!("Renamed to {new_name}");
        self.refresh()
    }

    /// Moves the selection to the OS trash (recoverable).
    pub fn delete_selected(&mut self) -> Result<DeleteOutcome, FsError> {
        let paths = selected_paths(&self.selection, &self.entries);
        self.delete_paths(&paths)
    }

    /// Moves the given paths to the OS trash (recoverable).
    pub fn delete_paths(&mut self, paths: &[PathBuf]) -> Result<DeleteOutcome, FsError> {
        if paths.is_empty() {
            return Err(FsError::NothingSelected);
        }
        for path in paths {
            self.fs.trash(path)?;
        }
        self.selection.clear();
        self.last_action = format!("Moved {} item(s) to trash", paths.len());
        self.refresh()?;
        Ok(DeleteOutcome::Trashed)
    }

    /// Permanently removes the selection; used only after explicit
    /// confirmation when the trash is unavailable.
    pub fn delete_selected_permanently(&mut self) -> Result<DeleteOutcome, FsError> {
        let paths = selected_paths(&self.selection, &self.entries);
        self.delete_paths_permanently(&paths)
    }

    /// Permanently removes the given paths (confirmed fallback flow).
    pub fn delete_paths_permanently(
        &mut self,
        paths: &[PathBuf],
    ) -> Result<DeleteOutcome, FsError> {
        if paths.is_empty() {
            return Err(FsError::NothingSelected);
        }
        for path in paths {
            self.fs.remove_permanently(path)?;
        }
        self.selection.clear();
        self.last_action = format!("Deleted {} item(s) permanently", paths.len());
        self.refresh()?;
        Ok(DeleteOutcome::PermanentlyDeleted)
    }

    pub fn copy_selected(&mut self) -> Result<(), FsError> {
        let sources = selected_paths(&self.selection, &self.entries);
        if sources.is_empty() {
            return Err(FsError::NothingSelected);
        }
        self.clipboard = Some(Clipboard {
            mode: ClipboardMode::Copy,
            sources,
        });
        self.last_action = "Copied to clipboard".to_string();
        Ok(())
    }

    pub fn cut_selected(&mut self) -> Result<(), FsError> {
        let sources = selected_paths(&self.selection, &self.entries);
        if sources.is_empty() {
            return Err(FsError::NothingSelected);
        }
        self.clipboard = Some(Clipboard {
            mode: ClipboardMode::Cut,
            sources,
        });
        self.last_action = "Cut to clipboard".to_string();
        Ok(())
    }

    /// Pastes the clipboard into the current directory. `overwrite` replaces
    /// name collisions; progress reports `(done, total)` bytes. The transfer
    /// itself runs through [`paste_into`], the worker-thread seam.
    pub fn paste(
        &mut self,
        overwrite: bool,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), FsError> {
        let clipboard = self.clipboard.clone().ok_or(FsError::NothingSelected)?;
        let outcome = paste_into(
            self.fs.as_ref(),
            &self.current_dir,
            &clipboard.mode,
            &clipboard.sources,
            overwrite,
            &|| false,
            on_progress,
        )?;
        if outcome.cancelled {
            self.last_action = format!("Paste cancelled after {} item(s)", outcome.completed);
        } else {
            self.clipboard = None;
            let verb = match clipboard.mode {
                ClipboardMode::Copy => "Copied",
                ClipboardMode::Cut => "Moved",
            };
            self.last_action = format!("{verb} {} item(s)", clipboard.sources.len());
        }
        self.refresh()
    }

    /// Moves `sources` into `dest` (cut-style move, e.g. drag-and-drop),
    /// reporting progress as `(done, total)` bytes for cross-device falls.
    /// The transfer runs through [`move_into`], the worker-thread seam.
    pub fn move_paths_to(
        &mut self,
        dest: &Path,
        sources: &[PathBuf],
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), FsError> {
        let outcome = move_into(self.fs.as_ref(), dest, sources, &|| false, on_progress)?;
        if outcome.cancelled {
            self.last_action = format!("Move cancelled after {} item(s)", outcome.completed);
        } else {
            self.last_action = format!("Moved {} item(s)", sources.len());
        }
        self.refresh()
    }

    /// Recursively searches the current directory for entries whose name
    /// contains `needle` (case-insensitive), reporting `(visited, cap)` while
    /// walking. Traversal is bounded at [`SEARCH_SCAN_CAP`] entries; the walk
    /// runs through [`search_entries`], the worker-thread seam.
    pub fn search(
        &self,
        needle: &str,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Vec<Entry>, FsError> {
        let outcome = search_entries(
            self.fs.as_ref(),
            &self.current_dir,
            needle,
            &|| false,
            on_progress,
        )?;
        Ok(outcome.entries)
    }
}

/// Completed search results for one tab (FS-314), in display order.
///
/// The results are a snapshot of the walk; they intentionally do not belong
/// to any folder listing, so UI code addresses them through [`Self::entry_at`]
/// instead of mapping row positions onto [`FileManagerModel::entries`].
#[derive(Debug, Clone)]
pub struct SearchResults {
    /// The needle the results were produced for (trimmed, lowercased).
    pub needle: String,
    pub entries: Vec<Entry>,
}

impl SearchResults {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The result a display row addresses (never a listing entry).
    pub fn entry_at(&self, row: usize) -> Option<&Entry> {
        self.entries.get(row)
    }

    /// Display rows for the search results: size/kind, name, and full path,
    /// computed with column widths from the widest cell content (B-1145).
    pub fn rows(&self) -> Vec<String> {
        let max_size = self
            .entries
            .iter()
            .map(|e| {
                if e.is_dir {
                    3
                } else {
                    human_size(e.size).len()
                }
            })
            .max()
            .unwrap_or(4)
            .max(4);
        let max_name = self
            .entries
            .iter()
            .map(|e| e.name.len())
            .max()
            .unwrap_or(4)
            .max(4);

        self.entries
            .iter()
            .map(|entry| {
                let size = if entry.is_dir {
                    "dir".to_owned()
                } else {
                    human_size(entry.size)
                };
                format!(
                    "{size:<max_size$}  {:<max_name$}  {}",
                    entry.name,
                    entry.path.display()
                )
            })
            .collect()
    }

    /// One-line banner text for the results view.
    pub fn banner_text(&self) -> String {
        format!(
            "Search results for \"{}\" — {} match(es)",
            self.needle,
            self.entries.len()
        )
    }
}

/// Computes aligned file column formatting (B-1145): formats a single entry row
/// using the supplied size column width so rows align vertically across entries.
pub fn format_aligned_file_row(
    tag: &str,
    size: &str,
    modified: &str,
    name: &str,
    size_width: usize,
) -> String {
    format!("{tag:<4} {size:>size_width$}  {modified}  {name}")
}

/// Computes the aligned header row for a file listing (B-1145).
pub fn format_aligned_file_header(size_width: usize) -> String {
    format!(
        "{:<4} {:>size_width$}  {:<19}  {}",
        "Type", "Size", "Modified", "Name"
    )
}

/// Computes the maximum size string width across the given entries (B-1145).
pub fn compute_max_size_width<'a, I>(entries: I) -> usize
where
    I: IntoIterator<Item = &'a Entry>,
{
    entries
        .into_iter()
        .map(|e| {
            if e.is_dir {
                1
            } else {
                human_size(e.size).len()
            }
        })
        .max()
        .unwrap_or(6)
        .max(6)
}

/// One tab's browse view: the model plus an optional search-results overlay
/// (FS-314).
///
/// The overlay is entered when a search completes and left when the user
/// returns to browsing: an explicit navigation (including entering a folder),
/// a refresh, or a filter edit. Wrapping the model here keeps the lifecycle
/// a state-machine property that runs headlessly in the mock walkthrough,
/// instead of shell bookkeeping that only a native session can observe.
pub struct TabState {
    pub model: FileManagerModel,
    search: Option<SearchResults>,
}

impl TabState {
    pub fn new(model: FileManagerModel) -> Self {
        Self {
            model,
            search: None,
        }
    }

    pub fn search(&self) -> Option<&SearchResults> {
        self.search.as_ref()
    }

    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    /// Enters the results view for a completed search; a later search
    /// replaces the previous results.
    pub fn begin_search(&mut self, needle: &str, entries: Vec<Entry>) {
        self.search = Some(SearchResults {
            needle: needle.trim().to_lowercase(),
            entries,
        });
    }

    /// Leaves the results view (Close affordance / Escape). Returns `true`
    /// when a results view was active.
    pub fn leave_search(&mut self) -> bool {
        self.search.take().is_some()
    }

    /// Navigates to another directory, pushing history; a successful
    /// navigation leaves the results view.
    pub fn navigate_to(&mut self, dir: PathBuf) -> Result<(), FsError> {
        let result = self.model.navigate_to(dir);
        if result.is_ok() {
            self.search = None;
        }
        result
    }

    /// The results view is left only when the directory actually changes:
    /// an `up` at the filesystem root is a no-op and keeps the results.
    pub fn up(&mut self) -> Result<(), FsError> {
        let before = self.model.current_dir().to_path_buf();
        let result = self.model.up();
        if result.is_ok() && self.model.current_dir() != before.as_path() {
            self.search = None;
        }
        result
    }

    pub fn back(&mut self) -> Result<(), FsError> {
        let before = self.model.current_dir().to_path_buf();
        let result = self.model.back();
        if result.is_ok() && self.model.current_dir() != before.as_path() {
            self.search = None;
        }
        result
    }

    pub fn forward(&mut self) -> Result<(), FsError> {
        let before = self.model.current_dir().to_path_buf();
        let result = self.model.forward();
        if result.is_ok() && self.model.current_dir() != before.as_path() {
            self.search = None;
        }
        result
    }

    /// Refreshing always returns to browsing: the results snapshot is stale
    /// by definition once the folder is re-read.
    pub fn refresh(&mut self) -> Result<(), FsError> {
        self.search = None;
        self.model.refresh()
    }

    /// Filters apply to the browsed listing (the snapshot has no filter of
    /// its own), so editing the filter leaves the results view.
    pub fn set_filter(&mut self, filter: String) {
        self.search = None;
        self.model.set_filter(filter);
    }

    /// Opens the browsed selection; entering a directory leaves the results
    /// view (the shell's `open_selected` path).
    pub fn open_selected(&mut self) -> Result<OpenOutcome, FsError> {
        let outcome = self.model.open_selected()?;
        if outcome == OpenOutcome::EnteredDir {
            self.search = None;
        }
        Ok(outcome)
    }

    /// Opens one search-result row: folders are entered (leaving the results
    /// view so the folder is browsed), files launch with the default handler
    /// (the results view stays, so several hits can be opened in a row).
    pub fn open_search_result(&mut self, row: usize) -> Result<OpenOutcome, FsError> {
        let entry = self
            .search
            .as_ref()
            .and_then(|search| search.entry_at(row))
            .cloned()
            .ok_or(FsError::NotFound)?;
        if entry.is_dir {
            self.navigate_to(entry.path)?;
            Ok(OpenOutcome::EnteredDir)
        } else {
            self.model.open_path(&entry.path)
        }
    }
}

/// Upper bound of the recursive scan, matching the PRD's bounded walk.
pub const SEARCH_SCAN_CAP: u64 = 100_000;
/// Folder listings render at most this many entries (PRD 5.3/8.3); the
/// truncation flag tells the UI to say more entries exist.
pub const LIST_CAP: usize = 10_000;
/// How often the cancellable walk reports progress while scanning.
const SEARCH_PROGRESS_EVERY: u64 = 64;

/// Result of an off-thread transfer (paste or move).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferOutcome {
    /// Items fully transferred before the operation stopped.
    pub completed: usize,
    /// `true` when the cancellation predicate stopped the transfer early.
    pub cancelled: bool,
}

/// Result of an off-thread recursive search.
#[derive(Debug, Clone)]
pub struct SearchOutcome {
    pub entries: Vec<Entry>,
    pub cancelled: bool,
}

/// Pastes `sources` into `target_dir` through a caller-supplied [`Fs`].
///
/// This is the worker-thread seam behind [`FileManagerModel::paste`]: the
/// caller owns the file system (a worker cannot borrow the model's), `cancel`
/// is polled before every item and between copy chunks, and `on_progress`
/// reports byte counts aggregated across the whole operation so a progress
/// bar advances monotonically instead of restarting per file.
pub fn paste_into(
    fs: &dyn Fs,
    target_dir: &Path,
    mode: &ClipboardMode,
    sources: &[PathBuf],
    overwrite: bool,
    cancel: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<TransferOutcome, FsError> {
    if sources.is_empty() {
        return Err(FsError::NothingSelected);
    }
    let mut completed = 0usize;
    let mut base_done = 0u64;
    let mut base_total = 0u64;
    for source in sources {
        if cancel() {
            return Ok(TransferOutcome {
                completed,
                cancelled: true,
            });
        }
        if target_dir.starts_with(source) {
            return Err(FsError::InvalidName);
        }
        let name = source.file_name().ok_or(FsError::InvalidName)?;
        let target = target_dir.join(name);
        if &target == source {
            completed += 1;
            continue;
        }
        if fs.exists(&target) {
            if !overwrite {
                return Err(FsError::AlreadyExists);
            }
            fs.remove_permanently(&target)?;
        }
        let mut item_done = 0u64;
        let mut item_total = 0u64;
        let copied = {
            let mut report = |done: u64, total: u64| {
                item_done = done;
                item_total = total;
                on_progress(base_done + done, base_total + total);
            };
            match mode {
                ClipboardMode::Copy => fs.copy_cancellable(source, &target, &mut report, cancel)?,
                ClipboardMode::Cut => {
                    if fs.rename(source, &target).is_ok() {
                        true
                    } else {
                        // Cross-device move: copy, then remove the source.
                        let copied = fs.copy_cancellable(source, &target, &mut report, cancel)?;
                        if copied {
                            fs.remove_permanently(source)?;
                        }
                        copied
                    }
                }
            }
        };
        if !copied {
            return Ok(TransferOutcome {
                completed,
                cancelled: true,
            });
        }
        base_done += item_total.max(item_done);
        base_total += item_total.max(item_done);
        completed += 1;
        on_progress(base_done, base_total);
    }
    Ok(TransferOutcome {
        completed,
        cancelled: false,
    })
}

/// Moves `sources` into `dest` (cut-style, e.g. drag-and-drop) through a
/// caller-supplied [`Fs`]; the worker-thread seam behind
/// [`FileManagerModel::move_paths_to`].
pub fn move_into(
    fs: &dyn Fs,
    dest: &Path,
    sources: &[PathBuf],
    cancel: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<TransferOutcome, FsError> {
    if sources.is_empty() {
        return Err(FsError::NothingSelected);
    }
    let mut completed = 0usize;
    let mut base_done = 0u64;
    let mut base_total = 0u64;
    for source in sources {
        if cancel() {
            return Ok(TransferOutcome {
                completed,
                cancelled: true,
            });
        }
        if dest.starts_with(source) {
            return Err(FsError::InvalidName);
        }
        let name = source.file_name().ok_or(FsError::InvalidName)?;
        let target = dest.join(name);
        if &target == source {
            completed += 1;
            continue;
        }
        if fs.exists(&target) {
            return Err(FsError::AlreadyExists);
        }
        let mut item_done = 0u64;
        let mut item_total = 0u64;
        let moved = {
            let mut report = |done: u64, total: u64| {
                item_done = done;
                item_total = total;
                on_progress(base_done + done, base_total + total);
            };
            if fs.rename(source, &target).is_ok() {
                true
            } else {
                let copied = fs.copy_cancellable(source, &target, &mut report, cancel)?;
                if copied {
                    fs.remove_permanently(source)?;
                }
                copied
            }
        };
        if !moved {
            return Ok(TransferOutcome {
                completed,
                cancelled: true,
            });
        }
        base_done += item_total.max(item_done);
        base_total += item_total.max(item_done);
        completed += 1;
        on_progress(base_done, base_total);
    }
    Ok(TransferOutcome {
        completed,
        cancelled: false,
    })
}

/// Recursively searches `root` for entries whose name contains `needle`
/// (case-insensitive) through a caller-supplied [`Fs`]; the worker-thread seam
/// behind [`FileManagerModel::search`]. Progress reports `(visited, cap)`
/// incrementally while walking, and `cancel` stops the scan at the next entry
/// or directory boundary.
pub fn search_entries(
    fs: &dyn Fs,
    root: &Path,
    needle: &str,
    cancel: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<SearchOutcome, FsError> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return Ok(SearchOutcome {
            entries: Vec::new(),
            cancelled: false,
        });
    }
    let mut results = Vec::new();
    let mut visited = 0u64;
    let mut cancelled = false;
    search_dir_cancellable(
        fs,
        root,
        &needle,
        &mut visited,
        &mut results,
        cancel,
        &mut cancelled,
        on_progress,
    )?;
    Ok(SearchOutcome {
        entries: results,
        cancelled,
    })
}

#[allow(clippy::too_many_arguments)]
fn search_dir_cancellable(
    fs: &dyn Fs,
    dir: &Path,
    needle: &str,
    visited: &mut u64,
    results: &mut Vec<Entry>,
    cancel: &dyn Fn() -> bool,
    cancelled: &mut bool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), FsError> {
    if *cancelled || *visited >= SEARCH_SCAN_CAP {
        return Ok(());
    }
    if cancel() {
        *cancelled = true;
        return Ok(());
    }
    for entry in fs.list(dir)? {
        if cancel() {
            *cancelled = true;
            break;
        }
        *visited += 1;
        if entry.name.to_lowercase().contains(needle) {
            results.push(entry.clone());
        }
        if (*visited).is_multiple_of(SEARCH_PROGRESS_EVERY) {
            on_progress(*visited, SEARCH_SCAN_CAP);
        }
        if entry.is_dir {
            search_dir_cancellable(
                fs,
                &entry.path,
                needle,
                visited,
                results,
                cancel,
                cancelled,
                on_progress,
            )?;
        }
        if *cancelled || *visited >= SEARCH_SCAN_CAP {
            break;
        }
    }
    on_progress(*visited, SEARCH_SCAN_CAP);
    Ok(())
}

fn selected_paths(selection: &[usize], entries: &[Entry]) -> Vec<PathBuf> {
    selection
        .iter()
        .filter_map(|index| entries.get(*index))
        .map(|entry| entry.path.clone())
        .collect()
}

fn validate_name(name: &str) -> Result<(), FsError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err(FsError::InvalidName);
    }
    Ok(())
}

fn sort_entries(entries: &mut [Entry], key: SortKey) {
    entries.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| match key {
            SortKey::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name)),
            SortKey::Size => a.size.cmp(&b.size).then_with(|| a.name.cmp(&b.name)),
            SortKey::Modified => b
                .modified
                .cmp(&a.modified)
                .then_with(|| a.name.cmp(&b.name)),
        })
    });
}

/// Formats a byte count in a compact human-readable way.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_paths_to_moves_entries_into_target() {
        let fs = test_fs();
        let mut model = FileManagerModel::new(Box::new(fs));
        let home = PathBuf::from("/home/test");
        model.navigate_to(home.clone()).unwrap();

        let sources = vec![home.join("Documents").join("notes.txt")];
        let archive = home.join("Documents").join("Archive");
        model
            .move_paths_to(&archive, &sources, &mut |_, _| {})
            .unwrap();

        // `entries()` lists the current directory, so the destination check
        // goes through the file system directly.
        assert!(model
            .fs
            .exists(&home.join("Documents").join("Archive").join("notes.txt")));
        assert!(!model.fs.exists(&home.join("Documents").join("notes.txt")));

        // Moving a folder into itself is refused.
        let err = model
            .move_paths_to(&archive, std::slice::from_ref(&archive), &mut |_, _| {})
            .unwrap_err();
        assert!(matches!(err, FsError::InvalidName));
    }

    fn test_fs() -> MockFs {
        let fs = MockFs::new();
        fs.add_dir(Path::new("/home")).unwrap();
        let home = PathBuf::from("/home/test");
        fs.add_dir(&home).unwrap();
        fs.add_dir(&home.join("Documents")).unwrap();
        fs.add_file(&home.join("Documents").join("notes.txt"), 120)
            .unwrap();
        fs.add_file(&home.join("Documents").join("budget.csv"), 4096)
            .unwrap();
        fs.add_dir(&home.join("Documents").join("Archive")).unwrap();
        fs.add_file(
            &home.join("Documents").join("Archive").join("old.pdf"),
            1024,
        )
        .unwrap();
        fs.add_file(&home.join("alpha.txt"), 30).unwrap();
        fs.add_file(&home.join(".hidden"), 10).unwrap();
        fs
    }

    fn test_model() -> FileManagerModel {
        FileManagerModel::new(Box::new(test_fs()))
    }

    fn index_of(model: &FileManagerModel, name: &str) -> usize {
        model
            .entries()
            .iter()
            .position(|entry| entry.name == name)
            .unwrap()
    }

    #[test]
    fn listing_sorts_directories_first() {
        let model = test_model();
        let names: Vec<&str> = model
            .entries()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, vec!["Documents", ".hidden", "alpha.txt"]);
    }

    #[test]
    fn hidden_files_are_hidden_by_default() {
        let model = test_model();
        assert!(!model
            .visible_entries()
            .iter()
            .any(|(_, entry)| entry.name == ".hidden"));
        let mut model = model;
        model.set_show_hidden(true);
        assert!(model
            .visible_entries()
            .iter()
            .any(|(_, entry)| entry.name == ".hidden"));
    }

    #[test]
    fn filter_narrows_visible_entries() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.set_filter("csv".to_string());
        let visible = model.visible_entries();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].1.name, "budget.csv");
    }

    #[test]
    fn navigate_up_back_and_forward() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.up().unwrap();
        assert_eq!(model.current_dir(), Path::new("/home/test"));
        model.back().unwrap();
        assert_eq!(model.current_dir(), Path::new("/home/test/Documents"));
        model.forward().unwrap();
        assert_eq!(model.current_dir(), Path::new("/home/test"));
    }

    #[test]
    fn navigate_to_file_is_rejected() {
        let mut model = test_model();
        let err = model
            .navigate_to(PathBuf::from("/home/test/alpha.txt"))
            .unwrap_err();
        assert!(matches!(err, FsError::NotADir));
    }

    #[test]
    fn opening_a_folder_enters_it() {
        let mut model = test_model();
        model.select(vec![index_of(&model, "Documents")]);
        assert_eq!(model.open_selected().unwrap(), OpenOutcome::EnteredDir);
        assert_eq!(model.current_dir(), Path::new("/home/test/Documents"));
    }

    #[test]
    fn opening_a_file_reports_the_launched_path() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "notes.txt")]);
        let outcome = model.open_selected().unwrap();
        assert_eq!(
            outcome,
            OpenOutcome::Launched(PathBuf::from("/home/test/Documents/notes.txt"))
        );
    }

    #[test]
    fn open_with_default_records_the_path() {
        let fs = test_fs();
        fs.open_with_default(Path::new("/home/test/alpha.txt"))
            .unwrap();
        assert_eq!(
            fs.opened.borrow().as_slice(),
            &[PathBuf::from("/home/test/alpha.txt")]
        );
    }

    #[test]
    fn new_folder_creates_and_rejects_bad_names() {
        let mut model = test_model();
        model.new_folder("Invoices").unwrap();
        assert!(model.entries().iter().any(|entry| entry.name == "Invoices"));
        assert!(matches!(
            model.new_folder("Invoices"),
            Err(FsError::AlreadyExists)
        ));
        assert!(matches!(
            model.new_folder("bad/name"),
            Err(FsError::InvalidName)
        ));
    }

    #[test]
    fn rename_selected_updates_the_entry() {
        let mut model = test_model();
        model.select(vec![index_of(&model, "alpha.txt")]);
        model.rename_selected("beta.txt").unwrap();
        assert!(model.entries().iter().any(|entry| entry.name == "beta.txt"));
        assert!(!model
            .entries()
            .iter()
            .any(|entry| entry.name == "alpha.txt"));
    }

    #[test]
    fn rename_selected_refuses_overwrite_when_target_already_exists() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "notes.txt")]);
        let err = model.rename_selected("budget.csv").unwrap_err();
        assert!(matches!(err, FsError::AlreadyExists));
        assert!(model
            .entries()
            .iter()
            .any(|entry| entry.name == "notes.txt"));
        assert!(model
            .entries()
            .iter()
            .any(|entry| entry.name == "budget.csv"));
    }

    #[test]
    fn rename_path_refuses_overwrite_and_allows_same_name() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        let notes = PathBuf::from("/home/test/Documents/notes.txt");
        let err = model.rename_path(&notes, "budget.csv").unwrap_err();
        assert!(matches!(err, FsError::AlreadyExists));
        assert!(model
            .entries()
            .iter()
            .any(|entry| entry.name == "notes.txt"));
        assert!(model
            .entries()
            .iter()
            .any(|entry| entry.name == "budget.csv"));

        // Renaming to exact same name is a no-op that succeeds
        model.rename_path(&notes, "notes.txt").unwrap();
        assert!(model
            .entries()
            .iter()
            .any(|entry| entry.name == "notes.txt"));
    }

    /// B-1451: `RealFs::rename` and `rename_path` refuse to overwrite an existing
    /// file at the OS level, keeping both files intact with their original contents,
    /// while allowing case-only renames on case-insensitive filesystems.
    #[test]
    fn real_fs_rename_refuses_overwrite_and_allows_case_only_rename() {
        let dir = std::env::temp_dir().join(format!(
            "native-gui-b1451-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let a_path = dir.join("a.txt");
        let b_path = dir.join("b.txt");
        std::fs::write(&a_path, b"AAAA").unwrap();
        std::fs::write(&b_path, b"BBBBBBBB").unwrap();

        let real_fs = RealFs::new();
        // 1. Direct RealFs::rename must fail with AlreadyExists
        let err = real_fs.rename(&a_path, &b_path).unwrap_err();
        assert!(matches!(err, FsError::AlreadyExists));
        assert_eq!(std::fs::read(&a_path).unwrap(), b"AAAA");
        assert_eq!(std::fs::read(&b_path).unwrap(), b"BBBBBBBB");

        // 2. Model-level rename_path must also fail with AlreadyExists
        let mut model = FileManagerModel::new(Box::new(RealFs::new()));
        model.navigate_to(dir.clone()).unwrap();
        let err = model.rename_path(&a_path, "b.txt").unwrap_err();
        assert!(matches!(err, FsError::AlreadyExists));
        assert_eq!(std::fs::read(&a_path).unwrap(), b"AAAA");
        assert_eq!(std::fs::read(&b_path).unwrap(), b"BBBBBBBB");

        // 3. Renaming to exact same name is a no-op that succeeds
        model.rename_path(&a_path, "a.txt").unwrap();
        assert_eq!(std::fs::read(&a_path).unwrap(), b"AAAA");

        // 4. Case-only rename of the same entry succeeds
        model.rename_path(&a_path, "A.TXT").unwrap();
        let dest = dir.join("A.TXT");
        assert!(dest.exists(), "target A.TXT exists");
        assert_eq!(std::fs::read(&dest).unwrap(), b"AAAA");
        assert_eq!(std::fs::read(&b_path).unwrap(), b"BBBBBBBB");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_moves_to_trash() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "Archive")]);
        assert_eq!(model.delete_selected().unwrap(), DeleteOutcome::Trashed);
        assert!(!model.entries().iter().any(|entry| entry.name == "Archive"));
        assert!(model.status_text().contains("Moved 1 item(s) to trash"));
    }

    #[test]
    fn trash_unavailable_falls_back_to_permanent_delete() {
        let mut fs = test_fs();
        fs.trash_enabled = false;
        let mut model = FileManagerModel::new(Box::new(fs));
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "Archive")]);
        assert!(matches!(
            model.delete_selected(),
            Err(FsError::TrashFailed(_))
        ));
        assert!(model.entries().iter().any(|entry| entry.name == "Archive"));
        assert_eq!(
            model.delete_selected_permanently().unwrap(),
            DeleteOutcome::PermanentlyDeleted
        );
        assert!(!model.entries().iter().any(|entry| entry.name == "Archive"));
    }

    #[test]
    fn permanent_delete_is_a_separate_confirmed_action() {
        let mut model = test_model();
        model.select(vec![index_of(&model, "alpha.txt")]);
        assert_eq!(
            model.delete_selected_permanently().unwrap(),
            DeleteOutcome::PermanentlyDeleted
        );
        assert!(!model
            .entries()
            .iter()
            .any(|entry| entry.name == "alpha.txt"));
    }

    #[test]
    fn copy_paste_respects_collision_and_overwrite() {
        let fs = test_fs();
        fs.add_file(Path::new("/home/test/notes.txt"), 7).unwrap();
        let mut model = FileManagerModel::new(Box::new(fs));
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "notes.txt")]);
        model.copy_selected().unwrap();
        model.up().unwrap();
        assert!(matches!(
            model.paste(false, &mut |_, _| {}),
            Err(FsError::AlreadyExists)
        ));
        assert!(model.clipboard().is_some());
        model.paste(true, &mut |_, _| {}).unwrap();
        let home_note = model
            .entries()
            .iter()
            .find(|entry| entry.name == "notes.txt")
            .unwrap();
        assert_eq!(home_note.size, 120);
        assert!(model.clipboard().is_none());
    }

    #[test]
    fn cut_paste_moves_across_directories() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "budget.csv")]);
        model.cut_selected().unwrap();
        model.up().unwrap();
        model.paste(false, &mut |_, _| {}).unwrap();
        assert!(model
            .entries()
            .iter()
            .any(|entry| entry.name == "budget.csv"));
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        assert!(!model
            .entries()
            .iter()
            .any(|entry| entry.name == "budget.csv"));
    }

    #[test]
    fn pasting_a_folder_into_itself_is_rejected() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model.select(vec![index_of(&model, "Archive")]);
        model.cut_selected().unwrap();
        model
            .navigate_to(PathBuf::from("/home/test/Documents/Archive"))
            .unwrap();
        assert!(matches!(
            model.paste(false, &mut |_, _| {}),
            Err(FsError::InvalidName)
        ));
        assert!(model.clipboard().is_some());
    }

    #[test]
    fn path_based_operations_support_the_confirm_flow() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        model
            .rename_path(Path::new("/home/test/Documents/notes.txt"), "memo.txt")
            .unwrap();
        assert!(model.entries().iter().any(|entry| entry.name == "memo.txt"));
        model
            .delete_paths(&[PathBuf::from("/home/test/Documents/memo.txt")])
            .unwrap();
        assert!(!model.entries().iter().any(|entry| entry.name == "memo.txt"));
        model.go_home().unwrap();
        assert_eq!(model.current_dir(), Path::new("/home/test"));
        assert!(!model.show_hidden());
    }

    #[test]
    fn search_finds_matches_recursively() {
        let mut model = test_model();
        model.navigate_to(PathBuf::from("/home/test")).unwrap();
        let mut progress = Vec::new();
        let matches = model
            .search("pdf", &mut |visited, found| progress.push((visited, found)))
            .unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].name, "old.pdf");
        assert!(!progress.is_empty());
        let none = model.search("zzz", &mut |_, _| {}).unwrap();
        assert!(none.is_empty());
    }

    // --- FS-313/B-487: worker-thread transfer and search seams -----------

    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// `paste_into` aggregates byte progress across items (one monotonic
    /// stream instead of per-file restarts) and the cancel predicate stops the
    /// operation between items.
    #[test]
    fn paste_into_reports_aggregated_progress_and_cancels_between_items() {
        let fs = test_fs();
        let home = PathBuf::from("/home/test");
        fs.add_dir(&home.join("Dest")).unwrap();
        let sources = vec![
            home.join("alpha.txt"),
            home.join("Documents").join("budget.csv"),
        ];
        let cancel = Cell::new(false);
        let mut progress = Vec::new();
        let outcome = paste_into(
            &fs,
            &home.join("Dest"),
            &ClipboardMode::Copy,
            &sources,
            false,
            &|| cancel.get(),
            &mut |done, total| {
                progress.push((done, total));
                // Cancel once the first item has reported progress.
                cancel.set(true);
            },
        )
        .unwrap();

        assert_eq!(
            outcome,
            TransferOutcome {
                completed: 1,
                cancelled: true
            },
            "the second item never starts"
        );
        assert!(fs.exists(&home.join("Dest").join("alpha.txt")));
        assert!(
            !fs.exists(&home.join("Dest").join("budget.csv")),
            "the cancelled item is not copied"
        );
        assert!(
            progress.windows(2).all(|pair| pair[1].0 >= pair[0].0),
            "byte progress never goes backwards: {progress:?}"
        );
        assert!(!progress.is_empty());
    }

    /// The real file system's copy seam stops mid-file when cancelled and
    /// removes the partial target so a retry starts clean (worker threads
    /// depend on this: B-487).
    #[test]
    fn real_copy_cancellable_stops_mid_file_and_removes_the_partial_target() {
        let dir = std::env::temp_dir().join(format!(
            "native-gui-b487-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("big.bin");
        let payload = vec![7u8; 256 * 1024];
        std::fs::write(&source, &payload).unwrap();
        let target = dir.join("copy.bin");

        let fs = RealFs::new();
        let flag = AtomicBool::new(false);
        let mut reports = 0usize;
        let copied = fs
            .copy_cancellable(
                &source,
                &target,
                &mut |_done, _total| {
                    reports += 1;
                    // Cancel after the first 64 KiB chunk.
                    flag.store(true, Ordering::SeqCst);
                },
                &|| flag.load(Ordering::SeqCst),
            )
            .unwrap();

        assert!(!copied, "the copy reports cancellation");
        assert!(reports >= 1, "progress was reported before the cancel");
        assert!(
            !target.exists(),
            "the partial target is removed so a retry starts clean"
        );
        assert!(source.exists(), "the source is untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The search walk reports `(visited, cap)` incrementally and stops at the
    /// next boundary when cancelled.
    #[test]
    fn search_entries_reports_incremental_progress_and_cancels() {
        let fs = MockFs::new();
        let root = PathBuf::from("/scan");
        fs.add_dir(&root).unwrap();
        let bulk = root.join("bulk");
        fs.add_dir(&bulk).unwrap();
        for index in 0..200 {
            fs.add_file(&bulk.join(format!("match-{index:03}.txt")), 4)
                .unwrap();
        }
        let cancel = Cell::new(false);
        let mut progress = Vec::new();
        let outcome = search_entries(
            &fs,
            &root,
            "match-",
            &|| cancel.get(),
            &mut |visited, cap| {
                progress.push((visited, cap));
                cancel.set(true);
            },
        )
        .unwrap();

        assert!(outcome.cancelled, "the walk stops at the next boundary");
        assert!(
            !progress.is_empty() && progress[0].0 >= SEARCH_PROGRESS_EVERY,
            "progress arrives before the walk ends: {progress:?}"
        );
        assert!(
            progress.iter().all(|(_, cap)| *cap == SEARCH_SCAN_CAP),
            "progress is reported against the bounded scan cap"
        );
        assert!(
            outcome.entries.len() as u64
                <= progress[0]
                    .0
                    .max(progress.last().map(|(visited, _)| *visited).unwrap_or(0))
                    + 1,
            "cancellation does not fabricate matches"
        );
        assert!(
            outcome.entries.len() < 200,
            "the cancelled walk stops before visiting every file"
        );

        // An uncancelled walk still finds every match.
        let full = search_entries(&fs, &root, "match-", &|| false, &mut |_, _| {}).unwrap();
        assert!(!full.cancelled);
        assert_eq!(full.entries.len(), 200);
    }

    #[test]
    fn status_text_reports_counts_and_selection_size() {
        let mut model = test_model();
        assert!(model.status_text().contains("3 items"));
        assert!(model.status_text().contains("2 shown"));
        model.select(vec![index_of(&model, "alpha.txt")]);
        assert!(model.status_text().contains("1 selected (30 B)"));
    }

    #[test]
    fn human_size_formats_binary_units() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KiB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MiB");
    }

    // --- FS-314/B-488: per-tab search-results view lifecycle ----------------

    #[test]
    fn tab_state_search_view_exits_on_navigation_refresh_and_filter() {
        let mut tab = TabState::new(test_model());
        let entries = tab.model.search("pdf", &mut |_, _| {}).unwrap();
        tab.begin_search("  PDF ", entries);
        assert!(tab.is_searching());
        let search = tab.search().expect("results view active");
        assert_eq!(search.needle, "pdf", "the needle is trimmed and lowercased");
        assert_eq!(search.len(), 1);
        assert!(search.rows()[0].contains("old.pdf"));

        // Opening a file result launches it and keeps the results view.
        match tab.open_search_result(0).unwrap() {
            OpenOutcome::Launched(path) => {
                assert!(path.ends_with("old.pdf"), "launched {path:?}")
            }
            other => panic!("expected Launched, got {other:?}"),
        }
        assert!(tab.is_searching(), "a file launch keeps the results view");

        // Opening a folder result enters it and leaves the results view.
        let dirs = tab.model.search("archive", &mut |_, _| {}).unwrap();
        tab.begin_search("archive", dirs);
        assert_eq!(tab.open_search_result(0).unwrap(), OpenOutcome::EnteredDir);
        assert!(
            !tab.is_searching(),
            "entering a folder exits the results view"
        );
        assert_eq!(
            tab.model.current_dir(),
            Path::new("/home/test/Documents/Archive")
        );

        // Refresh, navigation, and filters all return to browsing.
        let entries = tab.model.search("pdf", &mut |_, _| {}).unwrap();
        tab.begin_search("pdf", entries.clone());
        tab.refresh().unwrap();
        assert!(!tab.is_searching(), "refresh exits the results view");

        tab.begin_search("pdf", entries.clone());
        tab.up().unwrap();
        assert!(!tab.is_searching(), "navigation exits the results view");

        tab.begin_search("pdf", entries);
        tab.set_filter("csv".to_string());
        assert!(!tab.is_searching(), "a filter edit exits the results view");
        assert_eq!(tab.model.visible_entries().len(), 1);

        // `leave_search` reports whether a view was active (Close affordance).
        assert!(!tab.leave_search(), "no view left to close");
        tab.begin_search("pdf", Vec::new());
        assert!(tab.leave_search(), "the close affordance exits the view");
        assert!(!tab.is_searching());
    }

    // --- FS-315/B-489: window-level clipboard semantics ---------------------

    /// One clipboard serves every context: it survives "tab switches" (other
    /// models) and navigation, drops stale sources with a report, and pastes
    /// through the same worker seam the native shell uses.
    #[test]
    fn window_clipboard_pastes_across_contexts_and_reports_stale_sources() {
        let fs = test_fs();
        let good = PathBuf::from("/home/test/Documents/notes.txt");
        let gone = PathBuf::from("/home/test/gone.txt");
        let mut clipboard = Clipboard {
            mode: ClipboardMode::Cut,
            sources: vec![good.clone(), gone],
        };

        // The shell reports the dropped sources instead of pasting nothing.
        assert_eq!(clipboard.drop_stale_sources(&fs), 1);
        assert_eq!(clipboard.sources, vec![good.clone()]);

        // "Paste" happens in a different context than the "Copy": another
        // folder (tab/pane) entirely.
        let target = PathBuf::from("/home/test");
        let outcome = paste_into(
            &fs,
            &target,
            &clipboard.mode,
            &clipboard.sources,
            false,
            &|| false,
            &mut |_, _| {},
        )
        .expect("cross-context paste");
        assert_eq!(outcome.completed, 1);
        assert!(fs.exists(&target.join("notes.txt")));
        assert!(
            !fs.exists(&good),
            "the cut source is gone from the original context"
        );

        // The clipboard (and the surviving sources) is window state: neither
        // the paste nor navigating anywhere clears it until the shell does.
        assert_eq!(clipboard.sources, vec![good]);
        assert_eq!(clipboard.drop_stale_sources(&fs), 1);
        assert!(clipboard.sources.is_empty());
    }

    // --- FS-320/B-494: listing robustness ---------------------------------

    #[test]
    fn navigation_does_not_append_an_opened_note_to_the_status() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();
        assert!(
            !model.status_text().contains("Opened"),
            "navigation is shown by the breadcrumbs, not the status line (FS-319): {}",
            model.status_text()
        );
    }

    #[test]
    fn listing_caps_at_the_prd_limit_and_reports_truncation() {
        let fs = MockFs::new();
        fs.add_dir(Path::new("/home")).unwrap();
        let home = PathBuf::from("/home/test");
        fs.add_dir(&home).unwrap();
        for index in 0..(LIST_CAP + 2) {
            fs.add_file(&home.join(format!("f{index:05}.txt")), index as u64)
                .unwrap();
        }

        let model = FileManagerModel::new(Box::new(fs));
        assert_eq!(model.entries().len(), LIST_CAP, "the listing is capped");
        assert!(model.listing_truncated(), "truncation is reported");
        assert!(
            model
                .status_text()
                .contains(&format!("first {LIST_CAP} shown")),
            "status: {}",
            model.status_text()
        );

        // A folder at or below the cap reports no truncation.
        let fs = MockFs::new();
        fs.add_dir(Path::new("/home")).unwrap();
        fs.add_dir(Path::new("/home/test")).unwrap();
        let model = FileManagerModel::new(Box::new(fs));
        assert!(!model.listing_truncated());
    }

    #[test]
    fn sort_keys_reorder_the_listing_with_directories_first() {
        let mut model = test_model();
        model
            .navigate_to(PathBuf::from("/home/test/Documents"))
            .unwrap();

        model.set_sort(SortKey::Size);
        let names: Vec<&str> = model
            .entries()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, vec!["Archive", "notes.txt", "budget.csv"]);

        model.set_sort(SortKey::Name);
        let names: Vec<&str> = model
            .entries()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, vec!["Archive", "budget.csv", "notes.txt"]);

        model.set_sort(SortKey::Modified);
        assert!(model.entries()[0].is_dir, "directories stay first");
        assert!(model.status_text().contains("Sorted by modified"));
        assert_eq!(model.sort_key(), SortKey::Modified);
    }
}
