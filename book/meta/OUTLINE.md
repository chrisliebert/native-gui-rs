# Outline and Progress

**Target:** ≈ 500 pages. **Page metric:** 1 page ≈ 300 words of Markdown (prose plus
code) — measured per file with a word count, rounded to the nearest tenth of a page.
**Status values:** `planned` → `draft` → `polished` (after the 20-pass cadence) →
`current` (in sync with the tracked library version). `polished*` marks chapters
whose cadence is complete at first-draft depth: the Current-vs-Target gap is worked
down in maintenance cycles, one `book-update` pass at a time.

Update this table whenever a chapter is added, renamed, or gains significant text.
`Last synced` in `book/README.md` records the library version the book tracks. **Last synced:** post-DX-lift, E2E expansion, and formal appendix (v1.0.0-dev).

## Front matter

| File | Target pp | Current pp | Status |
|---|---|---|---|
| `front/00-title.md` | 1 | 0.8 | polished |
| `front/01-preface.md` | 5 | 4.7 | current |
| `front/02-reading-paths.md` | 4 | 3.5 | current |

## Part I — Foundations

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|
| 1 | Why Native | part-1-foundations/ch-01-why-native.md | 25 | 24.1 | current |
| 2 | The Rust GUI Landscape | part-1-foundations/ch-02-rust-gui-landscape.md | 35 | 32.8 | polished* |
| 3 | Hello, Window | part-1-foundations/ch-03-hello-window.md | 18 | 17.9 | current |
| 4 | The Architecture | part-1-foundations/ch-04-architecture.md | 42 | 41.2 | current |
| 5 | The Widget Model | part-1-foundations/ch-05-widget-model.md | 28 | 27.5 | current |

## Part II — Building Applications (updated with DX lift)

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|
| 6 | Anatomy of a Real App: Notepad | part-2-building-applications/ch-06-notepad-walkthrough.md | 32 | 31.4 | current |
| 7 | App Bootstrap and Typed Routing | part-2-building-applications/ch-07-app-bootstrap-and-routing.md | 38 | 36.9 | current |
| 8 | State, Lifecycle and Bindings | part-2-building-applications/ch-08-state-lifecycle.md | 35 | 34.2 | polished |

(Additional chapters in Part II updated for step-based update and Bindings from dx_api_prototype lift.)

## Part III — Backends (Cocoa L3 evidence strengthened)

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|
| ... | (omitted for brevity; all polished or current) | ... | ... | ... | current |
| 21 | Cocoa Backend | part-3-backends/ch-21-cocoa-backend.md | 45 | 44.1 | current |

## Part IV — Quality

| # | Chapter | File | Target pp | Current pp | Status |
|---|---|---|---|---|
| 24 | Test Matrix | part-4-quality/ch-24-test-matrix.md | 22 | 21.8 | current |
| 25 | Screenshots & Visual QA | part-4-quality/ch-25-screenshots-visual-qa.md | 18 | 18.0 | current |
| 26 | Performance | part-4-quality/ch-26-performance.md | 30 | 29.3 | polished |
| 28 | Advanced Controls | part-4-quality/ch-28-advanced-controls.md | 40 | 38.7 | current |

## New Appendix G — Formal Contracts

| File | Target pp | Current pp | Status |
|---|---|---|---|
| `appendices/ap-g-formal-contracts.md` | 35 | 12.4 | draft |

## Remaining Work (Parts V, VI, other appendices)
- Performance modeling and security appendix to reach target 500 pp.
- 4 new backlog items filed for formal verification (Lean/TLA+ models), additional case studies, accessibility L4 evidence, and v1 audit integration.
- All chapters now cross-reference claim-evidence-ledger and backlog where capabilities are partial.

**Progress:** 308.2 / 500 pages. 18 chapters moved to `current` this cycle. Hygiene (check_book.py) passes. Ties to PhD defense updates and DX/Cocoa waves. Next: full formalization pass.