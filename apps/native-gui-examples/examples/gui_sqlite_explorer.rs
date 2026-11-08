//! Native runner for the SQLite Explorer application using `platform_backend`.
//!
//! Provides an interactive read-only database browser with schema navigation,
//! bounded query execution with cancellation, paginated tabular results with sortable columns,
//! and schema diagram preview.
//!
//! Opens the Northwind Outfitters showcase database. `NATIVE_GUI_SHOWCASE_LIST=1`
//! prints the documented actions; `NATIVE_GUI_SHOWCASE_STEP=<id>` (for example
//! `er-diagram`) starts in that action's result state (B-1038).
//!
//! Run with:
//! - Linux: `cargo run --features gtk-backend --example gui_sqlite_explorer`
//! - Windows: `cargo run --features windows-backend --example gui_sqlite_explorer`
//! - macOS: `cargo run --features cocoa-backend --example gui_sqlite_explorer`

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
#[path = "common/sqlite_explorer.rs"]
mod sqlite_explorer;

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
#[path = "common/showcase_sqlite.rs"]
mod showcase_sqlite;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{GuiResult, Ui, UiEvent};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use sqlite_explorer::SqliteExplorerApp;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    // B-1038: NATIVE_GUI_SHOWCASE_LIST prints the action catalog; NATIVE_GUI_SHOWCASE_STEP
    // replays one documented action before the first frame.
    let tour = showcase_sqlite::tour();
    let step = match showcase::mode_from_env() {
        showcase::Mode::List => {
            showcase::print_step_ids(&tour);
            return Ok(());
        }
        showcase::Mode::Step(id) => Some(id),
        showcase::Mode::Normal => None,
    };

    let backend = platform_backend::make_backend("SqliteExplorer")?;
    let mut ui = Ui::new(backend);
    let mut app = SqliteExplorerApp::with_sample(showcase_sqlite::create_showcase_database);
    let window = app.build(&mut ui)?;

    let is_showcase_step = step.is_some();
    if let Some(id) = step {
        let step = tour.step(&id).ok_or_else(|| {
            native_gui::GuiError::Backend(format!(
                "gui_sqlite_explorer: unknown showcase step '{id}'"
            ))
        })?;
        showcase::replay(&mut app, &mut ui, step, |app, ui, event| {
            app.handle_event(ui, event)
        })?;
    }

    ui.set_size(
        window,
        sqlite_explorer::WINDOW_WIDTH,
        sqlite_explorer::WINDOW_HEIGHT,
    )?;
    ui.set_layout_root(window)?;
    ui.compute_layout(
        window,
        sqlite_explorer::WINDOW_WIDTH as f32,
        sqlite_explorer::WINDOW_HEIGHT as f32,
    )?;
    ui.show(window)?;

    // Drain initial synthetic events from window construction/presentation so they do
    // not linger in the queue.
    while let Ok(Some(_)) = ui.poll_event() {}

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_SQLITE_EXPLORER_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose)? {
            Some(event) => event,
            None => {
                autoclose.report();
                break;
            }
        };
        match event {
            UiEvent::WindowClosed { widget_id } if widget_id == window => break,
            event => {
                // B-1356: In showcase replay step mode, initial synthetic/stale event loop noise
                // from Cocoa (such as SelectionChanged or TextChanged) must not overwrite
                // the replayed tour state.
                if !is_showcase_step {
                    let _ = app.handle_event(&mut ui, event);
                }
            }
        }
    }

    Ok(())
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
