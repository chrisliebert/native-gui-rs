# Documentation Map

Welcome to the canonical `native-gui` 1.0 documentation hub. This directory contains architectural specifications, API contracts, a single visual screenshot gallery, testing matrices, product plans, and contributor runbooks across Windows (Win32), Linux (GTK4), and macOS (Cocoa), alongside the headless `Mock` backend for CI. Cocoa uses modern `objc2` with native `MetalCanvas` surfaces and live Apple Silicon evidence, while Win32 and GTK4 provide native `VulkanCanvas` surfaces. CAP-026's shared degradation contract is implemented across backends. Use the generated [gallery](screenshot-gallery.md) for current capture counts and the [testing matrix](quality/testing-matrix.md) and [claim ledger](quality/claim-evidence-ledger.md) for support boundaries.

Related material is grouped into subfolders: `guides/` (tutorial, cookbook, backend guide), `reference/` (architecture invariants, the widget reference), `quality/` (test plan, testing matrix, visual regression, release checklist, safety evidence, the claim-to-evidence ledger), `roadmaps/` (product, advanced-controls, WYSIWYG, concurrent-execution, widget-expansion, and go-live plans), `platforms/` (macOS architecture and runbook), `design/` (Canvas and WYSIWYG design), `prds/` (product requirements and user stories), `audits/` (framework audits and industry comparisons), `decisions/` (decision records), `archive/` (completed implementation plans, retired coordination staging files, and historical artifacts), `screenshots/` (capture assets), `spikes/` (research and RFCs), `benchmarks/`, and `defense/` (defense and review archive). Commercial strategy and business documents are maintained in `the-native-contract` (`../the-native-contract`).

**Docs organization (2026-09-25).** Two organization passes (B-587, B-588) grouped the former flat root into the subfolders above: pass 1 moved 36 files into their topical folders; pass 2 moved the widget reference, the widget expansion roadmap, and the claim-to-evidence ledger into `reference/`, `roadmaps/`, and `quality/`. Living references were retargeted to the new paths; historical records (wave dispatch notes) keep their original wording.

---

## Choose a starting point

### Try Native GUI before building: run the Example Browser

From the repository root, launch the Browser to search the example catalog,
read each example's description and docs, preview available screenshots, and
start an example with one click. Run the command for your desktop:

- **Linux:** `cargo run --features gtk-backend --example gui_example_browser`
- **Windows:** `cargo run --features windows-backend --example gui_example_browser`
- **macOS:** `cargo run --features cocoa-backend --example gui_example_browser`

Linux runs require GTK4 development libraries, Windows runs use native Win32 controls, and macOS runs use AppKit via Cocoa. No native backend is enabled by default. See the [Example Browser entry in the examples index](examples-index.md) and [testing matrix](quality/testing-matrix.md) for current coverage.

- **Build an app:** start with the [tutorial](guides/tutorial.md), then use the
  [cookbook](guides/cookbook.md) for a specific task.
- **Evaluate support:** compare the [testing matrix](quality/testing-matrix.md)
  with the [claim-to-evidence ledger](quality/claim-evidence-ledger.md).
  A screenshot or successful compile alone does not establish runtime parity.
- **Contribute:** read [CONTRIBUTING.md](../CONTRIBUTING.md) and the
  [backend development guide](guides/backend-development.md). Claim work only
  from the [active backlog](backlog.md); the [archive](archive/backlog-archive.md)
  is historical evidence, not an active queue.
- **Read the architecture in depth:** consult
  [Architecture Invariants](reference/architecture.md) and the dedicated monograph *The Native Contract* (sibling repository `../the-native-contract`).

Commands on these pages assume the repository root unless stated otherwise.
Select the backend feature for your desktop host; no native backend is enabled
by default.

## 🖼️ Screenshots & Example Index (Start Here)

All screenshots live in exactly one place; supporting pages stay text-only:

| Page | What It Contains | Audience |
|---|---|---|
| **[Screenshot Gallery](screenshot-gallery.md)** | The single visual gallery: every application, demonstration, and core widget across Windows, Linux, macOS, Web, and TUI captures where they exist, pending cells marked. **Generated.** | Evaluators, docs, release material |
| **[Examples Index](examples-index.md)** | Text index of every runnable example: native `gui_*` binary, headless `mock_*` twin, source links, and how to run them. No embedded images. | Developers |
| **[Testing Matrix](quality/testing-matrix.md)** | Canonical CI matrix (`MATRIX-001`–`MATRIX-007`), test levels (L0–L4), and the capture/manifest verification workflow. No embedded images. | Contributors, CI |
| **[Visual Regression Policy](quality/visual-regression.md)** | Blessed-baseline comparison for the captured lanes: pHash threshold table, update review flow, artifact retention, and per-platform exceptions. No embedded images. | Contributors, CI |

```bash
# Regenerate the gallery, manifests, and the generated index tables after new captures:
python scripts/update_screenshot_gallery.py
```

---

## 🚀 Developer Guides & Core Reference

- [Why Native GUI?](why-native-gui.md) — Strategic comparison against webview shells and custom-drawn renderers: authentic OS controls, tiny RSS footprint, and deterministic headless testing.
- [Success Stories & Case Studies](success-stories.md) — Production dogfooding across the GUI Builder, Drawing Board, CSV Workbench, Log Viewer, and Markdown Editor.
- [Tutorial](guides/tutorial.md) — 15-minute quickstart guide: building your first native window, button, state, and event loop.
- [Cookbook](guides/cookbook.md) — Task-oriented recipes with copy-pasteable code: application bootstrap, typed event routing, native dialogs, persistence, background worker threads, theming, and accessibility/focus order.
- [Tauri Migration Cookbook](guides/tauri-migration-cookbook.md) — Step-by-step migration guide from webview shells (Tauri) to Native GUI: invoke vs task bridge, CSS flexbox vs auto-wrapping flow containers, and state bindings.
- [Designer export](guides/designer-export.md) — Validated Rust and checkout-local
  project export, destination confirmation, collision refusal and explicit
  capability diagnostics; generated commands are instructions, not executed
  by the exporter.
- [Agent verification contract](guides/agent-verification-contract.md) — Rules every coding agent follows before marking work done: the owning test target, no weakened expectations, visual evidence at actual size, honest per-platform status, book PDF checks, and the done-report template (B-1445).
- [High-DPI Displays](guides/high-dpi.md) — How Native GUI scales windows, fonts, icons and canvases on 125%, 150%, 200% and Retina screens, what app code needs to do, and how to test each platform, with side-by-side screenshots.
- [Resize Guidelines](guides/resize-guidelines.md) — Rules R1–R6 every example follows when its window grows or shrinks (layout root, flex-grow content, min sizes, re-flow, no clipping) plus the `audit_example_resize.py` audit (B-819).
- [Window Persistence Recipe](guides/window-persistence-recipe.md) — Practical guide for geometry restore on launch, multi-monitor clamping, and atomic save on close (B-603).
- [Widget Reference](reference/widget-reference.md) — Exhaustive API reference for all shared widgets, container layout rules, dialog APIs, and event structures.
- [Backend Development Guide](guides/backend-development.md) — Architectural guide for implementing or extending native platform backends via the `Backend` trait seam.
- [Development Cycle](guides/dev-cycle.md) — The `/dev-cycle` agent workflow: preflight, adversarial review, serialized captures, gallery review, and gated `dispatch-wave` rounds until the backlog has no dispatchable rows.
- [Release Checklist](quality/release-checklist.md) — Pre-release validation steps, packaging verification, and release gating criteria.
- [v1.0 Release Readiness Audit](quality/v1-release-readiness-audit.md) — Comprehensive audit covering the 31-widget catalog parity scorecard, SemVer stability, headless verification, and GA sign-off checklist (B-604).
- [Claim-to-Evidence Ledger](quality/claim-evidence-ledger.md) — Checked map of every public support/parity claim to its evidence level, proving artifact, and open items; enforced by `scripts/check_claims.py` in the hygiene job.

---

## 📐 Architecture, RFCs & Design Specifications

- [Original owned layout engine](design/owned-layout-engine.md) — Delivered
  layout engine (Epic B-1080): owned API/algorithms, compatibility inventory,
  independent geometry/performance gates, and completed dependency cutover (B-1100, B-1119).
- [WebAssembly / DOM Backend Architecture](design/wasm-dom-backend.md) — Delivered
  WebAssembly substrate (Epic B-1166): semantic HTML5 DOM mapping, non-blocking rAF event loop,
  owned flexbox layout integration, 2D Canvas, and browser test harness.
- [HOST-001: Application Host Services](decisions/host-001-app-host-service-seam.md) — Optional
  `AppHost` service seam for WASM apps: standalone `LocalHost`, mock/test hosts, and a
  page-injected BFF/MCP host behind the opt-in `native-gui-web/host` feature. MCP is a
  service provider, never a `Backend` (B-1207).
- [Architecture Invariants](reference/architecture.md) — One-screen digest of the FFI memory-boundary/ownership and coordinate-space invariants, cross-linked to Book Chapters 8, 17, 19, and 20 (BOOK-012 / B-512).
- [Widget Expansion Roadmap](roadmaps/widget-expansion-roadmap.md) — Canonical doc-first design specifications for shared widgets, new `WidgetKind` variants, and cross-backend parity gates.
- [Canvas API RFC](design/canvas-api-rfc.md) — Retained 2D drawing API design decisions (DRAW-002 / B-120) for vector and raster surfaces.
- [DataGrid Model Storage Tiers](design/datagrid-model-tiers.md) — Design record for lazy and file-backed `DataGridModel` tiers, eviction, the `!Send` threading contract, and per-backend feasibility (B-875). Design only — no performance claim.
- [Continuous Input Tensor RFC](spikes/input-tensor-algebra-rfc.md) — Draft (EVENT-008 / B-517) critiquing the lossy `PointerMove` projection of touch/stylus input and specifying an `InputFrame` tensor algebra; feeds CAP-019 (B-172). **Draft — not implemented.**
- [ADR: WidgetSpec Typing](decisions/adr-widgetspec-typing.md) — Architectural decision record on the flat `WidgetSpec` struct vs. per-kind typed specs (DEFENSE-006).
- [Contract: CAP-001b GTK Accessibility Mapping](decisions/cap-001b-gtk-accessibility-contract.md) — Normative decision contract on GTK4 AT-SPI2 accessibility, live property updates, and headless validation (B-205).
- [Contract: CAP-001d Cocoa NSAccessibility Mapping](decisions/cap-001d-cocoa-accessibility-contract.md) — Normative decision contract on AppKit NSAccessibility formal protocol mapping, role projection, and read-back verification protocol (B-207).
- [Contract: CAP-002b Native Focus Application](decisions/cap-002b-native-focus-contract.md) — Normative decision contract on Win32/GTK4/Cocoa/Mock native focus transitions, loss-before-gain invariant, and focus event bridging (B-224).
- [Contract: CAP-002c Keyboard, IME & Caret](decisions/cap-002c-keyboard-ime-contract.md) — Normative decision contract on KeyDown/Char/KeyUp ordering, IME preedit/commit lifecycle, accelerator precedence, and caret metrics (B-225).
- [Contract: CAP-004b Native Theme Application](decisions/cap-004b-native-theme-contract.md) — Normative decision contract on Win32 GDI brushes/DWM dark mode, GTK4 single-display CssProvider, Cocoa NSAppearance/NSColor, and per-widget overrides (B-230).
- [Contract: CAP-004c System Theme Detection](decisions/cap-004c-system-theme-detection-contract.md) — Normative decision contract on ThemeCapabilities discovery, informational ThemeChanged events, and OS notification bridges (B-231).
- [Contract: CAP-024 Calendar Widget](decisions/cap-024-calendar-widget-contract.md) — Normative decision contract on embedded month-view grid, range selection, locale-aware start of week, and multi-backend parity (B-264, B-602).
- [Contract: CAP-025 Window State Persistence](decisions/cap-025-window-state-persistence-contract.md) — Normative decision contract on window geometry serialization, multi-monitor clamping, and atomic file persistence (B-269, B-601).
- [Contract: COCOA-003c Table View Collection Bridge](decisions/cocoa-003c-table-view-bridge-contract.md) — Normative decision contract on NSTableView/NSOutlineView data source and delegate runtime bridge, selection, and drag/drop (B-200).
- [Contract: COCOA-004 Parity Evidence](decisions/cocoa-004-parity-evidence-contract.md) — Normative decision contract on macOS Cocoa parity evidence, cross-target compilation matrix, and runtime bridge (B-181, B-150).
- [Contract: COCOA-005 Context Menus & Row Drag](decisions/cocoa-005-context-menu-drag-contract.md) — Normative decision contract on NSView.menu right-click hit-testing, action bridging, and table row drag/drop parity (B-189).
- [Contract: NPC-008c Cocoa Toolbar Composition](decisions/npc-008c-cocoa-toolbar-contract.md) — Normative decision contract on window-owned NSToolbar, minted identifiers, dropdown items, and toolbar_vertical refusal (B-392).
- [Contract: ADV-002 Advanced Controls Architecture RFC](decisions/adv-002-advanced-control-architecture-contract.md) — Normative decision contract on feature-gated backend extension traits, OperationId, DecisionToken default-deny, and BatchScope (B-069).
- [Contract: PG-116 EXIF Orientation & Decode Limits](decisions/pg-116-exif-orientation-contract.md) — Normative decision contract on 8 EXIF orientation tags, downscale-on-load DCT sub-sampling, and orientation-aware cache hashing (B-244).
- [Contract: PG-117 Canvas Zoom & Pan](decisions/pg-117-viewer-zoom-pan-contract.md) — Normative decision contract on Canvas affine transforms, discrete zoom ladder (25%–800%), drag-pan clamping, and fit-only fallback (B-245).
- [WYSIWYG Editor Design](design/wysiwyg-editor-design.md) — Architecture, document model, canvas hit-testing, and property inspector design for the native visual designer.
- [WYSIWYG Builder Coverage Ledger](design/wysiwyg-coverage.md) — Automated per-widget-kind ingestion status (palette, scene, inspector, preview, design JSON); regenerate with `cargo run --example mock_wysiwyg_editor -- --coverage`.
- [WYSIWYG Builder Five-Year Plan](roadmaps/wysiwyg-builder-five-year-plan.md) — 2026-2031 strategy for the visual designer: feature-ingestion pipeline, UI/UX quality program, templates, and capacity model.
- [Lean Integration Release Plan](roadmaps/lean-integration-release-plan.md) — Pre-publish plan to keep embedding apps small in one repository: multi-crate workspace (facade + core + per-backend crates, unpublished apps/tools), measured size profiles, taffy trim, widget-family and module features, embedding guide, and CI size/package/dependency guardrails (B-823–B-827, B-829–B-831).
- [Five-Year Concurrent Execution Plan](roadmaps/five-year-concurrent-execution-plan.md) — Multi-agent workstreams, quarterly horizons, file ownership boundaries, and capacity gates across desktop, Canvas, and advanced controls.
- [Advanced Controls Five-Year Plan](roadmaps/advanced-controls-five-year-plan.md) — 2026-2031 strategy for complex native controls (PropertyGrid, StyledText, RichText, and WebView wrappers).
- [Go-Live Package](roadmaps/go-live/README.md) — Consolidated single-repo launch plan, risk register, legal review package, release announcement, and five-year outlook for making `native-gui-rs` public and publishing `1.0.0` to crates.io.
- [Advanced Controls Architecture RFC](spikes/advanced-control-architecture-rfc.md) — RFC detailing control lifecycle and cross-platform contracts for advanced widgets (ADV-002).
- [Drawing API for wxWidgets Migration](spikes/architecture-drawing-api-wxwidgets-migration-spike.md) — Canvas lifecycle audit, API options, migration contracts, and renderer conformance strategy.
- [App-Authoring DX Research](spikes/app-authoring-dx-research.md) — Developer experience audit, ergonomics inventory, and staged DX-002–DX-009 high-level authoring plan.
- [MCP Development Acceleration](spikes/mcp-development-acceleration.md) — Model Context Protocol integration tiers, tool inventory, security model, and stdio protocol acceleration.
- [Fluent Catalog Evaluation](spikes/defense-009-fluent-evaluation.md) — DEFENSE-009 Phase 2 evaluation comparing Fluent localization catalogs against the dependency-free Rust catalog.
- [Win32 Modular Refactor Plan](spikes/win32-modular-refactor-plan.md) — Module boundaries, extraction sequence, and the 14,000-line execution trigger for the Win32 lane (B-415; planned, not executed).

---

## 📋 Product Requirements Documents (PRDs)

- [Competitive Task Benchmark Epic](prds/competitive-task-benchmarks/epic.md) — Planned equivalent-task comparisons against egui, iced, Slint, fltk-rs and required Tauri, including loaded responsiveness, data delivery, idle cost and lifecycle growth (B-769/B-779; implementation B-770-B-778, B-780/B-781).
- [File Manager PRD](prds/prd-file-manager.md) — Dual-pane file manager application specifications and acceptance criteria (`GH-020`–`GH-034`).
- [Paint App PRD](prds/prd-paint-app.md) — MS Paint-style raster drawing editor specifications, tool semantics, and Canvas integration (`GH-050`–`GH-061`).
- [MarkPad PRD](prds/prd-markdown-editor.md) — live-rendered Markdown word processor: offset-stable `RichText` style runs, URL/image drag-and-drop, ArtProvider toolbar, and theming (`GH-073`–`GH-080`, epic B-792).
- [Photo Gallery PRD](prds/prd-photo-gallery.md) — Lighttable photo browser user stories, thumbnail cache, inspector, and rating store (`GH-036`–`GH-049`).
- *Book Screenshot Integration PRD* (`prds/prd-book-screenshot-integration.md`, archived in *The Native Contract* workflow) — Visual grounding across *The Native Contract* (`GH-062`–`GH-072`).

---

## 🛠️ Application & Showcase Specifications

- [Drawing Board Editing](drawing-board-editing.md) — In-session text objects, native font chooser integration, affine rotation, cropping, transparency preview, and image format export.
- [Log Viewer Large-File Windows](log-viewer-large-files.md) — 4 GiB+ chunk-windowed indexing, reverse physical-line scanning, bounded memory queues, and asynchronous live-tail follow mode (B-1478).
- [Markdown Editor Tools](markdown-editor-tools.md) — Live heading outline, list continuation, spell check, clipboard image pasting, and HTML/PDF export.
- [Process Monitor Job Containment](process-monitor.md) — Child process spawning, Job Object containment (Windows), process group escalation (Unix), and guarded tree termination.
- [Example Suite Polish](example-suite-polish.md) — Interactive workflows, drag-and-drop handling, journaled batch renames, and calculator history across the example applications.

---

## 🍎 macOS Subsystem (Cocoa)

- [macOS (Cocoa) Backend](platforms/macos.md) — The single macOS document: requirements (`GH-005`), detailed design and shipped implementation status (modern `objc2`, live Apple Silicon verification, B-632, B-645, B-650..B-656), test plan, and contributor runbook.

---

## 📊 Audits, Benchmarks & Industry Comparisons

- [Benchmark Results](benchmarks/benchmark-results.md) — Measured performance evidence (Criterion benchmarks, memory RSS, startup latency, binary footprint).
- [Framework Comparison](benchmarks/comparison.md) — Rigorous same-protocol benchmark comparing `native-gui` against `egui`, `iced`, and `Tauri`; regenerate with `scripts/benchmarks/run_comparison.ps1`.
- [Competitive Benchmark War Map (2026-10)](benchmarks/competitive-benchmark-war-map-2026-10.md) — Structural research on benchmark credibility across Tauri, egui, iced, Slint, Flutter, and community harnesses, with a prioritized plan to make Native GUI's benchmarks the neutral reference.
- [Task Benchmark Plan](prds/competitive-task-benchmarks/epic.md) — Forms, data browsing, live logs, worker-to-visible delivery, lifecycle resource curves and an optional canvas extension; includes the Tauri webview, not just its Rust host. Planned, not measured.
- [Large-Data Grid Proof-Point Track](prds/competitive-task-benchmarks/epic.md#w2-l-large-data-grid-performance-and-proof-point-track) — Planned 10k/100k/1m-row comparisons with resident/lazy profiles, scroll/edit/filter/sort/update tests and independently reproducible evidence bundles (B-782-B-785). No large-grid advantage claimed yet.
- [The Webview Tax](audits/the-webview-tax.md) — Technical analysis of memory, binary size, and CPU overhead in webview-based desktop shells vs genuine native controls.
- [wxWidgets Sample Audit](audits/wxwidgets-sample-audit.md) — Complete upstream sample family comparison, API coverage audit, and recommended example additions.
- [Qt Sample Audit](audits/qt-sample-audit.md) — Qt widget and application example comparison, coverage mapping, and example parity audit.
- [GTK Sample Audit](audits/gtk-sample-audit.md) — gtk4-demo, gtk-rs, and GNOME application sample audit and disposition analysis.

---

## 🧪 Testing & Quality Assurance

- [Test Plan](quality/test-plan.md) — Test scope, suites, and conventions (the L0–L4 taxonomy lives in the testing matrix).
- [Testing Matrix](quality/testing-matrix.md) — Live platform test matrix, runner commands, generated artifacts, and screenshot QA status.
- [Visual Regression Policy](quality/visual-regression.md) — Blessed-baseline screenshot comparison: pHash thresholds, baseline update review flow, artifact retention, and per-platform exceptions (B-329 / B-429, DEFENSE-004 / IRB-003).
- [Safety Evidence](quality/safety-evidence.md) — Miri and sanitizer lanes over the library's safety boundary (RBE-001).
- [Advanced Controls Test Plan](quality/advanced-controls-test-plan.md) — Capability gates, accessibility audits, and security testing for advanced controls.

---

## 📜 Reviews, Defense & Project History

- [Project Timeline](roadmaps/project-timeline.md) — Chronological visualization of delivered milestones, commit velocity, and backlog completion statistics.
- [Doctoral Defense & Adversarial Review Archive](defense/README.md) — The centralized defense archive. *(Notice: Defense proceedings and examination boards are synthetic adversarial simulations conducted via AI prompts—formalized in the [`phd-review` skill](../.agents/skills/phd-review/SKILL.md). All named professors, academic committees, and universities are fictional personas created to stress-test architecture and code quality without marketing bias; they are not real people or actual academic degree conferrals.)*
  - [Doctoral Dissertation Defense Examination: Empirical Presentation Feedback, Quintuple-Substrate Visual Parity, and Closed-World Host Quiescence in Unified Native Desktop Runtimes (2026-11-22)](defense/phd-defense-examination-2026-11-22.md) — Defense of GTK4 `FramePacingReport` and `GdkFrameTimings` presentation feedback instrumentation (`B-1236`), 5-platform visual parity & screenshot matrix completion (451 captures, 0 visual defects), high-DPI observation closure (`B-1637`), and release readiness on Linux x86_64 (`chris-rtx`, RTX 3090 Ti).
  - [Doctoral Dissertation Defense Examination: Quintuple-Substrate Native Drag Session Bisimulation, AppKit FFI Exception Isolation, and Complete Desktop Host Quiescence (2026-11-17 Session B)](defense/phd-defense-examination-2026-11-17b.md) — Defense of the completion of CAP-009 Cocoa AppKit native drag-and-drop sessions (`B-1047`), closure of parent epic (`B-575`) across Mock, GTK4, Win32, and Cocoa, AppKit `NSDraggingDestination` delegate routing, Objective-C foreign exception isolation, and complete host quiescence on Apple Silicon macOS Darwin ($\mathcal{D}_{\text{macOS}} = \emptyset$).
  - [Doctoral Dissertation Defense Examination: Quintuple-Substrate Decoupling, Modular Widget-Family Feature Slicing, and Cross-Platform Native Drag Session Bisimulation in Retained GUI Architectures (2026-11-17)](defense/phd-defense-examination-2026-11-17.md) — Defense of the 8-family modular widget slicing plan (`B-1023` / `B-1519`..`B-1524`), cross-platform GTK4 and Win32 native drag-and-drop session protocols (`B-1516`, `B-1518`), TUI and Web picker capability progression (`B-1517`, `B-1488`), and physical inobservability limits for frame-pacing and compositor jitter (`B-777`, `B-1236`).
  - [Doctoral Dissertation Defense Examination: Empirical Boundary Verification, Compositor Scanout Inobservability, and Conservative Reflow Correctness in Heterogeneous Native Windowing Subsystems (2026-11-16 Session B)](defense/phd-defense-examination-2026-11-16b.md) — Defense of commit `53fa2787` ("feat: add Win32 log viewer performance optimizations and native-gui-win32 crate"): analysis of speculative container placement caching failure vs conservative tail-reflow climbing, cross-platform DnD lifecycle finite state machine bisimulation (`B-575`, `B-1047`), and physical hardware calibration boundaries for compositor inobservability (`B-777`, `B-1236`).
  - [Doctoral Dissertation Defense Examination: Modular Feature Slicing, Affine Dead-Code Elimination, and Geometry Placement Calculus in Heterogeneous Native GUI Engines (2026-11-16)](defense/phd-defense-examination-2026-11-16.md) — Defense of Waves 206–208: B-1023 completion of all 8 widget-family feature slices (`widgets-media`, `widgets-canvas`, `widgets-range`, `widgets-choice`, `widgets-data`, `widgets-containers`, `widgets-pickers`, `widgets-text`), DCE verification, semver safety via `#[non_exhaustive]`, Win32 placement caching, ancestor reflow bounds, and reverse reflow tail skipping (`B-741` latency invariant at 47.10 ms < 50 ms).
  - [Doctoral Dissertation Defense Examination: Cross-Platform Native Drag-and-Drop Session Bisimulation, Terminal Typographic Harmonization, and Semantic DOM Capability Progression in Heterogeneous GUI Architectures (2026-11-14 Session C)](defense/phd-defense-examination-2026-11-14c.md) — Defense of Waves 198–203: CAP-009 GTK4 native drag sessions (`B-1516`), CAP-029 TUI picker capability progression (`B-1517`), CAP-029 Web FontDialog progression (`B-1488`), Web compact screenshot framing/cropping (`B-1486`), and CAP-009 Win32 native drag sessions (`B-1518`), verifying exactly-once drag session delivery, system drag threshold gesture arming, and closed-world host quiescence ($D_{\text{Windows}} = \emptyset$).
  - [Doctoral Dissertation Defense Examination: Autonomous Multi-Platform Backlog Drain Calculus, Native Stepper Affordance Harmonization, and Headless Substrate Bisimulation in Heterogeneous GUI Architectures (2026-11-14 Session B)](defense/phd-defense-examination-2026-11-14b.md) — Defense of Linux GTK4 headless Xvfb screenshot recaptures (`gui_file_manager` light theme luminance shift $38.04 \to 247.58$ resolving `B-1494`; `gui_spin_control` native `GtkSpinButton` stepper control resolving `B-1515` and Linux half of `B-1503`), multi-platform visual coherence, 30/30 repo hygiene suite validation, and closed-world host quiescence theorem ($D_{\text{Linux}} = \emptyset$) across all 69 live backlog rows.
  - [Doctoral Dissertation Defense Examination: Multi-Platform Visual Coherence, Aspect Ratio Invariance, Intrinsic Column Auto-Sizing, and Headless Rendering Calculus in Heterogeneous GUI Backends (2026-11-14)](defense/phd-defense-examination-2026-11-14.md) — Defense of full-width atlas plate aspect ratio containment and `.atlas-plate` style invariants (`5037ed83`, `21c33d8c`), intrinsic column auto-sizing and `align-self` cross-axis resolution (`8849fbad`), native MultiSelect and SpinBox stepper realization and feature gating (`c46e8d05`, `29c35e0b`), publication PDF build integrity (`book/the-native-contract.pdf`), and active host quiescence on Apple Silicon macOS Darwin ($D = \emptyset$).
  - [Doctoral Dissertation Defense Examination: Reactive Task Cancellation Semantics, Spatial Focus Chain Algebras in Wrapping Topologies, and Headless Capability Degradation Invariants (2026-11-13 Session C)](defense/phd-defense-examination-2026-11-13c.md) — Defense of async task worker panic isolation (`B-1485`), POSIX async-signal-safe terminal restoration (`B-1484`), visual glitch linter dialog exemptions (`B-1487`), and paired radio button mutual exclusion preview (`B-1489`); audits cooperative worker cancellation sleep latency, 2D spatial focus ordering across auto-wrapping containers, and headless picker capability progression contracts.
  - [Doctoral Dissertation Defense Examination: Asynchronous Task Bridge Observational Bisimulation, Async-Signal-Safe Terminal Restoration Algebras, and Bounded Flex Wrap Calculus in Heterogeneous Native Desktop Runtimes (2026-11-13 Session B)](defense/phd-defense-examination-2026-11-13b.md) — Defense of auto-wrapping flow layout container (`B-1481`), typed asynchronous task bridge (`B-1482`), TUI raw terminal alternate screen emergency signal handlers (`B-1480`), Tauri to Native GUI migration cookbook (`B-1483`), and Cocoa interaction/DataGrid column width contracts (`B-1475`, `B-1404`).
  - [Doctoral Dissertation Defense Examination: The Native Contract: Pedagogical Grounding, Executable Monograph Soundness, and Quintuple-Substrate Architectural Isomorphism in a 636-Page Systems Publication (2026-11-13 Book)](defense/phd-defense-book-examination-2026-11-13.md) — Exhaustive adversarial audit of the complete publication monograph *The Native Contract* (61 units, 168,760 words, 636 PDF pages) following PR #35 plain-language overhaul and PDF proofreading; audits executable pedagogy across 199 code samples (33 standalone compiled samples), wxWidgets lineage translation to affine Rust, and paged-media PDF layout invariants.
  - [Doctoral Dissertation Defense Examination: Interactive State Consistency, Non-Destructive Mutation Algebras, and Universal Terminal-Native Parity in Retained Graphical Systems (2026-11-13)](defense/phd-defense-examination-2026-11-13.md) — Defense of the 28-defect GTK example exercise intake and resolution (`B-1451`..`B-1478`), `Ui::pre_dispatch` event-driven text synchronization and focus invariants, two-phase guarded filesystem rename journals with rollback ledgers, calculator absorbing error automata, Controls Lab / secondary window GTK flex containment, full-lane terminal backend completion (`native-gui-tui` live raw terminal + RAII alternate screen buffer), and monograph compiler-verified sample synchronization (PR #35 across 62 units).
  - [Doctoral Dissertation Defense Examination: Typographic System Font Propagation, Resilient High-DPI Dialog Metrics, and Cross-Platform Visual Verification in Retained Native GUIs (2026-11-11)](defense/phd-defense-examination-2026-11-11.md) — Defense of Win32 native dialog launcher button system font propagation, Example Browser layout and card budget recalibration, SQLite Explorer pagination label sanitization and dynamic column width formatting, macOS Cocoa dynamic combo box item mutation synchronization, GTK WYSIWYG status bar fitting, and full-lane Windows 12-example screenshot verification.
  - [Doctoral Dissertation Defense Examination: Empirical Soundness, Concurrency Invariants, and Platform Parity in Native Multi-Target User Interface Systems (2026-11-10b)](defense/phd-defense-examination-2026-11-10b.md) — Defense of AppKit `NSComboBox` dynamic mutation synchronization, programmatic selection event non-reentrancy, and character-cell terminal viewport constraint adaptation under 80×24 bounds.
  - [Doctoral Dissertation Defense Examination: Discrete Multi-Pane Automata, Accessible Fast-Entry Popovers, and Subpixel Baseline Parity in Polyglot GUI Architectures (2026-11-10)](defense/phd-defense-examination-2026-11-10.md) — Defense of MultiSelectDropdown vertical TUI cell lattice optimization (0-gap checklist packing within 80×24 bounds), GTK SplitPane proportional allocation correction (`split_ratio: 35%`), SQLite Explorer data grid column fitting without right-hand clipping, WYSIWYG editor startup starter template child selection invariant (`NodeId(2)` Label activation), and APPDATA privacy isolation.
  - [Doctoral Dissertation Defense Examination: Enterprise LOV Discrete Automata, Cross-Substrate Popover Bisimulation, and Bounded Visual Glitch Detection in Polyglot GUI Systems (2026-11-09b)](defense/phd-defense-examination-2026-11-09b.md) — Formal defense of the Oracle OA Framework (OAF) LOV multi-select dropdown re-architecture (`c577c8e7`), delimiter tokenization and tab-completion integration, WSL Linux GTK4 live canvas SQLite ER Diagram capture, full-lane TUI screenshot stabilization with GPU placeholder policy, visual glitch heuristics threshold calibration (`scripts/audit_visual_glitches.py`), and monograph synchronization (`book/meta/OUTLINE.md`, 532.9 pp).
  - [Doctoral Dissertation Defense Examination: Quintuple-Substrate Dynamic Boundary Invariants: Dark Theme Control Styling, Discrete Cell-Grid Viewport Quantization, and Observational Bisimulation in Heterogeneous Retained-Declarative GUI Systems (2026-11-09)](defense/phd-defense-examination-2026-11-09.md) — Defense of Win32 dark theme styling and dynamic `SetWindowTheme` loading, Win32 `set_combo_box_items` native bridging, TUI discrete cell-grid viewport constraint calculus, Web showcase toolbar layout bounds, and Windows native screenshot atlas verification.
  - [Doctoral Dissertation Defense Examination: Deterministic Tour State Transduction, Hermetic Batch Filesystem Isolation, and Asynchronous UI Reentrancy Verification in Native Systems Example Suites (2026-11-08b)](defense/phd-defense-examination-2026-11-08b.md) — Defense of guarded batch renamer filesystem preflight and fail-closed rollback invariants, showcase tour state bisimulation, multi-page tabular header conservation, and headless utility suite E2E verification.
  - [Doctoral Dissertation Defense Examination: Multi-Substrate Element Bounding Box Geometry Invariants, Synthetic Fixture Isolation, and Empirical Visual Equivalence in Heterogeneous GUI Architectures (2026-11-08)](defense/phd-defense-examination-2026-11-08.md) — Defense of viewport-independent Web DOM bounding box capture geometry (`B-1282`), discrete terminal grid MultiSelect indicator conservation (`B-1371`), hermetic root fixtures (`/home/demo` / `B-1367`), container equilibrium bounds (`B-1350`..`B-1352`, `B-1370`), and monograph catalog count resynchronization (`B-1368`, `B-1369`).
  - [Doctoral Dissertation Defense Examination: Decoupled Presentation Invariants, Delimited Fallback Semantics, and Host-Target Packaging Boundaries in Multi-Surface Native and Headless Runtimes (2026-11-07)](defense/phd-defense-examination-2026-11-07b.md) — Defense of TUI coordinate normalization, dual-model option fallback monotonicity, tab visibility isolation, and host Linux GTK 4.14 package boundaries.
  - [Doctoral Dissertation Defense Examination: AppKit Non-Client GroupBox Title Geometry Invariants, Deterministic Example Tour State Bisimulation, Automated Swapchain Autoclose Synchronization, and Synthetic Fixture Isolation in Heterogeneous Native Desktop Subsystems (2026-11-07)](defense/phd-defense-examination-2026-11-07.md) — Defense of AppKit NSBox title inset normalization, tour state bisimulation, swapchain autoclose bounds, and synthetic fixture isolation.
  - [Doctoral Dissertation Defense Examination: The Native Contract: Formal Foundations, Substrate Homomorphisms, Executable Pedagogy, and Cross-Platform Visual Verification in a Five-Substrate Native Systems Monograph (2026-10-31)](defense/phd-defense-book-examination-2026-10-31.md) — Exhaustive adversarial audit of the complete technical monograph *The Native Contract* (56 units, 198 code samples, 408 visual regression baselines).
  - [Doctoral Dissertation Defense Examination: Cocoa Coordinate Space Normalization via Inverted View Projection, Deterministic Multi-Substrate GPU Canvas Frame Stabilization, and Bounded Tabular Metric Constraints in Heterogeneous Native Desktop Subsystems (2026-10-31)](defense/phd-defense-examination-2026-10-31.md) — Defense of Cocoa coordinate normalization via isFlipped, GPU canvas frame stabilization, and minimum tabular bounds.
  - [Doctoral Dissertation Defense Examination: Raw Window Handle 0.6 Interoperability, Minimal Feature Graph Decoupling, Tabular Header Geometry Invariants, and Asynchronous Dialog Response Bisimulation in Native Desktop Subsystems (2026-10-26)](defense/phd-defense-examination-2026-10-26.md) — Defense of raw window handle 0.6 interop, gtk-backend decoupling, DataGrid header bounds, and dialog response bisimulation.
- [Doctoral Dissertation Defense Examination: Win32 Split-Pane Continuous Divider Tracking Invariants, Multiline Static Control Metric Bounds, and Cross-Platform Layout Convergence in Native Desktop Subsystems (2026-10-24f)](defense/phd-defense-examination-2026-10-24f.md) — Defense of Win32 continuous split-pane divider tracking and observational bisimulation (UiEvent::SplitPaneMoved / B-1318), multiline static label measurement and SS_ENDELLIPSIS truncation avoidance (B-1308), in-window menu bar client space compensation (B-1304, B-1306..B-1311), perceptual hash baseline synchronization (B-1320, B-1329), and host backlog quiescence.
  - [Doctoral Dissertation Defense Examination: Incremental Tabular Mutation Calculus, Continuous Split-Pane Divider Invariants, and High-DPI Coordinate Normalization in Native AppKit Runtimes (2026-10-24e)](defense/phd-defense-examination-2026-10-24e.md) — Defense of AppKit incremental row-delta parity (`Backend::apply_row_delta` / `B-1305`), continuous split-pane divider tracking and non-reentrant event dispatch (`UiEvent::SplitPaneMoved` / `B-1318`), window-scoped High-DPI 2x Retina screenshot captures (`gui_calculator`, `gui_keyboard`, `gui_photo_gallery` / `B-1314`, `B-1320`), cross-platform visual defect discrimination, and host backlog quiescence.
  - [Doctoral Dissertation Defense Examination: Combinatorial Feature Slicing, Affine Dead-Code Elimination Invariants, and Paged-Media Document Layout Formalisms in Heterogeneous Cross-Platform Runtimes (2026-10-24d)](defense/phd-defense-examination-2026-10-24d.md) — Defense of combinatorial feature slicing (`B-1023`), affine dead-code elimination and semver invariants via `#[non_exhaustive]`, CSS paged-media table fragmentation calculus eliminating pathological page voids (`B-1321`..`B-1328`), and visual regression baselining across 5 platforms (`B-1329`, `B-1330`).
  - [Doctoral Dissertation Defense Examination: Semantic HTML5 Projection Calculus, State Preservation Invariants, and Cross-Substrate Homomorphisms in Heterogeneous WebAssembly Desktop Environments (2026-10-24c)](defense/phd-defense-examination-2026-10-24c.md) — Defense of semantic HTML5 projection calculus and state preservation invariants for Checkbox/RadioButton (`B-1312`), radio button mutual exclusion and container-scoped group isolation, and observational bisimulation between WebAssembly and desktop substrates.
  - [Doctoral Dissertation Defense Examination: Continuous Dynamic Divider Relayout, Modal Picker Interception Invariants, and Viewport-Flexible Geometry in Cross-Platform Retained Desktop Architectures (2026-10-24b)](defense/phd-defense-examination-2026-10-24b.md) — Defense of continuous split-pane event propagation (`UiEvent::SplitPaneMoved` / `B-1317`), modal picker invariants and async signal lifecycles (`gtk::ColorDialog`/`gtk::FontDialog` / `B-1316`), responsive photo gallery tile wrapping, and quintuple-substrate observational bisimulation.
  - [Doctoral Dissertation Defense Examination: Differential Row-Delta Bisimulation, Cross-Axis Layout Constraints, and Headless Window Capture Geometry in Cross-Platform Native GUI Substrates (2026-10-24)](defense/phd-defense-examination-2026-10-24.md) — Defense of GTK4 incremental row-delta parity (`Backend::apply_row_delta` / `B-1277`), container cross-axis allocation and canvas surface fill invariants (`B-1273`), compact headless Linux widget capture geometry (`B-1291`), and full AArch64 Linux L0–L4 verification ladder.
  - [Doctoral Dissertation Defense Examination: Non-Client Window Frame Insets, Dynamic Menu Inset Compensation, and Bounded Flex Allocation in Retained-Mode Native Desktop Substrates (2026-10-23d)](defense/phd-defense-examination-2026-10-23d.md) — Defense of Win32 non-client decoration calculus, in-window menu bar client area theft dynamics (B-878 / B-1303), declarative container flex allocation bounds (gui_event_dispatch / B-1302), visual parity discrimination, and L0–L4 empirical matrix verification.
  - [Doctoral Dissertation Re-Examination: Re-Examination of Bounded Automation Lifecycles and Cross-Target Example Boundaries (2026-10-23)](defense/phd-defense-reexamination-2026-10-23.md) — Re-examination confirming resolution of B-1297 (headless automation timeout fallback) and cross-target example isolation with reproducible evidence.
  - [Doctoral Dissertation Defense Examination: Declarative Layout Convergence, Bounded Test Loop Lifecycles, and Target-Isolation Invariants Across Heterogeneous Windowing Substrates (2026-10-23c)](defense/phd-defense-examination-2026-10-23c.md) — Defense of declarative container flexbox geometry (gui_declarative_demo), headless automated execution bounds via mandatory NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS fallback in scripts/run_windows_widget_examples.ps1, target-conditional compilation scoping for cross-platform verification (	est_window_size.rs), and L0–L4 verification ladder convergence.
  - [Doctoral Dissertation Defense Examination: Publication-Grade Paged Media Calculus, Pedagogical Narrative Invariants, and Chromatic Convergence Across Native Desktop Substrates (2026-10-23b)](defense/phd-defense-examination-2026-10-23b.md) — Comprehensive defense of the publication-grade PDF compilation engine (\scripts/build_book_pdf.py\), paged media layout geometry (\	able-layout: fixed; width: 100%\), pedagogical narrative invariants across 41 chapter frontispiece illustrations (\scripts/add_chapter_illustrations.py\), and ratification of the Wave 74 defect remediation topology (\B-1285\..\B-1289\).
  - [Doctoral Dissertation Defense Examination: Cross-Platform Visual Parity Invariants, Theme Mode Calculus, Layout Degeneracy Under Incomplete Declarative Binding, and Monograph Visual Substrate Soundness (2026-10-23)](defense/phd-defense-examination-2026-10-23.md) — Comprehensive visual audit of all 77 cross-platform screenshot tables in *The Native Contract*; isolates toolbar collapsing under deferred imperative attachment (B-1285), Win32 `ThemeMode::Dark` omissions in `apply_widget_theme` (B-1286), macOS `gui_widget_tree_view.png` blank canvas (B-1287), GPU paint asset directory asymmetry (B-1288), and GTK4 blank file chooser canvas (B-1289).
  - [Doctoral Dissertation Defense Examination: Bisimulation Invariants of Transactional Row-Delta Algebra, Process Tree Resource Accounting under Heterogeneous Runtimes, and Closed-World Monograph Quiescence (2026-10-18d)](defense/phd-defense-examination-2026-10-18d.md) — Holistic repository verification delta following Wave 72: audits formal observational bisimulation proofs (B-1278 / row_delta_bisimulation), multi-process tree resource attribution (B-1279 / runner.py Toolhelp32/procfs), quintuple-substrate parity (Mock, Win32, GTK4, Web, TUI), monograph size (56 units, 450.6 pages), and backlog quiescence.
  - [Doctoral Dissertation Defense Examination: Incremental Row-Delta Algebraic Calculus, Multi-Process Benchmark Attribution Invariants, and Topological Monograph Invariance (2026-10-18c)](defense/phd-defense-examination-2026-10-18c.md) — Post-Wave 71 architecture delta: audits Incremental Row-Delta Calculus & Tabular Mutation Invariance (PERF-016 / B-1249), multi-framework benchmark process tree isolation & WebView2 provenance (BENCH-010 / B-780), monograph topological navigation & status ledgers (BOOK-006 / B-1263, BOOK-008 / B-1265), and Win32 extended frame bounds (B-1164).
  - [Doctoral Dissertation Defense Examination: Quintuple-Substrate Convergence, Benchmark Methodology Invariants, and Algorithmic Performance Calculus (2026-10-18)](defense/phd-defense-examination-2026-10-18.md) — Holistic repository verification delta following Quintuple-Substrate Convergence: audits BENCH-001/1.1.0 pre-registration, A/A baseline variance, noise-aware Criterion trend gates, core algorithmic complexity bounds (PERF-008 through PERF-016), zero-allocation layout solving, and creation-time parent invariants (BUG-001).
  - [Complete Chapter-by-Chapter Examination of *The Native Contract* (2026-10-17)](defense/book-review-2026-10-17/00-index.md) — Per-unit adversarial review of all 48 book units (front matter, Chapters 1–41, Appendices A–F) against `02ffd0d3`, with claim audits, cross-examination, verdicts, and a consolidated defect taxonomy; 10 Blocker and 54 Major findings grouped into remediation rows B-1258..B-1270.
  - [Doctoral Dissertation Defense Examination: The Native Contract — Quintuple-Substrate Convergence across Desktop, Browser, and Terminal Runtimes (2026-10-17c)](defense/phd-defense-examination-2026-10-17c.md) — Holistic repository and monograph defense covering entire codebase (`crates/`, `apps/`, `scripts/`, `tests/`) and technical book (*The Native Contract*, 56 files, 128,177 words, 427.3 pp); audits quintuple-substrate homomorphisms, multi-turn settle invariants, pure-core feature-gated projection calculus $\pi_{\mathcal{F}}(\mathcal{W})$, and empirical L0–L4 matrix (1,420+ tests, 364/370 captures).
  - [Doctoral Dissertation Defense Examination: WebAssembly (WASM) Architecture, Semantic HTML5 DOM Substrate Convergence, Non-Blocking Event Pump Calculus, and Cross-Platform Observational Parity (2026-10-17b)](defense/phd-defense-examination-2026-10-17b.md) — Formal audit of the `native-gui-web` substrate, semantic HTML5 DOM element mappings, non-blocking `requestAnimationFrame` event pump, layout reflow calculus, feature-gated widget projections, and empirical L0–L4 verification ladder.
  - [Doctoral Dissertation Defense Examination: Terminal User Interface (TUI) Substrate Convergence, Discrete Character-Cell Invariants, Headless Frame Buffer Rasterization, and Five-Platform Observational Bisimulation (2026-10-17)](defense/phd-defense-examination-2026-10-17.md) — Formal audit of the proposed `native-gui-tui` substrate, continuous-to-discrete quantization homomorphisms ($\mathbb{R}^2 \to \mathbb{Z}^2$), headless bitmap frame buffer rasterization (`snapshot_rgba`), deterministic ANSI DFA event pump, and five-platform observational bisimulation ($\mathcal{S}_{\text{Mock}} \approx \mathcal{S}_{\text{TUI}}$).
  - [Doctoral Dissertation Defense Examination: WebAssembly HTML5 DOM Substrate Convergence, Non-Blocking Event Pump Formalisms, and Tri-Platform + WASM Observational Bisimulation (2026-10-16)](defense/phd-defense-examination-2026-10-16b.md) — Formal audit of the `native-gui-web` substrate, DOM lifecycle morphisms, non-blocking `requestAnimationFrame` event pump, and observational bisimulation ($\mathcal{S}_{\text{Mock}} \approx \mathcal{S}_{\text{Web}}$).
  - [Doctoral Dissertation Defense Examination: Comprehensive Monograph Audit of *The Native Contract* (2026-10-15)](defense/phd-defense-examination-2026-10-15.md) — Comprehensive empirical and theoretical cross-examination of the 409.6-page monograph across all 6 parts and 6 appendices; audits closed-world soundness ($|\mathcal{W}| = 33$), zero-dependency owned layout engine invariants, observational bisimulation under transactional NUL rollback, and isolates example target name drift (`gui_notepad` $\to$ `gui_text_editor`, `gui_paint` $\to$ `gui_drawing_board`).
  - [Doctoral Defense Examination (2026-10-13, Win32 Runtime Fidelity, Log Viewer In-Place Control Recycling, and Full Multi-Platform Layout Invariance)](defense/phd-defense-examination-2026-10-13.md) — Interactive Win32 Log Viewer feedback latency optimization (B-1156 / B-741: 4.4s to 6.5ms via in-place `RowWidget` recycling), Win32 `Backend::set_placeholder_text` trait forwarding, 14 Rust 1.94 Clippy lint resolutions (B-1157, B-1158), Win32 widget example window sizing & flex-grow allocation (B-1147), and multi-platform layout synchronization.
  - [Doctoral Defense Examination (2026-10-11c, Tri-Platform Perceptual Drift Enforcement, Pure-Core Decoupled Layout Calculus, and Production E2E Verification Convergence)](defense/phd-defense-examination-2026-10-11c.md) — Tri-platform perceptual drift baseline (B-1142), macOS blocking visual regression lane, production E2E reference suite convergence (B-1141), and pure-core flexbox layout invariants (B-1140).
  - [Doctoral Defense Examination (2026-10-11b, Native Control Presentation Fidelity, macOS Calendar Temporal Representation, and Cross-Platform Gallery Verification Discipline)](defense/phd-defense-examination-2026-10-11b.md) — Temporal presentation fidelity (NSDatePicker date grid vs clock B-1124), LinkLabel asynchronous URL dispatch (B-1125), window-scoped Retina capture fidelity, and gallery asset freshness auditing (B-1128).
  - [Doctoral Defense Examination (2026-10-11, Zero-Dependency Pure Core Calculus, Owned Layout Engine Convergence, and Native macOS AppKit Semantic Bisimulation)](defense/phd-defense-examination-2026-10-11.md) — Owned layout engine cutover & total Taffy decoupling (B-1100, B-1119), pure core zero-dependency boundary (B-1127), canonical identity sanitization (B-1120), live Cocoa interactive event loop and E2E semantic parity (B-1121), and VoiceOver accessibility audit (B-1122).
  - [Doctoral Defense Examination (2026-10-10, Contrast Luminance Calculus, Typographic Fallbacks & Accelerator Bisimulation)](defense/phd-defense-examination-2026-10-10.md) — Relative luminance thresholds vs WCAG AA text contrast in GTK styling, monospace typographic fallbacks, case-insensitive accelerator token parsing, and multi-platform gallery verification (B-1063).
  - [Doctoral Defense Examination (2026-10-09, Native Modal Dialog Interception, Synchronous Win32 Event Pumps & Benchmark Fidelity)](defense/phd-defense-examination-2026-10-09.md) — Win32 modal picker subsystem (`ChooseColorW`/`ChooseFontW`), synthetic mock screenshot substitution vs native OS presentation, and comparative benchmark adapter fidelity over frozen `task-core` (B-1110, B-1118, B-1113..B-1117).
  - [Doctoral Defense Examination (2026-10-08, CSV Workbench: bounded tabular storage, lexicographic ordering & presentation/model divergence)](defense/phd-defense-examination-2026-10-08.md) — CSV Workbench ordering thesis (lexicographic sort of numeric columns), selection-bisimulation (rectangular model vs single-cell presentation), `DataGridModel` column contract under ragged input, and RBE-004 marketing-vs-evidence discipline (B-1104, B-1105, B-1106, B-1107).
  - [Doctoral Defense Examination (2026-10-07, Action Showcases, Temporal Virtualization & Dialog Affordance Bisimulation)](defense/phd-defense-examination-2026-10-07d.md) — Action showcase tour replay bisimulation, high-frequency timer runloop starvation prevention, and AppKit dialog example layout collapse (B-1071, B-1041).
  - [Doctoral Defense Examination (2026-10-07, Drag-and-drop lifecycle, multi-MIME payload negotiation & pasteboard mediation)](defense/phd-defense-examination-2026-10-07c.md) — Terminal event ordering on window deactivation, non-blocking hover MIME negotiation vs synchronous OLE/AppKit payload scraping, and decoupling OS drop acknowledgment from re-entrant dialog presentation (CAP-009 / B-1047).
  - [Doctoral Defense Examination (2026-10-07, Extended windowing capabilities, re-entrant modal loops & transient lifecycle invariants)](defense/phd-defense-examination-2026-10-07b.md) — Re-entrant modal loops vs cooperative task queues, observational bisimulation of modal queue parking, AppKit window deallocation ordering, and accessibility focus trapping (CAP-008 / B-1046).
  - [Doctoral Defense Examination (2026-10-07, Cocoa event-loop feedback invariants, sizing contract homomorphism & typography affordances)](defense/phd-defense-examination-2026-10-07.md) — Cocoa window resize livelock prevention, AppKit collection widget preferred sizing, SQLite Explorer focus ring clearance, and portable monospace typography (B-1060, B-1053, B-1054).
  - [Doctoral Defense Examination (2026-10-05, native inspection & dialog capture topology)](defense/phd-defense-examination-2026-10-05k.md) — Unified native inspection primitives on GTK4, top-level dialog capture topology across Ui and Mock, and fail-safe Ui facade accessors with spec fallback (B-948..B-950).
  - [Doctoral Defense Examination (2026-10-05, in-process visual verification & E2E driver convergence)](defense/phd-defense-examination-2026-10-05j.md) — Cross-platform in-process visual verification, E2E driver GTK4 omission, Ui facade capture accessors, and Mock capture oracle parity (B-945, B-946, B-947).
  - [Doctoral Defense Examination (2026-10-05, zero-warning invariant across the test surface & clippy gate)](defense/phd-defense-examination-2026-10-05i.md) — The universal zero-warning claim falsified on the test-compilation lane (3 live warnings in `native-gui-examples` test targets) and the CI Mock-cell clippy `--all-targets -D warnings` gate falsified outright (13+ denied lints across 6 targets) (B-941, B-942, B-943, B-944).
  - [Doctoral Defense Examination (2026-10-05, diagnostic hygiene, check-cfg & testing matrix truth)](defense/phd-defense-examination-2026-10-05h.md) — Check-cfg condition registration in `apps/native-gui-examples`, dead-code elimination in example cores, and testing matrix synchronization with 100% Windows gallery coverage (B-938, B-939, B-940).
  - [Doctoral Defense Examination (2026-10-05, rustdoc zero-warning invariants & graph soundness)](defense/phd-defense-examination-2026-10-05g.md) — Rustdoc compilation graph under strict warning denial (`-D warnings`), redundant explicit links in prelude, private intra-doc link elimination, and CI documentation coverage (B-935, B-936, B-937).
  - [Doctoral Defense Examination (2026-10-05, exhaustive anti-vacuity & warning elimination)](defense/phd-defense-examination-2026-10-05f.md) — Exhaustive anti-vacuity manifests in `apps/native-gui-examples` E2E suites, warning elimination under `e2e` feature, and test governance documentation (B-932, B-933, B-934).
  - [Doctoral Defense Examination (2026-10-05, verification fidelity & CI execution liveness)](defense/phd-defense-examination-2026-10-05e.md) — Verification fidelity of builder library integration tests, CI test execution liveness across workspace members, package manifest parity (B-929, B-930, B-931).
  - [Doctoral Defense Examination (2026-10-05, architectural extraction & manifest hygiene)](defense/phd-defense-examination-2026-10-05d.md) — Architectural extraction of `apps/native-gui-builder`, manifest explicitness (`[lib]` target), smoke test non-vacuity (B-926, B-927, B-928).
  - [Doctoral Defense Examination (2026-10-05, reproducibility of completion claims)](defense/phd-defense-examination-2026-10-05b.md) — Adversarial audit of the two rows closed in the same session: are they reproducible at `HEAD`? Conditional pass on the executable contract, falsified on the verification contract; filed B-900 (B-899's anti-vacuity guard is inert — it sits behind the gate it guards, P1), B-901 (B-898's per-path allowlisting is absent at `HEAD`, P1), B-902 (shrink-guard default scan window is one commit, P2), B-903 (defense archive indexing drift, P2, resolved in-session).
  - [Doctoral Defense Examination (2026-10-05, workspace boundaries & gated-test invariants)](defense/phd-defense-examination-2026-10-05.md) — Post-incident integrity apparatus under review: target-parity dependency completeness, non-vacuous test execution, bounded allowlist attenuation. Conditional pass; filed B-897 (missing `windows` dependency in `apps/native-gui-examples`, P1), B-898 (path-level allowlist granularity, P2), B-899 (silent 0-test execution, P2) — B-898 and B-899 were later falsified by the 2026-10-05b examination.
  - [Doctoral Defense Examination (2026-10-04, provenance integrity)](defense/phd-defense-examination-2026-10-04b.md) — Adversarial review of the repository's own integrity machinery under autonomous agent writes: corruption-guard soundness, `default-members` build-surface coverage, and documentation truth. Conditional pass; restored the destroyed WYSIWYG builder/examples (B-884) and filed B-887 (`apps/native-gui-builder` outside every build gate, P1), B-888 (content-mass shrink cross-check unimplemented, P1), B-889 (wire it into the dev-cycle, P2).
  - [Doctoral Defense Re-Examination (2026-10-04, wave-23 delta)](defense/phd-defense-reexamination-2026-10-04b.md) — Contract-truth re-examination of the B-862–B-869 wave: Win32 property pairing audit, Tabs geometry guard, generator-gate honesty. Conditional pass; F1 source-level Cocoa class-name drift → B-869 scope extension; F2 gallery verifier can pass vacuously and mutates files in verify mode → B-876; B-866 split into B-870–B-875.
  - [Doctoral Defense Re-Examination (2026-10-04, post-split)](defense/phd-defense-reexamination-2026-10-04.md) — Cartographic-integrity re-examination of the B-829 multi-crate restructure. Conditional pass: the executable contract is preserved (L0-L4 green, 16/16 hygiene), the descriptive contract is falsified (live docs/skills/book source map still address pre-split paths); filed B-859 (agent instruction surface drift, P1), B-860 (book source map drift, P1), B-861 (remaining live-doc drift, P2).
- [Doctoral Defense Examination (2026-10-04)](defense/phd-defense-examination-2026-10-04.md) — Substrate-realization defense: Rich-Text Substrates, Caret-Projected Data Ingress, and System High-Contrast State Invariants. Conditional pass; filed B-840 (Win32 high-contrast state caching, P1), B-841 (multi-MIME native drop ingress for URLs/text, P1), B-842 (GTK4 inline rich-text images via child anchors, P2), B-843 (Win32 RichEdit inline rich-text images, P2).
- [Doctoral Defense Examination (2026-10-03b)](defense/phd-defense-examination-2026-10-03b.md) — Portability-invariant defense: cross-target *test-surface* compile integrity + behavioral-bisimulation oracle soundness. Conditional pass (4.0/5.0); filed B-833 (Win32 `batch_renamer` test target, `windows_by_handle`, P0), B-834 (GTK placeholder oracle weakened, P2), B-835 (`set_size` layout-root oracle, P2); materialized reserved B-832 (high-contrast detection); corrected the B-831 closure note.
  - [Doctoral Defense Examination (dev-cycle Phase 1, 2026-10-03)](defense/phd-defense-examination-2026-10-03.md) — Adopter-contract review (B-692–B-696), plus the Wave 15 Linux continuation: GTK563/563, native designer adoption, bounded app gates, export cleanup diagnostics and hub status (B-747/B-748).
  - [Doctoral Defense Re-Examination (dev-cycle Phase 8, 2026-10-03)](defense/phd-defense-reexamination-2026-10-03.md) — Scoped recheck of P1 distribution, package-size, Cocoa clipboard, and safety findings; GTK B-686 and Win32 B-717 remain open.
  - [Doctoral Confirmation Defense (Post-Wave 9, 2026-10-02)](defense/phd-defense-confirmation-wave9-2026-10-02.md) — Adversarial confirmation defense falsifying Theorem 3 on GTK4 (wake handle void), identifying 746 undocumented `unsafe` blocks, dynamic A11y notification void, `Ui` teardown gap, and Taffy `unwrap()` panic path (3.99/5.00, conditional pass; B-686–B-691).
  - [Doctoral Defense: Comprehensive Chapter-by-Chapter Examination of The Native Contract (2026-10-15)](defense/phd-defense-chapter-by-chapter-examination-2026-10-15.md) — Exhaustive chapter-by-chapter doctoral examination across all 40 chapters and 6 appendices of the monograph, verifying four-backend parity, owned layout calculus, and empirical ground truth.
  - [Doctoral Defense Examination (2026-10-16)](defense/phd-defense-examination-2026-10-16.md) — Substrate-realization and PR #2 defense: AT-SPI headless accessibility context checks, Rust 1.92 toolchain elevation, Win32 strict safety comment adjacency idempotence (`tray.rs`), and mock walkthrough geometric invariants.
  - [Doctoral Review Board Examination (Wave 6, 2026-10-02)](defense/phd-defense-review-board-examination-2026-10-02.md) — Review board session on post-Wave 6 layout calculus, dynamic Taffy visibility, and AppKit affordances.
  - [Doctoral Dissertation Defense (2026-10-02)](defense/phd-defense-examination-2026-10-02.md) — Comprehensive dissertation defense on heterogeneous native toolkit convergence, retained-declarative layout calculus, multi-root propagation, and Wave 5 visual audit remediation.
  - [Doctoral Dissertation Critical Review: The Native Contract (2026-09-24)](defense/phd-defense-book-critical-review-2026-09-24.md) — Monograph review board critique evaluating book architecture, epistemological claims, and technical pedagogy.
  - [Doctoral Confirmation Defense (2026-09-18)](defense/phd-defense-confirmation-2026-09-18.md) — Confirmation defense after the 2026-09-16 re-examination, assessing outstanding remediation items.
  - [PhD Defense Review Board Examination (2026-09-18)](defense/phd-defense-review-board-examination-2026-09-18.md) — Formal review-board critical remediation pass mapping residual gaps to concrete backlog items.
  - [PhD Defense Examination (2026-09-13)](defense/phd-defense-examination-2026-09-13.md) — Complete transcript and academic examination of the Native GUI architecture.
  - [PhD Defense Re-examination (2026-09-16)](defense/phd-defense-reexamination-2026-09-16.md) — Re-examination defense proceeding reviewing applied architectural remediations.
  - [PhD Defense Review Board Remediation](defense/phd-defense-review-board-remediation.md) — Review board findings, action items, and structural remediations across the codebase.
  - [Independent PhD Review Board Report](defense/phd-defense-independent-review-2026-09-15.md) — Second-board critique focused on release truthfulness, evidence reproducibility, accessibility validation, and documentation governance.
  - [Notepad & Calculator Defense Analysis](defense/notepad-calculator-defense-analysis.md) — Defense audit of the original notepad and calculator example implementations with remediation history.
  - [PRD Critical Analysis](defense/prd-critical-analysis.md) — Defense-style critical analysis and remediation plan for the core v1.0 PRD.

---

## 💼 Commercial & Business Documentation

Commercial strategy, Native GUI Assurance offers, monetization research, sales playbooks, EULA drafts, and brand assets are maintained in the dedicated commercial repository `the-native-contract` (`../the-native-contract`).

---

## ⚡ Active Coordination & Roadmaps

- [Backlog](backlog.md) — Single shared coordination log for all active and completed engineering tasks across all agents.
- [User Stories](prds/user-stories.md) — Personas, user stories, and acceptance criteria.
- [Product Improvements Roadmap](roadmaps/product-improvements-roadmap.md) — Milestone sequencing and PRD story tracking.

---

## 📁 Visual Assets Directory Layout

- `screenshots/windows/` — Generated per-widget and per-application native Win32 screenshots (`apps/` and `widgets/` subdirectories).
- `screenshots/linux/` — Generated per-widget GTK4 Linux screenshots and visual logs. (`screenshots/widgets/` now holds only `manifest.json`, the legacy GTK widget-manifest contract; the legacy PNG mirror was removed in GALLERY-017 / B-445.)
- `screenshots/macos/` — Generated macOS Cocoa captures.
- `screenshots/manifest.json` — Machine-readable cross-platform screenshot metadata manifest.
- `screenshots/blog/` — Curated, cropped, and annotated cards for marketing and blog posts.
- `screenshots/brand/` — Vector and raster brand marks and logos.

---

## 🗂️ Complete Alphabetical Document Index

| Document | Category | Summary |
|---|---|---|
| [ADR: WidgetSpec Typing](decisions/adr-widgetspec-typing.md) | Architecture | Flat struct vs. per-kind typed specs decision record |
| [Advanced Controls Architecture RFC](spikes/advanced-control-architecture-rfc.md) | Spikes / RFC | Contract specification for PropertyGrid, StyledText, and WebView |
| [Advanced Controls Five-Year Plan](roadmaps/advanced-controls-five-year-plan.md) | Strategy | 2026-2031 strategy for complex native controls |
| [Advanced Controls Test Plan](quality/advanced-controls-test-plan.md) | Testing | Validation and safety gates for advanced controls |
| [App-Authoring DX Research](spikes/app-authoring-dx-research.md) | Spikes / RFC | Developer experience audit and high-level authoring roadmap |
| [Architecture Invariants](reference/architecture.md) | Architecture | Digest of the FFI ownership and coordinate-space invariants, cross-linked to the book |
| [Backend Development Guide](guides/backend-development.md) | Guides | Step-by-step guide for implementing platform backends |
| [Backlog](backlog.md) | Coordination | Central engineering coordination log |
| [Benchmark Results](benchmarks/benchmark-results.md) | Benchmarks | Measured performance, memory RSS, and binary size evidence |
| [Competitive Benchmark War Map](benchmarks/competitive-benchmark-war-map-2026-10.md) | Benchmarks | Competitive benchmark-credibility research and prioritized benchmark-program improvements |
| Commercial & Business Strategy | Commercial | Native GUI Assurance, monetization research, sales playbooks, and EULA drafts (maintained in sibling `the-native-contract` repository) |
| [Canvas API RFC](design/canvas-api-rfc.md) | Architecture | Retained 2D drawing API contract specification |
| [Continuous Input Tensor RFC](spikes/input-tensor-algebra-rfc.md) | Spikes / RFC | Draft `InputFrame` tensor algebra for touch/stylus input (B-517, feeds B-172) |
| [Contract: ADV-002 Advanced Controls RFC](decisions/adv-002-advanced-control-architecture-contract.md) | Architecture | Extension traits, OperationId, DecisionToken default-deny contract |
| [Contract: CAP-001d Cocoa Accessibility](decisions/cap-001d-cocoa-accessibility-contract.md) | Architecture | AppKit NSAccessibility formal protocol mapping contract |
| [Contract: CAP-002b Native Focus Application](decisions/cap-002b-native-focus-contract.md) | Architecture | Native focus transitions and event ordering contract |
| [Contract: CAP-002c Keyboard, IME & Caret](decisions/cap-002c-keyboard-ime-contract.md) | Architecture | KeyDown, Char, IME, and caret metrics contract |
| [Contract: CAP-004b Native Theme Application](decisions/cap-004b-native-theme-contract.md) | Architecture | Native theme token styling and override contract |
| [Contract: CAP-004c System Theme Detection](decisions/cap-004c-system-theme-detection-contract.md) | Architecture | System light/dark detection and change notification contract |
| [Contract: COCOA-003c Table View Bridge](decisions/cocoa-003c-table-view-bridge-contract.md) | Architecture | NSTableView/NSOutlineView collection bridge contract |
| [Contract: COCOA-005 Context Menu & Drag](decisions/cocoa-005-context-menu-drag-contract.md) | Architecture | NSView.menu context hit-testing and row drag/drop parity contract |
| [Contract: NPC-008c Cocoa Toolbar](decisions/npc-008c-cocoa-toolbar-contract.md) | Architecture | Window-owned NSToolbar composition and smoke protocol contract |
| [Contract: PG-116 EXIF Orientation](decisions/pg-116-exif-orientation-contract.md) | Architecture | EXIF rotation and decode limits contract |
| [Contract: PG-117 Canvas Zoom & Pan](decisions/pg-117-viewer-zoom-pan-contract.md) | Architecture | Photo viewer Canvas transform and zoom ladder contract |
| [Cookbook](guides/cookbook.md) | Guides | Copy-pasteable recipes for common desktop UI patterns |
| [DataGrid Model Storage Tiers](design/datagrid-model-tiers.md) | Architecture | Lazy/file-backed `DataGridModel` tiers, eviction, and per-backend feasibility (B-875) |
| [Development Cycle (`/dev-cycle`)](guides/dev-cycle.md) | Guides | Composite review → capture → gallery review → dispatch-wave workflow |
| [Drawing API wxWidgets Migration Spike](spikes/architecture-drawing-api-wxwidgets-migration-spike.md) | Spikes / RFC | Migration contract and conformance strategy for Canvas drawing |
| [Examples Index](examples-index.md) | Galleries | Text index of runnable examples and their headless twins |
| [File Manager PRD](prds/prd-file-manager.md) | PRDs | Dual-pane desktop file browser product requirements |
| [Five-Year Concurrent Execution Plan](roadmaps/five-year-concurrent-execution-plan.md) | Strategy | Multi-agent execution plan across desktop, Canvas, and advanced controls |
| [Fluent Catalog Evaluation](spikes/defense-009-fluent-evaluation.md) | Spikes / RFC | Localization catalog evaluation vs Rust catalog |
| [Framework Comparison](benchmarks/comparison.md) | Benchmarks | Benchmark numbers for Native GUI vs egui, iced, and Tauri |
| [GTK Sample Audit](audits/gtk-sample-audit.md) | Audits | Comparison with GTK4 demo and GNOME applications |
| [High-DPI Displays](guides/high-dpi.md) | Guides | Display scaling per backend, what apps need to do, and how to test it |
| [Independent PhD Review Board Report](defense/phd-defense-independent-review-2026-09-15.md) | Reviews | Independent second-board critique and governance remediation ARs |
| [macOS (Cocoa) Backend](platforms/macos.md) | macOS | Requirements, design, shipped status, test plan, and runbook in one document |
| [MCP Development Acceleration](spikes/mcp-development-acceleration.md) | Spikes / RFC | Model Context Protocol integration and developer acceleration |
| [Win32 Modular Refactor Plan](spikes/win32-modular-refactor-plan.md) | Spikes / RFC | Win32 lane module boundaries and the 14k-line execution trigger |
| [Notepad & Calculator Defense Analysis](defense/notepad-calculator-defense-analysis.md) | Reviews | Example application defense review and remediation history |
| [Paint App PRD](prds/prd-paint-app.md) | PRDs | Raster paint editor product requirements |
| [MarkPad PRD](prds/prd-markdown-editor.md) | PRDs | Live Markdown word processor product requirements |
| [PhD Defense Book Review (2026-09-24)](defense/phd-defense-book-critical-review-2026-09-24.md) | Reviews | Monograph critical review and epistemological audit of The Native Contract |
| [PhD Defense Confirmation (2026-09-18)](defense/phd-defense-confirmation-2026-09-18.md) | Reviews | Confirmation defense record and outstanding-remediation status |
| [PhD Defense Examination (2026-09-13)](defense/phd-defense-examination-2026-09-13.md) | Reviews | Academic defense transcript and examination record |
| [PhD Defense Examination (2026-11-17 Session B)](defense/phd-defense-examination-2026-11-17b.md) | Reviews | Cocoa native drag sessions (CAP-009 / B-1047 / B-575), AppKit FFI exception isolation & macOS quiescence |
| [PhD Defense Examination (2026-11-17)](defense/phd-defense-examination-2026-11-17.md) | Reviews | Modular widget slicing, cross-platform native drag sessions & hardware observability |
| [PhD Defense Examination (2026-11-16)](defense/phd-defense-examination-2026-11-16.md) | Reviews | Modular feature slicing, affine dead-code elimination & geometry placement calculus |
| [PhD Defense Examination (2026-11-14)](defense/phd-defense-examination-2026-11-14.md) | Reviews | Multi-platform visual coherence, aspect ratio invariance, intrinsic column auto-sizing & headless rendering |
| [PhD Defense Examination (2026-11-13c)](defense/phd-defense-examination-2026-11-13c.md) | Reviews | Reactive task cancellation, spatial focus chain algebras in wrapping layouts & headless capability degradation |
| [PhD Defense Examination (2026-11-13b)](defense/phd-defense-examination-2026-11-13b.md) | Reviews | Asynchronous task bridge, async-signal-safe terminal restoration & bounded flex wrap calculus |
| [PhD Defense Examination (2026-11-13 Book)](defense/phd-defense-book-examination-2026-11-13.md) | Reviews | The Native Contract publication monograph audit, wxWidgets lineage & PDF layout |
| [PhD Defense Examination (2026-11-13)](defense/phd-defense-examination-2026-11-13.md) | Reviews | Interactive state consistency, non-destructive mutation algebras & universal terminal parity |
| [PhD Defense Examination (2026-11-11)](defense/phd-defense-examination-2026-11-11.md) | Reviews | Typographic system font propagation, high-DPI dialog metrics & Windows visual verification |
| [PhD Defense Examination (2026-11-10b)](defense/phd-defense-examination-2026-11-10b.md) | Reviews | Empirical soundness, Cocoa combo box dynamic mutation & terminal viewport constraints |
| [PhD Defense Examination (2026-11-10)](defense/phd-defense-examination-2026-11-10.md) | Reviews | Discrete multi-pane automata, accessible fast-entry popovers & subpixel baseline parity |
| [PhD Defense Examination (2026-11-09b)](defense/phd-defense-examination-2026-11-09b.md) | Reviews | Enterprise LOV discrete automata, popover bisimulation, TUI GPU degradation & glitch heuristics |
| [PhD Defense Examination (2026-11-09)](defense/phd-defense-examination-2026-11-09.md) | Reviews | Win32 dark theme styling, TUI cell-grid viewport constraint calculus & Windows visual atlas |
| [PhD Defense Examination (2026-11-08b)](defense/phd-defense-examination-2026-11-08b.md) | Reviews | Batch filesystem isolation, showcase tour bisimulation, header conservation & E2E suite |
| [PhD Defense Examination (2026-11-08)](defense/phd-defense-examination-2026-11-08.md) | Reviews | Element bounding box geometry, discrete selection indicators, synthetic fixtures & catalog counts |
| [PhD Defense Examination (2026-11-07b)](defense/phd-defense-examination-2026-11-07b.md) | Reviews | TUI coordinate normalization, dual-model option fallback & GTK 4.14 packaging boundaries |
| [PhD Defense Examination (2026-11-07)](defense/phd-defense-examination-2026-11-07.md) | Reviews | AppKit GroupBox title insets, tour state bisimulation, autoclose bounds & fixture isolation |
| [PhD Defense Book Examination (2026-10-31)](defense/phd-defense-book-examination-2026-10-31.md) | Reviews | Monograph audit of The Native Contract: 56 units, 198 code samples, visual atlas & security bounds |
| [PhD Defense Examination (2026-10-31)](defense/phd-defense-examination-2026-10-31.md) | Reviews | Cocoa coordinate normalization, GPU canvas frame stabilization & tabular metric bounds |
| [PhD Defense Examination (2026-10-26)](defense/phd-defense-examination-2026-10-26.md) | Reviews | Raw window handle 0.6 interop, GTK feature decoupling & DataGrid header bounds |
| [PhD Defense Examination (2026-10-24f)](defense/phd-defense-examination-2026-10-24f.md) | Reviews | Win32 SplitPane divider tracking, multiline static label bounds & layout convergence |
| [PhD Defense Examination (2026-10-24e)](defense/phd-defense-examination-2026-10-24e.md) | Reviews | Incremental tabular row-delta calculus, split-pane divider tracking & AppKit Retina normalization |
| [PhD Defense Examination (2026-10-24d)](defense/phd-defense-examination-2026-10-24d.md) | Reviews | Combinatorial feature slicing, affine dead-code elimination & paged-media document calculus |
| [PhD Defense Examination (2026-10-24c)](defense/phd-defense-examination-2026-10-24c.md) | Reviews | Semantic HTML5 projection calculus, radio group mutual exclusion & state preservation invariants |
| [PhD Defense Examination (2026-10-24b)](defense/phd-defense-examination-2026-10-24b.md) | Reviews | Continuous SplitPane divider relayout, modal picker lifecycles & responsive equilibrium |
| [PhD Defense Examination (2026-10-24)](defense/phd-defense-examination-2026-10-24.md) | Reviews | Row-delta bisimulation, cross-axis canvas containment & Linux widget geometry |
| [PhD Defense Examination (2026-10-23d)](defense/phd-defense-examination-2026-10-23d.md) | Reviews | Non-client window frame insets, dynamic menu compensation & bounded flex allocation |
| [PhD Defense Examination (2026-10-23c)](defense/phd-defense-examination-2026-10-23c.md) | Reviews | Declarative layout convergence, bounded test loop lifecycles & cross-target isolation |
| [PhD Defense Examination (2026-10-18c)](defense/phd-defense-examination-2026-10-18c.md) | Reviews | Incremental row-delta algebraic calculus, multi-process benchmark attribution & topological monograph invariance |
| [PhD Defense Examination (2026-10-18b)](defense/phd-defense-examination-2026-10-18b.md) | Reviews | Transactional state inversion, root-bounded cache conservation & executable monograph soundness |
| [PhD Defense Examination (2026-10-18)](defense/phd-defense-examination-2026-10-18.md) | Reviews | Quintuple-substrate convergence, benchmark methodology invariants & algorithmic performance calculus |
| [PhD Defense Examination (2026-10-17c)](defense/phd-defense-examination-2026-10-17c.md) | Reviews | The Native Contract quintuple-substrate convergence defense across Desktop, Web & TUI |
| [PhD Defense Examination (2026-10-17b)](defense/phd-defense-examination-2026-10-17b.md) | Reviews | WebAssembly (WASM) substrate convergence, HTML5 DOM semantics & non-blocking event pump |
| [PhD Defense Examination (2026-10-17)](defense/phd-defense-examination-2026-10-17.md) | Reviews | Terminal User Interface (TUI) substrate convergence, discrete cell invariants & headless frame buffer |
| [PhD Defense Re-Examination (2026-10-04 post-split)](defense/phd-defense-reexamination-2026-10-04.md) | Reviews | Post-split convergence audit: live artifact path integrity across skills, book, and docs (B-859-B-861) |
| [PhD Defense Examination (2026-10-04)](defense/phd-defense-examination-2026-10-04.md) | Reviews | Substrate realization: RichText, drop MIME ingress, Win32 high contrast state (B-840–B-843) |
| [PhD Defense Examination (2026-10-03b)](defense/phd-defense-examination-2026-10-03b.md) | Reviews | Portability-invariant defense: Win32 test-surface compile + bisimulation oracle soundness (B-832–B-835) |
| [PhD Defense Re-Examination (2026-10-03)](defense/phd-defense-reexamination-2026-10-03.md) | Reviews | Scoped dev-cycle recheck of P1 remediations and remaining platform gates |
| [PhD Defense Re-examination (2026-09-16)](defense/phd-defense-reexamination-2026-09-16.md) | Reviews | Follow-up doctoral re-examination record |
| [PhD Defense Review Board Examination (2026-09-18)](defense/phd-defense-review-board-examination-2026-09-18.md) | Reviews | Critical remediation pass mapping residual gaps to concrete backlog items |
| [PhD Defense Review Board Remediation](defense/phd-defense-review-board-remediation.md) | Reviews | Dissertation review board findings and remediation plan |
| [Photo Gallery PRD](prds/prd-photo-gallery.md) | PRDs | Photo browser and lighttable product requirements |
| [PRD Critical Analysis](defense/prd-critical-analysis.md) | Reviews | Critical analysis of the v1.0 PRD |
| Book Screenshot Integration Spec | PRDs | Historical PRD for visual grounding across *The Native Contract* |
| [Product Improvements Roadmap](roadmaps/product-improvements-roadmap.md) | Coordination | Milestone sequencing and feature backlog map |
| [Project Timeline](roadmaps/project-timeline.md) | Reviews | Historical timeline of delivered milestones |
| [Qt Sample Audit](audits/qt-sample-audit.md) | Audits | Comparison with Qt widget and application examples |
| [Release Checklist](quality/release-checklist.md) | Guides | Release verification checklist and finalization steps |
| [Safety Evidence](quality/safety-evidence.md) | Testing | Miri and sanitizer evidence for the library's safety boundary (RBE-001) |
| [Screenshot Gallery](screenshot-gallery.md) | **Galleries** | The single visual gallery: 3-lane desktop comparison matrix (generated) |
| [Test Plan](quality/test-plan.md) | Testing | Test scope, suites, and conventions (the L0–L4 levels live in the testing matrix) |
| [Testing Matrix](quality/testing-matrix.md) | Testing | Canonical CI test matrix and capture workflow |
| [The Webview Tax](audits/the-webview-tax.md) | Audits | Whitepaper on memory and binary size of webviews vs native |
| [Tutorial](guides/tutorial.md) | Guides | Getting started tutorial building your first app |
| [User Stories](prds/user-stories.md) | Coordination | Product user stories and personas |
| [Visual Regression Policy](quality/visual-regression.md) | Testing | Blessed-baseline screenshot comparison: thresholds, update review, exceptions |
| [Widget Expansion Roadmap](roadmaps/widget-expansion-roadmap.md) | Architecture | Doc-first designs for new shared widgets |
| [Widget Reference](reference/widget-reference.md) | Guides | Comprehensive API reference for shared widgets |
| [wxWidgets Sample Audit](audits/wxwidgets-sample-audit.md) | Audits | Comparison with wxWidgets sample families |
| [WYSIWYG Builder Five-Year Plan](roadmaps/wysiwyg-builder-five-year-plan.md) | Strategy | Long-range strategy for the visual GUI designer |
| [WYSIWYG Builder Coverage Ledger](design/wysiwyg-coverage.md) | Architecture | Per-widget ingestion status in the visual designer |
| [WYSIWYG Editor Design](design/wysiwyg-editor-design.md) | Architecture | Visual editor detailed design specification |

---

## Source-Of-Truth Rules

1. Current API behavior is defined by `crates/*/src/`, then documented in `widget-reference.md`.
2. New widget design and parity expectations begin in `widget-expansion-roadmap.md`.
3. CI cells, capture status, and release evidence live in `docs/quality/testing-matrix.md`.
4. **Within the docs set, all screenshots live in exactly one place**: the generated [Screenshot Gallery](screenshot-gallery.md). No other page under `docs/` embeds gallery images — link to the gallery instead. The book (`book/`) embeds its own authored figures from the same capture library.
5. Runnable examples and their headless twins are indexed in `examples-index.md` (generated tables, no images).
6. Product scope lives in `prd.md` and feature-specific PRDs; analysis documents explain decisions but do not redefine scope.
7. Generated screenshot logs and alternate captures are evidence from a run, not normative documentation.

When two documents disagree, update the narrower derived page to match the applicable source of truth and record a follow-up in `backlog.md` when the disagreement affects implementation or release criteria.
