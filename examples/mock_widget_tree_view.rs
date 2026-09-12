use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("TreeView widget example"))
        .unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let tree = ui
        .create(WidgetKind::TreeView, Some("Root\n  Child A\n  Child B"))
        .unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, tree).unwrap();
    ui.show(window).unwrap();

    println!("TreeView example created {} widgets", ui.widget_count());
}
