use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::fs::{self, File, Metadata, OpenOptions};
use std::hash::Hash;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

static NEXT_SCRATCH_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    AllocationFailed {
        requested: usize,
    },
    InvalidLimit(&'static str),
    MemoryBudgetExceeded {
        requested: usize,
        limit: usize,
    },
    QuotaExceeded {
        limit: u64,
        used: u64,
        requested: u64,
    },
    OffsetOverflow,
    RecordIdOverflow,
    RecordIdOutOfBounds {
        id: u64,
        count: u64,
    },
    OffsetOutOfSource {
        offset: u64,
        source_len: u64,
    },
    NonMonotonicOffset {
        previous: u64,
        next: u64,
    },
    SourceChanged,
    Cancelled,
    ScratchFilesOpen(u64),
    ScratchClosed,
    ScratchAccountingUnderflow,
    LockPoisoned,
    WriteRollbackFailed {
        write: io::Error,
        rollback: io::Error,
    },
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "storage I/O failed: {error}"),
            Self::AllocationFailed { requested } => {
                write!(formatter, "could not reserve {requested} bytes")
            }
            Self::InvalidLimit(name) => write!(formatter, "{name} must be non-zero"),
            Self::MemoryBudgetExceeded { requested, limit } => {
                write!(formatter, "storage buffers need {requested} bytes; budget is {limit}")
            }
            Self::QuotaExceeded {
                limit,
                used,
                requested,
            } => write!(
                formatter,
                "scratch quota exceeded: {used} bytes used, {requested} more requested, {limit} byte limit"
            ),
            Self::OffsetOverflow => formatter.write_str("64-bit source or index offset overflow"),
            Self::RecordIdOverflow => formatter.write_str("64-bit record ID overflow"),
            Self::RecordIdOutOfBounds { id, count } => {
                write!(formatter, "record ID {id} is outside index count {count}")
            }
            Self::OffsetOutOfSource { offset, source_len } => write!(
                formatter,
                "source offset {offset} exceeds source length {source_len}"
            ),
            Self::NonMonotonicOffset { previous, next } => write!(
                formatter,
                "record offset {next} precedes the previous offset {previous}"
            ),
            Self::SourceChanged => {
                formatter.write_str("source identity changed for the captured generation")
            }
            Self::Cancelled => formatter.write_str("storage operation was cancelled"),
            Self::ScratchFilesOpen(count) => {
                write!(formatter, "cannot clean scratch space while {count} file(s) remain open")
            }
            Self::ScratchClosed => formatter.write_str("scratch space has been cleaned"),
            Self::ScratchAccountingUnderflow => {
                formatter.write_str("scratch quota accounting invariant was violated")
            }
            Self::LockPoisoned => formatter.write_str("scratch quota state is poisoned"),
            Self::WriteRollbackFailed { write, rollback } => write!(
                formatter,
                "scratch write failed ({write}) and its partial bytes could not be rolled back ({rollback})"
            ),
        }
    }
}

impl Error for StorageError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::WriteRollbackFailed { write, .. } => Some(write),
            _ => None,
        }
    }
}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StorageConfig {
    io_buffer_bytes: usize,
    cache_bytes: usize,
    memory_budget_bytes: usize,
    scratch_quota_bytes: u64,
}

impl StorageConfig {
    pub fn new(
        io_buffer_bytes: usize,
        cache_bytes: usize,
        memory_budget_bytes: usize,
        scratch_quota_bytes: u64,
    ) -> Result<Self, StorageError> {
        if io_buffer_bytes == 0 {
            return Err(StorageError::InvalidLimit("I/O buffer size"));
        }
        if cache_bytes == 0 {
            return Err(StorageError::InvalidLimit("page cache size"));
        }
        let requested = io_buffer_bytes
            .checked_add(cache_bytes)
            .ok_or(StorageError::OffsetOverflow)?;
        if requested > memory_budget_bytes {
            return Err(StorageError::MemoryBudgetExceeded {
                requested,
                limit: memory_budget_bytes,
            });
        }
        Ok(Self {
            io_buffer_bytes,
            cache_bytes,
            memory_budget_bytes,
            scratch_quota_bytes,
        })
    }

    pub fn bounded_buffer_bytes(self) -> usize {
        self.io_buffer_bytes + self.cache_bytes
    }

    pub fn memory_budget_bytes(self) -> usize {
        self.memory_budget_bytes
    }

    pub fn io_buffer_bytes(self) -> usize {
        self.io_buffer_bytes
    }

    pub fn cache_bytes(self) -> usize {
        self.cache_bytes
    }

    pub fn scratch_quota_bytes(self) -> u64 {
        self.scratch_quota_bytes
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SourceOffset(u64);

impl SourceOffset {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RecordId(u64);

impl RecordId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn checked_next(self) -> Result<Self, StorageError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(StorageError::RecordIdOverflow)
    }
}

pub fn record_index_byte_offset(id: RecordId) -> Result<u64, StorageError> {
    id.0.checked_mul(8).ok_or(StorageError::OffsetOverflow)
}

#[derive(Clone, Debug)]
pub struct CancellationToken(Arc<AtomicBool>);

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancellationToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub fn check(&self) -> Result<(), StorageError> {
        if self.is_cancelled() {
            Err(StorageError::Cancelled)
        } else {
            Ok(())
        }
    }
}

struct QuotaState {
    used_bytes: u64,
    open_files: u64,
    cleaned: bool,
}

struct ScratchSpaceInner {
    directory: PathBuf,
    quota_bytes: u64,
    state: Mutex<QuotaState>,
    next_file_id: AtomicU64,
}

impl Drop for ScratchSpaceInner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[derive(Clone)]
pub struct ScratchSpace(Arc<ScratchSpaceInner>);

impl ScratchSpace {
    pub fn create(parent: &Path, quota_bytes: u64) -> Result<Self, StorageError> {
        let mut last_collision = None;
        for _ in 0..32 {
            // `try_update`, the new name, is newer than the 1.92 MSRV.
            #[allow(deprecated)]
            let id = NEXT_SCRATCH_ID
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                    value.checked_add(1)
                })
                .map_err(|_| StorageError::OffsetOverflow)?;
            let directory = parent.join(format!(
                "native-gui-csv-storage-{}-{id}",
                std::process::id()
            ));
            match create_private_directory(&directory) {
                Ok(()) => {
                    return Ok(Self(Arc::new(ScratchSpaceInner {
                        directory,
                        quota_bytes,
                        state: Mutex::new(QuotaState {
                            used_bytes: 0,
                            open_files: 0,
                            cleaned: false,
                        }),
                        next_file_id: AtomicU64::new(1),
                    })));
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    last_collision = Some(error);
                }
                Err(error) => return Err(error.into()),
            }
        }
        Err(last_collision
            .unwrap_or_else(|| {
                io::Error::new(io::ErrorKind::AlreadyExists, "scratch path collision")
            })
            .into())
    }

    pub fn quota_bytes(&self) -> u64 {
        self.0.quota_bytes
    }

    pub fn used_bytes(&self) -> Result<u64, StorageError> {
        Ok(self.lock_state()?.used_bytes)
    }

    pub fn create_file(&self) -> Result<ScratchFile, StorageError> {
        let mut state = self.lock_state()?;
        if state.cleaned {
            return Err(StorageError::ScratchClosed);
        }
        let next_open_files = state
            .open_files
            .checked_add(1)
            .ok_or(StorageError::OffsetOverflow)?;
        // `try_update`, the new name, is newer than the 1.92 MSRV.
        #[allow(deprecated)]
        let id = self
            .0
            .next_file_id
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .map_err(|_| StorageError::OffsetOverflow)?;
        let path = self.0.directory.join(format!("scratch-{id}.bin"));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        state.open_files = next_open_files;
        drop(state);
        Ok(ScratchFile {
            file: Some(file),
            path,
            space: self.0.clone(),
            accounted_bytes: 0,
            registered: true,
        })
    }

    pub fn cleanup(&self) -> Result<(), StorageError> {
        let mut state = self.lock_state()?;
        if state.open_files != 0 {
            return Err(StorageError::ScratchFilesOpen(state.open_files));
        }
        if !state.cleaned {
            match fs::remove_dir_all(&self.0.directory) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            state.used_bytes = 0;
            state.cleaned = true;
        }
        Ok(())
    }

    fn lock_state(&self) -> Result<MutexGuard<'_, QuotaState>, StorageError> {
        self.0.state.lock().map_err(|_| StorageError::LockPoisoned)
    }
}

pub struct ScratchFile {
    file: Option<File>,
    path: PathBuf,
    space: Arc<ScratchSpaceInner>,
    accounted_bytes: u64,
    registered: bool,
}

impl ScratchFile {
    pub fn len(&self) -> u64 {
        self.accounted_bytes
    }

    pub fn is_empty(&self) -> bool {
        self.accounted_bytes == 0
    }

    pub fn close(mut self) -> Result<(), StorageError> {
        self.close_inner()
    }

    pub fn append(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        let requested = u64::try_from(bytes.len()).map_err(|_| StorageError::OffsetOverflow)?;
        let next_len = self
            .accounted_bytes
            .checked_add(requested)
            .ok_or(StorageError::OffsetOverflow)?;
        let mut state = self
            .space
            .state
            .lock()
            .map_err(|_| StorageError::LockPoisoned)?;
        let next_used = state
            .used_bytes
            .checked_add(requested)
            .ok_or(StorageError::OffsetOverflow)?;
        if next_used > self.space.quota_bytes {
            return Err(StorageError::QuotaExceeded {
                limit: self.space.quota_bytes,
                used: state.used_bytes,
                requested,
            });
        }

        let file = self.file.as_mut().ok_or(StorageError::ScratchClosed)?;
        file.seek(SeekFrom::Start(self.accounted_bytes))?;
        if let Err(write_error) = file.write_all(bytes) {
            if let Err(rollback_error) = file.set_len(self.accounted_bytes) {
                return Err(StorageError::WriteRollbackFailed {
                    write: write_error,
                    rollback: rollback_error,
                });
            }
            return Err(write_error.into());
        }
        self.accounted_bytes = next_len;
        state.used_bytes = next_used;
        Ok(())
    }

    pub(super) fn read_exact_at(
        &mut self,
        offset: u64,
        output: &mut [u8],
    ) -> Result<(), StorageError> {
        let end = offset
            .checked_add(u64::try_from(output.len()).map_err(|_| StorageError::OffsetOverflow)?)
            .ok_or(StorageError::OffsetOverflow)?;
        if end > self.accounted_bytes {
            return Err(StorageError::OffsetOutOfSource {
                offset: end,
                source_len: self.accounted_bytes,
            });
        }
        let file = self.file.as_mut().ok_or(StorageError::ScratchClosed)?;
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(output)?;
        Ok(())
    }

    fn close_inner(&mut self) -> Result<(), StorageError> {
        if !self.registered {
            return Ok(());
        }
        drop(self.file.take());
        let remove_result = match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        };
        let mut state = self
            .space
            .state
            .lock()
            .map_err(|_| StorageError::LockPoisoned)?;
        state.open_files = state
            .open_files
            .checked_sub(1)
            .ok_or(StorageError::ScratchAccountingUnderflow)?;
        if remove_result.is_ok() {
            state.used_bytes = state
                .used_bytes
                .checked_sub(self.accounted_bytes)
                .ok_or(StorageError::ScratchAccountingUnderflow)?;
        }
        self.registered = false;
        remove_result.map_err(StorageError::Io)
    }
}

impl Drop for ScratchFile {
    fn drop(&mut self) {
        let _ = self.close_inner();
    }
}

pub struct DiskOffsetIndex {
    file: ScratchFile,
    source_len: u64,
    count: u64,
    last_offset: Option<SourceOffset>,
}

impl DiskOffsetIndex {
    pub fn create(space: &ScratchSpace, source_len: u64) -> Result<Self, StorageError> {
        Ok(Self {
            file: space.create_file()?,
            source_len,
            count: 0,
            last_offset: None,
        })
    }

    pub fn len(&self) -> u64 {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn disk_bytes(&self) -> Result<u64, StorageError> {
        self.count
            .checked_mul(8)
            .ok_or(StorageError::OffsetOverflow)
    }

    pub fn append(
        &mut self,
        offset: SourceOffset,
        cancellation: &CancellationToken,
    ) -> Result<RecordId, StorageError> {
        cancellation.check()?;
        if offset.0 > self.source_len {
            return Err(StorageError::OffsetOutOfSource {
                offset: offset.0,
                source_len: self.source_len,
            });
        }
        if let Some(previous) = self.last_offset {
            if offset < previous {
                return Err(StorageError::NonMonotonicOffset {
                    previous: previous.0,
                    next: offset.0,
                });
            }
        }
        let id = RecordId(self.count);
        let next_count = id.checked_next()?.0;
        self.file.append(&offset.0.to_le_bytes())?;
        self.count = next_count;
        self.last_offset = Some(offset);
        Ok(id)
    }

    pub fn get(
        &mut self,
        id: RecordId,
        cancellation: &CancellationToken,
    ) -> Result<SourceOffset, StorageError> {
        cancellation.check()?;
        if id.0 >= self.count {
            return Err(StorageError::RecordIdOutOfBounds {
                id: id.0,
                count: self.count,
            });
        }
        let mut bytes = [0_u8; 8];
        self.file
            .read_exact_at(record_index_byte_offset(id)?, &mut bytes)?;
        cancellation.check()?;
        Ok(SourceOffset(u64::from_le_bytes(bytes)))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SourceIdentity {
    len: u64,
    modified: SystemTime,
    canonical_path: PathBuf,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
}

impl SourceIdentity {
    fn capture(path: &Path, metadata: &Metadata) -> Result<Self, StorageError> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        Ok(Self {
            len: metadata.len(),
            modified: metadata.modified()?,
            canonical_path: path.to_path_buf(),
            #[cfg(unix)]
            device: metadata.dev(),
            #[cfg(unix)]
            inode: metadata.ino(),
        })
    }

    fn matches(&self, path: &Path, metadata: &Metadata) -> Result<bool, StorageError> {
        Ok(*self == Self::capture(path, metadata)?)
    }
}

pub struct SourceSnapshot {
    source_path: PathBuf,
    source_handle: File,
    identity: SourceIdentity,
    len: u64,
}

impl SourceSnapshot {
    pub fn open(source_path: &Path) -> Result<Self, StorageError> {
        let canonical_path = fs::canonicalize(source_path)?;
        let source_handle = File::open(&canonical_path)?;
        let source_metadata = source_handle.metadata()?;
        let identity = SourceIdentity::capture(&canonical_path, &source_metadata)?;
        if !identity.matches(&canonical_path, &fs::metadata(&canonical_path)?)? {
            return Err(StorageError::SourceChanged);
        }
        let len = identity.len;

        Ok(Self {
            source_path: canonical_path,
            source_handle,
            identity,
            len,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn verify_source_identity(&self) -> Result<(), StorageError> {
        let handle_metadata = self.source_handle.metadata()?;
        let path_metadata = match fs::metadata(&self.source_path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(StorageError::SourceChanged)
            }
            Err(error) => return Err(error.into()),
        };
        if !self.identity.matches(&self.source_path, &handle_metadata)?
            || !self.identity.matches(&self.source_path, &path_metadata)?
        {
            return Err(StorageError::SourceChanged);
        }
        Ok(())
    }

    fn read_exact_at(&mut self, offset: u64, output: &mut [u8]) -> Result<(), StorageError> {
        self.verify_source_identity()?;
        let end = offset
            .checked_add(u64::try_from(output.len()).map_err(|_| StorageError::OffsetOverflow)?)
            .ok_or(StorageError::OffsetOverflow)?;
        if end > self.len {
            return Err(StorageError::OffsetOutOfSource {
                offset: end,
                source_len: self.len,
            });
        }
        self.source_handle.seek(SeekFrom::Start(offset))?;
        if let Err(read_error) = self.source_handle.read_exact(output) {
            match self.verify_source_identity() {
                Err(StorageError::SourceChanged) => return Err(StorageError::SourceChanged),
                Err(identity_error) => return Err(identity_error),
                Ok(()) => {}
            }
            return Err(read_error.into());
        }
        self.verify_source_identity()
    }
}

pub struct SourceReader {
    source: SourceSnapshot,
    cache: Vec<u8>,
    cached_page: Option<(u64, usize)>,
    io_buffer_bytes: usize,
    memory_budget_bytes: usize,
}

impl SourceReader {
    pub fn new(source: SourceSnapshot, config: StorageConfig) -> Result<Self, StorageError> {
        let cache = allocate_buffer(config.cache_bytes)?;
        if cache.capacity() > config.memory_budget_bytes {
            return Err(StorageError::MemoryBudgetExceeded {
                requested: cache.capacity(),
                limit: config.memory_budget_bytes,
            });
        }
        Ok(Self {
            source,
            cache,
            cached_page: None,
            io_buffer_bytes: config.io_buffer_bytes,
            memory_budget_bytes: config.memory_budget_bytes,
        })
    }

    pub fn read_page(
        &mut self,
        page: u64,
        cancellation: &CancellationToken,
    ) -> Result<&[u8], StorageError> {
        cancellation.check()?;
        self.source.verify_source_identity()?;
        if let Some((cached_page, len)) = self.cached_page {
            if cached_page == page {
                return Ok(&self.cache[..len]);
            }
        }
        let page_size =
            u64::try_from(self.cache.len()).map_err(|_| StorageError::OffsetOverflow)?;
        let offset = page
            .checked_mul(page_size)
            .ok_or(StorageError::OffsetOverflow)?;
        if offset > self.source.len() {
            return Err(StorageError::OffsetOutOfSource {
                offset,
                source_len: self.source.len(),
            });
        }
        let remaining = self.source.len() - offset;
        let len =
            usize::try_from(remaining.min(page_size)).map_err(|_| StorageError::OffsetOverflow)?;
        let mut filled = 0;
        while filled < len {
            cancellation.check()?;
            let chunk_len = self.io_buffer_bytes.min(len - filled);
            let chunk_offset = offset
                .checked_add(u64::try_from(filled).map_err(|_| StorageError::OffsetOverflow)?)
                .ok_or(StorageError::OffsetOverflow)?;
            self.source
                .read_exact_at(chunk_offset, &mut self.cache[filled..filled + chunk_len])?;
            filled += chunk_len;
        }
        cancellation.check()?;
        self.cached_page = Some((page, len));
        Ok(&self.cache[..len])
    }

    pub fn cached_bytes(&self) -> usize {
        self.cache.capacity()
    }

    pub fn accounted_memory_bytes(&self) -> Result<usize, StorageError> {
        let accounted = self.cache.capacity();
        if accounted > self.memory_budget_bytes {
            return Err(StorageError::MemoryBudgetExceeded {
                requested: accounted,
                limit: self.memory_budget_bytes,
            });
        }
        Ok(accounted)
    }

    pub fn source_len(&self) -> u64 {
        self.source.len()
    }
}

fn allocate_buffer(bytes: usize) -> Result<Vec<u8>, StorageError> {
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(bytes)
        .map_err(|_| StorageError::AllocationFailed { requested: bytes })?;
    if buffer.capacity() > bytes {
        return Err(StorageError::MemoryBudgetExceeded {
            requested: buffer.capacity(),
            limit: bytes,
        });
    }
    buffer.resize(bytes, 0);
    Ok(buffer)
}

#[cfg(unix)]
fn create_private_directory(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;

    let mut builder = fs::DirBuilder::new();
    builder.mode(0o700).create(path)
}

#[cfg(not(unix))]
fn create_private_directory(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

#[derive(Debug)]
struct LruNode<K, V> {
    key: K,
    value: V,
    prev: Option<usize>,
    next: Option<usize>,
}

/// A strictly bounded Least-Recently-Used (LRU) cache.
///
/// Lookups, insertions, and removals run in O(1) time without unsafe code.
/// Cache eviction occurs when `len() >= capacity` upon inserting a new key.
#[derive(Debug)]
pub struct BoundedLruCache<K, V> {
    entries: HashMap<K, usize>,
    nodes: Vec<Option<LruNode<K, V>>>,
    free: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    capacity: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl<K: Eq + Hash + Clone, V> BoundedLruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            entries: HashMap::with_capacity(cap),
            nodes: Vec::with_capacity(cap),
            free: Vec::new(),
            head: None,
            tail: None,
            capacity: cap,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn set_capacity(&mut self, capacity: usize) {
        let new_cap = capacity.max(1);
        self.capacity = new_cap;
        while self.len() > self.capacity {
            self.evict_tail();
        }
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    pub fn peek(&self, key: &K) -> Option<&V> {
        let &slot = self.entries.get(key)?;
        self.nodes.get(slot)?.as_ref().map(|node| &node.value)
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        if let Some(&slot) = self.entries.get(key) {
            self.hits += 1;
            self.detach(slot);
            self.attach_head(slot);
            self.nodes[slot].as_ref().map(|node| &node.value)
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        if let Some(&slot) = self.entries.get(key) {
            self.hits += 1;
            self.detach(slot);
            self.attach_head(slot);
            self.nodes[slot].as_mut().map(|node| &mut node.value)
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&slot) = self.entries.get(&key) {
            self.detach(slot);
            self.attach_head(slot);
            if let Some(node) = self.nodes[slot].as_mut() {
                let old = std::mem::replace(&mut node.value, value);
                return Some(old);
            }
            return None;
        }

        if self.len() >= self.capacity {
            self.evict_tail();
        }

        let slot = if let Some(free_slot) = self.free.pop() {
            self.nodes[free_slot] = Some(LruNode {
                key: key.clone(),
                value,
                prev: None,
                next: None,
            });
            free_slot
        } else {
            let slot = self.nodes.len();
            self.nodes.push(Some(LruNode {
                key: key.clone(),
                value,
                prev: None,
                next: None,
            }));
            slot
        };

        self.attach_head(slot);
        self.entries.insert(key, slot);
        None
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let slot = self.entries.remove(key)?;
        self.detach(slot);
        let node = self.nodes[slot].take()?;
        self.free.push(slot);
        Some(node.value)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.nodes.clear();
        self.free.clear();
        self.head = None;
        self.tail = None;
    }

    fn detach(&mut self, slot: usize) {
        let (prev, next) = if let Some(node) = &self.nodes[slot] {
            (node.prev, node.next)
        } else {
            return;
        };

        if let Some(p) = prev {
            if let Some(prev_node) = &mut self.nodes[p] {
                prev_node.next = next;
            }
        } else {
            self.head = next;
        }

        if let Some(n) = next {
            if let Some(next_node) = &mut self.nodes[n] {
                next_node.prev = prev;
            }
        } else {
            self.tail = prev;
        }

        if let Some(node) = &mut self.nodes[slot] {
            node.prev = None;
            node.next = None;
        }
    }

    fn attach_head(&mut self, slot: usize) {
        let old_head = self.head;
        if let Some(node) = &mut self.nodes[slot] {
            node.prev = None;
            node.next = old_head;
        }

        if let Some(h) = old_head {
            if let Some(head_node) = &mut self.nodes[h] {
                head_node.prev = Some(slot);
            }
        }

        self.head = Some(slot);
        if self.tail.is_none() {
            self.tail = Some(slot);
        }
    }

    fn evict_tail(&mut self) -> Option<(K, V)> {
        let tail_slot = self.tail?;
        self.detach(tail_slot);
        let node = self.nodes[tail_slot].take()?;
        self.entries.remove(&node.key);
        self.free.push(tail_slot);
        self.evictions += 1;
        Some((node.key, node.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_cache_eviction_and_access_order() {
        let mut cache = BoundedLruCache::new(3);
        assert_eq!(cache.capacity(), 3);
        assert_eq!(cache.len(), 0);

        cache.put("a", 10);
        cache.put("b", 20);
        cache.put("c", 30);
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.evictions(), 0);

        // Access "a" to make it MRU (order now: a, c, b with b being LRU)
        assert_eq!(cache.get(&"a"), Some(&10));
        assert_eq!(cache.hits(), 1);

        // Insert "d": should evict "b"
        cache.put("d", 40);
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.evictions(), 1);
        assert_eq!(cache.get(&"b"), None);
        assert_eq!(cache.misses(), 1);

        // Order is now: d (MRU), a, c (LRU)
        // Peek does not alter LRU order
        assert_eq!(cache.peek(&"a"), Some(&10));
        assert_eq!(cache.peek(&"c"), Some(&30));
        assert_eq!(cache.peek(&"d"), Some(&40));

        // Shrink capacity to 2: should evict LRU (which is "c")
        cache.set_capacity(2);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.evictions(), 2);
        assert_eq!(cache.get(&"c"), None);
        assert_eq!(cache.get(&"a"), Some(&10));
        assert_eq!(cache.get(&"d"), Some(&40));
    }

    #[test]
    fn lru_cache_contains_mutate_remove_and_clear() {
        let mut cache = BoundedLruCache::new(2);
        assert!(cache.is_empty());
        assert!(!cache.contains_key(&"a"));

        cache.put("a", 1);
        assert!(!cache.is_empty());
        assert!(cache.contains_key(&"a"));
        assert!(!cache.contains_key(&"b"));

        // get_mut hands back a mutable reference and refreshes recency.
        if let Some(value) = cache.get_mut(&"a") {
            *value = 11;
        }
        assert_eq!(cache.peek(&"a"), Some(&11));

        // remove returns the stored value and drops the key; a second remove is None.
        assert_eq!(cache.remove(&"a"), Some(11));
        assert!(!cache.contains_key(&"a"));
        assert_eq!(cache.remove(&"a"), None);

        cache.put("b", 2);
        cache.put("c", 3);
        assert_eq!(cache.len(), 2);

        // clear empties every internal structure.
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn checked_64_bit_offset_safety_and_large_values() {
        // SourceOffset and RecordId can represent large 64-bit offsets > 4 GiB
        let large_offset = SourceOffset::new(0x2_8000_0000); // 10 GiB
        assert_eq!(large_offset.get(), 10 * 1024 * 1024 * 1024);

        let large_id = RecordId::new(1 << 32); // 4 billion records
        assert_eq!(large_id.get(), 4_294_967_296);
        assert_eq!(large_id.checked_next().unwrap().get(), 4_294_967_297);

        // Index byte offset checked multiplications
        let ok_id = RecordId::new(u64::MAX / 8);
        assert_eq!(record_index_byte_offset(ok_id).unwrap(), (u64::MAX / 8) * 8);

        let overflow_id = RecordId::new((u64::MAX / 8) + 1);
        assert!(matches!(
            record_index_byte_offset(overflow_id),
            Err(StorageError::OffsetOverflow)
        ));

        let max_id = RecordId::new(u64::MAX);
        assert!(matches!(
            record_index_byte_offset(max_id),
            Err(StorageError::OffsetOverflow)
        ));
    }
}
