use native_gui::backend::mock::MockBackend;
use native_gui::{FontDescriptor, FontDialogData, FontEffects, LoopFlow, Ui, UiEvent, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("FontDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let font_dialog = ui
        .create(WidgetKind::FontDialog, Some("Choose a font..."))
        .expect("font dialog should be created");
    let status = ui
        .create(WidgetKind::Label, Some("Selected font: Helvetica 16 pt"))
        .expect("status label should be created");

    let initial_font = FontDescriptor::new("Helvetica", 16.0);
    ui.set_font(status, Some(&initial_font))
        .expect("initial status font should be set");

    let mut data = FontDialogData::new(initial_font);
    data.max_size_pt = Some(24.0);
    ui.set_font_dialog_data(font_dialog, data)
        .expect("font dialog preferences should be set");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, font_dialog)
        .expect("attach font dialog button");
    ui.attach(container, status).expect("attach status label");
    ui.show(window).expect("window should be shown");

    ui.backend_mut().inject_font_dialog_result(
        font_dialog,
        Some((
            FontDescriptor::new("Avenir Next", 36.0),
            FontEffects::default(),
        )),
    );
    ui.activate(font_dialog)
        .expect("Mock font dialog should activate");
    ui.dispatch_events_with(|ui, event| {
        if let UiEvent::FontSelected {
            widget_id,
            selection: Some((descriptor, _effects)),
        } = event
        {
            if widget_id == font_dialog {
                ui.set_font(status, Some(&descriptor))?;
                ui.set_text(
                    status,
                    &format!(
                        "Selected font: {} {:.0} pt",
                        descriptor.family, descriptor.size_pt
                    ),
                )?;
            }
        }
        Ok(LoopFlow::Continue)
    })
    .expect("events should dispatch");

    let expected = "Selected font: Avenir Next 24 pt";
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.text.as_deref()),
        Some(expected),
        "selected font should update the label with the shared size clamp"
    );
    assert_eq!(
        ui.widget(font_dialog)
            .and_then(|spec| spec.font_dialog_data.as_ref())
            .map(|data| data.initial.size_pt),
        Some(24.0),
        "accepted font size should be remembered within the configured range"
    );
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.font.clone()),
        Some(FontDescriptor::new("Avenir Next", 24.0)),
        "status label spec should record the selected font"
    );
    println!("mock_widget_font_dialog PASS — accepted font updates the label");
}
