//! Headless walkthrough for the `Button` contract (ARTPROV-UI-005, B-586;
//! default features, CI-runnable).
//!
//! Mirrors `gui_widget_button.rs` on the Mock backend: the base tree, the
//! text update, and the icon path — `Ui::set_icon` records the stock-art
//! role on the shared spec and on the Mock backend for `Button` and
//! `FileChooserDialog`, swaps and clears it, and refuses other kinds with
//! the shared typed error. The Mock backend is the CI oracle; the native
//! lanes resolve the same roles through their own composition (GTK child
//! image, Win32 `BM_SETIMAGE` icon, Cocoa `NSButton.setImage:`).

use native_gui::backend::mock::MockBackend;
use native_gui::{GuiError, IconRole, Ui, WidgetKind};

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

    // 1. The same tree as the native example, plus its text update.
    let window = ui
        .create(WidgetKind::Window, Some("Button widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let button = ui
        .create(WidgetKind::Button, Some("Press"))
        .expect("button should be created");
    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, button)
        .expect("button should be attached to container");
    ui.set_text(button, "Pressed")
        .expect("button text should be updated");
    ui.show(window).expect("window should be shown");
    harness.check(
        ui.widget_count() == 3,
        "tree builds the window, container, and button",
    );
    harness.check(
        ui.widget(button).and_then(|spec| spec.text.as_deref()) == Some("Pressed"),
        "the text update is recorded",
    );

    // 2. A stock-art icon records the role on the shared spec and the backend.
    ui.set_icon(button, Some(IconRole::Save))
        .expect("save icon applies");
    harness.check(
        ui.widget(button).and_then(|spec| spec.icon) == Some(IconRole::Save),
        "set_icon records the role on the shared spec",
    );
    harness.check(
        ui.backend().created.get(&button).and_then(|spec| spec.icon) == Some(IconRole::Save),
        "the Mock backend records the same role",
    );

    // 3. FileChooserDialog buttons share the mapping and keep their label.
    let chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open File..."))
        .expect("chooser should be created");
    ui.set_icon(chooser, Some(IconRole::Open))
        .expect("chooser icon applies");
    harness.check(
        ui.widget(chooser).and_then(|spec| spec.icon) == Some(IconRole::Open),
        "file chooser buttons accept the role",
    );
    harness.check(
        ui.widget(chooser).and_then(|spec| spec.text.as_deref()) == Some("Open File..."),
        "the icon is additive: the label stays",
    );

    // 4. Swap and clear.
    ui.set_icon(button, Some(IconRole::Open))
        .expect("swap applies");
    harness.check(
        ui.widget(button).and_then(|spec| spec.icon) == Some(IconRole::Open),
        "a new role replaces the previous one",
    );
    ui.set_icon(button, None).expect("clear applies");
    harness.check(
        ui.widget(button).and_then(|spec| spec.icon).is_none(),
        "None clears the role",
    );

    // 5. Other kinds are refused with the shared operation name, and the
    //    refused call leaves their spec untouched.
    let label = ui
        .create(WidgetKind::Label, Some("status"))
        .expect("label should be created");
    let error = ui
        .set_icon(label, Some(IconRole::Save))
        .expect_err("labels refuse the icon");
    harness.check(
        error == GuiError::UnsupportedWidget("set_icon"),
        "non-button kinds report the typed set_icon error",
    );
    harness.check(
        ui.widget(label).and_then(|spec| spec.icon).is_none(),
        "the refused call leaves the spec untouched",
    );

    if harness.failures == 0 {
        println!("mock_widget_button PASS — {} scenarios", harness.scenarios);
    } else {
        println!(
            "mock_widget_button FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_natural_width_in_vertical_container() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Button widget example"))
            .expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        let button = ui
            .create(WidgetKind::Button, Some("Press"))
            .expect("button");

        ui.attach(window, container).expect("attach container");
        ui.attach(container, button).expect("attach button");
        ui.set_container_padding(container, 16).expect("padding");
        ui.set_flex_grow(container, 1.0).expect("grow");
        ui.set_layout_root(window).expect("root");
        ui.set_size(window, 360, 140).expect("size");
        ui.show(window).expect("show");

        let rect = ui.layout_rect(button).expect("button layout rect");
        assert!(
            rect.width < 150.0,
            "button width must be natural size, not stretched to container (got {})",
            rect.width
        );
        assert_eq!(rect.x, 16.0);
        assert_eq!(rect.y, 16.0);
    }
}
