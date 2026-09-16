# Documentation Map

This directory is organized by how a contributor uses the project. The files below are the maintained entry points and source-of-truth boundaries.

## Start Here

- [Tutorial](tutorial.md) - build a first native application and learn the shared `Ui` API.
- [Cookbook](cookbook.md) - task recipes with copy-paste code: bootstrap, typed event routing, dialogs, persistence, background work, menus, theming, and accessibility/focus.
- [Example Application Gallery](example-gallery.md) - runnable app, API, and widget examples with per-platform screenshots.
- [Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md) - 5-platform visual comparison matrix across Windows, macOS, Linux, Android, and iOS.
- [Widget Reference](widget-reference.md) - shared widget creation, configuration, and event behavior.
- [Test Plan](test-plan.md) - test levels, regression expectations, and platform smoke checks.
- [Advanced Controls Test Plan](advanced-controls-test-plan.md) - capability, security, accessibility, performance, and execution gates for the advanced-control roadmap.
- [Testing Matrix](testing-matrix.md) - canonical CI/platform matrix and screenshot status.
- [Benchmark Results](benchmark-results.md) - measured performance evidence (Criterion suite, memory, binary size) and budget verdicts.
- [Framework Comparison](benchmarks/comparison.md) - same-protocol release numbers for native-gui-rs vs egui, iced, and Tauri bare windows; regenerate with `scripts/benchmarks/run_comparison.ps1`.
- [Release Checklist](release-checklist.md) - release validation and finalization steps.

## Design And API Sources

- [Widget Expansion Roadmap](widget-expansion-roadmap.md) - doc-first designs for new shared widgets and backend parity.
- [ADR: WidgetSpec Typing](adr-widgetspec-typing.md) - decision record on the flat spec vs. per-kind typed specs (DEFENSE-006), with the guard single-sourcing follow-ups B-380/B-381.
- [Mobile Platform Five-Year Plan](mobile-platform-five-year-plan.md) - host-driven Android/iOS lifecycle, semantic profiles, package boundaries, and mobile release gates.
- [Drawing API for wxWidgets Migration](spikes/architecture-drawing-api-wxwidgets-migration-spike.md) - Canvas lifecycle audit, API options, migration contract, and renderer conformance strategy.
- [App-Authoring DX Research](spikes/app-authoring-dx-research.md) - developer-experience audit, friction inventory, option families, the staged DX-002 through DX-009 plan, and prototype evidence for high-level app authoring.
- [MCP Development Acceleration](spikes/mcp-development-acceleration.md) - MCP integration tiers, tool inventory, safety model, the staged MCP-001 through MCP-005 plan, and stdio protocol prototype evidence.
- [WYSIWYG Editor Design](wysiwyg-editor-design.md) - editor architecture, document model, interaction, and preview design.
- [macOS Requirements](macos-requirements.md) - Cocoa backend requirements and acceptance scope.
- [macOS Detailed Design](macos-detailed-design.md) - Cocoa backend architecture and implementation plan.
- [macOS Test Plan](macos-test-plan.md) - platform-specific Cocoa validation.
- [macOS Contributor Runbook](macos-contributor-runbook.md) - macOS host setup, cross-target checks, native smoke order, screenshot evidence, and backlog closure rules.
- [File Manager PRD](prd-file-manager.md) - file-manager product scope and acceptance criteria.
- [Photo Gallery PRD](prd-photo-gallery.md) - photo-gallery user stories, UX design, architecture, and delivery plan.
- [Paint App PRD](prd-paint-app.md) - paint application user stories, tool/UX specification, engine architecture, and delivery plan.

## Product And Planning

- [Product Improvements Roadmap](product-improvements-roadmap.md) - milestone sequencing and PRD story mapping.
- [wxWidgets Sample Audit](wxwidgets-sample-audit.md) - complete upstream sample-family comparison, current coverage, API prerequisites, and recommended example additions.
- [Qt Sample Audit](qt-sample-audit.md) - Qt widget/application example comparison, coverage mapping, and the newly filed example gaps.
- [GTK Sample Audit](gtk-sample-audit.md) - gtk4-demo, gtk-rs, and GNOME application comparison using the same disposition method.
- [Five-Year Concurrent Execution Plan](five-year-concurrent-execution-plan.md) - quarterly horizons, agent workstreams, file ownership, capacity gates, and sprint packaging across desktop, Canvas, advanced controls, and mobile.
- [Advanced Controls Five-Year Plan](advanced-controls-five-year-plan.md) - 2026-2031 strategy for PropertyGrid, StyledText, and WebView equivalents.
- [WYSIWYG Builder Five-Year Plan](wysiwyg-builder-five-year-plan.md) - 2026-2031 improvement strategy for the visual designer: feature-ingestion pipeline, UI/UX quality program, code export/templates/components, quarterly gates, and capacity model.
- [WYSIWYG Builder Coverage Ledger](wysiwyg-coverage.md) - generated per-widget-kind ingestion status (palette, scene, inspector, preview, design JSON) with drift tests; regenerate with `cargo run --example mock_wysiwyg_editor -- --coverage`.
- [User Stories](user-stories.md) - personas, stories, and acceptance criteria.
- [Backlog](backlog.md) - the active development coordination log.

## Reviews And Historical Context

These documents explain why decisions were made. They are useful context, but they do not override the current API, roadmap, or test-plan sources above.

- [Project Timeline](project-timeline.md) - chronological visualization of all delivered work (2026-02-28 to 2026-09-14) with commit and backlog-completion statistics.
- [PRD Critical Analysis](prd-critical-analysis.md) - defense review and applied remediation record.
- [Notepad and Calculator Defense Analysis](notepad-calculator-defense-analysis.md) - app-example review and remediation history.
- [PhD Defense Review Board Remediation](phd-defense-review-board-remediation.md) - comprehensive system dissertation evaluation, findings, and remediation plan.

## Launch And Communications

- [Launch Blog Post](launch-blog-post.md) - public project story and visual launch article.
- [Marketing Launch Kit](marketing-launch-kit.md) - positioning, channel copy, and sponsor outreach.
- [Brand Guidelines](brand-guidelines.md) - identity, voice, color, and visual rules.
- [Business Plan Deck](business-plan-deck.md) - business model and sponsored-milestone context.

## Visual Assets

- `screenshots/windows/` - generated per-widget and per-application native Win32 screenshots. The capture script intentionally writes a root-level compatibility mirror plus the canonical `widgets/` and `apps/` subdirectories; keep those copies synchronized when refreshing captures.
- `screenshots/linux/` (and `screenshots/widgets/`) - generated per-widget GTK captures and capture logs. The canonical image is the unsuffixed `.png` when present; `_000.png` files are retained alternate captures.
- `screenshots/macos/` - generated macOS Cocoa captures.
- `screenshots/android/` - planned Android View host captures.
- `screenshots/ios/` - planned iOS UIKit scene host captures.
- `screenshots/manifest.json` - comprehensive cross-platform screenshot metadata manifest.
- `screenshots/blog/` - authored, cropped, overlaid launch-blog cards. These are not generated by the widget capture script.
- `screenshots/brand/` - logo and mark assets used by project communications.
- [Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md) - unified visual comparison matrix across all 5 target operating systems.
- [Widget Screenshot Gallery](widget-screenshot-gallery.md) - compact visual index; the testing matrix is the canonical status source.

## Source-Of-Truth Rules

1. Current API behavior is defined by `src/`, then documented in `widget-reference.md`.
2. New widget design and parity expectations begin in `widget-expansion-roadmap.md`.
3. Platform coverage and screenshot status live in `testing-matrix.md`.
4. Mobile lifecycle, semantic profiles, and Android/iOS platform scope live in `mobile-platform-five-year-plan.md`; the desktop matrix does not imply mobile support.
5. Runnable examples and their headless twins are indexed in `example-gallery.md`.
6. Product scope lives in `prd.md` and the feature-specific PRDs; analysis documents explain decisions but do not redefine scope.
7. Generated screenshot logs and alternate captures are evidence from a run, not normative documentation.

When two documents disagree, update the narrower derived page to match the applicable source of truth and record a follow-up in `backlog.md` when the disagreement affects implementation or release criteria.
