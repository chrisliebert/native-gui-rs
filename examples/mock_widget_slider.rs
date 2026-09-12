use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Slider widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let slider = ui.create(WidgetKind::Slider, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, slider).unwrap();
    ui.set_range(slider, 0, 100).unwrap();
    ui.set_step(slider, 5).unwrap();
    ui.set_value(slider, 45).unwrap();
    ui.show(window).unwrap();

    println!("Slider example created {} widgets", ui.widget_count());
}
