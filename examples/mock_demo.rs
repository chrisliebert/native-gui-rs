use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Mock App")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let label = ui
        .create(WidgetKind::Label, Some("Hello from mock backend"))
        .unwrap();
    let button = ui.create(WidgetKind::Button, Some("Click")).unwrap();
    let file_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Choose File…"))
        .unwrap();
    let alert_dialog = ui
        .create(WidgetKind::AlertDialog, Some("Something happened"))
        .unwrap();
    let text_area = ui
        .create(WidgetKind::TextArea, Some("Editable text\nmultiline"))
        .unwrap();
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Enable feature"))
        .unwrap();
    let combo_box = ui.create(WidgetKind::ComboBox, None).unwrap();
    let progress_bar = ui.create(WidgetKind::ProgressBar, None).unwrap();
    let data_list = ui.create(WidgetKind::DataList, None).unwrap();
    let data_grid = ui.create(WidgetKind::DataGrid, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, label).unwrap();
    ui.attach(container, button).unwrap();
    ui.attach(container, file_chooser).unwrap();
    ui.attach(container, alert_dialog).unwrap();
    ui.attach(container, text_area).unwrap();
    ui.attach(container, checkbox).unwrap();
    ui.attach(container, combo_box).unwrap();
    ui.attach(container, progress_bar).unwrap();
    ui.attach(container, data_list).unwrap();
    ui.attach(container, data_grid).unwrap();

    ui.set_text(label, "All widget kinds are present").unwrap();
    ui.set_checked(checkbox, true).unwrap();
    ui.set_data_list_items(
        data_list,
        &["First".to_owned(), "Second".to_owned(), "Third".to_owned()],
    )
    .unwrap();
    ui.set_data_grid_rows(
        data_grid,
        &[
            vec!["Name".to_owned(), "Value".to_owned()],
            vec!["Alpha".to_owned(), "1".to_owned()],
            vec!["Beta".to_owned(), "2".to_owned()],
        ],
    )
    .unwrap();
    ui.show(window).unwrap();

    println!("Built UI with {} widgets", ui.widget_count());
}
