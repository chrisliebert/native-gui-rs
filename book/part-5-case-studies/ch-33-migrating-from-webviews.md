# Chapter 33 — Migrating from Webview Shells and Toolkits

![Chapter 33 Illustration](../media/ch33-1792464314974-f4680d62.jpg)

> **The Looming Shadows**  
> *At a candle-lit circular table, three mortal leaders—a matriarch in feathered mantle, a battle-weary soldier, and a young scout—pour over open grimoires and treaties. Looming directly behind their chairs are two massive, horned shadow beasts with hollow eyes, resting heavy skeletal claws upon the chair backs in a silent reminder of the monstrous pacts of the past.*
>
> **The Engineering Reality**  
> Old decisions cast long shadows. Teams that built on Electron or another webview shell often find themselves living with large memory use, extra processes, and a message-passing layer between their UI and their real code. This chapter is a plain map for moving off that: what moves over cleanly, what needs redesign, what does not survive, and how to translate wxWidgets, Qt, and GTK habits into the shared model one stage at a time, with the old app still shippable throughout.

Say your team ships a chat app built on a webview: a browser engine inside a native
window, drawing an HTML interface. It works, but it is big, it starts slowly, and
every button click has to cross from JavaScript to your Rust code through a
message-passing layer (IPC, inter-process communication). You are wondering whether
to move to native controls, and how to do it without stopping work for a year.

Migration chapters are usually written by vendors with a stake in the answer. This
one tries a different approach: it states what moves cleanly, what needs redesign,
what does not survive, and what the repository's own audit documents can do to turn
your existing UI vocabulary into a concrete plan. The translation tables below are
built from three real audits in this repository — wxWidgets, Qt, and GTK — plus the
webview comparison evidence.

**In this chapter:**

- Migrating from a webview shell: what actually changes.
- The sample audits as migration maps (Covered / Composable / Blocked / Out of scope).
- Translation tables: wxWidgets, Qt, and GTK idioms → shared model.
- The staged migration plan that keeps you shippable.
- Traps, listed.

## From a webview shell

If your application is Electron or Tauri, the migration question is not "can the
widgets be replaced" — it is "what was the web platform *doing* for you." Sort your
screens into three buckets before writing code:

| Bucket | Examples | Migration posture |
|---|---|---|
| Application UI | toolbars, forms, tables, menus, dialogs, preferences | **Direct**: this is the library's home turf; audit with the widget reference |
| Document/content rendering | rich text, charts, embedded documents | **Engineered**: Canvas/Vulkan or keep a webview surface for that region (advanced WebView is the long-term answer, Chapter 28) — do not hand-roll a browser |
| Web-specific affordances | deep CSS theming, DOM scripting hooks, web extensions | **Redesign**: native idioms replace them; budget real time and check the brand/token system (Chapter 12) |

What changes structurally, in order of impact:

1. **The IPC boundary disappears.** Every serialized update becomes a direct call;
   your "send state to the UI" layer collapses into model methods plus a render
   pass. Expect to *delete* code, not port it (this is the pleasant surprise).
2. **The event model changes shape.** DOM listeners become `UiEvent`s and routes;
   the mental move is "capture an id at build, answer a typed message" (Chapter 7)
   instead of "query the DOM at event time."
3. **Styling becomes tokens plus platform chrome.** If your product identity lives
   in CSS, this is the migration's largest cost. The token model plus `Theme` gives
   you brand-level control; the rest becomes platform-native by design — which was
   the point of migrating.
4. **Testability improves immediately.** The `mock_*` twin pattern (core + headless
   walkthrough) replaces browser automation for logic-level coverage; keep browser
   tooling only for any webview *content* you retain.

The measured expectations (Chapter 1's numbers, regenerable with
`scripts/benchmarks/run_comparison.ps1`): single-digit-megabyte binaries and
mid-teen working sets for a bare Win32 window, versus Tauri's ~6.7 MiB / ~29.6 MiB
and Electron's far larger footprint. Quote them from the document, with its caveats,
or regenerate — never from memory.

Drawn out, the two architectures make the structural win concrete:

```mermaid
flowchart TB
  subgraph SHELL[Webview shell - Tauri or Electron]
    WUI[App UI: HTML, CSS, JS] --> ENGINE[WebView engine process: DOM and JS runtime]
    ENGINE <--> IPC[IPC bridge: serialize, send, deserialize]
    IPC <--> WCORE[Rust application core]
    ENGINE --> WSW[OS window and webview surface]
  end
  subgraph NATIVE[Native GUI]
    NUI[Rust app: shared Ui and WidgetSpec] --> NSEAM[Backend seam]
    NSEAM --> NCTRL[Native controls: Win32 HWND, GTK4, Cocoa AppKit, Web DOM, TUI Grid]
  end
```

*Figure 33.1: Webview shell versus native controls — the engine process, JS runtime, and IPC bridge disappear when the UI is the platform's own controls (architecture from docs/audits/the-webview-tax.md; the footprint rows this chapter quotes live there and in docs/benchmarks/comparison.md).*

The diagram is one half of the comparison; the other is what the runtime costs at
rest. The reference run measures bare windows — identical empty widget graphs, so
the rows are the framework floor, not an application budget:

[![Bare-window post-show working set and private commit: Native GUI 16.34 MiB (2.44 MiB private commit), Tauri 29.18 MiB, egui 65.08 MiB, iced 129.00 MiB, and Electron 105.12 MiB main / 315.36 MiB process tree floor.](../../docs/visualizations/process-memory-breakdown.svg)](../../docs/visualizations/process-memory-breakdown.svg)
*Figure 33.2: Bare-window post-show working set and private commit from docs/benchmarks/comparison.json and comparison-webview.json, Windows 11 ARM64, 2026-09-25, sampled with the standard 3-second post-show protocol. While Tauri reports 29.18 MiB for its shell wrapper, it excludes the underlying WebView2 browser runtime; Electron's honest runtime floor requires 315.36 MiB across its 4-process tree. Native GUI operates at 16.34 MiB working set with only 2.44 MiB private commit.*

## The audits as migration maps

The repository scanned the wxWidgets, Qt, and GTK sample suites and classified every
sample family by what this library can do about it:

- **Covered** — the capability exists with comparable scope.
- **Composable** — buildable from existing primitives (possibly with more
  application code than the original toolkit needed).
- **Blocked** — needs a library capability; each has a backlog row.
- **Out of scope** — deliberately not this library's job.

This method is the migration deliverable you should demand (and, for your own
toolkit, produce): it converts "we use a grid with frozen panes and cell editors"
into "`DataGrid` + frozen panes (covered) + cell editors (covered) + X (row B-nnn)."
Run your own inventory through the same four labels; the audit documents are the
worked examples, including *Composable* verdicts that accept more code for the same
result, and *Blocked* rows.

## Translation tables

### wxWidgets idioms → shared model

| wxWidgets | Here | Notes |
|---|---|---|
| `wxFrame` / `wxDialog` / `wxPanel` | `Window` / dialog windows / `Container` | Create-once dialogs, show/hide (Chapter 11) |
| Sizers (`wxBoxSizer`, `wxFlexGridSizer`) | Containers + layout styles (`flex_grow`, `flex_wrap`, `gap`, alignment) | Layout is declared, resolver is shared (Chapter 8) |
| `wxButton`, `wxTextCtrl`, `wxListCtrl`, `wxTreeCtrl`, `wxGrid` | `Button`, `TextInput`/`TextArea`, `ListView`/`DataList`, `TreeView`, `DataGrid` | Grid caveats live in Chapters 13/29 |
| `wxPropertyGrid` | *In progress*: property model landed; grid UI gated (Chapter 28) | Do not schedule on it without checking the lane matrix |
| Menus/accelerators | Menu APIs + shortcut grammar | Accelerator contract (Chapter 9) |
| `Bind`/event tables | `Routes` + deferred actions | Translate-then-act (Chapter 6) |
| `wxTimer` | Idle-debounce pattern over `wait_event` + workers | Chapter 16 |
| `wxWebView` | *Program*: `webview` feature, gated (Chapter 28) | Plan around it, don't block on it |

### Qt idioms → shared model

| Qt | Here | Notes |
|---|---|---|
| `QWidget` trees, layouts | Widget graph + containers | Same tree intuition |
| Signals/slots | `UiEvent` + `Routes<M>` | Routes are "slots" with typed payloads |
| `QAbstractItemModel` | `DataGridModel` (grid) / core models | Grid-specific today (Chapter 13) |
| `QDialog` + `exec()` | Confirm flow + tokens; create-once prompt windows | No nested event loops (`DialogResponse`) |
| `QSettings` | Versioned JSON under `app_data_dir` | Chapter 16's pattern |
| `QThread` + queued connections | `UiProxy` command queue | Chapter 15 |
| `QSS` stylesheets | `Theme` tokens + overrides | Platform chrome wins by design |

### GTK idioms → shared model

If you are already on GTK4, your widgets map almost one-to-one (Chapter 20's table),
your signals become queued `UiEvent`s, and your hardest changes are: giving up direct
`gtk4` access in application code (the lane owns it), adopting the shared focus
model, and replacing `GtkBuilder`/`.ui` files with either code or the WYSIWYG
document format (Chapter 32) — note the latter's gated status in the coverage
ledger.

## The staged migration plan

The pattern that keeps a migration shippable — and the one this repository's own
growth history demonstrates in reverse (capabilities arriving one row at a time):

1. **Extract the core first.** Take one screen and move its *logic* into a
   backend-agnostic module with unit tests — before any UI exists. You now own a
   testable spec of that screen's behavior.
2. **Build the twin.** A headless walkthrough of the core (Chapter 6's pattern)
   becomes the screen's acceptance test for every later step.
3. **Rebuild the shell screen-by-screen.** Native shell over the proven core; wire
   events with routes; keep the old app running until the screen reaches parity.
4. **Migrate the shell's edges last** (menus, dialogs, drag-and-drop) — they carry
   the platform conventions you are adopting, and their library support is the most
   capability-sensitive.
5. **Retire, don't rewrite, the webview regions.** Any content that needs an engine
   stays behind a gated surface until the `webview` family matures; a two-surface
   app (native chrome + embedded content) is a legitimate steady state.

## Traps, listed plainly

- **Porting idioms literally.** A sizer recreated as absolute positions, or a
  signal graph recreated as callback spaghetti, imports the old architecture into
  the new toolkit. Translate *intent* (fluid layout, typed messages), not syntax.
- **Underestimating theming.** If your brand is CSS-carried, plan a token redesign
  (Chapter 12) as a first-class workstream.
- **Assuming cross-platform dialog/shortcut uniformity.** The contracts are uniform
  (Chapters 10–11); the pixels and keybindings are the platform's.
- **Blocking the new loop.** Migrating usually surfaces latent async problems; the
  proxy-command pattern is not optional for I/O-heavy screens.
- **Scheduling on gated capability.** PropertyGrid-inspectors, code editors, and
  embedded web content have real roadmap positions; read the lane matrix before
  promising dates.
- **Skipping evidence.** The migration is done when your matrix says so — cores
  tested, shells smoke-run per lane, key screens captured — not when the demo looks
  right on one machine.

## Summary

- Start by sorting screens: application UI migrates directly, content rendering gets
  engineered (canvas/GPU/gated webview), web affordances get redesigned.
- The structural wins are real: no IPC boundary (delete code), typed routing, token
  theming, headless twin testing.
- The wx/Qt/GTK sample audits are migration maps that label every screen with one
  of four verdicts; produce equivalents for your toolkit inventory.
- Translation tables cover the common idioms; the recurring rule is translate intent,
  not syntax.
- Stage the migration: core → twin → shell → edges → retire; keep the old app
  shippable throughout.
- Traps are predictable; schedule around gated capabilities and prove completion
  with evidence, not demos.

## Try it

1. Inventory one real screen from an application you maintain into the four audit
   labels (Covered/Composable/Blocked/Out of scope). For every Blocked item, search
   `docs/backlog.md` for its row — if none exists, that is a filing to make.
2. Migrate the screen's *logic* only (step 1 of the plan) in a scratch branch: core
   module + unit tests, no UI. Measure how much behavior was hiding in event
   handlers.
3. Read `docs/audits/qt-sample-audit.md` or `docs/audits/wxwidgets-sample-audit.md` end to end and
  note two *Composable* verdicts: they are the cost center of migration
   plans, and worth quoting in your own estimates.

*Sources:* `docs/audits/the-webview-tax.md`, `docs/benchmarks/comparison.md`,
`docs/benchmarks/comparison.json`, `docs/benchmarks/comparison-webview.json`,
`docs/visualizations/process-memory-breakdown.svg`,
`docs/audits/wxwidgets-sample-audit.md`, `docs/audits/qt-sample-audit.md`, `docs/audits/gtk-sample-audit.md`,
`docs/examples-index.md`. Tracker rows behind this chapter: `B-357` (the
Electron packaging cells — still pending).

**Next:** [Part VI — Contributing and the Future](../part-6-contributing-and-future/00-part-intro.md) →
