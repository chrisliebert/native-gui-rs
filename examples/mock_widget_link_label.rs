use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("LinkLabel widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let link = ui.create(WidgetKind::LinkLabel, Some("Open docs")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, link).unwrap();
    ui.set_link_url(link, "https://example.com/docs").unwrap();
    ui.show(window).unwrap();

    println!("LinkLabel example created {} widgets", ui.widget_count());
}
