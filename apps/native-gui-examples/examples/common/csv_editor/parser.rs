//! Loss-aware, bounded, disk-backed CSV phase-1 parser (B-702).
//!
//! Field extraction is done by the maintained `csv-core` state machine; this module never
//! splits lines or delimiters by hand. A small byte-level guard runs beside it because
//! `csv-core` is deliberately lenient: the guard enforces strict UTF-8 and strict quoting
//! and tracks byte offsets, physical lines and terminator styles. Blank lines are
//! reported as zero-width logical records (`csv-core` skips them), which keeps them distinct
//! from a present empty field (`""`, width 1) and keeps absent cells distinct from empty ones.
//!
//! The source never lives in a `Vec`/`String`: all reads go through the bounded,
//! identity-checked page cache of [`SourceReader`], and logical-record start offsets go to a
//! [`DiskOffsetIndex`]. Every resident buffer is sized from explicit [`ParserLimits`] with
//! fallible allocation. Records are never skipped: the first oversized record, UTF-8 error or
//! malformed quote stops indexing, and the document reports an incomplete (browsable) status
//! rather than a success-shaped partial import. No native shell and no huge-file performance
//! claims live here.

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::path::Path;

use csv_core::{ReadRecordResult, Reader, ReaderBuilder, Terminator};

use super::storage::{
    BoundedLruCache, CancellationToken, DiskOffsetIndex, RecordId, ScratchSpace, SourceOffset,
    SourceReader, SourceSnapshot, StorageConfig, StorageError,
};

const CANDIDATE_DELIMITERS: [u8; 3] = *b",\t;";
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const BACKSLASH: u8 = b'\\';

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ErrorLocation {
    /// Zero-based logical record index (not a physical line).
    pub record: u64,
    /// Byte offset in the source file (BOM included).
    pub byte_offset: u64,
    /// One-based physical line, when line tracking is available.
    pub line: Option<u64>,
}

impl fmt::Display for ErrorLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "logical record {}, byte offset {}",
            self.record, self.byte_offset
        )?;
        match self.line {
            Some(line) => write!(f, ", line {line}"),
            None => Ok(()),
        }
    }
}

#[derive(Debug)]
pub enum ParseError {
    Storage(StorageError),
    InvalidLimit(&'static str),
    InvalidDialect(&'static str),
    UnsupportedEncoding(&'static str),
    InvalidUtf8 {
        location: ErrorLocation,
        truncated: bool,
    },
    StrayQuote {
        location: ErrorLocation,
    },
    DataAfterClosingQuote {
        location: ErrorLocation,
    },
    UnterminatedQuote {
        location: ErrorLocation,
        opened_at: u64,
    },
    FieldTooLarge {
        location: ErrorLocation,
        field: usize,
        limit: usize,
    },
    RecordTooLarge {
        location: ErrorLocation,
        limit: usize,
    },
    TooManyColumns {
        location: ErrorLocation,
        limit: usize,
    },
    ConfirmationRequired {
        delimiter: bool,
        header: bool,
    },
    RecordNotIndexed {
        id: u64,
        indexed: u64,
    },
    IndexFailed(String),
    AllocationFailed {
        requested: usize,
    },
    Internal(&'static str),
}

impl ParseError {
    pub fn location(&self) -> Option<&ErrorLocation> {
        match self {
            Self::InvalidUtf8 { location, .. }
            | Self::StrayQuote { location }
            | Self::DataAfterClosingQuote { location }
            | Self::UnterminatedQuote { location, .. }
            | Self::FieldTooLarge { location, .. }
            | Self::RecordTooLarge { location, .. }
            | Self::TooManyColumns { location, .. } => Some(location),
            _ => None,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Storage(StorageError::Cancelled))
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(f, "{error}"),
            Self::InvalidLimit(name) => write!(f, "invalid parser limit: {name}"),
            Self::InvalidDialect(why) => write!(f, "invalid CSV dialect: {why}"),
            Self::UnsupportedEncoding(what) => write!(
                f,
                "unsupported encoding ({what}); only UTF-8 (optionally with BOM) is read. \
                 Convert the file to UTF-8 and open it again; nothing was decoded or replaced"
            ),
            Self::InvalidUtf8 {
                location,
                truncated,
            } => write!(
                f,
                "invalid UTF-8 ({}) at {location}; the file is not decoded lossily",
                if *truncated {
                    "truncated sequence at end of file"
                } else {
                    "malformed sequence"
                }
            ),
            Self::StrayQuote { location } => write!(
                f,
                "quote character inside an unquoted field at {location}; quote the whole field"
            ),
            Self::DataAfterClosingQuote { location } => write!(
                f,
                "data after a closing quote at {location}; expected delimiter or line end"
            ),
            Self::UnterminatedQuote {
                location,
                opened_at,
            } => write!(
                f,
                "quoted field opened at byte offset {opened_at} is never closed (end reached at {location})"
            ),
            Self::FieldTooLarge {
                location,
                field,
                limit,
            } => write!(
                f,
                "field {field} exceeds the {limit}-byte field limit at {location}"
            ),
            Self::RecordTooLarge { location, limit } => write!(
                f,
                "record exceeds the {limit}-byte record limit at {location}"
            ),
            Self::TooManyColumns { location, limit } => {
                write!(f, "record exceeds the {limit}-column limit at {location}")
            }
            Self::ConfirmationRequired { delimiter, header } => write!(
                f,
                "explicit confirmation required (delimiter: {delimiter}, header: {header})"
            ),
            Self::RecordNotIndexed { id, indexed } => {
                write!(f, "record {id} is not indexed yet ({indexed} indexed)")
            }
            Self::IndexFailed(reason) => write!(f, "indexing already failed: {reason}"),
            Self::AllocationFailed { requested } => {
                write!(f, "could not reserve {requested} bytes")
            }
            Self::Internal(what) => write!(f, "internal parser error: {what}"),
        }
    }
}

impl Error for ParseError {}

impl From<StorageError> for ParseError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuoteEscape {
    /// RFC 4180 doubled quote (`""`).
    Doubled,
    /// Backslash-escaped quote (`\"`); backslash is data elsewhere.
    Backslash,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dialect {
    pub delimiter: u8,
    pub quote: u8,
    pub escape: QuoteEscape,
}

impl Default for Dialect {
    fn default() -> Self {
        Self {
            delimiter: b',',
            quote: b'"',
            escape: QuoteEscape::Doubled,
        }
    }
}

impl Dialect {
    pub fn with_delimiter(delimiter: u8) -> Self {
        Self {
            delimiter,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), ParseError> {
        let reserved = |b: u8| b == b'\r' || b == b'\n' || !b.is_ascii();
        if reserved(self.delimiter) || reserved(self.quote) {
            return Err(ParseError::InvalidDialect(
                "delimiter and quote must be ASCII and not a line break",
            ));
        }
        if self.delimiter == self.quote {
            return Err(ParseError::InvalidDialect(
                "delimiter and quote must differ",
            ));
        }
        if self.escape == QuoteEscape::Backslash
            && (self.delimiter == BACKSLASH || self.quote == BACKSLASH)
        {
            return Err(ParseError::InvalidDialect(
                "backslash escape conflicts with delimiter or quote",
            ));
        }
        Ok(())
    }

    fn build_reader(&self) -> Reader {
        let mut builder = ReaderBuilder::new();
        builder
            .delimiter(self.delimiter)
            .quote(self.quote)
            .quoting(true)
            .terminator(Terminator::CRLF);
        match self.escape {
            QuoteEscape::Doubled => builder.double_quote(true).escape(None),
            QuoteEscape::Backslash => builder.double_quote(false).escape(Some(BACKSLASH)),
        };
        builder.build()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderMode {
    Present,
    Absent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NewlineStyle {
    /// No record terminator observed.
    None,
    Lf,
    Crlf,
    Cr,
    Mixed,
}

#[derive(Clone, Copy, Debug, Default)]
struct NewlineCounts {
    lf: u64,
    crlf: u64,
    cr: u64,
}

impl NewlineCounts {
    fn style(self) -> NewlineStyle {
        match (self.lf > 0, self.crlf > 0, self.cr > 0) {
            (false, false, false) => NewlineStyle::None,
            (true, false, false) => NewlineStyle::Lf,
            (false, true, false) => NewlineStyle::Crlf,
            (false, false, true) => NewlineStyle::Cr,
            _ => NewlineStyle::Mixed,
        }
    }
}

/// Explicit resource limits. Every resident buffer derives from these values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParserLimits {
    pub max_field_bytes: usize,
    /// Raw bytes of one logical record including its terminator.
    pub max_record_bytes: usize,
    pub max_columns: usize,
    pub sniff_bytes: u64,
    pub sniff_records: usize,
    pub preview_records: usize,
    /// Cap on materialised preview text (field bytes plus per-field overhead).
    pub preview_bytes: usize,
}

impl ParserLimits {
    pub fn validate(&self) -> Result<(), ParseError> {
        let checks: [(&'static str, bool); 7] = [
            ("max_field_bytes", self.max_field_bytes == 0),
            ("max_record_bytes", self.max_record_bytes == 0),
            ("max_columns", self.max_columns == 0),
            ("sniff_bytes", self.sniff_bytes == 0),
            ("sniff_records", self.sniff_records == 0),
            ("preview_records", self.preview_records == 0),
            ("preview_bytes", self.preview_bytes == 0),
        ];
        if let Some((name, _)) = checks.iter().find(|(_, bad)| *bad) {
            return Err(ParseError::InvalidLimit(name));
        }
        if self.max_field_bytes > self.max_record_bytes {
            return Err(ParseError::InvalidLimit(
                "max_field_bytes must not exceed max_record_bytes",
            ));
        }
        Ok(())
    }

    /// Resident bytes of one scanner: output buffer plus the field-end table.
    pub fn scanner_buffer_bytes(&self) -> Result<usize, ParseError> {
        let ends = self
            .max_columns
            .checked_add(1)
            .and_then(|n| n.checked_mul(std::mem::size_of::<usize>()))
            .ok_or(StorageError::OffsetOverflow)?;
        Ok(self
            .max_record_bytes
            .checked_add(ends)
            .ok_or(StorageError::OffsetOverflow)?)
    }
}

// ---------------------------------------------------------------------------
// Byte-level guard: strict UTF-8, strict quoting, offsets, lines, terminators.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QuoteState {
    FieldStart,
    Unquoted,
    Quoted,
    QuotedEscape,
    AfterQuote,
}

#[derive(Clone, Debug)]
struct Tracker {
    offset: u64,
    line: u64,
    track_lines: bool,
    record: u64,
    prev_cr: bool,
    pending_lf: bool,
    state: QuoteState,
    quote_opened_at: u64,
    utf8_need: u8,
    utf8_lo: u8,
    utf8_hi: u8,
    counts: NewlineCounts,
}

impl Tracker {
    fn new(offset: u64, record: u64, track_lines: bool) -> Self {
        Self {
            offset,
            line: 1,
            track_lines,
            record,
            prev_cr: false,
            pending_lf: false,
            state: QuoteState::FieldStart,
            quote_opened_at: 0,
            utf8_need: 0,
            utf8_lo: 0x80,
            utf8_hi: 0xBF,
            counts: NewlineCounts::default(),
        }
    }

    fn location(&self, at: u64) -> ErrorLocation {
        ErrorLocation {
            record: self.record,
            byte_offset: at,
            line: self.track_lines.then_some(self.line),
        }
    }

    fn utf8_step(&mut self, b: u8) -> bool {
        if self.utf8_need == 0 {
            let (need, lo, hi) = match b {
                0x00..=0x7F => return true,
                0xC2..=0xDF => (1, 0x80, 0xBF),
                0xE0 => (2, 0xA0, 0xBF),
                0xE1..=0xEC | 0xEE..=0xEF => (2, 0x80, 0xBF),
                0xED => (2, 0x80, 0x9F),
                0xF0 => (3, 0x90, 0xBF),
                0xF1..=0xF3 => (3, 0x80, 0xBF),
                0xF4 => (3, 0x80, 0x8F),
                _ => return false,
            };
            self.utf8_need = need;
            self.utf8_lo = lo;
            self.utf8_hi = hi;
            return true;
        }
        if b < self.utf8_lo || b > self.utf8_hi {
            self.utf8_need = 0;
            return false;
        }
        self.utf8_lo = 0x80;
        self.utf8_hi = 0xBF;
        self.utf8_need -= 1;
        true
    }

    fn end_record_terminator(&mut self, b: u8) {
        self.state = QuoteState::FieldStart;
        if b == b'\n' {
            self.counts.lf += 1;
        } else {
            self.counts.cr += 1;
            self.pending_lf = true;
        }
    }

    fn feed(&mut self, bytes: &[u8], dialect: &Dialect) -> Result<(), ParseError> {
        for &b in bytes {
            let at = self.offset;
            if !self.utf8_step(b) {
                return Err(ParseError::InvalidUtf8 {
                    location: self.location(at),
                    truncated: false,
                });
            }
            let was_cr = self.prev_cr;
            self.prev_cr = b == b'\r';
            let line_break = b == b'\r' || (b == b'\n' && !was_cr);
            let swallowed = self.pending_lf && b == b'\n';
            self.pending_lf = false;
            if swallowed {
                self.counts.cr -= 1;
                self.counts.crlf += 1;
            } else {
                let terminator = b == b'\r' || b == b'\n';
                match self.state {
                    QuoteState::FieldStart => {
                        if b == dialect.quote {
                            self.state = QuoteState::Quoted;
                            self.quote_opened_at = at;
                        } else if terminator {
                            self.end_record_terminator(b);
                        } else if b != dialect.delimiter {
                            self.state = QuoteState::Unquoted;
                        }
                    }
                    QuoteState::Unquoted => {
                        if b == dialect.quote {
                            return Err(ParseError::StrayQuote {
                                location: self.location(at),
                            });
                        } else if terminator {
                            self.end_record_terminator(b);
                        } else if b == dialect.delimiter {
                            self.state = QuoteState::FieldStart;
                        }
                    }
                    QuoteState::Quoted => {
                        if dialect.escape == QuoteEscape::Backslash && b == BACKSLASH {
                            self.state = QuoteState::QuotedEscape;
                        } else if b == dialect.quote {
                            self.state = QuoteState::AfterQuote;
                        }
                    }
                    QuoteState::QuotedEscape => self.state = QuoteState::Quoted,
                    QuoteState::AfterQuote => {
                        if b == dialect.quote && dialect.escape == QuoteEscape::Doubled {
                            self.state = QuoteState::Quoted;
                        } else if terminator {
                            self.end_record_terminator(b);
                        } else if b == dialect.delimiter {
                            self.state = QuoteState::FieldStart;
                        } else {
                            return Err(ParseError::DataAfterClosingQuote {
                                location: self.location(at),
                            });
                        }
                    }
                }
            }
            if line_break {
                self.line += 1;
            }
            self.offset += 1;
        }
        Ok(())
    }

    fn finish_eof(&mut self) -> Result<(), ParseError> {
        if self.utf8_need > 0 {
            return Err(ParseError::InvalidUtf8 {
                location: self.location(self.offset),
                truncated: true,
            });
        }
        if matches!(self.state, QuoteState::Quoted | QuoteState::QuotedEscape) {
            return Err(ParseError::UnterminatedQuote {
                location: self.location(self.offset),
                opened_at: self.quote_opened_at,
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Scanner: pulls bounded pages and yields one logical record at a time.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Window {
    end: u64,
    /// True when `end` is a real end of input, so an unterminated tail is a record.
    eof: bool,
}

impl Window {
    fn whole(source_len: u64) -> Self {
        Self {
            end: source_len,
            eof: true,
        }
    }

    fn prefix(end: u64, source_len: u64) -> Self {
        let end = end.min(source_len);
        Self {
            end,
            eof: end == source_len,
        }
    }

    fn exact(end: u64) -> Self {
        Self { end, eof: true }
    }
}

#[derive(Clone, Copy, Debug)]
struct ScanRecord {
    start: u64,
    end: u64,
    width: usize,
    terminated: bool,
}

enum ScanEvent {
    Record(ScanRecord),
    Eof,
    /// The window ended; any partial trailing record was discarded, never reported.
    LimitReached,
}

fn try_vec<T: Clone>(len: usize, fill: T) -> Result<Vec<T>, ParseError> {
    let mut vec = Vec::new();
    vec.try_reserve_exact(len)
        .map_err(|_| ParseError::AllocationFailed {
            requested: len.saturating_mul(std::mem::size_of::<T>()),
        })?;
    vec.resize(len, fill);
    Ok(vec)
}

struct Scanner {
    dialect: Dialect,
    limits: ParserLimits,
    reader: Reader,
    out: Vec<u8>,
    ends: Vec<usize>,
    out_len: usize,
    ends_len: usize,
    page_size: u64,
}

impl Scanner {
    fn new(
        dialect: Dialect,
        limits: ParserLimits,
        config: StorageConfig,
        reserved_bytes: usize,
    ) -> Result<Self, ParseError> {
        dialect.validate()?;
        limits.validate()?;
        let requested = reserved_bytes
            .checked_add(limits.scanner_buffer_bytes()?)
            .ok_or(StorageError::OffsetOverflow)?;
        if requested > config.memory_budget_bytes() {
            return Err(StorageError::MemoryBudgetExceeded {
                requested,
                limit: config.memory_budget_bytes(),
            }
            .into());
        }
        Ok(Self {
            reader: dialect.build_reader(),
            out: try_vec(limits.max_record_bytes, 0u8)?,
            ends: try_vec(limits.max_columns + 1, 0usize)?,
            dialect,
            limits,
            out_len: 0,
            ends_len: 0,
            page_size: u64::try_from(config.cache_bytes())
                .map_err(|_| StorageError::OffsetOverflow)?,
        })
    }

    fn buffer_bytes(&self) -> usize {
        self.out.capacity() + self.ends.capacity() * std::mem::size_of::<usize>()
    }

    fn field(&self, index: usize) -> &[u8] {
        let start = if index == 0 { 0 } else { self.ends[index - 1] };
        &self.out[start..self.ends[index]]
    }

    fn field_str(&self, index: usize, at: &Tracker) -> Result<&str, ParseError> {
        std::str::from_utf8(self.field(index)).map_err(|_| ParseError::InvalidUtf8 {
            location: at.location(at.offset),
            truncated: false,
        })
    }

    /// Reads the next logical record. On any storage error (including cancellation and
    /// source changes) the tracker is restored so the call can be retried from the same start.
    fn next(
        &mut self,
        source: &mut SourceReader,
        tracker: &mut Tracker,
        window: Window,
        cancellation: &CancellationToken,
    ) -> Result<ScanEvent, ParseError> {
        let snapshot = tracker.clone();
        let result = self.next_inner(source, tracker, window, cancellation);
        if matches!(result, Err(ParseError::Storage(_))) {
            *tracker = snapshot;
        }
        result
    }

    fn fetch<'a>(
        &self,
        source: &'a mut SourceReader,
        offset: u64,
        window: Window,
        cancellation: &CancellationToken,
    ) -> Result<&'a [u8], ParseError> {
        if offset >= window.end {
            return Ok(&[]);
        }
        let page = offset / self.page_size;
        let page_start = page * self.page_size;
        let data = source.read_page(page, cancellation)?;
        let from =
            usize::try_from(offset - page_start).map_err(|_| StorageError::OffsetOverflow)?;
        let to = usize::try_from((window.end - page_start).min(data.len() as u64))
            .map_err(|_| StorageError::OffsetOverflow)?;
        if from >= to {
            return Err(StorageError::SourceChanged.into());
        }
        Ok(&data[from..to])
    }

    fn next_inner(
        &mut self,
        source: &mut SourceReader,
        tracker: &mut Tracker,
        window: Window,
        cancellation: &CancellationToken,
    ) -> Result<ScanEvent, ParseError> {
        self.out_len = 0;
        self.ends_len = 0;
        let dialect = self.dialect;

        // Phase A: record start. Resolve a CRLF split, then recognise blank lines.
        loop {
            cancellation.check()?;
            let chunk = self.fetch(source, tracker.offset, window, cancellation)?;
            if chunk.is_empty() {
                return Ok(if window.eof {
                    ScanEvent::Eof
                } else {
                    ScanEvent::LimitReached
                });
            }
            let first = chunk[0];
            if tracker.pending_lf && first == b'\n' {
                tracker.feed(&chunk[..1], &dialect)?;
                continue;
            }
            tracker.pending_lf = false;
            if first == b'\n' || first == b'\r' {
                let start = tracker.offset;
                tracker.feed(&chunk[..1], &dialect)?;
                return Ok(ScanEvent::Record(ScanRecord {
                    start,
                    end: tracker.offset,
                    width: 0,
                    terminated: true,
                }));
            }
            break;
        }

        // Phase B: one non-blank logical record through csv-core.
        self.reader.reset();
        let start = tracker.offset;
        let record_limit = self.limits.max_record_bytes;
        loop {
            cancellation.check()?;
            let chunk = self.fetch(source, tracker.offset, window, cancellation)?;
            let at_end = chunk.is_empty();
            if at_end && !window.eof {
                return Ok(ScanEvent::LimitReached);
            }
            let (result, nin, nout, nends) = self.reader.read_record(
                chunk,
                &mut self.out[self.out_len..],
                &mut self.ends[self.ends_len..],
            );
            tracker.feed(&chunk[..nin], &dialect)?;
            self.out_len += nout;
            self.ends_len += nends;
            if tracker.offset - start > record_limit as u64 {
                return Err(ParseError::RecordTooLarge {
                    location: tracker.location(start),
                    limit: record_limit,
                });
            }
            match result {
                ReadRecordResult::InputEmpty => {
                    if at_end {
                        return Err(ParseError::Internal("csv-core stalled at end of input"));
                    }
                }
                ReadRecordResult::OutputFull => {
                    return Err(ParseError::RecordTooLarge {
                        location: tracker.location(start),
                        limit: record_limit,
                    });
                }
                ReadRecordResult::OutputEndsFull => {
                    return Err(ParseError::TooManyColumns {
                        location: tracker.location(start),
                        limit: self.limits.max_columns,
                    });
                }
                ReadRecordResult::End => return Ok(ScanEvent::Eof),
                ReadRecordResult::Record => {
                    let terminated = nin > 0;
                    if !terminated {
                        tracker.finish_eof()?;
                    }
                    let width = self.ends_len;
                    if width > self.limits.max_columns {
                        return Err(ParseError::TooManyColumns {
                            location: tracker.location(start),
                            limit: self.limits.max_columns,
                        });
                    }
                    for index in 0..width {
                        if self.field(index).len() > self.limits.max_field_bytes {
                            return Err(ParseError::FieldTooLarge {
                                location: tracker.location(start),
                                field: index,
                                limit: self.limits.max_field_bytes,
                            });
                        }
                    }
                    return Ok(ScanEvent::Record(ScanRecord {
                        start,
                        end: tracker.offset,
                        width,
                        terminated,
                    }));
                }
            }
        }
    }

    fn materialize(&self, record: &ScanRecord, at: &Tracker) -> Result<Vec<String>, ParseError> {
        let mut fields: Vec<String> = Vec::new();
        fields
            .try_reserve_exact(record.width)
            .map_err(|_| ParseError::AllocationFailed {
                requested: record.width * std::mem::size_of::<String>(),
            })?;
        for index in 0..record.width {
            let text = self.field_str(index, at)?;
            let mut owned = String::new();
            owned
                .try_reserve_exact(text.len())
                .map_err(|_| ParseError::AllocationFailed {
                    requested: text.len(),
                })?;
            owned.push_str(text);
            fields.push(owned);
        }
        Ok(fields)
    }
}

// ---------------------------------------------------------------------------
// Records, preview, sniffing and confirmation.
// ---------------------------------------------------------------------------

/// A parsed logical record. Cells past `width()` are absent, not empty.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CsvRecord {
    pub id: RecordId,
    pub start: SourceOffset,
    pub end: SourceOffset,
    pub fields: Vec<String>,
}

impl CsvRecord {
    pub fn width(&self) -> usize {
        self.fields.len()
    }

    /// `None` when the column is absent from this (ragged) record; `Some("")` when present but empty.
    pub fn cell(&self, column: usize) -> Option<&str> {
        self.fields.get(column).map(String::as_str)
    }

    /// A zero-width record produced by a blank line.
    pub fn is_blank_line(&self) -> bool {
        self.fields.is_empty()
    }
}

/// A bounded LRU cache for decoded logical CSV records.
///
/// Decoded records with their parsed fields are cached by stable `RecordId`
/// to avoid repeated seeks, byte slices, and CSV string decoding.
#[derive(Debug)]
pub struct BoundedRecordCache {
    lru: BoundedLruCache<RecordId, CsvRecord>,
}

impl BoundedRecordCache {
    pub const DEFAULT_CAPACITY: usize = 256;

    pub fn new(capacity: usize) -> Self {
        Self {
            lru: BoundedLruCache::new(capacity),
        }
    }

    pub fn get(&mut self, id: &RecordId) -> Option<&CsvRecord> {
        self.lru.get(id)
    }

    pub fn peek(&self, id: &RecordId) -> Option<&CsvRecord> {
        self.lru.peek(id)
    }

    pub fn put(&mut self, id: RecordId, record: CsvRecord) {
        self.lru.put(id, record);
    }

    pub fn len(&self) -> usize {
        self.lru.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lru.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.lru.capacity()
    }

    pub fn set_capacity(&mut self, capacity: usize) {
        self.lru.set_capacity(capacity);
    }

    pub fn hits(&self) -> u64 {
        self.lru.hits()
    }

    pub fn misses(&self) -> u64 {
        self.lru.misses()
    }

    pub fn evictions(&self) -> u64 {
        self.lru.evictions()
    }

    pub fn clear(&mut self) {
        self.lru.clear();
    }
}

impl Default for BoundedRecordCache {
    fn default() -> Self {
        Self::new(Self::DEFAULT_CAPACITY)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderLabel {
    /// Raw header text exactly as stored; `None` when the record has no such cell.
    pub raw: Option<String>,
    /// UI label: unique, never empty. The raw text is never altered.
    pub label: String,
}

/// Builds UI labels for `columns` columns from a raw header record.
pub fn header_labels(raw: &[String], columns: usize) -> Vec<HeaderLabel> {
    let mut used: HashSet<String> = HashSet::new();
    let mut labels = Vec::new();
    for column in 0..columns {
        let cell = raw.get(column);
        let base = match cell {
            Some(text) if !text.is_empty() => text.clone(),
            _ => format!("Column {}", column + 1),
        };
        let mut label = base.clone();
        let mut n = 2;
        while !used.insert(label.clone()) {
            label = format!("{base} ({n})");
            n += 1;
        }
        labels.push(HeaderLabel {
            raw: cell.cloned(),
            label,
        });
    }
    labels
}

#[derive(Clone, Debug)]
pub struct PreviewError {
    pub message: String,
    pub location: Option<ErrorLocation>,
}

impl PreviewError {
    fn from_parse(error: &ParseError) -> Self {
        Self {
            message: error.to_string(),
            location: error.location().map(|l| ErrorLocation {
                record: l.record,
                byte_offset: l.byte_offset,
                line: l.line,
            }),
        }
    }
}

/// A bounded first page. It is never a complete document: `complete` is true only when the
/// whole file was read without error and without hitting a preview bound.
#[derive(Clone, Debug)]
pub struct Preview {
    pub records: Vec<CsvRecord>,
    pub min_width: Option<usize>,
    pub max_width: usize,
    pub ragged: bool,
    pub complete: bool,
    pub truncated: bool,
    pub error: Option<PreviewError>,
    pub newline: NewlineStyle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DelimiterCandidate {
    pub delimiter: u8,
    pub records: usize,
    pub modal_width: usize,
    pub consistent_records: usize,
    pub errored: bool,
}

impl DelimiterCandidate {
    fn plausible(&self) -> bool {
        !self.errored && self.modal_width >= 2 && self.consistent_records * 10 >= self.records * 8
    }
}

#[derive(Clone, Debug)]
pub struct ImportProposal {
    pub dialect: Dialect,
    pub delimiter_confidence: Confidence,
    pub delimiter_ambiguous: bool,
    pub candidates: Vec<DelimiterCandidate>,
    pub header: HeaderMode,
    pub header_confidence: Confidence,
    pub header_ambiguous: bool,
    pub bom: bool,
    pub newline: NewlineStyle,
    pub sniff_truncated: bool,
    pub preview: Preview,
}

/// Explicit user choices. Ambiguous detections cannot be accepted implicitly.
#[derive(Clone, Copy, Debug, Default)]
pub struct ImportChoice {
    pub delimiter: Option<u8>,
    pub header: Option<HeaderMode>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConfirmedImport {
    pub dialect: Dialect,
    pub header: HeaderMode,
}

impl ConfirmedImport {
    pub fn explicit(dialect: Dialect, header: HeaderMode) -> Result<Self, ParseError> {
        dialect.validate()?;
        Ok(Self { dialect, header })
    }
}

impl ImportProposal {
    pub fn requires_confirmation(&self) -> bool {
        self.delimiter_ambiguous || self.header_ambiguous
    }

    pub fn confirm(&self, choice: ImportChoice) -> Result<ConfirmedImport, ParseError> {
        let missing_delimiter = self.delimiter_ambiguous && choice.delimiter.is_none();
        let missing_header = self.header_ambiguous && choice.header.is_none();
        if missing_delimiter || missing_header {
            return Err(ParseError::ConfirmationRequired {
                delimiter: missing_delimiter,
                header: missing_header,
            });
        }
        let mut dialect = self.dialect;
        if let Some(delimiter) = choice.delimiter {
            dialect.delimiter = delimiter;
        }
        ConfirmedImport::explicit(dialect, choice.header.unwrap_or(self.header))
    }
}

fn numeric_like(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && trimmed.parse::<f64>().is_ok()
}

fn modal(widths: &[usize]) -> (usize, usize) {
    let mut best = (0, 0);
    for &candidate in widths {
        let count = widths.iter().filter(|&&w| w == candidate).count();
        if count > best.1 || (count == best.1 && candidate > best.0) {
            best = (candidate, count);
        }
    }
    best
}

// ---------------------------------------------------------------------------
// Source: open, sniff, preview, hand over to a document.
// ---------------------------------------------------------------------------

pub struct CsvSource {
    reader: SourceReader,
    config: StorageConfig,
    limits: ParserLimits,
    source_len: u64,
    bom: bool,
}

fn detect_encoding(head: &[u8]) -> Result<bool, ParseError> {
    if head.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) || head.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return Err(ParseError::UnsupportedEncoding("UTF-32 byte-order mark"));
    }
    if head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]) {
        return Err(ParseError::UnsupportedEncoding("UTF-16 byte-order mark"));
    }
    if head.len() >= 2 && ((head[0] == 0) != (head[1] == 0)) {
        return Err(ParseError::UnsupportedEncoding(
            "NUL bytes suggest UTF-16 without a byte-order mark",
        ));
    }
    Ok(head.starts_with(&UTF8_BOM))
}

impl CsvSource {
    pub fn open(
        path: &Path,
        config: StorageConfig,
        limits: ParserLimits,
        cancellation: &CancellationToken,
    ) -> Result<Self, ParseError> {
        limits.validate()?;
        if config.cache_bytes() < 4 {
            return Err(ParseError::InvalidLimit(
                "page cache must hold at least 4 bytes for encoding detection",
            ));
        }
        let snapshot = SourceSnapshot::open(path)?;
        let source_len = snapshot.len();
        let mut reader = SourceReader::new(snapshot, config)?;
        let head_len = reader.read_page(0, cancellation).map(|page| {
            let take = page.len().min(4);
            let mut head = [0u8; 4];
            head[..take].copy_from_slice(&page[..take]);
            (head, take)
        });
        let bom = match head_len {
            Ok((head, take)) => detect_encoding(&head[..take])?,
            Err(StorageError::OffsetOutOfSource { .. }) => false,
            Err(error) => return Err(error.into()),
        };
        // Fail early if scanner buffers cannot fit beside the page cache.
        Scanner::new(
            Dialect::default(),
            limits,
            config,
            reader.accounted_memory_bytes()?,
        )?;
        Ok(Self {
            reader,
            config,
            limits,
            source_len,
            bom,
        })
    }

    pub fn source_len(&self) -> u64 {
        self.source_len
    }

    pub fn has_bom(&self) -> bool {
        self.bom
    }

    pub fn data_start(&self) -> u64 {
        if self.bom {
            UTF8_BOM.len() as u64
        } else {
            0
        }
    }

    pub fn accounted_memory_bytes(&self) -> Result<usize, ParseError> {
        let base = self.reader.accounted_memory_bytes()?;
        Ok(base
            .checked_add(self.limits.scanner_buffer_bytes()?)
            .ok_or(StorageError::OffsetOverflow)?)
    }

    fn scanner(&self, dialect: Dialect) -> Result<Scanner, ParseError> {
        Scanner::new(
            dialect,
            self.limits,
            self.config,
            self.reader.accounted_memory_bytes()?,
        )
    }

    /// Proposes settings from a bounded window. Nothing is decided: ambiguous delimiter or
    /// header guesses set flags that [`ImportProposal::confirm`] refuses to ignore.
    pub fn propose(
        &mut self,
        base: Dialect,
        cancellation: &CancellationToken,
    ) -> Result<ImportProposal, ParseError> {
        base.validate()?;
        let window = Window::prefix(
            self.data_start().saturating_add(self.limits.sniff_bytes),
            self.source_len,
        );
        let mut candidates = Vec::new();
        for delimiter in CANDIDATE_DELIMITERS {
            let dialect = Dialect { delimiter, ..base };
            if dialect.validate().is_err() {
                continue;
            }
            let mut scanner = self.scanner(dialect)?;
            let mut tracker = Tracker::new(self.data_start(), 0, false);
            let mut widths = Vec::new();
            let mut errored = false;
            while widths.len() < self.limits.sniff_records {
                match scanner.next(&mut self.reader, &mut tracker, window, cancellation) {
                    Ok(ScanEvent::Record(record)) => {
                        widths.push(record.width);
                        tracker.record += 1;
                    }
                    Ok(_) => break,
                    Err(ParseError::Storage(error)) => return Err(error.into()),
                    Err(_) => {
                        errored = true;
                        break;
                    }
                }
            }
            let (modal_width, consistent_records) = modal(&widths);
            candidates.push(DelimiterCandidate {
                delimiter,
                records: widths.len(),
                modal_width,
                consistent_records,
                errored,
            });
        }
        let best = candidates
            .iter()
            .filter(|c| c.plausible())
            .max_by_key(|c| {
                (
                    c.consistent_records * 1000 / c.records.max(1),
                    c.modal_width,
                )
            })
            .copied();
        let plausible = candidates.iter().filter(|c| c.plausible()).count();
        let (delimiter, delimiter_confidence, delimiter_ambiguous) = match best {
            Some(best) if plausible == 1 => {
                let strong = best.consistent_records == best.records && best.records >= 2;
                (
                    best.delimiter,
                    if strong {
                        Confidence::High
                    } else {
                        Confidence::Medium
                    },
                    false,
                )
            }
            Some(best) => (best.delimiter, Confidence::Low, true),
            None => (base.delimiter, Confidence::Low, false),
        };
        let dialect = Dialect { delimiter, ..base };
        let preview = self.preview_inner(&dialect, cancellation)?;
        let (header, header_confidence, header_ambiguous) = guess_header(&preview);
        let sniff_truncated = window.end < self.source_len;
        Ok(ImportProposal {
            dialect,
            delimiter_confidence,
            delimiter_ambiguous,
            candidates,
            header,
            header_confidence,
            header_ambiguous,
            bom: self.bom,
            newline: preview.newline,
            sniff_truncated,
            preview,
        })
    }

    pub fn preview(
        &mut self,
        import: &ConfirmedImport,
        cancellation: &CancellationToken,
    ) -> Result<Preview, ParseError> {
        self.preview_inner(&import.dialect, cancellation)
    }

    fn preview_inner(
        &mut self,
        dialect: &Dialect,
        cancellation: &CancellationToken,
    ) -> Result<Preview, ParseError> {
        let mut scanner = self.scanner(*dialect)?;
        let mut tracker = Tracker::new(self.data_start(), 0, true);
        let window = Window::whole(self.source_len);
        let mut preview = Preview {
            records: Vec::new(),
            min_width: None,
            max_width: 0,
            ragged: false,
            complete: false,
            truncated: false,
            error: None,
            newline: NewlineStyle::None,
        };
        let mut spent = 0usize;
        loop {
            if preview.records.len() >= self.limits.preview_records {
                preview.truncated = true;
                break;
            }
            match scanner.next(&mut self.reader, &mut tracker, window, cancellation) {
                Ok(ScanEvent::Record(record)) => {
                    let cost = scanner.out_len + record.width * std::mem::size_of::<String>();
                    spent = spent.saturating_add(cost);
                    if spent > self.limits.preview_bytes && !preview.records.is_empty() {
                        preview.truncated = true;
                        break;
                    }
                    let fields = scanner.materialize(&record, &tracker)?;
                    preview
                        .records
                        .try_reserve(1)
                        .map_err(|_| ParseError::AllocationFailed {
                            requested: std::mem::size_of::<CsvRecord>(),
                        })?;
                    preview.records.push(CsvRecord {
                        id: RecordId::new(tracker.record),
                        start: SourceOffset::new(record.start),
                        end: SourceOffset::new(record.end),
                        fields,
                    });
                    preview.min_width = Some(
                        preview
                            .min_width
                            .map_or(record.width, |m| m.min(record.width)),
                    );
                    preview.max_width = preview.max_width.max(record.width);
                    tracker.record += 1;
                }
                Ok(_) => {
                    preview.complete = true;
                    break;
                }
                Err(ParseError::Storage(error)) => return Err(error.into()),
                Err(error) => {
                    preview.error = Some(PreviewError::from_parse(&error));
                    break;
                }
            }
        }
        preview.ragged = preview.min_width.is_some_and(|m| m != preview.max_width);
        preview.newline = tracker.counts.style();
        Ok(preview)
    }

    /// Consumes the source into a document whose records are indexed on disk incrementally.
    pub fn into_document(
        self,
        import: ConfirmedImport,
        scratch: &ScratchSpace,
    ) -> Result<CsvDocument, ParseError> {
        let scanner = Scanner::new(
            import.dialect,
            self.limits,
            self.config,
            self.reader.accounted_memory_bytes()?,
        )?;
        let index = DiskOffsetIndex::create(scratch, self.source_len)?;
        let tracker = Tracker::new(self.data_start(), 0, true);
        let cache_cap = self.limits.preview_records.max(256);
        Ok(CsvDocument {
            reader: self.reader,
            index,
            scanner,
            tracker,
            import,
            bom: self.bom,
            source_len: self.source_len,
            status: IndexStatus::Provisional {
                indexed: 0,
                scanned_bytes: 0,
            },
            min_width: None,
            max_width: 0,
            last_terminated: None,
            record_cache: BoundedRecordCache::new(cache_cap),
        })
    }
}

fn guess_header(preview: &Preview) -> (HeaderMode, Confidence, bool) {
    let Some(first) = preview.records.first() else {
        return (HeaderMode::Absent, Confidence::Low, false);
    };
    if preview.records.len() < 2 {
        return (HeaderMode::Present, Confidence::Low, true);
    }
    let first_texty = !first.fields.is_empty()
        && first
            .fields
            .iter()
            .all(|cell| !cell.is_empty() && !numeric_like(cell));
    let later_numeric = preview.records[1..]
        .iter()
        .any(|record| record.fields.iter().any(|cell| numeric_like(cell)));
    if first_texty && later_numeric {
        (HeaderMode::Present, Confidence::High, false)
    } else if first.fields.iter().any(|cell| numeric_like(cell)) {
        (HeaderMode::Absent, Confidence::Medium, false)
    } else {
        (HeaderMode::Present, Confidence::Low, true)
    }
}

// ---------------------------------------------------------------------------
// Document: disk-backed logical-record index with provisional totals.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum IndexStatus {
    /// Indexing has not finished; totals are lower bounds.
    Provisional {
        indexed: u64,
        scanned_bytes: u64,
    },
    Complete {
        total: u64,
    },
    /// Indexing stopped. Indexed records remain browsable but the import is not complete
    /// and must not be treated as an editable, saveable document.
    Failed {
        indexed: u64,
        scanned_bytes: u64,
        reason: String,
        location: Option<ErrorLocation>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordTotal {
    Unknown,
    Provisional(u64),
    Exact(u64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FormatMetadata {
    pub bom: bool,
    pub dialect: Dialect,
    pub header: HeaderMode,
    pub newline: NewlineStyle,
    /// True once the whole file was scanned, so `newline`/`final_terminator` are final.
    pub scan_complete: bool,
    /// Whether the last record ended with a terminator; `None` while unknown or no records.
    pub final_terminator: Option<bool>,
    pub source_len: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WidthStats {
    pub min: Option<usize>,
    pub max: usize,
    pub ragged: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaveDisclosure {
    pub newline: NewlineStyle,
    /// Mixed or CR/LF choices are normalised to the declared newline on rewrite.
    pub normalizes_newlines: bool,
    pub writes_bom: bool,
    pub writes_final_terminator: Option<bool>,
    /// Original quote placement is not preserved; values and record widths are.
    pub normalizes_quoting: bool,
    pub preserves_ragged_widths: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SavePlan {
    /// Nothing changed: the source file is left untouched, byte for byte.
    NoOp,
    /// Edits exist; show the disclosure before writing.
    Rewrite(SaveDisclosure),
}

pub struct CsvDocument {
    reader: SourceReader,
    index: DiskOffsetIndex,
    scanner: Scanner,
    tracker: Tracker,
    import: ConfirmedImport,
    bom: bool,
    source_len: u64,
    status: IndexStatus,
    min_width: Option<usize>,
    max_width: usize,
    last_terminated: Option<bool>,
    record_cache: BoundedRecordCache,
}

impl CsvDocument {
    pub fn status(&self) -> &IndexStatus {
        &self.status
    }

    pub fn is_complete(&self) -> bool {
        matches!(self.status, IndexStatus::Complete { .. })
    }

    pub fn indexed_records(&self) -> u64 {
        self.index.len()
    }

    pub fn total(&self) -> RecordTotal {
        match self.status {
            IndexStatus::Complete { total } => RecordTotal::Exact(total),
            _ if self.index.is_empty() => RecordTotal::Unknown,
            _ => RecordTotal::Provisional(self.index.len()),
        }
    }

    pub fn import(&self) -> ConfirmedImport {
        self.import
    }

    pub fn header_record_count(&self) -> u64 {
        u64::from(self.import.header == HeaderMode::Present)
    }

    pub fn source_len(&self) -> u64 {
        self.source_len
    }

    pub fn index_disk_bytes(&self) -> Result<u64, ParseError> {
        Ok(self.index.disk_bytes()?)
    }

    pub fn accounted_memory_bytes(&self) -> Result<usize, ParseError> {
        Ok(self
            .reader
            .accounted_memory_bytes()?
            .checked_add(self.scanner.buffer_bytes())
            .ok_or(StorageError::OffsetOverflow)?)
    }

    pub fn width_stats(&self) -> WidthStats {
        WidthStats {
            min: self.min_width,
            max: self.max_width,
            ragged: self.min_width.is_some_and(|m| m != self.max_width),
        }
    }

    pub fn format(&self) -> FormatMetadata {
        let complete = self.is_complete();
        FormatMetadata {
            bom: self.bom,
            dialect: self.import.dialect,
            header: self.import.header,
            newline: self.tracker.counts.style(),
            scan_complete: complete,
            final_terminator: if complete { self.last_terminated } else { None },
            source_len: self.source_len,
        }
    }

    pub fn save_plan(&self, edited: bool) -> SavePlan {
        if !edited {
            return SavePlan::NoOp;
        }
        let format = self.format();
        SavePlan::Rewrite(SaveDisclosure {
            newline: format.newline,
            normalizes_newlines: format.newline == NewlineStyle::Mixed,
            writes_bom: format.bom,
            writes_final_terminator: format.final_terminator,
            normalizes_quoting: true,
            preserves_ragged_widths: true,
        })
    }

    fn fail(&mut self, error: &ParseError) {
        self.status = IndexStatus::Failed {
            indexed: self.index.len(),
            scanned_bytes: self.tracker.offset,
            reason: error.to_string(),
            location: error.location().map(|l| ErrorLocation {
                record: l.record,
                byte_offset: l.byte_offset,
                line: l.line,
            }),
        };
    }

    /// Indexes up to `max_records` more logical records. Cancellation leaves the document
    /// resumable; any other error marks it `Failed` (never silently skipping the record).
    pub fn index_step(
        &mut self,
        max_records: u64,
        cancellation: &CancellationToken,
    ) -> Result<IndexStatus, ParseError> {
        match &self.status {
            IndexStatus::Complete { .. } => return Ok(self.status.clone()),
            IndexStatus::Failed { reason, .. } => {
                return Err(ParseError::IndexFailed(reason.clone()));
            }
            IndexStatus::Provisional { .. } => {}
        }
        let window = Window::whole(self.source_len);
        let mut remaining = max_records;
        while remaining > 0 {
            let snapshot = self.tracker.clone();
            let event =
                self.scanner
                    .next(&mut self.reader, &mut self.tracker, window, cancellation);
            let step: Result<bool, ParseError> = match event {
                Ok(ScanEvent::Record(record)) => self
                    .index
                    .append(SourceOffset::new(record.start), cancellation)
                    .map(|_| {
                        self.min_width =
                            Some(self.min_width.map_or(record.width, |m| m.min(record.width)));
                        self.max_width = self.max_width.max(record.width);
                        self.last_terminated = Some(record.terminated);
                        self.tracker.record += 1;
                        remaining -= 1;
                        true
                    })
                    .map_err(ParseError::from),
                Ok(ScanEvent::Eof) => {
                    self.status = IndexStatus::Complete {
                        total: self.index.len(),
                    };
                    return Ok(self.status.clone());
                }
                Ok(ScanEvent::LimitReached) => Err(ParseError::Internal("unexpected window end")),
                Err(error) => Err(error),
            };
            if let Err(error) = step {
                if error.is_cancelled() {
                    self.tracker = snapshot;
                } else {
                    self.fail(&error);
                }
                return Err(error);
            }
        }
        self.status = IndexStatus::Provisional {
            indexed: self.index.len(),
            scanned_bytes: self.tracker.offset,
        };
        Ok(self.status.clone())
    }

    /// Runs `index_step` in bounded batches until complete.
    pub fn index_all(
        &mut self,
        cancellation: &CancellationToken,
    ) -> Result<IndexStatus, ParseError> {
        loop {
            let status = self.index_step(256, cancellation)?;
            if !matches!(status, IndexStatus::Provisional { .. }) {
                return Ok(status);
            }
        }
    }

    /// Reads one already-indexed logical record from disk (header record included),
    /// caching decoded records in a bounded LRU cache to avoid repeated disk I/O.
    pub fn record(
        &mut self,
        id: RecordId,
        cancellation: &CancellationToken,
    ) -> Result<CsvRecord, ParseError> {
        cancellation.check()?;
        if id.get() >= self.index.len() {
            return Err(ParseError::RecordNotIndexed {
                id: id.get(),
                indexed: self.index.len(),
            });
        }
        if let Some(cached) = self.record_cache.get(&id) {
            return Ok(cached.clone());
        }
        let start = self.index.get(id, cancellation)?.get();
        let next = id.checked_next()?;
        let end = if next.get() < self.index.len() {
            self.index.get(next, cancellation)?.get()
        } else {
            self.tracker.offset
        };
        let mut tracker = Tracker::new(start, id.get(), false);
        let event = self.scanner.next(
            &mut self.reader,
            &mut tracker,
            Window::exact(end),
            cancellation,
        )?;
        match event {
            ScanEvent::Record(record) => {
                let csv_record = CsvRecord {
                    id,
                    start: SourceOffset::new(record.start),
                    end: SourceOffset::new(record.end),
                    fields: self.scanner.materialize(&record, &tracker)?,
                };
                self.record_cache.put(id, csv_record.clone());
                Ok(csv_record)
            }
            _ => Err(ParseError::Internal("indexed record could not be re-read")),
        }
    }

    /// Access the bounded record cache.
    pub fn record_cache(&self) -> &BoundedRecordCache {
        &self.record_cache
    }

    /// Mutably access the bounded record cache.
    pub fn record_cache_mut(&mut self) -> &mut BoundedRecordCache {
        &mut self.record_cache
    }

    /// Returns `(cached_records, hits, misses, evictions)` from the decoded record cache.
    pub fn record_cache_stats(&self) -> (usize, u64, u64, u64) {
        (
            self.record_cache.len(),
            self.record_cache.hits(),
            self.record_cache.misses(),
            self.record_cache.evictions(),
        )
    }

    /// Reconfigures the maximum number of decoded records kept in the LRU cache.
    pub fn set_record_cache_capacity(&mut self, capacity: usize) {
        self.record_cache.set_capacity(capacity);
    }

    /// Clears all entries from the decoded record cache.
    pub fn clear_record_cache(&mut self) {
        self.record_cache.clear();
    }

    /// Reads a data row (header excluded).
    pub fn data_record(
        &mut self,
        row: u64,
        cancellation: &CancellationToken,
    ) -> Result<CsvRecord, ParseError> {
        let id = row
            .checked_add(self.header_record_count())
            .ok_or(StorageError::RecordIdOverflow)?;
        self.record(RecordId::new(id), cancellation)
    }

    /// Raw header record, when the import declared one and it is indexed.
    pub fn header_record(
        &mut self,
        cancellation: &CancellationToken,
    ) -> Result<Option<CsvRecord>, ParseError> {
        if self.import.header == HeaderMode::Absent {
            return Ok(None);
        }
        self.record(RecordId::new(0), cancellation).map(Some)
    }

    /// Releases the disk index and source handle so the scratch space can be cleaned up.
    pub fn close(self) {}
}
