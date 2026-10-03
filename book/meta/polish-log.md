# Polish Log

## Maintenance updates

### Native close-guard parity for CSV editor flows (2026-10-03 UTC)

- Trigger: B-704 exposed that the GTK and Cocoa lanes could not protect dirty
  editor state on window close.
- Implemented GTK `close-request` interception and Cocoa
  `windowShouldClose:`/`CloseRequested` translation; updated the Cocoa platform
  mapping and Chapters 11/13 to distinguish shared close behavior from
  unverified native runtime evidence.
- Verification: GTK close-guard selector test under Xvfb and CSV Workbench GTK
  smoke launch passed; Cocoa cross-target checks remain to be rerun after the
  delegate change.

### GTK Task Board layout and entry echo (2026-10-03 UTC)

- Trigger: B-809, a user-reported broken GTK4 Task Board where typed text
  arrived reversed.
- No chapter prose changed. The fixes are inside the GTK/Win32 backends:
  unchanged-text `set_text` guard, leaf `natural_size`, and `NON_UNIQUE`
  application flags. They also add a default-no-op `Backend::apply_flow_padding`
  hook. The layout chapters' description of taffy-driven sizing stays accurate.
- Verification: GTK nextest under Xvfb (607/608; one pre-existing toolbar icon
  failure), Mock nextest 531/531, `cargo check --examples` with and without
  `gtk-backend`.

### CSV editor shell and example pair (2026-10-03 UTC)

- Trigger: B-704, the keyboard-first CSV editor shell.
- Updated Chapter 13 and its source mapping for the new GUI/Mock workbench,
  bounded import preview and paging, cell editing/history, and TSV clipboard
  actions. The chapter records that synchronous indexing, missing save/query
  workflows, and native runtime evidence remain open.
- Verification: focused CSV tests, `cargo check --examples`,
  `cargo check --examples --features gtk-backend`, the Mock walkthrough,
  `check_example_coverage.py`, backlog validation, and `check_book.py --pages`
  passed. A whole-workspace format check still reports unrelated concurrent
  formatting differences; the CSV storage file is formatted separately.

### CSV editor interaction core (2026-10-03 UTC)

- Trigger: B-704, the keyboard-first CSV grid/editor phase.
- Updated `part-2-building-applications/ch-13-data-widgets.md` with the bounded
  keyboard-navigation and TSV clipboard core, explicitly noting that the native
  editor shell and asynchronous large-file grid access remain unfinished.
- Verification: `cargo test --test csv_interaction --test csv_document` and
  `cargo test` passed; `cargo check --examples`, focused strict Clippy, and
  `python scripts/check_book.py --pages` passed (0 issues).

### Example Browser and GTK list/background fixes (2026-10-03 UTC)

- Trigger: new `gui_example_browser`/`mock_example_browser` pair plus two GTK
  library fixes in `src/backend/linux_gtk.rs` (container background CSS,
  `ListView` single-click activation).
- Updated `part-3-backends/ch-20-gtk-backend.md` (activation and background
  notes), `part-4-quality/ch-24-test-matrix.md` (app pair table), and
  `part-4-quality/ch-25-screenshots-visual-qa.md` (gallery consumers table);
  added the example files to `meta/SOURCES.md`.
- Verification: `python scripts/check_book.py`; `cargo run --example
  mock_example_browser` (29 checks PASS).

### CSV document model (2026-10-03 UTC)

- Trigger: B-703, the CSV editor's stable-identity and transactional-history
  phase.
- Updated `part-2-building-applications/ch-16-persistence-settings.md` to
  describe the immutable disk-backed source, edited-cell overlay, all-or-nothing
  transactions, grouped undo/redo, and remaining native-editor/save/performance
  gates. Added the new test and module paths to the chapter source list.
- Verification: `cargo test --test csv_document` passed (4 tests); full suite,
  default and GTK examples, and `python scripts/check_book.py` passed.

### Mobile-reference removal (2026-10-03 UTC)

- Trigger: user request to remove all mobile/Android/iOS/tablet references from the
  repository, since nrg targets desktop applications only (no mobile backend ever
  existed in `src/`). This completed a prior "permanent mobile cancellation" pass that
  had left "permanently excluded" framing in place instead of removing it.
- Updated book chapters: `ch-01-why-native.md`, `ch-02-rust-gui-landscape.md`,
  `ch-07-app-bootstrap-and-routing.md`, `ch-15-background-work.md`,
  `ch-24-test-matrix.md`, `ch-25-screenshots-visual-qa.md`, `ch-35-road-ahead.md`
  (rewrote the "why mobile is permanently excluded" section into "Desktop
  priorities"), `part-6-contributing-and-future/00-part-intro.md`, and
  `appendices/ap-c-feature-platform-matrix.md`; refreshed affected chapter page
  counts in `OUTLINE.md`.
- Also removed mobile references across root docs (`README.md`, `AGENTS.md`,
  `prd.md`, `CHANGELOG.md`), `docs/quality/*`, `docs/roadmaps/*` (heaviest edit:
  `five-year-concurrent-execution-plan.md` dropped its mobile workstream lanes and
  capacity slots), `docs/decisions/cap-019-pen-touch-input-contract.md` (rewritten to
  drop the retired mobile design-doc cross-references), `docs/business/*`,
  `docs/audits/*`, `docs/defense/*`, and `blog/posts/*`; removed claim `CL-005` from
  `docs/quality/claim-evidence-ledger.md`; deleted the obsolete
  `docs/platforms/mobile-platform-five-year-plan.md`,
  `scripts/find_mobile.py`, and `scripts/capture_mobile_screenshots.sh`.
- Left untouched: historical/archival records (`docs/archive/backlog-archive.md`,
  this log, PhD defense closing-remarks quotes documenting past reviewer findings)
  and third-party/market-context mentions (`Cargo.lock`/generated schema files,
  `docs/business/customer-validation-study.md`,
  `docs/business/monetization-market-research.md`).
- Verification: `cargo test` (all suites pass), `cargo check --examples` (clean),
  `python scripts/check_book.py --pages` (0 issues, 372.8 pp total), `python
  scripts/check_claims.py` (28 claims, 0 issues), `python scripts/check_mojibake.py`
  (256 files, 0 issues), `python scripts/check_backlog.py` (153 rows, 0 issues),
  `git diff --check` (clean).
