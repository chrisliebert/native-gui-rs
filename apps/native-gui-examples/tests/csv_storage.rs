#[path = "../examples/common/csv_editor/storage.rs"]
mod storage;

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use storage::{
    record_index_byte_offset, CancellationToken, DiskOffsetIndex, RecordId, ScratchSpace,
    SourceOffset, SourceReader, SourceSnapshot, StorageConfig, StorageError,
};

static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(1);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-csv-storage-test-{}-{id}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write_file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        let mut file = File::create(&path).expect("create test source");
        file.write_all(bytes).expect("write test source");
        path
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn config(io_buffer_bytes: usize, cache_bytes: usize, quota: u64) -> StorageConfig {
    StorageConfig::new(
        io_buffer_bytes,
        cache_bytes,
        io_buffer_bytes + cache_bytes,
        quota,
    )
    .expect("valid storage limits")
}

#[test]
fn config_enforces_nonzero_buffers_and_a_bounded_budget() {
    let invalid_io = StorageConfig::new(0, 1, 1, 1);
    let invalid_cache = StorageConfig::new(1, 0, 1, 1);
    let over_budget = StorageConfig::new(4, 5, 8, 1);

    assert!(matches!(
        invalid_io,
        Err(StorageError::InvalidLimit("I/O buffer size"))
    ));
    assert!(matches!(
        invalid_cache,
        Err(StorageError::InvalidLimit("page cache size"))
    ));
    assert!(matches!(
        over_budget,
        Err(StorageError::MemoryBudgetExceeded {
            requested: 9,
            limit: 8
        })
    ));
    let limits = config(4, 5, 1);
    assert_eq!(limits.bounded_buffer_bytes(), 9);
    assert_eq!(limits.memory_budget_bytes(), 9);
    assert_eq!(limits.io_buffer_bytes(), 4);
    assert_eq!(limits.cache_bytes(), 5);
}

#[test]
fn checked_record_ids_and_disk_offsets_reject_u64_overflow() {
    assert!(matches!(
        RecordId::new(u64::MAX).checked_next(),
        Err(StorageError::RecordIdOverflow)
    ));
    assert!(matches!(
        record_index_byte_offset(RecordId::new(u64::MAX)),
        Err(StorageError::OffsetOverflow)
    ));
    assert_eq!(
        record_index_byte_offset(RecordId::new(u64::MAX / 8)).expect("last representable slot"),
        (u64::MAX / 8) * 8
    );
    assert_eq!(RecordId::new(42).get(), 42);
}

#[test]
fn record_offsets_are_stored_on_disk_with_checked_lookup() {
    let directory = TestDirectory::new();
    let space = ScratchSpace::create(directory.path(), 128).expect("create scratch space");
    assert_eq!(space.quota_bytes(), 128);
    let mut index = DiskOffsetIndex::create(&space, 32).expect("create disk index");
    let cancellation = CancellationToken::new();

    assert_eq!(
        index
            .append(SourceOffset::new(0), &cancellation)
            .expect("append first offset"),
        RecordId::new(0)
    );
    assert_eq!(
        index
            .append(SourceOffset::new(17), &cancellation)
            .expect("append second offset"),
        RecordId::new(1)
    );
    assert_eq!(index.len(), 2);
    assert_eq!(index.disk_bytes().expect("index size"), 16);
    assert_eq!(space.used_bytes().expect("quota usage"), 16);
    assert_eq!(
        index
            .get(RecordId::new(0), &cancellation)
            .expect("first offset")
            .get(),
        0
    );
    assert_eq!(
        index
            .get(RecordId::new(1), &cancellation)
            .expect("second offset")
            .get(),
        17
    );
    assert!(matches!(
        index.get(RecordId::new(2), &cancellation),
        Err(StorageError::RecordIdOutOfBounds { id: 2, count: 2 })
    ));
    assert!(matches!(
        index.append(SourceOffset::new(16), &cancellation),
        Err(StorageError::NonMonotonicOffset {
            previous: 17,
            next: 16
        })
    ));
    assert!(matches!(
        index.append(SourceOffset::new(33), &cancellation),
        Err(StorageError::OffsetOutOfSource {
            offset: 33,
            source_len: 32
        })
    ));

    drop(index);
    assert_eq!(space.used_bytes().expect("released quota"), 0);
    space.cleanup().expect("explicit cleanup");
    assert_eq!(
        fs::read_dir(directory.path())
            .expect("read test directory")
            .count(),
        0
    );
}

#[test]
fn scratch_file_close_releases_quota_and_cleanup_is_explicit() {
    let directory = TestDirectory::new();
    let space = ScratchSpace::create(directory.path(), 8).expect("create scratch space");
    let mut file = space.create_file().expect("create scratch file");
    assert!(file.is_empty());
    file.append(b"12345678").expect("append within quota");
    assert_eq!(file.len(), 8);
    assert_eq!(space.used_bytes().expect("quota usage"), 8);
    file.close().expect("close and remove owned file");
    assert_eq!(space.used_bytes().expect("released quota"), 0);
    space.cleanup().expect("remove owned directory");
}

#[test]
fn quota_failure_is_explicit_and_does_not_publish_a_partial_index_entry() {
    let directory = TestDirectory::new();
    let limits = config(4, 4, 15);
    let space = ScratchSpace::create(directory.path(), limits.scratch_quota_bytes())
        .expect("create scratch space");
    let mut occupied = space.create_file().expect("create quota occupant");
    occupied.append(b"12345678").expect("fill most of quota");
    let mut index = DiskOffsetIndex::create(&space, 8).expect("create index");

    assert!(matches!(
        index.append(SourceOffset::new(0), &CancellationToken::new()),
        Err(StorageError::QuotaExceeded {
            limit: 15,
            used: 8,
            requested: 8
        })
    ));
    assert_eq!(index.len(), 0);
    assert_eq!(index.disk_bytes().expect("empty index size"), 0);
    assert_eq!(space.used_bytes().expect("quota occupant usage"), 8);

    drop(index);
    drop(occupied);
    assert_eq!(space.used_bytes().expect("released quota"), 0);
    space.cleanup().expect("cleanup after quota failure");
}

#[test]
fn source_pages_use_a_single_bounded_cache_and_detect_source_changes() {
    let directory = TestDirectory::new();
    let source_path = directory.write_file("source.csv", b"abcdefghij");
    let limits = config(3, 4, 64);
    let space = ScratchSpace::create(directory.path(), limits.scratch_quota_bytes())
        .expect("create scratch space");
    let source = SourceSnapshot::open(&source_path).expect("open source generation");
    assert!(!source.is_empty());
    let mut reader = SourceReader::new(source, limits).expect("create bounded reader");

    let cancellation = CancellationToken::new();
    assert_eq!(reader.source_len(), 10);
    assert_eq!(
        reader.read_page(0, &cancellation).expect("first page"),
        b"abcd"
    );
    assert_eq!(
        reader.read_page(1, &cancellation).expect("second page"),
        b"efgh"
    );
    assert_eq!(
        reader
            .read_page(2, &cancellation)
            .expect("last partial page"),
        b"ij"
    );
    assert_eq!(reader.cached_bytes(), 4);
    assert!(reader.accounted_memory_bytes().expect("memory accounting") <= 7);
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(
        reader.read_page(2, &cancelled),
        Err(StorageError::Cancelled)
    ));
    assert!(matches!(
        reader.read_page(3, &cancellation),
        Err(StorageError::OffsetOutOfSource {
            offset: 12,
            source_len: 10
        })
    ));

    fs::OpenOptions::new()
        .append(true)
        .open(&source_path)
        .expect("open source for mutation")
        .write_all(b"k")
        .expect("mutate source after snapshot");
    assert!(matches!(
        reader.read_page(0, &cancellation),
        Err(StorageError::SourceChanged)
    ));

    drop(reader);
    assert_eq!(space.used_bytes().expect("snapshot released"), 0);
    space.cleanup().expect("cleanup after source change");
}

#[test]
fn cancellation_and_explicit_cleanup_leave_no_owned_scratch_files() {
    let directory = TestDirectory::new();
    let source_path = directory.write_file("source.csv", b"small source");
    let limits = config(4, 4, 64);
    let space = ScratchSpace::create(directory.path(), limits.scratch_quota_bytes())
        .expect("create scratch space");

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let source = SourceSnapshot::open(&source_path).expect("open source");
    let mut reader = SourceReader::new(source, limits).expect("create reader");
    assert!(matches!(
        reader.read_page(0, &cancelled),
        Err(StorageError::Cancelled)
    ));

    let index = DiskOffsetIndex::create(&space, 12).expect("create scratch index");
    assert!(matches!(
        space.cleanup(),
        Err(StorageError::ScratchFilesOpen(1))
    ));
    drop(index);
    drop(reader);
    assert_eq!(space.used_bytes().expect("all bytes released"), 0);
    space.cleanup().expect("explicit scratch cleanup");
    let entries = fs::read_dir(directory.path())
        .expect("read test directory")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect test entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].file_name(), "source.csv");
}

#[test]
fn cancelled_index_append_does_not_advance_the_index() {
    let directory = TestDirectory::new();
    let space = ScratchSpace::create(directory.path(), 64).expect("create scratch space");
    let mut index = DiskOffsetIndex::create(&space, 8).expect("create index");
    let cancellation = CancellationToken::new();
    cancellation.cancel();

    assert!(matches!(
        index.append(SourceOffset::new(0), &cancellation),
        Err(StorageError::Cancelled)
    ));
    assert!(index.is_empty());
    assert_eq!(space.used_bytes().expect("no index bytes"), 0);
    drop(index);
    space.cleanup().expect("cleanup cancelled index");
}
