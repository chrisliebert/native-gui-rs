use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DatePicker widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let date_picker = ui.create(WidgetKind::DatePicker, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, date_picker).unwrap();
    ui.set_date_value(date_picker, "2026-03-06").unwrap();
    ui.show(window).unwrap();

    println!("DatePicker example created {} widgets", ui.widget_count());
}
