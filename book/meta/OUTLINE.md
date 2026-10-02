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
| `front/00-title.md` | 1 | 0.6 | draft |
| `front/01-preface.md` | 5 | 4.3 | draft |
| `front/02-reading-paths.md` | 4 | 2.3 | draft |

## Part I — Foundations

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 1 | Why Native | `part-1-foundations/ch-01-why-native.md` | 14 | 7.4 | polished* |
| 2 | The Rust GUI Landscape | `part-1-foundations/ch-02-rust-gui-landscape.md` | 12 | 5.2 | polished* |
| 3 | Hello, Window | `part-1-foundations/ch-03-hello-window.md` | 14 | 5.8 | polished* |
| 4 | The Architecture: One Model, Four Lanes | `part-1-foundations/ch-04-architecture.md` | 14 | 6.9 | polished* |
| 5 | The Widget Model | `part-1-foundations/ch-05-widget-model.md` | 14 | 10.2 | polished* |

## Part II — Building Applications

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 6 | Anatomy of a Real App: Notepad | `part-2-building-applications/ch-06-notepad-walkthrough.md` | 16 | 11.9 | polished* |
| 7 | App Bootstrap and Typed Routing | `part-2-building-applications/ch-07-app-bootstrap-and-routing.md` | 14 | 6.7 | polished* |
| 8 | State, Lifecycle, and Layout | `part-2-building-applications/ch-08-state-lifecycle-layout.md` | 14 | 15.1 | polished* |
| 9 | Events and Input | `part-2-building-applications/ch-09-events-and-input.md` | 16 | 8.7 | polished* |
| 10 | Menus, Shortcuts, and Context Menus | `part-2-building-applications/ch-10-menus-and-shortcuts.md` | 12 | 6.8 | polished* |
| 11 | Dialogs, Pickers, and Modals | `part-2-building-applications/ch-11-dialogs-and-modals.md` | 12 | 8.2 | polished* |
| 12 | Themes, Styling, and Stock Art | `part-2-building-applications/ch-12-themes-styling-artprov.md` | 14 | 13.8 | polished* |
| 13 | Data Widgets: Lists, Trees, and Grids | `part-2-building-applications/ch-13-data-widgets.md` | 16 | 8.2 | polished* |
| 14 | Canvas, Surfaces, and Custom Painting | `part-2-building-applications/ch-14-canvas-and-painting.md` | 14 | 4.9 | polished* |
| 15 | Background Work and Async UI | `part-2-building-applications/ch-15-background-work.md` | 12 | 7.4 | polished* |
| 16 | Persistence and Settings | `part-2-building-applications/ch-16-persistence-settings.md` | 12 | 5.2 | polished* |
| 36 | Packaging, Distribution, and Shipping | `part-2-building-applications/ch-36-packaging-and-shipping.md` | 14 | 6.7 | draft |
| 37 | Accessibility | `part-2-building-applications/ch-37-accessibility.md` | 14 | 6.3 | draft |

## Part III — The Backends

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 17 | The Backend Contract | `part-3-backends/ch-17-backend-contract.md` | 16 | 9.9 | polished* |
| 18 | The Mock Backend | `part-3-backends/ch-18-mock-backend.md` | 14 | 5.2 | polished* |
| 19 | Win32: Real Controls on Windows | `part-3-backends/ch-19-win32-backend.md` | 16 | 6.9 | polished* |
| 20 | GTK4: Real Controls on Linux | `part-3-backends/ch-20-gtk-backend.md` | 16 | 6.8 | polished* |
| 21 | Cocoa: The Road to macOS | `part-3-backends/ch-21-cocoa-backend.md` | 14 | 11.2 | polished* |
| 22 | Parity, Capabilities, and the Platform Matrix | `part-3-backends/ch-22-parity-and-capabilities.md` | 14 | 5.3 | polished* |
| 23 | Porting a Widget End to End | `part-3-backends/ch-23-porting-a-widget.md` | 14 | 5.7 | polished* |
| 39 | Error Handling and the GuiError Taxonomy | `part-3-backends/ch-39-error-handling.md` | 14 | 5.8 | draft |

## Part IV — Quality and Operations

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 24 | The Test Matrix | `part-4-quality/ch-24-test-matrix.md` | 14 | 13.5 | polished* |
| 25 | Screenshots and Visual QA | `part-4-quality/ch-25-screenshots-visual-qa.md` | 12 | 5.8 | polished* |
| 26 | Performance and Benchmarks | `part-4-quality/ch-26-performance.md` | 14 | 6.2 | polished* |
| 27 | Cross-Platform Pitfalls: A Field Guide | `part-4-quality/ch-27-pitfalls-field-guide.md` | 14 | 5.4 | polished* |
| 28 | Advanced Controls: The Frontier | `part-4-quality/ch-28-advanced-controls.md` | 14 | 9.3 | polished* |
| 38 | Debugging and Diagnostics | `part-4-quality/ch-38-debugging-and-diagnostics.md` | 14 | 6.2 | draft |
| 40 | Security Considerations | `part-4-quality/ch-40-security-considerations.md` | 14 | 7.5 | polished* |

## Part V — Case Studies

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 29 | Case Study: File Manager | `part-5-case-studies/ch-29-file-manager.md` | 16 | 5.8 | polished* |
| 30 | Case Study: A Paint App | `part-5-case-studies/ch-30-paint-app.md` | 14 | 13.8 | polished* |
| 31 | Case Study: A Photo Gallery | `part-5-case-studies/ch-31-photo-gallery.md` | 14 | 4.5 | polished* |
| 32 | Case Study: The WYSIWYG Builder | `part-5-case-studies/ch-32-wysiwyg-builder.md` | 16 | 5.0 | polished* |
| 33 | Migrating from Webview Shells and Toolkits | `part-5-case-studies/ch-33-migrating-from-webviews.md` | 14 | 6.0 | polished* |

## Part VI — Contributing and the Future

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| 34 | Working in the Repository | `part-6-contributing-and-future/ch-34-working-in-the-repo.md` | 14 | 5.4 | polished* |
| 35 | The Road Ahead | `part-6-contributing-and-future/ch-35-road-ahead.md` | 12 | 5.1 | polished* |

## Appendices

| # | Appendix | File | Target pp | Current pp | Status |
|---|---|---|---|---|---|
| A | Widget Quick Reference | `appendices/ap-a-widget-quick-reference.md` | 8 | 4.1 | polished* |
| B | The UiEvent Catalog | `appendices/ap-b-event-catalog.md` | 6 | 6.0 | polished* |
| C | Feature, Platform, and Capability Matrix | `appendices/ap-c-feature-platform-matrix.md` | 6 | 2.1 | polished* |
| D | Glossary | `appendices/ap-d-glossary.md` | 6 | 1.9 | polished* |
| E | Further Reading and Source Map | `appendices/ap-e-further-reading.md` | 5 | 1.8 | polished* |
| F | How This Book Is Maintained | `appendices/ap-f-book-maintenance.md` | 4 | 2.7 | polished* |

Measured 2026-09-25 (after the Pass 72 button-icon sync — the `Ui::set_icon`
contract in Chapters 5/6/12 and Appendix A (`B-586`) — and the Pass 70
maintenance sync — the ch-12 plural-family
wording for the Polish/East-Slavic split (`B-560`), the ch-08 imperative-size and
Win32 DPI-awareness updates (`B-552`/`B-559`), and the ch-13 column/keyed-row
documentation (`B-528`/`B-396`); earlier the Pass 69 doctoral defense applied
remediations — the Re-Entrancy Isolation Theorem in Chapter 4, the Backpressure
Taxonomy in Chapter 15, and the formal Contract Invariants and Operational
Semantics in Chapter 17; earlier the Pass 68 FS-313 background-transfer sync in
Chapter 29 and the Pass 67 FS-312 keyboard-contract sync):
36 chapters + 6 appendices + front matter + part intros = 51 content files,
84,750 words ≈ **284.1 pages** (`python scripts/check_book.py --pages` is
authoritative). The section totals and the touched chapter rows are resynced to
this measurement.
Per-chapter figures above are per-file estimates; the section totals below are
measured. The remaining distance to the 523-page outline is worked in `book-update`
maintenance cycles (B-377); the per-chapter gap is the Target-vs-Current column
above.

| Section | Target pp | Current pp (measured) |
|---|---|---|
| Front matter | 10 | 7.7 |
| Part I | 68 | 36.5 |
| Part II | 138 | 97.4 |
| Part III | 104 | 56.2 |
| Part IV | 68 | 48.5 |
| Part V | 74 | 38.5 |
| Part VI | 26 | 11.3 |
| Appendices | 35 | 18.8 |
| **Total** | **523** | **315.0** |

Part rows include their part-intro pages. Section figures are directory sums
(measured with `--pages`); per-chapter figures above are per-file estimates.

> The total carries an intentional overhang above 500 pages so that polish (which
> tightens prose) and maintenance (which adds new capabilities) both have room.

**Review record (2026-09-14).** A PhD-style board examination of this manuscript and
its applied remediations live in `meta/defense-examination-2026-09-14.md` and
`meta/defense-remediation-2026-09-14.md`. Finding BD-01's expansion program is
tracked as `B-377`; the sample-verification harness spike as `B-378`; the board's
follow-up audit as `B-379`; the book checker (`scripts/check_book.py`) is wired into
CI hygiene and contributor flows.

## Adding a chapter

1. Add the file under the matching part directory with a `ch-NN-slug.md` name.
2. Add it to this table and to `book/SUMMARY.md`.
3. Add its source mapping in `meta/SOURCES.md`.
4. Record the revision in `meta/polish-log.md` (maintenance entry).
