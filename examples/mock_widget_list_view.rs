use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("ListView widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let list_view = ui.create(WidgetKind::ListView, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, list_view).unwrap();
    ui.set_data_list_items(list_view, &["One".to_owned(), "Two".to_owned()])
        .unwrap();
    ui.set_selected_index(list_view, 0).unwrap();
    ui.show(window).unwrap();

    println!("ListView example created {} widgets", ui.widget_count());
}
