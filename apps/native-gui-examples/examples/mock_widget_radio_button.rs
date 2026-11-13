use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("RadioButton widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(container, 16).unwrap();
    ui.set_container_gap(container, 8).unwrap();

    let radio1 = ui
        .create(WidgetKind::RadioButton, Some("Option A"))
        .unwrap();
    let radio2 = ui
        .create(WidgetKind::RadioButton, Some("Option B"))
        .unwrap();
    let radio3 = ui
        .create(WidgetKind::RadioButton, Some("Option C"))
        .unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, radio1).unwrap();
    ui.attach(container, radio2).unwrap();
    ui.attach(container, radio3).unwrap();
    ui.set_checked(radio1, true).unwrap();
    ui.show(window).unwrap();

    println!("RadioButton example created {} widgets", ui.widget_count());
}
