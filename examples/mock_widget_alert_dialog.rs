use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{AlertLevel, Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("AlertDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let alert = ui
        .create(WidgetKind::AlertDialog, Some("Operation failed"))
        .expect("alert dialog should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, alert)
        .expect("alert should be attached to container");
    ui.set_alert_level(alert, AlertLevel::Error)
        .expect("alert level should be updated");
    ui.show(window).expect("window should be shown");

    println!("AlertDialog example created {} widgets", ui.widget_count());
}
