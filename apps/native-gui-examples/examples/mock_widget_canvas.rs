//! Headless twin of `gui_widget_canvas`: draws the same diagram on the Mock
//! backend and adds a marker the way a click does.

#[path = "common/canvas_demo.rs"]
mod canvas_demo;

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Canvas widget example"))
        .expect("window should be created");
    let canvas = ui
        .create(WidgetKind::Canvas, None)
        .expect("canvas should be created");
    ui.attach(window, canvas).expect("attach canvas");

    let mut scene = canvas_demo::diagram();
    ui.set_canvas_scene(canvas, &scene).expect("draw diagram");
    scene.primitives.push(canvas_demo::marker(300, 280));
    ui.set_canvas_scene(canvas, &scene).expect("add a marker");
    ui.show(window).expect("window should be shown");

    println!(
        "Canvas example: {} primitives in a {}x{} scene",
        scene.primitives.len(),
        canvas_demo::WIDTH,
        canvas_demo::HEIGHT
    );
}
