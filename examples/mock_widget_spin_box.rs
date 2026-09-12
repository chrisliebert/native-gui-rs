use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("SpinBox widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let spin_box = ui.create(WidgetKind::SpinBox, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, spin_box).unwrap();
    ui.set_range(spin_box, 1, 10).unwrap();
    ui.set_step(spin_box, 1).unwrap();
    ui.set_value(spin_box, 3).unwrap();
    ui.show(window).unwrap();

    println!("SpinBox example created {} widgets", ui.widget_count());
}
