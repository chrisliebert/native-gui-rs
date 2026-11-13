# Chapter 12 — Themes, Styling, and Stock Art

![Chapter 12 Illustration](../media/ch12-1792461415900-9734a7e8.jpg)

> **The Broken Accord** 
> *Pressed between the pages of an open volume on a study desk, purple petals preserve the memory of an unspoken pact. A carved runestone illustration declares "THE ACCORD IS BROKEN", flanked by dark feathers and an ornate skeleton key. Handwritten margin notes whisper of testimony and memory, signaling that the old aesthetic order has yielded to new forms.*
>
> **The Engineering Reality** 
> A desktop theme is an agreement between your app and the user's operating system, not a coat of paint you are free to slap on. This chapter covers how far that agreement lets you go: a small set of colour, spacing, and type tokens; light, dark, and high-contrast modes and how to follow the system's choice; stock icons that match the desktop; and the localization helpers that let the same window speak German, Polish, or Arabic.

You will over-style a native app once — paint every panel, fight the OS accent, and
watch high-contrast mode ignore you. Style too little and the window looks unfinished
next to Finder or Settings. The library's answer is a small **resolved token set**
(colors, spacing, typography), per-widget overrides you can clear, and a stock icon
provider with a portable tier plus an optional native tier. Treat theme application as
enrichment: when a lane returns `UnsupportedCapability`, your structure must still work.

You will leave able to build light and brand themes, follow or ignore system
`ThemeChanged` events, render DPI-aware `IconRole` art in both themes, and know what
localization / BiDi / shaping the library owns versus what the platform's text
engines (Uniscribe on Windows, Pango on Linux, Core Text on macOS) still do for you.

<!-- ANECDOTE: Chris, add a real story about a theme or icon that looked right on one OS and wrong under high-contrast or dark mode -->


## The token model

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Theme tokens on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_theme.png)](../../docs/screenshots/windows/widgets/gui_widget_theme.png)<br><sub>Win32 Native</sub> | [![Theme tokens on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_theme.png)](../../docs/screenshots/macos/widgets/gui_widget_theme.png)<br><sub>Cocoa AppKit</sub> | [![Theme tokens on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_theme.png)](../../docs/screenshots/linux/widgets/gui_widget_theme.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 12.1: Theme demonstration rendered across Windows Win32, macOS Cocoa, and Linux GTK4 controls (gui_widget_theme).* 

`crates/native-gui-core/src/theme.rs` defines a **fully resolved theme**: no variables, no cascade, no
lookup indirection — just the values your code uses directly.

```rust
pub struct Theme {
    pub mode: ThemeMode,          // Light | Dark
    pub colors: ThemeColors,
    pub spacing: ThemeSpacing,    // xs, sm, md, lg, xl   (logical px)
    pub typography: ThemeTypography, // body/label/title/heading sizes (points)
}
```

The color token set is deliberately small — eight roles, which is enough for
application chrome and small enough to stay coherent:

| Token | Light value (built-in) | Role |
|---|---|---|
| `background` | `#F6F6F6` | window/workspace background |
| `surface` | `#FFFFFF` | cards, panels, input surfaces |
| `text` | `#1F1F1F` | primary text |
| `text_muted` | `#6B6B6B` | secondary text |
| `accent` | `#0B5CAB` | selection, links, focus outlines |
| `border` | `#D0D0D0` | separators, borders |
| `warning` | `#B46A00` | warning severity |
| `error` | `#B02A2A` | error severity |

`Theme::dark` provides the matching dark palette (`#1E1E1E` background, `#252525`
surface, light text, a brighter accent). Both are `const`-like plain values you can
construct, compare, and — if your product has a brand palette — clone and modify:

```rust
use native_gui::{Theme, Color};

let mut theme = Theme::light();
theme.colors.accent = Color::rgb(0x7A, 0x1F, 0x89);   // your brand
ui.set_theme(theme)?;
```

For low-vision users, `Theme::high_contrast(preset)` returns one of four built-in
high-contrast token sets: `HighContrastPreset::BlackOnWhite`, `WhiteOnBlack`,
`Desert`, and `NightSky`. They are modeled on the Windows contrast themes and GTK's
`HighContrast`/`HighContrastInverse`. Unit tests check every foreground token
against `background` and `surface` at WCAG 2.1 AAA (at least 7:1). Desktop backends
observe OS high-contrast state through the `ThemeCapabilities::high_contrast_detection`
capability: query `ui.system_high_contrast` to read the platform state (Windows
`SPI_GETHIGHCONTRAST`, Linux/GNOME `a11y.interface high-contrast` settings, or macOS
`NSWorkspace.accessibilityDisplayShouldIncreaseContrast`), or offer high-contrast presets as
an explicit user setting.

Spacing and typography scales are similarly direct (`ThemeSpacing { xs, sm, md, lg,
xl }`, `ThemeTypography { body_size, label_size, title_size, heading_size }`); use
them in your layout code instead of magic numbers and a rebrand becomes a
three-line diff.

## Applying themes

Five calls form the theming surface:

```rust
ui.set_theme(theme)?;                       // resolve and apply a full theme
ui.set_theme_mode(ThemeMode::Dark)?;        // convenience: built-in light/dark
ui.set_theme_override(widget, ThemeOverride { .. })?;  // per-widget override
ui.clear_theme_overrides(widget)?;          // back to the active theme
ui.theme();                                 // &Theme — the active tokens
```

None of these silently succeed where the lane cannot honor them: the `Backend`
defaults return `UnsupportedCapability("theme")` / `("theme override")`, and the
`Ui` records changes to `self.theme_overrides` and active themes only on backend
acceptance. Application code should therefore treat theme application as a **best-effort
enrichment**, not a structural truth: your layout and text must remain usable under
the platform's own styling when a lane declines.

> **Honesty.** Native theme application is implemented across all desktop backends (Win32,
> GTK4, Cocoa) and verified in Mock tests. Each desktop backend implements `set_theme`
> through native OS primitives:
> - **Win32:** Paints control backgrounds and text via `WM_CTLCOLOR*` brushes, window class backgrounds, and DWM immersive dark mode (`DWMWA_USE_IMMERSIVE_DARK_MODE`).
> - **GTK4:** Injects dynamic CSS rules through a custom `gtk::CssProvider` and updates Adwaita light/dark settings.
> - **Cocoa:** Sets `NSAppearance` (`NSAppearanceNameAqua` / `NSAppearanceNameDarkAqua`) on `NSApp` and top-level `NSWindow`s and updates view backgrounds.
> - **Mock:** Records active theme and override tokens in memory for headless assertions.
>
> Win32, GTK4, Cocoa, and Mock report `ThemeCapabilities::all`. Third-party or custom backends that decline theme support return typed refusals (`UnsupportedCapability("theme")`) without mutating the caller's model.

### Following the system

Users change their OS theme; good applications notice. The library models this as a
capability plus an event:

```rust
let caps = ui.theme_capabilities();
if caps.system_detection {
    if let Some(mode) = ui.system_theme_mode() {
        ui.set_theme_mode(mode)?;
    }
}
```

- `ThemeCapabilities { system_detection, change_events, high_contrast_detection }` — a report of what
  the lane can do; a backend that cannot observe the OS preference reports
  `none`.
- `ThemeChanged { mode }` — arrives when the OS preference *transitions* (backends
  de-duplicate, so you get one event per real change). It is **informational**: the
  active `Theme` is unchanged until *you* decide to follow it. That separation is
  deliberate — an app with a brand-fixed palette should be able to ignore system
  theme changes without fighting the framework.

The recommended follow-the-system pattern: read `system_theme_mode` at startup,
react to `ThemeChanged` by calling `set_theme_mode`, and keep a user override ("use
dark mode") that simply stops responding to the event. Three small pieces of state,
no framework policy imposed.

## Styling that exists per widget today

Beyond the token system, one styling primitive is fully shared and worth using with
open eyes: **background colors**.

```rust
ui.set_background_color(header, Color::rgb(0xE8, 0xE8, 0xE8))?;
```

This is also the chapter's best example of a *documented platform difference*:

> **Platform note.** Win32 paints child controls via `WM_CTLCOLOR*` handlers that
> return a brush attached to the control (a `NATIVE_GUI_BG_BRUSH` window property, freed on
> destroy), while GTK paints via CSS. The result: identical intent, slightly
> different results in areas the platform computes itself — borders, focus rings,
> disabled state tinting. Keep examples and apps tolerant of per-backend rendering
> differences; the repository's own widget example
> (`gui_widget_background_colors`) is written to be.

The library's brand guidance (`docs/business/brand-guidelines.md`) is the same advice applied
to product work: pick token-level colors, expect the platform to own the details it
owns, and verify visually per lane (Chapter 25 is that process).

The repository uses one gear-window mark across its logo assets and Example
Browser. `docs/screenshots/brand/mark.svg` is the canonical artwork; the
Example Browser's `apps/native-gui-examples/examples/assets/native_gui_mark.png` is its 96px raster version.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Background colors on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_background_colors.png)](../../docs/screenshots/windows/widgets/gui_widget_background_colors.png)<br><sub>Win32 Native</sub> | [![Background colors on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_background_colors.png)](../../docs/screenshots/macos/widgets/gui_widget_background_colors.png)<br><sub>Cocoa AppKit</sub> | [![Background colors on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_background_colors.png)](../../docs/screenshots/linux/widgets/gui_widget_background_colors.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 12.2: Dynamic background color customization across container and control hierarchy across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_background_colors).*

## Stock art: the icon story

Icons are the second styling question every app hits. `crates/native-gui-core/src/artprov.rs` answers it
with a two-tier provider.

### The portable tier

**Forty roles** resolve to **library-owned, deterministic art** on every backend.
The original action set is `IconRole::New`, `Open`, `Save`, `Close`, `Delete`, `Copy`,
`Paste`, `Undo`, `Redo`, `Refresh`, `Search`, `Preferences`, `Home`, `Folder`,
`File`, `Information`, `Warning`, `Error`, `Question`, `Help`, `Play`, `Stop`,
`NavigateBack`, `NavigateForward`, `NavigateUp`, `Application`; the formatting set
added for the MarkPad editor is `FormatBold`, `FormatItalic`, `FormatStrikethrough`,
`FormatCode`, `FormatHeading`, `ListBulleted`, `ListNumbered`, `ListTask`, `Quote`,
`InsertLink`, `InsertImage`, `InsertTable`, `InsertRule`, and `ThemeToggle`:

```rust
let icon = ui.stock_icon(IconRole::Save, IconSize::Small);        // 16 logical px
let big = ui.stock_icon_at_scale(IconRole::Warning, IconSize::Large, 2); // 32px @2x
```

- **DPI variants**: `IconSize::Small` (16 logical px) and `IconSize::Large`
  (32 logical px), rasterized at an integer `scale` for 1x/2x/3x displays.
- **Theme-aware palette**: the same role yields different pixels under light and dark
  themes (severity roles use `warning`/`error`, actions use `accent`, structure uses
  `text`, cut-outs use `surface`).
- **Deterministic**: no fonts, no external assets, no network — the same role, size,
  scale, and theme yield identical bytes everywhere. That is what makes the art
  testable (the repository asserts exact pixel content in tests).

### The native tier

`ui.native_stock_icon(role, size)` asks the *lane* for an OS-provided icon: Win32
resolves the severities and the object/action roles (folder, file, delete, search,
help, preferences) through `SHGetStockIconInfo` shell stock icons — with the
legacy `IDI_QUESTION` resource covering the one role the shell id set does not —
GTK looks roles up in the icon theme and falls back to the `-symbolic` rendition
where a theme ships only that, and Cocoa resolves SF Symbols on macOS 11+ with
`NSImageName*` assets as the pre-11 fallback. And here, the machinery is at
its sharpest:

- A lane without a native mapping returns `UnsupportedCapability` — it does **not**
  fabricate art or return a placeholder.
- `art_capabilities` reports what the lane really supports, so you can *choose*
  the tier per app: portable art for identical branding everywhere, native art for
  maximum platform fidelity, or portable-with-native-fallback.

```rust
use native_gui::{ArtCapabilities, IconRole, IconSize};

let art: ArtCapabilities = ui.art_capabilities();
let icon = if art.native_icons {
    ui.native_stock_icon(IconRole::Warning, IconSize::Small)?
} else {
    ui.stock_icon(IconRole::Warning, IconSize::Small)
};
```

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Stock art provider on Windows Win32](../../docs/screenshots/windows/widgets/gui_artprov.png)](../../docs/screenshots/windows/widgets/gui_artprov.png)<br><sub>Win32 Native</sub> | [![Stock art provider on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_artprov.png)](../../docs/screenshots/macos/widgets/gui_artprov.png)<br><sub>Cocoa AppKit</sub> | [![Stock art provider on Linux GTK4](../../docs/screenshots/linux/widgets/gui_artprov.png)](../../docs/screenshots/linux/widgets/gui_artprov.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 12.3: Stock art provider resolving small/large raster variants and theme palettes across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_artprov).*

### Putting icons into a UI

Icons are pixels, not widgets — and the shared model has three pixel paths. For an
`Image` widget, `StockIcon::to_bmp` materializes the icon into a bitmap the
`Image` widget can display (until typed image resources accept pixels directly).
For custom-drawn surfaces, Chapter 14's canvas is the other path. The repository's
`gui_artprov` and `mock_artprov` examples show the full round trip, including the
per-theme rendering checks.

Buttons take the third path: `Ui::set_icon(widget_id, Some(role))` renders a role
beside a `Button` or `FileChooserDialog` label — and `None` clears it. The role is
model data (`WidgetSpec.icon`, guarded by the `ButtonIcon` applicability row), so
every lane composes it natively: GTK builds an image-plus-label child (and
recomposes it when the label changes), Win32 attaches the DPI-scaled raster as a
one-image `ILC_COLOR32` list through `Button_SetImageList` (the v6 mapping that
keeps the caption, with a typed refusal where the control cannot draw one), and
Cocoa resolves the role through the same SF-Symbols/named-asset path as
`native_stock_icon` onto `NSButton.image`. The icon is always additive — the label stays the accessible
name — a wrong kind reports the typed `UnsupportedWidget("set_icon")` instead of
dropping the call, and a role AppKit cannot resolve fails with the same typed
capability error as `native_stock_icon`. Cocoa toolbar tools use this same resolver,
so their SF Symbol roles are attached as actual `NSToolbarItem` images rather than
being limited to the smaller legacy named-image set.

```rust
// The notepad's file row: native art on the two most common actions.
ui.set_icon(open_btn, Some(IconRole::Open)).expect("open icon");
ui.set_icon(save_btn, Some(IconRole::Save)).expect("save icon");
```

The CSV workbench (`apps/native-gui-examples/examples/common/csv_editor/shell.rs`) is the app-scale
reference for this path: one `button_icons` table binds a role to all fourteen
art-capable commands in its toolbar rows — `Open` for the file chooser, `Save` for
the filtered export, `NavigateBack`/`NavigateForward` for paging, `Search` for the
filter, `Refresh` for the view reset, `Undo`/`Redo`/`Copy`/`Paste` for the edit
row, and `InsertTable`/`Play`/`ListNumbered`/`ListTask` for the import
confirmation, cell apply, column sort, and validation buttons. The shell applies
the table after `render`, tolerates a lane that reports `UnsupportedCapability`
with a single note in its status line rather than a failed build, and the headless
`mock_csv_editor` walkthrough asserts every role against both the shared `WidgetSpec`
and the backend's own record.

## Localization and internationalization

Text reaches users; locales change it. The shared model includes a deliberately
small localization layer (`crates/native-gui-core/src/i18n.rs`, CAP-003) so every application does not
invent one:

- **Locale** — `Locale::parse("de_AT")` normalizes to `de-at` (lowercased, `_`→`-`)
  and exposes `tag`, `language`, and `region`; empty input becomes `und`.
- **Catalogs** — `MessageCatalog` stores simple strings and plural forms keyed by
  message key (`insert`, `insert_plural`).
- **The localizer** — `Localizer::new(default)` plus `add_catalog(locale, catalog)`;
  lookups go through `tr(key)` and `trn(key, count)`. Resolution walks a fixed
  fallback chain — exact tag → language → app default (exact → language) → the key
  itself — and **missing keys are recorded (`missing_keys`), never panics**: a
  localization bug degrades to visible keys, not a crash.
- **Plurals** — `PluralCategory` with deterministic CLDR-lite selection across
  cardinal and ordinal domains.
- **Formatting** — `format_number` groups and separates per locale (`de`/`es`/
  `it`/`pt`/`ru`/`pl` use `.` and `,`; `fr` groups with a space; English-style
  locales use `,` and `.`). The module documents its data as fixture-quality:
  portable and deterministic for tests and examples, not a full resource-format
  implementation.
- **Runtime switching** — `set_locale` returns whether the locale changed; your
  application re-renders the strings it owns from the new lookups.

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::i18n::{Locale, Localizer, MessageCatalog, PluralCategory};

let mut catalog = MessageCatalog::new();
catalog.insert("app.title", "Notizen");
catalog.insert_plural(
    "files.count",
    &[(PluralCategory::One, "{n} Datei"), (PluralCategory::Other, "{n} Dateien")],
);

let mut l10n = Localizer::new(Locale::parse("en"));
l10n.add_catalog(Locale::parse("de"), catalog);
l10n.set_locale(Locale::parse("de-at"));

assert_eq!(l10n.tr("app.title"), "Notizen");        // exact tag → language fallback
assert_eq!(l10n.trn("files.count", 3), "3 Dateien"); // plural selection + {n}
assert_eq!(l10n.tr("missing.key"), "missing.key");    // recorded, not a panic
assert!(l10n.missing_keys().iter().any(|k| k == "missing.key"));
```

### Deterministic CLDR plural rules: beyond the two-form case

Most UI libraries reduce pluralization to a binary check: if `count == 1`, use singular;
otherwise, use plural. For English and Germanic languages, this simple heuristic barely suffices.
For global software, it produces grammatically offensive text:

- In **French**, zero is singular: *0 fichier ouvert*, not *0 fichiers ouverts*.
- In **Slavic languages** (Russian, Polish, Ukrainian), nouns inflect based on integer modulo
  cycles: numbers ending in 1 take one form, 2 through 4 take another form, and 5 through 20
  take a third form. Furthermore, Polish and East Slavic disagree on compound numbers like 21
  and 101: 21 is `Many` in Polish (*21 plików*), but `One` in Russian (*21 файл*).
- In **Arabic**, nouns possess six grammatical number forms: zero, one, two (dual), few, many,
  and other.

To handle these linguistic realities deterministically without pulling in the entire 40 MB
Unicode CLDR database, `crates/native-gui-core/src/i18n.rs` implements a **CLDR-lite plural engine**
(`PluralCategory::Zero`, `One`, `Two`, `Few`, `Many`, `Other`).

#### Cardinal plural selection rules

The table below documents the exact mathematical classification applied by `plural_category(locale, count)`:

| Language Family | Locales | Categories Used | Classification Logic |
|---|---|---|---|
| **Germanic & Romance** | `en`, `de`, `nl`, `es`, `it`, `pt`, `sv` | `One`, `Other` | count = 1 selects `One`; otherwise `Other`. |
| **French** | `fr` | `One`, `Other` | count <= 1 selects `One` (0 and 1 are singular); otherwise `Other`. |
| **West Slavic (Polish)** | `pl` | `One`, `Few`, `Many` | count = 1 selects `One`;<br>last digit 2–4 and last two digits not 12–14 selects `Few`;<br>otherwise `Many` (21, 101 are `Many`). |
| **East Slavic** | `ru`, `uk` | `One`, `Few`, `Many` | last digit 1 and last two digits not 11 selects `One` (21, 101 are `One`);<br>last digit 2–4 and last two digits not 12–14 selects `Few`;<br>otherwise `Many` (0, 5–20, 25–30 are `Many`). |
| **Semitic (Arabic)** | `ar` | `Zero`, `One`, `Two`, `Few`, `Many`, `Other` | count = 0 selects `Zero`;<br>count = 1 selects `One`;<br>count = 2 selects `Two`;<br>last two digits 3–10 selects `Few`;<br>last two digits 11–99 selects `Many`;<br>otherwise `Other` (100, 101, 102, 200, …). |
| **East Asian & Isolates** | `ja`, `zh`, `ko`, `th`, `vi` | `Other` | No grammatical plural distinction; unconditionally `Other`. |
| **Default / Fallback** | *all other tags* | `Other` | Unconditionally `Other`. |

#### Ordinal plural selection rules

Ordinal numbers (*1st*, *2nd*, *3rd*, *4th*) follow different rules than cardinal
counts. Full English grammar gives 1, 21, and 31 the suffix *-st*, 2, 22, and 32 *-nd*,
3, 23, and 33 *-rd*, and everything else *-th* — but, as the table shows, the library's
"lite" rule for English only covers the first three.

The `ordinal_category(locale, count)` function resolves ordinal forms:

| Language | Categories Used | Ordinal Classification Logic |
|---|---|---|
| `en` | `One`, `Two`, `Few`, `Other` | exactly 1 selects `One` (*1st*); exactly 2 selects `Two` (*2nd*); exactly 3 selects `Few` (*3rd*); everything else selects `Other`, **including 21, 22, and 23**. If you show ordinals above 20, add the last-digit rule yourself. |
| `fr` | `One`, `Other` | count = 1 selects `One` (*1er*); otherwise `Other` (*2e*, *3e*). |
| `ar` | `One`, `Two`, `Few`, `Many`, `Other` | Ordinals never select `Zero` (there is no "0th" in Arabic grammar). count = 1 selects `One`; count = 2 selects `Two`; last two digits 3–10 selects `Few`; last two digits 11–99 selects `Many`; otherwise `Other`. |

When creating catalog entries for plurals, you provide a slice of `(PluralCategory, &str)` pairs.
If a specific category is omitted in the catalog, lookup degrades safely to `PluralCategory::Other`.
A form the locale's rule never selects is simply never used — English, for example, never
selects `Zero`, so the first line below only matters for a locale such as Arabic:

```rust
catalog.insert_plural(
    "items.remaining",
    &[
        (PluralCategory::Zero, "No items remaining"),
        (PluralCategory::One, "One item remaining"),
        (PluralCategory::Few, "{n} items remaining (few)"),
        (PluralCategory::Other, "{n} items remaining"),
    ],
);
```

### Bidirectional text (BiDi) and RTL layout

Right-to-left (RTL) languages—principally Arabic (`ar`), Hebrew (`he`), Persian/Farsi (`fa`),
and Urdu (`ur`)—introduce two distinct layout challenges:
1. **String-level BiDi spillover** when embedding LTR tokens (numbers, file paths, URLs) in RTL sentences.
2. **Container layout mirroring** where flexbox rows, toolbar items, and column orders flip horizontally.

#### Detecting RTL locales

The helper `is_rtl_locale(locale: &Locale) -> bool` inspects the primary language subtag:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::i18n::{Locale, is_rtl_locale};

let ar = Locale::parse("ar-EG");
let en = Locale::parse("en-US");

assert!(is_rtl_locale(&ar));
assert!(!is_rtl_locale(&en));
```

#### The BiDi spillover hazard and directional isolation

The Unicode Bidirectional Algorithm (UBA, UAX #9) uses character directionality properties to
reorder glyphs. When neutral characters (spaces, slashes, punctuation) or numbers appear at the
boundary between RTL and LTR text, the algorithm can produce inverted or scrambled output.

Consider an Arabic status message embedding a Unix file path:
`تم حفظ الملف في /home/user/notes.txt بنجاح` ("File saved in /home/user/notes.txt successfully").
Without explicit directional isolation, the slashes and ASCII text bleed into the Arabic run,
reordering the path into `notes.txt/user/home/`.

To solve this, `crates/native-gui-core/src/i18n.rs` provides `isolate_text(locale: &Locale, text: &str) -> String`. It wraps
the text span in Unicode directional isolates:
- **Right-to-Left Isolate (RLI, `U+2067`)** when the locale is right-to-left, otherwise
  **Left-to-Right Isolate (LRI, `U+2066`)**, at the start.
- **Pop Directional Isolate (PDI, `U+2069`)** at the end.

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::i18n::{Locale, isolate_text};

let ar = Locale::parse("ar");
let filename = "budget_2026.csv";
let isolated_name = isolate_text(&ar, filename);

// The embedded filename will not scramble adjacent Arabic punctuation:
let status = format!("تم حفظ الملف {isolated_name} بنجاح");
```

An isolate makes the enclosed text behave like a sealed box during bidi reordering:
its characters are arranged on their own and cannot leak into, or pull in, the words
around it.

#### Container layout and flexbox mirroring

In a complete RTL user interface, container geometry mirrors:
- Main-axis flex rows flow from right to left.
- Close buttons on tabs and windows sit at the top-left rather than top-right.
- Hierarchy tree indents start from the right margin.

The library maintains a clear separation between **application layout** and **toolkit controls**:
- The owned flexbox layout engine computes logical geometry and does not flip itself.
  For RTL layouts, your containers set `FlexDirection::RowReverse` (or mirror explicit
  start/end margins) when `is_rtl_locale` says so.
- Native window mirroring is not wired up at the tracked version: the backends do not
  set Win32's `WS_EX_LAYOUTRTL`, GTK's widget text direction, or AppKit's
  user-interface layout direction for you. Text *inside* a control is still shaped
  right-to-left by the platform; it is the arrangement of controls that you mirror
  yourself.

### The text shaping boundary: library vs. host platform

In GUI architecture reviews, one question dominates the typography discussion: the
**text shaping boundary** — where does the portable abstraction end, and where does
the host operating system take responsibility?

```mermaid
flowchart TD
    subgraph CORE ["Application & Native GUI Core"]
        C1["UTF-8 String Memory Buffers"]
        C2["Catalog Lookup (tr / trn)"]
        C3["Directional Isolates (RLI / LRI / PDI via isolate_text)"]
        C4["CLDR-Lite Plural Category Resolution"]
        C5["Locale Tag Parsing & Fallback Chains"]
        C1 --- C2 --- C3 --- C4 --- C5
    end

    subgraph OS ["Host OS Typography Substrates"]
        subgraph ENGINES ["Platform Text Engines"]
            W["Windows Win32<br/><b>GDI / Uniscribe</b>"]
            L["Linux GTK4<br/><b>Pango + HarfBuzz</b>"]
            M["macOS AppKit<br/><b>CoreText</b>"]
        end
        O1["Complex Glyph Shaping & Cursive Connections (Arabic, Urdu)"]
        O2["OpenType Ligature Substitution (fi, fl, calt, liga)"]
        O3["BiDi Reordering & Line Breaking (UAX #9, UAX #14)"]
        O4["Subpixel Font Antialiasing (ClearType, FreeType, Quartz)"]
        O5["System Font Fallback Cascades (No Tofu Squares)"]
        ENGINES --> O1
        O1 --- O2 --- O3 --- O4 --- O5
    end

    CORE ==>|FFI Boundary: Native UTF-8 / UTF-16 / CFString| OS
```
*Figure 12.4: The text shaping boundary between Native GUI and the host platform engines.*

#### Why Native GUI does not link HarfBuzz or ICU4X

Cross-platform UI toolkits written in Rust often bundle libraries like `harfbuzz-sys`,
`cosmic-text`, or `icu4x`. While bundling ensures identical software rasterization across
platforms, it introduces severe liabilities for a native-controls architecture:

1. **Binary size**: shaping engines and Unicode data tables add megabytes to every
   executable. By contrast, the repository's single-window Windows example builds to
   about 0.66 MiB in release mode (`docs/benchmarks/benchmark-results.md`).
2. **Memory duplication**: The host operating system already retains multi-megabyte glyph caches
   and OpenType layout tables in memory. A bundled engine duplicates these tables in user-space
   RAM, bloating resident set size (RSS).
3. **Visual incoherence**: Bundled software rasterizers use FreeType or custom shaders that
   differ noticeably in subpixel antialiasing and hinting from the platform's native text
   (ClearType on Windows, Quartz font smoothing on macOS). Native buttons drawn with
   alien-rasterized text destroy the native look and feel.

So the split is simple:
**`Native GUI` is responsible for text semantics, catalog lookup, and directional isolation;
the host operating system is responsible for glyph shaping, ligatures, and font fallback.**

- On **Windows**, text pushed to native controls (`SetWindowTextW`, `DrawTextW`) is laid out by
  GDI with Uniscribe doing the complex-script work. Cursive Arabic letters join, Devanagari
  conjuncts form, and ClearType smooths the glyph edges.
- On **Linux**, GTK4 routes label and text rendering through **Pango**, which invokes **HarfBuzz**
  for OpenType layout and FreeType/Cairo for rasterization.
- On **macOS**, AppKit controls route text through **CoreText**, which handles dynamic script
  analysis, Apple Color Emoji embedding, and typographic baseline alignment.

### Font fallback chains and glyph coverage

When an application displays text containing characters absent from the primary UI font
(for example, rendering Japanese kanji 漢字 or Arabic مرحبا while using `Segoe UI` or `Helvetica`),
the system must locate an installed font that contains the required glyphs.

If font fallback fails, the user sees unrenderable "tofu" boxes (empty squares or question marks).

Because `Native GUI` relies on native controls and OS typography, your application
inherits the host operating system's **font fallback cascade**. The lists below are
typical defaults, not guarantees — the installed fonts and OS version decide:

#### Windows fallback cascade
1. Primary font (e.g. `Segoe UI`, at the size `ThemeOverride::FontSize` sets).
2. `Segoe UI Symbol` (mathematical operators, technical symbols).
3. Script-specific system fallbacks:
   - Japanese: `Meiryo` / `Yu Gothic`
   - Simplified Chinese: `Microsoft YaHei`
   - Traditional Chinese: `Microsoft JhengHei`
   - Korean: `Malgun Gothic`
   - Arabic & Farsi: `Segoe UI` (Arabic glyphs) / `Arabic Typesetting`
   - Indic scripts: `Nirmala UI`
   - Thai: `Leelawadee UI`
4. Global fallback: `Tahoma` / `Arial Unicode MS` / `Segoe UI Emoji`.

#### Linux (Fontconfig) fallback cascade
Linux distributions configure font fallback through `/etc/fonts/fonts.conf`:
1. Primary font (e.g. `Cantarell` on GNOME, `Ubuntu` on Ubuntu, `Adwaita Sans`).
2. Preferred fallback: `Noto Sans` (Google's comprehensive pan-Unicode typeface family:
   `Noto Sans CJK`, `Noto Sans Arabic`, `Noto Sans Devanagari`).
3. Secondary fallback: `DejaVu Sans` / `FreeSans`.
4. Color emoji: `Noto Color Emoji`.

#### macOS (CoreText) fallback cascade
Apple's CoreText maintains internal font cascade lists linked to `.AppleSystemUIFont` (San Francisco):
1. Primary font: `San Francisco` (`.SF NS Text` / `.SF NS Display`).
2. Script-specific fallbacks:
   - Chinese: `PingFang SC` / `PingFang TC`
   - Japanese: `Hiragino Sans`
   - Korean: `Apple SD Gothic Neo`
   - Arabic: `Geeza Pro`
   - Devanagari: `Kohinoor Devanagari`
   - Thai: `Thonburi`
3. Global emoji: `Apple Color Emoji`.

#### Safe font configuration for developers

When configuring custom typography through `FontDescriptor` (or using `FontDialog`),
`family` holds **one** family name, not a CSS-style list. Pick a family that exists on
the platform you are running on, and let the cascade above cover missing glyphs:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::pickers::{FontDescriptor, FontWeight};

// One family per descriptor; choose it per platform if you need to.
let family = if cfg!(target_os = "windows") {
    "Segoe UI"
} else if cfg!(target_os = "macos") {
    "Helvetica Neue"
} else {
    "Cantarell"
};
let font = FontDescriptor {
    family: family.to_owned(),
    size_pt: 11.0,
    weight: FontWeight::Regular,
    italic: false,
};
```

The platform's fallback then fills in characters your chosen font lacks. That works
well for scripts with an installed system font; it cannot conjure a glyph no
installed font has, so test with real text in every script you ship.

### Complete worked example: building an internationalized status dialog

Here is a complete, runnable example demonstrating how to combine `Localizer`, `MessageCatalog`,
CLDR cardinal plurals, number formatting, and BiDi isolation in a native application:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::i18n::{
    isolate_text, is_rtl_locale,
    Locale, Localizer, MessageCatalog, PluralCategory,
};

fn build_localization_engine() -> Localizer {
    let mut en = MessageCatalog::new();
    en.insert("dialog.title", "File Transfer Progress");
    en.insert_plural(
        "transfer.status",
        &[
            (PluralCategory::Zero, "No files transferred yet"),
            (PluralCategory::One, "{n} file transferred ({bytes} bytes)"),
            (PluralCategory::Other, "{n} files transferred ({bytes} bytes)"),
        ],
    );

    let mut ar = MessageCatalog::new();
    ar.insert("dialog.title", "تقدم نقل الملفات");
    ar.insert_plural(
        "transfer.status",
        &[
            (PluralCategory::Zero, "لم يتم نقل أي ملفات بعد"),
            (PluralCategory::One, "تم نقل ملف واحد ({bytes} بايت)"),
            (PluralCategory::Two, "تم نقل ملفين اثنين ({bytes} بايت)"),
            (PluralCategory::Few, "تم نقل {n} ملفات ({bytes} بايت)"),
            (PluralCategory::Many, "تم نقل {n} ملفاً ({bytes} بايت)"),
            (PluralCategory::Other, "تم نقل {n} ملف ({bytes} بايت)"),
        ],
    );

    let mut l10n = Localizer::new(Locale::parse("en"));
    l10n.add_catalog(Locale::parse("ar"), ar);
    l10n
}

pub fn render_status_message(l10n: &mut Localizer, count: i64, bytes: i64, filename: &str) -> String {
    let locale = l10n.locale().clone();
    let formatted_bytes = l10n.format_number(bytes as f64, 0);
    let isolated_file = isolate_text(&locale, filename);

    // 1. Resolve pluralized template based on exact count and active locale rules
    let template = l10n.trn("transfer.status", count);

    // 2. Substitute parameters safely
    let status = template
        .replace("{n}", &count.to_string())
        .replace("{bytes}", &formatted_bytes);

    // 3. Format complete sentence with directional isolation
    if is_rtl_locale(&locale) {
        format!("{status}: {isolated_file}")
    } else {
        format!("{status} -> {isolated_file}")
    }
}

fn main() {
    let mut l10n = build_localization_engine();
    let status = render_status_message(&mut l10n, 1, 1024, "document.txt");
    assert!(status.contains("1 file transferred (1,024 bytes)"));
}
```

> **Honesty.** The portable model (`Locale`, `MessageCatalog`, `Localizer`, `plural_category`,
> `ordinal_category`, `format_number`, `isolate_text`) is fully implemented in `crates/native-gui-core/src/i18n.rs`
> and verified by headless functional tests today. The rules are deliberately "lite":
> they cover the locales in the tables above, not all of CLDR. Platform *resource bundle* integration
> (such as parsing binary `.mo` files or Windows `.rc` string tables) is deliberately not part of
> the core library; applications parse or link their own resources and populate `MessageCatalog`
> directly.

## Summary

You now have a token system that respects the OS without surrendering your brand:

- `Theme` is a resolved token set: eight colors, a spacing scale, a typography
  scale; `Theme::light`/`Theme::dark` are the built-ins, and tokens are plain
  values you can redesign for your brand.
- Apply with `set_theme`/`set_theme_mode`; overrides are per-widget and clearable;
  lanes that cannot honor them return `UnsupportedCapability`, so treat theming as
  enrichment, not structure.
- System following is capability-gated (`ThemeCapabilities`) and event-driven
  (`ThemeChanged`); the event is informational — the app decides to follow.
- Background colors are the one fully shared per-widget styling primitive; Win32
  paints via `WM_CTLCOLOR*` brushes, GTK via CSS — expect platform-owned details to
  differ.
- Stock art: 40 roles, two sizes, integer scales, theme-aware palettes, deterministic
  bytes on every backend; native OS icons are an optional, capability-reported,
  refusal-on-absence tier (Win32 shell stock icons, GTK theme lookup with symbolic
  fallbacks, Cocoa SF Symbols with named-asset fallbacks). Buttons and file-chooser
  dialogs compose the art beside their label through `set_icon`; the CSV workbench
  applies one role table to its whole command surface.
- "Supported" always means what the capability report says — read it, don't assume
  it.

## Try it

1. Build the same window twice: once with `Theme::light`, once with a brand
   palette (change `accent` and `background`). If your lane reports theme
   application unsupported, catch the error path and note what the platform does by
   default — that is the degradation behavior you must design for.
2. Render `IconRole::Warning` in both themes at `Small` scale 1 and 2. Compare the
   bytes (the repository's art provider tests do) and confirm the theme changed the
   pixels.
3. Subscribe your app to `ThemeChanged` and log transitions. On a lane without
   `change_events`, verify your startup-time `system_theme_mode` fallback is what
  keeps the app in sync.

*Sources:* narrative backlog refs: `B-097`;
 `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/i18n.rs`, `crates/native-gui-core/src/ui.rs` (theme/art
APIs), `apps/native-gui-examples/examples/gui_widget_theme.rs`, `apps/native-gui-examples/examples/gui_artprov.rs`,
`apps/native-gui-examples/examples/mock_artprov.rs`, `apps/native-gui-examples/examples/common/csv_editor/shell.rs` (button art), `apps/native-gui-examples/examples/mock_i18n.rs`, `docs/business/brand-guidelines.md`.

**Next:** [Chapter 13 — Data Widgets: Lists, Trees, and Grids](ch-13-data-widgets.md) →
