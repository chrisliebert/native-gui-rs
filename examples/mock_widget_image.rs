use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Image widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let image = ui.create(WidgetKind::Image, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, image).unwrap();
    ui.set_image_source(image, "./assets/image.png").unwrap();
    ui.show(window).unwrap();

    println!("Image example created {} widgets", ui.widget_count());
}
