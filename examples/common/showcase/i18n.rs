//! Locale demo for the A11y & i18n page.
//!
//! Builds a localizer with English, German, and Arabic catalogs and returns
//! the page's sample strings for a locale index, including the RTL answer.
//! The library's shared i18n module is the same one `mock_i18n` exercises;
//! this is its first native surface (design: `docs/showcase-app-design.md`).

use native_gui_rs::i18n::{
    is_rtl_locale, isolate_text, Locale, Localizer, MessageCatalog, PluralCategory,
};

/// Locale choices (tag, label) shown on the page.
pub const LOCALES: [(&str, &str); 3] = [
    ("en", "English (en)"),
    ("de", "Deutsch (de)"),
    ("ar", "Arabic (ar, RTL)"),
];

fn english() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    catalog.insert("showcase.hello", "Hello from the Showcase");
    catalog.insert_plural(
        "showcase.files",
        &[
            (PluralCategory::One, "{n} file selected"),
            (PluralCategory::Other, "{n} files selected"),
        ],
    );
    catalog
}

fn german() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    catalog.insert("showcase.hello", "Hallo aus der Showcase");
    catalog.insert_plural(
        "showcase.files",
        &[
            (PluralCategory::One, "{n} Datei ausgewaehlt"),
            (PluralCategory::Other, "{n} Dateien ausgewaehlt"),
        ],
    );
    catalog
}

fn arabic() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    catalog.insert("showcase.hello", "مرحبا من العرض");
    catalog.insert_plural(
        "showcase.files",
        &[
            (PluralCategory::One, "{n} ملف محدد"),
            (PluralCategory::Other, "{n} ملفات محددة"),
        ],
    );
    catalog
}

/// Builds the demo localizer with every catalog registered.
pub fn localizer() -> Localizer {
    let mut localizer = Localizer::new(Locale::parse("en"));
    localizer.add_catalog(Locale::parse("en"), english());
    localizer.add_catalog(Locale::parse("de"), german());
    localizer.add_catalog(Locale::parse("ar"), arabic());
    localizer
}

/// The page's sample rows (label, text) for `index` of [`LOCALES`].
pub fn samples(index: usize) -> Vec<(String, String)> {
    let (tag, _) = LOCALES[index.min(LOCALES.len() - 1)];
    let locale = Locale::parse(tag);
    let mut localizer = localizer();
    localizer.set_locale(locale.clone());
    let hello = localizer.tr("showcase.hello");
    let plural = localizer.trn("showcase.files", 3);
    let number = localizer.format_number(1234567.5, 2);
    let rtl = if is_rtl_locale(&locale) {
        "RTL: yes"
    } else {
        "RTL: no"
    };
    vec![
        ("hello".to_owned(), hello.clone()),
        ("plural".to_owned(), plural),
        ("number".to_owned(), number),
        ("direction".to_owned(), rtl.to_owned()),
        ("isolated".to_owned(), isolate_text(&locale, &hello)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_resolve_and_switch() {
        let en = samples(0);
        assert!(en[0].1.contains("Hello"), "english catalog resolves");
        assert!(en[1].1.contains('3') && en[1].1.contains("files"));
        assert!(en[2].1.contains("1,234,567.50"));
        assert!(en[3].1.contains("RTL: no"));

        let de = samples(1);
        assert!(de[0].1.contains("Hallo"));
        assert!(de[2].1.contains("1.234.567,50"));

        let ar = samples(2);
        assert!(ar[3].1.contains("RTL: yes"));
    }

    #[test]
    fn out_of_range_index_clamps_to_the_last_locale() {
        let clamped = samples(99);
        assert_eq!(clamped.len(), 5);
        assert!(clamped[3].1.contains("RTL: yes"));
    }
}
