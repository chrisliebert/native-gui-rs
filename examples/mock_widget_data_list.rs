use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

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

    ui.show(window).expect("window should be shown");

    println!("DataList example created {} widgets", ui.widget_count());
}
