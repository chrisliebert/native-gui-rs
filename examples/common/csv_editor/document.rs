//! Authoritative edits and transactional history over a disk-backed CSV source.

use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use super::parser::{
    CsvDocument, CsvRecord, FormatMetadata, HeaderMode, IndexStatus, ParseError, RecordTotal,
    WidthStats,
};
use super::storage::{CancellationToken, RecordId};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CellAddress {
    pub record_id: RecordId,
    pub column: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellEdit {
    pub address: CellAddress,
    pub value: String,
}

impl CellEdit {
    pub fn new(record_id: RecordId, column: usize, value: impl Into<String>) -> Self {
        Self {
            address: CellAddress { record_id, column },
            value: value.into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ApplyResult {
    NoChange,
    Applied {
        transaction_id: u64,
        cell_count: usize,
    },
}

#[derive(Debug)]
pub enum DocumentError {
    Parse(ParseError),
    DuplicateCell {
        record_id: u64,
        column: usize,
    },
    ColumnOutOfBounds {
        record_id: u64,
        column: usize,
        width: usize,
    },
    HistoryInvariant {
        transaction_id: u64,
        record_id: u64,
        column: usize,
    },
    TransactionIdExhausted,
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => write!(formatter, "{error}"),
            Self::DuplicateCell { record_id, column } => {
                write!(formatter, "cell ({record_id}, {column}) occurs more than once in a transaction")
            }
            Self::ColumnOutOfBounds {
                record_id,
                column,
                width,
            } => write!(
                formatter,
                "column {column} is outside record {record_id}, which has {width} cells"
            ),
            Self::HistoryInvariant {
                transaction_id,
                record_id,
                column,
            } => write!(
                formatter,
                "transaction {transaction_id} cannot be applied consistently at cell ({record_id}, {column})"
            ),
            Self::TransactionIdExhausted => {
                formatter.write_str("CSV edit transaction ID space is exhausted")
            }
        }
    }
}

impl Error for DocumentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Parse(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ParseError> for DocumentError {
    fn from(error: ParseError) -> Self {
        Self::Parse(error)
    }
}

#[derive(Clone, Debug)]
struct CellState {
    original: String,
    current: String,
}

#[derive(Clone, Debug)]
struct CellChange {
    address: CellAddress,
    before: String,
    after: String,
}

#[derive(Clone, Debug)]
struct Transaction {
    id: u64,
    changes: Vec<CellChange>,
}

/// The editing model for one captured CSV source generation.
///
/// Parsed records remain in the disk-backed source. Only cells changed by the
/// user are kept in the overlay, keyed by the parser's stable `RecordId`.
pub struct CsvEditorDocument {
    source: CsvDocument,
    cells: BTreeMap<CellAddress, CellState>,
    undo: Vec<Transaction>,
    redo: Vec<Transaction>,
    next_transaction_id: u64,
}

impl CsvEditorDocument {
    pub fn new(source: CsvDocument) -> Self {
        Self {
            source,
            cells: BTreeMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            next_transaction_id: 1,
        }
    }

    pub fn status(&self) -> &IndexStatus {
        self.source.status()
    }

    pub fn total(&self) -> RecordTotal {
        self.source.total()
    }

    pub fn header_mode(&self) -> HeaderMode {
        self.source.import().header
    }

    pub fn format(&self) -> FormatMetadata {
        self.source.format()
    }

    pub fn width_stats(&self) -> WidthStats {
        self.source.width_stats()
    }

    pub fn indexed_records(&self) -> u64 {
        self.source.indexed_records()
    }

    pub fn source_index_step(
        &mut self,
        max_records: u64,
        cancellation: &CancellationToken,
    ) -> Result<IndexStatus, DocumentError> {
        self.source
            .index_step(max_records, cancellation)
            .map_err(DocumentError::from)
    }

    pub fn is_complete(&self) -> bool {
        self.source.is_complete()
    }

    pub fn index_all(&mut self, cancellation: &CancellationToken) -> Result<(), DocumentError> {
        while !self.is_complete() {
            cancellation.check().map_err(super::parser::ParseError::from)?;
            match self.source_index_step(1024, cancellation)? {
                IndexStatus::Complete { .. } => break,
                IndexStatus::Provisional { .. } => {}
                IndexStatus::Failed { reason, .. } => {
                    return Err(DocumentError::Parse(super::parser::ParseError::Storage(
                        super::storage::StorageError::Io(std::io::Error::new(
                            std::io::ErrorKind::Other,
                            reason,
                        )),
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.cells
            .values()
            .any(|state| state.current != state.original)
    }

    pub fn mark_saved(&mut self) {
        for state in self.cells.values_mut() {
            state.original = state.current.clone();
        }
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// Reads an indexed record with the document's current edits applied.
    pub fn record(
        &mut self,
        id: RecordId,
        cancellation: &CancellationToken,
    ) -> Result<CsvRecord, DocumentError> {
        let mut record = self.source.record(id, cancellation)?;
        let first = CellAddress {
            record_id: id,
            column: 0,
        };
        let last = CellAddress {
            record_id: id,
            column: usize::MAX,
        };
        for (address, state) in self.cells.range(first..=last) {
            if let Some(cell) = record.fields.get_mut(address.column) {
                *cell = state.current.clone();
            }
        }
        Ok(record)
    }

    /// Applies all edits as one undoable transaction, or applies none if validation fails.
    ///
    /// Each target cell may occur at most once. Edits only replace existing cells;
    /// adding columns or changing ragged record widths is a separate operation.
    pub fn apply_transaction(
        &mut self,
        edits: &[CellEdit],
        cancellation: &CancellationToken,
    ) -> Result<ApplyResult, DocumentError> {
        let mut seen = BTreeSet::new();
        let mut base_records = BTreeMap::new();
        let mut staged_cells = BTreeMap::new();
        let mut changes = Vec::new();
        changes
            .try_reserve_exact(edits.len())
            .map_err(|_| ParseError::AllocationFailed {
                requested: edits
                    .len()
                    .saturating_mul(std::mem::size_of::<CellChange>()),
            })?;

        for edit in edits {
            if !seen.insert(edit.address) {
                return Err(DocumentError::DuplicateCell {
                    record_id: edit.address.record_id.get(),
                    column: edit.address.column,
                });
            }

            let state = if let Some(state) = self.cells.get(&edit.address) {
                state.clone()
            } else {
                let record = match base_records.entry(edit.address.record_id) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => {
                        let record = self.source.record(edit.address.record_id, cancellation)?;
                        entry.insert(record)
                    }
                };
                let Some(value) = record.fields.get(edit.address.column) else {
                    return Err(DocumentError::ColumnOutOfBounds {
                        record_id: edit.address.record_id.get(),
                        column: edit.address.column,
                        width: record.fields.len(),
                    });
                };
                CellState {
                    original: value.clone(),
                    current: value.clone(),
                }
            };

            if state.current != edit.value {
                changes.push(CellChange {
                    address: edit.address,
                    before: state.current,
                    after: edit.value.clone(),
                });
                staged_cells.insert(
                    edit.address,
                    CellState {
                        original: state.original,
                        current: edit.value.clone(),
                    },
                );
            }
        }

        if changes.is_empty() {
            return Ok(ApplyResult::NoChange);
        }
        let next_transaction_id = self
            .next_transaction_id
            .checked_add(1)
            .ok_or(DocumentError::TransactionIdExhausted)?;

        let cell_count = changes.len();
        let transaction_id = self.next_transaction_id;
        self.cells.extend(staged_cells);
        self.undo.push(Transaction {
            id: transaction_id,
            changes,
        });
        self.redo.clear();
        self.next_transaction_id = next_transaction_id;

        Ok(ApplyResult::Applied {
            transaction_id,
            cell_count,
        })
    }

    pub fn undo(&mut self) -> Result<Option<usize>, DocumentError> {
        let Some(transaction) = self.undo.last() else {
            return Ok(None);
        };
        for change in &transaction.changes {
            let matches = self
                .cells
                .get(&change.address)
                .is_some_and(|state| state.current == change.after);
            if !matches {
                return Err(DocumentError::HistoryInvariant {
                    transaction_id: transaction.id,
                    record_id: change.address.record_id.get(),
                    column: change.address.column,
                });
            }
        }

        let transaction = self.undo.pop().expect("transaction checked above");
        for change in &transaction.changes {
            if let Some(state) = self.cells.get_mut(&change.address) {
                state.current.clone_from(&change.before);
            }
        }
        let cell_count = transaction.changes.len();
        self.redo.push(transaction);
        Ok(Some(cell_count))
    }

    pub fn redo(&mut self) -> Result<Option<usize>, DocumentError> {
        let Some(transaction) = self.redo.last() else {
            return Ok(None);
        };
        for change in &transaction.changes {
            let matches = self
                .cells
                .get(&change.address)
                .is_some_and(|state| state.current == change.before);
            if !matches {
                return Err(DocumentError::HistoryInvariant {
                    transaction_id: transaction.id,
                    record_id: change.address.record_id.get(),
                    column: change.address.column,
                });
            }
        }

        let transaction = self.redo.pop().expect("transaction checked above");
        for change in &transaction.changes {
            if let Some(state) = self.cells.get_mut(&change.address) {
                state.current.clone_from(&change.after);
            }
        }
        let cell_count = transaction.changes.len();
        self.undo.push(transaction);
        Ok(Some(cell_count))
    }

    pub fn record_cache_stats(&self) -> (usize, u64, u64, u64) {
        self.source.record_cache_stats()
    }

    pub fn set_record_cache_capacity(&mut self, capacity: usize) {
        self.source.set_record_cache_capacity(capacity);
    }

    pub fn clear_record_cache(&mut self) {
        self.source.clear_record_cache();
    }

    pub fn close(self) {
        self.source.close();
    }
}

/// Progress reported by an incremental indexing step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndexingProgress {
    pub indexed_records: u64,
    pub scanned_bytes: u64,
    pub source_len: u64,
    pub is_complete: bool,
    pub is_provisional: bool,
}

/// A cancellable background/chunked indexing job over a CSV document.
///
/// Enables bounded chunked indexing of large files without blocking UI responsiveness
/// or allocating unbounded memory. Supports cooperative cancellation.
#[derive(Clone, Debug)]
pub struct IndexingJob {
    chunk_records: u64,
    cancellation: CancellationToken,
}

pub type ChunkedIndexer = IndexingJob;

impl IndexingJob {
    pub const DEFAULT_CHUNK_RECORDS: u64 = 1024;

    pub fn new(chunk_records: u64) -> Self {
        Self {
            chunk_records: chunk_records.max(1),
            cancellation: CancellationToken::new(),
        }
    }

    pub fn with_cancellation(chunk_records: u64, cancellation: CancellationToken) -> Self {
        Self {
            chunk_records: chunk_records.max(1),
            cancellation,
        }
    }

    pub fn chunk_records(&self) -> u64 {
        self.chunk_records
    }

    pub fn cancellation(&self) -> &CancellationToken {
        &self.cancellation
    }

    pub fn cancel(&self) {
        self.cancellation.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancellation.is_cancelled()
    }

    /// Advances indexing by up to `chunk_records`.
    pub fn step(
        &self,
        document: &mut CsvEditorDocument,
    ) -> Result<IndexingProgress, DocumentError> {
        self.cancellation
            .check()
            .map_err(super::parser::ParseError::from)?;
        let status = document.source_index_step(self.chunk_records, &self.cancellation)?;
        let source_len = document.format().source_len;
        match status {
            IndexStatus::Complete { total } => Ok(IndexingProgress {
                indexed_records: total,
                scanned_bytes: source_len,
                source_len,
                is_complete: true,
                is_provisional: false,
            }),
            IndexStatus::Provisional {
                indexed,
                scanned_bytes,
            } => Ok(IndexingProgress {
                indexed_records: indexed,
                scanned_bytes,
                source_len,
                is_complete: false,
                is_provisional: true,
            }),
            IndexStatus::Failed { reason, .. } => {
                Err(DocumentError::Parse(super::parser::ParseError::IndexFailed(
                    reason,
                )))
            }
        }
    }

    /// Indexes all remaining records in bounded batches until complete or cancelled.
    pub fn run_to_completion(
        &self,
        document: &mut CsvEditorDocument,
    ) -> Result<IndexingProgress, DocumentError> {
        loop {
            let progress = self.step(document)?;
            if progress.is_complete {
                return Ok(progress);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_editor::parser::{
        ConfirmedImport, CsvSource, Dialect, HeaderMode, ParserLimits,
    };
    use crate::csv_editor::storage::{ScratchSpace, StorageConfig};
    use std::fs::{self, File};
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(100);

    fn create_test_doc(content: &str) -> (CsvEditorDocument, ScratchSpace, std::path::PathBuf) {
        let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("nrg-test-doc-{}-{id}.csv", std::process::id()));
        let mut file = File::create(&path).expect("create test file");
        file.write_all(content.as_bytes()).expect("write content");
        drop(file);

        let config = StorageConfig::new(4096, 64 * 1024, 256 * 1024, 64 * 1024 * 1024).unwrap();
        let limits = ParserLimits {
            max_field_bytes: 64 * 1024,
            max_record_bytes: 64 * 1024,
            max_columns: 128,
            sniff_bytes: 1024,
            sniff_records: 16,
            preview_records: 16,
            preview_bytes: 32 * 1024,
        };
        let cancellation = CancellationToken::new();
        let source = CsvSource::open(&path, config, limits, &cancellation).unwrap();
        let scratch = ScratchSpace::create(&std::env::temp_dir(), 64 * 1024 * 1024).unwrap();
        let import = ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present).unwrap();
        let parsed = source.into_document(import, &scratch).unwrap();
        (CsvEditorDocument::new(parsed), scratch, path)
    }

    #[test]
    fn chunked_indexing_and_cancellation() {
        let mut csv = String::from("id,name,value\n");
        for i in 1..=60 {
            csv.push_str(&format!("{i},item-{i},{}\n", i * 10));
        }
        let (mut doc, scratch, path) = create_test_doc(&csv);

        // Create an IndexingJob with chunk size 20
        let job = IndexingJob::new(20);
        assert_eq!(job.chunk_records(), 20);
        assert!(!job.is_cancelled());

        // Step 1: indexes header + 19 data records = 20 records
        let p1 = job.step(&mut doc).expect("step 1");
        assert_eq!(p1.indexed_records, 20);
        assert!(!p1.is_complete);
        assert!(p1.is_provisional);
        assert_eq!(doc.indexed_records(), 20);

        // Step 2: indexes another 20 records = 40 records
        let p2 = job.step(&mut doc).expect("step 2");
        assert_eq!(p2.indexed_records, 40);
        assert!(!p2.is_complete);

        // Cancel the job
        job.cancel();
        assert!(job.is_cancelled());

        // Next step fails immediately with Cancelled error
        let err = job.step(&mut doc);
        assert!(err.is_err());

        // Existing indexed records remain valid and readable after cancellation
        let r5 = doc.record(RecordId::new(5), &CancellationToken::new()).unwrap();
        assert_eq!(r5.fields[1], "item-5");

        // Resume indexing with a new uncancelled job
        let resume_job = IndexingJob::new(25);
        let p_final = resume_job.run_to_completion(&mut doc).expect("complete indexing");
        assert!(p_final.is_complete);
        assert_eq!(p_final.indexed_records, 61); // 1 header + 60 rows
        assert_eq!(doc.indexed_records(), 61);

        doc.close();
        let _ = scratch.cleanup();
        let _ = fs::remove_file(path);
    }

    #[test]
    fn bounded_record_cache_eviction_in_document() {
        let mut csv = String::from("colA,colB\n");
        for i in 1..=10 {
            csv.push_str(&format!("val-{i},num-{i}\n"));
        }
        let (mut doc, scratch, path) = create_test_doc(&csv);
        let cancel = CancellationToken::new();
        doc.index_all(&cancel).expect("index all");

        // Set small record cache capacity of 3
        doc.set_record_cache_capacity(3);
        let (len, hits, misses, evictions) = doc.record_cache_stats();
        assert_eq!(len, 0);
        assert_eq!(hits, 0);
        assert_eq!(misses, 0);
        assert_eq!(evictions, 0);

        // Read records 1, 2, 3 -> all misses, cached
        let _ = doc.record(RecordId::new(1), &cancel).unwrap();
        let _ = doc.record(RecordId::new(2), &cancel).unwrap();
        let _ = doc.record(RecordId::new(3), &cancel).unwrap();
        let (len, hits, misses, evictions) = doc.record_cache_stats();
        assert_eq!(len, 3);
        assert_eq!(hits, 0);
        assert_eq!(misses, 3);
        assert_eq!(evictions, 0);

        // Read record 1 again -> HIT!
        let r1 = doc.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.fields[0], "val-1");
        let (_, hits, _, evictions) = doc.record_cache_stats();
        assert_eq!(hits, 1);
        assert_eq!(evictions, 0);

        // Read record 4 -> capacity 3 exceeded, evicts LRU (record 2, since record 1 was accessed!)
        let _ = doc.record(RecordId::new(4), &cancel).unwrap();
        let (len, hits, misses, evictions) = doc.record_cache_stats();
        assert_eq!(len, 3);
        assert_eq!(hits, 1);
        assert_eq!(misses, 4);
        assert_eq!(evictions, 1);

        // Record 1 should still be cached (hit), record 2 was evicted (miss)
        let _ = doc.record(RecordId::new(1), &cancel).unwrap();
        let (_, hits, _, _) = doc.record_cache_stats();
        assert_eq!(hits, 2);

        doc.close();
        let _ = scratch.cleanup();
        let _ = fs::remove_file(path);
    }
}

