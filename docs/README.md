# Documentation Map

Welcome to the canonical `native-gui` 1.0 documentation hub. This directory contains architectural specifications, API contracts, a single visual screenshot gallery, testing matrices, product plans, and contributor runbooks across Windows (Win32), Linux (GTK4), and macOS (Cocoa), alongside the headless `Mock` backend for CI. Cocoa uses modern `objc2` with native `MetalCanvas` surfaces and live Apple Silicon evidence, while Win32 and GTK4 provide native `VulkanCanvas` surfaces. CAP-026's shared degradation contract is implemented across backends. Use the generated [gallery](screenshot-gallery.md) for current capture counts and the [testing matrix](quality/testing-matrix.md) and [claim ledger](quality/claim-evidence-ledger.md) for support boundaries.

Related material is grouped into subfolders: `guides/` (tutorial, cookbook, backend guide), `reference/` (architecture invariants, the widget reference), `quality/` (test plan, testing matrix, visual regression, release checklist, safety evidence, the claim-to-evidence ledger), `roadmaps/` (product, advanced-controls, WYSIWYG, concurrent-execution, widget-expansion, and go-live plans), `platforms/` (macOS architecture and runbook), `design/` (Canvas and WYSIWYG design), `prds/` (product requirements and user stories), `audits/` (framework audits and industry comparisons), `decisions/` (decision records), `archive/` (historical backlog archive and completed implementation plans), `screenshots/` (capture assets), `spikes/` (research and RFCs), `benchmarks/`, and `defense/` (technical reviews and historical defense archive).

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
  from the [active backlog](backlog.md); the [archive](backlog-archive.md)
  is historical evidence, not an active queue.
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
- [Agent verification contract](guides/agent-verification-contract.md) — Rules every coding agent follows before marking work done: the owning test target, no weakened expectations, visual evidence at actual size, accurate per-platform status, book PDF checks, and the done-report template (B-1445).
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
- [Architecture Invariants](reference/architecture.md) — One-screen digest of the FFI memory-boundary/ownership and coordinate-space invariants, cross-linked to Book Chapters 8, 17, 19, and 20 (BOOK-012 / B-512).
- [Widget Expansion Roadmap](roadmaps/widget-expansion-roadmap.md) — Canonical doc-first design specifications for shared widgets, new `WidgetKind` variants, and cross-backend parity gates.
- [Canvas API RFC](design/canvas-api-rfc.md) — Retained 2D drawing API design decisions (DRAW-002 / B-120) for vector and raster surfaces.
- [DataGrid Model Storage Tiers](design/datagrid-model-tiers.md) — Design record for lazy and file-backed `DataGridModel` tiers, eviction, the `!Send` threading contract, and per-backend feasibility (B-875). Design only — no performance claim.
- [Continuous Input Tensor RFC](spikes/input-tensor-algebra-rfc.md) — Draft (EVENT-008 / B-517) critiquing the lossy `PointerMove` projection of touch/stylus input and specifying an `InputFrame` tensor algebra; feeds CAP-019 (B-172). **Draft — not implemented.**
- [WYSIWYG Editor Design](design/wysiwyg-editor-design.md) — Architecture, document model, canvas hit-testing, and property inspector design for the native visual designer.
- [WYSIWYG Builder Coverage Ledger](design/wysiwyg-coverage.md) — Automated per-widget-kind ingestion status (palette, scene, inspector, preview, design JSON); regenerate with `cargo run --example mock_wysiwyg_editor -- --coverage`.
- [WYSIWYG Builder Five-Year Plan](roadmaps/wysiwyg-builder-five-year-plan.md) — 2026-2031 strategy for the visual designer: feature-ingestion pipeline, UI/UX quality program, templates, and capacity model.
- [Lean Integration Release Plan](roadmaps/lean-integration-release-plan.md) — Pre-publish plan to keep embedding apps small in one repository: multi-crate workspace (facade + core + per-backend crates, unpublished apps/tools), measured size profiles, taffy trim, widget-family and module features, embedding guide, and CI size/package/dependency guardrails (B-823–B-827, B-829–B-831).
- [Five-Year Concurrent Execution Plan](roadmaps/five-year-concurrent-execution-plan.md) — Multi-agent workstreams, quarterly horizons, file ownership boundaries, and capacity gates across desktop, Canvas, and advanced controls.
- [Advanced Controls Five-Year Plan](roadmaps/advanced-controls-five-year-plan.md) — 2026-2031 strategy for complex native controls (PropertyGrid, StyledText, RichText, and WebView wrappers).
- [Go-Live Package](roadmaps/go-live/README.md) — Consolidated single-repo launch plan, risk register, legal review package, release announcement, and five-year outlook for making `github.com/chrisliebert/native-gui-rs` public and publishing `1.0.0` to crates.io.
- [Advanced Controls Architecture RFC](spikes/advanced-control-architecture-rfc.md) — RFC detailing control lifecycle and cross-platform contracts for advanced widgets (ADV-002).
- [Drawing API for wxWidgets Migration](spikes/architecture-drawing-api-wxwidgets-migration-spike.md) — Canvas lifecycle audit, API options, migration contracts, and renderer conformance strategy.
- [App-Authoring DX Research](spikes/app-authoring-dx-research.md) — Developer experience audit, ergonomics inventory, and staged DX-002–DX-009 high-level authoring plan.
- [MCP Development Acceleration](spikes/mcp-development-acceleration.md) — Model Context Protocol integration tiers, tool inventory, security model, and stdio protocol acceleration.
- [Fluent Catalog Evaluation](spikes/defense-009-fluent-evaluation.md) — DEFENSE-009 Phase 2 evaluation comparing Fluent localization catalogs against the dependency-free Rust catalog.
- Design decision records and normative contracts (the `CAP-*`, `COCOA-*`, `DRAW-*`, `ST-*` and similar records the guides cite) live in [the-native-contract](https://github.com/chrisliebert/the-native-contract/tree/main/native-gui-docs/decisions), under `native-gui-docs/decisions/`.
- [Win32 Modular Refactor Plan](spikes/win32-modular-refactor-plan.md) — Module boundaries, extraction sequence, and the 14,000-line execution trigger for the Win32 lane (B-415; planned, not executed).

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

## 📜 Technical Reviews & Project History

- Technical review records, the defense archive and older planning notes moved to [the-native-contract](https://github.com/chrisliebert/the-native-contract/tree/main/native-gui-docs), under `native-gui-docs/` on 2026-11-30.
- [Project Timeline](roadmaps/project-timeline.md) — Chronological visualization of delivered milestones, commit velocity, and backlog completion statistics.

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
| [Advanced Controls Architecture RFC](spikes/advanced-control-architecture-rfc.md) | Spikes / RFC | Contract specification for PropertyGrid, StyledText, and WebView |
| [Advanced Controls Five-Year Plan](roadmaps/advanced-controls-five-year-plan.md) | Strategy | 2026-2031 strategy for complex native controls |
| [Advanced Controls Test Plan](quality/advanced-controls-test-plan.md) | Testing | Validation and safety gates for advanced controls |
| [App-Authoring DX Research](spikes/app-authoring-dx-research.md) | Spikes / RFC | Developer experience audit and high-level authoring roadmap |
| [Architecture Invariants](reference/architecture.md) | Architecture | Digest of the FFI ownership and coordinate-space invariants |
| [Backend Development Guide](guides/backend-development.md) | Guides | Step-by-step guide for implementing platform backends |
| [Backlog](backlog.md) | Coordination | Central engineering coordination log |
| [Benchmark Results](benchmarks/benchmark-results.md) | Benchmarks | Measured performance, memory RSS, and binary size evidence |
| [Competitive Benchmark War Map](benchmarks/competitive-benchmark-war-map-2026-10.md) | Benchmarks | Competitive benchmark-credibility research and prioritized benchmark-program improvements |
| [Canvas API RFC](design/canvas-api-rfc.md) | Architecture | Retained 2D drawing API contract specification |
| [Continuous Input Tensor RFC](spikes/input-tensor-algebra-rfc.md) | Spikes / RFC | Draft `InputFrame` tensor algebra for touch/stylus input (B-517, feeds B-172) |
| [Cookbook](guides/cookbook.md) | Guides | Copy-pasteable recipes for common desktop UI patterns |
| [Core Platform PRD](prds/prd-core.md) | PRDs | Core Native GUI v1.0 product requirements and milestones |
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
| [macOS (Cocoa) Backend](platforms/macos.md) | macOS | Requirements, design, shipped status, test plan, and runbook in one document |
| [MCP Development Acceleration](spikes/mcp-development-acceleration.md) | Spikes / RFC | Model Context Protocol integration and developer acceleration |
| [Win32 Modular Refactor Plan](spikes/win32-modular-refactor-plan.md) | Spikes / RFC | Win32 lane module boundaries and the 14k-line execution trigger |
| [Paint App PRD](prds/prd-paint-app.md) | PRDs | Raster paint editor product requirements |
| [MarkPad PRD](prds/prd-markdown-editor.md) | PRDs | Live Markdown word processor product requirements |
| [Photo Gallery PRD](prds/prd-photo-gallery.md) | PRDs | Photo browser and lighttable product requirements |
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
6. Product scope lives in [the core PRD](prds/prd-core.md) (`docs/prds/prd-core.md`) and feature-specific PRDs; analysis documents explain decisions but do not redefine scope.
7. Generated screenshot logs and alternate captures are evidence from a run, not normative documentation.

When two documents disagree, update the narrower derived page to match the applicable source of truth and record a follow-up in `backlog.md` when the disagreement affects implementation or release criteria.
