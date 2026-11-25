use native_gui::backend::mock::MockBackend;
use native_gui::{AlertLevel, ContainerDirection, Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("AlertDialog widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("vertical direction");
    let alert = ui
        .create(WidgetKind::AlertDialog, Some("Operation failed"))
        .expect("alert dialog should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, alert)
        .expect("alert should be attached to container");
    ui.set_alert_level(alert, AlertLevel::Error)
        .expect("alert level should be updated");
    ui.show(window).expect("window should be shown");

    assert_eq!(
        ui.widget(container)
            .and_then(|spec| spec.container_direction),
        Some(ContainerDirection::Vertical),
        "container direction should be vertical"
    );
    assert_eq!(ui.widget_count(), 3);
    println!("AlertDialog example created {} widgets", ui.widget_count());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alert_dialog_vertical_container() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("AlertDialog widget example"))
            .expect("window should be created");
        let container = ui
            .create(WidgetKind::Container, None)
            .expect("container should be created");
        ui.set_container_direction(container, ContainerDirection::Vertical)
            .expect("vertical direction");

        let info_alert = ui
            .create(WidgetKind::AlertDialog, Some("This is an info message"))
            .expect("info alert should be created");
        let warning_alert = ui
            .create(WidgetKind::AlertDialog, Some("This is a warning message"))
            .expect("warning alert should be created");
        let error_alert = ui
            .create(WidgetKind::AlertDialog, Some("This is an error message"))
            .expect("error alert should be created");

        ui.set_alert_level(info_alert, AlertLevel::Info)
            .expect("set info alert level");
        ui.set_alert_level(warning_alert, AlertLevel::Warning)
            .expect("set warning alert level");
        ui.set_alert_level(error_alert, AlertLevel::Error)
            .expect("set error alert level");

        ui.attach(window, container).expect("attach container");
        ui.attach(container, info_alert).expect("attach info alert");
        ui.attach(container, warning_alert)
            .expect("attach warning alert");
        ui.attach(container, error_alert)
            .expect("attach error alert");

        assert_eq!(
            ui.widget(container)
                .and_then(|spec| spec.container_direction),
            Some(ContainerDirection::Vertical),
            "root container direction must be explicitly vertical"
        );
        assert_eq!(ui.widget_count(), 5);
    }
}
