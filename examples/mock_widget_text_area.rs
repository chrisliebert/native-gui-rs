use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("TextArea widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let text_area = ui
        .create(WidgetKind::TextArea, Some("Initial line 1\nInitial line 2"))
        .expect("text area should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, text_area)
        .expect("text area should be attached to container");
    ui.set_text(text_area, "Updated line 1\nUpdated line 2")
        .expect("text area value should be updated");
    ui.show(window).expect("window should be shown");

    println!("TextArea example created {} widgets", ui.widget_count());
}
