//! TODO / kanban board — app-style project template.
//!
//! Demonstrates how to structure a small but complete Native GUI app:
//!   - `examples/common/todo_board.rs` holds all backend-agnostic app logic
//!   - this file is a thin entry point on the `app` bootstrap: backend
//!     selection, window lifecycle, and the event loop come from the library
//!
//! Run:
//!   cargo run --features gtk-backend --example gui_todo_board      # Linux
//!   cargo run --features windows-backend --example gui_todo_board  # Windows

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/todo_board.rs"]
mod todo_board;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_editors.rs"]
mod showcase_editors;

use native_gui::app::{App, AppFlow};
use native_gui::{Backend, GuiResult, Ui, UiEvent, WidgetId};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use todo_board::{Action, TodoBoard};

/// App state owned by and driven through [`app::run`].
struct TodoBoardApp {
    board: Option<TodoBoard>,
    data_path: Option<PathBuf>,
    pending: Vec<Action>,
    dirty_since: Option<Instant>,
}

impl TodoBoardApp {
    fn new() -> Self {
        Self {
            board: None,
            data_path: None,
            pending: Vec::new(),
            dirty_since: None,
        }
    }
}

impl<B: Backend> App<B> for TodoBoardApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        // App core: the exact same code runs on GTK, Win32, and the mock
        // backend.
        let mut board = TodoBoard::build(ui)?;

        // Library-managed resize: `dispatch_events` re-runs the declarative
        // layout automatically whenever the window is resized. No app
        // plumbing.
        ui.set_layout_root(board.widgets.window)?;
        ui.set_size(board.widgets.window, 980, 640)?;
        ui.compute_layout(board.widgets.window, 980.0, 640.0)?;

        // Seed sample tasks on first run so the board opens with content,
        // then restore + persist state across sessions.
        //
        // Persist under the platform app-data dir (never the CWD) so the
        // example behaves the same from any launch location.
        let data_dir = ui
            .app_data_dir()
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("native-gui")
            .join("todo-board");
        if let Err(err) = std::fs::create_dir_all(&data_dir) {
            eprintln!("warning: could not create data dir {data_dir:?}: {err}");
        }
        let data_path = data_dir.join("kanban_tasks.json");
        // Capture runs set NATIVE_GUI_SCREENSHOT_MODE so every lane shows the
        // same seeded board, not a leftover session (X2).
        let screenshot_mode = std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some();
        if data_path.exists() && !screenshot_mode {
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
        board.render(ui)?;

        let window = board.widgets.window;
        self.board = Some(board);
        self.data_path = Some(data_path);
        Ok(window)
    }

    /// One event-loop step. `app::run` hands over `&mut Ui`, so actions are
    /// applied and re-rendered inline (no callback borrow workaround).
    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }

        let board = self.board.as_mut().expect("build() runs before update()");
        self.pending.append(&mut board.handle_event(event));
        let actions = std::mem::take(&mut self.pending);
        let (mutations, quit) = board.apply(&actions);
        if mutations > 0 {
            self.dirty_since = Some(Instant::now());
        }
        board.render(ui)?;

        // Debounced persistence: wait until the board has been idle for a
        // moment, serialize on the main thread, then write in the
        // background. Save errors surface in the status line.
        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(500) {
                self.dirty_since = None;
                if std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some() {
                    return Ok(if quit {
                        AppFlow::Exit
                    } else {
                        AppFlow::Continue
                    });
                }
                match serde_json::to_string_pretty(&board.state) {
                    Ok(json) => {
                        let path = self.data_path.as_ref().expect("build() runs first").clone();
                        std::thread::spawn(move || {
                            let temp = path.with_extension("json.tmp");
                            let _ = std::fs::write(&temp, &json);
                            let _ = std::fs::rename(&temp, &path);
                        });
                    }
                    Err(err) => {
                        board.note = Some(format!("save failed: {err}"));
                        board.render(ui)?;
                    }
                }
            }
        }

        Ok(if quit {
            AppFlow::Exit
        } else {
            AppFlow::Continue
        })
    }

    /// Final save after the loop ends (window close or menu quit).
    fn finish(&mut self) {
        if std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some() {
            return;
        }
        if let (Some(board), Some(path)) = (self.board.as_ref(), self.data_path.as_ref()) {
            let _ = board.save_to(path);
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_editors::todo_board_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsTodoBoard",
            "Task Board — Native GUI",
            showcase::Showcased::from_env(showcase_editors::TodoBoardApp::new(), tour),
        );
    }
    platform_backend::run_app(
        "NativeGuiRsTodoBoard",
        "Task Board — Native GUI",
        TodoBoardApp::new(),
    )
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
    Ok(())
}
