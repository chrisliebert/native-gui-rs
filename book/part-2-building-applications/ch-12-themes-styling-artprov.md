# Chapter 12 — Themes, Styling, and Stock Art

Every native-controls application faces the same styling question: how much do you
style, and how much do you leave to the platform? Style too little and your app looks
unfinished next to the OS; style too much and you fight every platform's design
language simultaneously. The library's answer is a token system — a small, resolved
set of colors, spacing, and typography — plus per-widget overrides, plus a stock icon
provider with a portable tier and an optional native tier. This chapter covers all
three, and states exactly where native support stands today.

**In this chapter:**

- The token model: `Theme`, `ThemeColors`, `ThemeSpacing`, `ThemeTypography`.
- Light and dark built-ins; `ThemeMode` and follow-the-system detection.
- Applying themes and overrides: `set_theme`, `set_theme_mode`, `set_theme_override`.
- Capability reporting: `ThemeCapabilities` and the `ThemeChanged` event.
- Per-widget styling that exists today: background colors and platform notes.
- Stock art: 26 roles, DPI and scale variants, portable vs native tiers.
- The localization model (`src/i18n.rs`): locales, catalogs, plurals, portable
  formatting.

## The token model

![Theme tokens applied to native controls on Windows](../../docs/screenshots/windows/widgets/gui_widget_theme.png)
*Figure 12.1: Theme demonstration rendered through Windows Win32 controls (gui_widget_theme).* 

`src/theme.rs` defines a **fully resolved theme**: no variables, no cascade, no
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

`Theme::dark()` provides the matching dark palette (`#1E1E1E` background, `#252525`
surface, light text, a brighter accent). Both are `const`-like plain values you can
construct, compare, and — if your product has a brand palette — clone and modify:

```rust
use native_gui_rs::{Theme, Color};

let mut theme = Theme::light();
theme.colors.accent = Color::rgb(0x7A, 0x1F, 0x89);   // your brand
ui.set_theme(theme)?;
```

Spacing and typography scales are similarly direct (`ThemeSpacing { xs, sm, md, lg,
xl }`, `ThemeTypography { body_size, label_size, title_size, heading_size }`); use
them in your layout code instead of magic numbers and a rebrand becomes a
three-line diff.

## Applying themes

Four calls form the theming surface:

```rust
ui.set_theme(theme)?;                       // resolve and apply a full theme
ui.set_theme_mode(ThemeMode::Dark)?;        // convenience: built-in light/dark
ui.set_theme_override(widget, ThemeOverride { .. })?;  // per-widget override
ui.clear_theme_overrides(widget)?;          // back to the active theme
ui.theme();                                 // &Theme — the active tokens
```

None of these silently succeed where the lane cannot honor them: the `Backend`
defaults return `UnsupportedCapability("theme")` / `("theme override")`. Application
code should therefore treat theme application as a **best-effort enrichment**, not a
structural truth: your layout and text must remain usable under the platform's own
styling when a lane declines.

> **Honesty.** Native theme application per lane (GTK CSS, Win32 brushes/colors,
> Cocoa appearance) is tracked under `B-230`; the shared token model, overrides, and
> the capability queries are implemented and testable on Mock today. Chapter 22
> shows how to read the capability matrix for exactly this kind of partial
> capability.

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

- `ThemeCapabilities { system_detection, change_events }` — an honest report of what
  the lane can do; a backend that cannot observe the OS preference reports
  `none()`.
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
> return a brush attached to the control (a `NGRS_BG_BRUSH` window property, freed on
> destroy), while GTK paints via CSS. The result: identical intent, slightly
> different results in areas the platform computes itself — borders, focus rings,
> disabled state tinting. Keep examples and apps tolerant of per-backend rendering
> differences; the repository's own widget example
> (`gui_widget_background_colors`) is written to be.

The library's brand guidance (`docs/business/brand-guidelines.md`) is the same advice applied
to product work: pick token-level colors, expect the platform to own the details it
owns, and verify visually per lane (Chapter 25 is that process).

![Background colors applied per widget](../../docs/screenshots/windows/widgets/gui_widget_background_colors.png)
*Figure 12.2: Dynamic background color customization across container and control hierarchy on Windows Win32 (gui_widget_background_colors).*

## Stock art: the icon story

Icons are the second styling question every app hits. `src/artprov.rs` answers it
with a two-tier provider.

### The portable tier

**Twenty-six roles** (`IconRole::New`, `Open`, `Save`, `Close`, `Delete`, `Copy`,
`Paste`, `Undo`, `Redo`, `Refresh`, `Search`, `Preferences`, `Home`, `Folder`,
`File`, `Information`, `Warning`, `Error`, `Question`, `Help`, `Play`, `Stop`,
`NavigateBack`, `NavigateForward`, `NavigateUp`, `Application`) resolve to
**library-owned, deterministic art** on every backend:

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
`NSImageName*` assets as the pre-11 fallback. And here, the honesty machinery is at
its sharpest:

- A lane without a native mapping returns `UnsupportedCapability` — it does **not**
  fabricate art or return a placeholder.
- `art_capabilities()` reports what the lane really supports, so you can *choose*
  the tier per app: portable art for identical branding everywhere, native art for
  maximum platform fidelity, or portable-with-native-fallback.

```rust
use native_gui_rs::{ArtCapabilities, IconRole, IconSize};

let art: ArtCapabilities = ui.art_capabilities();
let icon = if art.native_stock_icons {
    ui.native_stock_icon(IconRole::Warning, IconSize::Small)?
} else {
    ui.stock_icon(IconRole::Warning, IconSize::Small)
};
```

![Stock art provider demonstration showing DPI-aware icons](../../docs/screenshots/windows/widgets/gui_artprov.png)
*Figure 12.3: Stock art provider resolving small/large raster variants and theme palettes on Windows Win32 (gui_artprov).*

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
capability error as `native_stock_icon`.

```rust
// The notepad's file row: native art on the two most common actions.
ui.set_icon(open_btn, Some(IconRole::Open)).expect("open icon");
ui.set_icon(save_btn, Some(IconRole::Save)).expect("save icon");
```

## Localization: the i18n model

Text reaches users; locales change it. The shared model includes a deliberately
small localization layer (`src/i18n.rs`, CAP-003) so every application does not
invent one:

- **Locale** — `Locale::parse("de_AT")` normalizes to `de-at` (lowercased, `_`→`-`)
  and exposes `tag()`, `language()`, and `region()`; empty input becomes `und`.
- **Catalogs** — `MessageCatalog` stores simple strings and plural forms keyed by
  message key (`insert`, `insert_plural`).
- **The localizer** — `Localizer::new(default)` plus `add_catalog(locale, catalog)`;
  lookups go through `tr(key)` and `trn(key, count)`. Resolution walks a fixed
  fallback chain — exact tag → language → app default (exact → language) → the key
  itself — and **missing keys are recorded (`missing_keys()`), never panics**: a
  localization bug degrades to visible keys, not a crash.
- **Plurals** — `PluralCategory` with deterministic CLDR-lite selection:
  English-family `one`/`other`; the Slavic `one`/`few`/`many` modulo sets, which
  split on the `one` form — Polish selects `many` for 21 and 101, while Russian
  and Ukrainian select `one` (n mod 10 is 1 and n mod 100 is not 11); `other`
  otherwise. Catalogs declare the forms they use; `{n}` substitutes the count.
- **Formatting** — `format_number` groups and separates per locale (`de`/`es`/
  `it`/`pt`/`ru`/`pl` use `.` and `,`; `fr` groups with a space; English-style
  locales use `,` and `.`). The module documents its data as fixture-quality:
  portable and deterministic for tests and examples, not a full resource-format
  implementation.
- **Runtime switching** — `set_locale` returns whether the locale changed; your
  application re-renders the strings it owns from the new lookups.

```rust
use native_gui_rs::i18n::{Locale, Localizer, MessageCatalog, PluralCategory};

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

The design decisions are frozen in the module and worth repeating as guidance:
platform resource formats are never hard-wired into the shared API (unknown input
passes through unchanged), and plural rules are a small deterministic model rather
than a full CLDR database — honest scope that travels identically across lanes.
The families covered today: English-style `one`/`other` (also German, Dutch,
Spanish, Italian, Portuguese, Swedish), French zero-as-singular, the Slavic
`one`/`few`/`many` modulo sets (Polish and the East Slavic pair differ on `one`:
21 is `many` in Polish and `one` in Russian/Ukrainian), Arabic's six categories
(`zero`/`one`/`two`/`few`/`many`/`other`), and the East Asian languages that draw
no plural distinction at all. A Fluent (`.ftl`) catalog format was evaluated and deliberately deferred for
v1 (`B-398`; the [Fluent evaluation](../../docs/spikes/defense-009-fluent-evaluation.md)
keeps the dependency-free Rust catalog and defines the adoption gate), and
string-level RTL support shipped (`B-399`): `is_rtl_locale` and `isolate_text` are
available, while shaping and paragraph layout remain native-control responsibilities. The headless
walkthrough `mock_i18n` exercises the catalog, fallback,
plural, and missing-key behaviors with default features, and the shared-core
pattern applies unchanged: keep message keys and re-render logic in your app core,
keep widgets out of the localization layer.

> **Honesty.** The portable model — parsing, fallback, plurals, formatting,
> missing-key recording — is shared-model functionality today. Platform *resource*
> integration (reading `.mo`/resource bundles per lane) is not claimed by this
> layer; applications that need it wire it themselves and feed the shared catalogs.

## Summary

- `Theme` is a resolved token set: eight colors, a spacing scale, a typography
  scale; `Theme::light()`/`Theme::dark()` are the built-ins, and tokens are plain
  values you can redesign for your brand.
- Apply with `set_theme`/`set_theme_mode`; overrides are per-widget and clearable;
  lanes that cannot honor them return `UnsupportedCapability`, so treat theming as
  enrichment, not structure.
- System following is capability-gated (`ThemeCapabilities`) and event-driven
  (`ThemeChanged`); the event is informational — the app decides to follow.
- Background colors are the one fully shared per-widget styling primitive; Win32
  paints via `WM_CTLCOLOR*` brushes, GTK via CSS — expect platform-owned details to
  differ.
- Stock art: 26 roles, two sizes, integer scales, theme-aware palettes, deterministic
  bytes on every backend; native OS icons are an optional, capability-reported,
  refusal-on-absence tier (Win32 shell stock icons, GTK theme lookup with symbolic
  fallbacks, Cocoa SF Symbols with named-asset fallbacks).
- "Supported" always means what the capability report says — read it, don't assume
  it.

## Try it

1. Build the same window twice: once with `Theme::light()`, once with a brand
   palette (change `accent` and `background`). If your lane reports theme
   application unsupported, catch the error path and note what the platform does by
   default — that is the degradation behavior you must design for.
2. Render `IconRole::Warning` in both themes at `Small` scale 1 and 2. Compare the
   bytes (the repository's art provider tests do) and confirm the theme changed the
   pixels.
3. Subscribe your app to `ThemeChanged` and log transitions. On a lane without
   `change_events`, verify your startup-time `system_theme_mode()` fallback is what
   keeps the app honest.

*Sources:* `src/theme.rs`, `src/artprov.rs`, `src/i18n.rs`, `src/ui.rs` (theme/art
APIs), `examples/gui_widget_theme.rs`, `examples/gui_artprov.rs`,
`examples/mock_artprov.rs`, `examples/mock_i18n.rs`, `docs/business/brand-guidelines.md`.

**Next:** [Chapter 13 — Data Widgets: Lists, Trees, and Grids](ch-13-data-widgets.md) →
