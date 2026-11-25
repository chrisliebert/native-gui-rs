use native_gui::backend::mock::MockBackend;
use native_gui::{
    Color, ColorDialogData, ContainerDirection, LoopFlow, Rgba, ThemeOverride, Ui, UiEvent,
    WidgetKind,
};

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("ColorDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction");
    ui.set_container_gap(container, 12).expect("container gap");
    ui.set_container_padding(container, 16)
        .expect("container padding");

    let color_dialog = ui
        .create(WidgetKind::ColorDialog, Some("Choose a color..."))
        .expect("color dialog should be created");

    let preview_row = ui
        .create(WidgetKind::Container, None)
        .expect("preview container should be created");
    ui.set_container_direction(preview_row, ContainerDirection::Horizontal)
        .expect("preview direction");
    ui.set_container_gap(preview_row, 12).expect("preview gap");

    let initial_color = Color::rgb(65, 105, 225);
    let color_swatch = ui
        .create(WidgetKind::Button, Some(""))
        .expect("color swatch should be created");
    ui.set_size(color_swatch, 48, 28).expect("swatch size");
    ui.set_min_size(color_swatch, 48, 28)
        .expect("swatch min size");
    ui.set_background_color(color_swatch, initial_color)
        .expect("swatch color");

    let status = ui
        .create(WidgetKind::Label, Some("Selected color: #4169E1"))
        .expect("status label should be created");
    ui.set_theme_override(status, ThemeOverride::Foreground(initial_color))
        .expect("status color");

    ui.set_color_dialog_data(color_dialog, ColorDialogData::new(Rgba::rgb(65, 105, 225)))
        .expect("color dialog preferences should be set");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, color_dialog)
        .expect("attach color dialog button");
    ui.attach(preview_row, color_swatch).expect("attach swatch");
    ui.attach(preview_row, status).expect("attach status label");
    ui.attach(container, preview_row)
        .expect("attach preview row");
    ui.show(window).expect("show window");

    let chosen = Rgba::rgb(34, 139, 34);
    ui.backend_mut()
        .inject_color_dialog_result(color_dialog, Some(chosen));
    ui.activate(color_dialog)
        .expect("Mock color dialog should activate");
    ui.dispatch_events_with(|ui, event| {
        match event {
            UiEvent::ColorSelected {
                widget_id,
                color: Some(color),
            } if widget_id == color_dialog => {
                let selected_color = Color::rgb(color.r, color.g, color.b);
                ui.set_text(
                    status,
                    &format!(
                        "Selected color: #{:02X}{:02X}{:02X}",
                        color.r, color.g, color.b
                    ),
                )?;
                ui.clear_theme_overrides(status)?;
                ui.set_theme_override(status, ThemeOverride::Foreground(selected_color))?;
                ui.set_background_color(color_swatch, selected_color)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == color_swatch => {
                ui.activate(color_dialog)?;
            }
            _ => {}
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
        ui.theme_overrides(status),
        &[ThemeOverride::Foreground(Color::rgb(34, 139, 34))],
        "accepted color should update the label foreground color"
    );
    assert_eq!(
        ui.widget(color_swatch)
            .and_then(|spec| spec.background_color),
        Some(Color::rgb(34, 139, 34)),
        "accepted color should update the swatch background"
    );
    assert_eq!(
        ui.widget(color_dialog)
            .and_then(|spec| spec.color_dialog_data.as_ref())
            .map(|data| data.initial),
        Some(chosen),
        "accepted color should be remembered"
    );
    println!("mock_widget_color_dialog PASS — accepted color updates the label and swatch");
}
