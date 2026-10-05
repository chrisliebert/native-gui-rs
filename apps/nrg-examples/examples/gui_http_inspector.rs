//! Native HTTP/API inspector application demo (B-709).
//!
//! Provides request composition (method, URL, headers, body), local HTTP
//! transport with abortable cancellation, response inspection, and collections.
//!
//! Shared core is in `examples/common/http_inspector.rs`; headless tests in
//! `examples/mock_http_inspector.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/http_inspector.rs"]
mod http_inspector;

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
use http_inspector::InspectorApp;
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use nrg::Ui;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsHttpInspector").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut app = InspectorApp::new();
    let window = app.build(&mut ui).expect("build HTTP inspector UI");
    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NGRS_HTTP_INSPECTOR_AUTOCLOSE_MS (or NGRS_EXAMPLE_AUTOCLOSE_MS).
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
        if let nrg::UiEvent::WindowClosed { .. } = event {
            break;
        }
        let _ = app.handle_event(&mut ui, &event);
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    println!("gui_http_inspector requires a native backend feature (gtk-backend, windows-backend, cocoa-backend)");
}
