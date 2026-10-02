use native_gui_rs::Ui;
use native_gui_rs::WidgetKind;

// B-309 implemented for examples
fn main() {
    let mut ui = Ui::new(native_gui_rs::backend::mock::MockBackend::default());
    let button = ui.create(WidgetKind::Button, Some("Click me")).unwrap();
    // B-309 done
}
