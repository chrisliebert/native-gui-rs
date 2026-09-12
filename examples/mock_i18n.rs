//! Headless walkthrough for the shared localization model (default features,
//! CI-runnable).
//!
//! Drives `src/i18n.rs` through catalog lookup, the fallback chain, plural
//! rules, number/date formatting, runtime locale switches, and missing-key
//! tracking — and shows one Mock `Ui` integration where a label is re-rendered
//! after a locale change.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::i18n::{Locale, Localizer, MessageCatalog, PluralCategory};
use native_gui_rs::{Ui, WidgetKind};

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

fn english() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    catalog.insert("app.title", "Preferences");
    catalog.insert("save", "Save");
    catalog.insert_plural(
        "unsaved",
        &[
            (PluralCategory::One, "{n} unsaved change"),
            (PluralCategory::Other, "{n} unsaved changes"),
        ],
    );
    catalog
}

fn german() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    catalog.insert("app.title", "Einstellungen");
    catalog.insert_plural(
        "unsaved",
        &[
            (PluralCategory::One, "{n} ungespeicherte Änderung"),
            (PluralCategory::Other, "{n} ungespeicherte Änderungen"),
        ],
    );
    catalog
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    let mut localizer = Localizer::new(Locale::parse("en"));
    localizer.add_catalog(Locale::parse("en"), english());
    localizer.add_catalog(Locale::parse("de"), german());

    // 1. Basic lookup and catalog sizes.
    harness.check(
        localizer.tr("app.title") == "Preferences",
        "default catalog resolves a simple key",
    );

    // 2. Runtime locale switch (exact tag first, then language).
    harness.check(
        localizer.set_locale(Locale::parse("de-AT")),
        "set_locale reports the change",
    );
    harness.check(
        localizer.tr("app.title") == "Einstellungen",
        "de-AT falls back to the de catalog",
    );
    harness.check(
        !localizer.set_locale(Locale::parse("DE-at")),
        "setting an equivalent tag reports no change",
    );
    harness.check(
        localizer.tr("save") == "Save",
        "untranslated key falls through to the default locale",
    );

    // 3. Plural rules per language family.
    harness.check(
        localizer.trn("unsaved", 1) == "1 ungespeicherte Änderung"
            && localizer.trn("unsaved", 3) == "3 ungespeicherte Änderungen",
        "german plurals select one/other",
    );
    localizer.set_locale(Locale::parse("pl"));
    harness.check(
        localizer.trn("unsaved", 5) == "5 unsaved changes",
        "language without catalog falls back to the default locale's plurals",
    );
    harness.check(
        localizer.trn("never.translated", 5) == "never.translated (5)",
        "missing keys render the key plus count and are recorded",
    );
    harness.check(
        localizer.missing_keys() == ["never.translated".to_owned()],
        "missing keys are tracked once, in order",
    );
    localizer.clear_missing_keys();

    // 4. Number and date formatting from the active locale.
    localizer.set_locale(Locale::parse("en-us"));
    harness.check(
        localizer.format_number(1234567.5, 2) == "1,234,567.50",
        "en-US number grouping",
    );
    harness.check(
        localizer.format_date("2026-09-12") == "09/12/2026",
        "en-US date pattern",
    );
    localizer.set_locale(Locale::parse("de"));
    harness.check(
        localizer.format_number(1234567.5, 2) == "1.234.567,50",
        "german number grouping",
    );
    harness.check(
        localizer.format_date("2026-09-12") == "12.09.2026",
        "german date pattern",
    );
    harness.check(
        localizer.format_date("2026-13-99") == "2026-13-99",
        "invalid ISO dates pass through unchanged",
    );

    // 5. Mock Ui integration: re-render owned strings on locale change.
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Localized"))
        .expect("window should be created");
    let title = ui
        .create(WidgetKind::Label, None)
        .expect("label should be created");
    ui.attach(window, title).expect("attach label");

    localizer.set_locale(Locale::parse("en"));
    ui.set_text(title, &localizer.tr("app.title"))
        .expect("render title");
    harness.check(
        ui.widget(title).and_then(|spec| spec.text.as_deref()) == Some("Preferences"),
        "labels render from the catalog through the shared API",
    );

    if localizer.set_locale(Locale::parse("de")) {
        ui.set_text(title, &localizer.tr("app.title"))
            .expect("re-render title");
    }
    harness.check(
        ui.widget(title).and_then(|spec| spec.text.as_deref()) == Some("Einstellungen"),
        "runtime locale change re-renders owned strings",
    );
    harness.check(
        localizer.missing_keys().is_empty(),
        "the integration path records no missing keys",
    );

    println!();
    if harness.failures == 0 {
        println!("mock_i18n PASS — {} scenarios", harness.scenarios);
    } else {
        println!(
            "mock_i18n FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
