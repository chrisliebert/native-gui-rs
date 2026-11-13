# Native GUI — Brand Guidelines

> Version 1.0 · 2026-09-07
> Applies to: README, docs, crates.io, social, deck, pricing page, commercial
> outreach. When in doubt, this document wins.

## 1. Brand foundation

### Mission

Make **truly native desktop UI** the easiest, most testable choice in Rust —
no webview shell, no custom-drawn replacement widget set, no compromise on
the core desktop experience.

### Brand promise

> Write once. **Ship native. Test anywhere.**

### The wedge (why we exist)

Tauri ships a webview shell. Immediate-mode toolkits and custom renderers make
different tradeoffs. native-gui focuses on a narrower promise: the app uses
real Win32/GTK4 controls on the active desktop backends, and the same UI model
can run through the headless `Mock` backend in CI. That combination is the
brand.

### Personality

| Trait | Means |
|---|---|
| **Native** | Plain-spoken. We talk about real controls, real dialogs, real menus. |
| **Precise** | Rust-like clarity. Exact claims, versioned facts. |
| **Unapologetic** | We say "no webview shell" out loud. Contrarian, never rude. |

Archetype: **The Craftsperson** (maker-grade quality), with a dash of
**The Challenger** (picks the fight against webview shells).

## 2. Name

**Keep the name: `native-gui`.** It is descriptive, searchable, consistent
with the repo, and the crates.io name is currently unclaimed.

| Element | Rule |
|---|---|
| Canonical name | `native-gui` (lowercase, hyphenated) — everywhere |
| Stylized form | **native-gui** (bold, no re-casing) |
| Do NOT use | `NativeGUI`, `NGR`, "native_gui", or any camel/Pascal casing |
| Crate name | `native-gui` (reserve on crates.io now — currently unpublished) |
| Short-hand in prose | "the native GUI toolkit for Rust" |

### Alternate brand names (rejected, for the record)

| Name | Why rejected |
|---|---|
| NativeKit | Conflict risk (multiple existing projects), Apple-style suffix |
| NativeCore | Overlaps "native code" phrasing, weak trademark |
| Genuine | Generic word, weak trademark |

> ⚠️ Before any commercial launch: run a trademark search on "native-gui"
> in your jurisdiction and register the mark for the paid tier. Not legal
> advice — confirm with counsel.

## 3. Tagline & messaging hierarchy

| Level | Copy |
|---|---|
| Hero hook | *Your Rust desktop app ships a web browser. Does it need to?* |
| **Primary tagline** | **Write once. Ship native. Test anywhere.** |
| Alternate tagline | Real controls. Real tests. |
| One-liner (25 words) | One shared Rust API for genuine Windows, Linux, and macOS controls, with a headless Mock backend that makes desktop UI flows testable in CI. |
| Elevator (50 words) | native-gui is a shared Rust UI API for real OS widgets — not a webview shell and not a custom replacement toolkit. Define a Button, DataGrid, or GPU Canvas once and use native Windows, Linux, and macOS backends with a headless Mock test backend. |

### The three pillars (use everywhere, in this order)

1. **Native fidelity** — real Win32, GTK4, and AppKit/Cocoa controls, menus, dialogs, input.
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
website, or a GPU renderer that only approximates the platform. native-gui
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
| Accent 4 | **Rust Orange** | `#CE422B` | Rust story, shared mark core, code accents |

Usage ratio: **70% Ink/Paper · 20% Platform Blue · 10% Green/Gold/Rust.**
Green = free/testable. Gold = commercial. Orange = the Rust core. Keep these
color meanings distinct; use the same mark across free and commercial material.

### 5.2 Typography (all free, open-source)

| Role | Font | License |
|---|---|---|
| Display / headings | **Space Grotesk** | SIL OFL |
| Body | **Inter** | SIL OFL |
| Code / product name | **JetBrains Mono** | SIL OFL |

The product name is always set in **JetBrains Mono**, code-block style.

### 5.3 The mark

Use the gear-window mark shown at the top of the README: a dark window frame
with three backend chips around a Rust-colored gear. The generic geometry
represents the shared native GUI model without reproducing any platform's
official logo. `docs/screenshots/brand/mark.svg` is the canonical artwork; all
other logo and mark files, including the Example Browser PNG, use the same
design rather than separate premium or platform-specific variants.

### 5.3a Trademark safety

- We never reproduce the Windows flag, the GTK logo, the GNOME foot, the
  Apple logo, the official Rust logo, or the Ferris mascot — using them would
  imply endorsement by their owners.
- Platform identity is carried by **generic UI geometry** (corner radius,
  header bars) and **our own palette**; the Rust story is carried by a
  **generic gear + rust-orange color** — both legally safe.
- Written names ("Windows", "macOS", "GTK", "Rust") in descriptive/nominative
  use ("runs on Windows") are fine; never place them next to official logos.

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

`native-gui` is the shared UI API that renders **genuine OS controls** — not a webview,
not a software renderer — with a **headless Mock backend** that makes desktop UI
testable in CI. Write once. Ship native. Test anywhere.

- 🪟 Windows — native Win32 controls via `windows-rs`
- 🐧 Linux — native GTK4 controls via `gtk4-rs`
- 🧪 Mock — headless backend for tests and CI
- 🍎 macOS — Cocoa core shipped; see the testing matrix for current capability and screenshot gaps
```

### Social bios

- **X / Twitter:** `native-gui: Write once. Ship native. Test anywhere. Real Win32/GTK4/Cocoa controls for Rust — no webview, with a headless Mock backend for CI.`
- **LinkedIn:** `native-gui — native controls for Rust desktop. One shared API across Win32, GTK4, and the shipped Cocoa core. MIT public core; proposed, scoped Assurance engineering services.`
- **GitHub tagline:** `Write once. Ship native. Test anywhere.`

### Deck title slide

```
# Native GUI
## Write once. Ship native. Test anywhere.
```

## 8. Brand don'ts

| Don't | Instead |
|---|---|
| Call it a "framework" | Call it a **library / shared API** |
| Say "cross-platform" before M1 | "Windows + Linux, macOS in active development" |
| Claim "25+ widgets" until the count is verified | "two dozen shared widgets" |
| Use webview/browser imagery | Use window + control glyphs |
| Use a separate premium logo | Keep the shared canonical mark; distinguish offers with copy |
| Reproduce the Windows flag / GTK logo / GNOME foot / Apple logo | Use generic window geometry (corner radius, header bars) in brand colors |

## 9. Rollout checklist

- [ ] Reserve `native-gui` on crates.io (name currently free).
- [ ] Update README hero + badges (MIT core + Premium gold badge).
- [ ] Apply palette to `docs/business/business-plan-deck.md` (Marp theme variables).
- [ ] Create social profiles with the bios above.
- [x] Standardize all logo and mark assets on the README gear-window mark.
- [ ] Trademark search before the paid launch.
