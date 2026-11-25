# Project Timeline

A chronological visualization of everything delivered in `native-gui`, from the first commit on **2026-02-28** through the backlog snapshot on **2026-09-14** — eight eras spanning genesis, a v0.1.1 bootstrap, a first platform expansion, a six-month dormancy, and the September delivery waves that followed.

Sources: git history (145 commits across 12 active days), [`CHANGELOG.md`](../../CHANGELOG.md), and the `DONE <date>` markers in [`backlog.md`](../backlog.md). See [How this timeline was built](#how-this-timeline-was-built) for the method and caveats.

> **Rendering note** — the figures are Mermaid diagrams and render in the VS Code Markdown preview, on GitHub, and in any Mermaid-capable viewer. This page is a point-in-time snapshot; regenerate it with the commands in the last section.

## At a glance

| Metric | Value |
|---|---|
| Commits | 145 across 12 active days (2026-02-28 → 2026-09-14) |
| Largest single day | 77 commits on 2026-09-12 |
| Longest gap | 182 days of dormancy (2026-03-07 → 2026-09-04) |
| Backlog items completed | 164 rows marked done (~48% of the 342 rows filed); 162 carry dated completion logs |
| Backlog still open or claimed | 178 rows |
| Widget kinds | 27 (every kind has a native example, Mock coverage, and reference docs) |
| Examples | 50 native `gui_*` + 47 headless `mock_*` + 3 prototype binaries, backed by 31 shared `apps/native-gui-examples/examples/common/` cores |
| Tests | ~220 library/framework test functions + ~240 in examples and shared cores |
| Documentation | 44 maintained docs plus generated screenshot galleries |
| Automation | 20 CI / capture / verification scripts, an MCP tooling server, and 5 agent skills |

## Era timeline

```mermaid
timeline
    title native-gui delivery timeline - 2026
    section Genesis
        2026-02-28 : Repository seeded from the initial generation prompt
    section Bootstrap - v0.1.0 to v0.1.1
        2026-03-01 : v0.1.0 to v0.1.1 - 8 commits : Menus, context menus, event dispatch : Calculator, DataList, DataGrid, clipboard : Widget positioning and background colors
    section Platform expansion
        2026-03-05 : Vulkan canvas with spinning cube : Multi-widget and spin-control examples
        2026-03-06 : Per-widget example suite and GUI builder app : First macOS Cocoa backend cut
    section Dormancy
        2026-03-07 to 2026-09-04 : No commits for 26 weeks
    section Re-engagement - macOS design and app demos
        2026-09-05 : Notepad clone example : macOS requirements, detailed design, and test-plan docs
        2026-09-06 : Vulkan paint refactor : Dependency and README refresh
    section Test-matrix and backlog sprint
        2026-09-07 : 30 commits, 48 backlog items done : CI test matrix and verification scripts : PRD and defense critical analysis : Todo board app pair and lifecycle APIs : File manager epic, phases 1-3 : WYSIWYG editor core and commands
        2026-09-08 : 16 backlog items done : Notepad and calculator cores with Mock walkthroughs : Interactive DataGrid example : Docs map and launch-blog assets
        2026-09-09 : Canvas render path verified
    section Delivery wave
        2026-09-11 : Win32 Canvas painting implemented
        2026-09-12 : 77 commits, 36 backlog items done : Cocoa controls, dialogs, collections : Accessibility and Win32 IAccessible bridge : Focus, tab order, keyboard, IME : Theming and system light/dark : Photo gallery and paint programs : Async UiProxy and DX suite : MCP server and benchmarks : Win32 control visual parity
        2026-09-13 : 33 backlog items done : Win32 auto-layout and nested layout fixes : Canvas paint-evidence harness : Paint Save As and close guard : Example tests wired into CI
        2026-09-14 : 28 backlog items done to date : PropertyGrid model and advanced-controls RFC : Gallery and release evidence for photo gallery and paint : Widget-twin walkthroughs and launch-blog card rebuilds : Project timeline visualization
```

*Figure 1 — Project timeline. One line per era; events are the headline deliveries, with commit and backlog counts in the tables below.*

## Phase gantt

```mermaid
gantt
    title Delivery phases - gaps are dormant windows with no commits
    dateFormat YYYY-MM-DD
    axisFormat %Y-%m
    section Genesis and bootstrap
        First commit and v0.1.1 core :done, g1, 2026-02-28, 2d
    section Platform expansion
        Vulkan canvas, example suite, first Cocoa cut :done, g2, 2026-03-05, 2d
    section Dormancy
        No commits :crit, g3, 2026-03-07, 182d
    section Re-engagement
        Notepad and macOS design docs :done, g4, 2026-09-05, 2d
    section Test-matrix and backlog sprint
        CI matrix, PRD, file manager, WYSIWYG :done, g5, 2026-09-07, 2d
        Consolidation :done, g6, 2026-09-09, 3d
    section Delivery wave
        Win32 Canvas :done, g7, 2026-09-11, 1d
        Backends, accessibility, theming, apps, tooling :done, g8, 2026-09-12, 1d
        Win32 layout and polish :done, g9, 2026-09-13, 1d
        Backlog, PropertyGrid, timeline, docs :active, g10, 2026-09-14, 1d
```

*Figure 2 — Delivery phases. The red bar is the 26-week dormancy window; `active` marks the current snapshot day.*

## Delivery tempo

Commits per active day (one block ≈ 2.5 commits):

| Day | Commits | Tempo |
|---|---:|---|
| 2026-02-28 | 1 | ▏ |
| 2026-03-01 | 8 | ███ |
| 2026-03-05 | 2 | █ |
| 2026-03-06 | 2 | █ |
| 2026-09-05 | 2 | █ |
| 2026-09-06 | 5 | ██ |
| 2026-09-07 | 30 | ████████████ |
| 2026-09-08 | 8 | ███ |
| 2026-09-11 | 1 | ▏ |
| 2026-09-12 | 77 | ██████████████████████████████ |
| 2026-09-13 | 8 | ███ |
| 2026-09-14 | 1 | ▏ |

## Eras

| # | Era | Dates | Commits | Items done | Headline work |
|---|-----|-------|--------:|-----------:|---------------|
| 1 | Genesis | 2026-02-28 | 1 | — | Repository seeded |
| 2 | Bootstrap (v0.1.0 → v0.1.1) | 2026-03-01 | 8 | — | Menus, event dispatch, calculator, data widgets, styling |
| 3 | Platform expansion | 2026-03-05 – 03-06 | 4 | — | Vulkan canvas, example suite, GUI builder, first Cocoa cut |
| 4 | Dormancy | 2026-03-07 – 09-04 | 0 | — | No activity (26 weeks) |
| 5 | Re-engagement | 2026-09-05 – 09-06 | 7 | — | Notepad demo, macOS design docs, repo refresh |
| 6 | Test-matrix and backlog sprint | 2026-09-07 – 09-08 | 38 | 64 | CI/test infrastructure, PRD, file manager, WYSIWYG, app cores |
| 7 | Consolidation | 2026-09-09 – 09-11 | 1 | 1 | Canvas render verification, Win32 Canvas painting |
| 8 | Delivery wave | 2026-09-12 – 09-14 | 86 | 97 | Cocoa, accessibility, input, theming, app programs, tooling, Win32 parity |
| — | **Total** | **2026-02-28 – 2026-09-14** | **145** | **162 dated** | Four backends, 27 widget kinds, 342 backlog rows filed |

```mermaid
pie showData
    title Backlog items completed by era
    "Sprint 09-07 to 09-08" : 64
    "Consolidation 09-09 to 09-11" : 1
    "Delivery wave 09-12 to 09-14" : 97
```

*Figure 3 — Where the backlog work concentrated, by era.*

### 1. Genesis — 2026-02-28

- First commit: the initial project generation prompt that bootstrapped the repository.

### 2. Bootstrap, v0.1.0 → v0.1.1 — 2026-03-01 (8 commits)

- Menu bar and context-menu support, event dispatch, plus the first tutorial and examples.
- Calculator example and widget size management.
- Widget positioning and background colors; `DataList` and `DataGrid` data widgets with clipboard APIs; menu-item shortcuts — captured in the **[0.1.1] changelog entry dated 2026-03-01**.

### 3. Platform expansion — 2026-03-05/06 (4 commits)

- **VulkanCanvas** with a spinning-cube demo and X11 integration.
- Multi-widget and spin-control examples.
- Full per-widget example suite and a GUI builder app.
- First **macOS Cocoa backend** implementation.

### 4. Dormancy — 2026-03-07 → 2026-09-04

- No commits for roughly 26 weeks (182 days).

### 5. Re-engagement — 2026-09-05/06 (7 commits)

- **Notepad clone** example with basic file operations and menu support.
- macOS backend **requirements, detailed design, and test plan** documents.
- Vulkan paint example refactor and fixes; dependency and README refresh.

### 6. Test-matrix and backlog sprint — 2026-09-07/08 (38 commits, 64 items)

The backlog became the coordination surface, and the project moved to a Mock-first verification regime.

- **Infrastructure**: `B-001`–`B-008` (example compile fixes, `docs/quality/testing-matrix.md`, `.config/nextest.toml`, headless GTK runner, screenshot manifest + verifier scripts).
- **Product**: `docs/prds/prd-core.md` (originally `prd.md`, `GH-001`–`GH-019`), defense-style critical analysis, `ADOPTERS.md`, backlog ID hygiene.
- **Library**: widget lifecycle — `remove`/`hide`/`set_enabled` (`B-012`), blocking event loop helper (`B-014`), declarative builders for every `WidgetKind` (`B-015`), selection index (`B-017`), `TextSubmitted` + tooltips (`B-018`), app data directory (`B-019`), programmatic confirm dialogs (`B-032`), `activate`, context menus (`B-046`), drag-and-drop (`B-047`), OS text clipboard (`B-052`).
- **Apps**: kanban todo-board pair (`B-010`, hardened by `B-016`/`B-018`/`B-020`), the **file-manager epic across phases 1–3** (`B-022`–`B-028`, `B-039`–`B-050`: core `Fs` model, GUI shell, ops, search, tabs, properties, context menu, drag-and-drop, bookmarks, dual pane), notepad and calculator cores with Mock walkthroughs (`B-033`–`B-038`, `B-186`/`B-187`), interactive DataGrid example (`B-061`).
- **WYSIWYG editor**: document/JSON/commands/interaction cores (`B-055`/`B-056`), Canvas widget with pointer/keyboard events (`B-054`/`B-057`/`B-058`), editor shell (`B-059`).
- **Docs and launch assets**: docs inventory + map (`B-065`/`B-066`), launch blog with branded screenshots (`B-062`/`B-064`), image-widget fix (`B-063`).

### 7. Consolidation — 2026-09-09/11 (1 commit, 1 item)

- Canvas render path verified across lanes (`B-057`).
- Win32 `Canvas` painting implemented via GDI `WM_PAINT` (`B-201`, committed 09-11).

### 8. Delivery wave — 2026-09-12 → 2026-09-14 (86 commits, 97 items)

The largest burst in the project — three days that took the library from "two solid backends" to a four-backend platform with full app programs and tooling.

- **macOS Cocoa backend**: core trait implementation (`B-178`/`B-179`), basic-control catalog (`B-190`), dialogs and Canvas (`B-191`), `NSTableView` collections bridge (`B-200`), accessibility mapping (`B-207`), clippy wall cleared (`B-177`).
- **Accessibility**: portable model (`B-204`), Win32 `IAccessible` bridge including standard controls (`B-206`/`B-221`), `gui_access`/`mock_access` example pair (`B-208`).
- **Input**: portable focus and tab order with native application (`B-223`/`B-224`), keyboard/char/IME contract (`B-225`/`B-228`), tab-order and keyboard example pairs (`B-226`).
- **Theming**: token model (`B-229`), native application on all backends (`B-230`), system light/dark detection (`B-231`).
- **Win32 parity campaign**: auto child layout (`B-209`), native control rendering (`B-210`–`B-220`), nested-container layout + resize reflow (`B-354`), DataGrid row painting (`B-355`), owner-drawn button backgrounds (`B-360`), CI lanes restored (`B-347`).
- **App programs**: photo gallery (`B-238`–`B-243`, `B-315`/`B-316`: core, thumbnails, shell, viewer, inspector, docs), paint app (`B-248`/`B-249`, `B-272`/`B-273`, `B-305`, `B-342`, `B-353`: engine, canvas surface, shell core, close guard, Save As), stock art/icon provider (`B-232`), controls lab (`B-145`), preferences (`B-146`), background tasks (`B-149`), localization (`B-184`), `ui!` macro (`B-151`).
- **Developer experience**: app bootstrap runner (`B-256`), handler-context runners (`B-257`), typed event routes (`B-258`), retained bindings (`B-259`), DX research (`B-246`).
- **Tooling**: `native-gui-mcp` server with serialized backlog coordination (`B-280`–`B-282`), Criterion benchmark suite (`B-326`) and framework comparison (`B-194`), backlog hygiene checker rounds (`B-308`, `B-312`, `B-346`), repository artifact cleanup (`B-313`), agent skills.
- **Advanced-controls program**: five-year plans and sample-audit docs, architecture RFC (`B-358`), typed PropertyGrid model (`B-072`), native productivity-controls design (`B-092`).
- **Docs and communications**: Qt/GTK/wxWidgets sample audits, EULA draft, monetization research, PhD-defense remediation, screenshot galleries with release evidence (`B-243`/`B-250`), and this project-timeline visualization (`B-361`).

## Where the effort landed

| Workstream | What shipped |
|---|---|
| Backends | Mock (always-on test backend), GTK4, Win32 (visual + layout parity work through 2026-09-14), Cocoa (core, controls, dialogs, collections, accessibility) |
| Widgets | 27 `WidgetKind`s, each with a native example, Mock coverage, and reference docs |
| App examples | Todo board, file manager, notepad, calculator, photo gallery, paint, WYSIWYG editor, controls lab, preferences, background tasks, art provider, accessibility, localization, tab order, keyboard/IME |
| Library capabilities | Widget lifecycle, automatic layout, confirm dialogs, context menus, drag-and-drop, OS clipboard, focus and tab order, accessibility, theming, async `UiProxy`, DX (`app`, `Routes`, `Bindings`, `ui!`) |
| Test and CI | L0–L4 matrix, nextest profile, headless GTK smoke runner, screenshot manifests + gallery verifier, coverage and backlog hygiene checkers, platform CI lanes, Criterion benchmarks |
| Tooling | `native-gui-mcp` server (backlog + repo knowledge), agent skills (`add-widget`, `test-matrix`, `cocoa-backend`, `macos-verify`, `gallery-review`) |
| Docs and communications | PRD plus three app PRDs, five-year plans, upstream sample audits, launch blog + brand kit, EULA draft, business plan |

## Related reading

- [Examples Index](../examples-index.md) — every runnable example and its headless twin; screenshots live in the [Screenshot Gallery](../screenshot-gallery.md).
- [Testing Matrix](../quality/testing-matrix.md) — the current platform/backend status behind the delivery claims.
- [Widget Reference](../reference/widget-reference.md) — the shared widget API surface built across these eras.
- [Widget Expansion Roadmap](widget-expansion-roadmap.md) — doc-first designs feeding the later eras.
- [Backlog](../backlog.md) — the live coordination log behind the completion counts.
- [`CHANGELOG.md`](../../CHANGELOG.md) — the release-level record.

## How this timeline was built

Data was collected on 2026-09-14 from the repository itself — nothing is estimated:

- **Commits and active days** — `git log --format='%ad %h %s' --date=short` (145 commits; daily counts 1 / 8 / 2 / 2 / 2 / 5 / 30 / 8 / 1 / 77 / 8 / 1).
- **Backlog completions per day** — `Select-String -Path docs/backlog.md -Pattern 'DONE (\d{4}-\d{2}-\d{2})'` (09-07: 48, 09-08: 16, 09-09: 1, 09-12: 36, 09-13: 33, 09-14: 28).
- **Versions** — `CHANGELOG.md` (`[0.1.0]` initial release, `[0.1.1]` dated 2026-03-01, `[Unreleased]` carrying the 2026-09 delivery log).

Caveats:

- The shared backlog only starts on 2026-09-07, so earlier work is visible only through git and the changelog; pre-backlog eras therefore show commits but no item counts.
- 2026-09-14 counts were refreshed mid-day (07:45 UTC) while concurrent agents were still active; work committed after that point will not appear until the file is regenerated.
- "Items done" counts rows in `docs/backlog.md`, not story points; several rows span multi-file library changes.
