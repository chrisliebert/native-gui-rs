//! Native stock-art demo: role/DPI/theme resolution (CAP-004d).
//!
//! The shared model lives in `examples/common/artprov_core.rs`; the headless
//! counterpart is `examples/mock_artprov.rs`. The window shows the portable
//! provider's own rasters for eight roles in both DPI variants (small/large at
//! 2x), switches palettes with the Light/Dark buttons, and probes the lane's
//! native stock-art tier — Win32 resolves the severity roles through
//! `LoadImageW`, GTK looks them up in the icon theme, and lanes without system
//! art show the typed `UnsupportedCapability` message instead.
//!
//! Run:
//!   cargo run --features gtk-backend --example gui_artprov      # Linux
//!   cargo run --features windows-backend --example gui_artprov  # Windows

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/artprov_core.rs"]
mod artprov_core;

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
use native_gui_rs::{Ui, UiEvent};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsArtprov").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut demo = artprov_core::ArtprovDemo::build(&mut ui).expect("build artprov demo");

    demo.render(&mut ui).expect("initial render");
    ui.show(demo.widgets.window).expect("show window");

    loop {
        let event = match ui.wait_event() {
            Ok(event) => event,
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        match event {
            UiEvent::WindowClosed { .. } => break,
            event => {
                let used = match demo.on_event(&mut ui, &event) {
                    Ok(used) => used,
                    Err(err) => {
                        eprintln!("event handling failed: {err}");
                        false
                    }
                };
                if used {
                    if let Err(err) = demo.render(&mut ui) {
                        eprintln!("render failed: {err}");
                    }
                }
            }
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
