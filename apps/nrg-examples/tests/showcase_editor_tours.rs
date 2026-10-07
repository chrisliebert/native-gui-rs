//! Headless Mock regression tests for editor action showcase tours (B-1040).
//!
//! Replays every documented action of each editor app (Notepad, MarkPad,
//! WYSIWYG Editor, Paint, Todo Board) headlessly on the Mock backend, asserting
//! that each step transitions to its expected visible state on real sample data.

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/notepad_core.rs"]
#[allow(dead_code)]
mod notepad_core;

#[path = "../examples/common/markpad.rs"]
#[allow(dead_code)]
mod markpad;

#[path = "../examples/common/paint_core.rs"]
#[allow(dead_code)]
mod paint_core;

#[path = "../examples/common/todo_board.rs"]
#[allow(dead_code)]
mod todo_board;

#[path = "../examples/common/showcase_editors.rs"]
#[allow(dead_code)]
mod showcase_editors;

use std::collections::BTreeSet;

use markpad::MarkPad;
use nrg::app::App;
use nrg::backend::mock::MockBackend;
use nrg::{GuiResult, Ui, UiEvent, WidgetId};
use showcase::Tour;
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
fn sample_editor_fixtures_are_rich() {
    // 1. Notepad sample text: multi-paragraph, keyword-rich
    let text = sample_notepad_text();
    assert!(text.lines().count() >= 8, "notepad text should have multiple paragraphs");
    assert!(text.contains("native") && text.contains("Rust"));

    // 2. MarkPad sample markdown: structured with headings, lists, table
    let md = sample_markdown();
    assert!(md.lines().count() >= 15, "markdown should have rich structure");
    assert!(md.contains("# ") && md.contains("## ") && md.contains("|"));

    // 3. WYSIWYG document: valid design with multiple controls
    let doc = sample_wysiwyg_document();
    assert!(doc.nodes.len() >= 6, "design document should have several nodes");
    assert!(nrg_builder::wysiwyg::document::validate_structure(&doc).is_empty());

    // 4. Paint document: 800x600 with drawn geometry
    let paint = sample_paint_document();
    assert_eq!(paint.width(), 800);
    assert_eq!(paint.height(), 600);
    let pixels = paint.image().pixels();
    // Verify non-white pixels are present
    let non_white = pixels.chunks_exact(4).any(|p| p != [255, 255, 255, 255]);
    assert!(non_white, "paint canvas must contain drawn shapes, not empty white");

    // 5. TodoBoard state: populated across all columns
    let todo = sample_todo_state();
    assert!(!todo.todo.is_empty(), "To Do column must have tasks");
    assert!(!todo.in_progress.is_empty(), "In Progress column must have tasks");
    assert!(!todo.done.is_empty(), "Done column must have tasks");
    let (done, total) = todo.progress();
    assert_eq!(total, 8);
    assert_eq!(done, 3);
}
