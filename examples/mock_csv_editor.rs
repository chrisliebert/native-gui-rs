//! Headless CSV editor walkthrough covering import, edit, undo and clipboard.

#[path = "common/csv_editor/mod.rs"]
mod csv_editor;

use csv_editor::shell::CsvEditorApp;
use nrg::app::App;
use nrg::backend::mock::MockBackend;
use nrg::{AppFlow, GuiResult, Ui, UiEvent};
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
    let path = std::env::temp_dir().join(format!("nrg-mock-csv-{}-{id}.csv", std::process::id()));
    let mut sample = String::from("name,qty\napples,2\npears,3\n");
    for number in 4..=20 {
        sample.push_str(&format!("item-{number},{number}\n"));
    }
    fs::write(&path, sample)
        .map_err(|error| nrg::GuiError::Backend(error.to_string()))?;

    let mut ui = Ui::new(MockBackend::default());
    let mut app = CsvEditorApp::new();
    let window = app.build(&mut ui)?;
    let ids = app
        .widget_ids()
        .ok_or_else(|| nrg::GuiError::Backend("CSV widgets were not built".into()))?;
    assert_eq!(window, ids.window);
    assert_eq!(ui.backend().shown, vec![window]);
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
        Some(4),
        "crossing the indexed page boundary should index and reveal the next page"
    );
    assert_eq!(
        ui.widget(ids.grid)
            .and_then(|spec| spec.data_grid_rows.first())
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
    let export_path = std::env::temp_dir().join(format!("nrg-mock-export-{}-{id}.csv", std::process::id()));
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
        .map_err(|error| nrg::GuiError::Backend(error.to_string()))?;
    assert!(exported.contains("name,qty"));
    assert!(exported.contains("pears,3"));
    assert!(!exported.contains("item-10"), "hidden rows must not be exported");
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
        .ok_or_else(|| nrg::GuiError::Backend("dirty close was not confirmed".into()))?;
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
    fs::remove_file(path).map_err(|error| nrg::GuiError::Backend(error.to_string()))?;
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
        let path = std::env::temp_dir().join(format!("nrg-mock-chunk-{}-{id}.csv", std::process::id()));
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
        let path = std::env::temp_dir().join(format!("nrg-mock-lru-{}-{id}.csv", std::process::id()));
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
        let id1 = index.append(SourceOffset::new(0xFFFF_FFFF), &cancel).unwrap(); // 4 GiB - 1
        let id2 = index.append(SourceOffset::new(0x1_0000_0000), &cancel).unwrap(); // 4 GiB
        let id3 = index.append(SourceOffset::new(0x2_0000_0000), &cancel).unwrap(); // 8 GiB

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

