//! Headless PropertyGrid walkthrough on the Mock backend: builds the
//! inspector, simulates user edits, and checks the events the grid reports.

#[path = "common/property_grid_demo.rs"]
mod property_grid_demo;

use native_gui::backend::mock::MockBackend;
use native_gui::{ProjectionMode, PropertyValue, Ui, UiEvent, WidgetKind};

fn drain(ui: &mut Ui<MockBackend>) -> Vec<UiEvent> {
    std::iter::from_fn(|| ui.poll_event().expect("poll")).collect()
}

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("PropertyGrid widget example"))
        .expect("window");
    let (model, ids) = property_grid_demo::inspector_model();
    let grid = ui.create_property_grid(model).expect("property grid");
    ui.attach(window, grid).expect("attach grid");
    ui.show(window).expect("show");

    // The user unchecks "Visible".
    let visible = ui
        .property_grid_editor(grid, ids.visible)
        .expect("grid")
        .expect("visible editor");
    ui.backend_mut().push_event(UiEvent::Toggled {
        widget_id: visible,
        checked: false,
    });
    let changed = drain(&mut ui).into_iter().any(|event| {
        matches!(event, UiEvent::PropertyChanged { property, value: PropertyValue::Bool(false), .. } if property == ids.visible)
    });
    assert!(changed, "unchecking Visible reports PropertyChanged");

    // Typing a word into "Width" is rejected and the editor is restored.
    let width = ui
        .property_grid_editor(grid, ids.width)
        .expect("grid")
        .expect("width editor");
    ui.backend_mut().push_event(UiEvent::TextSubmitted {
        widget_id: width,
        text: "wide".into(),
    });
    let rejected = drain(&mut ui)
        .into_iter()
        .any(|event| matches!(event, UiEvent::PropertyEditRejected { property, .. } if property == ids.width));
    assert!(rejected, "non-numeric width is rejected");
    assert_eq!(ui.text(width).expect("text"), "120");

    // The application can switch to the flat view at any time.
    ui.set_property_grid_projection(grid, ProjectionMode::CategoryFree)
        .expect("flat view");

    let model = ui.property_grid_model(grid).expect("model");
    println!(
        "PropertyGrid example: {} properties, {} modified, {} widgets",
        model.len(),
        model.modified_count(),
        ui.widget_count()
    );
}
