//! Headless walkthrough for the `ui!` and `menu!` declarative macros and the
//! `Signal` observable store (default features, CI-runnable).
//!
//! The macros expand to plain `Ui::create` / `Ui::attach` / `Ui::set_*` calls,
//! so the same assertions that would run against a native backend run here
//! against the Mock backend: tree shape, attribute mapping, bound ids, menu
//! structure, event round-trips, and store notifications.

use std::cell::RefCell;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::state::Signal;
use native_gui_rs::{Ui, UiEvent, WidgetKind};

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

    // 1. The macro builds and attaches the tree, binding ids to the caller.
    native_gui_rs::ui! { ui =>
        window window (size: (900, 600)): "Macro demo" => {
            label status (tooltip: "Current count"): "Counter: 0",
            button increment (enabled: true): "+1",
            container controls (direction: vertical): {
                checkbox enabled: "Enabled",
                progress_bar load (value: 40),
                any sep: [WidgetKind::Separator],
            },
        }
    }

    harness.check(
        ui.widget_count() == 7,
        "ui! macro created the window and six children",
    );
    harness.check(
        ui.widget(window).map(|spec| spec.kind) == Some(WidgetKind::Window)
            && ui.widget(window).and_then(|spec| spec.text.as_deref()) == Some("Macro demo"),
        "window is created with its title",
    );
    harness.check(
        ui.widget(status).and_then(|spec| spec.text.as_deref()) == Some("Counter: 0"),
        "leaf label keeps its literal text",
    );
    harness.check(
        ui.widget(controls).map(|spec| spec.kind) == Some(WidgetKind::Container),
        "container node is created",
    );
    harness.check(
        ui.widget(increment).and_then(|spec| spec.parent) == Some(window)
            && ui.widget(enabled).and_then(|spec| spec.parent) == Some(controls)
            && ui.widget(sep).and_then(|spec| spec.parent) == Some(controls),
        "children attach to the right parents (depth-first)",
    );
    harness.check(
        ui.widget(load).map(|spec| spec.kind) == Some(WidgetKind::ProgressBar),
        "textless shortcut maps to the right kind",
    );
    harness.check(
        ui.widget(sep).map(|spec| spec.kind) == Some(WidgetKind::Separator),
        "any-kinds escape hatch maps to the requested kind",
    );
    harness.check(
        ui.widget(window).and_then(|spec| spec.size) == Some((900, 600))
            && ui.widget(status).and_then(|spec| spec.tooltip.as_deref()) == Some("Current count"),
        "attribute groups map onto WidgetSpec (size, tooltip)",
    );
    harness.check(
        ui.widget(increment).and_then(|spec| spec.enabled) == Some(true)
            && ui.widget(load).and_then(|spec| spec.value) == Some(40)
            && ui
                .widget(controls)
                .and_then(|spec| spec.container_direction)
                == Some(native_gui_rs::ContainerDirection::Vertical),
        "attribute groups map onto WidgetSpec (enabled, value, direction)",
    );

    // 2. Bound ids drive the ordinary event loop.
    let mut counter = 0;
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: increment,
    });
    let dispatched = ui
        .dispatch_events(|event| {
            if let UiEvent::Clicked { widget_id } = event {
                if widget_id == increment {
                    counter += 1;
                }
            }
        })
        .expect("dispatch should succeed");
    harness.check(
        dispatched == 1 && counter == 1,
        "macro-bound button id round-trips through the event loop",
    );

    ui.set_text(status, &format!("Counter: {counter}"))
        .expect("update label");
    harness.check(
        ui.widget(status).and_then(|spec| spec.text.as_deref()) == Some("Counter: 1"),
        "handler can update macro-built widgets by id",
    );

    // 3. The observable store notifies subscribers on change only.
    let clicks = Signal::new(0i32);
    let seen = std::rc::Rc::new(RefCell::new(Vec::new()));
    let seen_reader = std::rc::Rc::clone(&seen);
    clicks.subscribe(move |value| seen.borrow_mut().push(*value));

    clicks.update(|value| *value += 1);
    clicks.update(|value| *value += 1);
    clicks.update(|_value| {}); // no change -> no notification
    clicks.set(clicks.get()); // same value -> no notification
    clicks.set(7);

    harness.check(clicks.get() == 7, "Signal reads back the latest value");
    harness.check(
        seen_reader.borrow().as_slice() == [1, 2, 7],
        "Signal notifies once per real change",
    );

    // 4. Store changes and widget updates compose: sync on notification.
    let rendered = std::rc::Rc::new(RefCell::new(String::new()));
    let rendered_reader = std::rc::Rc::clone(&rendered);
    clicks.subscribe(move |value| {
        rendered.borrow_mut().clear();
        rendered.borrow_mut().push_str(&format!("Counter: {value}"));
    });
    clicks.set(8);
    ui.set_text(status, &rendered_reader.borrow())
        .expect("sync label");
    harness.check(
        ui.widget(status).and_then(|spec| spec.text.as_deref()) == Some("Counter: 8"),
        "store notification drives the widget sync",
    );
    harness.check(
        seen_reader.borrow().as_slice() == [1, 2, 7, 8],
        "all subscribers observe the same change stream",
    );

    // 5. menu! builds and attaches a menu bar whose ids drive the event loop.
    native_gui_rs::menu! { ui => window:
        file "File" {
            save "Save" @ "Ctrl+S",
            quit "Quit" @ "Ctrl+Q",
        },
        view "View" {
            refresh "Refresh",
        },
    }
    harness.check(
        ui.backend().menus.get(&file).map(Vec::len) == Some(2)
            && ui.backend().menus.get(&view).map(Vec::len) == Some(1),
        "menu! creates two submenus with their items",
    );
    harness.check(
        ui.backend().menu_shortcuts.get(&save).map(String::as_str) == Some("Ctrl+S")
            && !ui.backend().menu_shortcuts.contains_key(&refresh),
        "menu! registers shortcuts only for @-annotated items",
    );
    ui.backend_mut().push_event(UiEvent::MenuItemSelected {
        menu_id: file,
        item_id: quit,
    });
    let mut menu_seen = false;
    let dispatched = ui
        .dispatch_events(|event| {
            if let UiEvent::MenuItemSelected { item_id, .. } = event {
                menu_seen = item_id == quit;
            }
        })
        .expect("dispatch should succeed");
    harness.check(
        dispatched == 1 && menu_seen,
        "menu! item id round-trips through MenuItemSelected",
    );

    println!();
    if harness.failures == 0 {
        println!("mock_ui_macro PASS — {} scenarios", harness.scenarios);
    } else {
        println!(
            "mock_ui_macro FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
