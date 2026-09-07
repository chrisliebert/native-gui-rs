# native-gui-rs — Brand Guidelines

> Version 1.0 · 2026-09-07
> Applies to: README, docs, crates.io, social, deck, pricing page, commercial
> outreach. When in doubt, this document wins.

## 1. Brand foundation

### Mission

Make **truly native desktop UI** the easiest, most testable choice in Rust —
no webview, no software renderer, no compromise.

### Brand promise

> Write once. **Ship native. Test anywhere.**

### The wedge (why we exist)

egui's own README: *"If you want a GUI that looks native, egui is not for you."*
Tauri ships a webview. iced/egui draw pixels that only *look* themed.
native-gui-rs is the only Rust toolkit where the app **is** native —
real Win32/GTK4 controls — and the tests run anywhere, via the headless `Mock`
backend. That combination is the brand.

### Personality

| Trait | Means |
|---|---|
| **Native** | Plain-spoken. We talk about real controls, real dialogs, real menus. |
| **Precise** | Rust-like clarity. Exact claims, versioned facts. |
| **Unapologetic** | We say "no webview" out loud. Contrarian, never rude. |

Archetype: **The Craftsperson** (maker-grade quality), with a dash of
**The Challenger** (picks the fight against webview shells).

## 2. Name

**Keep the name: `native-gui-rs`.** It is descriptive, searchable, consistent
with the repo, and the crates.io name is currently unclaimed.

| Element | Rule |
|---|---|
| Canonical name | `native-gui-rs` (lowercase, hyphenated) — everywhere |
| Stylized form | **native-gui-rs** (bold, no re-casing) |
| Do NOT use | `NativeGUI`, `NGR`, "ngrs", or any camel/Pascal casing |
| Crate name | `native-gui-rs` (reserve on crates.io now — currently unpublished) |
| Short-hand in prose | "the native GUI toolkit for Rust" |

### Alternate brand names (rejected, for the record)

| Name | Why rejected |
|---|---|
| NativeKit | Conflict risk (multiple existing projects), Apple-style suffix |
| NativeCore | Overlaps "native code" phrasing, weak trademark |
| Genuine | Generic word, weak trademark |

> ⚠️ Before any commercial launch: run a trademark search on "native-gui-rs"
> in your jurisdiction and register the mark for the paid tier. Not legal
> advice — confirm with counsel.

## 3. Tagline & messaging hierarchy

| Level | Copy |
|---|---|
| Hero hook | *Your Rust desktop app ships a web browser. Does it need to?* |
| **Primary tagline** | **Write once. Ship native. Test anywhere.** |
| Alternate tagline | Real controls. Real tests. |
| One-liner (25 words) | One shared Rust API that renders genuine Windows and Linux controls — with a headless Mock backend that makes desktop UI testable in CI. |
| Elevator (50 words) | native-gui-rs is the shared UI API that renders real OS widgets — not a webview, not a GPU sketch. Define a Button, DataGrid, or VulkanCanvas once and it ships native on Windows and Linux, with a headless test backend for CI. macOS is in development. Core is MIT; premium backends are commercial. |

### The three pillars (use everywhere, in this order)

1. **Native fidelity** — real Win32/GTK4 controls, menus, dialogs, input.
2. **One shared API** — one widget graph, many backends, no per-OS code.
3. **Testable by design** — the `Mock` backend: unit, snapshot, and CI tests with no display.

### Audience variants

| Audience | Lead message |
|---|---|
| Rust desktop devs | Real OS widgets, not a web page |
| WinForms/WPF migrators | Native controls, Rust safety, no webview |
| Vulkan/GPU tooling | Native Vulkan surface, one API |
| Enterprise buyers | Fund parity, get priority — macOS is the flagship |

## 4. Brand story

*Every Rust GUI toolkit today makes the same trade: a webview that feels like a
website, or a GPU renderer that only approximates the platform. native-gui-rs
refuses the trade. It maps one shared API to each OS's genuine controls — the
same buttons, menus, and dialogs users have trusted for decades — and pairs
them with a headless backend so your UI is testable in CI like any other code.
The result: a desktop app that is native, on every platform it ships to, and
provably correct before it ships.*

## 5. Visual identity

### 5.1 Color palette

| Role | Name | Hex | Use |
|---|---|---|---|
| Primary ink | **Native Ink** | `#101828` | Text, dark surfaces, logo |
| Background | **Paper** | `#F6F8FB` | Light surfaces, README bg |
| Accent 1 | **Platform Blue** | `#0B6EFD` | Win32 story, links, primary CTA |
| Accent 2 | **Mock Green** | `#1FBE7C` | Mock/testing story, "free/MIT" badges |
| Accent 3 | **Premium Gold** | `#C8963E` | Paid tier only (Pro/Enterprise) |

Usage ratio: **70% Ink/Paper · 20% Platform Blue · 10% Green/Gold.**
Green = free/testable. Gold = commercial. Never mix meanings.

### 5.2 Typography (all free, open-source)

| Role | Font | License |
|---|---|---|
| Display / headings | **Space Grotesk** | SIL OFL |
| Body | **Inter** | SIL OFL |
| Code / product name | **JetBrains Mono** | SIL OFL |

The product name is always set in **JetBrains Mono**, code-block style.

### 5.3 Logo concepts

**Concept A — "The Native Window"** (recommended)

```
┌─────────────────┐
│ ● ● ●           │  ← title-bar dots
├─────────────────┤
│ ▣  native       │  ← window body with widget glyph
│    gui-rs       │
└─────────────────┘
```

A rounded-square window outline. The title bar carries three color chips:
**Platform Blue** (Win32), **Ink** (GTK4), **Mock Green** (Mock) — one chip
per backend. The widget glyph `▣` sits in the body. Reads instantly as
"native window" and encodes the three-backend architecture.

File: `docs/screenshots/brand/mark.svg`.

**Concept B — Wordmark only**

`native-gui-rs` in JetBrains Mono, with the `-rs` suffix in Platform Blue and
a small green terminal prompt `❯` prefix: `❯ native-gui-rs`.

**Concept C — Split mark (premium use)**

The same window glyph, but the body fill is **Premium Gold** — used only on
commercial/pricing material.

File: `docs/screenshots/brand/logo.svg`.

### 5.4 Iconography

- Use **real control glyphs** (buttons, checkboxes, sliders), never browser
  chrome (no URL bars, no tabs-as-browser).
- Test/CI moments use terminal glyphs (`❯`, `$`).
- Do not use "web" metaphors (globe, link chain) for the product.

## 6. Voice & tone

- **Write like a systems engineer, not a marketer.** Say "renders genuine
  Win32 controls," not "amazing seamless experiences."
- **Use the contrarian hook once per asset, max.** The webview line is sharp;
  dull it if repeated.
- **State facts with qualifiers.** "macOS in active development" — never
  "cross-platform" until M1 ships.
- **Respect the developer.** No "supercharge," "unleash," or "10x."
- **Second person, present tense.** "You write one API. The OS renders it."

## 7. Brand applications (copy-paste ready)

### crates.io description (max ~120 chars)

`Cross-platform native GUI for Rust — real Win32 & GTK4 widgets, headless Mock backend for CI. MIT core.`

### README hero (replaces current)

```markdown
**Your Rust desktop app ships a web browser. Does it need to?**

`native-gui-rs` is the shared UI API that renders **genuine OS controls** — not
a webview, not a software renderer — with a **headless Mock backend** that makes
desktop UI testable in CI. Write once. Ship native. Test anywhere.

- 🪟 Windows — native Win32 controls via `windows-rs`
- 🐧 Linux — native GTK4 controls via `gtk4-rs`
- 🧪 Mock — headless backend for tests and CI
- 🍎 macOS — Cocoa backend in active development
```

### Social bios

- **X / Twitter:** `Write once. Ship native. Test anywhere. Real Win32/GTK4 widgets for Rust — no webview, with a headless Mock backend for CI.`
- **LinkedIn:** `native-gui-rs — the native controls toolkit for Rust desktop. One API across Windows & Linux, macOS in development. MIT core, commercial premium tier.`
- **GitHub tagline:** `Write once. Ship native. Test anywhere.`

### Deck title slide

```
# native-gui-rs
## Write once. Ship native. Test anywhere.
```

## 8. Brand don'ts

| Don't | Instead |
|---|---|
| Call it a "framework" | Call it a **library / shared API** |
| Say "cross-platform" before M1 | "Windows + Linux, macOS in active development" |
| Claim "25+ widgets" until the count is verified | "two dozen shared widgets" |
| Use webview/browser imagery | Use window + control glyphs |
| Put the gold color on free/MIT assets | Gold = paid tier only |
| Use multiple logos in one asset | One logo concept per asset (A for repo, C for pricing) |
| Show Windows logo glyphs (® issues) | Use abstract color chips, not OS trademarks |

## 9. Rollout checklist

- [ ] Reserve `native-gui-rs` on crates.io (name currently free).
- [ ] Update README hero + badges (MIT core + Premium gold badge).
- [ ] Apply palette to `docs/business-plan-deck.md` (Marp theme variables).
- [ ] Create social profiles with the bios above.
- [x] Add brand SVGs: `mark.svg` (Concept A, primary) and `logo.svg` (Concept C, premium).
- [ ] Trademark search before the paid launch.
