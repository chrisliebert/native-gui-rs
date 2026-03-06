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

#[test]
fn functional_all_tier_widgets_create_and_update() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("All tiers")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();

    let radio = ui.create(WidgetKind::RadioButton, Some("Option A")).unwrap();
    let slider = ui.create(WidgetKind::Slider, None).unwrap();
    let spin = ui.create(WidgetKind::SpinBox, None).unwrap();
    let separator = ui.create(WidgetKind::Separator, None).unwrap();
    let group_box = ui.create(WidgetKind::GroupBox, Some("Group" )).unwrap();
    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    let image = ui.create(WidgetKind::Image, None).unwrap();
    let date_picker = ui.create(WidgetKind::DatePicker, None).unwrap();
    let link = ui.create(WidgetKind::LinkLabel, Some("Docs" )).unwrap();
    let list_view = ui.create(WidgetKind::ListView, None).unwrap();
    let tree_view = ui.create(WidgetKind::TreeView, Some("Root" )).unwrap();
    let split_pane = ui.create(WidgetKind::SplitPane, None).unwrap();

    for widget in [
        radio,
        slider,
        spin,
        separator,
        group_box,
        tabs,
        image,
        date_picker,
        link,
        list_view,
        tree_view,
        split_pane,
    ] {
        ui.attach(root, widget).unwrap();
    }

    ui.set_checked(radio, true).unwrap();
    ui.set_range(slider, 0, 100).unwrap();
    ui.set_step(slider, 5).unwrap();
    ui.set_value(slider, 25).unwrap();
    ui.set_range(spin, 1, 10).unwrap();
    ui.set_step(spin, 1).unwrap();
    ui.set_value(spin, 4).unwrap();
    ui.set_selected_index(tabs, 0).unwrap();
    ui.set_image_source(image, "./assets/icon.png").unwrap();
    ui.set_date_value(date_picker, "2026-03-06").unwrap();
    ui.set_link_url(link, "https://example.com").unwrap();
    ui.set_data_list_items(list_view, &["One".to_owned(), "Two".to_owned()]).unwrap();

    ui.show(window).unwrap();
    assert_eq!(ui.widget_count(), 14);
}
