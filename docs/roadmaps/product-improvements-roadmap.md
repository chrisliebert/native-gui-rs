# Product Improvements Roadmap

This roadmap translates strategic improvements into executable milestones with acceptance criteria.

This roadmap is the execution plan for `docs/prds/prd-core.md` (PRD: Native GUI v1.0); each milestone maps to one or more PRD user stories. Multi-agent sequencing across this desktop roadmap and the long-range programs is maintained in the [Five-Year Concurrent Execution Plan](five-year-concurrent-execution-plan.md).

## Program goals

- Achieve practical cross-platform parity across Windows, Linux, and macOS.
- Improve developer productivity through stronger declarative UX and testing.
- Increase production readiness: stability, accessibility, async behavior, and documentation.

The desktop roadmap provides the architectural foundation: M4 establishes the UI-thread task bridge, M7 accessibility, M11 scale/DPI behavior, and M15 the thread-safety contract. Event-loop wake support remains backend-specific.

## Milestone table

| ID | Theme | Scope | Priority | Effort | Status |
|---|---|---|---|---|---|
| M1 | macOS backend parity | Implement Backend trait coverage and parity tests | P0 | XL | Shipped |
| M2 | Theming | Add Theme API, style tokens, and per-widget overrides | P1 | L | In progress |
| M3 | System theme integration | Light/dark detection plus runtime updates | P1 | M | In progress |
| M4 | Async bridge | Safe task scheduling and UI-thread message bridge | P1 | L | Shipped |
| M5 | State and data binding | Observable store with widget bindings | P1 | XL | In progress |
| M6 | Localization | Locale-aware text and formatting APIs | P1 | M | Shipped |
| M7 | Accessibility | Focus order, labels, keyboard navigation | P1 | L | Shipped |
| M8 | Declarative macro | Ergonomic DSL for widget trees and bindings | P2 | L | Shipped |
| M9 | GUI builder round-trip | JSON import/export and live preview improvements | P2 | M | Shipped |
| M10 | Visual regression tests | Deterministic snapshots for Mock backend | P2 | M | Shipped |
| M11 | DPI and UX polish APIs | Scale factor, icons, tooltips | P2 | M | Shipped |
| M12 | Motion system | Basic transitions and animation timing callbacks | P3 | M | Planned |
| M13 | Drag and drop | In-app and OS file drag/drop behavior | P3 | L | Shipped |
| M14 | Window state persistence | Save and restore geometry/state | P3 | S | Shipped |
| M15 | Threading contract hardening | Explicit Send/Sync policy and docs | P3 | S | Shipped |
| M16 | WYSIWYG visual designer | Local desktop editor with palette, drag-and-drop canvas, property inspector, and live preview | P2 | XL | Shipped (v1) |
| M17 | Embedded GPU & Canvas degradation | GPU surface capability discovery, degradation contract, and Metal bridge (CAP-022, CAP-026) | P3 | M | Planned |
| M18 | Competitive task benchmarks | Equivalent forms, data-table and live-log jobs versus Rust GUI alternatives; reproducible KPI deltas and evidence-gated reports | P1 | L | Planned |
| M19 | Native end-to-end automation | Owned in-process driver, locators, native actions, bounded waits and window/widget/dialog captures behind opt-in `e2e` feature | P1 | XL | In progress (core and initial native adapters) |
| M20 | Original owned layout engine | Delivered repository-owned Rust algorithms and public types; verified flex/grid, native allocation and clean dependency removal | P1 | XL | Completed |

**M20 scope:** the [owned layout engine specification](../design/owned-layout-engine.md)
and epic B-1080 delivered the approved direction: original code, replacing
the external solver with repository-owned algorithms across all platforms.
B-1082 froze the supported contract; B-1084/B-1087 established the API boundary
and independent corpus/baselines; B-1089, B-1091-B-1096 implemented and gated the
solver; B-1097-B-1099 provided separate Win32, GTK4 and Cocoa runtime evidence;
B-1100 and B-1119 completed full cutover and removed the external dependency,
bridge code, and active references.

**M18 scope:** the [Competitive Task Benchmark Epic](../prds/competitive-task-benchmarks/epic.md)
defines Linux-first comparisons against egui, iced, Slint, fltk-rs and required
Tauri, followed by separate Windows/macOS evidence. Tauri coverage includes
loaded interaction latency, worker-to-visible data delivery, idle/background
cost and repeated view resource growth, with webview-wide accounting.
B-769/B-779 define the plan; B-770-B-778 and B-780/B-781 implement
contracts, adapters, instrumentation, analysis and publication.
The W2-L amendment (B-782-B-785) adds 10k/100k/1m rows at 8/32 columns,
resident versus lazy/file-backed profiles, interactive/update/memory tests and
generated independently reviewed proof bundles. Large-grid claims wait for
B-785; base pilot evidence cannot establish million-row performance.
Existing bare-window measurements are not completed-task comparisons. No minimum native-gui
advantage is required; correctness, reproducibility and losses remain visible.

### Status legend and evidence (reviewed 2026-10-02)

`docs/backlog.md` is the live source of active task state, while
`docs/backlog-archive.md` records completed history; the statuses above
summarize both. **Shipped** means the milestone core landed and was verified;
**In progress** means implementation or evidence is partial; **Planned** means no
implementation row has started.

- **M1 — Shipped:** the AppKit Cocoa backend implementation in `crates/native-gui-cocoa/src/lib.rs`
  is complete with modern `objc2` (0.6.4), `objc2-foundation` (0.3.2), and
  `objc2-app-kit` (0.3.2) (B-632). B-645 verified live execution and
  interactions for core and collection controls on Apple Silicon; the current
  gallery has 56/61 window-scoped captures (two Vulkan cells unsupported, three
  captures pending; B-696). Captures establish rendering, not interaction
  coverage. This
  milestone does not mean every shared capability maps to Cocoa: for example,
  `VulkanCanvas` remains unsupported pending the [CAP-026 cross-platform GPU bridge degradation contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-gpu-surface-contract.md)
  (capability discovery via `ui.supports_capability("vulkan_surface")`, typed `GuiError::UnsupportedCapability`,
  diagnostic placeholders, and forward-looking `CAMetalLayer` bridging), and the current platform matrix remains
  authoritative for capability status.
- **M2 — In progress:** theme tokens, overrides, and native mappings are
  implemented; full Cocoa runtime execution is verified (B-645), and Cocoa
  background-color rendering and container flow defects were resolved in B-650
  (TextArea documentView background painting, verified 6-widget color
  application in `gui_widget_background_colors`).
- **M3 — In progress:** system-theme detection, capability reporting, and
  `ThemeChanged` are implemented; full Cocoa runtime execution and theme event
  propagation are verified (B-645).
- **M4 — Shipped:** bounded `UiProxy` command channel and UI-thread drain
  semantics (B-149). Wake hooks are implemented by Mock and Win32; GTK4 and
  Cocoa use the default no-hook path and drain queued commands on a later
  organic event.
- **M5 — In progress:** observable `Signal` store plus one-way `Bindings`
  writers shipped (B-151/B-259); two-way text binding is deliberately
  deferred until the IME echo rules settle.
- **M6 — Shipped:** locale chains, catalogs, plural rules, and number/date
  formatting (B-184).
- **M7 — Shipped:** the accessibility model, native accessibility bridges, and
  focus/tab-order application are implemented. Wider UI Automation support
  remains future scope.
- **M8 — Shipped:** the declarative `ui!` macro (B-151) with per-node attributes and the `menu!` menu-bar macro (B-260), plus `Signal::update`;
  two-way text binding stays deliberately deferred until the IME echo rules settle.
- **M9 — Shipped:** versioned design JSON with validation and the live
  preview pipeline (B-055/B-057/B-059).
- **M10 — Shipped:** screenshot manifest/gallery verification, canvas paint
  evidence, and golden-image regression baselines are in place.
- **M11 — Shipped:** tooltips, stock art/DPI variants, cursor styles, and
  indeterminate progress are implemented across the supported backends.
- **M12 — Planned:** timers, transitions, and animated images tracked by
  B-163.
- **M13 — Shipped:** in-app row drag/drop and OS file drops
  (B-047/B-153); extended MIME payloads and drag previews open (B-162).
- **M14 — Shipped:** window state and geometry persistence (the
  [CAP-025 window-state contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-025-window-state-persistence-contract.md),
  B-269) implemented in `crates/native-gui-core/src/window_state.rs` with `WindowGeometry`,
  `RectGeometry`, `WindowShowState`, multi-monitor display clamping, atomic
  JSON persistence, and unit/functional tests.
- **M15 — Shipped:** threading contract hardening and concurrency model
  are implemented and documented for the shipped contract (`crates/native-gui-core/src/async_ui.rs`,
  `crates/native-gui-core/src/ui.rs`): thread-bound `Ui` (`!Send`/`!Sync`), cloneable `Send + Sync`
  `UiProxy`, FIFO ordering, lossy vs. lossless backpressure
  (`UiProxy::send_lossless`, `TaskClass::Lossless`), and a bounded queue with
  explicit `TaskSendError::Full`/`Closed` results (B-149). Wake hooks are
  implemented in Mock and Win32; GTK4 and Cocoa retain the default no-hook
  behavior, so queued work waits for an organic event there. The ThreadSanitizer
  recipe is documented but its run is still pending in
  `docs/quality/safety-evidence.md`.
- **M16 — Shipped (v1):** palette, retained canvas, inspector, preview,
  undo/redo, and versioned JSON (B-054-B-060); the five-year improvement
  program is B-292. Cocoa split-view pane layout, divider thickness, and ratio
  handling were fixed in B-653 (`plan_split`, vertical orientation, side-by-side
  panes eliminating Ready/Redo overlap in `gui_wysiwyg_editor`).
- **M17 — Planned:** embedded GPU surface capability discovery, graceful
  degradation semantics, diagnostic fallback rendering, and native Apple Metal
  (`CAMetalLayer`) bridging under [CAP-022](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-022-gpu-acceleration-contract.md)
  and [CAP-026](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-gpu-surface-contract.md) (B-175, B-664).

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
- M17 → GH-011, B-175, B-664 (CAP-022 GPU surface, CAP-026 degradation contract and Metal bridge)
- Core Maintenance → B-152 (backend contributor guides)

## Milestone details

### M1: macOS backend parity

**Status: Shipped / verified (2026-10-02; B-632, B-645).** The status covers
the delivered backend-parity milestone, not every possible shared capability
or every native interaction; use the platform matrix for remaining gaps.

Deliverables:

- Implement full Backend trait in crates/native-gui-cocoa/src/lib.rs.
- Match behavior for core widgets, menus, dialogs, and event polling.
- Add parity test cases covering create/update/event behavior.

Acceptance criteria:

- The Cocoa feature test suite and AppKit contracts pass on the native macOS runner; use MATRIX-007 for the current verification commands and evidence.
- Live Apple Silicon runtime evidence is recorded in MATRIX-007 (B-645); use that
  matrix for current test and capture evidence rather than a historical aggregate.
- At least 10 representative examples run on the macOS backend (B-645 reports
  native execution across all 56 supported examples); screenshot captures are
  visual evidence and do not substitute for interaction checks.

### M2-M3: Theming and system theme

**Status: In progress / runtime-verified (2026-10-02; B-645, B-650).**

Deliverables:

- Introduce Theme struct with palette and spacing primitives.
- Add optional runtime theme update callback/event.
- Provide backend mappings for light and dark variants.
- Fix per-widget background color overrides across platforms, including Cocoa (B-650).

Acceptance criteria:

- Theme applies consistently across supported widgets.
- Runtime theme switch updates without process restart.
- Cocoa background colors render accurately across child controls (verified in `gui_widget_background_colors` via B-645/B-650).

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
preview pipeline (B-055/B-057/B-059), screenshot manifest plus canvas
paint-evidence verification (B-006/B-203), and Cocoa split-view ratio / pane
layout fixes (B-653). Remaining scope below.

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

- DPI scaling and tooltip/icon APIs (M11: Shipped).
- Window state persistence helpers (CAP-025 window-state contract, B-269,
  `crates/native-gui-core/src/window_state.rs`; M14: Shipped).
- Explicit thread-safety docs, lossless `UiProxy` command channel, and compile-time guarantees (M15: Shipped).

Acceptance criteria:

- New APIs fully documented with examples and tests.

### M17: Embedded GPU surfaces and graceful degradation (CAP-022, CAP-026)

**Status: Planned / design contract recorded (2026-10-02; B-175, B-664).**

The CAP-026 APIs and automatic fallback behaviors below are **proposed (CAP-026,
not implemented)**; they are not callable in the current source. See the
[decision record](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-gpu-surface-contract.md).

Deliverables:

- Proposed pre-flight capability discovery: `Ui::supports_capability("vulkan_surface")` and typed `GpuSurfaceCapabilities` (CAP-026).
- Proposed error taxonomy replacing `UnsupportedWidget("vulkan_canvas")` with `GuiError::UnsupportedCapability("vulkan_surface")` across the backends.
- Proposed degradation policy (`StrictFail`, `DiagnosticPlaceholder`, `Canvas2DFallback`) to preserve layout geometry when hardware acceleration is unavailable.
- Proposed diagnostic-placeholder rendering contract with theme-aware borders and platform diagnostic badges.
- Native Apple Silicon Metal surface bridging (`MetalCanvas` / `CAMetalLayer` with `raw-window-handle` v0.6 support).
- Headless Mock bisimulation allowing programmatic capability toggling in CI.

Acceptance criteria:

- Implementation must allow querying GPU capability before widget creation.
- Implementation must define whether non-Vulkan platforms (including clean macOS Cocoa) return typed `UnsupportedCapability` or render non-collapsing diagnostic placeholders.
- Mock backend tests verify all degradation states without hardware GPU dependencies.

## M19: Native end-to-end automation

**In progress (2026-10-03; B-754/B-755/B-756).** The `e2e` feature provides
driver ownership, shared-graph locators, session-bound elements, capability
queries, and explicit simulated/semantic/hardware fidelity boundaries.
GTK click/type/check and live readback passed the repaired `gtk_native_contracts`
fixture on 2026-10-05 under WSL Ubuntu-24.04, GTK 4.14.5 and Xvfb
(B-909/B-918/B-911). The GTK CI cell now explicitly runs the
`gtk-backend,e2e` contract, also exposed as the MCP `gtk_e2e_contract` lane.
Win32 button
activation is compile-checked but not runtime-verified here. Cocoa, additional
actions/readiness auto-wait (B-822), captures, dialogs, harness isolation,
and cross-backend parity remain open; this is not a complete E2E framework.
Epic B-753 and gate B-754 define native-gui-e2e. The
[design contract](../design/e2e-testing-framework.md) and
[E2E-001 ADR](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/e2e-001-in-process-driver-contract.md) specify Driver,
Locator, Element and Capture, owned surface boundaries, per-operation
capabilities and explicit GuiError refusals. The proposed `e2e` feature now
exists as an opt-in Cargo feature. M10 snapshot tooling is not this automation
API.

### Delivery order and acceptance gates

Every B-753 child waits for B-754; the following additional dependencies
preserve Mock-first implementation and host-specific evidence:

| Stage / rows | Additional dependencies | Exit evidence |
|---|---|---|
| Contract, B-754 | None | Design/ADR/roadmap; book, mojibake, local links and diff checks |
| In-process Mock core, B-755 | Contract | Landed initial core: locators, session/stale identity, application event handling, bounded waits, click/type/check fixtures. Remaining action/assertion breadth stays in child gates. |
| Native action contract, B-756 | B-755 | Initial GTK click/type/check and live readback with runtime fixtures; Win32 button mapping compile-checked; explicit unsupported defaults/fidelity refusal. Remaining action/readiness breadth: B-822. |
| Capture core, B-757 | Contract | Owned Window/Widget/Dialog/Region, deterministic Mock wireframes, RGBA/scale validation; reconcile CAP-026 proposed types |
| GTK capture, B-758; Win32 capture, B-759 | B-757; action contract where exercised | Native target/bounds/HiDPI and error fixtures on Linux/Windows respectively |
| Cocoa parity, B-760 | B-756 and B-757 | Main-thread native input/capture fixtures and live Mac evidence |
| Dialogs/secondary windows, B-761 | B-755 and B-757; native adapters before native acceptance | Owned discovery, pre-armed blocking-modal handling, accept/cancel/capture, exactly one terminal result |
| Harness, B-762 | B-755 | Main-thread-safe scenario execution, bounded pumping, isolated process watchdog and explicit artifact policy |
| Visual assertions, B-763 | B-757 and B-762 | Per-backend baselines, explicit tolerance/masks and reviewed updates |
| Gallery migration, B-764 | B-758, B-761 and B-762 | Proven owned dialog/window capture replaces eligible external workflows; preserve capture serialization |
| Remote driver, B-765 | B-762 | Separate proposed `e2e-remote` opt-in, authenticated confined transport and security review |
| Reference suites/CI, B-766 | B-762; B-761 for dialog flows; relevant native adapters | Same app scenarios, Mock everywhere and native host evidence; unsupported/skip is not pass |
| Adoption/publication, B-767 | Incremental evidence from landed children | Guide/book/starter/README/changelog/claim ledger reflect actual per-backend results |

### Boundaries

One shared test scenario must not equate model setters, semantic native
activation and hardware input. Unsupported actions return explicit errors,
never fabricated success or panics. Widget metadata enables discovery but
does not prove live native readback or OS accessibility behavior.

GTK/Cocoa scenarios remain on the process main thread; UiProxy does not make
Driver sendable. Win32 MessageBox/common dialogs and Cocoa runModal require
servicing armed before activation; ordinary activate-then-wait is insufficient.
Timeouts require bounded native/event pumping and a harness watchdog for
blocking callbacks. Secondary-window close must not terminate the main scenario.

Capture is confined to owned client/widget/dialog surfaces and surface-relative
regions, with RGBA8, physical size, scale and synthetic/native provenance.
Whole-desktop capture and arbitrary foreign-process automation are excluded.
No remote listener, automatic artifact writes or permission bypass belongs to
base `e2e`. Native implementation mechanisms and capture permission behavior
remain evidence-gated child work, not completed capabilities.

The [live backlog](../backlog.md) remains authoritative for row state.
M19 advances beyond Planned only when implementation starts; completing B-754
unblocks child claims but establishes no native runtime/API parity claim.

## Execution order

Phase 1:

- M1, M2, M3

Phase 2:

- M4, M5, M7

Phase 3:

- M8, M9, M10, M16

Phase 4:

- M6, M11, M12, M13, M14, M15, M17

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
