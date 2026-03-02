use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Window widget example"))
        .expect("window should be created");

    ui.show(window).expect("window should be shown");

    println!("Window example created {} widget", ui.widget_count());
}
