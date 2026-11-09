//! Native HTTP/API inspector application demo (B-709).
//!
//! Provides request composition (method, URL, headers, body), local HTTP
//! transport with abortable cancellation, response inspection, and collections.
//!
//! Shared core is in `examples/common/http_inspector.rs`; headless tests in
//! `examples/mock_http_inspector.rs`.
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
use native_gui::Ui;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let tour = showcase_data_apps::http_inspector_tour();
    let step = match showcase::mode_from_env() {
        showcase::Mode::List => {
            showcase::print_step_ids(&tour);
            return;
        }
        showcase::Mode::Step(id) => Some(id),
        showcase::Mode::Normal => None,
    };

    let backend =
        platform_backend::make_backend("NativeGuiRsHttpInspector").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut app = showcase_data_apps::create_showcase_http_inspector();
    // Deterministic showcase tours are ephemeral; ordinary interactive runs
    // load and save collections in the platform application-data directory.
    if step.is_none() {
        app = app.with_collections_path(
            ui.app_data_dir()
                .expect("app data directory")
                .join("native-gui/http-inspector/collections.json"),
        );
    }
    let window = app.build(&mut ui).expect("build HTTP inspector UI");
    showcase_data_apps::seed_http_inspector(&mut app, &mut ui).expect("seed inspector");

    if let Some(id) = step {
        let step = tour.step(&id).unwrap_or_else(|| {
            panic!("gui_http_inspector: unknown showcase step '{id}'");
        });
        let _ = showcase::replay(&mut app, &mut ui, step, |app, ui, event| {
            app.handle_event(ui, &event)
        });
    }

    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_HTTP_INSPECTOR_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose) {
            Ok(Some(ev)) => ev,
            Ok(None) => {
                autoclose.report();
                break;
            }
            Err(_) => break,
        };
        if let native_gui::UiEvent::WindowClosed { .. } = event {
            break;
        }
        if let Err(error) = app.handle_event(&mut ui, &event) {
            if let Some(ids) = app.ids {
                let _ = ui.set_text(ids.status_label, &error.to_string());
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
    println!("gui_http_inspector requires a native backend feature (gtk-backend, windows-backend, cocoa-backend)");
}
