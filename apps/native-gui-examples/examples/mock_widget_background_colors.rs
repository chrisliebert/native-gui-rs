//! Headless walkthrough for per-widget background colors (default features,
//! CI-runnable).
//!
//! Mirrors `gui_widget_background_colors.rs` through the Mock backend: the
//! eight-widget tree applies one distinct color per control, the shared spec
//! and the backend record agree, later calls replace earlier ones, and an
//! unknown id reports a typed error.

use native_gui::backend::mock::MockBackend;
use native_gui::{Color, ContainerDirection, GuiError, Ui, WidgetId, WidgetKind};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());

    // 1. Build the same tree as the native example.
    let window = ui
        .create(WidgetKind::Window, Some("Widget background colors"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction");
    let label = ui.create(WidgetKind::Label, Some("Label")).expect("label");
    let button = ui
        .create(WidgetKind::Button, Some("Button"))
        .expect("button");
    let text_area = ui
        .create(WidgetKind::TextArea, Some("Text area\nmultiline"))
        .expect("text area");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Checkbox"))
        .expect("checkbox");
    let combo_box = ui
        .create(WidgetKind::ComboBox, Some("Red|Green|Blue"))
        .expect("combo box");
    let progress_bar = ui
        .create(WidgetKind::ProgressBar, Some("65"))
        .expect("progress bar");

    ui.attach(window, container).expect("attach container");
    for control in [label, button, text_area, checkbox, combo_box, progress_bar] {
        ui.attach(container, control).expect("attach control");
    }
    harness.check(
        ui.widget_count() == 8,
        "tree builds one window, one container, and six controls",
    );
    harness.check(
        ui.widget(container)
            .and_then(|spec| spec.container_direction)
            == Some(ContainerDirection::Vertical),
        "container direction is vertical",
    );

    // 2. Every widget accepts the palette from the native example.
    let palette = [
        (window, Color::rgb(28, 30, 36)),
        (container, Color::rgb(40, 44, 52)),
        (label, Color::rgb(54, 78, 111)),
        (button, Color::rgb(60, 122, 91)),
        (text_area, Color::rgb(92, 72, 145)),
        (checkbox, Color::rgb(140, 88, 58)),
        (combo_box, Color::rgb(99, 109, 125)),
        (progress_bar, Color::rgb(152, 97, 126)),
    ];
    let applied = palette
        .iter()
        .all(|(id, color)| ui.set_background_color(*id, *color).is_ok());
    harness.check(applied, "all eight widgets accept a background color");

    let spec_matches = palette
        .iter()
        .all(|(id, color)| ui.widget(*id).and_then(|spec| spec.background_color) == Some(*color));
    harness.check(spec_matches, "the shared specs record each color");

    let backend_matches = palette.iter().all(|(id, color)| {
        ui.backend()
            .created
            .get(id)
            .and_then(|spec| spec.background_color)
            == Some(*color)
    });
    harness.check(backend_matches, "the backend received the same palette");

    // 3. The newest color wins.
    let recolor = Color::rgb(200, 210, 220);
    ui.set_background_color(label, recolor)
        .expect("recolor label");
    let spec_recolored = ui.widget(label).and_then(|spec| spec.background_color) == Some(recolor);
    let backend_recolored = ui
        .backend()
        .created
        .get(&label)
        .and_then(|spec| spec.background_color)
        == Some(recolor);
    harness.check(
        spec_recolored && backend_recolored,
        "re-coloring a widget replaces the previous value on both sides",
    );

    // 4. Unknown ids report a typed error.
    harness.check(
        matches!(
            ui.set_background_color(WidgetId(9_999), Color::rgb(1, 2, 3)),
            Err(GuiError::WidgetNotFound(9_999))
        ),
        "an unknown widget id reports WidgetNotFound",
    );

    // 5. Show the window like the native example does.
    ui.show(window).expect("show window");
    harness.check(
        ui.backend().shown == vec![window],
        "show() surfaces the window on the backend",
    );

    if harness.failures == 0 {
        println!(
            "mock_widget_background_colors PASS — {} scenarios, {} colors applied",
            harness.scenarios,
            palette.len()
        );
    } else {
        println!(
            "mock_widget_background_colors FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_background_colors_vertical_direction() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Widget background colors"))
            .expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        ui.set_container_direction(container, ContainerDirection::Vertical)
            .expect("container direction");
        ui.attach(window, container).expect("attach container");

        assert_eq!(
            ui.widget(container)
                .and_then(|spec| spec.container_direction),
            Some(ContainerDirection::Vertical),
            "container direction must be vertical"
        );
    }
}
