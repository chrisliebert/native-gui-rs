//! Temporary diagnostic test (backlog B-209 investigation): prints the taffy
//! layout that `Ui::compute_layout` would push into the Win32 backend for the
//! `gui_declarative_demo` tree.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::declarative::{Button, Container, DeclarativeUi, Label, Window};
use native_gui_rs::Ui;

#[test]
fn probe_declarative_demo_taffy_layout() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let mut app = Window::new("Declarative Native UI").child(
        Container::vertical()
            .child(Label::new("Welcome to the 10x declarative rewrite!"))
            .child(Button::new("Increment Counter"))
            .child(Label::new("Counter: 0")),
    );

    let root_id = ui.render(&mut app).expect("render");

    // Print the layout before compute_layout (all zeros expected).
    eprintln!("--- before compute_layout ---");
    for (id, node) in &ui.taffy_nodes {
        if let Ok(layout) = ui.taffy.layout(*node) {
            eprintln!(
                "id={:?} size=({}, {}) pos=({}, {})",
                id,
                layout.size.width,
                layout.size.height,
                layout.location.x,
                layout.location.y
            );
        }
    }

    let result = ui.compute_layout(root_id, 400.0, 300.0);
    eprintln!("compute_layout result: {result:?}");

    eprintln!("--- after compute_layout ---");
    for (id, node) in &ui.taffy_nodes {
        if let Ok(layout) = ui.taffy.layout(*node) {
            eprintln!(
                "id={:?} size=({}, {}) pos=({}, {})",
                id,
                layout.size.width,
                layout.size.height,
                layout.location.x,
                layout.location.y
            );
        }
    }
}

