//! TODO / kanban board — app-style project template.
//!
//! Demonstrates how to structure a small but complete native-gui-rs app:
//!   - `examples/common/todo_board.rs` holds all backend-agnostic app logic
//!   - this file is a thin entry point: backend, event loop, persistence
//!
//! Run:
//!   cargo run --features gtk-backend --example gui_todo_board      # Linux
//!   cargo run --features windows-backend --example gui_todo_board  # Windows

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/todo_board.rs"]
mod todo_board;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::cell::Cell;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::rc::Rc;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use std::time::{Duration, Instant};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, UiEvent};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsTodoBoard").expect("create backend");
    let mut ui = Ui::new(backend);

    // App core: the exact same code runs on GTK, Win32, and the mock backend.
    let mut board = todo_board::TodoBoard::build(&mut ui).expect("build board");

    // Library-managed resize: `dispatch_events` re-runs the declarative
    // layout automatically whenever the window is resized. No app plumbing.
    ui.set_layout_root(board.widgets.window)
        .expect("register layout root");

    ui.set_size(board.widgets.window, 980, 640).expect("window size");
    ui.compute_layout(board.widgets.window, 980.0, 640.0)
        .expect("initial layout");

    // Seed sample tasks on first run so the board opens with content,
    // then restore + persist state across sessions.
    //
    // Persist under the platform app-data dir (never the CWD) so the example
    // behaves the same from any launch location.
    let data_dir = ui
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("native-gui-rs")
        .join("todo-board");
    if let Err(err) = std::fs::create_dir_all(&data_dir) {
        eprintln!("warning: could not create data dir {data_dir:?}: {err}");
    }
    let data_path = data_dir.join("kanban_tasks.json");
    if data_path.exists() {
        board.load_from(&data_path);
    } else {
        board.state.todo = vec![
            todo_board::Task {
                id: 1,
                title: "Draft the example plan".to_owned(),
            },
            todo_board::Task {
                id: 2,
                title: "Write the shared app core".to_owned(),
            },
        ];
        board.state.in_progress = vec![todo_board::Task {
            id: 3,
            title: "Ship the backend parity patch".to_owned(),
        }];
        board.state.done = vec![todo_board::Task {
            id: 4,
            title: "Add the mock counterpart".to_owned(),
        }];
        board.state.next_id = 5;
    }
    board.render(&mut ui).expect("initial render");

    ui.show(board.widgets.window).expect("show window");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_close = Rc::clone(&should_exit);
    ui.on_window_close(board.widgets.window, move || should_exit_close.set(true))
        .expect("close callback");

    // Event loop. `wait_event` blocks inside the platform event system
    // (GTK main context / Win32 GetMessage) instead of busy-sleeping.
    // The handler cannot call `ui.set_*` (the ui is borrowed), so it
    // returns actions and the loop applies + re-renders afterwards.
    let mut pending: Vec<todo_board::Action> = Vec::new();
    let mut dirty_since: Option<Instant> = None;

    while !should_exit.get() {
        let event = ui.wait_event().expect("wait for event");
        if matches!(event, UiEvent::WindowClosed { .. }) {
            should_exit.set(true);
            break;
        }

        pending.append(&mut board.handle_event(event));
        let actions: Vec<todo_board::Action> = pending.drain(..).collect();
        let (mutations, quit) = board.apply(&actions);
        if quit {
            should_exit.set(true);
        }
        if mutations > 0 {
            dirty_since = Some(Instant::now());
        }
        board.render(&mut ui).expect("render");

        // Debounced persistence: wait until the board has been idle for a
        // moment, serialize on the main thread, then write in the
        // background. Save errors surface in the status line.
        if let Some(since) = dirty_since {
            if since.elapsed() >= Duration::from_millis(500) {
                dirty_since = None;
                let json = serde_json::to_string_pretty(&board.state)
                    .map_err(|err| err.to_string());
                match json {
                    Ok(json) => {
                        let path = data_path.clone();
                        std::thread::spawn(move || {
                            let temp = path.with_extension("json.tmp");
                            let _ = std::fs::write(&temp, &json);
                            let _ = std::fs::rename(&temp, &path);
                        });
                    }
                    Err(err) => {
                        board.note = Some(format!("save failed: {err}"));
                        board.render(&mut ui).expect("render note");
                    }
                }
            }
        }
    }

    let _ = board.save_to(&data_path);
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
