use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Tabs widget example"))
        .unwrap();
    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    let tab_one = ui.create(WidgetKind::Label, Some("Tab one")).unwrap();
    let tab_two = ui.create(WidgetKind::Label, Some("Tab two")).unwrap();

    ui.attach(window, tabs).unwrap();
    ui.attach(tabs, tab_one).unwrap();
    ui.attach(tabs, tab_two).unwrap();
    ui.set_tab_items(tabs, &["One".to_owned(), "Two".to_owned()])
        .unwrap();
    ui.set_selected_index(tabs, 1).unwrap();
    ui.show(window).unwrap();

    println!("Tabs example created {} widgets", ui.widget_count());
}
