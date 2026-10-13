use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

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
    ui.set_min_size(tree, 320, 180).unwrap();
    ui.set_flex_grow(container, 1.0).unwrap();
    ui.set_flex_grow(tree, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 480, 280).unwrap();
    ui.show(window).unwrap();

    assert_eq!(ui.flex_grow(container), Ok(1.0));
    assert_eq!(ui.flex_grow(tree), Ok(1.0));
    assert_eq!(ui.widget(window).and_then(|w| w.size), Some((480, 280)));

    println!("TreeView example created {} widgets", ui.widget_count());
}
