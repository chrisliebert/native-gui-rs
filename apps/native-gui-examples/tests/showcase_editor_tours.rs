//! Headless Mock regression tests for editor action showcase tours (B-1040).
//!
//! Replays every documented action of each editor app (Notepad, MarkPad,
//! WYSIWYG Editor, Paint, Todo Board) headlessly on the Mock backend, asserting
//! that each step transitions to its expected visible state on real sample data.

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_editors.rs"]
mod showcase_editors;

use std::collections::BTreeSet;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{Backend, GuiResult, Ui, UiEvent, WidgetId};
use showcase::Tour;
use showcase_editors::markpad::MarkPad;
use showcase_editors::{
    markpad_tour, notepad_tour, paint_tour, sample_markdown, sample_notepad_text,
    sample_paint_document, sample_todo_state, sample_wysiwyg_document, todo_board_tour,
    wysiwyg_tour, NotepadApp, PaintApp, TodoBoardApp, WysiwygApp,
};

type MockUi = Ui<MockBackend>;

fn text_of(ui: &MockUi, id: WidgetId) -> String {
    ui.widget(id)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn check_expectations<A, F, D>(tour: Tour<A>, mut fresh: F, mut dispatch: D)
where
    F: FnMut(&mut MockUi) -> GuiResult<A>,
    D: FnMut(&mut A, &mut MockUi, UiEvent) -> GuiResult<()>,
{
    let mut seen = BTreeSet::new();
    assert!(!tour.steps.is_empty(), "{}: empty tour", tour.app);
    for step in &tour.steps {
        assert!(
            seen.insert(step.id),
            "{}: duplicate step id '{}'",
            tour.app,
            step.id
        );
        assert!(
            step.id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}: step id '{}' must be kebab-case",
            tour.app,
            step.id
        );

        let mut ui = Ui::new(MockBackend::default());
        let mut app = fresh(&mut ui).expect("fresh app build");
        let events = showcase::replay(&mut app, &mut ui, step, &mut dispatch)
            .unwrap_or_else(|err| panic!("{}/{}: replay failed: {err}", tour.app, step.id));

        assert!(
            !events.is_empty() || step.id == "overview",
            "{}/{}: dispatched nothing",
            tour.app,
            step.id
        );

        if let Some(expect) = &step.expect {
            let widget = (expect.widget)(&app).expect("expect widget must exist");
            let text = text_of(&ui, widget);
            assert!(
                text.contains(expect.contains),
                "{}/{}: expected '{}' in widget {:?}, found '{}'",
                tour.app,
                step.id,
                expect.contains,
                widget,
                text
            );
        }
    }
}

#[test]
fn notepad_tour_replays_with_expected_results() {
    check_expectations(
        notepad_tour(),
        |ui| NotepadApp::build(ui, sample_notepad_text()),
        |app, ui, ev| app.handle_event(ui, ev),
    );
}

#[test]
fn markpad_tour_replays_with_expected_results() {
    check_expectations(
        markpad_tour(),
        |ui| {
            let mut app = MarkPad::from_text(sample_markdown());
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn markpad_open_actions_activate_chooser_and_load_selected_file() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = MarkPad::new();
    App::<MockBackend>::build(&mut app, &mut ui).expect("build MarkPad");
    let widgets = app.widgets.expect("MarkPad widgets");
    let menus = app.menu_items.expect("MarkPad menus");
    assert!(!ui.is_visible(widgets.open_file_chooser));

    App::<MockBackend>::update(
        &mut app,
        &mut ui,
        UiEvent::MenuItemSelected {
            menu_id: menus.file_menu,
            item_id: menus.item_open,
        },
    )
    .expect("menu Open should activate the chooser");
    assert!(matches!(
        ui.backend_mut().poll_event().expect("poll menu activation"),
        Some(UiEvent::Clicked { widget_id }) if widget_id == widgets.open_file_chooser
    ));

    App::<MockBackend>::update(
        &mut app,
        &mut ui,
        UiEvent::ToolActivated {
            widget_id: widgets.toolbar,
            tool_id: showcase_editors::markpad::TOOL_OPEN,
        },
    )
    .expect("toolbar Open should activate the chooser");
    assert!(matches!(
        ui.backend_mut().poll_event().expect("poll toolbar activation"),
        Some(UiEvent::Clicked { widget_id }) if widget_id == widgets.open_file_chooser
    ));

    App::<MockBackend>::update(
        &mut app,
        &mut ui,
        UiEvent::KeyDown {
            widget_id: widgets.editor,
            key: "o".to_owned(),
            ctrl: true,
            shift: false,
            alt: false,
        },
    )
    .expect("Ctrl+O should activate the chooser");
    assert!(matches!(
        ui.backend_mut().poll_event().expect("poll shortcut activation"),
        Some(UiEvent::Clicked { widget_id }) if widget_id == widgets.open_file_chooser
    ));

    App::<MockBackend>::update(
        &mut app,
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: widgets.open_file_chooser,
            selected: None,
            index: None,
        },
    )
    .expect("cancelling the chooser should be a no-op");
    assert!(app.path().is_none());
    assert!(app.text().is_empty());

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("native_gui_markpad_open_{nanos}.md"));
    let contents = "# Opened from picker\n\nDocument contents.";
    fs::write(&path, contents).expect("write test document");

    App::<MockBackend>::update(
        &mut app,
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: widgets.open_file_chooser,
            selected: Some(path.to_string_lossy().into_owned()),
            index: None,
        },
    )
    .expect("selected document should load");

    assert_eq!(app.text(), contents);
    assert_eq!(app.path(), Some(path.as_path()));
    fs::remove_file(path).expect("remove test document");
}

#[test]
fn wysiwyg_tour_replays_with_expected_results() {
    check_expectations(
        wysiwyg_tour(),
        |ui| WysiwygApp::build(ui, Some(sample_wysiwyg_document())),
        |app, ui, ev| app.handle_event(ui, ev),
    );
}

#[test]
fn paint_tour_replays_with_expected_results() {
    check_expectations(
        paint_tour(),
        |ui| PaintApp::build(ui, sample_paint_document()),
        |app, ui, ev| app.handle_event(ui, ev),
    );
}

#[test]
fn todo_board_tour_replays_with_expected_results() {
    check_expectations(
        todo_board_tour(),
        |ui| {
            let mut app = TodoBoardApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn todo_board_layout_keeps_header_and_add_row_above_columns() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = TodoBoardApp::new();
    App::<MockBackend>::build(&mut app, &mut ui).expect("build TODO board");
    let board = app.board.expect("TODO board state");

    let rect = |widget| ui.layout_rect(widget).expect("widget layout");
    let parent = |widget| {
        ui.widget(widget)
            .and_then(|spec| spec.parent)
            .expect("widget parent")
    };
    let title = rect(board.widgets.title);
    let progress = rect(board.widgets.progress);
    let input = rect(board.widgets.input);
    let add = rect(board.widgets.add_button);
    let clear = rect(board.widgets.clear_done_button);
    let column_header = rect(board.widgets.todo.header);
    let column_list = rect(board.widgets.todo.list);

    assert!(title.height >= 36.0, "header collapsed: {title:?}");
    assert!(
        progress.height >= 36.0,
        "progress row collapsed: {progress:?}"
    );
    assert!(input.height >= 36.0, "add-task row collapsed: {input:?}");
    assert!(add.height >= 36.0, "Add Task control collapsed: {add:?}");
    assert!(
        clear.height >= 36.0,
        "Clear Done control collapsed: {clear:?}"
    );
    let header_row = rect(parent(board.widgets.title));
    let add_row = rect(parent(board.widgets.input));
    let board_row = rect(parent(parent(board.widgets.todo.header)));
    assert!(
        add_row.y >= header_row.y + header_row.height,
        "add-task row {add_row:?} overlaps header row {header_row:?}"
    );
    assert!(
        board_row.y >= add_row.y + add_row.height,
        "board row {board_row:?} overlaps add-task row {add_row:?}"
    );
    assert!(
        column_list.y >= column_header.y + column_header.height,
        "column list {column_list:?} overlaps its header {column_header:?}"
    );

    for col in [
        board.widgets.todo,
        board.widgets.in_progress,
        board.widgets.done,
    ] {
        let header = rect(col.header);
        let action_row = rect(parent(col.move_left));
        let move_left = rect(col.move_left);
        let move_right = rect(col.move_right);
        let delete = rect(col.delete);
        let list = rect(col.list);

        assert!(
            action_row.height >= 32.0,
            "column action row collapsed: {action_row:?}"
        );
        assert!(
            action_row.y >= header.y + header.height,
            "column action row {action_row:?} overlaps header {header:?}"
        );
        assert!(
            list.y >= action_row.y + action_row.height,
            "column list {list:?} overlaps action row {action_row:?}"
        );
        assert!(
            move_left.height >= 24.0,
            "move_left button collapsed: {move_left:?}"
        );
        assert!(
            move_right.height >= 24.0,
            "move_right button collapsed: {move_right:?}"
        );
        assert!(delete.height >= 24.0, "delete button collapsed: {delete:?}");
    }
}

#[test]
fn sample_editor_fixtures_are_rich() {
    // 1. Notepad sample text: multi-paragraph, keyword-rich
    let text = sample_notepad_text();
    assert!(
        text.lines().count() >= 8,
        "notepad text should have multiple paragraphs"
    );
    assert!(text.contains("native") && text.contains("Rust"));

    // 2. MarkPad sample markdown: structured with headings, lists, table
    let md = sample_markdown();
    assert!(
        md.lines().count() >= 15,
        "markdown should have rich structure"
    );
    assert!(md.contains("# ") && md.contains("## ") && md.contains("|"));

    // 3. WYSIWYG document: valid design with multiple controls
    let doc = sample_wysiwyg_document();
    assert!(
        doc.nodes.len() >= 6,
        "design document should have several nodes"
    );
    assert!(native_gui_builder::wysiwyg::document::validate_structure(&doc).is_empty());

    // 4. Paint document: 800x600 with drawn geometry
    let paint = sample_paint_document();
    assert_eq!(paint.width(), 800);
    assert_eq!(paint.height(), 600);
    let pixels = paint.image().pixels();
    // Verify non-white pixels are present
    let non_white = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p != &[255, 255, 255, 255]);
    assert!(
        non_white,
        "paint canvas must contain drawn shapes, not empty white"
    );

    // 5. TodoBoard state: populated across all columns
    let todo = sample_todo_state();
    assert!(!todo.todo.is_empty(), "To Do column must have tasks");
    assert!(
        !todo.in_progress.is_empty(),
        "In Progress column must have tasks"
    );
    assert!(!todo.done.is_empty(), "Done column must have tasks");
    let (done, total) = todo.progress();
    assert_eq!(total, 8);
    assert_eq!(done, 3);
}
