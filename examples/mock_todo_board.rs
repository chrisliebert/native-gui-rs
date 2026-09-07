//! Headless version of the TODO board: the exact same app core from
//! `examples/common/todo_board.rs` running on `MockBackend`.
//!
//! Proves the state machine and render sync without a display — this is
//! what CI runs.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, UiEvent};

#[path = "common/todo_board.rs"]
mod todo_board;

use todo_board::{Action, Column};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let mut board = todo_board::TodoBoard::build(&mut ui).expect("build board");
    ui.set_layout_root(board.widgets.window).expect("layout root");
    ui.show(board.widgets.window).expect("show");

    // Seed three tasks.
    let (mutations, quit) = board.apply(&[
        Action::AddTask("Design the backend contract".to_owned()),
        Action::AddTask("Write the widget reference".to_owned()),
        Action::AddTask("Ship 1.0".to_owned()),
    ]);
    assert_eq!((mutations, quit), (3, false));
    board.render(&mut ui).expect("render");

    let todo_list = board.widgets.column(Column::ToDo).list;
    let in_progress_list = board.widgets.column(Column::InProgress).list;
    assert_eq!(ui.widget(todo_list).unwrap().data_list_items.len(), 3);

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
        vec!["Write the widget reference".to_owned(), "Ship 1.0".to_owned()]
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

    // Delete a task via the column button.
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

    // Duplicate titles get deduplicated.
    let (mutations, quit) = board.apply(&[Action::AddTask("Ship 1.0".to_owned())]);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");
    assert!(ui.widget(todo_list)
        .unwrap()
        .data_list_items
        .contains(&"Ship 1.0 (2)".to_owned()));

    // Persistence round-trip: save, wipe state, load, verify.
    let path = std::env::temp_dir().join("ngrs_mock_todo_board.json");
    board.save_to(&path).expect("save");
    board.state = todo_board::AppState::default();
    assert_eq!(board.state.progress().1, 0);
    board.load_from(&path);
    board.render(&mut ui).expect("render");
    assert_eq!(ui.widget(todo_list).unwrap().data_list_items.len(), 2);
    let _ = std::fs::remove_file(&path);

    println!(
        "TODO board mock flow OK ({} widgets, {} tasks)",
        ui.widget_count(),
        board.state.progress().1
    );
}
