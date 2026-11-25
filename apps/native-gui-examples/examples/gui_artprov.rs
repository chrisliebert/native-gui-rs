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
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/artprov_core.rs"]
mod artprov_core;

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
fn relayout<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    widgets: &artprov_core::ArtprovWidgets,
    width: i32,
    _height: i32,
) {
    let content_width = (width - 40).max(760);
    let columns = if width >= 1400 { 3 } else { 2 };
    let col_width = (content_width / columns).max(360);
    let _ = ui.set_size(widgets.heading, content_width, 22);
    let _ = ui.set_size(widgets.subtitle, content_width, 20);

    for (index, row) in widgets.previews.iter().enumerate() {
        let col = index as i32 % columns;
        let line = index as i32 / columns;
        let x = 20 + col * col_width;
        let y = 104 + line * 88;
        let _ = ui.set_position(row.label, x, y);
        let _ = ui.set_size(row.label, (col_width - 24).max(260), 18);
        let _ = ui.set_position(row.small, x, y + 20);
        let _ = ui.set_position(row.large, x + 44, y + 20);
        let _ = ui.set_position(row.caption, x + 122, y + 36);
        let _ = ui.set_size(row.caption, (col_width - 142).max(220), 20);
    }

    let preview_rows = ((widgets.previews.len() as i32 + columns - 1) / columns).max(1);
    let native_top = 104 + preview_rows * 88 + 10;
    let _ = ui.set_position(widgets.native_heading, 20, native_top);
    let _ = ui.set_size(widgets.native_heading, content_width, 18);
    // AppKit's text view insets its first line, so a 20 px box cut the
    // bottom of every native-tier status line on macOS.
    let status_height = if cfg!(target_os = "macos") { 26 } else { 20 };
    for (index, row) in widgets.native.iter().enumerate() {
        let x = 20 + (index % 2) as i32 * (content_width / 2).max(360);
        let y = native_top + 24 + (index / 2) as i32 * 34;
        let _ = ui.set_position(row.label, x, y);
        let _ = ui.set_position(row.image, x + 136, y - 6);
        let _ = ui.set_position(row.status, x + 174, y);
        let _ = ui.set_size(
            row.status,
            (content_width / 2 - 190).max(220),
            status_height,
        );
    }

    let native_rows = ((widgets.native.len() as i32 + 1) / 2).max(1);
    let status_top = native_top + 24 + native_rows * 34 + 6;
    let _ = ui.set_position(widgets.status, 20, status_top);
    let _ = ui.set_size(widgets.status, content_width, 20);
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsArtprov").expect("create backend");
    let mut ui = Ui::new(backend);
    let mut demo = artprov_core::ArtprovDemo::build(&mut ui).expect("build artprov demo");

    relayout(&mut ui, &demo.widgets, 1120, 800);
    demo.render(&mut ui).expect("initial render");
    ui.show(demo.widgets.window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_ARTPROV_AUTOCLOSE_MS (or the shared NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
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
                relayout(&mut ui, &demo.widgets, width, height);
            }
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
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
