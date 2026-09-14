//! Headless walkthrough for container stacking directions (default features,
//! CI-runnable).
//!
//! Mirrors `gui_widget_container_directions.rs` through the Mock backend:
//! fresh containers default to vertical stacking, explicit directions land on
//! the shared spec and the backend record, nested groups keep their own
//! directions, and non-container widgets report a typed error.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{ContainerDirection, GuiError, Ui, WidgetKind};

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

fn direction(ui: &Ui<MockBackend>, id: native_gui_rs::WidgetId) -> Option<ContainerDirection> {
    ui.widget(id).and_then(|spec| spec.container_direction)
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());

    // 1. Build the same tree as the native example.
    let window = ui
        .create(WidgetKind::Window, Some("Container directions example"))
        .expect("window");
    let root = ui.create(WidgetKind::Container, None).expect("root");
    let vertical = ui.create(WidgetKind::Container, None).expect("vertical");
    let horizontal = ui.create(WidgetKind::Container, None).expect("horizontal");
    let v_title = ui
        .create(WidgetKind::Label, Some("Vertical"))
        .expect("vertical title");
    let v_one = ui
        .create(WidgetKind::Button, Some("One"))
        .expect("vertical button one");
    let v_two = ui
        .create(WidgetKind::Button, Some("Two"))
        .expect("vertical button two");
    let h_title = ui
        .create(WidgetKind::Label, Some("Horizontal"))
        .expect("horizontal title");
    let h_one = ui
        .create(WidgetKind::Button, Some("One"))
        .expect("horizontal button one");
    let h_two = ui
        .create(WidgetKind::Button, Some("Two"))
        .expect("horizontal button two");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, vertical).expect("attach vertical");
    ui.attach(root, horizontal).expect("attach horizontal");
    for child in [v_title, v_one, v_two] {
        ui.attach(vertical, child).expect("attach vertical child");
    }
    for child in [h_title, h_one, h_two] {
        ui.attach(horizontal, child)
            .expect("attach horizontal child");
    }
    harness.check(
        ui.widget_count() == 10,
        "tree builds two labelled groups of three controls",
    );

    // 2. Fresh containers default to vertical stacking.
    harness.check(
        direction(&ui, root) == Some(ContainerDirection::Vertical)
            && direction(&ui, vertical) == Some(ContainerDirection::Vertical),
        "fresh containers default to vertical stacking",
    );

    // 3. Explicit directions land on the shared specs.
    ui.set_container_direction(root, ContainerDirection::Horizontal)
        .expect("root horizontal");
    ui.set_container_direction(vertical, ContainerDirection::Vertical)
        .expect("vertical direction");
    ui.set_container_direction(horizontal, ContainerDirection::Horizontal)
        .expect("horizontal direction");
    harness.check(
        direction(&ui, root) == Some(ContainerDirection::Horizontal)
            && direction(&ui, vertical) == Some(ContainerDirection::Vertical)
            && direction(&ui, horizontal) == Some(ContainerDirection::Horizontal),
        "nested groups keep independent stacking directions",
    );

    // 4. The backend record agrees with the shared specs.
    let backend = ui.backend();
    harness.check(
        backend
            .created
            .get(&root)
            .and_then(|spec| spec.container_direction)
            == Some(ContainerDirection::Horizontal)
            && backend
                .created
                .get(&vertical)
                .and_then(|spec| spec.container_direction)
                == Some(ContainerDirection::Vertical),
        "the backend records the same directions",
    );

    // 5. Non-container widgets report a typed error.
    harness.check(
        matches!(
            ui.set_container_direction(v_one, ContainerDirection::Horizontal),
            Err(GuiError::UnsupportedWidget("set_container_direction"))
        ),
        "a button rejects set_container_direction with UnsupportedWidget",
    );

    // 6. Show the window like the native example does.
    ui.show(window).expect("show window");
    harness.check(
        ui.backend().shown == vec![window],
        "show() surfaces the window on the backend",
    );

    if harness.failures == 0 {
        println!(
            "mock_widget_container_directions PASS — {} scenarios, {} containers",
            harness.scenarios, 3
        );
    } else {
        println!(
            "mock_widget_container_directions FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
