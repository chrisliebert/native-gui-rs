use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{ContainerDirection, Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("GroupBox widget example"))
        .unwrap();
    let group = ui.create(WidgetKind::GroupBox, Some("Settings")).unwrap();
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Enable")).unwrap();

    ui.attach(window, group).unwrap();
    ui.set_container_direction(group, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(group, checkbox).unwrap();
    ui.show(window).unwrap();

    println!("GroupBox example created {} widgets", ui.widget_count());
}
