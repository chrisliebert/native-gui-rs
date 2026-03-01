use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Mock App")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let label = ui.create(WidgetKind::Label, Some("Hello from mock backend"))
        .unwrap();
    let button = ui.create(WidgetKind::Button, Some("Click"))
        .unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, label).unwrap();
    ui.attach(container, button).unwrap();
    ui.show(window).unwrap();

    println!("Built UI with {} widgets", ui.widget_count());
}
