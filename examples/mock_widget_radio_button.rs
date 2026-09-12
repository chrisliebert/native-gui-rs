use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("RadioButton widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let radio = ui
        .create(WidgetKind::RadioButton, Some("Enable mode"))
        .unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, radio).unwrap();
    ui.set_checked(radio, true).unwrap();
    ui.show(window).unwrap();

    println!("RadioButton example created {} widgets", ui.widget_count());
}
