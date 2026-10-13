use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Container widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 480, 200).expect("set window size");
    ui.show(window).expect("window should be shown");

    assert_eq!(ui.flex_grow(container), Ok(1.0));
    assert_eq!(ui.widget(window).and_then(|w| w.size), Some((480, 200)));

    println!("Container example created {} widgets", ui.widget_count());
}
