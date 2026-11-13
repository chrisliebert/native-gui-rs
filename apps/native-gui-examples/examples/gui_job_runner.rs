//! Native job runner and build dashboard demo.
//!
//! Demonstrates bounded concurrency, stdout/stderr log streaming with ANSI
//! escape parsing/stripping, per-job status pills, and elapsed timers.
//! Seeded jobs are deterministic simulated demo fixtures; user-added jobs
//! spawn real background subprocesses.
//!
//! The shared model lives in `examples/common/job_runner.rs`; the headless
//! counterpart is `examples/mock_job_runner.rs`.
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
    let tour = showcase_data_apps::job_runner_tour();
    let step = match showcase::mode_from_env() {
        showcase::Mode::List => {
            showcase::print_step_ids(&tour);
            return;
        }
        showcase::Mode::Step(id) => Some(id),
        showcase::Mode::Normal => None,
    };

    let backend = platform_backend::make_backend("NativeGuiRsJobRunner").expect("create backend");
    let mut ui = Ui::new(backend);
    let proxy = ui.task_proxy();

    let mut app = showcase_data_apps::create_showcase_job_runner(Some(proxy));
    let window = app.build(&mut ui).expect("build dashboard UI");

    if let Some(id) = step {
        let step = tour.step(&id).unwrap_or_else(|| {
            panic!("gui_job_runner: unknown showcase step '{id}'");
        });
        let _ = showcase::replay(&mut app, &mut ui, step, |app, ui, event| {
            app.handle_event(ui, &event)
        });
    }

    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_JOB_RUNNER_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose) {
            Ok(Some(ev)) => ev,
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
                app.stop();
                break;
            }
            UiEvent::MenuItemSelected { item_id, .. }
                if app
                    .ids
                    .map(|ids| item_id == ids.menu.mi_exit)
                    .unwrap_or(false) =>
            {
                app.stop();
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
