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

    pub fn close(self) {
        self.source.close();
    }
}
