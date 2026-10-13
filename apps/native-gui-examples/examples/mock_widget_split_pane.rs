use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("SplitPane widget example"))
        .unwrap();
    let split = ui.create(WidgetKind::SplitPane, None).unwrap();
    let left = ui.create(WidgetKind::Label, Some("Left")).unwrap();
    let right = ui.create(WidgetKind::Label, Some("Right")).unwrap();

    ui.attach(window, split).unwrap();
    ui.set_flex_grow(split, 1.0).unwrap();
    ui.set_container_direction(split, ContainerDirection::Horizontal)
        .unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(split, right).unwrap();
    ui.set_flex_grow(left, 1.0).unwrap();
    ui.set_flex_grow(right, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 480, 280).unwrap();
    ui.show(window).unwrap();

    assert_eq!(ui.flex_grow(split), Ok(1.0));
    assert_eq!(ui.flex_grow(left), Ok(1.0));
    assert_eq!(ui.flex_grow(right), Ok(1.0));
    assert_eq!(ui.widget(window).and_then(|w| w.size), Some((480, 280)));

    println!("SplitPane example created {} widgets", ui.widget_count());
}
