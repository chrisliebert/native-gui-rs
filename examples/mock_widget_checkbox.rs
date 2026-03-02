use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Checkbox widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Enable option"))
        .expect("checkbox should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, checkbox)
        .expect("checkbox should be attached to container");
    ui.set_checked(checkbox, true)
        .expect("checkbox should be checked");
    ui.show(window).expect("window should be shown");

    println!("Checkbox example created {} widgets", ui.widget_count());
}
