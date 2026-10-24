use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("MultiSelect widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let multi_select = ui
        .create(
            WidgetKind::MultiSelect,
            Some("Option A|Option B|Option C|Option D"),
        )
        .expect("multi select should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, multi_select)
        .expect("multi select should be attached to container");
    ui.set_selected_indices(multi_select, &[0, 2])
        .expect("set selected indices");
    ui.show(window).expect("window should be shown");

    let spec = ui.widget(multi_select).expect("widget spec");
    assert_eq!(spec.selected_indices, vec![0, 2]);

    println!(
        "MultiSelect example created {} widgets, selected: {:?}",
        ui.widget_count(),
        spec.selected_indices
    );
}

