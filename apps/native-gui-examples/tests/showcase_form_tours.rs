//! Action showcase tours for form and utility applications (B-1043).
//!
//! Every documented action of gui_calculator, gui_calendar_planner, gui_preferences,
//! gui_wizard, gui_controls_lab, gui_example_browser, and gui_socket_chat
//! replays headlessly on Mock, transitions to its expected visible state,
//! and exercises all controls with realistic filled-in data.

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_forms.rs"]
#[allow(dead_code)]
mod showcase_forms;

use std::collections::BTreeSet;
use std::path::PathBuf;

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiResult, Ui, UiEvent, WidgetId};
use showcase::Tour;
use showcase_forms::*;

type MockUi = Ui<MockBackend>;

fn text_of(ui: &MockUi, id: WidgetId) -> String {
    ui.widget(id)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn check_expectations<A, F, D>(tour: Tour<A>, mut fresh: F, mut dispatch: D)
where
    F: FnMut(&mut MockUi) -> GuiResult<A>,
    D: FnMut(&mut A, &mut MockUi, UiEvent) -> GuiResult<()>,
{
    let mut seen = BTreeSet::new();
    assert!(!tour.steps.is_empty(), "{}: empty tour", tour.app);
    for step in &tour.steps {
        assert!(
            seen.insert(step.id),
            "{}: duplicate step id '{}'",
            tour.app,
            step.id
        );
        assert!(
            step.id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}: step id '{}' must be kebab-case (it names a PNG)",
            tour.app,
            step.id
        );
        let mut ui = Ui::new(MockBackend::default());
        let mut app = fresh(&mut ui).expect("fresh app build");
        let events = showcase::replay(&mut app, &mut ui, step, &mut dispatch)
            .unwrap_or_else(|err| panic!("{}/{}: replay failed: {err}", tour.app, step.id));
        assert!(
            !events.is_empty() || step.id == "overview" || step.id == "page-details",
            "{}/{}: dispatched nothing",
            tour.app,
            step.id
        );
        if let Some(expect) = &step.expect {
            let widget = (expect.widget)(&app).expect("expect widget exists");
            let text = text_of(&ui, widget);
            assert!(
                text.contains(expect.contains),
                "{}/{}: expected '{}' in widget {:?}, found '{}'",
                tour.app,
                step.id,
                expect.contains,
                widget,
                text
            );
        }
    }
}

#[test]
fn calculator_tour_replays_with_expected_results() {
    check_expectations(
        calculator_tour(),
        |ui| {
            let mut app = ShowcaseCalculatorApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn calendar_planner_tour_replays_with_expected_results() {
    check_expectations(
        calendar_planner_tour(),
        |ui| {
            let mut app = ShowcaseCalendarPlannerApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn preferences_tour_replays_with_expected_results() {
    check_expectations(
        preferences_tour(),
        |ui| {
            let mut app = ShowcasePreferencesApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn wizard_tour_replays_with_expected_results() {
    check_expectations(
        wizard_tour(),
        |ui| {
            let mut app = ShowcaseWizardApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn controls_lab_tour_replays_with_expected_results() {
    check_expectations(
        controls_lab_tour(),
        |ui| {
            let mut app = ShowcaseControlsLabApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn example_browser_tour_replays_with_expected_results() {
    check_expectations(
        example_browser_tour(),
        |ui| {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let mut app = ShowcaseExampleBrowserApp::new(root);
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn socket_chat_tour_replays_with_expected_results() {
    check_expectations(
        socket_chat_tour(),
        |ui| {
            let mut app = ShowcaseSocketChatApp::new();
            App::<MockBackend>::build(&mut app, ui)?;
            Ok(app)
        },
        |app, ui, ev| App::<MockBackend>::update(app, ui, ev).map(|_| ()),
    );
}

#[test]
fn showcase_forms_sample_fixtures_are_rich() {
    let calc = calculator_tour();
    assert!(!calc.steps.is_empty(), "Calculator tour must not be empty");

    let apts = create_showcase_appointments();
    assert!(
        apts.len() >= 3,
        "Calendar appointments must be >= 3, found {}",
        apts.len()
    );

    let pref = preferences_tour();
    assert!(!pref.steps.is_empty(), "Preferences tour must not be empty");

    let wiz = wizard_tour();
    assert!(!wiz.steps.is_empty(), "Wizard tour must not be empty");

    let lab = controls_lab_tour();
    assert!(!lab.steps.is_empty(), "Controls lab tour must not be empty");

    let browser = example_browser_tour();
    assert!(
        !browser.steps.is_empty(),
        "Example browser tour must not be empty"
    );

    let chat = create_showcase_transcript();
    let count = chat.lock().unwrap().messages();
    assert!(
        count >= 4,
        "Socket chat transcript must have >= 4 lines, found {}",
        count
    );
}
