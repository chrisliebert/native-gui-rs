use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{GuiError, Ui, WidgetId, WidgetKind};

#[test]
fn functional_builds_widget_tree() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("App")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let input = ui.create(WidgetKind::TextArea, Some("name\nmore")).unwrap();
    let checkbox = ui.create(WidgetKind::Checkbox, Some("I agree")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, input).unwrap();
    ui.attach(container, checkbox).unwrap();
    ui.set_checked(checkbox, true).unwrap();
    ui.show(window).unwrap();

    assert_eq!(ui.widget_count(), 4);
    assert_eq!(ui.widget(input).unwrap().parent, Some(container));
    assert_eq!(ui.widget(checkbox).unwrap().parent, Some(container));
    assert_eq!(ui.backend().shown, vec![window]);
}

#[test]
fn functional_invalid_widget_errors() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let err = ui.show(WidgetId(1234)).expect_err("show should fail");
    assert_eq!(err, GuiError::WidgetNotFound(1234));
}
