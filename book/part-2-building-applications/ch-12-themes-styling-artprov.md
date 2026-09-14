# Chapter 12 — Themes, Styling, and Stock Art

Every native-controls application faces the same styling question: how much do you
style, and how much do you leave to the platform? Style too little and your app looks
unfinished next to the OS; style too much and you fight every platform's design
language simultaneously. The library's answer is a token system — a small, resolved
set of colors, spacing, and typography — plus per-widget overrides, plus a stock icon
provider with a portable tier and an optional native tier. This chapter covers all
three, and states exactly where native application stands today.

**In this chapter:**

- The token model: `Theme`, `ThemeColors`, `ThemeSpacing`, `ThemeTypography`.
- Light and dark built-ins; `ThemeMode` and follow-the-system detection.
- Applying themes and overrides: `set_theme`, `set_theme_mode`, `set_theme_override`.
- Capability reporting: `ThemeCapabilities` and the `ThemeChanged` event.
- Per-widget styling that exists today: background colors and platform notes.
- Stock art: 24 roles, DPI and scale variants, portable vs native tiers.

## The token model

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

The library's brand guidance (`docs/brand-guidelines.md`) is the same advice applied
to product work: pick token-level colors, expect the platform to own the details it
owns, and verify visually per lane (Chapter 25 is that process).

## Stock art: the icon story

Icons are the second styling question every app hits. `src/artprov.rs` answers it
with a two-tier provider.

### The portable tier

**Twenty-four roles** (`IconRole::New`, `Open`, `Save`, `Close`, `Delete`, `Copy`,
`Paste`, `Undo`, `Redo`, `Refresh`, `Search`, `Preferences`, `Home`, `Folder`,
`File`, `Information`, `Warning`, `Error`, `Question`, `Help`, `Play`, `Stop`,
`NavigateUp`, `Application`) resolve to **library-owned, deterministic art** on every
backend:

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
maps severity roles to system icons, GTK looks roles up in the icon theme, Cocoa
maps a subset to `NSImageName*` assets. And here, the honesty machinery is at its
sharpest:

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

### Putting icons into a UI

Icons are pixels, not widgets — and the shared model has two pixel paths. For an
`Image` widget, `StockIcon::to_bmp` materializes the icon into a bitmap the
`Image` widget can display (until typed image resources accept pixels directly).
For custom-drawn surfaces, Chapter 14's canvas is the other path. The repository's
`gui_artprov` and `mock_artprov` examples show the full round trip, including the
per-theme rendering checks.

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
- Stock art: 24 roles, two sizes, integer scales, theme-aware palettes, deterministic
  bytes on every backend; native OS icons are an optional, capability-reported,
  refusal-on-absence tier.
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

*Sources:* `src/theme.rs`, `src/artprov.rs`, `src/ui.rs` (theme/art APIs),
`examples/gui_widget_theme.rs`, `examples/gui_artprov.rs`, `examples/mock_artprov.rs`,
`docs/brand-guidelines.md`.

**Next:** [Chapter 13 — Data Widgets: Lists, Trees, and Grids](ch-13-data-widgets.md) →
