use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Button widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let button = ui
        .create(WidgetKind::Button, Some("Press"))
        .expect("button should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, button)
        .expect("button should be attached to container");
    ui.set_text(button, "Pressed")
        .expect("button text should be updated");
    ui.show(window).expect("window should be shown");

    println!("Button example created {} widgets", ui.widget_count());
}
