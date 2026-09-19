//! Native showcase entry point (SHOWCASE-002, backlog B-503).
//!
//! The composed shell lives in `examples/common/showcase/mod.rs`; this entry
//! point owns the compile-time backend choice, the `NGRS_SHOWCASE_*`
//! environment contract, the event loop (including the capture-lane
//! autoclose), and the preferences round trip. The headless twin is
//! `examples/mock_showcase.rs`; design: `docs/showcase-app-design.md`.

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
#[path = "common/showcase/mod.rs"]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::time::{Duration, Instant};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::Ui;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsShowcase").expect("create backend");
    let mut ui = Ui::new(backend);

    let config = showcase::ShowcaseConfig::from_env();
    let mut state = showcase::ShowcaseState::new(config);
    let prefs_path = ui.app_data_dir().ok().map(|dir| dir.join("showcase.json"));
    if let Some(path) = prefs_path.as_deref() {
        match showcase::ShowcasePrefs::load_from(path) {
            Ok(showcase::LoadOutcome::Loaded(prefs)) => state.apply_prefs(&prefs),
            Ok(_) => {}
            Err(error) => eprintln!("[gui_showcase] preferences not loaded: {error}"),
        }
    }

    let autoclose_ms = state.config.autoclose_ms;
    let shell = match showcase::build(&mut ui, &mut state) {
        Ok(shell) => shell,
        Err(error) => {
            eprintln!("[gui_showcase] build failed: {error}");
            std::process::exit(1);
        }
    };

    let started = Instant::now();
    let tour_ms = state.config.tour_ms;
    let mut tour_mark = Instant::now();
    let mut running = true;
    while running {
        loop {
            match ui.poll_event() {
                Ok(Some(event)) => match showcase::handle(&mut ui, &shell, &mut state, event) {
                    Ok(showcase::ShellFlow::Continue) => {}
                    Ok(showcase::ShellFlow::Exit) => {
                        running = false;
                    }
                    Err(error) => {
                        eprintln!("[gui_showcase] handler failed: {error}");
                        running = false;
                    }
                },
                Ok(None) => break,
                Err(error) => {
                    eprintln!("[gui_showcase] poll failed: {error}");
                    running = false;
                    break;
                }
            }
        }
        // Apply worker commands on the UI thread (UiProxy posts wake the
        // queue; the drain is what turns them into widget updates).
        let _ = ui.drain_task_commands();
        // Tour mode: advance one page per interval for capture recordings.
        if let Some(tour_ms) = tour_ms {
            if tour_mark.elapsed() >= Duration::from_millis(tour_ms) {
                let next = state.page.next();
                if let Err(error) = showcase::switch_page(&mut ui, &shell, &mut state, next) {
                    eprintln!("[gui_showcase] tour switch failed: {error}");
                }
                tour_mark = Instant::now();
            }
        }
        if let Some(limit) = autoclose_ms {
            if started.elapsed() >= Duration::from_millis(limit) {
                running = false;
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }

    // Never leave a worker running past the window.
    if let Some(job) = state.jobs.running.take() {
        job.request_cancel();
        job.join();
    }

    if let Some(path) = prefs_path.as_deref() {
        if let Err(error) = state.prefs().save_to(path) {
            eprintln!("[gui_showcase] preferences not saved: {error}");
        }
    }
    println!("[gui_showcase] event loop finished");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
