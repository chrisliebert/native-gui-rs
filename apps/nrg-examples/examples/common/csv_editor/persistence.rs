//! Crash-resistant persistence, external-change protection, and spreadsheet-safe export.

use std::error::Error;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use csv::{Terminator, WriterBuilder};

use super::document::{CsvEditorDocument, DocumentError};
use super::parser::{FormatMetadata, NewlineStyle, RecordTotal};
use super::storage::{CancellationToken, RecordId, StorageError};

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub enum PersistenceError {
    Document(DocumentError),
    Storage(StorageError),
    Csv(csv::Error),
    Io(io::Error),
    DocumentIncomplete,
    ExternalModificationDetected { path: PathBuf },
    InvalidDestination(String),
    DestinationIsDirectory(PathBuf),
    ParentDirectoryNotFound(PathBuf),
}

impl fmt::Display for PersistenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(error) => write!(formatter, "{error}"),
            Self::Storage(error) => write!(formatter, "{error}"),
            Self::Csv(error) => write!(formatter, "{error}"),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::DocumentIncomplete => {
                formatter.write_str("CSV document indexing must complete before saving")
            }
            Self::ExternalModificationDetected { path } => {
                write!(
                    formatter,
                    "external changes detected on {}; save cancelled to prevent data loss",
                    path.display()
                )
            }
            Self::InvalidDestination(msg) => write!(formatter, "invalid destination: {msg}"),
            Self::DestinationIsDirectory(path) => {
                write!(formatter, "destination is a directory: {}", path.display())
            }
            Self::ParentDirectoryNotFound(path) => {
                write!(
                    formatter,
                    "parent directory does not exist for: {}",
                    path.display()
                )
            }
        }
    }
}

impl Error for PersistenceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Document(error) => Some(error),
            Self::Storage(error) => Some(error),
            Self::Csv(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::DocumentIncomplete
            | Self::ExternalModificationDetected { .. }
            | Self::InvalidDestination(_)
            | Self::DestinationIsDirectory(_)
            | Self::ParentDirectoryNotFound(_) => None,
        }
    }
}

impl From<DocumentError> for PersistenceError {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}

impl From<StorageError> for PersistenceError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<csv::Error> for PersistenceError {
    fn from(error: csv::Error) -> Self {
        Self::Csv(error)
    }
}

impl From<io::Error> for PersistenceError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceFingerprint {
    pub file_len: u64,
    pub mtime_nanos: u128,
    pub chunked_hash: u64,
}

pub fn compute_source_fingerprint(
    path: &Path,
    cancellation: &CancellationToken,
) -> Result<SourceFingerprint, PersistenceError> {
    let metadata = fs::metadata(path)?;
    if metadata.is_dir() {
        return Err(PersistenceError::DestinationIsDirectory(path.to_path_buf()));
    }
    let file_len = metadata.len();
    let mtime_nanos = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_nanos());

    let mut file = File::open(path)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut hash: u64 = 0xcbf29ce484222325; // 64-bit FNV offset basis
    loop {
        cancellation.check()?;
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        for &byte in &buffer[..bytes_read] {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3); // 64-bit FNV prime
        }
    }

    Ok(SourceFingerprint {
        file_len,
        mtime_nanos,
        chunked_hash: hash,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpreadsheetSafePreview {
    pub affected_cells: u64,
    pub policy_description: &'static str,
}

pub fn is_formula_like(cell: &str) -> bool {
    let trimmed = cell.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    matches!(
        trimmed.as_bytes()[0],
        b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r'
    )
}

pub fn neutralize_formula_field(cell: &str) -> String {
    if is_formula_like(cell) {
        format!("'{cell}")
    } else {
        cell.to_owned()
    }
}

pub fn preview_spreadsheet_safe_export(
    document: &mut CsvEditorDocument,
    cancellation: &CancellationToken,
) -> Result<SpreadsheetSafePreview, PersistenceError> {
    if !document.is_complete() {
        return Err(PersistenceError::DocumentIncomplete);
    }
    let total = match document.total() {
        RecordTotal::Exact(total) => total,
        RecordTotal::Unknown | RecordTotal::Provisional(_) => {
            return Err(PersistenceError::DocumentIncomplete);
        }
    };
    let mut affected_cells = 0;
    for id in 0..total {
        cancellation.check()?;
        let record = document.record(RecordId::new(id), cancellation)?;
        for field in &record.fields {
            if is_formula_like(field) {
                affected_cells += 1;
            }
        }
    }
    Ok(SpreadsheetSafePreview {
        affected_cells,
        policy_description: "Prefix formula-like cells (=, +, -, @, \\t, \\r) with an apostrophe (')",
    })
}

pub struct SaveOptions<'a> {
    pub expected_fingerprint: Option<&'a SourceFingerprint>,
    pub allow_external_overwrite: bool,
    pub spreadsheet_safe: bool,
}

impl<'a> Default for SaveOptions<'a> {
    fn default() -> Self {
        Self {
            expected_fingerprint: None,
            allow_external_overwrite: false,
            spreadsheet_safe: false,
        }
    }
}

pub fn save_document_atomic(
    document: &mut CsvEditorDocument,
    dest_path: &Path,
    options: &SaveOptions<'_>,
    cancellation: &CancellationToken,
) -> Result<SourceFingerprint, PersistenceError> {
    if !document.is_complete() {
        return Err(PersistenceError::DocumentIncomplete);
    }
    let parent = dest_path
        .parent()
        .ok_or_else(|| PersistenceError::ParentDirectoryNotFound(dest_path.to_path_buf()))?;
    if !parent.exists() {
        return Err(PersistenceError::ParentDirectoryNotFound(dest_path.to_path_buf()));
    }
    if dest_path.is_dir() {
        return Err(PersistenceError::DestinationIsDirectory(dest_path.to_path_buf()));
    }

    // Check external modification if file already exists
    if dest_path.exists() {
        if let Some(expected) = options.expected_fingerprint {
            let current = compute_source_fingerprint(dest_path, cancellation)?;
            if current != *expected && !options.allow_external_overwrite {
                return Err(PersistenceError::ExternalModificationDetected {
                    path: dest_path.to_path_buf(),
                });
            }
        }
    }

    let file_stem = dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("csv");
    let tmp_id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let temp_path = parent.join(format!(".{file_stem}.tmp-{}-{tmp_id}", std::process::id()));

    // Open unique temporary file in the same directory
    let temp_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)?;

    // Preserve permissions from existing destination file on Unix
    #[cfg(unix)]
    if let Ok(meta) = fs::metadata(dest_path) {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(meta.permissions().mode());
        let _ = fs::set_permissions(&temp_path, perms);
    }

    let write_result = (|| -> Result<(), PersistenceError> {
        let mut file = temp_file;
        let format = document.format();
        if format.bom {
            file.write_all(&[0xEF, 0xBB, 0xBF])?;
        }
        let mut writer = csv_writer(format, file);
        let total = match document.total() {
            RecordTotal::Exact(total) => total,
            RecordTotal::Unknown | RecordTotal::Provisional(_) => {
                return Err(PersistenceError::DocumentIncomplete);
            }
        };

        for id in 0..total {
            cancellation.check()?;
            let record = document.record(RecordId::new(id), cancellation)?;
            if options.spreadsheet_safe {
                let neutralized: Vec<String> = record
                    .fields
                    .iter()
                    .map(|f| neutralize_formula_field(f))
                    .collect();
                writer.write_record(&neutralized)?;
            } else {
                writer.write_record(&record.fields)?;
            }
        }
        writer.flush()?;
        let mut inner_file = writer
            .into_inner()
            .map_err(|e| PersistenceError::Io(e.into_error()))?;
        inner_file.flush()?;
        inner_file.sync_all()?;
        Ok(())
    })();

    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }

    // Atomic replacement
    #[cfg(unix)]
    {
        if let Err(error) = fs::rename(&temp_path, dest_path) {
            let _ = fs::remove_file(&temp_path);
            return Err(error.into());
        }
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }

    #[cfg(windows)]
    {
        if dest_path.exists() {
            let backup_path = parent.join(format!(".{file_stem}.bak-{}-{tmp_id}", std::process::id()));
            if let Err(error) = fs::rename(dest_path, &backup_path) {
                let _ = fs::remove_file(&temp_path);
                return Err(error.into());
            }
            if let Err(error) = fs::rename(&temp_path, dest_path) {
                let _ = fs::rename(&backup_path, dest_path);
                let _ = fs::remove_file(&temp_path);
                return Err(error.into());
            }
            let _ = fs::remove_file(&backup_path);
        } else if let Err(error) = fs::rename(&temp_path, dest_path) {
            let _ = fs::remove_file(&temp_path);
            return Err(error.into());
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        if let Err(error) = fs::rename(&temp_path, dest_path) {
            let _ = fs::remove_file(&temp_path);
            return Err(error.into());
        }
    }

    // Advance document saved state so it is no longer dirty
    if !options.spreadsheet_safe {
        document.mark_saved();
    }

    // Compute fresh fingerprint of persisted file
    compute_source_fingerprint(dest_path, cancellation)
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

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(500);

    struct TempFixture(PathBuf);

    impl TempFixture {
        fn new(bytes: &[u8]) -> Self {
            let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("nrg-persist-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&dir).expect("create test temp dir");
            let file_path = dir.join("source.csv");
            File::create(&file_path)
                .and_then(|mut f| f.write_all(bytes))
                .expect("write test csv");
            Self(dir)
        }

        fn csv_path(&self) -> PathBuf {
            self.0.join("source.csv")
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
        let source = CsvSource::open(&fixture.csv_path(), config, limits, &cancellation).expect("open source");
        let mut parsed = source
            .into_document(
                ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present).expect("valid import"),
                &scratch,
            )
            .expect("create parsed document");
        parsed.index_all(&cancellation).expect("index all");
        (fixture, scratch, CsvEditorDocument::new(parsed))
    }

    #[test]
    fn atomic_save_and_reopen_preserves_data_and_clears_dirty() {
        let (fixture, _scratch, mut doc) = open_test_doc(b"name,qty\napples,2\npears,3\n");
        let cancellation = CancellationToken::new();

        // Edit cell (record 1, col 0 -> "honeycrisp")
        doc.apply_transaction(
            &[CellEdit::new(RecordId::new(1), 0, "honeycrisp")],
            &cancellation,
        )
        .unwrap();
        assert!(doc.is_dirty());

        let fingerprint = compute_source_fingerprint(&fixture.csv_path(), &cancellation).unwrap();
        let options = SaveOptions {
            expected_fingerprint: Some(&fingerprint),
            allow_external_overwrite: false,
            spreadsheet_safe: false,
        };

        let new_fingerprint = save_document_atomic(&mut doc, &fixture.csv_path(), &options, &cancellation)
            .expect("atomic save");
        assert!(!doc.is_dirty(), "saved document should clear dirty state");
        assert_ne!(fingerprint, new_fingerprint);

        // Verify contents on disk
        let saved_text = fs::read_to_string(fixture.csv_path()).unwrap();
        assert!(saved_text.contains("honeycrisp,2"));
        assert!(saved_text.contains("pears,3"));
    }

    #[test]
    fn external_modification_detection_prevents_unauthorized_overwrite() {
        let (fixture, _scratch, mut doc) = open_test_doc(b"name,qty\napples,2\npears,3\n");
        let cancellation = CancellationToken::new();

        // Create a separate destination file that will be modified externally
        let dest_path = fixture.0.join("target_file.csv");
        fs::write(&dest_path, b"initial,target\n").unwrap();

        let original_fingerprint = compute_source_fingerprint(&dest_path, &cancellation).unwrap();

        // Simulate external modification to target file
        fs::write(&dest_path, b"name,qty\napples,999\npears,3\nexternal,1\n").unwrap();

        // Try to save with original expected fingerprint without overwrite allowed
        let options = SaveOptions {
            expected_fingerprint: Some(&original_fingerprint),
            allow_external_overwrite: false,
            spreadsheet_safe: false,
        };

        let result = save_document_atomic(&mut doc, &dest_path, &options, &cancellation);
        assert!(matches!(
            result,
            Err(PersistenceError::ExternalModificationDetected { .. })
        ));

        // Original file on disk survives intact!
        let content = fs::read_to_string(&dest_path).unwrap();
        assert!(content.contains("external,1"));

        // Now save with explicit overwrite
        let options = SaveOptions {
            expected_fingerprint: Some(&original_fingerprint),
            allow_external_overwrite: true,
            spreadsheet_safe: false,
        };
        let save_res = save_document_atomic(&mut doc, &dest_path, &options, &cancellation);
        assert!(save_res.is_ok());

        let overwritten = fs::read_to_string(&dest_path).unwrap();
        assert!(overwritten.contains("apples,2"));
        assert!(overwritten.contains("pears,3"));
    }

    #[test]
    fn spreadsheet_safe_export_escapes_formulas_and_keeps_normal_save_literal() {
        let (fixture, _scratch, mut doc) = open_test_doc(
            b"formula,value\n=SUM(A1:A2),10\n+CMD|' /C calc'!A0,20\nnormal_text,30\n-negative,40\n@ref,50\n",
        );
        let cancellation = CancellationToken::new();

        let preview = preview_spreadsheet_safe_export(&mut doc, &cancellation).unwrap();
        assert_eq!(preview.affected_cells, 4); // =SUM, +CMD, -negative, @ref

        // 1. Normal save: formula-like strings remain literal!
        let save_path = fixture.0.join("normal_save.csv");
        let normal_opts = SaveOptions::default();
        save_document_atomic(&mut doc, &save_path, &normal_opts, &cancellation).unwrap();
        let normal_content = fs::read_to_string(&save_path).unwrap();
        assert!(normal_content.contains("=SUM(A1:A2)"));
        assert!(normal_content.contains("+CMD|' /C calc'!A0"));

        // 2. Spreadsheet-safe export: formula-like strings prefixed with single quote
        let safe_path = fixture.0.join("safe_export.csv");
        let safe_opts = SaveOptions {
            spreadsheet_safe: true,
            ..Default::default()
        };
        save_document_atomic(&mut doc, &safe_path, &safe_opts, &cancellation).unwrap();
        let safe_content = fs::read_to_string(&safe_path).unwrap();
        assert!(safe_content.contains("'=SUM(A1:A2)"));
        assert!(safe_content.contains("'+CMD|' /C calc'!A0"));
        assert!(safe_content.contains("'-negative"));
        assert!(safe_content.contains("'@ref"));
        assert!(safe_content.contains("normal_text"));
    }
}
