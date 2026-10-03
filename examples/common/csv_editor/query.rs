//! Incremental, disk-backed row filtering and explicit visible-row export.

use std::error::Error;
use std::fmt;
use std::io::{self, Write};

use csv::{Terminator, WriterBuilder};

use super::document::{CsvEditorDocument, DocumentError};
use super::parser::{FormatMetadata, HeaderMode, NewlineStyle, RecordTotal};
use super::storage::{CancellationToken, RecordId, ScratchFile, ScratchSpace, StorageError};

pub const MAX_QUERY_STEP_RECORDS: u64 = 256;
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
    fn new(scratch: &ScratchSpace) -> Result<Self, QueryError> {
        Ok(Self {
            file: scratch.create_file()?,
            count: 0,
        })
    }

    fn push(&mut self, id: RecordId) -> Result<(), QueryError> {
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationRule {
    Required,
    Number,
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
            if record
                .fields
                .get(self.column)
                .map_or(true, |value| match self.rule {
                    ValidationRule::Required => value.trim().is_empty(),
                    ValidationRule::Number => value
                        .trim()
                        .parse::<f64>()
                        .map_or(true, |number| !number.is_finite()),
                })
            {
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

fn header_record_count(mode: HeaderMode) -> u64 {
    if mode == HeaderMode::Present { 1 } else { 0 }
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
