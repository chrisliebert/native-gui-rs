//! Headless CSV editor walkthrough covering import, edit, undo and clipboard.

#[path = "common/csv_editor/mod.rs"]
mod csv_editor;

use csv_editor::shell::{button_icons, CsvEditorApp};
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{AppFlow, GuiResult, Ui, UiEvent};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

fn dispatch(
    app: &mut CsvEditorApp,
    ui: &mut Ui<MockBackend>,
    event: UiEvent,
) -> GuiResult<AppFlow> {
    app.update(ui, event)
}

fn main() -> GuiResult<()> {
    let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "native-gui-mock-csv-{}-{id}.csv",
        std::process::id()
    ));
    let mut sample = String::from("name,qty\napples,2\npears,3\n");
    for number in 4..=20 {
        sample.push_str(&format!("item-{number},{number}\n"));
    }
    fs::write(&path, sample).map_err(|error| native_gui::GuiError::Backend(error.to_string()))?;

    let mut ui = Ui::new(MockBackend::default());
    let mut app = CsvEditorApp::new();
    let window = app.build(&mut ui)?;
    let ids = app
        .widget_ids()
        .ok_or_else(|| native_gui::GuiError::Backend("CSV widgets were not built".into()))?;
    assert_eq!(window, ids.window);
    assert_eq!(ui.backend().shown, vec![window]);
    assert_eq!(
        ui.widget(window).and_then(|spec| spec.size),
        Some((1040, 720)),
        "declarative Window::new(..).size(..) sets the window size via render (B-1055)"
    );
    assert_eq!(
        ui.backend().size_writes.get(&window).copied(),
        Some(1),
        "window size should be applied exactly once during declarative render"
    );
    let icon_table = button_icons(&ids);
    assert_eq!(
        icon_table.len(),
        14,
        "every art-capable button carries a role"
    );
    for (widget_id, role) in icon_table {
        assert_eq!(
            ui.widget(widget_id).and_then(|spec| spec.icon),
            Some(role),
            "the shared spec should record {role:?} for widget {widget_id:?}"
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&widget_id)
                .and_then(|spec| spec.icon),
            Some(role),
            "the backend should record {role:?} for widget {widget_id:?}"
        );
    }
    let initial_grid_size = ui.widget(ids.grid).and_then(|spec| spec.size);
    ui.compute_layout(window, 1260.0, 900.0)?;
    let resized_grid_size = ui.widget(ids.grid).and_then(|spec| spec.size);
    assert!(
        initial_grid_size.zip(resized_grid_size).is_some_and(
            |((old_width, old_height), (new_width, new_height))| {
                new_width > old_width && new_height > old_height
            }
        ),
        "the data grid should expand with the resizable window"
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.open,
            selected: Some(path.display().to_string()),
            index: None,
        },
    )?;
    assert!(ui
        .widget(ids.status)
        .and_then(|spec| spec.text.as_deref())
        .is_some_and(|text| text.contains("Preview:")));

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.confirm_import,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid).map(|spec| spec.data_grid_rows.len()),
        Some(16)
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::GridCellClicked {
            widget_id: ids.grid,
            row: 1,
            col: 0,
        },
    )?;
    ui.set_text(ids.inspector, "oranges")?;
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.apply,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("oranges")
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.undo,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("apples")
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.redo,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("oranges")
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::KeyDown {
            widget_id: ids.grid,
            key: "z".to_owned(),
            ctrl: true,
            shift: false,
            alt: false,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("apples")
    );
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::KeyDown {
            widget_id: ids.grid,
            key: "z".to_owned(),
            ctrl: true,
            shift: true,
            alt: false,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("oranges")
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::KeyDown {
            widget_id: ids.grid,
            key: "c".to_owned(),
            ctrl: true,
            shift: false,
            alt: false,
        },
    )?;
    assert!(ui
        .backend()
        .clipboard
        .as_deref()
        .is_some_and(|text| text.contains("oranges")));

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::GridCellClicked {
            widget_id: ids.grid,
            row: 15,
            col: 0,
        },
    )?;
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::KeyDown {
            widget_id: ids.grid,
            key: "Down".to_owned(),
            ctrl: false,
            shift: false,
            alt: false,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid).map(|spec| spec.data_grid_rows.len()),
        Some(5),
        "crossing the indexed page boundary should retain the header row and reveal the next page"
    );
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.first())
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("name")
    );
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("item-17")
    );

    // Filter rows for "pears"
    ui.set_text(ids.filter_input, "pears")?;
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.filter_button,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid).map(|spec| spec.data_grid_rows.len()),
        Some(2),
        "filtered view should contain header row and matching row"
    );
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("pears")
    );

    // Edit intended source row while filter is active
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::GridCellClicked {
            widget_id: ids.grid,
            row: 1,
            col: 0,
        },
    )?;
    ui.set_text(ids.inspector, "bosc-pears")?;
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.apply,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("bosc-pears")
    );

    // Undo edit under active filter
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.undo,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("pears")
    );

    // Validation check
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.validate_button,
        },
    )?;
    assert!(
        ui.widget(ids.status)
            .and_then(|spec| spec.text.as_deref())
            .is_some_and(|text| text.contains("Validation:")),
        "validation status should report issues summary"
    );

    // Export visible rows
    let export_path = std::env::temp_dir().join(format!(
        "native-gui-mock-export-{}-{id}.csv",
        std::process::id()
    ));
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.export_button,
            selected: Some(export_path.display().to_string()),
            index: None,
        },
    )?;
    assert!(export_path.exists(), "export visible should create file");
    let exported = fs::read_to_string(&export_path)
        .map_err(|error| native_gui::GuiError::Backend(error.to_string()))?;
    assert!(exported.contains("name,qty"));
    assert!(exported.contains("pears,3"));
    assert!(
        !exported.contains("item-10"),
        "hidden rows must not be exported"
    );
    let _ = fs::remove_file(export_path);

    // Reset view
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.reset_view,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid).map(|spec| spec.data_grid_rows.len()),
        Some(16),
        "reset view should restore full page"
    );

    // Sort column 0 ascending
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.sort_button,
        },
    )?;
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("item-10"),
        "sorted column 0 should place alphabetical item rows correctly"
    );

    // Reset view before close
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: ids.reset_view,
        },
    )?;

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::CloseRequested {
            widget_id: ids.window,
        },
    )?;
    let (token, title) = ui
        .backend()
        .confirm_requests
        .last()
        .map(|(token, title, _)| (*token, title.clone()))
        .ok_or_else(|| native_gui::GuiError::Backend("dirty close was not confirmed".into()))?;
    assert_eq!(title, "Discard CSV edits?");
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::DialogResponse {
            token,
            confirmed: false,
        },
    )?;
    assert_eq!(ui.backend().shown, vec![window]);
    assert_eq!(ui.backend().close_guards.get(&window), Some(&true));

    ui.show(window)?;
    println!(
        "mock_csv_editor PASS — import, responsive paging, edit/history, filter/sort/validate/export, keyboard/TSV clipboard and dirty-close guard; {} widgets",
        ui.widget_count()
    );
    drop(app);
    drop(ui);
    fs::remove_file(path).map_err(|error| native_gui::GuiError::Backend(error.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests_b707 {
    use super::*;
    use csv_editor::document::{CsvEditorDocument, IndexingJob};
    use csv_editor::parser::{ConfirmedImport, CsvSource, Dialect, HeaderMode, ParserLimits};
    use csv_editor::storage::{
        record_index_byte_offset, CancellationToken, DiskOffsetIndex, RecordId, ScratchSpace,
        SourceOffset, StorageConfig, StorageError,
    };

    #[test]
    fn test_large_file_chunked_indexing_and_cancellation() {
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-mock-chunk-{}-{id}.csv",
            std::process::id()
        ));
        let mut sample = String::from("id,val\n");
        for i in 1..=120 {
            sample.push_str(&format!("{i},val_{i}\n"));
        }
        fs::write(&path, &sample).unwrap();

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
        let mut doc = CsvEditorDocument::new(parsed);

        // Step in chunks of 30
        let job = IndexingJob::new(30);
        let p1 = job.step(&mut doc).unwrap();
        assert_eq!(p1.indexed_records, 30);
        assert!(!p1.is_complete);
        assert!(p1.is_provisional);

        let p2 = job.step(&mut doc).unwrap();
        assert_eq!(p2.indexed_records, 60);

        // Cancel the job
        job.cancel();
        assert!(job.is_cancelled());
        assert!(job.step(&mut doc).is_err());

        // Resume with new job
        let resume = IndexingJob::new(50);
        let p_done = resume.run_to_completion(&mut doc).unwrap();
        assert!(p_done.is_complete);
        assert_eq!(p_done.indexed_records, 121); // header + 120

        doc.close();
        let _ = scratch.cleanup();
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_bounded_page_cache_eviction() {
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "native-gui-mock-lru-{}-{id}.csv",
            std::process::id()
        ));
        let mut sample = String::from("col\n");
        for i in 1..=20 {
            sample.push_str(&format!("row_{i}\n"));
        }
        fs::write(&path, &sample).unwrap();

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
        let cancel = CancellationToken::new();
        let source = CsvSource::open(&path, config, limits, &cancel).unwrap();
        let scratch = ScratchSpace::create(&std::env::temp_dir(), 64 * 1024 * 1024).unwrap();
        let import = ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present).unwrap();
        let parsed = source.into_document(import, &scratch).unwrap();
        let mut doc = CsvEditorDocument::new(parsed);
        doc.index_all(&cancel).unwrap();

        doc.set_record_cache_capacity(2);
        assert_eq!(doc.record_cache_stats(), (0, 0, 0, 0));

        let _ = doc.record(RecordId::new(1), &cancel).unwrap();
        let _ = doc.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(doc.record_cache_stats(), (2, 0, 2, 0));

        // Read 1 again -> hit!
        let _ = doc.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(doc.record_cache_stats(), (2, 1, 2, 0));

        // Read 3 -> evicts record 2 (since 1 was MRU)
        let _ = doc.record(RecordId::new(3), &cancel).unwrap();
        assert_eq!(doc.record_cache_stats(), (2, 1, 3, 1));

        doc.close();
        let _ = scratch.cleanup();
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_64_bit_offset_safety_limits() {
        let scratch_dir = std::env::temp_dir();
        let space = ScratchSpace::create(&scratch_dir, 64 * 1024).unwrap();
        let large_source_len = 10 * 1024 * 1024 * 1024; // 10 GiB source (> 4 GiB)
        let mut index = DiskOffsetIndex::create(&space, large_source_len).unwrap();
        let cancel = CancellationToken::new();

        // Append 64-bit offsets crossing the 4 GiB boundary
        let id0 = index.append(SourceOffset::new(0), &cancel).unwrap();
        let id1 = index
            .append(SourceOffset::new(0xFFFF_FFFF), &cancel)
            .unwrap(); // 4 GiB - 1
        let id2 = index
            .append(SourceOffset::new(0x1_0000_0000), &cancel)
            .unwrap(); // 4 GiB
        let id3 = index
            .append(SourceOffset::new(0x2_0000_0000), &cancel)
            .unwrap(); // 8 GiB

        assert_eq!(index.get(id0, &cancel).unwrap().get(), 0);
        assert_eq!(index.get(id1, &cancel).unwrap().get(), 0xFFFF_FFFF);
        assert_eq!(index.get(id2, &cancel).unwrap().get(), 0x1_0000_0000);
        assert_eq!(index.get(id3, &cancel).unwrap().get(), 0x2_0000_0000);

        // Checked multiplication and offset overflow
        assert!(matches!(
            record_index_byte_offset(RecordId::new(u64::MAX)),
            Err(StorageError::OffsetOverflow)
        ));

        drop(index);
        let _ = space.cleanup();
    }
}

#[cfg(test)]
mod tests_b708 {
    use super::*;
    use csv_editor::document::{CellEdit, CsvEditorDocument, DocumentError};
    use csv_editor::interaction::{
        copy_selection, paste_selection, ClipboardError, GridPosition, GridSelection,
        MAX_CLIPBOARD_BYTES,
    };
    use csv_editor::parser::{
        ConfirmedImport, CsvSource, Dialect, HeaderMode, NewlineStyle, ParseError, ParserLimits,
    };
    use csv_editor::persistence::{
        compute_source_fingerprint, save_document_atomic, PersistenceError, SaveOptions,
    };
    use csv_editor::query::{export_visible, LiteralFilter, LiteralQueryJob};
    use csv_editor::shell::CsvEditorApp;
    use csv_editor::storage::{CancellationToken, RecordId, ScratchSpace, StorageConfig};
    use native_gui::backend::mock::MockBackend;
    use native_gui::{AppFlow, Ui, UiEvent};
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_B708_ID: AtomicU64 = AtomicU64::new(1000);

    struct B708Fixture {
        path: std::path::PathBuf,
        scratch: ScratchSpace,
    }

    impl B708Fixture {
        fn new(content: &[u8]) -> Self {
            let id = NEXT_B708_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "native-gui-test-b708-{}-{id}.csv",
                std::process::id()
            ));
            fs::write(&path, content).unwrap();
            let scratch = ScratchSpace::create(&std::env::temp_dir(), 64 * 1024 * 1024).unwrap();
            Self { path, scratch }
        }

        fn open_doc(
            &self,
            dialect: Dialect,
            header: HeaderMode,
            limits: Option<ParserLimits>,
        ) -> Result<CsvEditorDocument, ParseError> {
            let config = StorageConfig::new(4096, 64 * 1024, 256 * 1024, 64 * 1024 * 1024).unwrap();
            let default_limits = ParserLimits {
                max_field_bytes: 64 * 1024,
                max_record_bytes: 64 * 1024,
                max_columns: 128,
                sniff_bytes: 4096,
                sniff_records: 32,
                preview_records: 32,
                preview_bytes: 64 * 1024,
            };
            let limits = limits.unwrap_or(default_limits);
            let cancel = CancellationToken::new();
            let source = CsvSource::open(&self.path, config, limits, &cancel)?;
            let import = ConfirmedImport::explicit(dialect, header)?;
            let parsed = source.into_document(import, &self.scratch)?;
            let mut doc = CsvEditorDocument::new(parsed);
            doc.index_all(&cancel).map_err(|e| match e {
                DocumentError::Parse(p) => p,
                _ => ParseError::Internal("indexing failed"),
            })?;
            Ok(doc)
        }
    }

    impl Drop for B708Fixture {
        fn drop(&mut self) {
            let _ = self.scratch.cleanup();
            let _ = fs::remove_file(&self.path);
        }
    }

    #[test]
    fn test_golden_corpus_rfc4180_standard_and_crlf_lf() {
        let crlf_content = b"id,name,notes\r\n1,\"Alice\",\"Has \"\"quotes\"\" inside\"\r\n2,\"Bob\",\"Normal text\"\r\n";
        let fixture_crlf = B708Fixture::new(crlf_content);
        let mut doc_crlf = fixture_crlf
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        assert_eq!(doc_crlf.format().newline, NewlineStyle::Crlf);

        let cancel = CancellationToken::new();
        let r0 = doc_crlf.record(RecordId::new(0), &cancel).unwrap();
        assert_eq!(r0.fields, vec!["id", "name", "notes"]);

        let r1 = doc_crlf.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.fields, vec!["1", "Alice", "Has \"quotes\" inside"]);

        let r2 = doc_crlf.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(r2.fields, vec!["2", "Bob", "Normal text"]);

        let lf_content = b"id,name,notes\n1,\"Alice\",\"Has \"\"quotes\"\" inside\"\n2,\"Bob\",\"Normal text\"\n";
        let fixture_lf = B708Fixture::new(lf_content);
        let doc_lf = fixture_lf
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        assert_eq!(doc_lf.format().newline, NewlineStyle::Lf);
    }

    #[test]
    fn test_golden_corpus_delimiters_semicolons_and_tabs() {
        let semicolon_content = b"name;dept;salary\nAlice;Engineering;95000\nBob;Marketing;85000\n";
        let fixture_semi = B708Fixture::new(semicolon_content);
        let mut dialect_semi = Dialect::default();
        dialect_semi.delimiter = b';';
        let mut doc_semi = fixture_semi
            .open_doc(dialect_semi, HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();
        let r1 = doc_semi.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.fields, vec!["Alice", "Engineering", "95000"]);

        let tab_content = b"id\tcountry\tcode\n1\tCanada\tCA\n2\tJapan\tJP\n";
        let fixture_tab = B708Fixture::new(tab_content);
        let mut dialect_tab = Dialect::default();
        dialect_tab.delimiter = b'\t';
        let mut doc_tab = fixture_tab
            .open_doc(dialect_tab, HeaderMode::Present, None)
            .unwrap();
        let r2 = doc_tab.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(r2.fields, vec!["2", "Japan", "JP"]);
    }

    #[test]
    fn test_golden_corpus_multiline_fields_and_escaped_quotes() {
        let content = b"title,description\nItem 1,\"Line 1\nLine 2\nLine 3 with \"\"quotes\"\"\"\nItem 2,\"Single line\"\n";
        let fixture = B708Fixture::new(content);
        let mut doc = fixture
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();

        assert_eq!(doc.total(), csv_editor::parser::RecordTotal::Exact(3));
        let r1 = doc.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.cell(0), Some("Item 1"));
        assert_eq!(r1.cell(1), Some("Line 1\nLine 2\nLine 3 with \"quotes\""));

        let r2 = doc.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(r2.cell(0), Some("Item 2"));
        assert_eq!(r2.cell(1), Some("Single line"));
    }

    #[test]
    fn test_golden_corpus_unicode_utf8() {
        let content = "city,greeting,symbol\nTokyo,こんにちは,🇯🇵\nMünchen,Grüß Gott,🥨\nNairobi,Habari,🌍\nAthens,Γειά σας,🏛️\n".as_bytes();
        let fixture = B708Fixture::new(content);
        let mut doc = fixture
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();

        let r1 = doc.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.fields, vec!["Tokyo", "こんにちは", "🇯🇵"]);

        let r2 = doc.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(r2.fields, vec!["München", "Grüß Gott", "🥨"]);

        let r3 = doc.record(RecordId::new(3), &cancel).unwrap();
        assert_eq!(r3.fields, vec!["Nairobi", "Habari", "🌍"]);

        let r4 = doc.record(RecordId::new(4), &cancel).unwrap();
        assert_eq!(r4.fields, vec!["Athens", "Γειά σας", "🏛️"]);
    }

    #[test]
    fn test_golden_corpus_ragged_rows_and_empty_records() {
        let content = b"a,b,c\n1,2\n3,4,5,6\n,,9\n\n";
        let fixture = B708Fixture::new(content);
        let mut doc = fixture
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();

        assert!(
            doc.width_stats().ragged,
            "ragged width variance must be detected"
        );

        // Row 1: only 2 columns present (cell 2 is absent => None)
        let r1 = doc.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.cell(0), Some("1"));
        assert_eq!(r1.cell(1), Some("2"));
        assert_eq!(r1.cell(2), None);

        // Row 2: 4 columns present
        let r2 = doc.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(r2.fields, vec!["3", "4", "5", "6"]);

        // Row 3: empty first two cells (present => Some("")), third is 9
        let r3 = doc.record(RecordId::new(3), &cancel).unwrap();
        assert_eq!(r3.cell(0), Some(""));
        assert_eq!(r3.cell(1), Some(""));
        assert_eq!(r3.cell(2), Some("9"));

        // Row 4: blank line => zero-width record
        let r4 = doc.record(RecordId::new(4), &cancel).unwrap();
        assert_eq!(r4.fields.len(), 0);
        assert_eq!(r4.cell(0), None);
    }

    #[test]
    fn test_end_to_end_model_fidelity_edit_filter_save_reopen() {
        let content = b"id,product,category,price\n1,Apple,Fruit,1.50\n2,Carrot,Vegetable,0.80\n3,Banana,Fruit,0.90\n4,Broccoli,Vegetable,1.20\n5,Cherry,Fruit,3.00\n6,Spinach,Vegetable,1.10\n7,Date,Fruit,2.50\n8,Potato,Vegetable,0.50\n9,Elderberry,Fruit,4.00\n10,Tomato,Fruit,1.00\n";
        let fixture = B708Fixture::new(content);
        let mut doc = fixture
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();

        // 1. Edit cells
        doc.apply_transaction(
            &[CellEdit::new(RecordId::new(1), 1, "Honeycrisp Apple")],
            &cancel,
        )
        .unwrap();
        doc.apply_transaction(
            &[CellEdit::new(RecordId::new(7), 1, "Medjool Date")],
            &cancel,
        )
        .unwrap();
        assert!(doc.is_dirty(), "uncommitted edits mark document dirty");

        // 2. Filter for "Vegetable"
        let filter = LiteralFilter::all_columns("Vegetable", false);
        let mut job = LiteralQueryJob::new(&doc, &fixture.scratch, filter).unwrap();
        let progress = job.step(&mut doc, 100, &cancel).unwrap();
        assert!(progress.complete);
        let mut projection = job.into_projection().unwrap();
        assert_eq!(projection.len(), 4, "4 vegetable rows match filter");

        // 3. Export visible rows -> proves only filtered rows exported
        let export_path = std::env::temp_dir().join(format!(
            "native-gui-test-b708-export-{}.csv",
            NEXT_B708_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let export_file = fs::File::create(&export_path).unwrap();
        export_visible(&mut doc, &mut projection, &cancel, export_file).unwrap();
        let exported_text = fs::read_to_string(&export_path).unwrap();
        assert!(exported_text.contains("Carrot"));
        assert!(exported_text.contains("Broccoli"));
        assert!(exported_text.contains("Spinach"));
        assert!(exported_text.contains("Potato"));
        assert!(!exported_text.contains("Apple"));
        assert!(!exported_text.contains("Date"));
        let _ = fs::remove_file(&export_path);

        // 4. Save As full document -> proves hidden rows retained and edits preserved
        let save_as_path = std::env::temp_dir().join(format!(
            "native-gui-test-b708-saveas-{}.csv",
            NEXT_B708_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let save_options = SaveOptions::default();
        save_document_atomic(&mut doc, &save_as_path, &save_options, &cancel).unwrap();
        assert!(!doc.is_dirty(), "saved document clears dirty state");

        // 5. Reopen saved document from disk
        let reopen_scratch = ScratchSpace::create(&std::env::temp_dir(), 64 * 1024 * 1024).unwrap();
        let source = CsvSource::open(
            &save_as_path,
            StorageConfig::new(4096, 64 * 1024, 256 * 1024, 64 * 1024 * 1024).unwrap(),
            ParserLimits {
                max_field_bytes: 64 * 1024,
                max_record_bytes: 64 * 1024,
                max_columns: 128,
                sniff_bytes: 4096,
                sniff_records: 32,
                preview_records: 32,
                preview_bytes: 64 * 1024,
            },
            &cancel,
        )
        .unwrap();
        let parsed = source
            .into_document(
                ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present).unwrap(),
                &reopen_scratch,
            )
            .unwrap();
        let mut reopened = CsvEditorDocument::new(parsed);
        reopened.index_all(&cancel).unwrap();

        assert_eq!(
            reopened.total(),
            csv_editor::parser::RecordTotal::Exact(11),
            "all 10 rows + 1 header retained in saved document"
        );
        // Verify modified rows
        let r1 = reopened.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.cell(1), Some("Honeycrisp Apple"));
        let r7 = reopened.record(RecordId::new(7), &cancel).unwrap();
        assert_eq!(r7.cell(1), Some("Medjool Date"));

        // Verify rows that were hidden during filter
        let r2 = reopened.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(r2.cell(1), Some("Carrot"));
        let r3 = reopened.record(RecordId::new(3), &cancel).unwrap();
        assert_eq!(r3.cell(1), Some("Banana"));
        let r10 = reopened.record(RecordId::new(10), &cancel).unwrap();
        assert_eq!(r10.cell(1), Some("Tomato"));

        reopened.close();
        let _ = reopen_scratch.cleanup();
        let _ = fs::remove_file(&save_as_path);
    }

    #[test]
    fn test_fault_handling_partial_load_refusal() {
        // 1. Invalid UTF-8 sequence
        let invalid_utf8 = b"col1,col2\nvalid_text,\xFF\xFE\xFD\n";
        let fixture_utf8 = B708Fixture::new(invalid_utf8);
        let res_utf8 = fixture_utf8.open_doc(Dialect::default(), HeaderMode::Present, None);
        assert!(
            matches!(
                res_utf8,
                Err(ParseError::InvalidUtf8 { .. }) | Err(ParseError::UnsupportedEncoding(_))
            ),
            "invalid UTF-8 must refuse partial or corrupt load"
        );

        // 2. Unterminated quote
        let unclosed_quote = b"col1,col2\nval1,\"this quote is never closed at end of file";
        let fixture_quote = B708Fixture::new(unclosed_quote);
        let res_quote = fixture_quote.open_doc(Dialect::default(), HeaderMode::Present, None);
        assert!(
            matches!(res_quote, Err(ParseError::UnterminatedQuote { .. })),
            "unterminated quote must refuse corrupt load"
        );

        // 3. Oversized field exceeding parser limit
        let oversized = b"col1,col2\nshort,this_is_an_oversized_field_exceeding_the_budget\n";
        let fixture_over = B708Fixture::new(oversized);
        let tight_limits = ParserLimits {
            max_field_bytes: 12,
            max_record_bytes: 64,
            max_columns: 16,
            sniff_bytes: 1024,
            sniff_records: 16,
            preview_records: 16,
            preview_bytes: 1024,
        };
        let res_over =
            fixture_over.open_doc(Dialect::default(), HeaderMode::Present, Some(tight_limits));
        assert!(
            matches!(res_over, Err(ParseError::FieldTooLarge { .. })),
            "oversized field must fail with FieldTooLarge"
        );
    }

    #[test]
    fn test_fault_handling_active_editor_close_prompts() {
        let content = b"name,val\nitem1,10\nitem2,20\n";
        let fixture = B708Fixture::new(content);

        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let window = app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();

        // Open and import
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(fixture.path.display().to_string()),
                index: None,
            },
        )
        .unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .unwrap();

        // Edit cell to make dirty
        app.update(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.grid,
                row: 1,
                col: 0,
            },
        )
        .unwrap();
        ui.set_text(ids.inspector, "item1-edited").unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.apply,
            },
        )
        .unwrap();

        // Request close while dirty
        app.update(
            &mut ui,
            UiEvent::CloseRequested {
                widget_id: ids.window,
            },
        )
        .unwrap();
        let (token, title) = ui
            .backend()
            .confirm_requests
            .last()
            .map(|(t, tit, _)| (*t, tit.clone()))
            .expect("confirm prompt must be queued");
        assert_eq!(title, "Discard CSV edits?");

        // 1. Cancel close (confirmed: false)
        let flow1 = app
            .update(
                &mut ui,
                UiEvent::DialogResponse {
                    token,
                    confirmed: false,
                },
            )
            .unwrap();
        assert_eq!(flow1, AppFlow::Continue);
        assert_eq!(ui.backend().shown, vec![window], "window remains shown");
        assert_eq!(
            ui.backend().close_guards.get(&window),
            Some(&true),
            "close guard remains active"
        );

        // 2. Confirm close (confirmed: true)
        app.update(
            &mut ui,
            UiEvent::CloseRequested {
                widget_id: ids.window,
            },
        )
        .unwrap();
        let new_token = ui.backend().confirm_requests.last().unwrap().0;
        let flow2 = app
            .update(
                &mut ui,
                UiEvent::DialogResponse {
                    token: new_token,
                    confirmed: true,
                },
            )
            .unwrap();
        assert_eq!(flow2, AppFlow::Exit);
        assert_eq!(
            ui.backend().close_guards.get(&window),
            Some(&false),
            "close guard cleared on confirmed exit"
        );
    }

    #[test]
    fn test_fault_handling_save_errors_and_external_changes() {
        let content = b"name,val\nalpha,1\nbeta,2\n";
        let fixture = B708Fixture::new(content);
        let mut doc = fixture
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();

        // 1. Destination is a directory
        let temp_dir = std::env::temp_dir();
        let err_dir = save_document_atomic(&mut doc, &temp_dir, &SaveOptions::default(), &cancel);
        assert!(matches!(
            err_dir,
            Err(PersistenceError::DestinationIsDirectory(_))
        ));

        // 2. Parent directory does not exist
        let nonexistent = temp_dir.join("nonexistent_subfolder_xyz/target.csv");
        let err_parent =
            save_document_atomic(&mut doc, &nonexistent, &SaveOptions::default(), &cancel);
        assert!(matches!(
            err_parent,
            Err(PersistenceError::ParentDirectoryNotFound(_))
        ));

        // 3. External modification detection
        let target_file = temp_dir.join(format!(
            "native-gui-test-ext-{}.csv",
            NEXT_B708_ID.fetch_add(1, Ordering::Relaxed)
        ));
        save_document_atomic(&mut doc, &target_file, &SaveOptions::default(), &cancel).unwrap();
        let orig_fingerprint = compute_source_fingerprint(&target_file, &cancel).unwrap();

        // Modify file on disk externally
        fs::write(&target_file, b"name,val\nmodified_by_another_process,99\n").unwrap();

        // Attempt save expecting original fingerprint without allow_external_overwrite
        let opt_guarded = SaveOptions {
            expected_fingerprint: Some(&orig_fingerprint),
            allow_external_overwrite: false,
            spreadsheet_safe: false,
        };
        let err_ext = save_document_atomic(&mut doc, &target_file, &opt_guarded, &cancel);
        assert!(matches!(
            err_ext,
            Err(PersistenceError::ExternalModificationDetected { .. })
        ));

        // Verify disk content was NOT destroyed
        let disk_text = fs::read_to_string(&target_file).unwrap();
        assert!(disk_text.contains("modified_by_another_process"));

        // Save with overwrite allowed succeeds
        let opt_overwrite = SaveOptions {
            expected_fingerprint: Some(&orig_fingerprint),
            allow_external_overwrite: true,
            spreadsheet_safe: false,
        };
        assert!(save_document_atomic(&mut doc, &target_file, &opt_overwrite, &cancel).is_ok());

        let _ = fs::remove_file(&target_file);
    }

    #[test]
    fn test_fault_handling_clipboard_multiline_and_bounds() {
        let content = b"a,b,c\n1,2,3\n4,5,6\n7,8,9\n";
        let fixture = B708Fixture::new(content);
        let mut doc = fixture
            .open_doc(Dialect::default(), HeaderMode::Present, None)
            .unwrap();
        let cancel = CancellationToken::new();

        // 1. Copy rectangular selection to TSV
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
        let tsv = copy_selection(&mut doc, selection, &cancel).unwrap();
        assert_eq!(tsv, "1\t2\n4\t5\n");

        // 2. Paste multiline quoted TSV
        let multiline_tsv = "\"line1\nline2\"\t\"new2\"\n";
        let pasted = paste_selection(
            &mut doc,
            GridPosition {
                record_id: RecordId::new(1),
                column: 0,
            },
            multiline_tsv,
            &cancel,
        )
        .unwrap();
        assert_eq!(pasted, 2, "2 cells updated in atomic paste transaction");
        let r1 = doc.record(RecordId::new(1), &cancel).unwrap();
        assert_eq!(r1.cell(0), Some("line1\nline2"));
        assert_eq!(r1.cell(1), Some("new2"));

        // 3. Reject oversized clipboard bytes
        let huge_tsv = "x".repeat(MAX_CLIPBOARD_BYTES + 1);
        let res_huge = paste_selection(
            &mut doc,
            GridPosition {
                record_id: RecordId::new(1),
                column: 0,
            },
            &huge_tsv,
            &cancel,
        );
        assert!(matches!(res_huge, Err(ClipboardError::TooManyBytes)));

        // 4. Reject paste that would resize / overflow document bounds
        let overflow_tsv = "val1\tval2\tval3\tval4\tval5\n"; // 5 columns on 3-col doc
        let res_overflow = paste_selection(
            &mut doc,
            GridPosition {
                record_id: RecordId::new(1),
                column: 1,
            },
            overflow_tsv,
            &cancel,
        );
        assert!(
            matches!(res_overflow, Err(ClipboardError::PasteWouldResizeDocument)),
            "out-of-bounds paste must be rejected without mutating document"
        );
    }

    #[test]
    fn test_b1459_undo_enabled_after_edit_and_header_only_records_count() {
        // 1. Header-only file reports "Indexed 0 records · ready" (B-1459)
        let header_only_content = b"name,age,role\n";
        let fixture_header = B708Fixture::new(header_only_content);

        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let _window = app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();

        // Initially Undo is disabled
        assert_eq!(ui.widget(ids.undo).and_then(|w| w.enabled), Some(false));

        // Open header-only file and confirm import
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(fixture_header.path.display().to_string()),
                index: None,
            },
        )
        .unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .unwrap();

        // Header-only must report 0 records (B-1459)
        let status = ui
            .widget(ids.status)
            .and_then(|s| s.text.clone())
            .unwrap_or_default();
        assert_eq!(status, "Indexed 0 records · ready");

        // 2. Multi-row file: editing a cell enables the Undo button (B-1459)
        let content = b"name,val\nitem1,10\nitem2,20\n";
        let fixture = B708Fixture::new(content);

        let mut ui = Ui::new(MockBackend::default());
        let mut app = CsvEditorApp::new();
        let _window = app.build(&mut ui).unwrap();
        let ids = app.widget_ids().unwrap();

        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.open,
                selected: Some(fixture.path.display().to_string()),
                index: None,
            },
        )
        .unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.confirm_import,
            },
        )
        .unwrap();

        assert_eq!(ui.widget(ids.undo).and_then(|w| w.enabled), Some(false));

        // Click a cell, type new value, and apply edit
        app.update(
            &mut ui,
            UiEvent::GridCellClicked {
                widget_id: ids.grid,
                row: 1,
                col: 0,
            },
        )
        .unwrap();
        ui.set_text(ids.inspector, "item1-modified").unwrap();
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: ids.apply,
            },
        )
        .unwrap();

        // The Undo button must now be enabled (B-1459)
        assert_eq!(
            ui.widget(ids.undo).and_then(|w| w.enabled),
            Some(true),
            "Undo button must be enabled after cell edit (B-1459)"
        );
    }
}
