//! Headless walkthrough for the accessibility model (default features,
//! CI-runnable).
//!
//! Drives `examples/common/access_core.rs` through the CAP-001 contract:
//! portable role mapping, accessible name/description round trips, the derived
//! state projection, role action vocabularies, the live inspector readout, and
//! the state flip when the Disable-Delete checkbox drives `set_enabled` — the
//! scenarios `gui_access` exposes interactively.

#[path = "common/access_core.rs"]
mod access_core;

use access_core::AccessDemo;
use native_gui::backend::mock::MockBackend;
use native_gui::{AccessibilityState, Ui, UiEvent, WidgetId};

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

fn state_of(ui: &Ui<MockBackend>, widget: WidgetId) -> Option<AccessibilityState> {
    ui.widget(widget).map(AccessibilityState::of)
}

fn readout(ui: &mut Ui<MockBackend>, demo: &mut AccessDemo) -> Vec<String> {
    demo.render(ui).expect("render should succeed");
    ui.widget(demo.widgets.readout_list)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default()
}

fn line_for(lines: &[String], prefix: &str) -> String {
    lines
        .iter()
        .find(|line| line.starts_with(prefix))
        .cloned()
        .unwrap_or_default()
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());
    let mut demo = AccessDemo::build(&mut ui).expect("access demo should build");
    let widgets = demo.widgets;

    // 1. Every demo control maps to its documented portable role.
    let roles_ok = demo.targets.iter().all(|target| {
        ui.accessibility(target.widget)
            .is_some_and(|meta| meta.role.as_str() == target.role)
    });
    harness.check(
        roles_ok,
        "every control maps to its documented portable role",
    );

    // 2. Accessible names round-trip through the shared spec.
    harness.check(
        ui.accessibility(widgets.name_input)
            .and_then(|meta| meta.name.as_deref())
            == Some("User name"),
        "the text field announces its accessible name",
    );
    harness.check(
        ui.accessibility(widgets.save_button)
            .and_then(|meta| meta.name.as_deref())
            == Some("Save document"),
        "the save button announces its accessible name",
    );

    // 3. Descriptions carry the extra help text.
    let delete_description = ui
        .accessibility(widgets.delete_button)
        .and_then(|meta| meta.description.clone())
        .unwrap_or_default();
    harness.check(
        delete_description.contains("unavailable"),
        "the delete description explains the unavailable state",
    );

    // 4. The derived state projection follows the live widgets.
    harness.check(
        state_of(&ui, widgets.delete_button).is_some_and(|state| !state.enabled),
        "the disabled delete button announces as unavailable",
    );
    harness.check(
        state_of(&ui, widgets.subscribe).and_then(|state| state.checked) == Some(true),
        "the subscribe checkbox reports its checked state",
    );
    harness.check(
        state_of(&ui, widgets.favorites).is_some_and(|state| state.selected),
        "the plan list reports an active selection",
    );
    harness.check(
        state_of(&ui, widgets.volume).is_some_and(|state| state.enabled),
        "the volume slider announces as available",
    );

    // 5. The inspector renders one role/state row per control.
    let lines = readout(&mut ui, &mut demo);
    harness.check(
        lines.len() == demo.targets.len()
            && lines
                .iter()
                .all(|line| line.contains("role=") && line.contains("state={")),
        "the inspector renders one role/state row per control",
    );

    // 6. Action vocabularies come from the role table.
    harness.check(
        line_for(&lines, "Volume slider:").contains("actions=[increment,decrement]"),
        "the slider advertises the increment/decrement actions",
    );
    harness.check(
        line_for(&lines, "Save button:").contains("actions=[press]"),
        "the save button advertises the press action",
    );
    harness.check(
        line_for(&lines, "Plan list:").contains("actions=[select]"),
        "the plan list advertises the select action",
    );
    harness.check(
        line_for(&lines, "User name field:").contains("actions=[]"),
        "the text field advertises no custom actions",
    );

    // 7. Unchecking Disable-Delete enables the Delete button and the
    //    inspector row flips with the live state.
    let before = line_for(&lines, "Delete button:");
    harness.check(
        before.contains("enabled:false"),
        "the Delete row reports the unavailable state before the toggle",
    );
    ui.set_checked(widgets.disable_delete, false)
        .expect("uncheck should succeed");
    demo.on_event(
        &mut ui,
        &UiEvent::Toggled {
            widget_id: widgets.disable_delete,
            checked: false,
        },
    )
    .expect("toggle should apply");
    let lines = readout(&mut ui, &mut demo);
    let after = line_for(&lines, "Delete button:");
    harness.check(
        after.contains("enabled:true"),
        "unchecking Disable-Delete flips the Delete row to available",
    );
    harness.check(
        after != before,
        "the inspector row changed with the live widget state",
    );

    // 8. The status line counts track the live state (0 unavailable now).
    let status = ui
        .widget(widgets.status)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    harness.check(
        status.starts_with("9 controls labelled · 5 with actions · 0 unavailable"),
        &format!("the status counts track the live state: {status}"),
    );

    // 9. The subscribe toggle is logged with its checked projection.
    ui.set_checked(widgets.subscribe, false)
        .expect("uncheck should succeed");
    demo.on_event(
        &mut ui,
        &UiEvent::Toggled {
            widget_id: widgets.subscribe,
            checked: false,
        },
    )
    .expect("toggle should apply");
    harness.check(
        demo.log
            .last()
            .is_some_and(|line| line.contains("checked:no")),
        "the subscribe toggle logs the projected checked state",
    );

    // 10. Rendering is idempotent: two renders produce identical rows.
    let first = readout(&mut ui, &mut demo);
    let second = readout(&mut ui, &mut demo);
    harness.check(first == second, "re-rendering produces identical rows");

    // 11. B-1760: readout_list height fits all 9 rows cleanly above status inside window bounds.
    let window_size = ui
        .widget(widgets.window)
        .and_then(|spec| spec.size)
        .unwrap_or((0, 0));
    let readout_pos = ui
        .widget(widgets.readout_list)
        .and_then(|spec| spec.position)
        .unwrap_or((0, 0));
    let readout_size = ui
        .widget(widgets.readout_list)
        .and_then(|spec| spec.size)
        .unwrap_or((0, 0));
    let status_pos = ui
        .widget(widgets.status)
        .and_then(|spec| spec.position)
        .unwrap_or((0, 0));
    let status_size = ui
        .widget(widgets.status)
        .and_then(|spec| spec.size)
        .unwrap_or((0, 0));
    harness.check(
        demo.targets.len() == 9
            && readout_size.1 >= access_core::READOUT_MIN_HEIGHT_FOR_ALL_ROWS
            && readout_size.1 >= 200
            && readout_pos.1 + readout_size.1 < status_pos.1
            && status_pos.1 + status_size.1 <= window_size.1,
        "readout_list height accommodates all 9 rows above status inside window bounds (B-1760)",
    );

    if harness.failures == 0 {
        println!(
            "mock_access PASS — {} scenarios, {} inspector rows",
            harness.scenarios,
            demo.targets.len()
        );
    } else {
        eprintln!(
            "mock_access FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
