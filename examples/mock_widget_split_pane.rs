use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{ContainerDirection, Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("SplitPane widget example"))
        .unwrap();
    let split = ui.create(WidgetKind::SplitPane, None).unwrap();
    let left = ui.create(WidgetKind::Label, Some("Left")).unwrap();
    let right = ui.create(WidgetKind::Label, Some("Right")).unwrap();

    ui.attach(window, split).unwrap();
    ui.set_container_direction(split, ContainerDirection::Horizontal)
        .unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(split, right).unwrap();
    ui.show(window).unwrap();

    println!("SplitPane example created {} widgets", ui.widget_count());
}
