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
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct IsolatedDataDir(PathBuf);

impl IsolatedDataDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("native_gui_{tag}_{}_{id}", std::process::id()));
        fs::create_dir_all(&dir).expect("create isolated test data dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for IsolatedDataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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

        let _data_dir = IsolatedDataDir::new("editor_tour");
        let mut ui = Ui::new(MockBackend::default().with_data_dir(_data_dir.path()));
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
    let data_dir = IsolatedDataDir::new("markpad_open_actions");
    let mut ui = Ui::new(MockBackend::default().with_data_dir(data_dir.path()));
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

    let path = data_dir.path().join("native_gui_markpad_open.md");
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

// ---------------------------------------------------------------------------
// MarkPad word-processor commands on the Mock backend
// ---------------------------------------------------------------------------

fn markpad_ui(text: &str) -> (MockUi, MarkPad, IsolatedDataDir) {
    let data_dir = IsolatedDataDir::new("markpad_ui");
    let mut ui = Ui::new(MockBackend::default().with_data_dir(data_dir.path()));
    let mut app = MarkPad::from_text(text);
    App::<MockBackend>::build(&mut app, &mut ui).expect("build MarkPad");
    (ui, app, data_dir)
}

fn send(ui: &mut MockUi, app: &mut MarkPad, event: UiEvent) {
    App::<MockBackend>::update(app, ui, event).expect("MarkPad update");
}

fn menu(
    ui: &mut MockUi,
    app: &mut MarkPad,
    pick: fn(&showcase_editors::markpad::MarkPadMenuItems) -> native_gui::MenuItemId,
) {
    let menus = app.menu_items.expect("menus");
    let item_id = pick(&menus);
    send(
        ui,
        app,
        UiEvent::MenuItemSelected {
            menu_id: menus.menu_bar,
            item_id,
        },
    );
}

fn status(ui: &MockUi, app: &MarkPad) -> String {
    let widgets = app.widgets.expect("widgets");
    ui.text(widgets.status_msg).unwrap_or_default().to_owned()
}

fn editor_selection(ui: &MockUi, app: &MarkPad) -> Option<(usize, usize)> {
    let editor = app.widgets.expect("widgets").editor;
    ui.backend().created[&editor].text_selection
}

fn temp_markdown(name: &str, contents: &str) -> std::path::PathBuf {
    let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("markpad_{name}_{}_{id}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("{name}.md"));
    fs::write(&path, contents).expect("write document");
    path
}

#[test]
fn markpad_find_replace_and_go_to_line_drive_native_bars() {
    let (mut ui, mut app, _data_dir) =
        markpad_ui("# Café\n\nnative one\nNATIVE two\nnative three\n");
    let w = app.widgets.expect("widgets");
    assert!(!ui.is_visible(w.find_bar) && !ui.is_visible(w.goto_bar));
    menu(&mut ui, &mut app, |m| m.item_find);
    assert!(ui.is_visible(w.find_bar));
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.find_input,
            text: "native".into(),
        },
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::Clicked {
            widget_id: w.find_next,
        },
    );
    let first = app.text().find("native").unwrap();
    assert_eq!(app.doc.selection(), first..first + 6);
    // Native offsets are characters: "é" is one char but two bytes.
    assert_eq!(editor_selection(&ui, &app), Some((first - 1, first + 5)));
    assert!(
        status(&ui, &app).contains("3 matches"),
        "{}",
        status(&ui, &app)
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::Toggled {
            widget_id: w.match_case,
            checked: true,
        },
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::Clicked {
            widget_id: w.find_prev,
        },
    );
    assert_eq!(&app.text()[app.doc.selection()], "native");
    assert!(
        app.doc.selection().start > first,
        "previous wraps to the last exact match"
    );

    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.replace_input,
            text: "GUI".into(),
        },
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::Clicked {
            widget_id: w.replace_all,
        },
    );
    assert_eq!(app.text(), "# Café\n\nGUI one\nNATIVE two\nGUI three\n");
    assert_eq!(ui.text(w.editor).unwrap(), app.text());
    assert!(status(&ui, &app).contains("Replaced 2 matches"));
    menu(&mut ui, &mut app, |m| m.item_undo);
    assert!(app.text().contains("native one"));
    send(
        &mut ui,
        &mut app,
        UiEvent::Clicked {
            widget_id: w.find_close,
        },
    );
    assert!(!ui.is_visible(w.find_bar));

    menu(&mut ui, &mut app, |m| m.item_goto);
    assert!(ui.is_visible(w.goto_bar));
    send(
        &mut ui,
        &mut app,
        UiEvent::TextSubmitted {
            widget_id: w.goto_input,
            text: "4".into(),
        },
    );
    assert_eq!(app.stats().line, 4);
    assert!(!ui.is_visible(w.goto_bar));
    let at = app.doc.selection().start;
    assert!(app.text()[at..].starts_with("NATIVE two"));
    send(
        &mut ui,
        &mut app,
        UiEvent::TextSubmitted {
            widget_id: w.goto_input,
            text: "abc".into(),
        },
    );
    assert!(status(&ui, &app).contains("not a line number"));
}

#[test]
fn markpad_outline_lists_headings_and_jumps() {
    let (mut ui, mut app, _data_dir) = markpad_ui("# One\n\ntext\n\n## Two\n\nmore\n\n### Three\n");
    let w = app.widgets.expect("widgets");
    assert!(!ui.is_visible(w.outline));
    menu(&mut ui, &mut app, |m| m.item_outline);
    assert!(ui.is_visible(w.outline));
    assert_eq!(
        ui.backend().created[&w.outline].data_list_items,
        vec!["One", "    Two", "        Three"]
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::SelectionChanged {
            widget_id: w.outline,
            selected: None,
            index: Some(1),
        },
    );
    let at = app.doc.selection().start;
    assert!(app.text()[at..].starts_with("Two"));
    assert!(editor_selection(&ui, &app).is_some());
    assert!(status(&ui, &app).contains("Two"));
    // A new heading refreshes the list.
    let mut text = app.text().to_owned();
    text.push_str("\n## Four\n");
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text,
        },
    );
    assert_eq!(ui.backend().created[&w.outline].data_list_items.len(), 4);
}

#[test]
fn markpad_enter_and_tab_edit_lists_through_the_widget() {
    let (mut ui, mut app, _data_dir) = markpad_ui("- one");
    let w = app.widgets.expect("widgets");
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text: "- one\n".into(),
        },
    );
    assert_eq!(app.text(), "- one\n- ");
    assert_eq!(ui.text(w.editor).unwrap(), "- one\n- ");
    assert_eq!(editor_selection(&ui, &app), Some((8, 8)));
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text: "- one\n- two".into(),
        },
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::KeyDown {
            widget_id: w.editor,
            key: "Tab".into(),
            ctrl: false,
            shift: false,
            alt: false,
        },
    );
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text: "- one\n- two\t".into(),
        },
    );
    assert_eq!(app.text(), "- one\n  - two");
    menu(&mut ui, &mut app, |m| m.item_outdent);
    assert_eq!(app.text(), "- one\n- two");
    menu(&mut ui, &mut app, |m| m.item_indent);
    assert_eq!(app.text(), "- one\n  - two");
}

#[test]
fn markpad_table_helpers_zoom_and_spell_check() {
    let (mut ui, mut app, _data_dir) = markpad_ui("intro\n\n| A | B |\n|---|---|\n| 1 | 2 |\n");
    let w = app.widgets.expect("widgets");
    menu(&mut ui, &mut app, |m| m.item_row_below);
    assert!(
        status(&ui, &app).contains("caret in a table"),
        "{}",
        status(&ui, &app)
    );
    let at = app.text().find("1 |").unwrap();
    app.doc.set_selection(at..at);
    menu(&mut ui, &mut app, |m| m.item_row_below);
    assert_eq!(
        app.text(),
        "intro\n\n| A | B |\n|---|---|\n| 1 | 2 |\n|  |  |\n"
    );
    menu(&mut ui, &mut app, |m| m.item_col_right);
    assert!(
        app.text().contains("| A | Column 3 | B |"),
        "{}",
        app.text()
    );
    menu(&mut ui, &mut app, |m| m.item_col_delete);
    menu(&mut ui, &mut app, |m| m.item_row_delete);
    assert_eq!(ui.text(w.editor).unwrap(), app.text());

    menu(&mut ui, &mut app, |m| m.item_zoom_in);
    menu(&mut ui, &mut app, |m| m.item_zoom_in);
    assert!((app.zoom - 1.2).abs() < 1e-6);
    let runs = &ui.backend().created[&w.editor].rich_text_runs;
    assert_eq!(runs[0].range, 0..app.text().len());
    assert_eq!(runs[0].style.scale, Some(1.2));
    assert!(status(&ui, &app).contains("120%"));
    menu(&mut ui, &mut app, |m| m.item_zoom_reset);
    assert!(app.active_runs().iter().all(|r| r.style.scale != Some(1.2)));

    assert_eq!(ui.backend().spell_check.get(&w.editor), Some(&true));
    menu(&mut ui, &mut app, |m| m.item_spell_check);
    assert_eq!(ui.backend().spell_check.get(&w.editor), Some(&false));
    assert!(status(&ui, &app).contains("Spell check off"));
}

#[test]
fn markpad_status_bar_shows_reading_time_and_selected_words() {
    let (mut ui, mut app, _data_dir) = markpad_ui(&"word ".repeat(401));
    let w = app.widgets.expect("widgets");
    app.doc.set_selection(0..14);
    menu(&mut ui, &mut app, |m| m.item_bold);
    let words = ui.text(w.status_words).unwrap().to_owned();
    assert!(
        words.contains("401 words") && words.contains("3 min read"),
        "{words}"
    );
    assert!(words.contains("3 selected"), "{words}");
}

fn record_print(path: &std::path::Path) -> std::io::Result<()> {
    let page = fs::read_to_string(path)?;
    assert!(page.contains("window.print()"));
    PRINTED.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

static PRINTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[test]
fn markpad_html_export_copy_print_and_pasted_images() {
    let data_dir = IsolatedDataDir::new("markpad_export");
    let path = temp_markdown("export", "# Heading\n\nSome **bold** text.\n");
    let mut ui = Ui::new(MockBackend::default().with_data_dir(data_dir.path()));
    let mut app = MarkPad::from_file(&path).expect("open");
    App::<MockBackend>::build(&mut app, &mut ui).expect("build");
    app.external_opener = record_print;

    menu(&mut ui, &mut app, |m| m.item_export_html);
    let (token, request) = ui
        .backend()
        .file_dialog_requests
        .last()
        .cloned()
        .expect("save dialog");
    let _ = request;
    let out = path.with_extension("html");
    send(
        &mut ui,
        &mut app,
        UiEvent::FileDialogResponse {
            token,
            paths: vec![out.clone()],
        },
    );
    let page = fs::read_to_string(&out).expect("exported page");
    assert!(page.contains("<h1>Heading</h1>") && page.contains("<strong>bold</strong>"));

    menu(&mut ui, &mut app, |m| m.item_copy_html);
    assert_eq!(
        ui.backend().clipboard.as_deref(),
        Some("<h1>Heading</h1>\n<p>Some <strong>bold</strong> text.</p>\n")
    );
    assert!(status(&ui, &app).contains("document as HTML"));

    menu(&mut ui, &mut app, |m| m.item_print);
    assert!(PRINTED.load(std::sync::atomic::Ordering::SeqCst));
    assert!(status(&ui, &app).contains("print"));

    // Paste falls back to the clipboard image only when there is no text.
    ui.backend_mut().clipboard = None;
    ui.backend_mut().clipboard_image = Some(native_gui::widgets::ClipboardImage::new(
        1,
        1,
        vec![255, 0, 0, 255],
    ));
    let end = app.text().len();
    app.doc.set_selection(end..end);
    menu(&mut ui, &mut app, |m| m.item_paste);
    let png = path.parent().unwrap().join("export-image-1.png");
    assert!(png.exists(), "pasted PNG saved beside the document");
    assert!(
        app.text()
            .ends_with("![export-image-1](export-image-1.png)"),
        "{}",
        app.text()
    );
    ui.backend_mut().clipboard = Some("plain".into());
    menu(&mut ui, &mut app, |m| m.item_paste);
    assert!(
        app.text().ends_with("plain"),
        "text paste wins over the image"
    );
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn markpad_autosave_reload_on_disk_change_and_caret_restore() {
    let path = temp_markdown("watch", "# Watch\n\nbody text\n");
    let (mut ui, mut app, data_dir) = markpad_ui("");
    let w = app.widgets.expect("widgets");
    let timer = app.watch_timer.expect("watch timer");
    let tick = |ui: &mut MockUi, app: &mut MarkPad| {
        send(
            ui,
            app,
            UiEvent::TimerFired {
                timer,
                elapsed: std::time::Duration::from_secs(2),
                missed: 0,
            },
        )
    };
    // Untitled documents never autosave.
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text: "draft".into(),
        },
    );
    tick(&mut ui, &mut app);
    tick(&mut ui, &mut app);
    assert!(app.is_dirty());

    send(
        &mut ui,
        &mut app,
        UiEvent::SelectionChanged {
            widget_id: w.open_file_chooser,
            selected: Some(path.to_string_lossy().into_owned()),
            index: None,
        },
    );
    if let Some((token, _)) = app.pending_open_file_token {
        send(
            &mut ui,
            &mut app,
            UiEvent::DialogResponse {
                token,
                confirmed: true,
            },
        );
    }
    assert_eq!(app.text(), "# Watch\n\nbody text\n");
    let typed = "# Watch\n\nbody text!\n";
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text: typed.into(),
        },
    );
    tick(&mut ui, &mut app);
    assert!(app.is_dirty(), "waits for typing to pause");
    tick(&mut ui, &mut app);
    assert!(!app.is_dirty());
    assert_eq!(fs::read_to_string(&path).unwrap(), typed);
    assert!(status(&ui, &app).contains("Autosaved"));

    // A clean document reloads silently when changed outside.
    fs::write(&path, "# Watch\n\nchanged elsewhere, longer\n").unwrap();
    tick(&mut ui, &mut app);
    assert_eq!(app.text(), "# Watch\n\nchanged elsewhere, longer\n");
    assert_eq!(ui.text(w.editor).unwrap(), app.text());
    assert!(status(&ui, &app).contains("Reloaded"));

    // A dirty document asks first; declining keeps the edits.
    let mine = format!("{}mine\n", app.text());
    send(
        &mut ui,
        &mut app,
        UiEvent::TextChanged {
            widget_id: w.editor,
            text: mine.clone(),
        },
    );
    fs::write(&path, "outside edit\n").unwrap();
    tick(&mut ui, &mut app);
    let (token, title, _) = ui
        .backend()
        .confirm_requests
        .last()
        .cloned()
        .expect("reload prompt");
    assert_eq!(title, "File Changed on Disk");
    send(
        &mut ui,
        &mut app,
        UiEvent::DialogResponse {
            token,
            confirmed: false,
        },
    );
    assert_eq!(app.text(), mine);
    assert!(app.is_dirty());
    assert!(
        !app.autosave,
        "declining reload must not silently overwrite disk later"
    );
    for _ in 0..4 {
        tick(&mut ui, &mut app);
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), "outside edit\n");
    fs::write(&path, "outside again\n").unwrap();
    tick(&mut ui, &mut app);
    let (token, _, _) = ui.backend().confirm_requests.last().cloned().unwrap();
    send(
        &mut ui,
        &mut app,
        UiEvent::DialogResponse {
            token,
            confirmed: true,
        },
    );
    assert_eq!(app.text(), "outside again\n");

    // The caret comes back when the file is reopened.
    app.doc.set_selection(7..7);
    menu(&mut ui, &mut app, |m| m.item_new);
    send(
        &mut ui,
        &mut app,
        UiEvent::SelectionChanged {
            widget_id: w.open_file_chooser,
            selected: Some(path.to_string_lossy().into_owned()),
            index: None,
        },
    );
    assert_eq!(app.doc.selection(), 7..7);
    assert_eq!(editor_selection(&ui, &app), Some((7, 7)));
    let mut reopened = MarkPad::from_file(&path).expect("open at startup");
    let mut reopened_ui = Ui::new(MockBackend::default().with_data_dir(data_dir.path()));
    App::<MockBackend>::build(&mut reopened, &mut reopened_ui).expect("restore at startup");
    assert_eq!(reopened.doc.selection(), 7..7);
    assert_eq!(editor_selection(&reopened_ui, &reopened), Some((7, 7)));
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn markpad_native_selection_drives_commands_and_selected_word_status() {
    let (mut ui, mut app, _data_dir) = markpad_ui("🦀 alpha beta gamma");
    let w = app.widgets.unwrap();
    // Emulate a mouse selection: native positions count Unicode scalars,
    // whereas Markdown edits and undo ranges are UTF-8 bytes.
    ui.backend_mut()
        .user_text_selections
        .insert(w.editor, (2, 12));
    app.on_watch_tick(&mut ui).unwrap();
    assert_eq!(&app.text()[app.doc.selection()], "alpha beta");
    assert_eq!(app.stats().selected_words, 2);
    assert!(ui.text(w.status_words).unwrap().contains("2 selected"));
    menu(&mut ui, &mut app, |m| m.item_bold);
    assert_eq!(app.text(), "🦀 **alpha beta** gamma");
    ui.backend_mut().user_text_selections.clear();
    menu(&mut ui, &mut app, |m| m.item_undo);
    assert_eq!(app.text(), "🦀 alpha beta gamma");
}

#[test]
fn markpad_backtab_aliases_outdent_without_leaving_a_literal_tab() {
    for key in ["Tab", "ISO_Left_Tab", "U+0009", "\t"] {
        let (mut ui, mut app, _data_dir) = markpad_ui("- one\n  - two");
        let w = app.widgets.unwrap();
        send(
            &mut ui,
            &mut app,
            UiEvent::KeyDown {
                widget_id: w.editor,
                key: key.to_owned(),
                ctrl: false,
                shift: true,
                alt: false,
            },
        );
        send(
            &mut ui,
            &mut app,
            UiEvent::TextChanged {
                widget_id: w.editor,
                text: "- one\n  - two\t".to_owned(),
            },
        );
        assert_eq!(app.text(), "- one\n- two", "{key}");
    }
}

#[test]
fn wysiwyg_showcase_populates_tabs_and_fits_layout_within_window_b1737() {
    let data_dir = IsolatedDataDir::new("wysiwyg_layout_b1737");
    let mut ui = Ui::new(MockBackend::with_natural_sizes().with_data_dir(data_dir.path()));
    let mut app = WysiwygApp::build(&mut ui, Some(sample_wysiwyg_document()))
        .expect("build wysiwyg showcase");

    // Verify `set_layout_root(window)` is active by dispatching a no-op resize.
    let win_spec = ui.widget(app.window).expect("window spec").clone();
    assert_eq!(win_spec.size, Some((1180, 820)));
    ui.backend_mut().push_event(UiEvent::WindowResized {
        widget_id: app.window,
        width: 1180,
        height: 820,
    });
    let mut events = Vec::new();
    ui.dispatch_events(|ev| events.push(ev))
        .expect("dispatch resize");
    for ev in events {
        let _ = app.handle_event(&mut ui, ev);
    }

    let tab_spec = ui.widget(app.tab_strip).expect("tab strip spec");
    assert!(
        !tab_spec.tab_items.is_empty(),
        "tab_strip must seed an initial tab title instead of rendering empty"
    );
    assert_eq!(
        app.tab_pages.len(),
        tab_spec.tab_items.len(),
        "every tab item must own a collapsed page"
    );
    let (_, tab_h) = tab_spec.size.expect("tab strip laid out");
    assert!(tab_h >= 24, "tab strip collapsed to {tab_h}px");

    let abs_rect_of = |id: WidgetId| -> (i32, i32, i32, i32) {
        let leaf = ui.widget(id).expect("leaf spec");
        let (w, h) = leaf.size.unwrap_or((0, 0));
        let mut x = 0i32;
        let mut y = 0i32;
        let mut cur = Some(id);
        while let Some(node) = cur {
            if node == app.window {
                break;
            }
            let spec = ui.widget(node).expect("ancestor spec");
            let (px, py) = spec.position.unwrap_or((0, 0));
            x += px;
            y += py;
            cur = spec.parent;
        }
        (x, y, w, h)
    };

    for (name, id) in [
        ("toolbar", app.toolbar),
        ("tab_strip", app.tab_strip),
        ("palette", app.palette),
        ("tree_list", app.tree_list),
        ("recents_list", app.recents_list),
        ("inspector", app.inspector),
        ("inspector_input", app.inspector_input),
        ("inspector_apply", app.inspector_apply),
        ("inspector_toggle", app.inspector_toggle),
        ("status", app.status),
    ] {
        let (x, y, w, h) = abs_rect_of(id);
        assert!(
            w > 0 && h > 0,
            "{name} must have positive size, got {w}x{h}"
        );
        assert!(
            x >= 0 && y >= 0 && x + w <= 1180 && y + h <= 820,
            "{name} overflows 1180x820 window: ({x},{y},{w}x{h})"
        );
    }

    let (_, _, aw, _) = abs_rect_of(app.inspector_apply);
    let (_, _, tw, _) = abs_rect_of(app.inspector_toggle);
    assert!(
        aw >= 120 && tw >= 180,
        "action buttons must keep label room"
    );
    let (_, ay, _, ah) = abs_rect_of(app.inspector_apply);
    let (_, sy, _, sh) = abs_rect_of(app.status);
    assert!(
        ay + ah <= sy,
        "action row bottom ({}) must stay above status bar ({sy}, h={sh})",
        ay + ah
    );
}

/// On a screen shorter than the requested window (a laptop with the Dock
/// shown, plus a native toolbar), AppKit clamps the window and the content
/// view ends up shorter than the 820pt the showcase asked for. The showcase
/// must re-run the editor layout for the size the backend reports so the
/// inspector actions and the status bar stay inside the window.
#[test]
fn wysiwyg_showcase_relayouts_to_a_clamped_window_height() {
    let data_dir = IsolatedDataDir::new("wysiwyg_layout_clamped");
    let mut ui = Ui::new(MockBackend::with_natural_sizes().with_data_dir(data_dir.path()));
    let mut app = WysiwygApp::build(&mut ui, Some(sample_wysiwyg_document()))
        .expect("build wysiwyg showcase");

    let (width, height) = (1180, 752);
    ui.backend_mut().push_event(UiEvent::WindowResized {
        widget_id: app.window,
        width,
        height,
    });
    let mut events = Vec::new();
    ui.dispatch_events(|ev| events.push(ev))
        .expect("dispatch resize");
    for ev in events {
        app.handle_event(&mut ui, ev).expect("handle resize");
    }

    let abs_rect_of = |id: WidgetId| -> (i32, i32, i32, i32) {
        let leaf = ui.widget(id).expect("leaf spec");
        let (w, h) = leaf.size.unwrap_or((0, 0));
        let mut x = 0i32;
        let mut y = 0i32;
        let mut cur = Some(id);
        while let Some(node) = cur {
            if node == app.window {
                break;
            }
            let spec = ui.widget(node).expect("ancestor spec");
            let (px, py) = spec.position.unwrap_or((0, 0));
            x += px;
            y += py;
            cur = spec.parent;
        }
        (x, y, w, h)
    };

    for (name, id) in [
        ("inspector", app.inspector),
        ("inspector_input", app.inspector_input),
        ("inspector_apply", app.inspector_apply),
        ("inspector_toggle", app.inspector_toggle),
        ("status", app.status),
    ] {
        let (x, y, w, h) = abs_rect_of(id);
        assert!(
            w > 0 && h > 0,
            "{name} must have positive size, got {w}x{h}"
        );
        assert!(
            x >= 0 && y >= 0 && x + w <= width && y + h <= height,
            "{name} overflows the clamped {width}x{height} window: ({x},{y},{w}x{h})"
        );
    }
    let (_, ay, _, ah) = abs_rect_of(app.inspector_apply);
    let (_, sy, _, _) = abs_rect_of(app.status);
    assert!(ay + ah <= sy, "action row must stay above the status bar");
}
