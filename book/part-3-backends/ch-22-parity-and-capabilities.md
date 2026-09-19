# Chapter 22 — Parity, Capabilities, and the Platform Matrix

Cross-platform libraries fail at the same place: the space between "it compiles
everywhere" and "it works everywhere." This project fights that space with two
systems — a **parity convention** that defines when a widget is done, and a
**capability model** that names what each lane can and cannot do — plus a matrix that
records the evidence. This chapter teaches you to read all three, and to apply the
same discipline to your own applications.

**In this chapter:**

- What parity means here, exactly (and what it does not include yet).
- The test levels `L0–L4` and the matrix cells `MATRIX-001`…`MATRIX-007`.
- Capability families: `CAP-001`, `CAP-002`, `CAP-004`, `PA-101`, and friends.
- The taxonomy of "not supported" answers and what each implies for your app.
- How to read the evidence: compile-verified vs smoke vs screenshot vs benchmark.

## Parity, defined

The project's working definition appears in `CONTRIBUTING.md` and `AGENTS.md`, and is
worth quoting as a contract:

> **A widget is done at Mock + GTK4 + Win32 parity.** Mock first, then native lanes.
> New behavior must work in Mock and at least one native backend before it counts.

Three things follow from that definition, and all three explain behavior you will
observe:

1. **Cocoa is outside the gate** — deliberately, while it is in development
   (Chapter 21). Widgets ship on macOS when the lane supports them; the gate does not
   wait, and the matrix says which is which.
2. **"Done" is a testable state.** Parity is demonstrated by the widget example
   (`gui_widget_*`) compiling and running on the lane, the Mock tests passing, and
   the functional canary covering the kind — not by a maintainer's confidence.
3. **Parity is per-capability, not just per-widget.** A widget can be fully native
   while a *capability* (say, native accessibility bridging) is partial across all
   lanes. The capability model below exists for exactly this second dimension.

Point 2 is easiest to see in practice: the figures below are the same example
binaries running on the two gate lanes.

![Button on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_button.png)
![Button on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_button.png)
*Figure 22.1: The same gui_widget_button example on Windows Win32 (top) and Linux GTK4 (bottom): one shared API, authentic per-platform styling (gui_widget_button).*

![Slider on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_slider.png)
![Slider on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_slider.png)
*Figure 22.2: The same gui_widget_slider example on Win32 (top) and GTK4 (bottom): the classic trackbar versus the Adwaita scale, both driving the same ValueChanged contract (gui_widget_slider).*

More of the vocabulary on the same two lanes — plus, for context, the third lane as
it stands today (Chapter 21):

![Checkbox on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_checkbox.png)
![Checkbox on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_checkbox.png)
![Checkbox on macOS Cocoa (in development)](../../docs/screenshots/macos/widgets/gui_widget_checkbox.png)
*Figure 22.3: The same gui_widget_checkbox example on Win32, GTK4, and macOS Cocoa (top to bottom) — the third lane is in development (gui_widget_checkbox).*

![TextInput on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_text_input.png)
![TextInput on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_text_input.png)
*Figure 22.4: The same gui_widget_text_input example on Win32 (top) and GTK4 (bottom) — a native EDIT with its caret versus an Entry with its focus ring (gui_widget_text_input).*

![Tabs on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_tabs.png)
![Tabs on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_tabs.png)
*Figure 22.5: The same gui_widget_tabs example on Win32 (top) and GTK4 (bottom) — the classic tab control versus the Adwaita notebook (gui_widget_tabs).*

## The matrix: cells and levels

The testing plan (`plan/infrastructure-testing-matrix-1.md`) defines seven cells; the
live status lives in `docs/testing-matrix.md`, which is the canonical source once the
plan is fully implemented. The cells you will hear named:

| Cell | What it runs | Where |
|---|---|---|
| `MATRIX-001` … `MATRIX-005` | The core desktop matrix: Mock tests, GTK build/test, Win32 build/test, headless example smoke, screenshot capture per widget | CI and local lanes per OS |
| `MATRIX-006` | Mock-on-macOS lane (headless tests on the macOS runner) | CI |
| `MATRIX-007` | Cocoa smoke lane (macOS runtime evidence) | CI / macOS hosts |

**Test levels `L0–L4`** grade *how much* an item proves, from weakest to strongest:
`L0` compile-check, `L1` headless unit tests, `L2` functional flows on Mock, `L3`
native smoke (the app launches and survives on the lane), `L4` captured visual
evidence (the screenshot suite). A row in the matrix combines lane × level, so
"Win32 L3" is a materially different claim from "Win32 L0." When this book says
"verified," it means at least `L1`+`L2` (the Mock gates) plus whatever lane evidence
is named; when it says "compile-verified only," it means `L0` and no more.

## The capability model

Some things are not widgets — accessibility, focus semantics, theming, IME — and
modeling them as "widget support" blurs the truth. The project tracks them as
**capability families**, each with its own identifiers, design document section, and
evidence rules. The families you will meet in this book and the docs:

| Family | Scope | Shared model | Native application |
|---|---|---|---|
| `CAP-001` | Accessibility metadata (`AccessibilitySpec`, roles, states) | Implemented | Per-lane bridges track separately (Win32 `IAccessible` shipped; UIA on the roadmap; GTK/Cocoa per `B-205`…`B-207`) |
| `CAP-002` (incl. `-c`) | Focus, tab order, keyboard/IME semantics | Implemented (`src/focus.rs`; `KeyDown`/`Char`/`CompositionChanged` contracts) | Native focus application per lane (`B-224`), IME behavior per lane |
| `CAP-004` (incl. `-c`, `-d`) | Theming and stock art | Tokens, modes, capability queries, art provider implemented | Native theme application per lane (`B-230`); native art tier per lane |
| `CAP-005` | Display and monitor metrics (`DisplayInfo`, work areas, scale factors) | Implemented (`src/displays.rs`: capability query + typed `display_metrics` error) | Win32 enumeration and `WM_DPICHANGED` → `DisplayChanged` shipped with runtime tests; GTK monitor enumeration and change events shipped (`B-383`); Cocoa lane pending (`B-516`) |
| `PA-101` (`a`, `f`, …) | Paint-app workstream: canvas surfaces, close guards, and friends | Implemented pieces | Per-lane as designed |
| `ADV-*` / `PG-*` | Advanced-control families (PropertyGrid, StyledText, WebView) | Gated; see Chapter 28 | Mixed: Mock + Win32 proven so far |

Two conventions make this system work, and they are the ones to copy:

**Queries answer honestly.** `theme_capabilities()`, `art_capabilities()`, and the
advanced-controls `AdvancedHostCapabilities`/`EngineInfo` records tell you what a
lane *actually* does — version numbers, flags, supported sub-features. Honest "none"
beats aspirational "yes."

**Setters refuse loudly.** `GuiError::UnsupportedCapability("<name>")` is the
one-line honesty mechanism. It is *typed* (you can match on it), *named* (the
payload says what was refused), and *consistent* (every lane uses the same channel).

## The taxonomy of "not supported"

When something cannot happen, the library distinguishes four answers — and knowing
which one you got is half of debugging:

| Answer | Meaning | What your app should do |
|---|---|---|
| `UnsupportedWidget("<op>")` | The operation does not apply to this kind at all | Fix the call site — this is usually a bug |
| `UnsupportedCapability("<name>")` | Valid request; this lane cannot honor it | Degrade visibly (disable UI, fallback path); never assume it will be a no-op |
| `WidgetNotFound(id)` | Stale/id-invented call | Fix lifecycle bookkeeping (removal cascades reset ids) |
| `Backend("<msg>")` | The platform call failed | Surface the failure; it usually maps to a user-visible condition (disk, permissions, DPI) |

The absence of a fifth answer — silent success — is the entire point. A review in
this project can reasonably ask "what does lane X do when you call Y?" and the
answer must be one of the four, in code, today.

## Reading the evidence

Given a claim, ask for the evidence tier — the project's documentation does, and so
should your adoption review:

- **`L0` compile-verified** — type-checks against the real platform bindings
  (cross-compile). Cheap, universal, and proves *nothing* about behavior. Backlog
  rows say "compile-verified on Windows CI only" when that is the truth.
- **`L1`/`L2` headless** — the Mock-lane gates every PR runs. Proves semantics and
  application logic (Chapter 18's oracle framing).
- **`L3` smoke** — the app launches on the lane and survives the script's timeout;
  proves initialization, not interaction. The headless/lane smoke scripts wrap this.
- **`L4` visual** — captured screenshots per widget per lane, with a manifest and a
  verification script (Chapter 25). Proves rendering happened; humans still judge
  whether it happened *correctly* (that workflow has its own review skill in this
  repository).
- **Benchmarks** — the performance claims' evidence tier, always with host and
  protocol attached (Chapter 26).

Two rules keep the tiers meaningful: **never quote a higher tier than you ran**, and
**name the tier in every claim**. You can see both in this book's phrasing — it is
not stylistic caution; it is the project's evidence grammar.

## Applying parity thinking to your own app

The convention generalizes beyond this library, and it is probably the most valuable
process artifact this project has to offer:

1. **Define your lanes** (platforms × configurations you actually support).
2. **Define "done" per feature** as a testable state on the required lanes, with the
   optional lanes marked explicitly (your Cocoa).
3. **Pick a reference implementation** (their Mock) — the lane that is cheapest to
   run everywhere and whose tests are the semantic oracle.
4. **Give missing support a name** — one error type or status enum — so "not
   supported" is never a shrug.
5. **Record evidence per lane**, at the highest tier you actually ran, in a living
   matrix. Screenshots and smoke runs are cheap; claims are expensive when they are
   wrong.

## Summary

- Parity means Mock + GTK4 + Win32, demonstrated by tests and examples; Cocoa is a
  developing lane outside the gate, and the matrix says which is which.
- Cells `MATRIX-001`…`MATRIX-007` and levels `L0–L4` grade evidence from
  compile-check to captured screenshot; quote the tier you actually have.
- Capability families (`CAP-*`, `PA-*`, `ADV-*`) model non-widget surfaces with the
  same honesty: queries answer, setters refuse, names travel in typed errors.
- "Not supported" has four typed answers; silent success is not among them.
- Parity thinking transfers to your own applications: lanes, testable done,
  reference lane, named refusals, recorded evidence.

## Try it

1. Open `docs/testing-matrix.md` and find the row for a widget you have used in Part
   II. State its evidence tier per lane in one sentence, using the grammar above.
2. Search the codebase for `UnsupportedCapability` and list five distinct names it
   carries. For each, identify which chapter in this book describes the feature.
3. Draft (for your own project) a five-line parity policy using the five steps
   above. Compare it with `CONTRIBUTING.md`'s checklist; note what you left out.

*Sources:* `docs/testing-matrix.md`, `plan/infrastructure-testing-matrix-1.md`,
`docs/test-plan.md`, `CONTRIBUTING.md`, `AGENTS.md`, `src/access.rs`, `src/theme.rs`,
`src/focus.rs`, `src/artprov.rs`.

**Next:** [Chapter 23 — Porting a Widget End to End](ch-23-porting-a-widget.md) →
