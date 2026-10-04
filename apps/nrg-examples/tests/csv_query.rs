#[path = "../examples/common/csv_editor/document.rs"]
#[allow(dead_code)]
mod document;
#[path = "../examples/common/csv_editor/parser.rs"]
#[allow(dead_code)]
mod parser;
#[path = "../examples/common/csv_editor/query.rs"]
#[allow(dead_code)]
mod query;
#[path = "../examples/common/csv_editor/storage.rs"]
#[allow(dead_code)]
mod storage;

use document::{CellEdit, CsvEditorDocument};
use parser::{ConfirmedImport, CsvSource, Dialect, HeaderMode, ParserLimits};
use query::{
    LiteralFilter, LiteralQueryJob, QueryError, ValidationJob, ValidationRule, export_visible,
};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use storage::{CancellationToken, RecordId, ScratchSpace, StorageConfig};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("nrg-csv-query-{}-{id}", std::process::id()));
        fs::create_dir(&path).expect("create test directory");
        Self(path)
    }

    fn write(&self, bytes: &[u8]) -> PathBuf {
        let path = self.0.join("source.csv");
        File::create(&path)
            .and_then(|mut file| file.write_all(bytes))
            .expect("write CSV fixture");
        path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove test directory");
    }
}

fn open_document(bytes: &[u8]) -> (TestDir, ScratchSpace, CsvEditorDocument) {
    open_document_inner(bytes, true)
}

fn open_document_inner(
    bytes: &[u8],
    index_all: bool,
) -> (TestDir, ScratchSpace, CsvEditorDocument) {
    let directory = TestDir::new();
    let path = directory.write(bytes);
    let scratch = ScratchSpace::create(&directory.0, 1 << 20).expect("create scratch space");
    let config = StorageConfig::new(3, 64, 1 << 20, 1 << 20).expect("storage config");
    let limits = ParserLimits {
        max_field_bytes: 256,
        max_record_bytes: 1024,
        max_columns: 16,
        sniff_bytes: 4096,
        sniff_records: 32,
        preview_records: 64,
        preview_bytes: 16 * 1024,
    };
    let cancellation = CancellationToken::new();
    let source = CsvSource::open(&path, config, limits, &cancellation).expect("open source");
    let mut parsed = source
        .into_document(
            ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present)
                .expect("valid import"),
            &scratch,
        )
        .expect("create parsed document");
    if index_all {
        parsed
            .index_all(&cancellation)
            .expect("index complete fixture");
    }
    (directory, scratch, CsvEditorDocument::new(parsed))
}

#[test]
fn literal_filter_is_incremental_case_insensitive_and_keeps_underlying_ids() {
    let (_directory, scratch, mut document) =
        open_document(b"name,kind\nApple,Fruit\nbread,Food\napricot,Fruit\n");
    document
        .apply_transaction(
            &[CellEdit::new(RecordId::new(3), 0, "pear")],
            &CancellationToken::new(),
        )
        .expect("edit filtered record");

    let mut job =
        LiteralQueryJob::new(&document, &scratch, LiteralFilter::all_columns("ap", false))
            .expect("start query");
    assert!(matches!(
        job.projection(),
        Err(QueryError::ProjectionIncomplete)
    ));
    let progress = job
        .step(&mut document, 1, &CancellationToken::new())
        .expect("first query step");
    assert!(!progress.complete);
    let progress = job
        .step(&mut document, 99, &CancellationToken::new())
        .expect("finish query");
    assert!(progress.complete);
    assert_eq!(progress.matches, 1);
    let projection = job.projection().expect("completed projection");
    assert_eq!(
        projection
            .get(0, &CancellationToken::new())
            .expect("first matching ID"),
        RecordId::new(1)
    );
}

#[test]
fn validation_is_opt_in_and_reports_bounded_stable_record_ids() {
    let (_directory, _scratch, mut document) =
        open_document(b"name,qty\nApple,2\n,not-a-number\nPear,3\n");
    let mut job =
        ValidationJob::new(&document, 1, ValidationRule::Number).expect("start validation");
    let (progress, issues) = job
        .step(&mut document, 100, &CancellationToken::new())
        .expect("validate numeric cells");
    assert!(progress.complete);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].record_id, RecordId::new(2));
    assert_eq!(issues[0].rule, ValidationRule::Number);

    let mut job =
        ValidationJob::new(&document, 0, ValidationRule::Required).expect("start validation");
    let (_, issues) = job
        .step(&mut document, 100, &CancellationToken::new())
        .expect("validate required cells");
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].record_id, RecordId::new(2));
}

#[test]
fn explicit_visible_export_streams_current_edits_and_header() {
    let (_directory, scratch, mut document) =
        open_document(b"name,kind\nApple,Fruit\nbread,Food\napricot,Fruit\n");
    document
        .apply_transaction(
            &[CellEdit::new(RecordId::new(3), 0, "pear")],
            &CancellationToken::new(),
        )
        .expect("edit source");
    let mut job = LiteralQueryJob::new(
        &document,
        &scratch,
        LiteralFilter {
            needle: "fruit".into(),
            column: Some(1),
            case_sensitive: false,
        },
    )
    .expect("start visible query");
    while !job
        .step(&mut document, 1, &CancellationToken::new())
        .expect("query batch")
        .complete
    {}
    let mut output = Vec::new();
    export_visible(
        &mut document,
        job.projection().expect("completed projection"),
        &CancellationToken::new(),
        &mut output,
    )
    .expect("export visible rows");
    let mut reader = csv::ReaderBuilder::new().from_reader(output.as_slice());
    let mut records = reader.records();
    assert_eq!(
        records
            .next()
            .expect("first row")
            .expect("valid row")
            .iter()
            .collect::<Vec<_>>(),
        ["Apple", "Fruit"]
    );
    assert_eq!(
        records
            .next()
            .expect("second row")
            .expect("valid row")
            .iter()
            .collect::<Vec<_>>(),
        ["pear", "Fruit"]
    );
    assert!(records.next().is_none());
}

#[test]
fn an_incomplete_document_cannot_start_a_full_file_query() {
    let (_directory, scratch, document) =
        open_document_inner(b"name,qty\nApple,2\nPear,3\n", false);
    let query = LiteralQueryJob::new(&document, &scratch, LiteralFilter::all_columns("a", false));
    assert!(matches!(query, Err(QueryError::DocumentIncomplete)));
}
