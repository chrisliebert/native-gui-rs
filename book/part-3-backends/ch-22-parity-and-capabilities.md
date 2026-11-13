# Chapter 22 — Parity, Capabilities, and the Platform Matrix

![Chapter 22 Illustration](../media/ch22-1792464153171-286d6c51.jpg)

> **The Ledger of Discrepancies**  
> *By the glow of a carriage lantern, a scholar pores over an open ledger where dozens of contractual entries have been systematically struck through with bold X marks. He lifts an official sealed decree, comparing each clause against reality. In the background, a veiled observer with a pocket watch waits by the rainy window, while the scales in the margin weigh coins against a beating heart.*
>
> **The Engineering Reality**  
> The scholar is checking promises against reality, line by line, and crossing out the ones that do not hold. That is this chapter's job. Not every platform can do everything; a Mac puts its menu bar at the top of the screen, a browser has no native font picker. You will learn how the library names what each platform can do (its capabilities), how your app asks, and why a missing feature fails loudly instead of quietly doing nothing.

Imagine a friend tells you your app "works on Mac." Does that mean it compiled for
macOS? That it opened a window on a real Mac? That someone clicked every button?
Those are very different promises. Cross-platform libraries usually break in the
gap between "it compiles everywhere" and "it works everywhere."

This project uses three tools to keep that gap visible. **Parity** means a feature
behaves the same way on every lane, and the project defines exactly when a widget
counts as done. A **capability** is one thing a lane may or may not be able to do,
like screen-reader support or a GPU drawing surface, and each one has a name your
code can check. And the **platform matrix** is the table that records what has
actually been tested where. This chapter teaches you to read all three and to use
the same habits in your own apps.

**In this chapter:**

- What "done" means for a widget here, and what it does not include yet.
- The test levels `L0`–`L4` and the matrix cells `MATRIX-001`…`MATRIX-007`, explained
  in plain terms.
- The capability families (`CAP-001`, `CAP-002`, and friends) and what each covers.
- The four kinds of "not supported" answer, and what your app should do with each.
- How to tell a compile check from a smoke run, a screenshot, or a benchmark.

## Parity, defined

The project's contract:

> **A widget is done at Mock + GTK4 + Win32 + Cocoa parity.** Mock first, then native lanes.
> New behavior must work in Mock and across native backends.

Three things follow from that definition, and all three explain behavior you will
observe:

1. **Four backends share the bar** — Mock, Win32, GTK4, and Cocoa (Chapter 21).
   A widget is not done until all four have it, with evidence for each in the live
   testing matrix. The matrix still lists gaps; for example, the Cocoa screenshot
   set is 73 of 76 and one Vulkan example is unsupported on macOS by design.
2. **"Done" is a testable state.** Parity is demonstrated by the widget example
   (`gui_widget_*`) compiling and running on the lane, the Mock tests passing, and
   the functional canary covering the kind — not by a maintainer's confidence.
3. **Parity is per-capability, not just per-widget.** A widget can be fully native
   while a *capability* (say, native accessibility bridging) is partial across all
   lanes. The capability model below exists for exactly this second dimension.

```mermaid
flowchart TD
    SPEC["New Widget or Capability Spec"] --> MOCK_GATE["Phase 1: Mock Backend Gate\nDeterministic Unit & Functional Tests"]
    MOCK_GATE --> NATIVE_GATE["Phase 2: Tri-Native Implementation Gate"]
    
    subgraph NATIVE_LANES["Native Parity Trio"]
        W32["Win32 (Windows)\nHWND + Message Bridge"]
        GTK["GTK4 (Linux)\nGObject Signals + Flow"]
        MAC["Cocoa (macOS)\nAppKit NSView + Plan Flow"]
    end
    
    NATIVE_GATE --> W32
    NATIVE_GATE --> GTK
    NATIVE_GATE --> MAC
    
    W32 & GTK & MAC --> L4_GATE["Phase 3: Visual & Contract Ground Truth\nScreenshots + Matrix Verification"]
    L4_GATE --> PARITY_DONE["Widget Shipped at 4-Backend Parity\n(Mock + Win32 + GTK4 + Cocoa)"]
```
*Figure 22.1: The Four-Backend Parity Gate Workflow: staged verification from Mock semantic oracle through the native platform trio to visual ground truth.*

Point 2 is easiest to see in practice: the figures below show the same example
binaries running across the native desktop trio (Windows Win32, macOS Cocoa, and Linux GTK4).

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Button on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_button.png)](../../docs/screenshots/windows/widgets/gui_widget_button.png)<br><sub>Win32 Native</sub> | [![Button on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_button.png)](../../docs/screenshots/macos/widgets/gui_widget_button.png)<br><sub>Cocoa AppKit</sub> | [![Button on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_button.png)](../../docs/screenshots/linux/widgets/gui_widget_button.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 22.2: The same gui_widget_button example across the desktop triad: Windows Win32, macOS Cocoa, and Linux GTK4: one shared API, authentic per-platform styling (gui_widget_button).*

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Slider on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_slider.png)](../../docs/screenshots/windows/widgets/gui_widget_slider.png)<br><sub>Win32 Native</sub> | [![Slider on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_slider.png)](../../docs/screenshots/macos/widgets/gui_widget_slider.png)<br><sub>Cocoa AppKit</sub> | [![Slider on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_slider.png)](../../docs/screenshots/linux/widgets/gui_widget_slider.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 22.3: The same gui_widget_slider example across the desktop triad: Windows Win32, macOS Cocoa, and Linux GTK4: the classic trackbar, Aqua slider, and Adwaita scale, all driving the same ValueChanged contract (gui_widget_slider).*

## The Web and terminal lanes

Desktop parity is evaluated across the desktop trio (Win32, Cocoa, GTK4) and the Mock oracle. The WebAssembly backend (`crates/native-gui-web`) carries the same `Backend` contract into browser user agents, but with a narrower implemented surface than the desktop trio. The terminal (TUI) lane is powered by `crates/native-gui-tui`, a cell-grid backend and capture runner with 76/76 gallery captures; both are documented in [Chapter 41](ch-41-wasm-and-tui.md).

What the Web lane does today:

- **Semantic DOM mapping, implemented in part.** Rather than painting foreign pixels into a canvas, the backend uses the browser's own controls: `<button>` for buttons, `<input type="text">` and `<textarea>` for text entry, `<input type="checkbox">` / `<input type="radio">` for toggles, `<input type="range">` for sliders, `<progress>` for progress bars, `<select>` for combo/list selection, and `<dialog>` for alerts. All 34 `WidgetKind` variants create an element in a default-features build: 31 map to a real HTML control or structure (MultiSelect is a `<select multiple>`), and `FontDialog`, `VulkanCanvas`, and `MetalCanvas` render the capture contract's labeled placeholder (browsers expose no native font dialog panel, WebGPU/WebGL2 is not claimed, and Metal is not a browser API; tray icon requests yield a labeled DOM placeholder note in a fixed viewport stack). Several setters for the newer kinds still return `GuiError::UnsupportedWidget` (for example `set_data_grid_rows`, `set_tree_items`, and `set_image_source`). Menus are recorded but not rendered, and `data_dir()` returns the nominal path `/local-storage`; browser storage is the application's responsibility.
- **Computed geometry, applied as CSS pixels.** The shared layout engine computes widget bounds, and the backend writes them through `CssGeometry` (`position: absolute`, `box-sizing: border-box`, pixel bounds). Containers also carry flex direction, gap, padding, and overflow. This makes DOM geometry follow the shared model rather than a second layout language; it does not turn the browser into a headless renderer, and `natural_size` still asks the DOM for `getBoundingClientRect()` on wasm32.
- **Cooperative interaction.** Browser environments are single-threaded and forbid blocking the UI thread. `run_web` drives a `requestAnimationFrame` callback that drains a `VecDeque<UiEvent>` of normalized records from DOM listeners. `wait_event` returns `GuiError::Backend` instead of parking, so `Ui::run_until_closed` is not the browser runner. The event *variants* are shared; the delivery cadence is not.
- **Contract-level evidence.** `crates/native-gui-web/tests/web_dom_contracts.rs` runs host-side integration tests (widget lifecycle, event queueing, geometry recording, container configuration) and wasm32 `wasm_bindgen_test` cases when a browser harness is available. The wasm32 compile gate is `cargo check --target wasm32-unknown-unknown -p native-gui-web --tests --example web_demo`. The screenshot gallery records 75 of 76 Web entries (`scripts/capture_web_screenshots.sh`); CI runs the scheduled `screenshot-capture` job (`B-1200`) alongside the desktop trio (macOS 73/76, Windows 75/76, Linux 75/76).
- **Terminal lane captures.** `crates/native-gui-tui` provides `TuiBackend` over a cell grid, with `snapshot_rgba()` for headless captures and an embedded bitmap font; `B-1184` maps the full `WidgetKind` catalog, with labeled placeholders for capabilities the lane cannot provide. `scripts/capture_tui_screenshots.sh` and `tui_capture.rs` produced 76 of 76 committed captures in `docs/screenshots/tui/`, validated by `scripts/update_screenshot_gallery.py --verify` and the CI `screenshot-capture` job.

## The matrix: cells and levels

The canonical [testing matrix](../../docs/quality/testing-matrix.md) defines seven
cells and records their current live status. The original
[implementation plan](../../docs/archive/infrastructure-testing-matrix-1.md) is
archived. The cells you will hear named:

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

Some things are not widgets at all. Screen-reader support, which control has the
keyboard (focus), colors and themes, and typing in languages like Japanese through
an input method editor (IME) all cut across every widget. Calling them "widget
support" blurs the truth. The project tracks them as
**capability families**, each with its own identifiers, design document section, and
evidence rules. The families you will meet in this book and the docs:

| Family | Scope | Shared model | Native application |
|---|---|---|---|
| `CAP-001` | Accessibility metadata (`AccessibilitySpec`, roles, states) | Implemented | Per-lane bridges track separately (Win32 MSAA `IAccessible` and a UIA root provider for backend-owned windows shipped; wider UIA coverage on the roadmap; GTK/Cocoa per `B-205`…`B-207`) |
| `CAP-002` (incl. `-c`) | Focus, tab order, keyboard/IME semantics | Implemented (`crates/native-gui-core/src/focus.rs`; `KeyDown`/`Char`/`CompositionChanged` contracts) | Native focus application per lane (`B-224`), IME behavior per lane |
| `CAP-004` (incl. `-c`, `-d`) | Theming and stock art | Tokens, modes, capability queries, art provider implemented | Native theme application per lane (`B-230`); native art tier per lane |
| `CAP-005` | Display and monitor metrics (`DisplayInfo`, work areas, scale factors) | Implemented (`crates/native-gui-core/src/displays.rs`: capability query + typed `display_metrics` error) | All three desktop lanes report full display capabilities: Win32 enumeration and `WM_DPICHANGED` → `DisplayChanged` with runtime tests; Cocoa enumerates `NSScreen`s and re-reports on `NSApplicationDidChangeScreenParametersNotification`; GTK4 reports the same capability set |
| `CAP-026` | GPU host-surface discovery and degradation policy | Implemented baseline (`GpuSurfaceCapabilities`, including `metal_surface`, with strict/diagnostic/2D policy) | Win32/GTK4 advertise existing Vulkan hosts and report `metal_surface` unavailable; Cocoa reports no Vulkan surface but implements the native Metal surface (`WidgetKind::MetalCanvas`, `CAMetalLayer`); fallback execution is Mock-only; the Vulkan-to-Metal fallback bridge (M17) remains planned |
| `PA-101` (`a`, `f`, …) | Paint-app workstream: canvas surfaces, close guards, and friends | Implemented pieces | Per-lane as designed |
| `ADV-*` / `PG-*` | Advanced-control families (PropertyGrid, StyledText, WebView) | Gated; see Chapter 28 | Mixed: Mock + Win32 proven so far |

Two conventions make this system work, and they are the ones to copy:

**Queries answer directly.** `theme_capabilities()`, `art_capabilities()`,
`Ui::gpu_surface_capabilities()` / `Ui::supports_capability()`, and the
advanced-controls `AdvancedHostCapabilities`/`EngineInfo` records tell you what a
lane *actually* does — version numbers, flags, supported sub-features. A "none"
beats aspirational "yes."

**Setters refuse loudly.** `GuiError::UnsupportedCapability("<name>")` is the
one-line refusal mechanism. It is *typed* (you can match on it), *named* (the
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
2. **Define "done" per feature** as a testable state on the required lanes, with any
   host-specific or specialized lanes marked explicitly.
3. **Pick a reference implementation** (their Mock) — the lane that is cheapest to
   run everywhere and whose tests are the semantic oracle.
4. **Give missing support a name** — one error type or status enum — so "not
   supported" is never a shrug.
5. **Record evidence per lane**, at the highest tier you actually ran, in a living
   matrix. Screenshots and smoke runs are cheap; claims are expensive when they are
   wrong.

## Summary

- A widget is done when Mock, GTK4, Win32, and Cocoa all have it and the tests and
  screenshots show it. The matrix records the gaps that remain.
- The matrix cells (`MATRIX-001`…`MATRIX-007`) say *where* something ran, and the
  levels (`L0`–`L4`) say *how much* it proved, from "it compiled" to "here is a
  screenshot." Always quote the level you actually reached.
- Things that are not widgets, such as accessibility, focus, theming, and GPU
  surfaces, are capability families. Each one follows the same pattern: a query
  tells you the truth, and a setter that cannot work refuses by name.
- "Not supported" comes in four typed answers. Silently doing nothing is never one
  of them.
- You can run your own app the same way: pick your platforms, define "done" as a
  test, keep one cheap reference platform, name every refusal, and write down the
  evidence.

## Try it

1. Open `docs/quality/testing-matrix.md` and find the row for a widget you have used in Part
   II. State its evidence tier per lane in one sentence, using the grammar above.
2. Search the codebase for `UnsupportedCapability` and list five distinct names it
   carries. For each, identify which chapter in this book describes the feature.
3. Draft (for your own project) a five-line parity policy using the five steps
   above. Compare it with `CONTRIBUTING.md`'s checklist; note what you left out.

*Sources:* `docs/quality/testing-matrix.md`, `docs/quality/test-plan.md`,
`CONTRIBUTING.md`, `AGENTS.md`, `crates/native-gui-core/src/access.rs`, `crates/native-gui-core/src/theme.rs`,
`crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/artprov.rs`,
`crates/native-gui-web/src/lib.rs`, `crates/native-gui-web/Cargo.toml`,
`crates/native-gui-web/tests/web_dom_contracts.rs`, `docs/screenshot-gallery.md`, `docs/backlog.md`
(`B-1181`…`B-1200`).

**Next:** [Chapter 23 — Porting a Widget End to End](ch-23-porting-a-widget.md) →
