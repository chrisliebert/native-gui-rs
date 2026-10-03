//! Headless CSV editor walkthrough covering import, edit, undo and clipboard.

#[path = "common/csv_editor/mod.rs"]
mod csv_editor;

use csv_editor::shell::CsvEditorApp;
use native_gui_rs::app::App;
use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{AppFlow, GuiResult, Ui, UiEvent, WidgetId};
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
    fs::write(&path, "name,qty\napples,2\npears,3\n")
        .map_err(|error| native_gui_rs::GuiError::Backend(error.to_string()))?;

    let mut ui = Ui::new(MockBackend::default());
    let mut app = CsvEditorApp::new();
    let window = app.build(&mut ui)?;
    assert_eq!(window, WidgetId(1));
    assert_eq!(ui.backend().shown, vec![window]);

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: WidgetId(2),
            selected: Some(path.display().to_string()),
            index: None,
        },
    )?;
    assert!(ui
        .widget(WidgetId(13))
        .and_then(|spec| spec.text.as_deref())
        .is_some_and(|text| text.contains("Preview:")));

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: WidgetId(3),
        },
    )?;
    assert_eq!(
        ui.widget(WidgetId(6)).map(|spec| spec.data_grid_rows.len()),
        Some(3)
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::GridCellClicked {
            widget_id: WidgetId(6),
            row: 1,
            col: 0,
        },
    )?;
    ui.set_text(WidgetId(7), "oranges")?;
    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: WidgetId(8),
        },
    )?;
    assert_eq!(
        ui.widget(WidgetId(6))
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("oranges")
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: WidgetId(9),
        },
    )?;
    assert_eq!(
        ui.widget(WidgetId(6))
            .and_then(|spec| spec.data_grid_rows.get(1))
            .and_then(|row| row.first())
            .map(String::as_str),
        Some("apples")
    );

    dispatch(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: WidgetId(11),
        },
    )?;
    assert!(ui
        .backend()
        .clipboard
        .as_deref()
        .is_some_and(|text| text.contains("apples")));
    ui.show(window)?;
    println!(
        "mock_csv_editor PASS — import preview, bounded grid, edit, undo and TSV clipboard; {} widgets",
        ui.widget_count()
    );
    drop(app);
    drop(ui);
    fs::remove_file(path).map_err(|error| native_gui_rs::GuiError::Backend(error.to_string()))?;
    Ok(())
}
