#[path = "../examples/common/csv_editor/document.rs"]
#[allow(dead_code)]
mod document;
#[path = "../examples/common/csv_editor/parser.rs"]
#[allow(dead_code)]
mod parser;
#[path = "../examples/common/csv_editor/storage.rs"]
#[allow(dead_code)]
mod storage;

use document::{ApplyResult, CellEdit, CsvEditorDocument, DocumentError};
use parser::{ConfirmedImport, CsvSource, Dialect, HeaderMode, ParserLimits};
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
        let path =
            std::env::temp_dir().join(format!("nrg-csv-document-{}-{id}", std::process::id()));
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
    parsed
        .index_all(&cancellation)
        .expect("index complete fixture");
    (directory, scratch, CsvEditorDocument::new(parsed))
}

fn value(document: &mut CsvEditorDocument, record_id: u64, column: usize) -> String {
    document
        .record(RecordId::new(record_id), &CancellationToken::new())
        .expect("read record")
        .fields[column]
        .clone()
}

#[test]
fn multi_cell_transaction_uses_stable_record_ids_and_undoes_as_one_unit() {
    let (_directory, _scratch, mut document) = open_document(b"name,qty\napples,2\npears,3\n");
    let edits = [
        CellEdit::new(RecordId::new(1), 0, "oranges"),
        CellEdit::new(RecordId::new(2), 1, "4"),
    ];

    assert_eq!(
        document
            .apply_transaction(&edits, &CancellationToken::new())
            .expect("apply transaction"),
        ApplyResult::Applied {
            transaction_id: 1,
            cell_count: 2
        }
    );
    assert_eq!(value(&mut document, 1, 0), "oranges");
    assert_eq!(value(&mut document, 2, 1), "4");
    assert!(document.is_dirty());

    assert_eq!(document.undo().expect("undo transaction"), Some(2));
    assert_eq!(value(&mut document, 1, 0), "apples");
    assert_eq!(value(&mut document, 2, 1), "3");
    assert!(!document.is_dirty());
    assert_eq!(document.redo().expect("redo transaction"), Some(2));
    assert_eq!(value(&mut document, 1, 0), "oranges");
    assert_eq!(value(&mut document, 2, 1), "4");
    assert!(document.is_dirty());
}

#[test]
fn rejected_batch_and_duplicate_target_leave_document_and_history_untouched() {
    let (_directory, _scratch, mut document) = open_document(b"name,qty\napples,2\n");
    let invalid_batch = [
        CellEdit::new(RecordId::new(1), 0, "oranges"),
        CellEdit::new(RecordId::new(1), 2, "extra"),
    ];
    assert!(matches!(
        document.apply_transaction(&invalid_batch, &CancellationToken::new()),
        Err(DocumentError::ColumnOutOfBounds {
            record_id: 1,
            column: 2,
            width: 2
        })
    ));
    assert_eq!(value(&mut document, 1, 0), "apples");
    assert_eq!(document.undo_depth(), 0);

    let duplicate = [
        CellEdit::new(RecordId::new(1), 0, "oranges"),
        CellEdit::new(RecordId::new(1), 0, "pears"),
    ];
    assert!(matches!(
        document.apply_transaction(&duplicate, &CancellationToken::new()),
        Err(DocumentError::DuplicateCell {
            record_id: 1,
            column: 0
        })
    ));
    assert_eq!(value(&mut document, 1, 0), "apples");
    assert_eq!(document.undo_depth(), 0);
}

#[test]
fn no_op_and_edit_branching_preserve_dirty_and_redo_semantics() {
    let (_directory, _scratch, mut document) = open_document(b"name,qty\napples,2\n");
    let token = CancellationToken::new();

    assert_eq!(
        document
            .apply_transaction(&[CellEdit::new(RecordId::new(1), 0, "apples")], &token)
            .expect("no-op edit"),
        ApplyResult::NoChange
    );
    assert_eq!(document.undo_depth(), 0);

    document
        .apply_transaction(&[CellEdit::new(RecordId::new(1), 0, "oranges")], &token)
        .expect("apply first edit");
    document.undo().expect("undo first edit");
    assert_eq!(document.redo_depth(), 1);

    document
        .apply_transaction(&[CellEdit::new(RecordId::new(1), 0, "pears")], &token)
        .expect("apply new branch");
    assert_eq!(document.redo_depth(), 0);
    assert!(document.redo().expect("redo after branch").is_none());
    assert_eq!(value(&mut document, 1, 0), "pears");
}

#[test]
fn restoring_original_value_clears_dirty_state_without_losing_history() {
    let (_directory, _scratch, mut document) = open_document(b"name,qty\napples,2\n");
    let token = CancellationToken::new();

    document
        .apply_transaction(&[CellEdit::new(RecordId::new(1), 0, "oranges")], &token)
        .expect("apply edit");
    document
        .apply_transaction(&[CellEdit::new(RecordId::new(1), 0, "apples")], &token)
        .expect("restore original");
    assert!(!document.is_dirty());
    assert_eq!(document.undo_depth(), 2);
    assert_eq!(document.undo().expect("undo restore"), Some(1));
    assert!(document.is_dirty());
    assert_eq!(value(&mut document, 1, 0), "oranges");
}
