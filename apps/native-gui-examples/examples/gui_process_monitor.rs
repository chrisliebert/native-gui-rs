//! Native process-monitor demo: spawn a child with `std::process` and stream
//! its stdout/stderr lines through a `UiProxy` without ever touching `Ui` on
//! the worker thread.
//!
//! Edit the command line (the demo prints a few lines over about two
//! seconds), press Start, and watch the capped log tail plus the
//! running/exited/cancelled status. The job's live process tree (the child
//! and its descendants) refreshes while it runs: select a process and press
//! Kill (that PID only) or Kill tree (it and every descendant), each behind a
//! native confirm dialog. Cancel kills the whole job tree, so `sh -c` /
//! `cmd /C` grandchildren are never orphaned (Unix process group, Windows job
//! object).
//!
//! The shared model lives in `examples/common/process_monitor.rs`; the
//! headless counterpart is `examples/mock_process_monitor.rs`.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1039).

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
#[path = "common/showcase_data_apps.rs"]
mod showcase_data_apps;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{Ui, UiEvent};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let tour = showcase_data_apps::process_monitor_tour();
    let step = match showcase::mode_from_env() {
        showcase::Mode::List => {
            showcase::print_step_ids(&tour);
            return;
        }
        showcase::Mode::Step(id) => Some(id),
        showcase::Mode::Normal => None,
    };

    let backend =
        platform_backend::make_backend("NativeGuiRsProcessMonitor").expect("create backend");
    let mut ui = Ui::new(backend);

    let proxy = ui.task_proxy();
    let mut app = showcase_data_apps::create_showcase_process_monitor();
    app.set_proxy(proxy);
    let window = app.build(&mut ui).expect("build process monitor UI");

    if let Some(id) = step {
        let step = tour.step(&id).unwrap_or_else(|| {
            panic!("gui_process_monitor: unknown showcase step '{id}'");
        });
        let _ = showcase::replay(&mut app, &mut ui, step, |app, ui, event| {
            app.handle_event(ui, &event)
        });
    }

    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_PROCESS_MONITOR_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose) {
            Ok(Some(event)) => event,
            Ok(None) => {
                autoclose.report();
                break;
            }
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        match event {
            UiEvent::WindowClosed { .. } => {
                app.cleanup();
                break;
            }
            event => {
                let _ = app.handle_event(&mut ui, &event);
            }
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
