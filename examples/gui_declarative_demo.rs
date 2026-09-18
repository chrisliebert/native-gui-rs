#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{
    declarative::{Button, Container, DeclarativeUi, Label, Window},
    Ui, UiEvent,
};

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
fn main() {
    let backend = platform_backend::make_backend("Declarative Demo").unwrap();
    let mut ui = Ui::new(backend);

    // Declaratively build the UI
    let mut app = Window::new("Declarative Native UI").child(
        Container::vertical()
            .child(Label::new("Welcome to the 10x declarative rewrite!"))
            .child(Button::new("Increment Counter"))
            .child(Label::new("Counter: 0")),
    );

    // Render the declarative tree into raw native WidgetIds
    let root_id = ui
        .render(&mut app)
        .expect("Failed to render declarative UI");

    // Compute layout using Taffy (Flexbox) and apply bounds natively!
    ui.compute_layout(root_id, 400.0, 300.0)
        .expect("Failed to compute layout");

    ui.show(root_id).unwrap();

    // Library-managed resize: the declarative root re-lays out itself on
    // window resize; no manual plumbing needed.
    ui.set_layout_root(root_id).expect("register layout root");

    let mut counter = 0;

    let mut closed = false;
    while !closed {
        ui.dispatch_events(|event| {
            match event {
                UiEvent::WindowClosed { widget_id } => {
                    if widget_id == root_id {
                        closed = true;
                    }
                }
                UiEvent::Clicked { widget_id: _ } => {
                    counter += 1;
                    println!("Counter updated to {}", counter);
                    // In a fully reactive MVP, this would be updated via Signal automatically.
                    // For this demo, we just print to console to show the event fired.
                }
                _ => {}
            }
        })
        .unwrap();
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
