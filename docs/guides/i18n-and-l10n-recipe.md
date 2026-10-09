# Internationalization (i18n) and Localization (l10n) Recipe

> Normative specification: [CAP-003 Shared Localization Substrate](../roadmaps/product-improvements-roadmap.md#milestone-table)  
> API Reference: [`crate::i18n`](../../crates/native-gui-core/src/i18n.rs)  
> Tracking Items: `B-184`, `B-334`, `B-397`, `B-464`, `B-625`

Native desktop software must feel at home anywhere in the world. Merely swapping English strings for translated phrases is not enough: a polished localized application must correctly format numbers and dates according to regional customs, handle nuanced pluralization across diverse language families, sort text using locale-specific collation rules, and gracefully adapt user interface layouts and text direction for Right-to-Left (RTL) scripts such as Arabic, Hebrew, Persian, and Urdu.

Furthermore, desktop applications operate under strict resource and reliability constraints. Heavy webview runtimes often bundle massive Unicode ICU databases exceeding tens of megabytes. In contrast, `native-gui` provides a **deterministic, zero-overhead, CLDR-lite localization engine** in `native_gui::i18n`. It runs headless in CI without native display servers, never panics on missing keys, and integrates seamlessly with `Ui<B>` widget re-rendering.

This recipe guides you through the complete localization workflow in `native-gui`.

---

## Table of Contents

1. [Architecture and the Fallback Chain](#1-architecture-and-the-fallback-chain)
2. [Locale Representation and Normalization](#2-locale-representation-and-normalization)
3. [Message Catalogs and Translation Lookup](#3-message-catalogs-and-translation-lookup)
4. [Pluralization Engine (Cardinal and Ordinal)](#4-pluralization-engine-cardinal-and-ordinal)
5. [Bidirectional (BiDi) Text and Right-to-Left (RTL) Layouts](#5-bidirectional-bidi-text-and-right-to-left-rtl-layouts)
6. [Locale-Aware Number and Date Formatting](#6-locale-aware-number-and-date-formatting)
7. [Locale-Tailored String Collation and Sorting](#7-locale-tailored-string-collation-and-sorting)
8. [Dynamic Runtime Locale Switching](#8-dynamic-runtime-locale-switching)
9. [Complete Runnable Localized Application](#9-complete-runnable-localized-application)
10. [Headless Testing and Verification Patterns](#10-headless-testing-and-verification-patterns)
11. [Localization Best Practices and Edge Cases](#11-localization-best-practices-and-edge-cases)

---

## 1. Architecture and the Fallback Chain

The `native_gui::i18n` subsystem is built around three core principles:

1. **Non-Panicking Resiliency**: Missing translations or invalid formatting patterns must never crash the application or abort UI rendering. Unresolved translation keys pass through directly to the screen while being logged into an audit trail.
2. **Four-Tier Fallback Resolution**: When looking up a key, the localizer traverses a deterministic four-step fallback chain before giving up:
   $$\text{Exact Locale Tag} \longrightarrow \text{Language Subtag} \longrightarrow \text{Default Exact Tag} \longrightarrow \text{Default Language} \longrightarrow \text{Raw Key}$$
3. **Decoupled Lifecycle**: The localization engine is decoupled from OS event loops. Switching locales mutates the internal state and notifies the application, enabling your GUI layer to selectively re-query and re-render only the affected UI nodes.

```mermaid
flowchart TD
    Req["Request: tr(key) or trn(key, count)"] --> S1{"1. Exact active tag?<br/>(e.g., de-AT)"}
    S1 -- Found --> Ret["Return translated string"]
    S1 -- Not found --> S2{"2. Active language?<br/>(e.g., de)"}
    S2 -- Found --> Ret
    S2 -- Not found --> S3{"3. Default exact tag?<br/>(e.g., en-US)"}
    S3 -- Found --> Ret
    S3 -- Not found --> S4{"4. Default language?<br/>(e.g., en)"}
    S4 -- Found --> Ret
    S4 -- Not found --> S5["Log key in missing_keys()"]
    S5 --> Passthrough["Return key string as fallback"]
```

---

## 2. Locale Representation and Normalization

Locales are represented by the [`Locale`](../../crates/native-gui-core/src/i18n.rs) struct. It parses BCP 47 language tags and POSIX locale identifiers, standardizing casing and delimiters:

```rust
use native_gui::i18n::Locale;

// Parsing normalizes hyphens, underscores, and casing:
let loc1 = Locale::parse("en_US");
assert_eq!(loc1.tag(), "en-us");
assert_eq!(loc1.language(), "en");
assert_eq!(loc1.region(), Some("us"));

// Regional dialect without territory:
let loc2 = Locale::parse("  DE ");
assert_eq!(loc2.tag(), "de");
assert_eq!(loc2.language(), "de");
assert_eq!(loc2.region(), None);

// Empty or whitespace-only inputs normalize to "und" (undetermined):
let loc3 = Locale::parse("");
assert_eq!(loc3.tag(), "und");
```

---

## 3. Message Catalogs and Translation Lookup

A [`MessageCatalog`](../../crates/native-gui-core/src/i18n.rs) stores UI strings for a specific locale. It supports static simple strings and dynamic pluralized messages containing token placeholders (`{n}`).

### Creating and Populating Catalogs

```rust
use native_gui::i18n::{Locale, Localizer, MessageCatalog, PluralCategory};

fn build_catalogs() -> Localizer {
    let mut localizer = Localizer::new(Locale::parse("en-US"));

    // 1. English catalog
    let mut en = MessageCatalog::new();
    en.insert("app.title", "Warehouse Inventory Manager");
    en.insert("action.refresh", "Refresh List");
    en.insert("action.add_item", "Add New Item");
    en.insert("status.ready", "Ready");
    en.insert_plural("inventory.items_count", &[
        (PluralCategory::One, "{n} item in stock"),
        (PluralCategory::Other, "{n} items in stock"),
    ]);
    localizer.add_catalog(Locale::parse("en-US"), en);

    // 2. German catalog (language level: de)
    let mut de = MessageCatalog::new();
    de.insert("app.title", "Lagerbestandsverwaltung");
    de.insert("action.refresh", "Aktualisieren");
    de.insert("action.add_item", "Neuen Artikel hinzufügen");
    de.insert_plural("inventory.items_count", &[
        (PluralCategory::One, "{n} Artikel auf Lager"),
        (PluralCategory::Other, "{n} Artikel auf Lager"),
    ]);
    localizer.add_catalog(Locale::parse("de"), de);

    localizer
}
```

### Translating Keys and Audit Tracking

Use `tr(key)` for simple strings and `trn(key, count)` for pluralized strings. If a key is missing across all fallback tiers, `Localizer` captures it in a deduplicated list accessible via `missing_keys()`:

```rust
let mut localizer = build_catalogs();

// Standard lookup
assert_eq!(localizer.tr("app.title"), "Warehouse Inventory Manager");

// Fallback to default locale when key is missing in active locale
localizer.set_locale(Locale::parse("de"));
assert_eq!(localizer.tr("status.ready"), "Ready"); // Found in en-US default!

// Complete miss: returns key name and records missing key
let missing = localizer.tr("settings.theme_mode");
assert_eq!(missing, "settings.theme_mode");
assert_eq!(localizer.missing_keys(), &["settings.theme_mode".to_string()]);

// Missing plural: returns key with count appended
let missing_plural = localizer.trn("settings.days_left", 7);
assert_eq!(missing_plural, "settings.days_left (7)");
assert_eq!(
    localizer.missing_keys(),
    &["settings.theme_mode".to_string(), "settings.days_left".to_string()]
);

localizer.clear_missing_keys();
assert!(localizer.missing_keys().is_empty());
```

---

## 4. Pluralization Engine (Cardinal and Ordinal)

Languages vary drastically in how they express quantities. While English uses two categories (*1 book* vs *0 books*, *2 books*), Polish uses three distinct forms depending on modulo-10 and modulo-100 rules, and Arabic employs six grammatical categories.

`native-gui` implements a deterministic **CLDR-lite plural engine** supporting both cardinal and ordinal counts across major language families.

### The Cardinal Plural Category Matrix

| Language Family | Representative Locales | Categories Used | Cardinal Selection Algorithm |
|---|---|---|---|
| **English / Germanic** | `en`, `de`, `nl`, `es`, `it`, `pt`, `sv` | `One`, `Other` | $n = 1 \implies \text{One}$; otherwise $\text{Other}$. |
| **French (Zero as Singular)** | `fr`, `fr-CA`, `fr-CH` | `One`, `Other` | $n \le 1 \implies \text{One}$; otherwise $\text{Other}$. |
| **West Slavic (Polish)** | `pl` | `One`, `Few`, `Many` | $n = 1 \implies \text{One}$;<br/>$n \pmod{10} \in [2,4] \land n \pmod{100} \notin [12,14] \implies \text{Few}$;<br/>Otherwise $\implies \text{Many}$ *(note: 21 is `Many`, not `One`)*. |
| **East Slavic** | `ru`, `uk` | `One`, `Few`, `Many` | $n \pmod{10} = 1 \land n \pmod{100} \ne 11 \implies \text{One}$ *(21 is `One`)*;<br/>$n \pmod{10} \in [2,4] \land n \pmod{100} \notin [12,14] \implies \text{Few}$;<br/>Otherwise $\implies \text{Many}$. |
| **Semitic (Arabic)** | `ar` | `Zero`, `One`, `Two`, `Few`, `Many`, `Other` | $n = 0 \implies \text{Zero}$;<br/>$n = 1 \implies \text{One}$;<br/>$n = 2 \implies \text{Two}$;<br/>$n \pmod{100} \in [3,10] \implies \text{Few}$;<br/>$n \pmod{100} \in [11,99] \implies \text{Many}$;<br/>Otherwise $\implies \text{Other}$. |
| **East Asian** | `ja`, `zh`, `ko`, `th`, `vi` | `Other` | No grammatical plural distinction. Always $\text{Other}$. |

### Multi-Family Plural Catalog Definition

```rust
use native_gui::i18n::{Locale, Localizer, MessageCatalog, PluralCategory};

let mut localizer = Localizer::new(Locale::parse("en"));

// Polish Catalog: 3 forms
let mut pl_catalog = MessageCatalog::new();
pl_catalog.insert_plural("files", &[
    (PluralCategory::One, "{n} plik"),       // 1 plik
    (PluralCategory::Few, "{n} pliki"),      // 2, 3, 4, 22 pliki
    (PluralCategory::Many, "{n} plików"),    // 5..21, 25..31 plików
]);
localizer.add_catalog(Locale::parse("pl"), pl_catalog);

// Arabic Catalog: 6 forms
let mut ar_catalog = MessageCatalog::new();
ar_catalog.insert_plural("files", &[
    (PluralCategory::Zero, "لا ملفات"),     // 0
    (PluralCategory::One, "ملف واحد"),      // 1
    (PluralCategory::Two, "ملفان"),         // 2
    (PluralCategory::Few, "{n} ملفات"),     // 3..10
    (PluralCategory::Many, "{n} ملفًا"),    // 11..99
    (PluralCategory::Other, "{n} ملف"),     // 100+
]);
localizer.add_catalog(Locale::parse("ar"), ar_catalog);

// Verify Polish distinctions
localizer.set_locale(Locale::parse("pl"));
assert_eq!(localizer.trn("files", 1), "1 plik");
assert_eq!(localizer.trn("files", 2), "2 pliki");
assert_eq!(localizer.trn("files", 5), "5 plików");
assert_eq!(localizer.trn("files", 21), "21 plików"); // Polish: 21 is Many!
assert_eq!(localizer.trn("files", 22), "22 pliki");

// Verify Arabic 6-category spectrum
localizer.set_locale(Locale::parse("ar"));
assert_eq!(localizer.trn("files", 0), "لا ملفات");
assert_eq!(localizer.trn("files", 1), "ملف واحد");
assert_eq!(localizer.trn("files", 2), "ملفان");
assert_eq!(localizer.trn("files", 4), "4 ملفات");
assert_eq!(localizer.trn("files", 42), "42 ملفًا");
assert_eq!(localizer.trn("files", 100), "100 ملف");
```

### Ordinal Categories

For ordering rankings (*1st*, *2nd*, *3rd*), `native_gui::i18n::ordinal_category` maps numbers to their ordinal plural form. Note that in Arabic, ordinal numbers do not have a `Zero` form—zero evaluates to `Other`:

```rust
use native_gui::i18n::{ordinal_category, Locale, PluralCategory};

let en = Locale::parse("en");
assert_eq!(ordinal_category(&en, 1), PluralCategory::One);  // 1st
assert_eq!(ordinal_category(&en, 2), PluralCategory::Two);  // 2nd
assert_eq!(ordinal_category(&en, 3), PluralCategory::Few);  // 3rd
assert_eq!(ordinal_category(&en, 4), PluralCategory::Other); // 4th

let ar = Locale::parse("ar");
assert_eq!(ordinal_category(&ar, 0), PluralCategory::Other); // Cardinal 0 is Zero; Ordinal 0 is Other!
assert_eq!(ordinal_category(&ar, 1), PluralCategory::One);
assert_eq!(ordinal_category(&ar, 2), PluralCategory::Two);
```

---

## 5. Bidirectional (BiDi) Text and Right-to-Left (RTL) Layouts

When localizing into Right-to-Left (RTL) languages like Arabic (`ar`), Hebrew (`he`), Persian (`fa`), or Urdu (`ur`), software must address two distinct challenges:
1. **BiDi Text Spill**: Punctuation and LTR fragments (such as model numbers, filenames, or counts) flipping position in mixed-direction text.
2. **Horizontal Layout Mirroring**: Containers, toolbars, and forms reversing their visual order from Left-to-Right to Right-to-Left.

### Preventing BiDi Spill with Directional Isolates

When mixing LTR tokens (e.g. English product codes or Latin numbers) inside an RTL sentence, the Unicode Bidirectional Algorithm can accidentally bind punctuation to the wrong phrase.

`native_gui::i18n` provides [`isolate_text(locale, text)`](../../crates/native-gui-core/src/i18n.rs) to wrap strings with Unicode directional isolate markers:
- **Right-to-Left Isolate (RLI)**: `\u{2067}`
- **Left-to-Right Isolate (LRI)**: `\u{2066}`
- **Pop Directional Isolate (PDI)**: `\u{2069}`

```rust
use native_gui::i18n::{is_rtl_locale, isolate_text, Locale};

let ar = Locale::parse("ar-EG");
let en = Locale::parse("en-US");

assert!(is_rtl_locale(&ar));
assert!(!is_rtl_locale(&en));

let dynamic_content = "INV-2026-X";
let safe_arabic_string = format!(
    "رقم الفاتورة: {}",
    isolate_text(&ar, dynamic_content)
);
// Prevents the hyphenated token INV-2026-X from breaking the sentence order!
```

### UI Container Layout Mirroring

In desktop applications, horizontal layouts should mirror when the active locale is RTL:
- The primary action (e.g., "Submit" or "Add") moves to the natural visual start.
- Back and Forward buttons swap positions.
- Split-pane navigation sidebars move to the right side of the window.

In `native-gui`, UI orientation is dynamically adjusted by updating container directions or child attachment order during locale switches:

```rust
use native_gui::i18n::{is_rtl_locale, Locale};
use native_gui::{ContainerDirection, GuiResult, Ui, WidgetId};
use native_gui::backend::mock::MockBackend;

fn layout_action_bar<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    toolbar: WidgetId,
    locale: &Locale,
    btn_confirm: WidgetId,
    btn_cancel: WidgetId,
) -> GuiResult<()> {
    // Re-order children based on script direction:
    if is_rtl_locale(locale) {
        // In RTL, the primary confirmation button sits at the rightmost position
        ui.attach(toolbar, btn_cancel)?;
        ui.attach(toolbar, btn_confirm)?;
    } else {
        // In LTR, standard Left-to-Right flow
        ui.attach(toolbar, btn_confirm)?;
        ui.attach(toolbar, btn_cancel)?;
    }
    Ok(())
}
```

---

## 6. Locale-Aware Number and Date Formatting

Displaying unformatted numbers or raw dates breaks user trust and causes misunderstandings (e.g. confusing day and month). `Localizer` provides lightweight, deterministic formatting routines for numbers and dates.

### Number Formatting

[`Localizer::format_number`](../../crates/native-gui-core/src/i18n.rs) handles thousands grouping separators and decimal delimiters according to language conventions:

```rust
use native_gui::i18n::{Locale, Localizer};

let mut localizer = Localizer::new(Locale::parse("en-US"));

// English: comma grouping, period decimal
assert_eq!(localizer.format_number(1234567.89, 2), "1,234,567.89");

// German / Spanish / Italian / Portuguese / Russian / Polish: dot grouping, comma decimal
localizer.set_locale(Locale::parse("de-DE"));
assert_eq!(localizer.format_number(1234567.89, 2), "1.234.567,89");

// French: space grouping, comma decimal
localizer.set_locale(Locale::parse("fr-FR"));
assert_eq!(localizer.format_number(1234567.89, 2), "1 234 567,89");

// Negative numbers preserve minus signs
localizer.set_locale(Locale::parse("de"));
assert_eq!(localizer.format_number(-42500.0, 0), "-42.500");
```

### Date Formatting

[`Localizer::format_date`](../../crates/native-gui-core/src/i18n.rs) accepts standard ISO-8601 strings (`YYYY-MM-DD`) and converts them into the locale's customary display pattern. Non-ISO or malformed date strings pass through safely without error:

```rust
use native_gui::i18n::{Locale, Localizer};

let mut localizer = Localizer::new(Locale::parse("en-US"));

// US English: MM/DD/YYYY
assert_eq!(localizer.format_date("2026-10-01"), "10/01/2026");

// UK English: DD/MM/YYYY
localizer.set_locale(Locale::parse("en-GB"));
assert_eq!(localizer.format_date("2026-10-01"), "01/10/2026");

// German / Russian / Polish: DD.MM.YYYY
localizer.set_locale(Locale::parse("de-DE"));
assert_eq!(localizer.format_date("2026-10-01"), "01.10.2026");

// Non-ISO strings are preserved safely
assert_eq!(localizer.format_date("Invalid-Date"), "Invalid-Date");
assert_eq!(localizer.format_date("2026-13-40"), "2026-13-40");
```

---

## 7. Locale-Tailored String Collation and Sorting

Sorting UI lists (such as contact books, file listings, or item tables) using raw byte or Unicode code-point ordering leads to incorrect alphabetical ordering in many European languages.

For example, in Swedish (`sv`), `å`, `ä`, and `ö` are separate letters that appear **after `z`**, whereas standard code-point sorting places `Ä` and `Ö` before lowercase `a`. Similarly, Danish and Norwegian (`da`, `nb`, `no`) place `æ`, `ø`, and `å` after `z`.

`native_gui::i18n::collate` implements locale-aware alphabetical sorting with tailored Scandinavian tails and stable case tie-breaking:

```rust
use native_gui::i18n::{collate, Locale};
use std::cmp::Ordering;

let sv = Locale::parse("sv-SE");
let mut words = vec!["Öland", "Zebra", "Ål", "Äppel", "Banan"];

// Sort using Swedish collation rules
words.sort_by(|a, b| collate(&sv, a, b));

// In Swedish: Banan < Zebra < Ål < Äppel < Öland
assert_eq!(words, vec!["Banan", "Zebra", "Ål", "Äppel", "Öland"]);

let da = Locale::parse("da-DK");
let mut da_words = vec!["Ål", "Æble", "Øl"];
da_words.sort_by(|a, b| collate(&da, a, b));

// In Danish/Norwegian: Æble < Øl < Ål
assert_eq!(da_words, vec!["Æble", "Øl", "Ål"]);
```

---

## 8. Dynamic Runtime Locale Switching

In high-quality native desktop software, users can switch languages on the fly from a Settings dialog or Menu without restarting the process.

### The Re-rendering Pattern

1. **Retain Widget Handles**: Store the `WidgetId`s of controls whose text needs updating.
2. **Execute Locale Switch**: Call `localizer.set_locale(new_locale)`. This returns `true` only if the locale actually changed.
3. **Dispatch Text Updates**: Re-render widget labels, window title, and tooltips using `localizer.tr(...)` and `localizer.trn(...)`.
4. **Update Layout Mirroring**: Inspect `is_rtl_locale(localizer.locale())` and adapt container direction or alignment if orientation flipped.

```rust
use native_gui::prelude::*;
use native_gui::i18n::{Locale, Localizer};

struct LocalizedWindow {
    window_id: WidgetId,
    title_label: WidgetId,
    counter_label: WidgetId,
    refresh_button: WidgetId,
    count: i64,
}

impl LocalizedWindow {
    fn update_ui_strings<B: Backend>(
        &self,
        ui: &mut Ui<B>,
        localizer: &mut Localizer,
    ) -> GuiResult<()> {
        // 1. Update window title
        ui.set_text(self.window_id, &localizer.tr("app.title"))?;

        // 2. Update header and button
        ui.set_text(self.title_label, &localizer.tr("app.title"))?;
        ui.set_text(self.refresh_button, &localizer.tr("action.refresh"))?;

        // 3. Update plural counter
        let count_str = localizer.trn("inventory.items_count", self.count);
        ui.set_text(self.counter_label, &count_str)?;

        Ok(())
    }

    fn change_locale<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        localizer: &mut Localizer,
        new_tag: &str,
    ) -> GuiResult<bool> {
        if localizer.set_locale(Locale::parse(new_tag)) {
            self.update_ui_strings(ui, localizer)?;
            Ok(true)
        } else {
            Ok(false) // Tag was identical to current locale
        }
    }
}
```

---

## 9. Complete Runnable Localized Application

Here is a complete, standalone, runnable application demonstrating the full localization workflow using `native_gui::app::App`. It features runtime switching across English, German, Polish, and Arabic, dynamic plural count manipulation, locale-formatted price calculations, formatted ISO dates, and BiDi text isolation:

```rust
use native_gui::app::{App, AppFlow};
use native_gui::error::GuiResult;
use native_gui::events::UiEvent;
use native_gui::i18n::{
    is_rtl_locale, isolate_text, Locale, Localizer, MessageCatalog, PluralCategory,
};
use native_gui::ui::{Backend, Ui};
use native_gui::widgets::{ContainerDirection, WidgetId, WidgetKind, WidgetSpec};

pub struct InventoryApp {
    localizer: Localizer,
    items_count: i64,
    unit_price: f64,
    last_audit_date: &'static str,

    // Widget Handles
    window: WidgetId,
    header_label: WidgetId,
    status_label: WidgetId,
    summary_label: WidgetId,
    date_label: WidgetId,
    btn_add: WidgetId,
    btn_remove: WidgetId,
    btn_en: WidgetId,
    btn_de: WidgetId,
    btn_pl: WidgetId,
    btn_ar: WidgetId,
    button_bar: WidgetId,
}

impl InventoryApp {
    pub fn new() -> Self {
        let mut localizer = Localizer::new(Locale::parse("en-US"));
        Self::load_catalogs(&mut localizer);

        Self {
            localizer,
            items_count: 2,
            unit_price: 1450.75,
            last_audit_date: "2026-10-01",

            window: WidgetId(0),
            header_label: WidgetId(0),
            status_label: WidgetId(0),
            summary_label: WidgetId(0),
            date_label: WidgetId(0),
            btn_add: WidgetId(0),
            btn_remove: WidgetId(0),
            btn_en: WidgetId(0),
            btn_de: WidgetId(0),
            btn_pl: WidgetId(0),
            btn_ar: WidgetId(0),
            button_bar: WidgetId(0),
        }
    }

    fn load_catalogs(localizer: &mut Localizer) {
        // --- 1. English (US) ---
        let mut en = MessageCatalog::new();
        en.insert("app.title", "Stock & Inventory Manager");
        en.insert("action.add", "Add Unit (+1)");
        en.insert("action.remove", "Remove Unit (-1)");
        en.insert("label.audit", "Last audit date:");
        en.insert("label.value", "Total asset value:");
        en.insert_plural("stock.count", &[
            (PluralCategory::One, "{n} unit in warehouse"),
            (PluralCategory::Other, "{n} units in warehouse"),
        ]);
        localizer.add_catalog(Locale::parse("en-US"), en);

        // --- 2. German (DE) ---
        let mut de = MessageCatalog::new();
        de.insert("app.title", "Lager- und Bestandsverwaltung");
        de.insert("action.add", "Einheit hinzufügen (+1)");
        de.insert("action.remove", "Einheit entfernen (-1)");
        de.insert("label.audit", "Letztes Prüfdatum:");
        de.insert("label.value", "Gesamter Vermögenswert:");
        de.insert_plural("stock.count", &[
            (PluralCategory::One, "{n} Einheit im Lager"),
            (PluralCategory::Other, "{n} Einheiten im Lager"),
        ]);
        localizer.add_catalog(Locale::parse("de-DE"), de);

        // --- 3. Polish (PL) ---
        let mut pl = MessageCatalog::new();
        pl.insert("app.title", "Menedżer Magazynu i Zapasów");
        pl.insert("action.add", "Dodaj jednostkę (+1)");
        pl.insert("action.remove", "Usuń jednostkę (-1)");
        pl.insert("label.audit", "Data ostatniej kontroli:");
        pl.insert("label.value", "Łączna wartość magazynu:");
        pl.insert_plural("stock.count", &[
            (PluralCategory::One, "{n} jednostka w magazynie"),
            (PluralCategory::Few, "{n} jednostki w magazynie"),
            (PluralCategory::Many, "{n} jednostek w magazynie"),
        ]);
        localizer.add_catalog(Locale::parse("pl-PL"), pl);

        // --- 4. Arabic (EG) ---
        let mut ar = MessageCatalog::new();
        ar.insert("app.title", "مدير المخزون والمستودعات");
        ar.insert("action.add", "إضافة وحدة (+1)");
        ar.insert("action.remove", "إزالة وحدة (-1)");
        ar.insert("label.audit", "تاريخ آخر مراجعة:");
        ar.insert("label.value", "إجمالي قيمة الأصول:");
        ar.insert_plural("stock.count", &[
            (PluralCategory::Zero, "لا توجد وحدات في المستودع"),
            (PluralCategory::One, "وحدة واحدة في المستودع"),
            (PluralCategory::Two, "وحدتان في المستودع"),
            (PluralCategory::Few, "{n} وحدات في المستودع"),
            (PluralCategory::Many, "{n} وحدة في المستودع"),
            (PluralCategory::Other, "{n} وحدة في المستودع"),
        ]);
        localizer.add_catalog(Locale::parse("ar-EG"), ar);
    }

    fn render_ui_strings<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let active = self.localizer.locale().clone();
        let total_val = self.items_count as f64 * self.unit_price;

        // 1. Text updates
        ui.set_text(self.window, &self.localizer.tr("app.title"))?;
        ui.set_text(self.header_label, &self.localizer.tr("app.title"))?;
        ui.set_text(self.btn_add, &self.localizer.tr("action.add"))?;
        ui.set_text(self.btn_remove, &self.localizer.tr("action.remove"))?;

        // 2. Localized plural message
        let count_msg = self.localizer.trn("stock.count", self.items_count);
        ui.set_text(self.status_label, &count_msg)?;

        // 3. Localized number formatting with BiDi isolation
        let formatted_val = self.localizer.format_number(total_val, 2);
        let val_label = self.localizer.tr("label.value");
        let safe_value = isolate_text(&active, &format!("{val_label} ${formatted_val}"));
        ui.set_text(self.summary_label, &safe_value)?;

        // 4. Localized date formatting
        let formatted_date = self.localizer.format_date(self.last_audit_date);
        let audit_label = self.localizer.tr("label.audit");
        let safe_date = isolate_text(&active, &format!("{audit_label} {formatted_date}"));
        ui.set_text(self.date_label, &safe_date)?;

        Ok(())
    }
}

impl<B: Backend> App<B> for InventoryApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create_with(
            WidgetSpec::builder(WidgetKind::Window)
                .text("Stock & Inventory Manager")
                .size(650, 420)
                .build(),
        )?;
        self.window = window;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;

        // Header
        self.header_label = ui.create(WidgetKind::Label, Some("Stock & Inventory Manager"))?;
        ui.attach(root, self.header_label)?;

        // Language Switcher Toolbar
        let lang_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(lang_bar, ContainerDirection::Horizontal)?;
        ui.attach(root, lang_bar)?;

        self.btn_en = ui.create(WidgetKind::Button, Some("English"))?;
        self.btn_de = ui.create(WidgetKind::Button, Some("Deutsch"))?;
        self.btn_pl = ui.create(WidgetKind::Button, Some("Polski"))?;
        self.btn_ar = ui.create(WidgetKind::Button, Some("العربية"))?;

        ui.attach(lang_bar, self.btn_en)?;
        ui.attach(lang_bar, self.btn_de)?;
        ui.attach(lang_bar, self.btn_pl)?;
        ui.attach(lang_bar, self.btn_ar)?;

        // Dynamic Status & Summary Labels
        self.status_label = ui.create(WidgetKind::Label, None)?;
        self.summary_label = ui.create(WidgetKind::Label, None)?;
        self.date_label = ui.create(WidgetKind::Label, None)?;

        ui.attach(root, self.status_label)?;
        ui.attach(root, self.summary_label)?;
        ui.attach(root, self.date_label)?;

        // Quantity Buttons
        self.button_bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(self.button_bar, ContainerDirection::Horizontal)?;
        ui.attach(root, self.button_bar)?;

        self.btn_add = ui.create(WidgetKind::Button, Some("Add (+1)"))?;
        self.btn_remove = ui.create(WidgetKind::Button, Some("Remove (-1)"))?;

        ui.attach(self.button_bar, self.btn_add)?;
        ui.attach(self.button_bar, self.btn_remove)?;

        // Initial string population
        self.render_ui_strings(ui)?;
        ui.show(window)?;

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match event {
            UiEvent::ButtonClicked { widget_id } => {
                if widget_id == self.btn_add {
                    self.items_count += 1;
                    self.render_ui_strings(ui)?;
                } else if widget_id == self.btn_remove && self.items_count > 0 {
                    self.items_count -= 1;
                    self.render_ui_strings(ui)?;
                } else if widget_id == self.btn_en {
                    self.localizer.set_locale(Locale::parse("en-US"));
                    self.render_ui_strings(ui)?;
                } else if widget_id == self.btn_de {
                    self.localizer.set_locale(Locale::parse("de-DE"));
                    self.render_ui_strings(ui)?;
                } else if widget_id == self.btn_pl {
                    self.localizer.set_locale(Locale::parse("pl-PL"));
                    self.render_ui_strings(ui)?;
                } else if widget_id == self.btn_ar {
                    self.localizer.set_locale(Locale::parse("ar-EG"));
                    self.render_ui_strings(ui)?;
                }
                Ok(AppFlow::Continue)
            }
            UiEvent::WindowClosed { .. } => Ok(AppFlow::Exit),
            _ => Ok(AppFlow::Continue),
        }
    }
}

fn main() -> GuiResult<()> {
    native_gui::app::run(InventoryApp::new())
}
```

---

## 10. Headless Testing and Verification Patterns

Because `native-gui` uses a headless `MockBackend`, internationalization logic can be tested in CI environments without needing a GPU, display server, or X11/Wayland session.

### Verifying Fallback Chains and Missing Keys

```rust
#[cfg(test)]
mod tests {
    use native_gui::backend::mock::MockBackend;
    use native_gui::i18n::{Locale, Localizer, MessageCatalog, PluralCategory};
    use native_gui::{Ui, WidgetKind};

    #[test]
    fn test_i18n_fallback_and_dynamic_rerender() {
        let mut localizer = Localizer::new(Locale::parse("en-US"));

        let mut en = MessageCatalog::new();
        en.insert("greeting", "Hello");
        en.insert("only_in_en", "English Only Key");
        localizer.add_catalog(Locale::parse("en-US"), en);

        let mut de = MessageCatalog::new();
        de.insert("greeting", "Hallo");
        localizer.add_catalog(Locale::parse("de"), de);

        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, None).unwrap();
        let label = ui.create(WidgetKind::Label, None).unwrap();
        ui.attach(window, label).unwrap();

        // 1. Initial English rendering
        ui.set_text(label, &localizer.tr("greeting")).unwrap();
        assert_eq!(
            ui.widget(label).and_then(|w| w.text.as_deref()),
            Some("Hello")
        );

        // 2. Switch to German
        assert!(localizer.set_locale(Locale::parse("de-DE")));
        ui.set_text(label, &localizer.tr("greeting")).unwrap();
        assert_eq!(
            ui.widget(label).and_then(|w| w.text.as_deref()),
            Some("Hallo")
        );

        // 3. Fallback verification: key missing in German falls back to English
        assert_eq!(localizer.tr("only_in_en"), "English Only Key");
        assert!(localizer.missing_keys().is_empty());

        // 4. Missing key audit
        assert_eq!(localizer.tr("unknown_key"), "unknown_key");
        assert_eq!(localizer.missing_keys(), &["unknown_key".to_string()]);
    }
}
```

---

## 11. Localization Best Practices and Edge Cases

| Scenario / Pattern | Hazard / Pitfall | Correct `native-gui` Solution |
|---|---|---|
| **Punctuation in Mixed BiDi** | Numbers and file paths next to Arabic/Hebrew words swap sides. | Wrap dynamic insertions with [`isolate_text(locale, &val)`](../../crates/native-gui-core/src/i18n.rs). |
| **Missing Translations** | Framework crashes or renders blank strings in production. | `Localizer::tr` safely passes through the raw key name and logs to `missing_keys()` for test suites. |
| **Slavic Numbers Ending in 1** | Assuming all numbers ending in 1 are singular (Polish 21 is `Many`, whereas Russian 21 is `One`). | Use `Localizer::trn` which embeds deterministic CLDR-lite modulo logic for `pl`, `ru`, and `uk`. |
| **French Zero** | Treating `0` as plural in French (*0 articles* instead of *0 article*). | `plural_category(&fr, 0)` returns `PluralCategory::One`. |
| **Alphabetical Sorting** | Code-point comparisons placing `Öland` before `apple` or `å` before `z`. | Use [`native_gui::i18n::collate(locale, left, right)`](../../crates/native-gui-core/src/i18n.rs) which tailors Nordic tails. |
| **Thousands Delimiters** | Hardcoding commas or dots when printing prices or file sizes. | Format all numbers through [`localizer.format_number(val, decimals)`](../../crates/native-gui-core/src/i18n.rs). |
| **Date Permutations** | US users misreading `05/06/2026` as May 6 instead of June 5. | Pass ISO dates (`2026-06-05`) through [`localizer.format_date(iso)`](../../crates/native-gui-core/src/i18n.rs). |
| **Duplicate Tag Switches** | Triggering redundant UI layout passes when locale is re-selected. | `localizer.set_locale(...)` normalizes inputs and returns `false` if the effective locale did not change. |
