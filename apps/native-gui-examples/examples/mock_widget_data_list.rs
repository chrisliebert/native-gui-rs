use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("DataList widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let data_list = ui
        .create(WidgetKind::DataList, None)
        .expect("data list should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, data_list)
        .expect("data list should be attached to container");
    ui.set_min_size(data_list, 320, 180).expect("min size");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_flex_grow(data_list, 1.0)
        .expect("data list should grow");

    ui.set_data_list_items(
        data_list,
        &[
            "North".to_owned(),
            "South".to_owned(),
            "East".to_owned(),
            "West".to_owned(),
        ],
    )
    .expect("data list items should be set");

    ui.copy_to_clipboard(data_list)
        .expect("data list copy should succeed");
    ui.paste_from_clipboard(data_list)
        .expect("data list paste should succeed");

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 480, 280).expect("set window size");
    ui.show(window).expect("window should be shown");

    assert_eq!(ui.flex_grow(container), Ok(1.0));
    assert_eq!(ui.flex_grow(data_list), Ok(1.0));
    assert_eq!(ui.widget(window).and_then(|w| w.size), Some((480, 280)));

    println!("DataList example created {} widgets", ui.widget_count());
}
