# Outline and Progress

**Target:** ≈ 500 pages. **Page metric:** 1 page ≈ 300 words of Markdown (prose plus
code) — measured per file with a word count, rounded to the nearest tenth of a page.
**Status values:** `planned` → `draft` → `polished` (after the 20-pass cadence) →
`current` (in sync with the tracked library version). `polished*` marks chapters
whose cadence is complete at first-draft depth: the Current-vs-Target gap is worked
down in maintenance cycles, one `book-update` pass at a time.

Update this table whenever a chapter is added, renamed, or gains significant text.
`Last synced` in `book/README.md` records the library version the book tracks.

## Front matter

| File | Target pp | Current pp | Status |
|---|---|---|---|
| `front/00-title.md` | 1 | 0.8 | draft |
| `front/01-preface.md` | 5 | 5.4 | draft |
| `front/02-reading-paths.md` | 4 | 2.9 | draft |

## Part I — Foundations

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 1 | Why Native | `part-1-foundations/ch-01-why-native.md` | 14 | 9.1 | polished* |
| 2 | The Rust GUI Landscape | `part-1-foundations/ch-02-rust-gui-landscape.md` | 12 | 6.6 | polished* |
| 3 | Hello, Window | `part-1-foundations/ch-03-hello-window.md` | 14 | 7.6 | polished* |
| 4 | The Architecture: One Model, Four Desktop Lanes | `part-1-foundations/ch-04-architecture.md` | 14 | 10.8 | polished* |
| 5 | The Widget Model | `part-1-foundations/ch-05-widget-model.md` | 14 | 13.2 | polished* |

## Part II — Building Applications

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 6 | Anatomy of a Real App: Notepad | `part-2-building-applications/ch-06-notepad-walkthrough.md` | 16 | 14.4 | polished* |
| 7 | App Bootstrap and Typed Routing | `part-2-building-applications/ch-07-app-bootstrap-and-routing.md` | 14 | 7.9 | polished* |
| 8 | State, Lifecycle, and Layout | `part-2-building-applications/ch-08-state-lifecycle-layout.md` | 14 | 20.1 | polished* |
| 9 | Events and Input | `part-2-building-applications/ch-09-events-and-input.md` | 16 | 11.7 | polished* |
| 10 | Menus, Shortcuts, and Context Menus | `part-2-building-applications/ch-10-menus-and-shortcuts.md` | 12 | 8.8 | polished* |
| 11 | Dialogs, Pickers, and Modals | `part-2-building-applications/ch-11-dialogs-and-modals.md` | 12 | 10.6 | polished* |
| 12 | Themes, Styling, and Stock Art | `part-2-building-applications/ch-12-themes-styling-artprov.md` | 14 | 16.7 | polished* |
| 13 | Data Widgets: Lists, Trees, and Grids | `part-2-building-applications/ch-13-data-widgets.md` | 16 | 12.0 | polished* |
| 14 | Canvas, Surfaces, and Custom Painting | `part-2-building-applications/ch-14-canvas-and-painting.md` | 14 | 8.0 | polished* |
| 15 | Background Work and Async UI | `part-2-building-applications/ch-15-background-work.md` | 12 | 9.8 | polished* |
| 16 | Persistence and Settings | `part-2-building-applications/ch-16-persistence-settings.md` | 12 | 8.7 | polished* |
| 36 | Packaging, Distribution, and Shipping | `part-2-building-applications/ch-36-packaging-and-shipping.md` | 14 | 9.6 | draft |
| 37 | Accessibility | `part-2-building-applications/ch-37-accessibility.md` | 14 | 10.8 | draft |

## Part III — The Backends

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 17 | The Backend Contract | `part-3-backends/ch-17-backend-contract.md` | 16 | 14.9 | polished* |
| 18 | The Mock Backend | `part-3-backends/ch-18-mock-backend.md` | 14 | 8.5 | polished* |
| 19 | Win32: Real Controls on Windows | `part-3-backends/ch-19-win32-backend.md` | 16 | 11.2 | polished* |
| 20 | GTK4: Real Controls on Linux | `part-3-backends/ch-20-gtk-backend.md` | 16 | 13.8 | current |
| 21 | Cocoa: Real Controls on macOS | `part-3-backends/ch-21-cocoa-backend.md` | 14 | 21.2 | polished* |
| 22 | Parity, Capabilities, and the Platform Matrix | `part-3-backends/ch-22-parity-and-capabilities.md` | 14 | 8.9 | polished* |
| 23 | Porting a Widget End to End | `part-3-backends/ch-23-porting-a-widget.md` | 14 | 8.4 | polished* |
| 39 | Error Handling and the GuiError Taxonomy | `part-3-backends/ch-39-error-handling.md` | 14 | 6.4 | draft |
| 41 | Beyond the Desktop: WebAssembly and the Terminal | `part-3-backends/ch-41-wasm-and-tui.md` | 12 | 13.4 | draft |

## Part IV — Quality and Operations

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 24 | The Test Matrix | `part-4-quality/ch-24-test-matrix.md` | 14 | 17.8 | polished* |
| 25 | Screenshots and Visual QA | `part-4-quality/ch-25-screenshots-visual-qa.md` | 12 | 15.9 | current |
| 26 | Performance and Benchmarks | `part-4-quality/ch-26-performance.md` | 14 | 12.6 | polished* |
| 27 | Cross-Platform Pitfalls: A Field Guide | `part-4-quality/ch-27-pitfalls-field-guide.md` | 14 | 6.9 | polished* |
| 28 | Advanced Controls: The Frontier | `part-4-quality/ch-28-advanced-controls.md` | 14 | 11.1 | polished* |
| 38 | Debugging and Diagnostics | `part-4-quality/ch-38-debugging-and-diagnostics.md` | 14 | 7.4 | draft |
| 40 | Security Considerations | `part-4-quality/ch-40-security-considerations.md` | 14 | 13.2 | polished* |

## Part V — Case Studies

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 29 | Case Study: File Manager | `part-5-case-studies/ch-29-file-manager.md` | 16 | 9.6 | polished* |
| 30 | Case Study: A Paint App | `part-5-case-studies/ch-30-paint-app.md` | 14 | 12.4 | polished* |
| 31 | Case Study: A Photo Gallery | `part-5-case-studies/ch-31-photo-gallery.md` | 14 | 6.1 | polished* |
| 32 | Case Study: The WYSIWYG Builder | `part-5-case-studies/ch-32-wysiwyg-builder.md` | 16 | 10.7 | polished* |
| 33 | Migrating from Webview Shells and Toolkits | `part-5-case-studies/ch-33-migrating-from-webviews.md` | 14 | 6.7 | polished* |

## Part VI — Contributing and the Future

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 34 | Working in the Repository | `part-6-contributing-and-future/ch-34-working-in-the-repo.md` | 14 | 9.7 | current |
| 35 | The Road Ahead | `part-6-contributing-and-future/ch-35-road-ahead.md` | 12 | 9.3 | current |

## Appendices

| # | Appendix | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| A | Widget Quick Reference | `appendices/ap-a-widget-quick-reference.md` | 8 | 5.6 | polished* |
| B | The UiEvent Catalog | `appendices/ap-b-event-catalog.md` | 6 | 12.2 | polished* |
| C | Feature, Platform, and Capability Matrix | `appendices/ap-c-feature-platform-matrix.md` | 6 | 5.6 | polished* |
| D | Glossary | `appendices/ap-d-glossary.md` | 6 | 3.9 | polished* |
| E | Further Reading and Source Map | `appendices/ap-e-further-reading.md` | 5 | 2.2 | polished* |
| F | How This Book Is Maintained | `appendices/ap-f-book-maintenance.md` | 4 | 3.3 | polished* |
| G | Complete Screenshot Atlas | `appendices/ap-g-screenshot-atlas.md` |
| Appendix H | Try it Solutions | `appendices/ap-h-try-it-solutions.md` | 30 | 4.9 | current |

Re-measured 2026-11-09 after Linux GTK multi-select, File Manager, and SQLite explorer captures, full 76-capture TUI lane refresh, OAF LOV multiselect architecture, and Figure G.83 synchronization (Chapters 19, 25, 41, Appendix G): 61 content files, 159,864 words ≈ **532.9 pages**. Re-measured 2026-11-09 after Win32 dark theme scrollbar trough fixes, combo box item updates, TUI discrete viewport clamping, and SQLite ER diagram canvas capture synchronization (Chapters 19, 25, 41, Appendix G): 61 content files, 159,832 words ≈ **532.8 pages**. Re-measured 2026-10-24 after the photo-gallery resize update and event-catalog addition (Chapter 31, Appendix B): 57 content files, 151,608 words ≈ **505.4 pages**. The 2026-10-23 measurement after security audit and skills catalog synchronization (Chapters 34 and 40, Appendix F) was 151,437 words ≈ 504.8 pages; before that, the five-lane screenshot atlas update was 151,387 words ≈ 504.6 pages. Before adding the action-state captures, the same-day measurement was 148,016 words ≈493.4 pages. The previous 2026-10-18 measurement was 135,043 words ≈450.1 pages after four comprehensive graphics and book-polish passes. Earlier measurements follow. Measured 2026-10-04 after the workspace-split path migration (B-860, from B-829); the previous measurement (2026-10-03) followed CAP-026 shared API and Mock contract (B-719), GTK dynamic accessibility (B-720), Linux capture profile isolation (B-731),
platform-specific contributor setup guidance,
GTK Calendar documentation (B-722/B-725), GTK worker-task wake behavior (B-686),
Cocoa unsafe-site checker documentation (B-687), the CAP-026 implementation-status reconciliation,
proposed Native GUI Assurance service-model,
founder operating-plan, and donation-guidance updates,
the visual widget-reference polish and Cocoa evidence
refresh (B-695), the Cocoa and test-matrix synchronization (B-665),
WYSIWYG and accessibility synchronization (B-671), ten-pass documentation
polish (B-673), and the Road Ahead / Platform Matrix synchronization with Cocoa
convergence, B-666 wake hooks, dynamic tab height, CAP-026 GPU contract (B-678),
and Linux GTK gallery re-triage (B-667/B-696/B-732) plus sizing/contrast
closeout corrections (B-734/B-735), Wave 15 tested app foundations,
designer export/adaptive shell and GTK native chrome measurement (B-713/B-746),
Wave 16 CSV parser/export cleanup/keypad/slider/split remediation,
and the planned competitive task benchmark epic with required Tauri and
large-grid proof-point scope
(B-769/B-779/B-782; B-770-B-778, B-780/B-781, B-783-B-785):
41 chapters + 6 appendices + front matter + part intros = 56 content files,
134,763 words ≈ **449.2 pages**; the 2026-10-18 measurement was
**135,043 words ≈ 450.1 pages** (`python scripts/check_book.py --pages` is authoritative; that measurement followed four comprehensive graphics & book polish passes: Pass 1 five-platform visual parity across 29 comparison tables and backend platform cards; Pass 2 Mermaid architectural diagram additions and ASCII conversions across Chapters 8, 10, 12, 28, 30, 31, 41; Pass 3 quantitative SVG charts and full-resolution image inspection link wrappers; Pass 4 publication-grade theme-responsive CSS in theme/custom.css for light/dark modes, tables, SVGs, Mermaid diagrams, and high-DPI cards); the preceding 2026-10-18 measurement was 133,863 words / 446.2 pages; the preceding 2026-10-18 measurement was 130,896 words / 436.3 pages after the PhD defense remediation across Chapters 12, 17, 23, 29, 30, 31, 40 and Appendices A/B/C (B-1258, B-1266, B-1267, B-1268, B-1269); the preceding 2026-10-18 measurement was 129,501 words / 431.7 pages after the B-1229 widget-family projection formalization (Chapter 4, Appendix C); the preceding 2026-10-18 measurement was 128,638 words / 428.8 pages after the B-1228 Web/TUI capture-evidence resync (Chapter 41, Preface, Appendix C); the measurement before that was 128,177 words / 427.3 pages after the HOST-001 host-service seam sync (Chapters 15, 17, 41, Appendix C), B-1023 widget-family feature gating (Chapters 5, 36, Appendix A), B-1185 web DOM mappings and tray placeholder stack (Chapters 22, 41, Appendix C), and backend method inventory update (Chapter 17); the preceding 2026-10-18 measurement was 127,441 words / 424.8 pages after initial Chapter 41 addition; earlier 2026-10-15 measurement was 122,744 words / 409.1 pages after comprehensive book audit and eradication of outdated screenshots, variant counts, and platform claims across Chapters 3, 5, 9, 11, 13, 17, 18, 21, 23, 24, 27, 35, 37 and Appendices A and C, including the full three-platform Visual Atlas in Appendix A; architectural visualization enrichment across 17 chapters and the three-platform screenshot synchronization across Chapters 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 22, 25, 28, 29, 30, 31, 32; the 2026-10-14 `MetalCanvas` sync (B-1155) and input-hardening entries (B-1159, B-1160); the 2026-10-07 EVENT-009 normalized pointer
contract sync in Chapters 8/9/14/17 and Appendix B (B-1019), following the
SAFETY-checker scope resync in Chapters 19/21, the toolbar accessible-name and
tray-icon API sync in Chapters 5/37 and Appendices A/B, and the Cocoa
AppKit-exception discipline, shared-layout precedence, and generic file-drop
refusal sections in Chapter 21 (B-1017/B-1035/B-1036), the foundation/inventory
sync in Chapters 17/18 and Appendix B (B-1058), and the visualization and CSV
menu additions (B-1044/B-1056), and declarative Window length-size forwarding
in Chapter 8 (B-1059), native single-line grid cells in Chapter 21 (B-1052),
and Mock RGBA resources and motion in Chapters 17/18 and Appendix B
(B-1048/B-1050)) and package-aware MCP dispatch in Chapter 34 (B-1065).
Fixture-only task benchmark admission was clarified in Chapter 26 (B-1067).
The shared Rust W1 form computation and independent checkpoint acceptance
were added there in B-1069; native adapters remain separate work.
Owned layout planning (2026-10-08, B-1076/B-1080) adds M20's replacement
and migration gates to Chapters 8/35 for the owned layout engine. Re-measured: Chapter 8 5,060 words / 16.9 pages; Chapter 35
2,397 words / 8.0 pages; book 122,744 words / 409.1 pages.
Per-chapter rows
and section totals below match this measurement.
Per-chapter figures above are per-file estimates; the section totals below are
measured. The remaining distance to the 523-page outline is worked in `book-update`
maintenance cycles (B-377); the per-chapter gap is the Target-vs-Current column
above.

CSV Workbench menu maintenance (2026-10-07, B-1056): Chapter 13 documents
File/Edit/View commands, native file-chooser activation, guarded Close, and
Mock menu/button equivalence. Re-measured Chapter 13: 2,987 words / 10.0 pages.

Data-visualization maintenance (2026-10-07, B-1044): Chapters 24/26 share
five evidence-grounded charts with the docs. Their page estimates and the
Part IV and book totals were re-measured after the additions.

| Section | Target pp | Current pp (measured) |
|---|---|---|
| Front matter | 10 | 9.1 |
| Part I | 68 | 48.3 |
| Part II | 138 | 150.3 |
| Part III | 104 | 108.6 |
| Part IV | 68 | 86.0 |
| Part V | 74 | 46.6 |
| Part VI | 26 | 19.8 |
| Appendices | 35 | 93.5 |
| **Total** | **523** | **562.5** |

Part rows include their part-intro pages. Section figures are directory sums
(measured with `--pages`); per-chapter figures above are per-file estimates. The
total also counts 0.3 pp of Markdown under `book/media/`. Re-measured 2026-11-12
after merging main (About the Author preface): 168,761 words / 562.5 pages.

> The total carries an intentional overhang above 500 pages so that polish (which
> tightens prose) and maintenance (which adds new capabilities) both have room.

**Review record (2026-09-14).** The manuscript's structural review is tracked in the
backlog: the expansion program as `B-377`, the sample-verification harness spike as
`B-378`, and the follow-up audit as `B-379`. The book checker
(`scripts/check_book.py`) is wired into CI hygiene and contributor flows.

## Adding a chapter

1. Add the file under the matching part directory with a `ch-NN-slug.md` name.
2. Add it to this table and to `book/SUMMARY.md`.
3. Add its source mapping in `meta/SOURCES.md`.
4. Record the revision in `meta/polish-log.md` (maintenance entry).

## 2026-11-01 sale polish appendices

- `appendices/ap-h-try-it-solutions.md` — worked Try it answers (Chris review)
- `appendices/ap-i-cheat-sheet.md` — printable quick reference
- `appendices/ap-j-index.md` — generated index (`scripts/generate_book_index.py`)
