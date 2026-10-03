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
