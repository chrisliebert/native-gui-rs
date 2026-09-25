# Product Improvements Roadmap

This roadmap translates strategic improvements into executable milestones with acceptance criteria.

This roadmap is the execution plan for `prd.md` (PRD: native-gui-rs v1.0); each milestone maps to one or more PRD user stories. Android and iOS are intentionally outside this milestone set and are planned separately in [Mobile Platform Five-Year Plan](../platforms/mobile-platform-five-year-plan.md), backlog B-101 through B-117. Multi-agent sequencing across this desktop roadmap and the long-range programs is maintained in the [Five-Year Concurrent Execution Plan](five-year-concurrent-execution-plan.md).

## Program goals

- Achieve practical cross-platform parity across Windows, Linux, and macOS.
- Improve developer productivity through stronger declarative UX and testing.
- Increase production readiness: stability, accessibility, async behavior, and documentation.

The desktop roadmap also supplies prerequisites for mobile: M4 establishes the UI-thread task bridge, M7 accessibility, M11 scale/DPI behavior, and M15 the threading contract. None of these milestones implies that a mobile backend is already supported.

## Milestone table

| ID | Theme | Scope | Priority | Effort | Status |
|---|---|---|---|---|---|
| M1 | macOS backend parity | Implement Backend trait coverage and parity tests | P0 | XL | In development |
| M2 | Theming | Add Theme API, style tokens, and per-widget overrides | P1 | L | In progress |
| M3 | System theme integration | Light/dark detection plus runtime updates | P1 | M | In progress |
| M4 | Async bridge | Safe task scheduling and UI-thread message bridge | P1 | L | Shipped |
| M5 | State and data binding | Observable store with widget bindings | P1 | XL | In progress |
| M6 | Localization | Locale-aware text and formatting APIs | P1 | M | Shipped |
| M7 | Accessibility | Focus order, labels, keyboard navigation | P1 | L | In progress |
| M8 | Declarative macro | Ergonomic DSL for widget trees and bindings | P2 | L | Shipped |
| M9 | GUI builder round-trip | JSON import/export and live preview improvements | P2 | M | Shipped |
| M10 | Visual regression tests | Deterministic snapshots for Mock backend | P2 | M | In progress |
| M11 | DPI and UX polish APIs | Scale factor, icons, tooltips | P2 | M | In progress |
| M12 | Motion system | Basic transitions and animation timing callbacks | P3 | M | Planned |
| M13 | Drag and drop | In-app and OS file drag/drop behavior | P3 | L | Shipped |
| M14 | Window state persistence | Save and restore geometry/state | P3 | S | Planned |
| M15 | Threading contract hardening | Explicit Send/Sync policy and docs | P3 | S | In progress |
| M16 | WYSIWYG visual designer | Local desktop editor with palette, drag-and-drop canvas, property inspector, and live preview | P2 | XL | Shipped (v1) |

### Status legend and evidence (2026-09-14)

`docs/backlog.md` is the live source of task state; the statuses above summarize
it. **Shipped** means the milestone core landed and was verified; **In
progress** means implementation or evidence is partial; **Planned** means no
implementation row has started; **In development** marks the explicitly
unfinished platform program.

- **M1 — In development:** AppKit core, events, menus, dialogs, and the
  basic/collection widget catalog shipped (B-178/B-179/B-190/B-191); parity
  evidence and the table bridge remain open (B-180/B-181/B-200).
- **M2 — In progress:** theme tokens, overrides, and the Mock contract
  shipped (B-229); native application and screenshot evidence per lane is
  open (B-230).
- **M3 — In progress:** system detection, capability reporting, and
  `ThemeChanged` implemented (B-231); GTK/macOS runtime lanes pending.
- **M4 — Shipped:** bounded `UiProxy` command channel, wake hooks, and drain
  semantics (B-149).
- **M5 — In progress:** observable `Signal` store plus one-way `Bindings`
  writers shipped (B-151/B-259); two-way text binding is deliberately
  deferred until the IME echo rules settle.
- **M6 — Shipped:** locale chains, catalogs, plural rules, and number/date
  formatting (B-184).
- **M7 — In progress:** accessibility model, Win32 UIA/MSAA objects,
  focus/tab-order model, and Win32 focus application shipped
  (B-204/B-206/B-221/B-223/B-224); GTK AT-SPI and Cocoa NSAccessibility
  evidence open (B-205/B-207).
- **M8 — Shipped:** the declarative `ui!` macro (B-151) with per-node attributes and the `menu!` menu-bar macro (B-260), plus `Signal::update`;
  two-way text binding stays deliberately deferred until the IME echo rules settle.
- **M9 — Shipped:** versioned design JSON with validation and the live
  preview pipeline (B-055/B-057/B-059).
- **M10 — In progress:** screenshot manifest/gallery verification and
  canvas paint-evidence harness shipped (B-006/B-203); golden-image
  baselines open (B-329).
- **M11 — In progress:** tooltips on every backend (B-018/B-051) and stock
  art/DPI variants (B-232) shipped; cursor styles and indeterminate
  progress open (B-275/B-276).
- **M12 — Planned:** timers, transitions, and animated images tracked by
  B-163.
- **M13 — Shipped:** in-app row drag/drop and OS file drops
  (B-047/B-153); extended MIME payloads and drag previews open (B-162).
- **M14 — Planned:** window-state persistence tracked by B-269.
- **M15 — In progress:** the bounded UI-thread command proxy and documented
  Send/Sync rules shipped (B-149); the mobile-facing proxy contract is
  still a design row (B-138).
- **M16 — Shipped (v1):** palette, retained canvas, inspector, preview,
  undo/redo, and versioned JSON (B-054-B-060); the five-year improvement
  program is B-292.

### PRD and Backlog story mapping

- M1 → GH-005, B-150 (macOS Cocoa backend parity)
- M2, M3 → GH-013 (theming and system theme)
- M4 → GH-016 (async bridge)
- M5 → GH-012 (state and data binding)
- M6 → GH-015 (localization)
- M7 → GH-014 (accessibility)
- M8, M9 → GH-012, B-151 (declarative authoring and JSON round-trip)
- M10 → GH-018 (visual regression and parity gates)
- M11–M14 → GH-019, B-153 (polish APIs, CF_HDROP drag and drop)
- M15 → GH-016 (threading contract)
- M16 → GH-035 (WYSIWYG visual designer)
- Core Maintenance → B-152 (backend contributor guides)

## Milestone details

### M1: macOS backend parity

Deliverables:

- Implement full Backend trait in src/backend/macos_cocoa.rs.
- Match behavior for core widgets, menus, dialogs, and event polling.
- Add parity test cases covering create/update/event behavior.

Acceptance criteria:

- cargo test passes with macOS-specific test suite.
- At least 10 representative examples run on macOS backend.

### M2-M3: Theming and system theme

Deliverables:

- Introduce Theme struct with palette and spacing primitives.
- Add optional runtime theme update callback/event.
- Provide backend mappings for light and dark variants.

Acceptance criteria:

- Theme applies consistently across supported widgets.
- Runtime theme switch updates without process restart.

### M4: Async bridge

Deliverables:

- Add task scheduling API that marshals updates to the UI thread.
- Document threading contract and error model.

Acceptance criteria:

- Non-blocking network and disk example demonstrates responsive UI.

### M5: State and data binding

Deliverables:

- Introduce observable state container.
- Bind widget properties to state fields.

Acceptance criteria:

- Counter and form examples demonstrate two-way binding.

### M6-M7: Localization and accessibility

Deliverables:

- Locale injection API and localized text keys.
- Focus traversal and assistive labels.

Acceptance criteria:

- Keyboard-only navigation across key widget classes.

### M8-M10, M16: DSL, builder, WYSIWYG editor, and visual tests

Delivered so far: the `ui!` statement macro with per-node attributes and the
`menu!` menu-bar macro, plus `Signal` observability (B-151/B-260), the
versioned design document with JSON load/save, validation, and the live
preview pipeline (B-055/B-057/B-059), and screenshot manifest plus canvas
paint-evidence verification (B-006/B-203). Remaining scope below.

Deliverables:

- Procedural macro for declarative layout.
- GUI builder JSON round-trip.
- Local WYSIWYG desktop editor with palette, canvas, property inspector, and live preview (M16).
- Detailed design: `docs/design/wysiwyg-editor-design.md` (M16.1–M16.4 sequencing, about 10 weeks).
- Snapshot test harness in Mock backend.
- Snapshot threshold derivation (15 widgets): one snapshot per visual widget family — Tier 1 (4) plus Tier 2 (5) plus six core controls (`Window`, `Container`, `TextInput`, `TextArea`, `DataList`, `DataGrid`) = 15; dialogs, menus, and `VulkanCanvas` are covered by functional tests rather than snapshots.

Acceptance criteria:

- Snapshot tests prevent regressions for at least 15 widgets.

### M11-M15: polish and reliability

Deliverables:

- DPI scaling and tooltip/icon APIs.
- Window state persistence helpers.
- Explicit thread-safety docs and compile-time guarantees where possible.

Acceptance criteria:

- New APIs fully documented with examples and tests.

## Execution order

Phase 1:

- M1, M2, M3

Phase 2:

- M4, M5, M7

Phase 3:

- M8, M9, M10, M16

Phase 4:

- M6, M11, M12, M13, M14, M15

## Tracking

For each milestone, open one umbrella issue plus implementation sub-issues:

- API design
- Backend implementation (Mock, GTK, Win32, macOS)
- Tests
- Examples
- Documentation

Use labels:

- roadmap
- backend-parity
- api-design
- tests
- docs
- good-first-issue
