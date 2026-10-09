//! Headless walkthrough for CAP-004 theming (default features, CI-runnable).
//!
//! Mirrors `gui_widget_theme.rs` through the Mock backend: per-widget
//! overrides are recorded on the shared spec and the backend, the theme mode
//! switches at runtime while overrides survive, clearing an override removes
//! it everywhere, and an injected OS light/dark preference reports its
//! capabilities and queues `ThemeChanged` like a real system transition.

use native_gui::backend::mock::MockBackend;
use native_gui::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride, Ui, UiEvent, WidgetKind};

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
        .create(WidgetKind::Window, Some("Widget theming"))
        .expect("window");
    let status = ui
        .create(WidgetKind::Label, Some("Theme mode: dark"))
        .expect("status");
    let heading = ui
        .create(WidgetKind::Label, Some("Theme tokens"))
        .expect("heading");
    let body = ui
        .create(
            WidgetKind::Label,
            Some("Body text follows the theme foreground color."),
        )
        .expect("body");
    let input = ui
        .create(WidgetKind::TextInput, Some("Themed text input"))
        .expect("input");
    let area = ui
        .create(WidgetKind::TextArea, Some("Multiline themed text area"))
        .expect("area");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Checkbox"))
        .expect("checkbox");
    let combo = ui
        .create(WidgetKind::ComboBox, Some("Red|Green|Blue"))
        .expect("combo");
    let progress = ui
        .create(WidgetKind::ProgressBar, Some("70"))
        .expect("progress");
    let panel = ui
        .create(
            WidgetKind::Label,
            Some("Surface panel: Background(surface) theme override"),
        )
        .expect("panel");
    let toggle = ui
        .create(WidgetKind::Button, Some("Switch to light"))
        .expect("toggle");

    for widget in [
        status, heading, body, input, area, checkbox, combo, progress, panel, toggle,
    ] {
        ui.attach(window, widget).expect("attach widget");
    }
    ui.set_position(heading, 20, 52).expect("position heading");
    ui.set_size(heading, 320, 30).expect("size heading");
    ui.set_position(panel, 20, 316).expect("position panel");
    ui.set_size(panel, 530, 40).expect("size panel");
    harness.check(
        ui.widget_count() == 11,
        "tree builds the window and ten themed controls",
    );

    // 2. Per-widget overrides land on the shared spec and the backend.
    let heading_ink = ThemeOverride::Foreground(Theme::dark().colors.accent);
    let heading_scale = ThemeOverride::FontSize(20.0);
    let panel_surface = ThemeOverride::Background(Theme::dark().colors.surface);
    ui.set_theme_override(heading, heading_ink)
        .expect("heading foreground");
    ui.set_theme_override(heading, heading_scale)
        .expect("heading font size");
    ui.set_theme_override(panel, panel_surface)
        .expect("panel background");
    harness.check(
        ui.theme_overrides(heading).to_vec() == vec![heading_ink, heading_scale]
            && ui.theme_overrides(panel).to_vec() == vec![panel_surface],
        "overrides are recorded in order on the shared specs",
    );
    harness.check(
        ui.backend().theme_overrides.get(&heading).map(Vec::len) == Some(2)
            && ui.backend().theme_overrides.get(&panel).map(Vec::len) == Some(1),
        "the backend records the same override counts",
    );

    // 3. Dark theme at startup, like the captured native state.
    ui.set_theme_mode(ThemeMode::Dark)
        .expect("apply dark theme");
    harness.check(
        ui.theme_mode() == ThemeMode::Dark && ui.theme().mode == ThemeMode::Dark,
        "set_theme_mode(Dark) applies the resolved dark theme",
    );
    harness.check(
        ui.backend().theme.as_ref().map(|theme| theme.mode) == Some(ThemeMode::Dark),
        "the backend received the resolved theme",
    );

    // 4. Runtime switches keep the overrides intact.
    ui.set_theme_mode(ThemeMode::Light)
        .expect("switch to light");
    let survived = ui.theme_mode() == ThemeMode::Light
        && ui.theme_overrides(heading).to_vec() == vec![heading_ink, heading_scale]
        && ui.theme_overrides(panel).to_vec() == vec![panel_surface]
        && ui.backend().theme_overrides.get(&heading).map(Vec::len) == Some(2);
    harness.check(survived, "overrides survive the light/dark switch");
    ui.set_theme_mode(ThemeMode::Dark)
        .expect("switch back to dark");

    // 5. Clearing an override removes it everywhere.
    ui.clear_theme_overrides(panel)
        .expect("clear panel overrides");
    harness.check(
        ui.theme_overrides(panel).is_empty() && !ui.backend().theme_overrides.contains_key(&panel),
        "clear_theme_overrides removes the panel entry on both sides",
    );

    // 6. An injected OS preference reports capabilities and queues the event.
    ui.backend_mut().inject_system_theme_mode(ThemeMode::Light);
    harness.check(
        ui.system_theme_mode() == Some(ThemeMode::Light),
        "the injected system preference is readable",
    );
    harness.check(
        ui.theme_capabilities() == ThemeCapabilities::all(),
        "system detection reports full capabilities after injection",
    );
    let mut saw_theme_changed = false;
    loop {
        match ui.poll_event() {
            Ok(Some(UiEvent::ThemeChanged {
                mode: ThemeMode::Light,
                ..
            })) => {
                saw_theme_changed = true;
            }
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(error) => panic!("dispatch should succeed: {error:?}"),
        }
    }
    harness.check(
        saw_theme_changed,
        "the injected transition queues ThemeChanged for the event loop",
    );

    // 7. Show the window like the native example does.
    ui.show(window).expect("show window");
    harness.check(
        ui.backend().shown == vec![window],
        "show() surfaces the window on the backend",
    );

    if harness.failures == 0 {
        println!(
            "mock_widget_theme PASS — {} scenarios, {} widgets, mode={}",
            harness.scenarios,
            ui.widget_count(),
            ui.theme_mode().as_str()
        );
    } else {
        println!(
            "mock_widget_theme FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
