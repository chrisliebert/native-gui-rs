//! Native accessibility inspector: accessible names, roles, and state on real
//! controls (CAP-001).
//!
//! The shared model lives in `examples/common/access_core.rs`; the headless
//! counterpart is `examples/mock_access.rs`. Every control carries an
//! accessible name/description through the shared API, and the inspector
//! readout shows the portable role, the announced name, the projected state,
//! and the role's action vocabulary — the same facts the native bridge serves
//! (Win32 UIA/MSAA via `WM_GETOBJECT`/`IAccessible` today; GTK AT-SPI and Cocoa
//! NSAccessibility land in their CI lanes). Toggle `Disable Delete button` and
//! watch the Delete row flip between `enabled:false` and `enabled:true`.
//!
//! Run:
//!   cargo run --features gtk-backend --example gui_access      # Linux
//!   cargo run --features windows-backend --example gui_access  # Windows

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/access_core.rs"]
mod access_core;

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
    let backend = platform_backend::make_backend("NativeGuiRsAccess").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut demo = access_core::AccessDemo::build(&mut ui).expect("build access demo");

    let initial =
        access_core::layout_for_window(access_core::WINDOW_WIDTH, access_core::WINDOW_HEIGHT);
    let _ = ui.set_size(demo.widgets.favorites, 320, 78);
    let _ = ui.set_size(
        demo.widgets.readout_list,
        initial.content_width,
        initial.readout_height,
    );
    demo.render(&mut ui).expect("initial render");
    ui.show(demo.widgets.window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_ACCESS_AUTOCLOSE_MS (or the shared NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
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
            UiEvent::WindowResized { width, height, .. } if width > 0 && height > 0 => {
                let layout = access_core::layout_for_window(width, height);
                let _ = ui.set_size(
                    demo.widgets.readout_list,
                    layout.content_width,
                    layout.readout_height,
                );
                let _ = ui.set_position(demo.widgets.status, 20, layout.status_y);
                let _ = ui.set_size(
                    demo.widgets.status,
                    layout.content_width,
                    layout.status_height,
                );
                let _ = ui.set_size(demo.widgets.root, width, height);
            }
            event => {
                if let Err(err) = demo.on_event(&mut ui, &event) {
                    eprintln!("event handling failed: {err}");
                }
            }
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
