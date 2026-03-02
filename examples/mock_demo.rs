use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Mock App")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let label = ui.create(WidgetKind::Label, Some("Hello from mock backend"))
        .unwrap();
    let button = ui.create(WidgetKind::Button, Some("Click")).unwrap();
    let text_input = ui.create(WidgetKind::TextInput, Some("Editable text")).unwrap();
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Enable feature"))
        .unwrap();
    let combo_box = ui.create(WidgetKind::ComboBox, None).unwrap();
    let progress_bar = ui.create(WidgetKind::ProgressBar, None).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, label).unwrap();
    ui.attach(container, button).unwrap();
    ui.attach(container, text_input).unwrap();
    ui.attach(container, checkbox).unwrap();
    ui.attach(container, combo_box).unwrap();
    ui.attach(container, progress_bar).unwrap();

    ui.set_text(label, "All widget kinds are present").unwrap();
    ui.set_checked(checkbox, true).unwrap();
    ui.show(window).unwrap();

    println!("Built UI with {} widgets", ui.widget_count());
}
