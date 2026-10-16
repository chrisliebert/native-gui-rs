//! Headless version of the TODO board: the exact same app core from
//! `examples/common/todo_board.rs` running on `MockBackend`.
//!
//! Proves the state machine and render sync without a display — this is
//! what CI runs.

use native_gui::artprov::IconRole;
use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent};

#[path = "common/todo_board.rs"]
mod todo_board;

use todo_board::{status_text, Action, Column};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let mut board = todo_board::TodoBoard::build(&mut ui).expect("build board");
    ui.set_layout_root(board.widgets.window)
        .expect("layout root");
    ui.show(board.widgets.window).expect("show");

    // ARTPROV action icons (B-1149).
    assert_eq!(
        ui.widget(board.widgets.add_button).and_then(|w| w.icon),
        Some(IconRole::New)
    );
    assert_eq!(
        ui.widget(board.widgets.clear_done_button)
            .and_then(|w| w.icon),
        Some(IconRole::Delete)
    );
    assert_eq!(
        ui.widget(board.widgets.column(Column::ToDo).move_left)
            .and_then(|w| w.icon),
        Some(IconRole::NavigateBack)
    );
    assert_eq!(
        ui.widget(board.widgets.column(Column::ToDo).move_right)
            .and_then(|w| w.icon),
        Some(IconRole::NavigateForward)
    );
    assert_eq!(
        ui.widget(board.widgets.column(Column::ToDo).delete)
            .and_then(|w| w.icon),
        Some(IconRole::Delete)
    );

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

    // Idle render is a no-op: retained bindings skip unchanged values (F5/
    // DX-005; the old per-column dirty flags are gone).
    assert_eq!(board.render(&mut ui).expect("idle render"), 0);

    // The status label uses the canonical shared formatter (F6).
    assert_eq!(
        ui.widget(status).unwrap().text.as_deref(),
        Some(status_text(&board.state).as_str())
    );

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
    // nothing (identical behavior to the former dirty-flag rendering).
    assert_eq!(board.render(&mut ui).expect("idle render after move"), 0);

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

    // Duplicate titles are preserved verbatim — selection identity is the
    // index, never the text (F3).
    let (mutations, quit) = board.apply(&[Action::AddTask("Ship 1.0".to_owned())]);
    assert_eq!((mutations, quit), (1, false));
    board.render(&mut ui).expect("render");
    assert_eq!(
        ui.widget(todo_list).unwrap().data_list_items,
        vec!["Ship 1.0".to_owned(), "Ship 1.0".to_owned()]
    );

    // Regression (F4): two "→" clicks in ONE dispatch batch move exactly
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

    // Pressing Enter in the input submits a task (TextSubmitted, R4).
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

    // Delete with no selection shows feedback instead of failing (F1).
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

    // Persistence round-trip: save, wipe state, load, verify.
    let path = std::env::temp_dir().join("native_gui_mock_todo_board.json");
    board.save_to(&path).expect("save");
    board.state = todo_board::AppState::default();
    assert_eq!(board.state.progress().1, 0);
    board.load_from(&path);
    board.render(&mut ui).expect("render");
    assert_eq!(ui.widget(todo_list).unwrap().data_list_items.len(), 2);
    let _ = std::fs::remove_file(&path);

    // Drag and drop (B-811): every column list is a row drag source and a
    // drop target.
    let done_list = board.widgets.column(Column::Done).list;
    for col in Column::ALL {
        let spec = ui.widget(board.widgets.column(col).list).unwrap();
        assert!(spec.row_drag_source && spec.row_drop_target);
    }
    let mut drag = |ui: &mut Ui<MockBackend>, events: Vec<UiEvent>| {
        for event in events {
            ui.backend_mut().push_event(event);
        }
        let mut pending = Vec::new();
        ui.dispatch_events(|event| pending.append(&mut board.handle_event(event)))
            .expect("dispatch");
        let result = board.apply(&pending);
        board.render(ui).expect("render");
        (result, board.selection.clone())
    };

    // Drag the second To Do task into the empty Done column.
    let ((mutations, quit), selection) = drag(
        &mut ui,
        vec![
            UiEvent::DragStarted {
                widget_id: todo_list,
                indices: vec![1],
            },
            UiEvent::Dropped {
                widget_id: done_list,
                target_index: 0,
                source_indices: vec![1],
            },
        ],
    );
    assert_eq!((mutations, quit), (1, false));
    assert_eq!(
        ui.widget(todo_list).unwrap().data_list_items,
        vec!["Ship 1.0".to_owned()]
    );
    assert_eq!(
        ui.widget(done_list).unwrap().data_list_items,
        vec!["New task from Enter".to_owned()]
    );
    // The dropped task stays selected where it landed.
    assert_eq!(
        selection[Column::Done.index()].as_ref().map(|s| s.index),
        Some(0)
    );
    assert_eq!(ui.widget(done_list).unwrap().selected_index, Some(0));

    // Reorder within a column: drop the first In Progress task past the end.
    let ((mutations, _), _) = drag(
        &mut ui,
        vec![
            UiEvent::DragStarted {
                widget_id: in_progress_list,
                indices: vec![0],
            },
            UiEvent::Dropped {
                widget_id: in_progress_list,
                target_index: 2,
                source_indices: vec![0],
            },
        ],
    );
    assert_eq!(mutations, 1);
    assert_eq!(
        ui.widget(in_progress_list).unwrap().data_list_items,
        vec![
            "Ship 1.0".to_owned(),
            "Design the backend contract".to_owned()
        ]
    );

    // A drop with no preceding drag start (e.g. foreign data) is ignored.
    let ((mutations, _), _) = drag(
        &mut ui,
        vec![UiEvent::Dropped {
            widget_id: done_list,
            target_index: 0,
            source_indices: vec![0],
        }],
    );
    assert_eq!(mutations, 0);

    // A foreign version is rejected, keeping defaults (R6).
    let path = std::env::temp_dir().join("native_gui_mock_todo_board_v99.json");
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
        "TODO board mock flow OK ({} widgets, {} tasks)",
        ui.widget_count(),
        board.state.progress().1
    );
}
