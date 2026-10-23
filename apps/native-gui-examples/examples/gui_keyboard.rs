//! Native keyboard/IME demo: the key/char/IME ordering contract (CAP-002c).
//!
//! The shared model lives in `examples/common/keyboard_core.rs`; the headless
//! counterpart is `examples/mock_keyboard.rs`. Focus the message field and
//! type: every stroke appears in the log as `KeyDown` → `Char` → `KeyUp`, IME
//! preedits arrive as `CompositionChanged`, and commits extend the committed
//! text. Accelerators claimed by the menu bar never reach this list.
//!
//! Run:
//!   cargo run --features gtk-backend --example gui_keyboard      # Linux
//!   cargo run --features windows-backend --example gui_keyboard  # Windows

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/keyboard_core.rs"]
mod keyboard_core;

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
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsKeyboard").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut demo = keyboard_core::KeyboardDemo::build(&mut ui).expect("build keyboard demo");

    demo.render(&mut ui).expect("initial render");
    ui.set_layout_root(demo.widgets.window)
        .expect("register layout root");
    ui.set_size(demo.widgets.window, 1180, 800)
        .expect("set window size");
    ui.compute_layout(demo.widgets.window, 1180.0, 800.0)
        .expect("compute layout");
    ui.show(demo.widgets.window).expect("show window");

    // Focus the typing target up front: its FocusChanged event is the first
    // entry in the log, exactly like a click into the field would produce.
    if let Err(err) = ui.focus(demo.widgets.input) {
        eprintln!("warning: initial focus request failed: {err}");
    }

    let mut closed = false;
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_KEYBOARD_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !closed {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        let mut needs_render = false;
        if let Err(err) = ui.dispatch_events(|event| match event {
            UiEvent::WindowClosed { .. } => closed = true,
            UiEvent::Clicked { widget_id } if widget_id == demo.widgets.clear_button => {
                demo.clear();
                needs_render = true;
            }
            event => {
                demo.on_event(&event);
                needs_render = true;
            }
        }) {
            eprintln!("event loop error: {err}");
            break;
        }

        if needs_render {
            if let Err(err) = demo.render(&mut ui) {
                eprintln!("render failed: {err}");
            }
        }

        if !closed {
            std::thread::sleep(Duration::from_millis(16));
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
