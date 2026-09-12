use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Separator widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let separator = ui.create(WidgetKind::Separator, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, separator).unwrap();
    ui.show(window).unwrap();

    println!("Separator example created {} widgets", ui.widget_count());
}
