use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("ComboBox widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let combo_box = ui
        .create(WidgetKind::ComboBox, None)
        .expect("combo box should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, combo_box)
        .expect("combo box should be attached to container");
    ui.show(window).expect("window should be shown");

    println!("ComboBox example created {} widgets", ui.widget_count());
}
