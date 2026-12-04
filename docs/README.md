# Documentation Map

Welcome to the canonical `native-gui` 1.0 documentation hub. This directory contains architectural specifications, API contracts, a single visual screenshot gallery, testing matrices, product plans, and contributor runbooks across Windows (Win32), Linux (GTK4), and macOS (Cocoa), alongside the headless `Mock` backend for CI. Cocoa uses modern `objc2` with native `MetalCanvas` surfaces and live Apple Silicon evidence, while Win32 and GTK4 provide native `VulkanCanvas` surfaces. CAP-026's shared degradation contract is implemented across backends. Use the generated [gallery](screenshot-gallery.md) for current capture counts and the [testing matrix](quality/testing-matrix.md) and [claim ledger](quality/claim-evidence-ledger.md) for support boundaries.

Related material is grouped into subfolders: `guides/` (tutorial, cookbook, backend guide, macOS Cocoa runbook), `reference/` (architecture invariants, the widget reference), `quality/` (test plan, testing matrix, visual regression, release checklist, safety evidence, the claim-to-evidence ledger), `design/` (Canvas and WYSIWYG design), `prds/` (product requirements and user stories), `screenshots/` (capture assets), and `benchmarks/`.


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
  from the issue tracker or an open discussion.
- **Read the architecture in depth:** consult
  [Architecture Invariants](reference/architecture.md) and the [Widget Reference](reference/widget-reference.md).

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
- [Agent verification contract](guides/agent-verification-contract.md) — Rules every coding agent follows before marking work done: the owning test target, no weakened expectations, visual evidence at actual size, accurate per-platform status, and the done-report template (B-1445).
- [High-DPI Displays](guides/high-dpi.md) — How Native GUI scales windows, fonts, icons and canvases on 125%, 150%, 200% and Retina screens, what app code needs to do, and how to test each platform, with side-by-side screenshots.
- [Resize Guidelines](guides/resize-guidelines.md) — Rules R1–R6 every example follows when its window grows or shrinks (layout root, flex-grow content, min sizes, re-flow, no clipping) plus the `audit_example_resize.py` audit (B-819).
- [Window Persistence Recipe](guides/window-persistence-recipe.md) — Practical guide for geometry restore on launch, multi-monitor clamping, and atomic save on close (B-603).
- [Widget Reference](reference/widget-reference.md) — Exhaustive API reference for all shared widgets, container layout rules, dialog APIs, and event structures.
- [Backend Development Guide](guides/backend-development.md) — Architectural guide for implementing or extending native platform backends via the `Backend` trait seam.
- [Development Cycle](guides/dev-cycle.md) — The `/dev-cycle` agent workflow: preflight, adversarial review, serialized captures, gallery review, and gated `dispatch-wave` rounds until the backlog has no dispatchable rows.
- [Release Checklist](quality/release-checklist.md) — Pre-release validation steps, packaging verification, and release gating criteria.
- [v1.0 Release Readiness Audit](quality/v1-release-readiness-audit.md) — Comprehensive audit covering the 34-widget catalog parity scorecard, SemVer stability, headless verification, and GA sign-off checklist (B-604).
- [Claim-to-Evidence Ledger](quality/claim-evidence-ledger.md) — Checked map of every public support/parity claim to its evidence level, proving artifact, and open items; enforced by `scripts/check_claims.py` in the hygiene job.

---

## 📐 Architecture, RFCs & Design Specifications

- [Original owned layout engine](design/owned-layout-engine.md) — Delivered
  layout engine (Epic B-1080): owned API/algorithms, compatibility inventory,
  independent geometry/performance gates, and completed dependency cutover (B-1100, B-1119).
- [WebAssembly / DOM Backend Architecture](design/wasm-dom-backend.md) — Delivered
  WebAssembly substrate (Epic B-1166): semantic HTML5 DOM mapping, non-blocking rAF event loop,
  owned flexbox layout integration, 2D Canvas, and browser test harness.
- [Architecture Invariants](reference/architecture.md) — One-screen digest of the FFI memory-boundary/ownership and coordinate-space invariants.
- [Canvas API RFC](design/canvas-api-rfc.md) — Retained 2D drawing API design decisions (DRAW-002 / B-120) for vector and raster surfaces.
- [DataGrid Model Storage Tiers](design/datagrid-model-tiers.md) — Design record for lazy and file-backed `DataGridModel` tiers, eviction, the `!Send` threading contract, and per-backend feasibility (B-875). Design only — no performance claim.
- [WYSIWYG Editor Design](design/wysiwyg-editor-design.md) — Architecture, document model, canvas hit-testing, and property inspector design for the native visual designer.
- [WYSIWYG Builder Coverage Ledger](design/wysiwyg-coverage.md) — Automated per-widget-kind ingestion status (palette, scene, inspector, preview, design JSON); regenerate with `cargo run --example mock_wysiwyg_editor -- --coverage`.
- The design decision records the guides cite by ID (`CAP-*`, `COCOA-*`, `DRAW-*`, `ST-*` and similar) are kept with the maintainers' internal notes and are not part of this repository. Each guide states the behavior it relies on.

---

## 📋 Product Requirements Documents (PRDs)

- [Core Platform PRD](prds/prd-core.md) — Core Native GUI v1.0 product requirements, backend scope, and milestones (`GH-001`–`GH-019`, `GH-035`, `GH-081`–`GH-090`).
- [Competitive Task Benchmark Epic](prds/competitive-task-benchmarks/epic.md) — Planned equivalent-task comparisons against egui, iced, Slint, fltk-rs and required Tauri, including loaded responsiveness, data delivery, idle cost and lifecycle growth (B-769/B-779; implementation B-770-B-778, B-780/B-781).
- [File Manager PRD](prds/prd-file-manager.md) — Dual-pane file manager application specifications and acceptance criteria (`GH-020`–`GH-034`).
- [Paint App PRD](prds/prd-paint-app.md) — MS Paint-style raster drawing editor specifications, tool semantics, and Canvas integration (`GH-050`–`GH-061`).
- [MarkPad PRD](prds/prd-markdown-editor.md) — live-rendered Markdown word processor: offset-stable `RichText` style runs, URL/image drag-and-drop, ArtProvider toolbar, and theming (`GH-073`–`GH-080`, epic B-792).
- [Photo Gallery PRD](prds/prd-photo-gallery.md) — Lighttable photo browser user stories, thumbnail cache, inspector, and rating store (`GH-036`–`GH-049`).
- *Book Screenshot Integration PRD* (`prds/prd-book-screenshot-integration.md`, archived in *The Native Contract* workflow) — Visual grounding across *The Native Contract* (`GH-062`–`GH-072`).

---

## 🛠️ Application & Showcase Specifications

- [Drawing Board Editing](drawing-board-editing.md) — In-session text objects, native font chooser integration, 90°/180° rotation, cropping, transparency preview, and image format export.
- [Log Viewer Large-File Windows](log-viewer-large-files.md) — 4 GiB+ chunk-windowed indexing, reverse physical-line scanning, bounded memory queues, and asynchronous live-tail follow mode (B-1478).
- [Markdown Editor Tools](markdown-editor-tools.md) — Live heading outline, list continuation, spell check, clipboard image pasting, and HTML/PDF export.
- [Process Monitor Job Containment](process-monitor.md) — Child process spawning, Job Object containment (Windows), process group escalation (Unix), and guarded tree termination.
- [Example Suite Polish](example-suite-polish.md) — Interactive workflows, drag-and-drop handling, journaled batch renames, and calculator history across the example applications.

---

## 🍎 macOS Subsystem (Cocoa)

- [macOS (Cocoa) Backend](guides/macos-cocoa.md) — The single macOS document: requirements (`GH-005`), detailed design and shipped implementation status (modern `objc2`, live Apple Silicon verification, B-632, B-645, B-650..B-656), test plan, and contributor runbook.

---

## 📊 Audits, Benchmarks & Industry Comparisons

- [Benchmark Results](benchmarks/benchmark-results.md) — Measured performance evidence (Criterion benchmarks, memory RSS, startup latency, binary footprint).
- [Framework Comparison](benchmarks/comparison.md) — Rigorous same-protocol benchmark comparing `native-gui` against `egui`, `iced`, and `Tauri`; regenerate with `scripts/benchmarks/run_comparison.ps1`.
- [Competitive Benchmark Map (2026-10)](benchmarks/competitive-benchmark-map-2026-10.md) — Structural research on benchmark credibility across Tauri, egui, iced, Slint, Flutter, and community harnesses, with a prioritized plan to make Native GUI's benchmarks the neutral reference.
- [Task Benchmark Plan](prds/competitive-task-benchmarks/epic.md) — Forms, data browsing, live logs, worker-to-visible delivery, lifecycle resource curves and an optional canvas extension; includes the Tauri webview, not just its Rust host. Planned, not measured.
- [Large-Data Grid Proof-Point Track](prds/competitive-task-benchmarks/epic.md#w2-l-large-data-grid-performance-and-proof-point-track) — Planned 10k/100k/1m-row comparisons with resident/lazy profiles, scroll/edit/filter/sort/update tests and independently reproducible evidence bundles (B-782-B-785). No large-grid advantage claimed yet.

---

## 🧪 Testing & Quality Assurance

- [Test Plan](quality/test-plan.md) — Test scope, suites, and conventions (the L0–L4 taxonomy lives in the testing matrix).
- [Testing Matrix](quality/testing-matrix.md) — Live platform test matrix, runner commands, generated artifacts, and screenshot QA status.
- [Visual Regression Policy](quality/visual-regression.md) — Blessed-baseline screenshot comparison: pHash thresholds, baseline update review flow, artifact retention, and per-platform exceptions (B-329 / B-429, DEFENSE-004 / IRB-003).
- [Safety Evidence](quality/safety-evidence.md) — Miri and sanitizer lanes over the library's safety boundary (RBE-001).
- [Advanced Controls Test Plan](quality/advanced-controls-test-plan.md) — Capability gates, accessibility audits, and security testing for advanced controls.

---

## 📜 Technical Reviews & Project History

- Technical review records and older planning notes moved out of this repository on 2026-11-30 and are kept with the maintainers' internal notes.

---

## ⚡ Active Coordination & Roadmaps

- [User Stories](prds/user-stories.md) — Personas, user stories, and acceptance criteria.

---

## 📁 Visual Assets Directory Layout

- `screenshots/windows/` — Generated per-widget and per-application native Win32 screenshots (`apps/` and `widgets/` subdirectories).
- `screenshots/linux/` — Generated per-widget GTK4 Linux screenshots and visual logs. (`screenshots/widgets/` now holds only `manifest.json`, the legacy GTK widget-manifest contract; the legacy PNG mirror was removed in GALLERY-017 / B-445.)
- `screenshots/macos/` — Generated macOS Cocoa captures.
- `screenshots/web/` — Generated headless WebAssembly DOM captures (`apps/` and `widgets/`).
- `screenshots/tui/` — Generated deterministic cell-grid TUI captures (`apps/` and `widgets/`).
- `screenshots/manifest.json` — Machine-readable cross-platform screenshot metadata manifest.
- `screenshots/blog/` — Curated, cropped, and annotated cards for marketing and blog posts.
- `screenshots/brand/` — Vector and raster brand marks and logos.

---

## 🗂️ Complete Alphabetical Document Index

| Document | Category | Summary |
|---|---|---|
| [Accessibility Conformance Recipe](guides/accessibility-conformance-recipe.md) | Guides | Screen-reader roles, focus traversal, and AT-SPI/UIA/NSAccessibility conformance |
| [Advanced Controls Test Plan](quality/advanced-controls-test-plan.md) | Testing | Validation and safety gates for advanced controls |
| [Architecture Invariants](reference/architecture.md) | Architecture | Digest of the FFI ownership and coordinate-space invariants |
| [Backend Development Guide](guides/backend-development.md) | Guides | Step-by-step guide for implementing platform backends |
| [Backend Trait Split Proposal](design/backend-trait-split.md) | Architecture | Proposed 2.0 capability-trait split for `Backend` |
| [Benchmark Results](benchmarks/benchmark-results.md) | Benchmarks | Measured performance, memory RSS, and binary size evidence |
| [Calendar Widget Recipe](guides/calendar-widget-recipe.md) | Guides | Embedding and configuring `WidgetKind::Calendar` across backends |
| [Canvas API RFC](design/canvas-api-rfc.md) | Architecture | Retained 2D drawing API contract specification |
| [Code Editor Recipe](guides/code-editor-recipe.md) | Guides | Piece-table buffer, incremental lexer, and line-gutter editor recipe |
| [Competitive Benchmark Map](benchmarks/competitive-benchmark-map-2026-10.md) | Benchmarks | Competitive benchmark-credibility research and prioritized benchmark-program improvements |
| [Competitive Task Benchmark Contract v1](prds/competitive-task-benchmarks/contract-v1.md) | PRDs | Benchmark task methodology, pairing, and evidence contract specification |
| [Cookbook](guides/cookbook.md) | Guides | Copy-pasteable recipes for common desktop UI patterns |
| [Core Platform PRD](prds/prd-core.md) | PRDs | Core Native GUI v1.0 product requirements and milestones |
| [Criterion Trends](benchmarks/criterion-trends.md) | Benchmarks | Historical Criterion microbenchmark regression tracking |
| [Custom Canvas Drawing Recipe](guides/custom-canvas-drawing-recipe.md) | Guides | Retained display-list architecture and custom 2D drawing recipes |
| [Custom Widget Authoring Recipe](guides/custom-widget-authoring-recipe.md) | Guides | Composing reusable custom controls from shared primitives |
| [Data Grid Comparison](benchmarks/data-grid-comparison.md) | Benchmarks | Populated 500- and 5,000-row DataGrid comparison on Windows 11 x64 and ARM64 |
| [DataGrid Model Storage Tiers](design/datagrid-model-tiers.md) | Architecture | Lazy/file-backed `DataGridModel` tiers, eviction, and per-backend feasibility (B-875) |
| [Designer Export](guides/designer-export.md) | Guides | Validated Rust and checkout-local project export from the WYSIWYG designer |
| [Desktop Packaging Recipe](guides/desktop-packaging-recipe.md) | Guides | Installers, bundles, manifests, and code signing for Windows, Linux, and macOS |
| [Development Cycle (`/dev-cycle`)](guides/dev-cycle.md) | Guides | Composite review → capture → gallery review → dispatch-wave workflow |
| [Drag-and-Drop Recipe](guides/drag-and-drop-recipe.md) | Guides | File drop targets and row drag-and-drop event flows |
| [E2E Testing Framework](design/e2e-testing-framework.md) | Architecture | In-process driver, locators, and remote JSON-RPC testing design |
| [E2E Testing Guide](guides/e2e-guide.md) | Guides | Writing and running headless and native `e2e` user-journey tests |
| [Embedding Native GUI](guides/embedding-native-gui.md) | Guides | Lean Cargo manifests, release profiles, and binary size guardrails |
| [Examples Index](examples-index.md) | Galleries | Text index of runnable examples and their headless twins |
| [File Manager PRD](prds/prd-file-manager.md) | PRDs | Dual-pane desktop file browser product requirements |
| [Framework Comparison (x64)](benchmarks/comparison.md) | Benchmarks | Bare-window startup, memory, and size comparison on Windows 11 x64 |
| [Framework Comparison (ARM64)](benchmarks/comparison-arm64.md) | Benchmarks | Bare-window startup, memory, and size comparison on Windows 11 ARM64 |
| [Framework Comparison (Linux)](benchmarks/comparison-linux.md) | Benchmarks | Bare-window startup, memory, and size comparison on Linux GTK4 (X11) |
| [Framework Comparison (macOS)](benchmarks/comparison-macos.md) | Benchmarks | Bare-window startup, memory, and size comparison on macOS Cocoa |
| [High-DPI Displays](guides/high-dpi.md) | Guides | Display scaling per backend, what apps need to do, and how to test it |
| [i18n and l10n Recipe](guides/i18n-and-l10n-recipe.md) | Guides | Formatting, pluralization, collation, and RTL layout with `native_gui::i18n` |
| [macOS (Cocoa) Backend](guides/macos-cocoa.md) | macOS | Requirements, design, shipped status, test plan, and runbook in one document |
| [MarkPad PRD](prds/prd-markdown-editor.md) | PRDs | Live Markdown word processor product requirements |
| [Paint App PRD](prds/prd-paint-app.md) | PRDs | Raster paint editor product requirements |
| [Photo Gallery PRD](prds/prd-photo-gallery.md) | PRDs | Photo browser and lighttable product requirements |
| [Quiesced Runner Profile](benchmarks/quiesced-runner-profile.md) | Benchmarks | Host quiescing procedure and variance controls for startup/memory benchmarks |
| [Release Checklist](quality/release-checklist.md) | Guides | Release verification checklist and finalization steps |
| [Resize Guidelines](guides/resize-guidelines.md) | Guides | Rules R1–R6 for responsive window resizing across backends |
| [Safety Evidence](quality/safety-evidence.md) | Testing | Miri and sanitizer evidence for the library's safety boundary (RBE-001) |
| [Screen Reader Audit](screen-reader-audit.md) | Testing | Live Orca (Linux), NVDA (Windows), and VoiceOver (macOS) transcripts |
| [Screenshot Gallery](screenshot-gallery.md) | **Galleries** | The single visual gallery: 5-lane comparison matrix (generated) |
| [Tauri Migration Cookbook](guides/tauri-migration-cookbook.md) | Guides | Migrating from Tauri webview apps to Native GUI |
| [Test Plan](quality/test-plan.md) | Testing | Test scope, suites, and conventions (the L0–L4 levels live in the testing matrix) |
| [Testing Matrix](quality/testing-matrix.md) | Testing | Canonical CI test matrix and capture workflow |
| [TUI and Web Screenshot Contract](design/tui-and-wasm-screenshot-contract.md) | Architecture | Capture contract for headless TUI and WebAssembly DOM lanes |
| [Tutorial](guides/tutorial.md) | Guides | Getting started tutorial building your first app |
| [User Stories](prds/user-stories.md) | Coordination | Product user stories and personas |
| [v1.0 Fuzzing & Robustness Audit](quality/v1-fuzzing-and-robustness-audit.md) | Testing | Input sanitization, JSON validation, image probing, and backpressure audit |
| [v1.0 Performance Benchmarks](benchmarks/v1-performance-benchmarks.md) | Benchmarks | Engine microbenchmarks and historical baseline audit |
| [v1.0 Release Readiness Audit](quality/v1-release-readiness-audit.md) | Testing | 34-widget parity scorecard, SemVer stability, and GA sign-off audit |
| [v1.0 Security & SBOM Audit](quality/v1-security-and-sbom-audit.md) | Testing | Dependency inventory, FFI quarantine, and safety boundary audit |
| [v1.0 Startup & Binary Size Audit](benchmarks/v1-startup-and-binary-size-benchmarks.md) | Benchmarks | Startup phase breakdown and stripped binary size anatomy |
| [Visual Regression Policy](quality/visual-regression.md) | Testing | Blessed-baseline screenshot comparison: thresholds, update review, exceptions |
| [Vulkan Surface Guide](guides/vulkan-surface.md) | Guides | Integrating `VulkanCanvas` with `ash` and handling capability fallbacks |
| [Widget Reference](reference/widget-reference.md) | Guides | Comprehensive API reference for shared widgets |
| [Window Persistence Recipe](guides/window-persistence-recipe.md) | Guides | Geometry restore, multi-monitor clamping, and atomic save on close |
| [WYSIWYG Builder Coverage Ledger](design/wysiwyg-coverage.md) | Architecture | Per-widget ingestion status in the visual designer |
| [WYSIWYG Editor Design](design/wysiwyg-editor-design.md) | Architecture | Visual editor detailed design specification |

---

## Source-Of-Truth Rules

1. Current API behavior is defined by `crates/*/src/`, then documented in `widget-reference.md`.
2. New widget design and parity expectations follow the closed-world `WidgetKind` process in [CONTRIBUTING.md](../CONTRIBUTING.md) and are documented in `docs/reference/widget-reference.md` (with maintainer roadmaps kept in internal planning notes).
3. CI cells, capture status, and release evidence live in `docs/quality/testing-matrix.md`.
4. **Within the docs set, all screenshots live in exactly one place**: the generated [Screenshot Gallery](screenshot-gallery.md). No other page under `docs/` embeds gallery images — link to the gallery instead. The companion book (*The Native Contract*) embeds its own authored figures from the same capture library.
5. Runnable examples and their headless twins are indexed in `examples-index.md` (generated tables, no images).
6. Product scope lives in [the core PRD](prds/prd-core.md) (`docs/prds/prd-core.md`) and feature-specific PRDs; analysis documents explain decisions but do not redefine scope.
7. Generated screenshot logs and alternate captures are evidence from a run, not normative documentation.
