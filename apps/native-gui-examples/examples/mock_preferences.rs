//! Headless walkthrough for the preferences model (default features, CI-runnable).
//!
//! Drives `examples/common/preferences_core.rs` through defaults, validation,
//! reset/revert, atomic persistence, foreign versions, and failed writes — the
//! scenarios `gui_preferences` exposes interactively.

#[path = "common/preferences_core.rs"]
mod preferences_core;

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};
use preferences_core::{
    LogLevel, Preferences, Settings, Theme, AUTOSAVE_MAX, FILE_NAME, FONT_SIZE_MAX,
    RECENT_FILES_MAX, SCHEMA_VERSION,
};
use std::fs;
use std::path::PathBuf;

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

fn temp_dir(name: &str) -> PathBuf {
    let unique = format!(
        "native-gui-prefs-example-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    std::env::temp_dir().join(unique)
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut prefs = Preferences::new();

    // 1. Defaults.
    harness.check(
        prefs.validate().is_ok() && !prefs.is_dirty(),
        "defaults validate and start clean",
    );
    harness.check(
        prefs.settings() == &Settings::default(),
        "new preferences start from built-in defaults",
    );

    // 2. Edits mark the draft dirty but not the saved snapshot.
    prefs.set_theme(Theme::Dark);
    prefs.set_restore_session(false);
    prefs.set_log_level(LogLevel::Debug);
    harness.check(
        prefs.is_dirty() && prefs.saved().theme == Theme::System,
        "edits dirty the draft while the saved snapshot is untouched",
    );

    // 3. Validation rejects out-of-range values and explains why.
    let before = prefs.settings().clone();
    harness.check(
        prefs.set_autosave_seconds(0).is_err()
            && prefs.set_autosave_seconds(AUTOSAVE_MAX + 1).is_err(),
        "invalid autosave intervals are rejected",
    );
    harness.check(
        prefs.message.contains("Autosave"),
        "rejection message names the field and range",
    );
    harness.check(
        prefs.set_font_size(FONT_SIZE_MAX + 1).is_err()
            && prefs.set_recent_files(RECENT_FILES_MAX + 1).is_err(),
        "invalid font size and recent-file counts are rejected",
    );
    harness.check(
        prefs.settings() == &before,
        "rejected values never replace the draft",
    );

    // 4. Valid edits stick.
    harness.check(
        prefs.set_font_size(18).is_ok() && prefs.settings().font_size == 18,
        "valid values replace the draft",
    );

    // 5. Reset restores defaults; revert discards changes.
    prefs.reset_defaults();
    harness.check(
        prefs.settings() == &Settings::default(),
        "reset restores built-in defaults",
    );
    prefs.set_theme(Theme::Light);
    prefs.revert();
    harness.check(
        !prefs.is_dirty() && prefs.settings().theme == Theme::System,
        "revert discards draft changes",
    );

    // 6. Collapsible advanced section state.
    harness.check(
        !prefs.advanced_expanded() && prefs.toggle_advanced(),
        "advanced section toggles open",
    );
    harness.check(!prefs.toggle_advanced(), "advanced section toggles closed");

    // 7. Save + reload round-trip (atomic tmp+rename under a data dir).
    let data_dir = temp_dir("roundtrip");
    let path = Preferences::default_path(&data_dir);
    prefs.set_theme(Theme::Dark);
    prefs.set_telemetry(true);
    prefs.set_autosave_seconds(120).expect("valid autosave");
    harness.check(
        prefs.save_to(&path).is_ok() && path.exists() && !prefs.is_dirty(),
        "save writes the settings file and clears dirtiness",
    );
    harness.check(
        !path.with_extension("json.tmp").exists(),
        "atomic save leaves no temp file behind",
    );

    let mut reloaded = Preferences::new();
    harness.check(
        reloaded.load_from(&path).ok() == Some(preferences_core::LoadOutcome::Loaded)
            && reloaded.settings() == prefs.settings(),
        "reload restores the saved settings",
    );
    harness.check(
        !reloaded.is_dirty() && reloaded.message.contains("Loaded from"),
        "a freshly loaded document is clean",
    );

    // 8. Missing file.
    let missing = Preferences::default_path(&temp_dir("missing"));
    let mut fresh = Preferences::new();
    harness.check(
        fresh.load_from(&missing).ok() == Some(preferences_core::LoadOutcome::Missing)
            && fresh.settings() == &Settings::default(),
        "missing files keep defaults and are not errors",
    );

    // 9. Foreign schema versions are rejected without touching the draft.
    let foreign_dir = temp_dir("foreign");
    let foreign_path = Preferences::default_path(&foreign_dir);
    fs::create_dir_all(foreign_path.parent().expect("parent")).expect("create dir");
    fs::write(
        &foreign_path,
        format!("{{\n  \"version\": {}\n}}\n", SCHEMA_VERSION + 1),
    )
    .expect("write foreign version");
    let mut foreign = Preferences::new();
    foreign.set_theme(Theme::Light);
    harness.check(
        foreign.load_from(&foreign_path).ok()
            == Some(preferences_core::LoadOutcome::ForeignVersion {
                found: SCHEMA_VERSION + 1,
            }),
        "foreign schema versions report the version they found",
    );
    harness.check(
        foreign.settings().theme == Theme::Light && foreign.message.contains("not supported"),
        "foreign versions leave the draft untouched and explain the mismatch",
    );

    // 10. Malformed documents surface an error.
    let bad_path = Preferences::default_path(&temp_dir("malformed"));
    fs::create_dir_all(bad_path.parent().expect("parent")).expect("create dir");
    fs::write(
        &bad_path,
        "{\n  \"version\": 1,\n  \"theme\": \"Ultraviolet\"\n}\n",
    )
    .expect("write malformed");
    harness.check(
        Preferences::new().load_from(&bad_path).is_err(),
        "malformed documents are reported as errors",
    );

    // 11. Failed writes leave the saved snapshot alone.
    let blocker = temp_dir("blocker");
    fs::write(&blocker, "not a directory").expect("write blocker");
    let blocked_path = blocker.join(FILE_NAME);
    let mut blocked = Preferences::new();
    blocked.set_theme(Theme::Dark);
    harness.check(
        blocked.save_to(&blocked_path).is_err() && blocked.is_dirty(),
        "failed writes keep the draft dirty",
    );
    harness.check(
        blocked.saved().theme == Theme::System,
        "failed writes never advance the saved snapshot",
    );

    // 12. JSON round-trip mirrors the file format.
    let json = prefs.to_json();
    let (version, parsed) = Preferences::from_json(&json).expect("round-trip JSON");
    harness.check(
        version == SCHEMA_VERSION && parsed == *prefs.settings(),
        "to_json/from_json round-trips the document",
    );

    // 13. The model drives shared-API widgets (as the native shell does).
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui
        .create(WidgetKind::Window, Some("Preferences"))
        .expect("window should be created");
    let restore = ui
        .create(WidgetKind::Checkbox, Some("Restore session"))
        .expect("checkbox should be created");
    ui.attach(window, restore).expect("attach checkbox");
    ui.set_checked(restore, prefs.settings().restore_session)
        .expect("apply setting");
    ui.show(window).expect("show window");
    harness.check(
        ui.widget_count() == 2 && ui.backend().shown.contains(&window),
        "settings apply to shared-API widgets on the mock backend",
    );

    // Cleanup temp trees.
    for dir in [data_dir, foreign_dir, missing, bad_path, blocker] {
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_file(&dir);
    }

    if harness.failures == 0 {
        println!(
            "mock_preferences PASS — {} scenarios, theme={:?}, font={} pt, message=\"{}\"",
            harness.scenarios,
            prefs.settings().theme,
            prefs.settings().font_size,
            prefs.message
        );
    } else {
        eprintln!(
            "mock_preferences FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
