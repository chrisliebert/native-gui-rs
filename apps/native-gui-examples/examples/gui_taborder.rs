//! Native tab-order demo: focus traversal and disabled-widget skipping (CAP-002).
//!
//! The shared model lives in `examples/common/taborder_core.rs`; the headless
//! counterpart is `examples/mock_taborder.rs`. Click `Focus next` /
//! `Focus previous` (or press Tab in a real app) and watch the status line and
//! the focus log — disabled and non-focusable widgets are skipped.
//!
//! Run:
//!   cargo run --features gtk-backend --example gui_taborder      # Linux
//!   cargo run --features windows-backend --example gui_taborder  # Windows

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/taborder_core.rs"]
mod taborder_core;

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
use native_gui::{Ui, UiEvent};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsTabOrder").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut demo = taborder_core::TabOrderDemo::build(&mut ui).expect("build tab-order demo");

    demo.render(&mut ui).expect("initial render");
    ui.show(demo.widgets.window).expect("show window");

    // Seed focus on the first candidate; the resulting FocusChanged events
    // flow through the same loop as a real Tab press.
    if let Err(err) = ui.focus(demo.widgets.name_input) {
        eprintln!("warning: initial focus request failed: {err}");
    }

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_TABORDER_AUTOCLOSE_MS (or the shared NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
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
            UiEvent::WindowClosed { .. } => break,
            UiEvent::Clicked { widget_id } if widget_id == demo.widgets.next_button => {
                if let Err(err) = demo.step(&mut ui, false) {
                    eprintln!("focus next failed: {err}");
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == demo.widgets.prev_button => {
                if let Err(err) = demo.step(&mut ui, true) {
                    eprintln!("focus previous failed: {err}");
                }
            }
            event => demo.on_event(&event),
        }

        if let Err(err) = demo.render(&mut ui) {
            eprintln!("render failed: {err}");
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
