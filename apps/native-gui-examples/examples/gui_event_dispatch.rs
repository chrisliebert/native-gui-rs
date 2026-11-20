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
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    declarative::{Button, Checkbox, ComboBox, Container, DeclarativeUi, TextArea, Window},
    Ui, UiEvent, WidgetId,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsEventDispatch").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut input = WidgetId(0);
    let mut button = WidgetId(0);
    let mut checkbox = WidgetId(0);
    let mut combo_box = WidgetId(0);
    let mut root = WidgetId(0);
    let mut app = Window::new("Event dispatch example")
        .size(620.0, 360.0)
        .child(
            Container::vertical()
                .percent_size(1.0, 1.0)
                .padding(18.0)
                .gap(0.0, 12.0)
                .bind_id(&mut root)
                .child(
                    TextArea::new("type here\nsecond line")
                        .flex_grow(1.0)
                        .bind_id(&mut input),
                )
                .child(
                    Container::horizontal()
                        .min_size(584.0, 32.0)
                        .gap(12.0, 0.0)
                        .child(
                            Button::new("Click me")
                                .size(110.0, 32.0)
                                .bind_id(&mut button),
                        )
                        .child(
                            Checkbox::new("Enable")
                                .size(140.0, 32.0)
                                .bind_id(&mut checkbox),
                        )
                        .child(
                            ComboBox::new("Alpha|Beta|Gamma")
                                .size(220.0, 32.0)
                                .bind_id(&mut combo_box),
                        ),
                ),
        );
    let window = ui.render(&mut app).expect("render example window");
    ui.set_container_padding(root, 18)
        .expect("root padding");
    ui.set_container_gap(root, 12)
        .expect("root gap");
    ui.set_size(window, 620, 360).expect("size example window");
    ui.compute_layout(window, 620.0, 360.0)
        .expect("layout example window");

    ui.on_window_resize(window, |width, height| {
        println!("[callback] resized to {width}x{height}");
    })
    .expect("register resize callback");
    ui.on_window_close(window, || {
        println!("[callback] window close requested");
    })
    .expect("register close callback");

    ui.show(window).expect("show window");
    // Library-managed resize: layout recomputes automatically for this root.
    ui.set_layout_root(window).expect("register layout root");

    println!("Interact with the window; events are printed below.");
    let mut closed = false;

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_EVENT_DISPATCH_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !closed {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        ui.dispatch_events(|event| {
            println!("{event:?}");
            if matches!(event, UiEvent::WindowClosed { .. }) {
                closed = true;
            }
        })
        .expect("dispatch should succeed");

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
