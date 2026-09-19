//! Headless version of the TODO board: the exact same app core from
//! `examples/common/todo_board.rs` running on `MockBackend`.
//!
//! Proves the state machine and render sync without a display — this is
//! what CI runs.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, UiEvent};

#[path = "common/todo_board.rs"]
mod todo_board;

use todo_board::{status_text, Action, Column};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // 1. Build the board, attach the layout root, seed three tasks, and show
    // the window.
    let mut board = todo_board::TodoBoard::build(&mut ui).expect("build board");
    ui.set_layout_root(board.widgets.window)
        .expect("layout root");
    ui.show(board.widgets.window).expect("show");

    // Seed three tasks.
    let (mutations, quit) = board.apply(&[
        Action::AddTask("Design the backend contract".to_owned()),
        Action::AddTask("Write the widget reference".to_owned()),
        Action::AddTask("Ship 1.0".to_owned()),
    ]);
    assert_eq!((mutations, quit), (3, false));
    let writes = board.render(&mut ui).expect("render");
    assert!(writes > 0, "initial render should write widgets");

    let todo_list = board.widgets.column(Column::ToDo).list;
    let in_progress_list = board.widgets.column(Column::InProgress).list;
    let status = board.widgets.status;
    assert_eq!(ui.widget(todo_list).unwrap().data_list_items.len(), 3);

    // 2. Idle renders are no-ops: retained bindings skip unchanged values (F5/
    // DX-005; the old per-column dirty flags are gone).
    assert_eq!(board.render(&mut ui).expect("idle render"), 0);

    // 3. The status label uses the canonical shared formatter (F6).
    assert_eq!(
        ui.widget(status).unwrap().text.as_deref(),
        Some(status_text(&board.state).as_str())
    );

    // 4. Select the first task and click "→": it moves to In Progress and the
    // column lists, status line, and progress bar all follow.
    // Simulate native events: select the first task, then click "→".
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: todo_list,
        selected: Some("Design the backend contract".to_owned()),
        index: Some(0),
    });
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: board.widgets.column(Column::ToDo).move_right,
    });

    let mut pending = Vec::new();
    ui.dispatch_events(|event| pending.append(&mut board.handle_event(event)))
        .expect("dispatch");
    let (mutations, quit) = board.apply(&pending);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");

    assert_eq!(
        ui.widget(todo_list).unwrap().data_list_items,
        vec![
            "Write the widget reference".to_owned(),
            "Ship 1.0".to_owned()
        ]
    );
    assert_eq!(
        ui.widget(in_progress_list).unwrap().data_list_items,
        vec!["Design the backend contract".to_owned()]
    );
    assert_eq!(
        ui.widget(board.widgets.status).unwrap().text.as_deref(),
        Some("3 tasks · 1 in progress · 0 done")
    );
    assert_eq!(ui.widget(board.widgets.progress).unwrap().value, Some(0));

    // After the move the bindings are current again: another render writes
    // nothing (5; identical behavior to the former dirty-flag rendering).
    assert_eq!(board.render(&mut ui).expect("idle render after move"), 0);

    // 6. Delete a task via the column button.
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: todo_list,
        index: Some(0),
        selected: Some("Write the widget reference".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: board.widgets.column(Column::ToDo).delete,
    });
    let mut pending = Vec::new();
    ui.dispatch_events(|event| pending.append(&mut board.handle_event(event)))
        .expect("dispatch");
    let (mutations, quit) = board.apply(&pending);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");
    assert_eq!(
        ui.widget(todo_list).unwrap().data_list_items,
        vec!["Ship 1.0".to_owned()]
    );

    // 7. Duplicate titles are preserved verbatim - selection identity is the
    // index, never the text (F3).
    let (mutations, quit) = board.apply(&[Action::AddTask("Ship 1.0".to_owned())]);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");
    assert_eq!(
        ui.widget(todo_list).unwrap().data_list_items,
        vec!["Ship 1.0".to_owned(), "Ship 1.0".to_owned()]
    );

    // 8. Regression (F4): two "→" clicks in ONE dispatch batch move exactly
    // one task — the selection is consumed by the first click.
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: todo_list,
        selected: Some("Ship 1.0".to_owned()),
        index: Some(0),
    });
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: board.widgets.column(Column::ToDo).move_right,
    });
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: board.widgets.column(Column::ToDo).move_right,
    });
    let mut pending = Vec::new();
    ui.dispatch_events(|event| pending.append(&mut board.handle_event(event)))
        .expect("dispatch");
    let (mutations, quit) = board.apply(&pending);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");
    assert_eq!(
        ui.widget(todo_list).unwrap().data_list_items,
        vec!["Ship 1.0".to_owned()]
    );
    assert_eq!(
        ui.widget(in_progress_list).unwrap().data_list_items,
        vec![
            "Design the backend contract".to_owned(),
            "Ship 1.0".to_owned()
        ]
    );

    // 9. Pressing Enter in the input submits a task (TextSubmitted, R4).
    ui.backend_mut().push_event(UiEvent::TextSubmitted {
        widget_id: board.widgets.input,
        text: "New task from Enter".to_owned(),
    });
    let mut pending = Vec::new();
    ui.dispatch_events(|event| pending.append(&mut board.handle_event(event)))
        .expect("dispatch");
    let (mutations, quit) = board.apply(&pending);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");
    assert!(ui
        .widget(todo_list)
        .unwrap()
        .data_list_items
        .contains(&"New task from Enter".to_owned()));

    // 10. Delete with no selection shows feedback instead of failing (F1).
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: board.widgets.column(Column::ToDo).delete,
    });
    let mut pending = Vec::new();
    ui.dispatch_events(|event| pending.append(&mut board.handle_event(event)))
        .expect("dispatch");
    let (mutations, quit) = board.apply(&pending);
    assert_eq!((mutations, quit), (0, false));
    board.render(&mut ui).expect("render");
    let status_text_shown = ui
        .widget(status)
        .unwrap()
        .text
        .as_deref()
        .unwrap_or_default()
        .to_owned();
    assert!(
        status_text_shown.contains("Select a task first"),
        "status was: {status_text_shown}"
    );

    // 11. Persistence round-trip: save, wipe state, load, verify.
    let path = std::env::temp_dir().join("ngrs_mock_todo_board.json");
    board.save_to(&path).expect("save");
    board.state = todo_board::AppState::default();
    assert_eq!(board.state.progress().1, 0);
    board.load_from(&path);
    board.render(&mut ui).expect("render");
    assert_eq!(ui.widget(todo_list).unwrap().data_list_items.len(), 2);
    let _ = std::fs::remove_file(&path);

    // 12. A foreign version is rejected, keeping defaults (R6).
    let path = std::env::temp_dir().join("ngrs_mock_todo_board_v99.json");
    std::fs::write(
        &path,
        r#"{ "version": 99, "todo": [], "in_progress": [], "done": [] }"#,
    )
    .expect("write foreign state");
    board.state = todo_board::AppState::default();
    board.load_from(&path);
    assert_eq!(board.state.version, 1);
    assert_eq!(board.state.progress().1, 0);
    let _ = std::fs::remove_file(&path);

    println!(
        "mock_todo_board PASS — 12 scenarios, {} widgets, {} tasks",
        ui.widget_count(),
        board.state.progress().1
    );
}
