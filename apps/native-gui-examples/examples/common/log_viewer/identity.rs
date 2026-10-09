//! Portable real-file identity support for desktop platforms (B-738).
//!
//! On Unix (Linux, macOS), files are identified by their device number (`st_dev`)
//! and inode number (`st_ino`).
//! On Windows, files are identified by their volume serial number and 64-bit file index
//! retrieved via `GetFileInformationByHandle`.
//! Platforms without native handle/inode support explicitly report unsupported.

use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(unix)]
use std::fs::{self, Metadata};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;

/// Strongly-typed file identity for verifying file continuity across rotations and renames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub(crate) kind: FileIdentityKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FileIdentityKind {
    #[cfg(unix)]
    Unix { dev: u64, ino: u64 },
    #[cfg(windows)]
    Windows { volume_serial: u32, file_index: u64 },
    #[allow(dead_code)]
    Unsupported,
}

#[cfg(windows)]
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

#[cfg(windows)]
extern "system" {
    fn GetFileInformationByHandle(
        handle: *mut std::ffi::c_void,
        info: *mut ByHandleFileInformation,
    ) -> i32;
}

impl FileIdentity {
    /// Returns true if the current platform provides reliable file identity.
    pub fn is_supported(&self) -> bool {
        !matches!(self.kind, FileIdentityKind::Unsupported)
    }

    /// Query the identity of an open file handle.
    pub fn from_file(file: &File) -> io::Result<Self> {
        #[cfg(unix)]
        {
            let meta = file.metadata()?;
            Ok(Self::from_metadata(&meta))
        }
        #[cfg(windows)]
        {
            let mut info = ByHandleFileInformation::default();
            let handle = file.as_raw_handle();
            // SAFETY: `handle` is a valid open OS handle borrowed from `file`;
            // `info` points to a valid, stack-allocated `ByHandleFileInformation` struct.
            let success = unsafe { GetFileInformationByHandle(handle as *mut _, &mut info) };
            if success == 0 {
                return Err(io::Error::last_os_error());
            }
            let file_index =
                ((info.n_file_index_high as u64) << 32) | (info.n_file_index_low as u64);
            Ok(Self {
                kind: FileIdentityKind::Windows {
                    volume_serial: info.dw_volume_serial_number,
                    file_index,
                },
            })
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = file;
            Ok(Self {
                kind: FileIdentityKind::Unsupported,
            })
        }
    }

    /// Query the identity of the file currently at `path`.
    pub fn from_path(path: &Path) -> io::Result<Self> {
        #[cfg(unix)]
        {
            let meta = fs::metadata(path)?;
            Ok(Self::from_metadata(&meta))
        }
        #[cfg(windows)]
        {
            let file = File::open(path)?;
            Self::from_file(&file)
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = path;
            Ok(Self {
                kind: FileIdentityKind::Unsupported,
            })
        }
    }

    /// Construct identity from metadata on Unix.
    #[cfg(unix)]
    pub fn from_metadata(meta: &Metadata) -> Self {
        Self {
            kind: FileIdentityKind::Unix {
                dev: meta.dev(),
                ino: meta.ino(),
            },
        }
    }

    /// Construct an unsupported identity sentinel for testing fallback handling.
    #[allow(dead_code)]
    pub fn unsupported() -> Self {
        Self {
            kind: FileIdentityKind::Unsupported,
        }
    }
}
