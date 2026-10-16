//! Bounded grid navigation and rectangular TSV clipboard operations.

use std::io::{self, Write};

use csv::{ReaderBuilder, Terminator, WriterBuilder};

use super::document::{CellEdit, CsvEditorDocument, DocumentError};
use super::parser::{HeaderMode, RecordTotal};
use super::storage::{CancellationToken, RecordId};

pub const MAX_CLIPBOARD_BYTES: usize = 1 << 20;
pub const MAX_CLIPBOARD_CELLS: usize = 16_384;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridPosition {
    pub record_id: RecordId,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridSelection {
    pub anchor: GridPosition,
    pub focus: GridPosition,
}

impl GridSelection {
    pub fn single(position: GridPosition) -> Self {
        Self {
            anchor: position,
            focus: position,
        }
    }

    pub fn bounds(self) -> (u64, u64, usize, usize) {
        (
            self.anchor.record_id.get().min(self.focus.record_id.get()),
            self.anchor.record_id.get().max(self.focus.record_id.get()),
            self.anchor.column.min(self.focus.column),
            self.anchor.column.max(self.focus.column),
        )
    }

    pub fn move_focus(
        &mut self,
        key: NavigationKey,
        row_count: u64,
        column_count: usize,
        extend: bool,
    ) {
        if row_count == 0 || column_count == 0 {
            return;
        }
        let mut row = self.focus.record_id.get().min(row_count - 1);
        let mut column = self.focus.column.min(column_count - 1);
        match key {
            NavigationKey::Up => row = row.saturating_sub(1),
            NavigationKey::Down => row = row.saturating_add(1).min(row_count - 1),
            NavigationKey::Left => column = column.saturating_sub(1),
            NavigationKey::Right => column = column.saturating_add(1).min(column_count - 1),
            NavigationKey::Home => column = 0,
            NavigationKey::End => column = column_count - 1,
            NavigationKey::PageUp => row = row.saturating_sub(32),
            NavigationKey::PageDown => row = row.saturating_add(32).min(row_count - 1),
        }
        self.focus = GridPosition {
            record_id: RecordId::new(row),
            column,
        };
        if !extend {
            self.anchor = self.focus;
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavigationKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditorCommand {
    Undo,
    Redo,
    Copy,
    Paste,
    SelectAll,
}

pub fn editor_command(key: &str, ctrl: bool, shift: bool) -> Option<EditorCommand> {
    if !ctrl {
        return None;
    }
    match key.to_ascii_lowercase().as_str() {
        "z" if shift => Some(EditorCommand::Redo),
        "z" => Some(EditorCommand::Undo),
        "y" => Some(EditorCommand::Redo),
        "c" => Some(EditorCommand::Copy),
        "v" => Some(EditorCommand::Paste),
        "a" => Some(EditorCommand::SelectAll),
        _ => None,
    }
}

#[derive(Debug)]
pub enum ClipboardError {
    TooManyCells,
    TooManyBytes,
    Csv(String),
    Document(DocumentError),
    PasteWouldResizeDocument,
}

impl std::fmt::Display for ClipboardError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyCells => formatter.write_str("clipboard selection exceeds the cell limit"),
            Self::TooManyBytes => formatter.write_str("clipboard text exceeds the 1 MiB limit"),
            Self::Csv(message) => write!(formatter, "invalid tabular clipboard text: {message}"),
            Self::Document(error) => write!(formatter, "{error}"),
            Self::PasteWouldResizeDocument => {
                formatter.write_str("paste cannot add rows or columns; the document is unchanged")
            }
        }
    }
}

impl std::error::Error for ClipboardError {}

impl From<DocumentError> for ClipboardError {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}

/// Copies a rectangular selection as quoted TSV, bounded before any output is built.
pub fn copy_selection(
    document: &mut CsvEditorDocument,
    selection: GridSelection,
    cancellation: &CancellationToken,
) -> Result<String, ClipboardError> {
    let (first_row, last_row, first_column, last_column) = selection.bounds();
    let row_count = last_row - first_row + 1;
    let column_count = (last_column - first_column + 1) as u64;
    let cells = row_count
        .checked_mul(column_count)
        .ok_or(ClipboardError::TooManyCells)?;
    if cells > MAX_CLIPBOARD_CELLS as u64 {
        return Err(ClipboardError::TooManyCells);
    }

    let mut output = Vec::new();
    {
        let mut writer = WriterBuilder::new()
            .delimiter(b'\t')
            .terminator(Terminator::Any(b'\n'))
            .from_writer(LimitWriter(&mut output));
        for row in first_row..=last_row {
            let record = document
                .record(RecordId::new(row), cancellation)
                .map_err(ClipboardError::Document)?;
            let fields: Vec<&str> = (first_column..=last_column)
                .map(|column| record.cell(column).unwrap_or(""))
                .collect();
            writer.write_record(fields).map_err(clipboard_write_error)?;
        }
        writer.flush().map_err(|error| {
            if error.kind() == io::ErrorKind::OutOfMemory {
                ClipboardError::TooManyBytes
            } else {
                ClipboardError::Csv(error.to_string())
            }
        })?;
    }
    String::from_utf8(output).map_err(|error| ClipboardError::Csv(error.to_string()))
}

struct LimitWriter<'a>(&'a mut Vec<u8>);

impl Write for LimitWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some(next_len) = self.0.len().checked_add(bytes.len()) else {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "clipboard size overflow",
            ));
        };
        if next_len > MAX_CLIPBOARD_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "clipboard size limit exceeded",
            ));
        }
        self.0
            .try_reserve(bytes.len())
            .map_err(|error| io::Error::new(io::ErrorKind::OutOfMemory, error))?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn clipboard_write_error(error: csv::Error) -> ClipboardError {
    if matches!(
        error.kind(),
        csv::ErrorKind::Io(source) if source.kind() == io::ErrorKind::OutOfMemory
    ) {
        ClipboardError::TooManyBytes
    } else {
        ClipboardError::Csv(error.to_string())
    }
}

/// Parses quoted TSV and applies it atomically to existing cells only.
///
/// This first editor slice deliberately refuses to grow the document. Pasting a
/// malformed, oversized, or out-of-bounds range leaves every cell unchanged.
pub fn paste_selection(
    document: &mut CsvEditorDocument,
    start: GridPosition,
    input: &str,
    cancellation: &CancellationToken,
) -> Result<usize, ClipboardError> {
    if input.len() > MAX_CLIPBOARD_BYTES {
        return Err(ClipboardError::TooManyBytes);
    }
    let mut reader = ReaderBuilder::new()
        .delimiter(b'\t')
        .has_headers(false)
        .flexible(true)
        .from_reader(input.as_bytes());
    let mut edits = Vec::new();
    let mut row_count = 0u64;
    let mut cell_count = 0usize;
    for row in reader.records() {
        let row = row.map_err(|error| ClipboardError::Csv(error.to_string()))?;
        row_count = row_count
            .checked_add(1)
            .ok_or(ClipboardError::TooManyCells)?;
        cell_count = cell_count
            .checked_add(row.len())
            .ok_or(ClipboardError::TooManyCells)?;
        if cell_count > MAX_CLIPBOARD_CELLS {
            return Err(ClipboardError::TooManyCells);
        }
        edits
            .try_reserve(row.len())
            .map_err(|_| ClipboardError::TooManyCells)?;
        let record_id = start
            .record_id
            .get()
            .checked_add(row_count - 1)
            .ok_or(ClipboardError::PasteWouldResizeDocument)?;
        for (offset, value) in row.iter().enumerate() {
            let column = start
                .column
                .checked_add(offset)
                .ok_or(ClipboardError::PasteWouldResizeDocument)?;
            edits.push(CellEdit::new(RecordId::new(record_id), column, value));
        }
    }
    if edits.is_empty() {
        return Ok(0);
    }

    let total_rows = match document.total() {
        RecordTotal::Exact(total) => total,
        RecordTotal::Unknown | RecordTotal::Provisional(_) => {
            return Err(ClipboardError::PasteWouldResizeDocument);
        }
    };
    let column_limit = document.width_stats().max;
    if row_count > total_rows.saturating_sub(start.record_id.get())
        || edits.iter().any(|edit| edit.address.column >= column_limit)
        || (document.header_mode() == HeaderMode::Present
            && edits.iter().any(|edit| edit.address.record_id.get() == 0))
    {
        return Err(ClipboardError::PasteWouldResizeDocument);
    }
    document
        .apply_transaction(&edits, cancellation)
        .map(|result| match result {
            super::document::ApplyResult::NoChange => 0,
            super::document::ApplyResult::Applied { cell_count, .. } => cell_count,
        })
        .map_err(ClipboardError::Document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_editor::document::CsvEditorDocument;
    use crate::csv_editor::parser::{
        ConfirmedImport, CsvSource, Dialect, HeaderMode, ParserLimits,
    };
    use crate::csv_editor::storage::{ScratchSpace, StorageConfig};
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "native-gui-csv-interaction-{}-{id}",
                std::process::id()
            ));
            fs::create_dir(&path).expect("create fixture directory");
            Self(path)
        }

        fn write(&self, text: &[u8]) -> PathBuf {
            let path = self.0.join("source.csv");
            File::create(&path)
                .and_then(|mut file| file.write_all(text))
                .expect("write fixture");
            path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).expect("remove fixture directory");
        }
    }

    struct Fixture {
        document: CsvEditorDocument,
        scratch: ScratchSpace,
        directory: TestDir,
    }

    impl Fixture {
        fn new(text: &[u8]) -> Self {
            let directory = TestDir::new();
            let path = directory.write(text);
            let scratch = ScratchSpace::create(&directory.0, 1 << 20).expect("scratch");
            let config = StorageConfig::new(3, 64, 1 << 20, 1 << 20).expect("config");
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
            let source = CsvSource::open(&path, config, limits, &cancellation).expect("open");
            let mut parsed = source
                .into_document(
                    ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present)
                        .expect("import"),
                    &scratch,
                )
                .expect("document");
            parsed.index_all(&cancellation).expect("index");
            Self {
                document: CsvEditorDocument::new(parsed),
                scratch,
                directory,
            }
        }
    }

    #[test]
    fn navigation_clamps_and_shift_navigation_keeps_anchor() {
        let mut selection = GridSelection::single(GridPosition {
            record_id: RecordId::new(1),
            column: 0,
        });
        selection.move_focus(NavigationKey::Down, 3, 2, true);
        selection.move_focus(NavigationKey::Right, 3, 2, true);
        assert_eq!(selection.anchor.record_id.get(), 1);
        assert_eq!(selection.bounds(), (1, 2, 0, 1));
        selection.move_focus(NavigationKey::PageDown, 3, 2, false);
        assert_eq!(selection.focus.record_id.get(), 2);
        assert_eq!(selection.anchor, selection.focus);
        selection.move_focus(NavigationKey::End, 3, 2, false);
        assert_eq!(selection.focus.column, 1);
    }

    #[test]
    fn keyboard_shortcuts_are_case_insensitive_and_ignore_unmodified_letters() {
        assert_eq!(editor_command("Z", true, false), Some(EditorCommand::Undo));
        assert_eq!(editor_command("z", true, true), Some(EditorCommand::Redo));
        assert_eq!(editor_command("y", true, false), Some(EditorCommand::Redo));
        assert_eq!(editor_command("c", true, false), Some(EditorCommand::Copy));
        assert_eq!(editor_command("v", true, false), Some(EditorCommand::Paste));
        assert_eq!(
            editor_command("a", true, false),
            Some(EditorCommand::SelectAll)
        );
        assert_eq!(editor_command("a", false, false), None);
        assert_eq!(editor_command("q", true, false), None);
    }

    #[test]
    fn copy_and_paste_round_trip_quoted_multiline_tsv_as_one_undo_step() {
        let mut fixture = Fixture::new(b"name,note\napples,\"ripe\tred\"\npears,\"soft\nsweet\"\n");
        let cancellation = CancellationToken::new();
        let selection = GridSelection {
            anchor: GridPosition {
                record_id: RecordId::new(1),
                column: 0,
            },
            focus: GridPosition {
                record_id: RecordId::new(2),
                column: 1,
            },
        };
        let copied = copy_selection(&mut fixture.document, selection, &cancellation).expect("copy");
        assert_eq!(copied, "apples\t\"ripe\tred\"\npears\t\"soft\nsweet\"\n");
        let pasted = paste_selection(
            &mut fixture.document,
            GridPosition {
                record_id: RecordId::new(1),
                column: 0,
            },
            &copied,
            &cancellation,
        )
        .expect("paste");
        assert_eq!(pasted, 0, "same contents are a no-op");

        let replacement = "oranges\t\"fresh\tfruit\"\nplums\t\"tart\nsweet\"\n";
        assert_eq!(
            paste_selection(
                &mut fixture.document,
                GridPosition {
                    record_id: RecordId::new(1),
                    column: 0,
                },
                replacement,
                &cancellation,
            )
            .expect("paste replacement"),
            4
        );
        assert_eq!(fixture.document.undo_depth(), 1);
        fixture.document.undo().expect("undo paste");
        assert_eq!(
            copy_selection(&mut fixture.document, selection, &cancellation)
                .expect("copy after undo"),
            copied
        );
    }

    #[test]
    fn paste_rejects_header_and_out_of_bounds_atomically() {
        let mut fixture = Fixture::new(b"name,qty\napples,2\n");
        let cancellation = CancellationToken::new();
        for (start, input) in [
            (
                GridPosition {
                    record_id: RecordId::new(0),
                    column: 0,
                },
                "changed\theader",
            ),
            (
                GridPosition {
                    record_id: RecordId::new(1),
                    column: 1,
                },
                "changed\textra",
            ),
        ] {
            assert!(matches!(
                paste_selection(&mut fixture.document, start, input, &cancellation),
                Err(ClipboardError::PasteWouldResizeDocument)
            ));
        }
        assert_eq!(
            copy_selection(
                &mut fixture.document,
                GridSelection::single(GridPosition {
                    record_id: RecordId::new(1),
                    column: 0
                }),
                &cancellation
            )
            .expect("copy original"),
            "apples\n"
        );
        let _ = (&fixture.scratch, &fixture.directory);
    }
}
