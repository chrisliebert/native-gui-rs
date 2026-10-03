use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{ColorDialogData, LoopFlow, Rgba, Ui, UiEvent, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("ColorDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let color_dialog = ui
        .create(WidgetKind::ColorDialog, Some("Choose a color..."))
        .expect("color dialog should be created");
    let status = ui
        .create(WidgetKind::Label, Some("Selected color: #4169E1"))
        .expect("status label should be created");

    ui.set_color_dialog_data(color_dialog, ColorDialogData::new(Rgba::rgb(65, 105, 225)))
        .expect("color dialog preferences should be set");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, color_dialog)
        .expect("attach color dialog button");
    ui.attach(container, status).expect("attach status label");
    ui.show(window).expect("show window");

    let chosen = Rgba::rgb(34, 139, 34);
    ui.backend_mut()
        .inject_color_dialog_result(color_dialog, Some(chosen));
    ui.activate(color_dialog)
        .expect("Mock color dialog should activate");
    ui.dispatch_events_with(|ui, event| {
        if let UiEvent::ColorSelected {
            widget_id,
            color: Some(color),
        } = event
        {
            if widget_id == color_dialog {
                ui.set_text(
                    status,
                    &format!(
                        "Selected color: #{:02X}{:02X}{:02X}",
                        color.r, color.g, color.b
                    ),
                )?;
            }
        }
        Ok(LoopFlow::Continue)
    })
    .expect("events should dispatch");

    let expected = "Selected color: #228B22";
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.text.as_deref()),
        Some(expected),
        "accepted color should update the label"
    );
    assert_eq!(
        ui.widget(color_dialog)
            .and_then(|spec| spec.color_dialog_data.as_ref())
            .map(|data| data.initial),
        Some(chosen),
        "accepted color should be remembered"
    );
    println!("mock_widget_color_dialog PASS — accepted color updates the label");
}
