//! Headless walkthrough for scrollable containers (default features,
//! CI-runnable).
//!
//! Mirrors `gui_widget_container_scroll.rs` through the Mock backend: the
//! oversized text entry exaggerates both scroll axes on its 640x360 parent,
//! the shared spec and backend record track scroll-policy updates, and the
//! container-kind guard rejects non-containers.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{ContainerDirection, GuiError, Ui, WidgetId, WidgetKind};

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

fn scroll_policy(ui: &Ui<MockBackend>, id: WidgetId) -> Option<(bool, bool)> {
    ui.widget(id).map(|spec| {
        (
            spec.container_scroll_vertical,
            spec.container_scroll_horizontal,
        )
    })
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());

    // 1. Build the same tree as the native example.
    let window = ui
        .create(WidgetKind::Window, Some("Container scroll example"))
        .expect("window");
    ui.set_size(window, 700, 480).expect("window size");

    let root = ui.create(WidgetKind::Container, None).expect("root");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");

    let title = ui
        .create(
            WidgetKind::Label,
            Some("Scrollable container with large text entry"),
        )
        .expect("title");

    let scrollable = ui.create(WidgetKind::Container, None).expect("scrollable");
    ui.set_container_direction(scrollable, ContainerDirection::Vertical)
        .expect("scrollable direction");
    ui.set_size(scrollable, 640, 360).expect("scrollable size");
    ui.set_container_scroll(scrollable, true, true)
        .expect("enable both scroll directions");

    let large_entry = ui
        .create(
            WidgetKind::TextArea,
            Some("This oversized text area demonstrates vertical and horizontal scrolling inside the container.\n\nLine 2: more content\nLine 3: even more content\nLine 4: keep scrolling..."),
        )
        .expect("large entry");
    ui.set_size(large_entry, 1200, 900)
        .expect("large entry size");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, title).expect("attach title");
    ui.attach(root, scrollable).expect("attach scrollable");
    ui.attach(scrollable, large_entry)
        .expect("attach large entry");
    harness.check(
        ui.widget_count() == 5,
        "tree builds window, root, title, scrollable container, and oversized entry",
    );
    harness.check(
        ui.widget(window).and_then(|spec| spec.size) == Some((700, 480)),
        "window keeps the 700x480 default size from the native example",
    );

    // 2. The scroll policy lands on the shared spec and the backend record.
    harness.check(
        scroll_policy(&ui, scrollable) == Some((true, true)),
        "both scroll axes are enabled on the shared spec",
    );
    harness.check(
        ui.backend().created.get(&scrollable).map(|spec| {
            (
                spec.container_scroll_vertical,
                spec.container_scroll_horizontal,
            )
        }) == Some((true, true)),
        "the backend records the scroll policy",
    );

    // 3. The oversized entry overflows its parent on both axes.
    let entry_size = ui.widget(large_entry).and_then(|spec| spec.size);
    let container_size = ui.widget(scrollable).and_then(|spec| spec.size);
    harness.check(
        matches!((entry_size, container_size), (Some(ew), Some(cw)) if ew.0 > cw.0 && ew.1 > cw.1),
        "the 1200x900 entry overflows the 640x360 container in both axes",
    );

    // 4. Updating the policy replaces the previous flags everywhere.
    ui.set_container_scroll(scrollable, true, false)
        .expect("vertical only");
    let spec_updated = scroll_policy(&ui, scrollable) == Some((true, false));
    let backend_updated = ui.backend().created.get(&scrollable).map(|spec| {
        (
            spec.container_scroll_vertical,
            spec.container_scroll_horizontal,
        )
    }) == Some((true, false));
    harness.check(
        spec_updated && backend_updated,
        "disabling horizontal scrolling updates spec and backend",
    );

    // 5. Non-container widgets report a typed error.
    harness.check(
        matches!(
            ui.set_container_scroll(large_entry, true, true),
            Err(GuiError::UnsupportedWidget("set_container_scroll"))
        ),
        "a text area rejects set_container_scroll with UnsupportedWidget",
    );

    // 6. Show the window like the native example does.
    ui.show(window).expect("show window");
    harness.check(
        ui.backend().shown == vec![window],
        "show() surfaces the window on the backend",
    );

    if harness.failures == 0 {
        println!(
            "mock_widget_container_scroll PASS — {} scenarios, overflow {}x{} into {}x{}",
            harness.scenarios, 1200, 900, 640, 360
        );
    } else {
        println!(
            "mock_widget_container_scroll FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
