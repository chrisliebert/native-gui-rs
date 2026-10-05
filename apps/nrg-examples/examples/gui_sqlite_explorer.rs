//! Native runner for the SQLite Explorer application using `platform_backend`.
//!
//! Provides an interactive read-only database browser with schema navigation,
//! bounded query execution with cancellation, paginated tabular results with sortable columns,
//! and schema diagram preview.
//!
//! Run with:
//! - Linux: `cargo run --features gtk-backend --example gui_sqlite_explorer`
//! - Windows: `cargo run --features windows-backend --example gui_sqlite_explorer`
//! - macOS: `cargo run --features cocoa-backend --example gui_sqlite_explorer`

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/sqlite_explorer.rs"]
mod sqlite_explorer;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use nrg::{GuiResult, Ui, UiEvent};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use sqlite_explorer::SqliteExplorerApp;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() -> GuiResult<()> {
    let backend = platform_backend::make_backend("SqliteExplorer")?;
    let mut ui = Ui::new(backend);
    let mut app = SqliteExplorerApp::new();
    let window = app.build(&mut ui)?;

    ui.set_size(window, 1024, 700)?;
    ui.set_layout_root(window)?;
    ui.compute_layout(window, 1024.0, 700.0)?;
    ui.show(window)?;

    // B-442: a capture/smoke runner can bound this run with
    // NGRS_SQLITE_EXPLORER_AUTOCLOSE_MS (or NGRS_EXAMPLE_AUTOCLOSE_MS).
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
                let _ = app.handle_event(&mut ui, event);
            }
        }
    }

    Ok(())
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
