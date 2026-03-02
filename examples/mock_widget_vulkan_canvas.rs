use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("VulkanCanvas widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let canvas = ui
        .create(WidgetKind::VulkanCanvas, None)
        .expect("vulkan canvas should be created");

    ui.set_size(canvas, 800, 480)
        .expect("canvas size should be set");
    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, canvas)
        .expect("canvas should be attached to container");
    ui.show(window).expect("window should be shown");

    println!("VulkanCanvas example created {} widgets", ui.widget_count());
}
