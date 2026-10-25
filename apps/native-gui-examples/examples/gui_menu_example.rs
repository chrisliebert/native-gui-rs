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
use std::cell::Cell;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use std::rc::Rc;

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
use native_gui::{
    declarative::{Container, DeclarativeUi, Label, TextArea, Window},
    Color, Ui, UiEvent, WidgetId,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsMenuExample").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut last_activated_label = WidgetId(0);
    let mut app = Window::new("Native menu example").size(540.0, 320.0).child(
        Container::vertical()
            .percent_size(1.0, 1.0)
            .padding(16.0)
            .gap(0.0, 6.0)
            .child(
                TextArea::new(
                    "Menu structure\n\n\
                     Help\n\
                       About  (Ctrl+A)\n\
                       Help Topics  (Ctrl+Shift+H)\n\n\
                     File\n\
                       Quit  (Ctrl+Q)",
                )
                .bg_color(Color::rgb(245, 248, 252))
                .flex_grow(1.0),
            )
            .child(
                Label::new("Last activated: none yet")
                    .size(490.0, 24.0)
                    .bind_id(&mut last_activated_label),
            ),
    );
    let window = ui.render(&mut app).expect("render menu example window");
    ui.set_size(window, 540, 320)
        .expect("size menu example window");
    ui.compute_layout(window, 540.0, 320.0)
        .expect("layout menu example window");

    native_gui::menu! { ui => window:
        _help "Help" {
            about "About" @ "Ctrl+A",
            topics "Help Topics" @ "Ctrl+Shift+H",
        },
        _file "File" {
            quit "Quit" @ "Ctrl+Q",
        },
    }

    // B-878 / B-1303 / B-1311: re-apply size and compute layout after attaching menu so the client area
    // is not reduced by the menu bar height on Win32.
    ui.set_size(window, 540, 320)
        .expect("re-size menu example window");
    ui.compute_layout(window, 540.0, 320.0)
        .expect("re-layout menu example window");

    let should_exit = Rc::new(Cell::new(false));
    let should_exit_for_cb = Rc::clone(&should_exit);
    let last_activated = Rc::new(Cell::new(None::<&'static str>));
    let last_activated_for_events = Rc::clone(&last_activated);
    ui.on_menu_item_selected(about, || {
        println!("About selected");
    })
    .expect("register about callback");
    ui.on_menu_item_selected(topics, || {
        println!("Help Topics selected");
    })
    .expect("register topics callback");
    ui.on_menu_item_selected(quit, move || {
        println!("Quit selected");
        should_exit_for_cb.set(true);
    })
    .expect("register quit callback");

    let should_exit_for_close = Rc::clone(&should_exit);
    ui.on_window_close(window, move || {
        should_exit_for_close.set(true);
    })
    .expect("register close callback");

    ui.show(window).expect("show window");
    ui.set_layout_root(window).expect("register layout root");

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_MENU_EXAMPLE_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !should_exit.get() {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        ui.dispatch_events(|event| {
            if let UiEvent::MenuItemSelected { menu_id, item_id } = event {
                println!("Menu event: menu={}, item={}", menu_id.0, item_id.0);
                let label = if item_id == about {
                    Some("Help / About")
                } else if item_id == topics {
                    Some("Help / Help Topics")
                } else if item_id == quit {
                    Some("File / Quit")
                } else {
                    None
                };
                if let Some(label) = label {
                    last_activated_for_events.set(Some(label));
                }
            }
        })
        .expect("dispatch should succeed");
        if let Some(label) = last_activated.take() {
            ui.set_text(last_activated_label, &format!("Last activated: {label}"))
                .expect("update last activated menu item");
        }
        if !should_exit.get() {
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
