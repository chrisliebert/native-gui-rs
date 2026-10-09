//! Headless walkthrough for the tab-order model (default features, CI-runnable).
//!
//! Drives `examples/common/taborder_core.rs` through the CAP-002 traversal
//! contract: creation-order candidates, disabled-widget and disabled-subtree
//! skipping, focusable overrides, wrap-around, focus events, rendering, and
//! focus removal — the scenarios `gui_taborder` exposes interactively.

#[path = "common/taborder_core.rs"]
mod taborder_core;

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetId};
use taborder_core::TabOrderDemo;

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

/// Dispatches every queued event like the native loop does, keeping the demo
/// log and `Ui`'s focus record in sync.
fn drain(ui: &mut Ui<MockBackend>, demo: &mut TabOrderDemo) -> usize {
    ui.dispatch_events(|event| demo.on_event(&event))
        .expect("event dispatch should succeed")
}

fn label_text(ui: &Ui<MockBackend>, widget_id: WidgetId) -> Option<String> {
    ui.widget(widget_id).and_then(|spec| spec.text.clone())
}

fn log_items(ui: &Ui<MockBackend>, widget_id: WidgetId) -> Vec<String> {
    ui.widget(widget_id)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default()
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());
    let mut demo = TabOrderDemo::build(&mut ui).expect("tab-order demo should build");
    let widgets = demo.widgets;

    // 1. The traversal order is the form's focusable, enabled widgets in
    //    creation order — nothing else.
    let order = ui.focus_order();
    harness.check(
        order == demo.focus_candidates(),
        "focus order lists the five candidates in creation order",
    );

    // 2. Focusability resolution: kind defaults plus explicit overrides.
    harness.check(
        ui.is_focusable(widgets.notes_label) == Some(false),
        "labels are not focusable by kind",
    );
    harness.check(
        ui.is_focusable(widgets.delete_button) == Some(false),
        "the delete button carries a set_focusable(false) override",
    );
    harness.check(
        ui.is_focusable(widgets.legacy_check) == Some(true),
        "the disabled checkbox is still focusable by kind",
    );
    harness.check(
        !order.contains(&widgets.legacy_check),
        "disabled widgets are skipped by the traversal",
    );
    harness.check(
        !order.contains(&widgets.next_button) && !order.contains(&widgets.prev_button),
        "the demo's own buttons stay out of the order they demonstrate",
    );

    // 3. Forward traversal visits the candidates in order, then wraps.
    let expected: Vec<WidgetId> = demo.focus_candidates();
    let mut walked = Vec::new();
    for _ in 0..expected.len() {
        walked.push(
            demo.step(&mut ui, false)
                .expect("focus next should succeed"),
        );
    }
    harness.check(
        walked == expected.iter().map(|id| Some(*id)).collect::<Vec<_>>(),
        "forward traversal visits the candidates in creation order",
    );
    harness.check(
        demo.step(&mut ui, false)
            .expect("focus next should succeed")
            == Some(expected[0]),
        "forward traversal wraps back to the first candidate",
    );

    // 4. Backward traversal wraps to the last candidate.
    harness.check(
        demo.step(&mut ui, true)
            .expect("focus previous should succeed")
            == Some(*expected.last().expect("candidates are not empty")),
        "backward traversal wraps to the last candidate",
    );

    // 5. Focus events reach the demo and the Ui record in the same drain.
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.focused == ui.focused(),
        "the demo focus mirrors Ui's focus record after dispatch",
    );
    harness.check(
        demo.log.last().is_some_and(|line| line == "Focus → Save"),
        "focus gains are logged with the friendly widget name",
    );
    harness.check(
        demo.log.iter().any(|line| line.starts_with("Blur ←")),
        "focus loss is reported before the next gain",
    );

    // 6. A disabled widget is stepped over, not focused.
    ui.focus(widgets.newsletter)
        .expect("focusing the newsletter should succeed");
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.step(&mut ui, false)
            .expect("focus next should succeed")
            == Some(widgets.plan_list),
        "traversal skips the disabled checkbox and lands on the plan list",
    );

    // 7. Re-enabling the widget returns it to its creation-order slot.
    ui.set_enabled(widgets.legacy_check, true)
        .expect("enabling the checkbox should succeed");
    harness.check(
        ui.focus_order()
            == vec![
                widgets.name_input,
                widgets.email_input,
                widgets.newsletter,
                widgets.legacy_check,
                widgets.plan_list,
                widgets.save_button,
            ],
        "a re-enabled widget rejoins the order in its creation slot",
    );
    ui.set_enabled(widgets.legacy_check, false)
        .expect("disabling the checkbox should succeed");

    // 8. A focusable override adds a widget in place, without reordering the rest.
    ui.set_focusable(widgets.delete_button, true)
        .expect("focusable override should succeed");
    harness.check(
        ui.focus_order()
            == vec![
                widgets.name_input,
                widgets.email_input,
                widgets.newsletter,
                widgets.plan_list,
                widgets.delete_button,
                widgets.save_button,
            ],
        "a focusable override inserts the widget at its creation position",
    );
    ui.set_focusable(widgets.delete_button, false)
        .expect("focusable override should succeed");

    // 9. Disabling an ancestor removes its whole subtree from the traversal.
    ui.set_enabled(widgets.root, false)
        .expect("disabling the form root should succeed");
    harness.check(
        ui.focus_order().is_empty(),
        "a disabled ancestor removes the whole subtree from the order",
    );
    harness.check(
        ui.focus_next()
            .expect("focus next should succeed")
            .is_none(),
        "traversal reports None when nothing is focusable",
    );
    harness.check(
        ui.focused().is_none(),
        "no focus is recorded when nothing is focusable",
    );
    ui.set_enabled(widgets.root, true)
        .expect("re-enabling the form root should succeed");
    harness.check(
        ui.focus_order().len() == 5,
        "re-enabling the ancestor restores the full order",
    );

    // 10. Rendering pushes the status, order, and log into the widgets.
    ui.focus(widgets.email_input)
        .expect("focusing the email field should succeed");
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        demo.step(&mut ui, false)
            .expect("focus next should succeed")
            == Some(widgets.newsletter),
        "stepping from the email field lands on the newsletter checkbox",
    );
    let _ = drain(&mut ui, &mut demo);
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        label_text(&ui, widgets.status) == Some(demo.status_line(&ui)),
        "the status label matches the model's status line",
    );
    harness.check(
        label_text(&ui, widgets.status) == Some("Focus 3 of 5: Send release notes".to_owned()),
        "status reports the 1-based position and the widget name",
    );
    harness.check(
        label_text(&ui, widgets.order_label)
            == Some("Tab order: Full name → Email → Send release notes → Plan → Save".to_owned()),
        "order line explains the traversal for the current tree",
    );
    harness.check(
        log_items(&ui, widgets.log_list) == demo.log && !demo.log.is_empty(),
        "the event log is rendered into the list view",
    );

    // 11. The fixed-geometry boxes the native capture renders (B-877): every
    //     pinned control has a positive box at its authored position, the
    //     boxes are pairwise disjoint, and the plan list ends above the
    //     Delete/Save row it used to paint over.
    let violations = taborder_core::geometry_violations(&ui, &widgets);
    for violation in &violations {
        println!("  [geometry] {violation}");
    }
    harness.check(
        violations.is_empty(),
        "the pinned boxes are positive, non-overlapping, and clear of the buttons below the plan list",
    );

    // 12. Removing the focused widget clears the record; the display degrades
    //     to the no-focus state because the stale id leaves the order.
    ui.focus(widgets.save_button)
        .expect("focusing the save button should succeed");
    let _ = drain(&mut ui, &mut demo);
    harness.check(
        ui.focused() == Some(widgets.save_button),
        "focus settles on the save button",
    );
    ui.remove(widgets.save_button)
        .expect("removing the save button should succeed");
    harness.check(
        ui.focused().is_none(),
        "removing the focused widget clears Ui's focus record",
    );
    harness.check(
        !ui.focus_order().contains(&widgets.save_button),
        "the removed widget leaves the tab order",
    );
    demo.render(&mut ui).expect("render should succeed");
    harness.check(
        label_text(&ui, widgets.status)
            .is_some_and(|text| text.starts_with("No focus yet · 4 candidate(s)")),
        "a stale focus target degrades to the no-focus status line",
    );

    if harness.failures == 0 {
        println!(
            "mock_taborder PASS — {} scenarios, {} focus candidates",
            harness.scenarios,
            expected.len()
        );
    } else {
        eprintln!(
            "mock_taborder FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
