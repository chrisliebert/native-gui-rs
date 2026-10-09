//! Incremental, disk-backed row filtering, sorting, validation, and explicit visible-row export.

use std::error::Error;
use std::fmt;
use std::io::{self, Write};

use csv::{Terminator, WriterBuilder};

use super::document::{CsvEditorDocument, DocumentError};
use super::parser::{FormatMetadata, HeaderMode, NewlineStyle, RecordTotal};
use super::storage::{CancellationToken, RecordId, ScratchFile, ScratchSpace, StorageError};

pub const MAX_QUERY_STEP_RECORDS: u64 = 256;
pub const MAX_SORT_CHUNK_RECORDS: usize = 256;
pub const MAX_VALIDATION_STEP_RECORDS: u64 = 128;
pub const MAX_QUERY_TERM_BYTES: usize = 1 << 20;

#[derive(Debug)]
pub enum QueryError {
    Document(DocumentError),
    Storage(StorageError),
    Csv(csv::Error),
    Io(io::Error),
    DocumentIncomplete,
    InvalidColumn(usize),
    ProjectionIncomplete,
    QueryTermTooLong { bytes: usize, limit: usize },
}

impl fmt::Display for QueryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(error) => write!(formatter, "{error}"),
            Self::Storage(error) => write!(formatter, "{error}"),
            Self::Csv(error) => write!(formatter, "{error}"),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::DocumentIncomplete => {
                formatter.write_str("CSV indexing must finish before running a full-file query")
            }
            Self::InvalidColumn(column) => write!(formatter, "column {column} does not exist"),
            Self::ProjectionIncomplete => {
                formatter.write_str("the query is incomplete; partial results cannot be used")
            }
            Self::QueryTermTooLong { bytes, limit } => {
                write!(
                    formatter,
                    "query term is {bytes} bytes; the limit is {limit}"
                )
            }
        }
    }
}

impl Error for QueryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Document(error) => Some(error),
            Self::Storage(error) => Some(error),
            Self::Csv(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::DocumentIncomplete
            | Self::InvalidColumn(_)
            | Self::ProjectionIncomplete
            | Self::QueryTermTooLong { .. } => None,
        }
    }
}

impl From<DocumentError> for QueryError {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}

impl From<StorageError> for QueryError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<csv::Error> for QueryError {
    fn from(error: csv::Error) -> Self {
        Self::Csv(error)
    }
}

impl From<io::Error> for QueryError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub struct DiskRecordProjection {
    file: ScratchFile,
    count: u64,
}

impl DiskRecordProjection {
    pub fn new(scratch: &ScratchSpace) -> Result<Self, QueryError> {
        Ok(Self {
            file: scratch.create_file()?,
            count: 0,
        })
    }

    pub fn push(&mut self, id: RecordId) -> Result<(), QueryError> {
        self.file.append(&id.get().to_le_bytes())?;
        self.count = self
            .count
            .checked_add(1)
            .ok_or(StorageError::OffsetOverflow)?;
        Ok(())
    }

    pub fn len(&self) -> u64 {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn get(
        &mut self,
        index: u64,
        cancellation: &CancellationToken,
    ) -> Result<RecordId, QueryError> {
        cancellation.check()?;
        if index >= self.count {
            return Err(StorageError::RecordIdOutOfBounds {
                id: index,
                count: self.count,
            }
            .into());
        }
        let offset = index.checked_mul(8).ok_or(StorageError::OffsetOverflow)?;
        let mut bytes = [0; 8];
        self.file.read_exact_at(offset, &mut bytes)?;
        cancellation.check()?;
        Ok(RecordId::new(u64::from_le_bytes(bytes)))
    }
}

pub fn project_all_data(
    document: &CsvEditorDocument,
    scratch: &ScratchSpace,
) -> Result<DiskRecordProjection, QueryError> {
    if !document.is_complete() {
        return Err(QueryError::DocumentIncomplete);
    }
    let total = match document.total() {
        RecordTotal::Exact(total) => total,
        RecordTotal::Unknown | RecordTotal::Provisional(_) => {
            return Err(QueryError::DocumentIncomplete);
        }
    };
    let data_start = header_record_count(document.header_mode());
    let mut projection = DiskRecordProjection::new(scratch)?;
    for id in data_start..total {
        projection.push(RecordId::new(id))?;
    }
    Ok(projection)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiteralFilter {
    pub needle: String,
    pub column: Option<usize>,
    pub case_sensitive: bool,
}

impl LiteralFilter {
    pub fn all_columns(needle: impl Into<String>, case_sensitive: bool) -> Self {
        Self {
            needle: needle.into(),
            column: None,
            case_sensitive,
        }
    }

    pub fn column(column: usize, needle: impl Into<String>, case_sensitive: bool) -> Self {
        Self {
            needle: needle.into(),
            column: Some(column),
            case_sensitive,
        }
    }

    fn matches(&self, needle: &str, fields: &[String]) -> bool {
        if needle.is_empty() {
            return true;
        }
        fields.iter().enumerate().any(|(column, field)| {
            if self.column.is_some_and(|selected| selected != column) {
                return false;
            }
            if self.case_sensitive {
                field.contains(needle)
            } else {
                field.to_lowercase().contains(needle)
            }
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueryProgress {
    pub scanned: u64,
    pub total: u64,
    pub matches: u64,
    pub complete: bool,
}

pub struct LiteralQueryJob {
    filter: LiteralFilter,
    normalized_needle: String,
    next_record: u64,
    total_records: u64,
    projection: DiskRecordProjection,
    complete: bool,
}

impl LiteralQueryJob {
    pub fn new(
        document: &CsvEditorDocument,
        scratch: &ScratchSpace,
        filter: LiteralFilter,
    ) -> Result<Self, QueryError> {
        if !document.is_complete() {
            return Err(QueryError::DocumentIncomplete);
        }
        if filter.needle.len() > MAX_QUERY_TERM_BYTES {
            return Err(QueryError::QueryTermTooLong {
                bytes: filter.needle.len(),
                limit: MAX_QUERY_TERM_BYTES,
            });
        }
        if let Some(column) = filter.column {
            let width = document.width_stats().max;
            if column >= width {
                return Err(QueryError::InvalidColumn(column));
            }
        }
        let total_records = match document.total() {
            RecordTotal::Exact(total) => total,
            RecordTotal::Unknown | RecordTotal::Provisional(_) => {
                return Err(QueryError::DocumentIncomplete);
            }
        };
        let data_start = header_record_count(document.header_mode());
        let normalized_needle = if filter.case_sensitive {
            filter.needle.clone()
        } else {
            filter.needle.to_lowercase()
        };
        Ok(Self {
            filter,
            normalized_needle,
            next_record: data_start,
            total_records,
            projection: DiskRecordProjection::new(scratch)?,
            complete: total_records <= data_start,
        })
    }

    pub fn step(
        &mut self,
        document: &mut CsvEditorDocument,
        max_records: u64,
        cancellation: &CancellationToken,
    ) -> Result<QueryProgress, QueryError> {
        if !document.is_complete() {
            return Err(QueryError::DocumentIncomplete);
        }
        let end = self
            .next_record
            .saturating_add(max_records.min(MAX_QUERY_STEP_RECORDS))
            .min(self.total_records);
        while self.next_record < end {
            cancellation.check()?;
            let id = RecordId::new(self.next_record);
            let record = document.record(id, cancellation)?;
            if self.filter.matches(&self.normalized_needle, &record.fields) {
                self.projection.push(id)?;
            }
            self.next_record += 1;
        }
        self.complete = self.next_record >= self.total_records;
        cancellation.check()?;
        Ok(QueryProgress {
            scanned: self
                .next_record
                .saturating_sub(header_record_count(document.header_mode())),
            total: self
                .total_records
                .saturating_sub(header_record_count(document.header_mode())),
            matches: self.projection.len(),
            complete: self.complete,
        })
    }

    pub fn projection(&mut self) -> Result<&mut DiskRecordProjection, QueryError> {
        if self.complete {
            Ok(&mut self.projection)
        } else {
            Err(QueryError::ProjectionIncomplete)
        }
    }

    pub fn into_projection(self) -> Result<DiskRecordProjection, QueryError> {
        if self.complete {
            Ok(self.projection)
        } else {
            Err(QueryError::ProjectionIncomplete)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColumnSortType {
    Auto,
    Text,
    Number,
}

#[derive(Debug, PartialEq)]
enum CellCategory<'a> {
    Number(f64, &'a str),
    Text(&'a str),
    Blank,
}

fn categorize_cell(s: &str) -> CellCategory<'_> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        CellCategory::Blank
    } else if let Ok(n) = trimmed.parse::<f64>() {
        if n.is_finite() {
            CellCategory::Number(n, s)
        } else {
            CellCategory::Text(s)
        }
    } else {
        CellCategory::Text(s)
    }
}

/// Compares two cell values based on column sort type and direction.
///
/// For `ColumnSortType::Text`, compares raw UTF-8 strings lexicographically.
/// For `ColumnSortType::Number` and `ColumnSortType::Auto`, compares values using
/// semantic numeric ordering with a deterministic cross-type tiebreak.
pub fn compare_cells(
    a: &str,
    b: &str,
    sort_type: ColumnSortType,
    direction: SortDirection,
) -> std::cmp::Ordering {
    match sort_type {
        ColumnSortType::Text => match direction {
            SortDirection::Ascending => a.cmp(b),
            SortDirection::Descending => b.cmp(a),
        },
        ColumnSortType::Number | ColumnSortType::Auto => compare_numeric_cells(a, b, direction),
    }
}

/// Compares two cell values in a numeric column with a deterministic cross-type tiebreak:
///
/// 1. **Blank / empty cells**: Always sort to the end (bottom) in both ascending and
///    descending order (`Ordering::Greater`), matching standard spreadsheet behavior.
/// 2. **Numeric cells**: Parsed as finite `f64`. Compared by float value (`partial_cmp`),
///    reversing on `SortDirection::Descending`. If two numeric values are equal (e.g. "1" vs "1.0"),
///    the tie is broken deterministically by their raw UTF-8 strings.
/// 3. **Numeric vs Text**: Numeric values always precede non-numeric text values in
///    the sort order (`Ordering::Less` for Number vs Text).
/// 4. **Text cells**: Compared lexicographically, reversing on `SortDirection::Descending`.
/// 5. **Record identity**: Identical cell values preserve their original document order
///    via `RecordId` tiebreak in `SortJob`.
fn compare_numeric_cells(a: &str, b: &str, direction: SortDirection) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let cat_a = categorize_cell(a);
    let cat_b = categorize_cell(b);

    match (cat_a, cat_b) {
        (CellCategory::Blank, CellCategory::Blank) => Ordering::Equal,
        (CellCategory::Blank, _) => Ordering::Greater,
        (_, CellCategory::Blank) => Ordering::Less,
        (CellCategory::Number(na, sa), CellCategory::Number(nb, sb)) => match direction {
            SortDirection::Ascending => na
                .partial_cmp(&nb)
                .unwrap_or(Ordering::Equal)
                .then_with(|| sa.cmp(sb)),
            SortDirection::Descending => nb
                .partial_cmp(&na)
                .unwrap_or(Ordering::Equal)
                .then_with(|| sb.cmp(sa)),
        },
        (CellCategory::Text(ta), CellCategory::Text(tb)) => match direction {
            SortDirection::Ascending => ta.cmp(tb),
            SortDirection::Descending => tb.cmp(ta),
        },
        (CellCategory::Number(..), CellCategory::Text(..)) => Ordering::Less,
        (CellCategory::Text(..), CellCategory::Number(..)) => Ordering::Greater,
    }
}

/// Infers the sort type for a column using majority-type inference:
///
/// Samples up to `sample_records` non-header records. Counts non-blank numeric
/// cells (parsing as finite `f64`) vs non-numeric text cells. If at least one
/// numeric cell is found and numeric cells are >= text cells, infers `ColumnSortType::Number`;
/// otherwise defaults to `ColumnSortType::Text`.
pub fn infer_column_sort_type(
    document: &mut CsvEditorDocument,
    column: usize,
    sample_records: u64,
    cancellation: &CancellationToken,
) -> Result<ColumnSortType, QueryError> {
    if !document.is_complete() {
        return Err(QueryError::DocumentIncomplete);
    }
    if column >= document.width_stats().max {
        return Err(QueryError::InvalidColumn(column));
    }
    let total = match document.total() {
        RecordTotal::Exact(total) => total,
        RecordTotal::Unknown | RecordTotal::Provisional(_) => {
            return Err(QueryError::DocumentIncomplete);
        }
    };
    let data_start = header_record_count(document.header_mode());
    let end = (data_start + sample_records).min(total);
    let mut num_count = 0usize;
    let mut text_count = 0usize;
    for idx in data_start..end {
        cancellation.check()?;
        let rec = document.record(RecordId::new(idx), cancellation)?;
        let val = rec.cell(column).unwrap_or("");
        match categorize_cell(val) {
            CellCategory::Number(..) => num_count += 1,
            CellCategory::Text(..) => text_count += 1,
            CellCategory::Blank => {}
        }
    }
    if num_count > 0 && num_count >= text_count {
        Ok(ColumnSortType::Number)
    } else {
        Ok(ColumnSortType::Text)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SortProgress {
    pub processed: u64,
    pub total: u64,
    pub complete: bool,
}

struct ActiveMergeJob {
    run_a: DiskRecordProjection,
    run_b: DiskRecordProjection,
    idx_a: u64,
    idx_b: u64,
    target: DiskRecordProjection,
}

pub struct SortJob<'a> {
    scratch: &'a ScratchSpace,
    column: usize,
    direction: SortDirection,
    sort_type: ColumnSortType,
    data_start: u64,
    total_records: u64,
    next_input_index: u64,
    input_projection: Option<DiskRecordProjection>,
    runs: Vec<DiskRecordProjection>,
    active_merge: Option<ActiveMergeJob>,
    output: Option<DiskRecordProjection>,
    complete: bool,
}

impl<'a> SortJob<'a> {
    pub fn new(
        document: &CsvEditorDocument,
        scratch: &'a ScratchSpace,
        column: usize,
        direction: SortDirection,
    ) -> Result<Self, QueryError> {
        Self::new_typed(document, scratch, column, direction, ColumnSortType::Auto)
    }

    pub fn new_typed(
        document: &CsvEditorDocument,
        scratch: &'a ScratchSpace,
        column: usize,
        direction: SortDirection,
        sort_type: ColumnSortType,
    ) -> Result<Self, QueryError> {
        if !document.is_complete() {
            return Err(QueryError::DocumentIncomplete);
        }
        if column >= document.width_stats().max {
            return Err(QueryError::InvalidColumn(column));
        }
        let total = match document.total() {
            RecordTotal::Exact(total) => total,
            RecordTotal::Unknown | RecordTotal::Provisional(_) => {
                return Err(QueryError::DocumentIncomplete);
            }
        };
        let data_start = header_record_count(document.header_mode());
        let total_records = total.saturating_sub(data_start);
        Ok(Self {
            scratch,
            column,
            direction,
            sort_type,
            data_start,
            total_records,
            next_input_index: 0,
            input_projection: None,
            runs: Vec::new(),
            active_merge: None,
            output: None,
            complete: total_records == 0,
        })
    }

    pub fn new_with_projection(
        document: &CsvEditorDocument,
        scratch: &'a ScratchSpace,
        input_projection: DiskRecordProjection,
        column: usize,
        direction: SortDirection,
    ) -> Result<Self, QueryError> {
        Self::new_with_projection_typed(
            document,
            scratch,
            input_projection,
            column,
            direction,
            ColumnSortType::Auto,
        )
    }

    pub fn new_with_projection_typed(
        document: &CsvEditorDocument,
        scratch: &'a ScratchSpace,
        input_projection: DiskRecordProjection,
        column: usize,
        direction: SortDirection,
        sort_type: ColumnSortType,
    ) -> Result<Self, QueryError> {
        if !document.is_complete() {
            return Err(QueryError::DocumentIncomplete);
        }
        if column >= document.width_stats().max {
            return Err(QueryError::InvalidColumn(column));
        }
        let total_records = input_projection.len();
        Ok(Self {
            scratch,
            column,
            direction,
            sort_type,
            data_start: 0,
            total_records,
            next_input_index: 0,
            input_projection: Some(input_projection),
            runs: Vec::new(),
            active_merge: None,
            output: None,
            complete: total_records == 0,
        })
    }

    pub fn with_sort_type(mut self, sort_type: ColumnSortType) -> Self {
        self.sort_type = sort_type;
        self
    }

    pub fn sort_type(&self) -> ColumnSortType {
        self.sort_type
    }

    pub fn step(
        &mut self,
        document: &mut CsvEditorDocument,
        max_records: u64,
        cancellation: &CancellationToken,
    ) -> Result<SortProgress, QueryError> {
        if self.complete {
            return Ok(SortProgress {
                processed: self.total_records,
                total: self.total_records,
                complete: true,
            });
        }
        if !document.is_complete() {
            return Err(QueryError::DocumentIncomplete);
        }

        // Phase 1: Generate sorted runs
        if self.next_input_index < self.total_records {
            let chunk_limit = (max_records as usize).clamp(1, MAX_SORT_CHUNK_RECORDS);
            let end = (self.next_input_index + chunk_limit as u64).min(self.total_records);
            let mut chunk: Vec<(String, RecordId)> =
                Vec::with_capacity((end - self.next_input_index) as usize);

            while self.next_input_index < end {
                cancellation.check()?;
                let id = if let Some(ref mut input) = self.input_projection {
                    input.get(self.next_input_index, cancellation)?
                } else {
                    RecordId::new(self.data_start + self.next_input_index)
                };
                let rec = document.record(id, cancellation)?;
                let val = rec.cell(self.column).unwrap_or("").to_owned();
                chunk.push((val, id));
                self.next_input_index += 1;
            }

            if self.sort_type == ColumnSortType::Auto {
                let mut num_count = 0usize;
                let mut text_count = 0usize;
                for (val, _) in &chunk {
                    match categorize_cell(val) {
                        CellCategory::Number(..) => num_count += 1,
                        CellCategory::Text(..) => text_count += 1,
                        CellCategory::Blank => {}
                    }
                }
                if num_count > 0 && num_count >= text_count {
                    self.sort_type = ColumnSortType::Number;
                } else {
                    self.sort_type = ColumnSortType::Text;
                }
            }

            let direction = self.direction;
            let sort_type = self.sort_type;
            chunk.sort_by(|(val_a, id_a), (val_b, id_b)| {
                let cmp = compare_cells(val_a, val_b, sort_type, direction);
                if cmp == std::cmp::Ordering::Equal {
                    id_a.get().cmp(&id_b.get())
                } else {
                    cmp
                }
            });

            let mut run_proj = DiskRecordProjection::new(self.scratch)?;
            for (_val, id) in chunk {
                run_proj.push(id)?;
            }
            self.runs.push(run_proj);

            if self.next_input_index >= self.total_records && self.runs.len() <= 1 {
                self.output = self.runs.pop();
                if self.output.is_none() {
                    self.output = Some(DiskRecordProjection::new(self.scratch)?);
                }
                self.complete = true;
            }

            return Ok(SortProgress {
                processed: self.next_input_index,
                total: self.total_records,
                complete: self.complete,
            });
        }

        // Phase 2: Merge runs
        if self.runs.len() <= 1 && self.active_merge.is_none() {
            self.output = self.runs.pop();
            if self.output.is_none() {
                self.output = Some(DiskRecordProjection::new(self.scratch)?);
            }
            self.complete = true;
            return Ok(SortProgress {
                processed: self.total_records,
                total: self.total_records,
                complete: true,
            });
        }

        if self.active_merge.is_none() && self.runs.len() >= 2 {
            let run_a = self.runs.remove(0);
            let run_b = self.runs.remove(0);
            self.active_merge = Some(ActiveMergeJob {
                run_a,
                run_b,
                idx_a: 0,
                idx_b: 0,
                target: DiskRecordProjection::new(self.scratch)?,
            });
        }

        if let Some(mut merge) = self.active_merge.take() {
            let mut steps = 0;
            let step_limit = max_records.max(1);

            while steps < step_limit
                && merge.idx_a < merge.run_a.len()
                && merge.idx_b < merge.run_b.len()
            {
                cancellation.check()?;
                let id_a = merge.run_a.get(merge.idx_a, cancellation)?;
                let id_b = merge.run_b.get(merge.idx_b, cancellation)?;
                let rec_a = document.record(id_a, cancellation)?;
                let rec_b = document.record(id_b, cancellation)?;
                let val_a = rec_a.cell(self.column).unwrap_or("");
                let val_b = rec_b.cell(self.column).unwrap_or("");

                let cmp = compare_cells(val_a, val_b, self.sort_type, self.direction);
                let pick_a = match cmp {
                    std::cmp::Ordering::Less => true,
                    std::cmp::Ordering::Greater => false,
                    std::cmp::Ordering::Equal => id_a.get() <= id_b.get(),
                };
                if pick_a {
                    merge.target.push(id_a)?;
                    merge.idx_a += 1;
                } else {
                    merge.target.push(id_b)?;
                    merge.idx_b += 1;
                }
                steps += 1;
            }

            if merge.idx_a >= merge.run_a.len() {
                while steps < step_limit && merge.idx_b < merge.run_b.len() {
                    cancellation.check()?;
                    let id_b = merge.run_b.get(merge.idx_b, cancellation)?;
                    merge.target.push(id_b)?;
                    merge.idx_b += 1;
                    steps += 1;
                }
            } else if merge.idx_b >= merge.run_b.len() {
                while steps < step_limit && merge.idx_a < merge.run_a.len() {
                    cancellation.check()?;
                    let id_a = merge.run_a.get(merge.idx_a, cancellation)?;
                    merge.target.push(id_a)?;
                    merge.idx_a += 1;
                    steps += 1;
                }
            }

            if merge.idx_a >= merge.run_a.len() && merge.idx_b >= merge.run_b.len() {
                self.runs.push(merge.target);
                if self.runs.len() == 1 {
                    self.output = self.runs.pop();
                    self.complete = true;
                }
            } else {
                self.active_merge = Some(merge);
            }
        }

        Ok(SortProgress {
            processed: if self.complete {
                self.total_records
            } else {
                self.next_input_index.saturating_sub(1)
            },
            total: self.total_records,
            complete: self.complete,
        })
    }

    pub fn projection(&mut self) -> Result<&mut DiskRecordProjection, QueryError> {
        if self.complete {
            self.output.as_mut().ok_or(QueryError::ProjectionIncomplete)
        } else {
            Err(QueryError::ProjectionIncomplete)
        }
    }

    pub fn into_projection(mut self) -> Result<DiskRecordProjection, QueryError> {
        if self.complete {
            self.output.take().ok_or(QueryError::ProjectionIncomplete)
        } else {
            Err(QueryError::ProjectionIncomplete)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationRule {
    Required,
    Number,
    Date,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationIssue {
    pub record_id: RecordId,
    pub column: usize,
    pub rule: ValidationRule,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidationProgress {
    pub scanned: u64,
    pub total: u64,
    pub complete: bool,
}

pub struct ValidationJob {
    column: usize,
    rule: ValidationRule,
    next_record: u64,
    total_records: u64,
}

impl ValidationJob {
    pub fn new(
        document: &CsvEditorDocument,
        column: usize,
        rule: ValidationRule,
    ) -> Result<Self, QueryError> {
        if !document.is_complete() {
            return Err(QueryError::DocumentIncomplete);
        }
        if column >= document.width_stats().max {
            return Err(QueryError::InvalidColumn(column));
        }
        let total_records = match document.total() {
            RecordTotal::Exact(total) => total,
            RecordTotal::Unknown | RecordTotal::Provisional(_) => {
                return Err(QueryError::DocumentIncomplete);
            }
        };
        let data_start = header_record_count(document.header_mode());
        Ok(Self {
            column,
            rule,
            next_record: data_start,
            total_records,
        })
    }

    pub fn step(
        &mut self,
        document: &mut CsvEditorDocument,
        max_records: u64,
        cancellation: &CancellationToken,
    ) -> Result<(ValidationProgress, Vec<ValidationIssue>), QueryError> {
        let end = self
            .next_record
            .saturating_add(max_records.min(MAX_VALIDATION_STEP_RECORDS))
            .min(self.total_records);
        let mut issues = Vec::new();
        while self.next_record < end {
            cancellation.check()?;
            let id = RecordId::new(self.next_record);
            let record = document.record(id, cancellation)?;
            let is_issue = record
                .fields
                .get(self.column)
                .is_none_or(|value| match self.rule {
                    ValidationRule::Required => value.trim().is_empty(),
                    ValidationRule::Number => {
                        let trimmed = value.trim();
                        trimmed.is_empty()
                            || trimmed.parse::<f64>().map_or(true, |num| !num.is_finite())
                    }
                    ValidationRule::Date => !is_valid_calendar_date(value),
                });
            if is_issue {
                issues.push(ValidationIssue {
                    record_id: id,
                    column: self.column,
                    rule: self.rule,
                });
            }
            self.next_record += 1;
        }
        cancellation.check()?;
        Ok((
            ValidationProgress {
                scanned: self
                    .next_record
                    .saturating_sub(header_record_count(document.header_mode())),
                total: self
                    .total_records
                    .saturating_sub(header_record_count(document.header_mode())),
                complete: self.next_record >= self.total_records,
            },
            issues,
        ))
    }
}

pub fn is_valid_calendar_date(s: &str) -> bool {
    let s = s.trim();
    let separator = if s.contains('-') {
        '-'
    } else if s.contains('/') {
        '/'
    } else {
        return false;
    };
    let parts: Vec<&str> = s.split(separator).collect();
    if parts.len() != 3 {
        return false;
    }
    let (year_str, month_str, day_str) = (parts[0], parts[1], parts[2]);
    if year_str.len() != 4 || month_str.len() != 2 || day_str.len() != 2 {
        return false;
    }
    let Ok(year) = year_str.parse::<u32>() else {
        return false;
    };
    let Ok(month) = month_str.parse::<u32>() else {
        return false;
    };
    let Ok(day) = day_str.parse::<u32>() else {
        return false;
    };
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || day < 1 {
        return false;
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let max_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap {
                29
            } else {
                28
            }
        }
        _ => return false,
    };
    day <= max_days
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderIssueKind {
    Empty,
    Duplicate,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderIssue {
    pub column: usize,
    pub name: String,
    pub kind: HeaderIssueKind,
}

pub fn validate_headers(
    document: &mut CsvEditorDocument,
    cancellation: &CancellationToken,
) -> Result<Vec<HeaderIssue>, QueryError> {
    if !document.is_complete() {
        return Err(QueryError::DocumentIncomplete);
    }
    if document.header_mode() != HeaderMode::Present || document.total() == RecordTotal::Exact(0) {
        return Ok(Vec::new());
    }
    let header_record = document.record(RecordId::new(0), cancellation)?;
    let mut issues = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (col, field) in header_record.fields.iter().enumerate() {
        let trimmed = field.trim();
        if trimmed.is_empty() {
            issues.push(HeaderIssue {
                column: col,
                name: field.clone(),
                kind: HeaderIssueKind::Empty,
            });
        } else if seen.iter().any(|s| s == trimmed) {
            issues.push(HeaderIssue {
                column: col,
                name: field.clone(),
                kind: HeaderIssueKind::Duplicate,
            });
        } else {
            seen.push(trimmed.to_owned());
        }
    }
    Ok(issues)
}

fn header_record_count(mode: HeaderMode) -> u64 {
    if mode == HeaderMode::Present {
        1
    } else {
        0
    }
}

pub fn export_visible<W: Write>(
    document: &mut CsvEditorDocument,
    projection: &mut DiskRecordProjection,
    cancellation: &CancellationToken,
    output: W,
) -> Result<(), QueryError> {
    if !document.is_complete() {
        return Err(QueryError::DocumentIncomplete);
    }
    let format = document.format();
    let mut output = output;
    if format.bom {
        output.write_all(&[0xEF, 0xBB, 0xBF])?;
    }
    let mut writer = csv_writer(format, output);
    if format.header == HeaderMode::Present && document.total() != RecordTotal::Exact(0) {
        let header = document.record(RecordId::new(0), cancellation)?;
        writer.write_record(header.fields)?;
    }
    for index in 0..projection.len() {
        cancellation.check()?;
        let id = projection.get(index, cancellation)?;
        let record = document.record(id, cancellation)?;
        writer.write_record(record.fields)?;
    }
    writer.flush()?;
    Ok(())
}

fn csv_writer<W: Write>(format: FormatMetadata, output: W) -> csv::Writer<W> {
    let mut builder = WriterBuilder::new();
    builder
        .delimiter(format.dialect.delimiter)
        .quote(format.dialect.quote)
        .double_quote(true)
        .terminator(match format.newline {
            NewlineStyle::Lf => Terminator::Any(b'\n'),
            NewlineStyle::Cr => Terminator::Any(b'\r'),
            NewlineStyle::None | NewlineStyle::Crlf | NewlineStyle::Mixed => Terminator::CRLF,
        });
    if format.dialect.escape == super::parser::QuoteEscape::Backslash {
        builder.double_quote(false).escape(b'\\');
    };
    builder.from_writer(output)
}

#[cfg(test)]
mod tests {
    use super::super::document::{CellEdit, CsvEditorDocument};
    use super::super::parser::{ConfirmedImport, CsvSource, Dialect, HeaderMode, ParserLimits};
    use super::super::storage::{CancellationToken, RecordId, ScratchSpace, StorageConfig};
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(100);

    struct TempFixture(PathBuf);

    impl TempFixture {
        fn new(bytes: &[u8]) -> Self {
            let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("native-gui-query-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&dir).expect("create test temp dir");
            let file_path = dir.join("test.csv");
            File::create(&file_path)
                .and_then(|mut f| f.write_all(bytes))
                .expect("write test csv");
            Self(dir)
        }

        fn csv_path(&self) -> PathBuf {
            self.0.join("test.csv")
        }
    }

    impl Drop for TempFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn open_test_doc(bytes: &[u8]) -> (TempFixture, ScratchSpace, CsvEditorDocument) {
        let fixture = TempFixture::new(bytes);
        let scratch = ScratchSpace::create(&fixture.0, 16 * 1024 * 1024).expect("create scratch");
        let config = StorageConfig::new(3, 64, 1024 * 1024, 1024 * 1024).expect("storage config");
        let limits = ParserLimits {
            max_field_bytes: 1024,
            max_record_bytes: 4096,
            max_columns: 16,
            sniff_bytes: 4096,
            sniff_records: 32,
            preview_records: 64,
            preview_bytes: 16 * 1024,
        };
        let cancellation = CancellationToken::new();
        let source = CsvSource::open(&fixture.csv_path(), config, limits, &cancellation)
            .expect("open source");
        let mut parsed = source
            .into_document(
                ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present)
                    .expect("valid import"),
                &scratch,
            )
            .expect("create parsed document");
        parsed.index_all(&cancellation).expect("index all");
        (fixture, scratch, CsvEditorDocument::new(parsed))
    }

    #[test]
    fn sort_ascending_and_descending_with_original_order_ties() {
        let (_fix, scratch, mut doc) = open_test_doc(
            b"name,category,rank\ncherry,fruit,2\nbanana,fruit,1\napple,fruit,1\ndate,fruit,1\n",
        );
        let cancellation = CancellationToken::new();

        // Sort by rank (column 2) ascending: rank 1 has banana, apple, date with equal rank.
        // Original order ties must be: banana (id 2), apple (id 3), date (id 4), then cherry (id 1, rank 2).
        let mut job =
            SortJob::new(&doc, &scratch, 2, SortDirection::Ascending).expect("create sort job");
        while !job
            .step(&mut doc, 10, &cancellation)
            .expect("step")
            .complete
        {}
        let mut proj = job.into_projection().expect("projection");
        assert_eq!(proj.len(), 4);
        assert_eq!(proj.get(0, &cancellation).unwrap(), RecordId::new(2)); // banana
        assert_eq!(proj.get(1, &cancellation).unwrap(), RecordId::new(3)); // apple
        assert_eq!(proj.get(2, &cancellation).unwrap(), RecordId::new(4)); // date
        assert_eq!(proj.get(3, &cancellation).unwrap(), RecordId::new(1)); // cherry

        // Sort by name (column 0) ascending: apple, banana, cherry, date
        let mut job =
            SortJob::new(&doc, &scratch, 0, SortDirection::Ascending).expect("create sort job");
        while !job
            .step(&mut doc, 10, &cancellation)
            .expect("step")
            .complete
        {}
        let mut proj = job.into_projection().expect("projection");
        assert_eq!(proj.len(), 4);
        assert_eq!(proj.get(0, &cancellation).unwrap(), RecordId::new(3)); // apple
        assert_eq!(proj.get(1, &cancellation).unwrap(), RecordId::new(2)); // banana
        assert_eq!(proj.get(2, &cancellation).unwrap(), RecordId::new(1)); // cherry
        assert_eq!(proj.get(3, &cancellation).unwrap(), RecordId::new(4)); // date

        // Sort by name (column 0) descending: date, cherry, banana, apple
        let mut job =
            SortJob::new(&doc, &scratch, 0, SortDirection::Descending).expect("create sort job");
        while !job
            .step(&mut doc, 10, &cancellation)
            .expect("step")
            .complete
        {}
        let mut proj = job.into_projection().expect("projection");
        assert_eq!(proj.get(0, &cancellation).unwrap(), RecordId::new(4)); // date
        assert_eq!(proj.get(1, &cancellation).unwrap(), RecordId::new(1)); // cherry
        assert_eq!(proj.get(2, &cancellation).unwrap(), RecordId::new(2)); // banana
        assert_eq!(proj.get(3, &cancellation).unwrap(), RecordId::new(3)); // apple
    }

    #[test]
    fn sort_over_active_filter_projection() {
        let (_fix, scratch, mut doc) =
            open_test_doc(b"name,kind\npeach,fruit\ncarrot,vegetable\npear,fruit\nplum,fruit\n");
        let cancellation = CancellationToken::new();

        // Filter for "fruit"
        let mut filter_job =
            LiteralQueryJob::new(&doc, &scratch, LiteralFilter::column(1, "fruit", false))
                .expect("filter job");
        while !filter_job
            .step(&mut doc, 10, &cancellation)
            .expect("step")
            .complete
        {}
        let filtered_proj = filter_job.into_projection().expect("filter projection");
        assert_eq!(filtered_proj.len(), 3); // peach (1), pear (3), plum (4)

        // Sort filtered rows by name (column 0) ascending: peach, pear, plum
        let mut sort_job = SortJob::new_with_projection(
            &doc,
            &scratch,
            filtered_proj,
            0,
            SortDirection::Ascending,
        )
        .expect("sort job");
        while !sort_job
            .step(&mut doc, 10, &cancellation)
            .expect("step")
            .complete
        {}
        let mut sorted = sort_job.into_projection().expect("sorted projection");
        assert_eq!(sorted.len(), 3);
        assert_eq!(sorted.get(0, &cancellation).unwrap(), RecordId::new(1)); // peach
        assert_eq!(sorted.get(1, &cancellation).unwrap(), RecordId::new(3)); // pear
        assert_eq!(sorted.get(2, &cancellation).unwrap(), RecordId::new(4)); // plum
    }

    #[test]
    fn validation_rules_and_fixtures() {
        let (_fix, _scratch, mut doc) = open_test_doc(
            b"id,val,date\n1,123.45,2026-10-03\n2,,2024-02-29\n3,not-num,2025-02-29\n4,1.2e3,bad-date\n",
        );
        let cancellation = CancellationToken::new();

        // Required validation on column 1: record 2 is empty
        let mut job = ValidationJob::new(&doc, 1, ValidationRule::Required).unwrap();
        let (prog, issues) = job.step(&mut doc, 100, &cancellation).unwrap();
        assert!(prog.complete);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].record_id, RecordId::new(2));

        // Numeric validation on column 1: record 2 (empty) and record 3 ("not-num") are issues
        let mut job = ValidationJob::new(&doc, 1, ValidationRule::Number).unwrap();
        let (prog, issues) = job.step(&mut doc, 100, &cancellation).unwrap();
        assert!(prog.complete);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].record_id, RecordId::new(2));
        assert_eq!(issues[1].record_id, RecordId::new(3));

        // Date validation on column 2:
        // Record 1 (2026-10-03): valid
        // Record 2 (2024-02-29): leap year, valid!
        // Record 3 (2025-02-29): non-leap year, invalid!
        // Record 4 (bad-date): invalid!
        let mut job = ValidationJob::new(&doc, 2, ValidationRule::Date).unwrap();
        let (prog, issues) = job.step(&mut doc, 100, &cancellation).unwrap();
        assert!(prog.complete);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].record_id, RecordId::new(3));
        assert_eq!(issues[1].record_id, RecordId::new(4));
    }

    #[test]
    fn header_validation_detects_empty_and_duplicate() {
        let (_fix, _scratch, mut doc) = open_test_doc(b"name,,qty,name\na,b,c,d\n");
        let cancellation = CancellationToken::new();
        let issues = validate_headers(&mut doc, &cancellation).expect("validate headers");
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].column, 1);
        assert_eq!(issues[0].kind, HeaderIssueKind::Empty);
        assert_eq!(issues[1].column, 3);
        assert_eq!(issues[1].kind, HeaderIssueKind::Duplicate);
    }

    #[test]
    fn unicode_search_case_insensitive() {
        let (_fix, scratch, mut doc) = open_test_doc(
            b"city,country\nM\xc3\xbcnchen,Deutschland\nPARIS,France\nZ\xc3\xbcrich,Schweiz\n",
        );
        let cancellation = CancellationToken::new();
        // Needle "münchen" matches "München"
        let mut job = LiteralQueryJob::new(
            &doc,
            &scratch,
            LiteralFilter::all_columns("m\u{00fc}nchen", false),
        )
        .expect("job");
        while !job.step(&mut doc, 10, &cancellation).unwrap().complete {}
        let mut proj = job.into_projection().unwrap();
        assert_eq!(proj.len(), 1);
        assert_eq!(proj.get(0, &cancellation).unwrap(), RecordId::new(1));
    }

    #[test]
    fn edit_and_undo_under_active_filter_retains_hidden_rows() {
        let (_fix, scratch, mut doc) =
            open_test_doc(b"item,tag\nitemA,hide\nitemB,target\nitemC,hide\n");
        let cancellation = CancellationToken::new();

        // Filter for "target": should match only itemB (RecordId 2)
        let mut filter_job =
            LiteralQueryJob::new(&doc, &scratch, LiteralFilter::column(1, "target", false))
                .unwrap();
        while !filter_job
            .step(&mut doc, 10, &cancellation)
            .unwrap()
            .complete
        {}
        let mut proj = filter_job.into_projection().unwrap();
        assert_eq!(proj.len(), 1);
        let target_id = proj.get(0, &cancellation).unwrap();
        assert_eq!(target_id, RecordId::new(2));

        // Edit target row under active filter
        doc.apply_transaction(
            &[CellEdit::new(target_id, 0, "itemB_modified")],
            &cancellation,
        )
        .unwrap();

        // Verify edited value on target
        assert_eq!(
            doc.record(target_id, &cancellation).unwrap().fields[0],
            "itemB_modified"
        );
        // Verify hidden rows are completely unchanged
        assert_eq!(
            doc.record(RecordId::new(1), &cancellation).unwrap().fields[0],
            "itemA"
        );
        assert_eq!(
            doc.record(RecordId::new(3), &cancellation).unwrap().fields[0],
            "itemC"
        );

        // Undo under active filter
        assert_eq!(doc.undo().unwrap(), Some(1));
        assert_eq!(
            doc.record(target_id, &cancellation).unwrap().fields[0],
            "itemB"
        );
        assert_eq!(
            doc.record(RecordId::new(1), &cancellation).unwrap().fields[0],
            "itemA"
        );
        assert_eq!(
            doc.record(RecordId::new(3), &cancellation).unwrap().fields[0],
            "itemC"
        );
    }

    #[test]
    fn sort_numeric_column_orders_by_value_not_lexicographically() {
        // Numeric column with 10, 2, 9 (and negatives/floats)
        let (_fix, scratch, mut doc) = open_test_doc(
            b"id,val\n1,10\n2,2\n3,9\n4,-5\n5,100\n",
        );
        let cancellation = CancellationToken::new();

        // Ascending sort: -5, 2, 9, 10, 100 (RecordIds 4, 2, 3, 1, 5)
        let mut job =
            SortJob::new(&doc, &scratch, 1, SortDirection::Ascending).expect("sort job");
        while !job.step(&mut doc, 10, &cancellation).unwrap().complete {}
        let mut proj = job.into_projection().unwrap();
        assert_eq!(proj.len(), 5);
        assert_eq!(proj.get(0, &cancellation).unwrap(), RecordId::new(4)); // -5
        assert_eq!(proj.get(1, &cancellation).unwrap(), RecordId::new(2)); // 2
        assert_eq!(proj.get(2, &cancellation).unwrap(), RecordId::new(3)); // 9
        assert_eq!(proj.get(3, &cancellation).unwrap(), RecordId::new(1)); // 10
        assert_eq!(proj.get(4, &cancellation).unwrap(), RecordId::new(5)); // 100

        // Descending sort: 100, 10, 9, 2, -5 (RecordIds 5, 1, 3, 2, 4)
        let mut job_desc =
            SortJob::new(&doc, &scratch, 1, SortDirection::Descending).expect("sort job desc");
        while !job_desc.step(&mut doc, 10, &cancellation).unwrap().complete {}
        let mut proj_desc = job_desc.into_projection().unwrap();
        assert_eq!(proj_desc.len(), 5);
        assert_eq!(proj_desc.get(0, &cancellation).unwrap(), RecordId::new(5)); // 100
        assert_eq!(proj_desc.get(1, &cancellation).unwrap(), RecordId::new(1)); // 10
        assert_eq!(proj_desc.get(2, &cancellation).unwrap(), RecordId::new(3)); // 9
        assert_eq!(proj_desc.get(3, &cancellation).unwrap(), RecordId::new(2)); // 2
        assert_eq!(proj_desc.get(4, &cancellation).unwrap(), RecordId::new(4)); // -5
    }

    #[test]
    fn sort_mixed_column_orders_numbers_then_text_then_blanks() {
        // Mixed column: majority numbers with text and blank
        // Records: 1: "10", 2: "apple", 3: "", 4: "2", 5: "9", 6: "banana"
        let (_fix, scratch, mut doc) = open_test_doc(
            b"id,val\n1,10\n2,apple\n3,\n4,2\n5,9\n6,banana\n",
        );
        let cancellation = CancellationToken::new();

        // Ascending sort: numbers (2, 9, 10) -> text (apple, banana) -> blank ("")
        // Expected RecordIds: 4 (2), 5 (9), 1 (10), 2 (apple), 6 (banana), 3 ("")
        let mut job =
            SortJob::new(&doc, &scratch, 1, SortDirection::Ascending).expect("sort job");
        while !job.step(&mut doc, 10, &cancellation).unwrap().complete {}
        let mut proj = job.into_projection().unwrap();
        assert_eq!(proj.len(), 6);
        assert_eq!(proj.get(0, &cancellation).unwrap(), RecordId::new(4)); // 2
        assert_eq!(proj.get(1, &cancellation).unwrap(), RecordId::new(5)); // 9
        assert_eq!(proj.get(2, &cancellation).unwrap(), RecordId::new(1)); // 10
        assert_eq!(proj.get(3, &cancellation).unwrap(), RecordId::new(2)); // apple
        assert_eq!(proj.get(4, &cancellation).unwrap(), RecordId::new(6)); // banana
        assert_eq!(proj.get(5, &cancellation).unwrap(), RecordId::new(3)); // ""

        // Descending sort: numbers (10, 9, 2) -> text (banana, apple) -> blank ("")
        // Expected RecordIds: 1 (10), 5 (9), 4 (2), 6 (banana), 2 (apple), 3 ("")
        let mut job_desc =
            SortJob::new(&doc, &scratch, 1, SortDirection::Descending).expect("sort job desc");
        while !job_desc.step(&mut doc, 10, &cancellation).unwrap().complete {}
        let mut proj_desc = job_desc.into_projection().unwrap();
        assert_eq!(proj_desc.len(), 6);
        assert_eq!(proj_desc.get(0, &cancellation).unwrap(), RecordId::new(1)); // 10
        assert_eq!(proj_desc.get(1, &cancellation).unwrap(), RecordId::new(5)); // 9
        assert_eq!(proj_desc.get(2, &cancellation).unwrap(), RecordId::new(4)); // 2
        assert_eq!(proj_desc.get(3, &cancellation).unwrap(), RecordId::new(6)); // banana
        assert_eq!(proj_desc.get(4, &cancellation).unwrap(), RecordId::new(2)); // apple
        assert_eq!(proj_desc.get(5, &cancellation).unwrap(), RecordId::new(3)); // ""
    }
}

