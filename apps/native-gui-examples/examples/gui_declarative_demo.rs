#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    declarative::{Button, Container, DeclarativeUi, Label, TextArea, Window},
    Color, Ui, UiEvent, WidgetId,
};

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
fn main() {
    let backend = platform_backend::make_backend("Declarative Demo").unwrap();
    let mut ui = Ui::new(backend);

    let mut button_id = WidgetId(0);
    let mut counter_label = WidgetId(0);
    let mut app = Window::new("Declarative Native UI")
        .size(600.0, 300.0)
        .child(
            Container::vertical()
                .percent_size(1.0, 1.0)
                .padding(18.0)
                .gap(0.0, 10.0)
                .child(Label::new("Welcome to the 10x declarative rewrite!"))
                .child(
                    Button::new("Increment Counter")
                        .size(240.0, 36.0)
                        .min_height(36.0)
                        .bind_id(&mut button_id),
                )
                .child(Label::new("Counter: 0").bind_id(&mut counter_label))
                .child(
                    TextArea::new(
                        "Resizable declarative content area\n\
                         The button and labels keep natural height; this pane grows with the window.",
                    )
                    .bg_color(Color::rgb(245, 248, 252))
                    .flex_grow(1.0),
                ),
        );

    // Render the declarative tree into raw native WidgetIds
    let root_id = ui
        .render(&mut app)
        .expect("Failed to render declarative UI");

    // Compute a padded, spaced layout and apply bounds natively.
    ui.set_size(root_id, 600, 300)
        .expect("size declarative window");
    ui.compute_layout(root_id, 600.0, 300.0)
        .expect("Failed to compute layout");

    ui.show(root_id).unwrap();

    // Library-managed resize: the declarative root re-lays out itself on
    // window resize; no manual plumbing needed.
    ui.set_layout_root(root_id).expect("register layout root");

    // B-1293: Unfocus any child control before capture so the screenshot shows
    // a clean, settled window state without a blinking insertion cursor or focus ring.
    let _ = ui.focus(root_id);

    let mut counter = 0;

    let mut closed = false;
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_DECLARATIVE_DEMO_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !closed {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        let mut clicked = false;
        ui.dispatch_events(|event| match event {
            UiEvent::WindowClosed { widget_id } => {
                if widget_id == root_id {
                    closed = true;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == button_id => {
                counter += 1;
                clicked = true;
                println!("Counter updated to {}", counter);
            }
            _ => {}
        })
        .unwrap();

        if clicked {
            ui.set_text(counter_label, &format!("Counter: {counter}"))
                .expect("update counter label");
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
