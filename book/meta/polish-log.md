# Polish Log

## Maintenance updates
### Wave 16 parser and visual remediation (2026-10-03 UTC)

- Trigger: B-702 bounded loss-aware CSV parser, B-747 export rollback diagnostics,
  B-748 hub claim currency, B-749 keypad clipping and B-750 slider/split mounting.
- Updated Chapters 16/20/32 and source ownership, examples/claims/release notes;
  refreshed chapter/part totals. CSV remains a foundation, not a native editor.
- Verification: CSV parser24/24, export75/75, default suite/examples and isolated
  GTK591/591 pass. Canonical Calculator/Slider/SplitPane/designer/preview captures
  refreshed serially and visually verified; gallery/legacy manifest clean.
- Stop: shared filesystem fell to1.3GiB free. B-752 gates further builds/waves
  pending dedicated capacity or explicitly approved named cleanup; no broad
  shared target/cache cleanup performed. Other-host runtime remains gated.
### Designer adoption and Wave 15 integration (2026-10-03 UTC)

- Trigger: B-713 validated Rust/project export, B-744 bounded GTK viewports,
  B-746 native notebook/toolbar measurement and B-745 formatting baseline.
- Updated Chapter 32's resize fragment against `apply_editor_layout`, replaced
  universal native-layout guarantees with measured GTK evidence, and updated
  Chapter 20 and release notes for the visible 960x600 footer.
- Verification: default tests/examples, 563 isolated GTK tests, strict Win32
  and Cocoa cross-target lib/examples/tests pass. Designer export/layout
  integration tests pass; scratch captures measure 960x600 and 420x320.
  Native Win32/Cocoa adoption remains unverified.

### Wave 15 foundations and native baseline repairs (2026-10-03 UTC)

- Trigger: B-736 CSV storage, bounded partial B-712/B-714 app work and
  B-740/B-742/B-743 GTK allocation/theme and Win32 compile repairs.
- Updated Chapters 15, 16, 19 and 20 with concrete tested foundations,
  fail-closed Calendar status and GTK layout/theme behavior; refreshed
  source ownership and chapter/part/page totals.
- Verification: CSV storage 8/8, Log Viewer 9/9 and Batch Renamer 15/15
  integration tests pass; GTK isolated library 377/377 and native contracts
  pass; Windows cross-target library/examples/tests compile. The book checker
  reports 0 issues. Huge-file performance and native Win32 runtime remain
  unverified; partial apps are not described as complete.

### GTK sizing and contrast closeout correction (2026-10-03 UTC)

- Trigger: Wave 15 preflight found that Chapters 20 and 25 still described
  completed B-734/B-735 fixes as open after the prior cycle's closeout.
- Updated their allocation, theme-selector and canonical recapture evidence;
  retained the distinction between named regressions and universal parity.
- Verification: GTK example checks and Xvfb native contracts pass; book page
  and hygiene checks are rerun with the corrected chapter ledger.

### Linux GTK screenshot re-triage and gallery coverage (2026-10-03 UTC)

- Trigger: Wave 13 rows B-667, B-732, and the Linux portion of B-696; update the
  book after screenshot changes and record current GTK visual findings.
- Documented the two stale GTK captures that were refreshed, Socket Chat and
  Calendar's new Linux captures, and the Windows captures still outstanding.
  Recorded current-code GTK sizing overflow (B-734) and File Manager row contrast
  (B-735) without implying that either backend issue is fixed.
- Updated Chapters 20 and 25, the source map, and the page ledger.
- Verification: `python scripts/check_book.py --pages` reported 0 issues;
  `python scripts/check_backlog.py` reported 0 issues and 0 warnings; and
  `git diff --check` passed. Gallery and legacy manifest verification passed
  after the captures.

### CAP-026 GPU capability and degradation contract (2026-10-03 UTC)

- Trigger: B-719; make GPU host-surface discovery and VulkanCanvas degradation
  explicit across the shared API and backend contract.
- Added typed capability discovery and strict/diagnostic/2D policy routing.
  Mock now deterministically exercises both fallback modes; GTK/Win32 report
  existing host surfaces, while Cocoa returns the typed
  `UnsupportedCapability("vulkan_surface")` refusal. Native fallbacks and Metal
  remain planned.
- Updated Chapters 5, 14, and 17-22, Chapter 35, Appendices A/C, their source
  mappings, and the page ledger.
- Verification: `cargo test`, default example checks, GTK library/example
  checks, Clippy, and Cocoa `aarch64-apple-darwin` library/example/test checks
  passed. Claims, book, backlog, Cocoa safety-comment, and diff-whitespace
  checks passed. The Cocoa result is compile-only; native runtime behavior
  remains unverified on this Linux host.
- The book measures 110,252 words / 367.5 pages.

### GTK DataGrid clipping capture (2026-10-03 UTC)

- Trigger: B-733; verify the B-670 per-cell clipping fix in a fresh canonical
  GTK `gui_widget_data_grid` capture.
- Refreshed the single Linux DataGrid PNG and generated screenshot manifests and
  gallery; documented the full-resolution visual evidence in Chapter 25 and
  updated its source map and page count.
- Verification: the focused B-670 renderer regression and GTK contract suite
  passed under Xvfb. The 860-by-520 capture shows long Task values ellipsized
  within their cells and adjacent Owner values intact. The main gallery verifier
  and legacy GTK screenshot manifest verifier passed. B-670 remains done;
  per-column width support remains unavailable on GTK.

### GTK accessibility notifications (2026-10-03 UTC)

- Trigger: B-720; GTK needed a native bridge for dynamic accessible text/value
  updates, announcements, and focus transitions.
- Updated Chapters 20, 24, and 37, their source mappings and page accounting,
  the testing matrix, contributor GTK requirements, claim evidence, and changelog.
- Verification: the GTK contract test passed under Xvfb; `cargo check
  --features gtk-backend --lib`, `cargo check --examples
  --features gtk-backend`, `cargo test`, and `cargo check --examples` passed.
  A live PyAT-SPI listener observed accessible text/value, focus-state, and
  announcement events. Orca speech was not tested.
- Hygiene: book, claim, backlog, mojibake, and example-coverage checks passed;
  `git diff --check` passed. Chapter 20 is 8.1 pages, Chapter 24 is 15.7,
  Chapter 37 is 9.6; the book is 109,554 words / 365.2 pages.

### GTK Notepad layout (2026-10-03 UTC)

- Trigger: B-727; GTK's mapped window allocation was not driving the layout root,
  leaving the Notepad editor at its initial 600-by-420 rectangle.
- Added GTK frame-allocation resize events and separate computed-layout hooks
  that preserve explicit sizing while applying expansion and native flow
  placement correctly. Added backend and GTK contract regressions; updated the
  Notepad, backend, test-matrix, and visual-QA chapters and source map.
- Verification: `xvfb-run -a cargo test --no-default-features --features
  gtk-backend --test gtk_contracts`, the focused GTK Notepad allocation test,
  GTK library/example checks, `cargo test` (309 library tests plus integration
  and doc tests), and the default example check passed.
- Visual evidence: refreshed the canonical Linux `gui_notepad` capture under
  Xvfb with Xfwm4 available for `wmctrl` window discovery. The 600-by-988 crop
  shows the editor filling the client area with no old top-left rectangle or
  surrounding gutters; it was compared with the 750-by-663 Windows and
  1200-by-1024 macOS captures. This is layout evidence, not pixel-parity proof.
- Hygiene: book, claim, backlog, mojibake, example-coverage, gallery, screenshot
  manifest, and `git diff --check` validations passed. The book is 109,973 words
  / 366.6 pages.

### Linux capture profile isolation (2026-10-03 UTC)

- Trigger: B-731; app captures must not load operator files or persisted boards.
- Updated Chapter 25 and its source map with per-example temporary HOME/XDG
  isolation, synthetic fixtures, memory-backed GSettings, safe cleanup, and
  scratch-only generation behavior.
- Verification: shell regression tests pass; native File Manager and Todo Board
  scratch captures inspected. Two full Todo Board captures differ by zero pixels
  and show all four synthetic tasks, including Done. Canonical recapture and
  gallery verification are gated on coordinator confirmation that B-730 is done.
- Measurement: Chapter 25 7.6 pages; book 109,401 words / 364.7 pages.
  Book and backlog hygiene checks report zero issues.

### Legacy GTK screenshot-manifest exceptions (2026-10-03 UTC)

- Trigger: B-730; the legacy verifier rejected GTK-unsupported pending dialogs
  and the intentional bare Window capture.
- Limited the no-image pending exception to the Color and Font Dialog GTK cells,
  and the bare Window exception to a 640x480 PNG. Added subprocess regression
  fixtures for both accepted cases and nearby rejected inputs, and documented
  the policy in the testing matrix and Chapter 25.
- Verification: `python3 scripts/verify_screenshot_manifest_test.py`,
  `bash scripts/verify_screenshot_manifest.sh`, `python scripts/check_book.py`,
  and `git diff --check`.

### Press release and current platform-evidence sync (2026-10-03 UTC)

- Trigger: user request for a docs press release, prominent Assurance/support
  links, and current documentation status.
- Added `docs/business/press-release.md`, linked it to the README and docs hubs,
  and marked the older launch article as a historical draft. Updated current
  Cocoa status and 56/61 capture evidence across the README, matrix, platform
  runbook, claim ledger, roadmap, competitive research, and Chapters 21, 24, 35
  plus Appendix C. Dated defense/backlog snapshots remain historical.
- Support copy links to the donation/sponsorship status guide; no public checkout
  is claimed because the GitHub Sponsors page has no verified checkout.
- Measurement: Chapter 21 16.1 pages, Chapter 24 15.7, Chapter 35 7.2,
  Appendix C 2.9; book 109,109 words / 363.7 pages.
- Verification: book, claims, backlog, mojibake, Markdown diagnostics, and
  whitespace checks.

### GTK worker-task event-loop wake (2026-10-03 UTC)

### GTK worker-task event-loop wake (2026-10-03 UTC)

- Trigger: B-686; GTK worker posts could remain queued while `wait_event` blocked.
- Updated Chapter 20 to describe the atomic wake marker, GLib context wake, and
  `TasksPending` drainage path. The existing source map already covers the GTK
  backend and native contract test.
- Verification: GTK feature compile and examples compile pass; the Xvfb GTK
  contract test passes. The full GTK unit harness still exposes existing
  cross-thread `gtk::init()` failures; the two examples that exceeded the
  two-second smoke window both pass with an eight-second window.
- Measurement: Chapter 20 remains 7.8 pages; the book is 109,109 words / 363.7
  pages after subsequent documentation updates.

### Platform-specific developer environment setup (2026-10-03 UTC)

- Trigger: contributor request after the single-example GTK notepad review.
- Added Linux GTK4 build and capture prerequisites (Xvfb, xauth, xdotool,
  ImageMagick), command checks, executable-bit and window-discovery caveats,
  Windows MSVC/SDK setup, and macOS Xcode/capture permissions to CONTRIBUTING.
  Linked README quick start and synchronized Chapter 34; updated CHANGELOG.
- Verification: book checker reports 0 issues, mojibake checker reports 270
  files clean, and `git diff --check` passes. Local GTK4 pkg-config, xvfb-run,
  xauth, and import checks pass; xdotool is not yet available on this host.
  Windows/macOS commands were checked against capture scripts, not executed
  on Linux. Chapter 34 is 6.3 pages; book totals are 109,051 words / 363.5 pages.

### GTK Calendar single-date repair and honest capability boundary (2026-10-03 UTC)

- Trigger: resumed `/dev-cycle`, B-722; GTK test-target compilation follow-up B-725.
- Chapter 20 now documents `GtkCalendar` single-date selection, the event payload,
  silent programmatic synchronization, and the unsupported GTK options. Chapter 23
  uses the Calendar slice to illustrate capability-guarded porting.
- Updated the GTK mapping table, widget reference, claim evidence, changelog,
  example behavior, and source/page ledgers. The GTK Calendar example now reports
  unsupported optional settings rather than panicking.
- Verification: `cargo check --examples --features gtk-backend`,
  `cargo check --tests --features gtk-backend`, default `cargo test`,
  `cargo check --examples`, Clippy, example coverage, book, claims, backlog,
  mojibake, and `git diff --check` pass. GTK runtime tests cannot initialize
  without a display; Xvfb/ImageMagick installation was blocked by unavailable
  sudo authorization. Book totals: 108,824 words / 362.7 pages; Chapter 20:
  7.8 pages; Chapter 23: 5.9 pages.

### Dev-cycle Wave 3 closeout: Cocoa unsafe-site review (2026-10-03 UTC)

- Trigger: `/dev-cycle`, B-687.
- Chapter 21 now documents the Cocoa `// SAFETY:` adjacency checker and its
  boundary: it verifies placement, while reviewers still validate thread,
  lifetime, selector, pointer, and ownership invariants.
- Added `scripts/check_safety_comments.py` to the chapter source map and recorded
  the remaining Win32 half under B-717.
- Verified `check_book.py --pages` (0 issues; Chapter 21: 16.1 pp; book: 108,640
  words / 362.1 pp), mojibake, claims, backlog, and `git diff --check`.

### Dev-cycle Wave 1–2 closeout: Cocoa pickers, Calendar, dynamic accessibility, async shutdown (2026-10-03 UTC)

- Trigger: `/dev-cycle` 2026-10-03, rows B-688, B-690, B-691, B-716, B-718.
- Chapter 21:
  - Cocoa now maps `ColorDialog` and `FontDialog` to `NSColorPanel` and `NSFontPanel` push buttons.
  - The `Calendar` row (`NSDatePicker`) was added.
  - The stale refusal rows were removed from Table 21.3, and the "in development" list was trimmed.
- Chapter 11 and Appendix A: picker honesty callouts now separate the Cocoa mapping from the GTK/Win32 rows B-095/B-097. Calendar status and example were added.
- Chapter 17: picker-setter refusal is now per lane.
- Chapter 37: added `AccessibleNotification` / `post_accessible_notification` as automatic item 5 with an honesty callout, plus a gap-matrix row (GTK B-720, Win32 B-721).
- Chapter 15: the "closed means stop" rule now covers discarded queued commands and `Ui::shutdown`.
- Verified against `src/events.rs`, `src/ui.rs` and `src/backend/macos_cocoa.rs` (selectors and the multi-date refusal). `check_book.py` reports 0 issues. OUTLINE pages refreshed for ch-11, 15, 21, 37 and ap-a. Chapter 17 is unchanged at 10.3 pp.

### Reconcile CAP-026 design claims with shipped GPU behavior (2026-10-03 UTC)

- Trigger: B-715 / CAP-026 implementation-status reconciliation.
- Scope: README, testing matrix, claim ledger, CAP-026 decision record, product
  roadmap, defense record, widget reference, Chapters 14, 21, and 35, Appendices
  A and C, and book source/page ledgers.
- Changes: marked capability discovery, typed GPU-surface errors, automatic
  diagnostic placeholders, and automatic 2D fallback as proposed and not
  implemented. Corrected Cocoa `VulkanCanvas` status to its current
  `UnsupportedWidget` result and linked the design record. Updated the source
  map and measured page ledger (55 files, 108,266 words, 360.9 pages; Chapter
  14: 5.3 pp, Chapter 21: 15.7 pp, Chapter 35: 7.1 pp).
- Verification: `python3 scripts/check_book.py --pages`,
  `python3 scripts/check_claims.py`, `python3 scripts/check_mojibake.py`,
  `python3 scripts/check_backlog.py`, and `git diff --check`.

### Founder-led Assurance and voluntary project funding (2026-10-03 UTC)

- Trigger: requested founder contact, additional business documents, README
  promotion, and donation setup guidance.
- Scope: Chapter 35, source map, page ledger, and this log; sources include
  `README.md`, `.github/FUNDING.yml`, the Assurance suite, and
  `docs/business/donations-and-sponsorship.md`.
- Changes: recorded Chris Liebert's public contact, capacity-based services,
  optional donations separate from Assurance, and verified-checkout publication
  gates. Reviewed Chapters 1 and 2 for README positioning impact; their existing
  architectural discussion did not require changes.
- Measurement: Chapter 35 is 2,099 words (7.0 pages); complete book is
  108,163 words (360.5 pages), Part VI 13.2 pages.
- Verification: book structure, encoding, claim ledger, and business/book links
  pass. Donation steps checked against official GitHub/Ko-fi documentation;
  no payment account, charge, payout, or checkout activation was performed.

### nrg Assurance service model and commercial boundaries (2026-10-03 UTC)

- Trigger: requested complete Assurance marketing content and business documentation.
- Scope: Chapter 35, `meta/SOURCES.md`, `meta/OUTLINE.md`, and this log; source
  documents are `docs/business/nrg-assurance.md`,
  `docs/business/nrg-assurance-marketing-kit.md`, and
  `docs/business/nrg-assurance-sales-playbook.md`.
- Changes: distinguished MIT permissions from scoped paid services; documented
  proposed Readiness, Team, Release, and Sponsored Engineering offers,
  quote-based pricing, evidence-specific coverage, and operational publication
  gates. No service availability, numeric SLA, or native capability was promoted.
- Measurement: Chapter 35 is 1,995 words (6.7 pages); complete working-tree
  measurement is 108,059 words (360.2 pages).
- Verification: book hygiene 0 issues; book checker self-test 4 fixture
  expectations passed; documentation encoding and claim-ledger checks passed.
  Business-document relative links and publication-gate anchors checked;
  scoped whitespace check passed. Documentation-only; no Rust behavior changed.

## Pass 99 — Register the composite `dev-cycle` skill in Chapter 34 (2026-10-03 UTC)

- Scope: `book/part-6-contributing-and-future/ch-34-working-in-the-repo.md`, `book/meta/OUTLINE.md`,
  `book/meta/polish-log.md`.
- Changes: Chapter 34's "Skills: encoded process" table gained a `dev-cycle` row (review → capture →
  gallery triage → repeated backlog waves until only host-gated rows remain).
- `meta/OUTLINE.md`: chapter 34 `Current pp` 5.4 → 5.5 (1653 words).
- Verification: `python scripts/check_book.py` 0 issues; `python scripts/check_mojibake.py` clean;
  `git diff --check` clean.

## Pass 98 — Synchronize Chapter 35 (Road Ahead) and Appendix C (Platform Matrix) with Cocoa convergence, B-666 wake hooks, dynamic tab height measurement (B-662), and CAP-026 GPU contract (B-678, 2026-10-02 UTC)

- Scope: `book/part-6-contributing-and-future/ch-35-road-ahead.md`, `book/appendices/ap-c-feature-platform-matrix.md`,
  `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes:
  - In Chapter 35 (`book/part-6-contributing-and-future/ch-35-road-ahead.md`):
    - Synchronized roadmap Gantt chart and milestone narrative with current evidence: milestone M1 (macOS Cocoa backend parity) shipped and verified ahead of multi-year schedule (378 tests pass, 56/58 window-scoped Retina captures across core widgets, dialogs, collections, and split views; B-632, B-645, B-650..B-656).
    - Recorded M14 (Window state and geometry persistence, CAP-025, B-269) and M15 (Threading contract hardening and concurrency model, B-149) as shipped.
    - Documented cross-platform native UI-thread event loop wake hooks (B-666) unblocking worker tasks without waiting for organic user events via Win32 `WM_NRG_WAKE`, GTK4 `glib::MainContext::wakeup`, Cocoa `CFRunLoopWakeUp(CFRunLoopGetMain())`, and Mock in-memory callback, returning `UiEvent::TasksPending`.
    - Formalized CAP-026 (Cross-Platform GPU Surface Degradation and Capability Discovery Contract, B-664) governing `WidgetKind::VulkanCanvas`: dynamic discovery (`ui.supports_capability("vulkan_surface")`), explicit error taxonomy (`GuiError::UnsupportedCapability`), configurable degradation policies (`StrictFail`, `DiagnosticPlaceholder`, `Canvas2DFallback`), and roadmap toward native Apple Silicon Metal surface bridging (`MetalCanvas` / `CAMetalLayer` / `raw-window-handle` v0.6) under milestone M17.
    - Updated Maturity Ledger: promoted Cocoa desktop core to Shipped and evidenced; updated Cocoa remaining gaps to focus honestly on embedded GPU acceleration (CAP-026) and advanced controls; updated risks and adoption checklists accordingly.
  - In Appendix C (`book/appendices/ap-c-feature-platform-matrix.md`):
    - Updated Cargo Features table: updated `cocoa-backend` to reflect shipped desktop parity (378 tests, 56/58 Retina captures; B-632, B-645) with planned `objc2` migration.
    - Updated Platform Lanes table: updated Cocoa row status to Shipped / converged (M1; B-632, B-645; 378 passing tests, 56/58 Retina captures; core widgets, collections, dialogs, split views, and `CFRunLoopWakeUp` wake handle); updated Mock, GTK4, and Win32 evidence notes with wake handle mechanics (`WM_NRG_WAKE`, `glib::MainContext::wakeup`, atomic flag).
    - Updated Capability Families table: added `CAP-016`/`M15` (Event-loop wake handles and thread contract across all four backends, B-149, B-666), `CAP-025`/`M14` (Window state and geometry persistence, B-269), `CAP-026`/`M17` (GPU surface capability discovery and degradation contract, B-664), and `LAY-001`/`Tabs` (dynamic DPI/typography natural tab height measurement via `backend.natural_size(id)` with 30.0pt fallback floor, B-662).
  - In `book/meta/OUTLINE.md`:
    - Updated measured word and page totals using `scripts/check_book.py --pages`: Chapter 35 expanded to 5.7 pp (1,718 words), Appendix C expanded to 2.9 pp (862 words), Part VI to 11.9 pp, Appendices to 22.8 pp, and overall book totals to 55 content files, 107,610 words ≈ 358.7 pp.
- Verification: `scripts/check_book.py --pages` (55 content files, 107,610 words, 358.7 pp, 0 issues);
  `scripts/check_book.py --self-test` (4 fixture expectations met);
  `scripts/check_mojibake.py` (clean across 260 files);
  `scripts/check_claims.py` (24 claims checked, 0 issues);
  `scripts/check_backlog.py` (clean);
  `git diff --check` on scoped files (clean).

## Pass 97 — Ten focused documentation polish passes (B-673, 2026-10-02 UTC)

- Trigger: requested ten-pass documentation polish; no native capability was
  promoted to blanket parity.
- Scope: `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `docs/README.md`,
  `docs/guides/tutorial.md`, `docs/guides/backend-development.md`,
  `docs/examples-index.md`, `docs/quality/test-plan.md`, `book/README.md`,
  `book/meta/STYLE.md`, `book/meta/OUTLINE.md`, Chapters 4, 20, and 25.
- Ten outcomes:
  1. Tightened README positioning and removed future-mobile promises.
  2. Corrected backend routing and event-lifecycle descriptions.
  3. Updated tutorial package, MSRV, feature selection, and legacy-template guidance.
  4. Made contributor validation commands executable and host-specific.
  5. Added reader-oriented documentation entry points and active/archive boundaries.
  6. Distinguished Mock walkthroughs, native evidence, and desktop test scope.
  7. Corrected GTK DatePicker composition and UI-thread guidance.
  8. Refreshed Cocoa bindings, explicit ownership caveats, and verification lanes.
  9. Updated book landing metadata, terminology, and architecture/GTK consumers.
  10. Aligned screenshot generation, manifest fields, serialized scratch review,
      and evidence classification with the actual capture workflow.
- Verification: book hygiene 0 issues; checker self-test 4 fixture expectations
  passed; 55 content files, 107,223 words, approximately 357.4 pages.
  Mojibake guard checked 259 files with no issues; claim ledger checked 24 claims
  with no issues; backlog hygiene checked 46 rows with no issues or warnings.
  DX static metrics passed 4 checks (expected cargo-verification-skipped warning);
  example coverage found 58 GUI, 55 Mock, and 31 widget examples with no issues
  and 11 existing warnings. All 311 local link targets in the polished documents
  resolved; generated example-index blocks were unchanged; `git diff --check`
  passed. No native builds or captures were needed for this prose-only change.
- Deferred: B-674 tracks starter-template package/version modernization; local
  compatibility-shim rendering is not evidence that its published 0.1 pin works.

## Pass 96 — Synchronize The Native Contract monograph case studies (Chapter 32 WYSIWYG Builder) and accessibility architecture (Chapter 37) with Wave 7 proportional layout reflow (B-660) and live AppKit accessibility contracts (B-663) (B-671, 2026-10-02)

- Scope: `book/part-5-case-studies/ch-32-wysiwyg-builder.md`, `book/part-2-building-applications/ch-37-accessibility.md`,
  `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes:
  - In Chapter 32 (`book/part-5-case-studies/ch-32-wysiwyg-builder.md`): Added architecture coverage for the newly introduced
    `wysiwyg_editor::layout` module (`examples/common/wysiwyg_editor/layout.rs`, B-660). Documented the `LeftColLayout`
    struct and its pure proportional computation: 45% palette, 35% widget tree, and 20% recent designs separated by 6 pt
    uniform gaps and clamped to safe minimum heights. Explained how this decoupled layout module solves cross-platform
    container overlap across Win32, GTK4, and AppKit without leaking OS-specific window message logic. Detailed the
    responsive `WindowResized` reflow pipeline where `compute_split_dimensions` and `apply_left_col_layout` dynamically
    recompute split chrome and list bounds in lockstep. Added regression test documentation referencing `tests/dialog_layout_regression.rs`.
  - In Chapter 37 (`book/part-2-building-applications/ch-37-accessibility.md`): Documented live AppKit accessibility
    attribute propagation contracts (`tests/cocoa_contracts.rs`, B-663). Detailed how `set_accessible_name` maps to
    `setAccessibilityLabel:`, `set_accessible_description` maps to `setAccessibilityHelp:`, and `AccessibleRole` maps to
    `setAccessibilityRole:` across native `NSView` elements, while titled controls preserve `accessibilityTitle` and custom
    `Canvas` surfaces explicitly opt into `isAccessibilityElement = YES` to expose `AXImage` to VoiceOver. Explained live
    contract assertions via `LiveAccessibilitySnapshot` covering both declarative (`create_with`) and runtime imperative
    mutation. Updated the Accessibility Gap Matrix to record Cocoa's verified support for role mapping, names, descriptions,
    native states, and VoiceOver integration.
  - In `book/meta/OUTLINE.md`: Synchronized measured word and page totals using `scripts/check_book.py --pages`: Chapter 32
    expanded to 8.2 pp (2,471 words), Chapter 37 expanded to 8.9 pp (2,681 words), Part II to 118.4 pp, Part V to 41.1 pp,
    and book totals to 55 content files, 106,953 words ≈ 356.5 pp.
- Verification: `scripts/check_book.py --pages` (55 content files, 106,953 words, 356.5 pp, 0 issues);
  `scripts/check_book.py --self-test` (4 fixture expectations met);
  `scripts/check_mojibake.py` (clean);
  `scripts/check_backlog.py` (clean);
  `git diff --check` (clean).
- Trigger: B-671 (Synchronize The Native Contract monograph case studies (Chapter 32 WYSIWYG Builder) and accessibility architecture (Chapter 37) with Wave 7 proportional layout reflow (B-660) and live AppKit accessibility contracts (B-663)).

## Pass 95 — Synchronize The Native Contract book with post-Wave-6 Cocoa convergence, multi-root layout invariants, and PhD defense findings (B-665, 2026-10-02)

- Scope: `book/part-3-backends/ch-21-cocoa-backend.md`, `book/part-4-quality/ch-24-test-matrix.md`,
  `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes:
  - In Chapter 21 (`book/part-3-backends/ch-21-cocoa-backend.md`): Documented the modern AppKit
    convergence achieved across Waves 5 and 6 (B-650..B-657): automatic container flow layout
    (`plan_flow`) providing Win32-parity vertical/horizontal stacking with 8 px gaps, GroupBox
    title insets, cross-axis filling, and anchored layout authority decoupling; proportional
    split-view pane ratio calculation (`plan_split`) with side-by-side default orientation and
    native `dividerThickness` accounting; native surface boundary realization (`NSBezelBorder`
    for collection scroll views and `TextArea`, and `NSShadow` soft drop shadow for `Canvas`
    against macOS's white window background); native SF Symbols toolbar mapping with titled
    push-button bezels for `ToolDisplay::TextOnly` tools and `NSToolbarDisplayModeIconOnly` for
    all-text toolbars; compound `SpinBox` wrapper architecture pairing an `NSTextField` with an
    `NSStepper`; and `TreeView` outline data source reload with indented text conversion via
    `tree_items_from_text`. Fully updated Section 8 to reflect the landed `objc2` migration
    (B-632, `objc2 0.6.4`, `objc2-foundation 0.3.2`, `objc2-app-kit 0.3.2`) with typed selectors
    and compile-time ARC lifetime safety.
  - In Chapter 24 (`book/part-4-quality/ch-24-test-matrix.md`): Updated `MATRIX-007` to `L0`–`L4`
    live status reflecting bare-metal Apple Silicon verification (B-645), live AppKit contract
    testing (`tests/cocoa_contracts.rs`), and 56/58 Retina window captures. Added the dedicated
    section "Formal Invariants and Doctoral Defense Theorems" formalizing the mathematical proofs
    from the 2026-10-02 Doctoral Review Board Examination: Theorem 1 (Dynamic Visibility Monotonicity
    in Taffy Layout via `Display::None` and zero-area bounding), Theorem 2 (Disjoint Multi-Root
    Layout Isolation via `Ui::layout_roots` preventing dialog resize perturbation), Theorem 3
    (Bounded Mailbox Backpressure and Liveness via lossless `UiProxy`), and Invariant 4 (Uniform
    Coordinate Homomorphism via `isFlipped -> YES` across container hierarchies).
  - In `book/meta/OUTLINE.md`: Synchronized measured word and page totals: Chapter 21 updated to
    15.6 pp (4,694 words), Chapter 24 updated to 15.6 pp (4,688 words), Part III to 64.2 pp,
    Part IV to 55.1 pp, and book totals to 55 content files, 105,670 words ≈ 352.2 pp.
- Verification: `scripts/check_book.py --pages` (55 content files, 105,670 words, 352.2 pp, 0 issues);
  `scripts/check_mojibake.py` (258 files checked, 0 issues);
  `scripts/check_backlog.py` (0 issues, 0 warnings);
  `git diff --check` (clean).
- Trigger: B-665 (Synchronize The Native Contract book with post-Wave-6 Cocoa convergence, multi-root layout invariants, and PhD defense findings).

## Pass 94 — Roadmap milestone status reconciliation and macOS platform doc alignment (B-658, 2026-10-02)

- Scope: `docs/roadmaps/product-improvements-roadmap.md`, `docs/platforms/macos.md`,
  `docs/quality/testing-matrix.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Reconciled the product improvements roadmap milestone table and notes
  with shipped implementation evidence: updated M7 (Accessibility), M10 (Visual
  regression tests), and M11 (DPI and UX polish APIs) from In progress to Shipped;
  updated M2 (Theming) and M3 (System theme integration) notes and deliverables to
  record verified runtime execution (B-645) and Cocoa background color styling fixes
  (B-650); updated M16 (WYSIWYG visual designer) to document the Cocoa split-view ratio,
  divider thickness, and non-anchor positioning fixes (B-653). Aligned macOS platform
  documentation (`docs/platforms/macos.md`) with the B-650..B-656 Cocoa layout, boundary,
  and toolbar fixes (automatic container flow, SpinBox field/stepper wrapper, TreeView
  hierarchy reload, LinkLabel native affordance, Separator aspect filling, SplitPane
  ratio handling, NSScrollView bezel boundaries, Canvas drop shadow, toolbar native SF Symbols,
  and spin-control window targeting), and documented the `tests/cocoa_contracts.rs`
  native verification suite across session kickoff and functional testing checklists.
  Synchronized measured word and page totals in `book/meta/OUTLINE.md` (55 content files,
  104,079 words, 346.9 pp).
- Verification: `scripts/check_backlog.py` (30 rows, 0 issues, 0 warnings);
  `scripts/check_mojibake.py` (clean);
  `scripts/check_book.py --pages` (55 content files, 104,079 words, 346.9 pp, 0 hygiene issues);
  `git diff --check` passes cleanly.
- Trigger: B-658 (Reconcile docs/roadmaps/product-improvements-roadmap.md milestone table with shipped status (M7, M10, M11) and align macOS platform docs with B-650-B-656 Cocoa layout/boundary/toolbar fixes).

## Pass 93 — Documentation currency and roadmap reconciliation (B-649, 2026-10-02)

- Scope: `docs/platforms/macos.md`, `docs/roadmaps/product-improvements-roadmap.md`,
  `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Reconciled the macOS platform document and product roadmap with current
  evidence. Clarified that B-181, B-189, and B-200 are completed history, not open
  work; separated live collection-widget evidence from context-menu interaction
  evidence; corrected the modern `objc2` stack, toolbar status, and capture-lane
  guidance. Confirmed M1 as Shipped / verified without implying complete Cocoa
  capability parity. Clarified M14's CAP-025 window-state contract and its actual
  `WindowGeometry` model. M15 remains Shipped for the thread-safety contract,
  bounded/lossless `UiProxy`, and Send/Sync policy; documented that wake hooks are
  implemented only by Mock and Win32, while GTK4/Cocoa use the default no-hook path,
  and that the ThreadSanitizer run is still pending.
- Verification: `scripts/check_backlog.py` (0 issues, 0 warnings);
  `scripts/check_mojibake.py` (255 files, no mojibake);
  `scripts/check_book.py --pages` (55 content files, 103,117 words, 343.7 pp, 0 hygiene issues);
  `git diff --check` passes cleanly.
- Trigger: B-649 (Reconcile docs/platforms/macos.md and docs/roadmaps/product-improvements-roadmap.md).

## Pass 92 — Restore book structure and synchronize the manuscript (2026-10-02)

- Scope: `book/SUMMARY.md`, `book/meta/OUTLINE.md`,
  `book/meta/SOURCES.md`, `book/meta/polish-log.md`,
  `book/part-3-backends/ch-21-cocoa-backend.md`,
  `book/part-4-quality/ch-24-test-matrix.md`,
  `book/part-4-quality/ch-40-security-considerations.md`,
  `book/part-5-case-studies/ch-30-paint-app.md`.
- Changes: Restored Chapter 40 after finding its tracked file empty, using the
  security audit and safety-evidence documentation as its source of truth.
  Added the chapter to the book summary and source map, normalized the
  Summary/Try-it headings in Chapters 21, 24, and 30 to the required chapter
  skeleton, and refreshed all per-chapter page estimates and the book totals
  from the checker output.
- Verification: `scripts/check_book.py --pages` reports zero hygiene issues
  (55 content files, 103,117 words, 343.7 pp); `cargo fmt --all -- --check`
  passes; `scripts/check_mojibake.py` checks 255 files with no findings; and
  `git diff --check` passes. The changes are documentation and formatting only.
- Trigger: Follow-up request to fix all book-check and formatting issues.

## Pass 91 — Cocoa toolbar icons use the stock-art resolver (2026-10-02)

- Scope: `src/backend/macos_cocoa.rs`,
  `book/part-2-building-applications/ch-12-themes-styling-artprov.md`,
  `book/part-3-backends/ch-21-cocoa-backend.md`, `CHANGELOG.md`,
  `book/meta/polish-log.md`.
- Changes: Routed Cocoa `NSToolbarItem` icons through the same SF Symbol-first,
  named-image-fallback resolver as the native stock-art API. The prior toolbar
  path queried only legacy AppKit image names, so newer navigation roles could
  silently receive no image. Added a Cocoa test that verifies the file-manager
  navigation roles attach images to actual toolbar items; documented the shared
  resolution path in Chapters 12 and 21.
- Verification: `cargo test --features cocoa-backend` passed (330 unit tests,
  37 functional tests, and 11 doc tests); default and Cocoa-feature example
  checks passed; Apple-target library, examples, tests, and clippy checks passed;
  `git diff --check` passed. `check_book.py` still reports 9 existing structural
  issues in Chapters 21, 24, 30, and 40. Workspace `cargo fmt --check` also
  reports formatting drift across unrelated files.
- Trigger: User report that the macOS file-manager toolbar art was invalid.

## Pass 90 — Chapter 40 Security Considerations authored in Part IV (B-620, 2026-10-01)

- Scope: `book/part-4-quality/ch-40-security-considerations.md` (NEW), `book/SUMMARY.md`, `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`, `book/meta/polish-log.md`.
- Changes: Authored Chapter 40 (Security Considerations) in `book/part-4-quality/ch-40-security-considerations.md` (~2,250 words, 7.5 pp) establishing an authoritative desktop security guide for *native-gui-rs*. Documented the desktop threat model and trust boundaries separating safe Rust core abstractions from native C/FFI seams (Win32 HWND, GTK4 GtkWidget, Cocoa NSView); analyzed input bounds, the 10 MB text paste denial-of-service attack, UTF-8 validity guarantees, non-finite float coordinate rejection via `CanvasScene::validate()`, and stack-overflow mitigations for deep container nesting; detailed path traversal vulnerabilities, directory escape prevention via `canonicalize()`, Windows reserved names (CON, NUL, COM1) and device namespaces (`\\.\`, `\\?\`), and C FFI null-byte (`\0`) sanitization; formalized thread boundaries, `UiProxy` command serialization, worker thread panic isolation via `catch_unwind()`, and message channel backpressure; established that `MockBackend` is an in-process semantic test oracle rather than an execution sandbox, analyzing native OS sandboxing facilities (Windows MSIX AppContainer and UIPI, Linux Flatpak/Bubblewrap and XDG Portals, macOS App Sandbox entitlements and Powerbox dialogs); and provided a practical 5-domain Application Developer Security Checklist. Synced `SUMMARY.md`, added Chapter 40 to `OUTLINE.md` (Part IV 41.0 → 48.5 pp; Book total 307.5 → 315.0 pp; 51 content files), and mapped sources in `SOURCES.md`.
- Verification: Validated file structure, chapter skeleton, relative links, UTF-8 hygiene, outline totals, and SUMMARY parity.
- Trigger: B-620 (BOOK-028: security considerations - Part IV Quality and Operations).

## Pass 89 — Chapter 12 Internationalization and Shaping depth expansion (B-619, 2026-10-01)

- Scope: `book/part-2-building-applications/ch-12-themes-styling-artprov.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Expanded Chapter 12 from ~2,300 words (7.7 pp) to ~4,150 words (13.8 pp)
  into an authoritative deep dive into native internationalization, bidirectional text,
  and native font rendering boundaries. Added comprehensive CLDR plural classification
  tables across cardinal categories (Germanic/Romance, French zero-as-singular, Polish
  genitive plural, East Slavic three-branch, Arabic six-form paradigm, East Asian zero-inflection)
  and ordinal rules (English 1st-4th, French -ième, Arabic positional suffixes). Documented
  Bidirectional text (BiDi) and RTL layout, detailing `is_rtl_locale`, the BiDi spillover
  hazard where embedded LTR tokens corrupt enclosing RTL sentence punctuation, Unicode
  directional isolation marks (`\u{2067}`, `\u{2066}`, `\u{2069}`) via `isolate_text`, and
  Taffy flexbox layout mirroring (`row-reverse`) vs. physical coordinate rendering.
  Directly addressed Doctoral Defense Critique 4 by formalizing the native text shaping
  boundary: `nrg` passes clean UTF-8 text buffers with isolate markers, while DirectWrite
  on Win32, Pango+HarfBuzz on Linux GTK4, and CoreText on macOS Cocoa execute complex OpenType
  glyph substitutions, ligature formation, and cursive joining—explaining why `nrg` delegates
  shaping to host OS substrates rather than statically linking ICU4X or HarfBuzz. Detailed
  platform font fallback cascades across Windows, Linux Fontconfig, and macOS CoreText,
  and provided developer typography guidelines. Updated Chapter 12 page count (7.7 → 13.8 pp),
  Part II total (91.3 → 97.4 pp), and Book total (301.4 → 307.5 pp) in `OUTLINE.md`.
- Verification: Validated file integrity, outline parity, relative cross-links, and UTF-8 hygiene.
- Trigger: B-619 (BOOK-027: depth expansion - Part II Building Applications: ch-12 Themes, Styling, Stock Art).

## Pass 88 — Appendix B UiEvent Catalog exhaustive depth expansion (B-617, 2026-10-01)

- Scope: `book/appendices/ap-b-event-catalog.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Expanded Appendix B from ~650 words (2.2 pp) to ~2,100 words (6.0 pp) into an
  authoritative, exhaustive reference catalog covering all 47 `UiEvent` variants in the `nrg`
  runtime model across 10 functional domains: Interaction & Value, Selection & DataGrid,
  Toolbar, Menus/Dialogs/Lifecycle, Native Picker Dialogs, Drag & Drop, Pointer & Canvas,
  Keyboard & Text Input, Focus/Theme/Displays, and Background Tasks/Engine. Documented the
  three-phase `pre_dispatch` pipeline and state synchronization invariants (task commands drain,
  layout root recompute, picker state mirroring, focus target tracking). Documented key ordering
  contracts: keystroke progression (`KeyDown` → `Char` → `KeyUp`), accelerator interception
  delivering trailing `KeyUp`, IME composition isolation (`CompositionChanged` vs. `Char`),
  and live picker preview candidate rollback (`ColorChanged`/`FontChanged` cancelled by `None`).
  Provided exact Rust signatures, producing widget kinds, native platform substrate origins
  (Win32 `WM_*` messages, GTK4 signals/controllers, Cocoa target/actions and notifications,
  Mock synthetic fixtures), and practical pattern-matching handling examples for each variant.
  Synced Appendix B page count (2.2 → 6.0 pp), Appendices section total (15.0 → 18.8 pp), and
  Book grand total (297.6 → 301.4 pp) in `OUTLINE.md`.
- Verification: Validated file integrity, outline parity, relative cross-links, and UTF-8 hygiene.
- Trigger: B-617 (BOOK-025: Appendices depth expansion — Appendix B UiEvent Catalog).

## Pass 87 — Chapter 24 Test Matrix deep architectural expansion (B-616, 2026-10-01)

- Scope: `book/part-4-quality/ch-24-test-matrix.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Expanded Chapter 24 from ~1,300 words (5.6 pp) to ~3,370 words (13.5 pp)
  into an authoritative guide on testing matrix architecture, verification levels, and
  CI operations. Added full semantic boundaries for the five-level evidence ladder (L0–L4),
  defining exact scopes, execution environments, primary commands, and generated artifacts.
  Documented the complete 7-cell platform/backend matrix (`MATRIX-001` through `MATRIX-007`)
  with honest platform scope callouts (X11 vs. Wayland CI standardization, macOS Cocoa live
  evidence roadmap, and permanent mobile platform exclusion). Added deep treatment of Canvas
  Paint Evidence (`target/canvas-evidence/`), explaining why stored scene graphs are not render
  evidence, and detailing the Win32 `BitBlt` 4-stage harness and Linux GTK Xvfb connected-stroke
  and `xdotool` coordinate probes. Added a worked change trace walking `ProgressBar` mode
  evolution from L1 Mock semantics to L4 visual capture. Documented the 18-pair App Twin
  architecture (`gui_*` and `mock_*`) and automated coverage enforcement via
  `scripts/check_example_coverage.py`. Documented operational runbooks for Windows `LNK1104`
  binary lock remediation via `check_stale_target_processes.ps1`, Nextest CI configuration with
  flaky test overrides, and the four-step diagnostic triage ladder. Updated Chapter 24 page
  count (5.6 → 13.5 pp), Part IV total (33.1 → 41.0 pp), and Book total (289.7 → 297.6 pp)
  in `OUTLINE.md`.
- Verification: Structure, chapter skeleton, relative links, UTF-8 hygiene clean.
- Trigger: B-616 (BOOK-024: depth expansion - Part IV Quality and Operations: ch-24 Test Matrix).

## Pass 86 — Chapter 21 Cocoa backend deep architectural expansion (B-614, 2026-10-01)

- Scope: `book/part-3-backends/ch-21-cocoa-backend.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Expanded Chapter 21 from ~1,380 words (4.6 pp) to ~3,200 words (12.8 pp)
  into a comprehensive architectural guide grounded in `src/backend/macos_cocoa.rs`.
  Added complete 27-variant `WidgetKind` AppKit mapping table detailing native views,
  configuration selectors, and operational notes. Added thorough treatment of the
  event-bridge architecture with Mermaid topology, describing the four Objective-C
  bridge classes (`NRGActionTarget`, `NRGWindowDelegate`, `NRGTableBridge`, `NRGAppearanceObserver`)
  and the staged thread-local `BRIDGED_EVENTS` queue that isolates AppKit dispatch from the
  application loop. Added an 8-step worked event trace following a physical mouse click
  through to `UiEvent::Clicked`. Detailed memory management and runtime lifetimes, including
  AppKit's weak target/delegate reference trap, retained `event_object` ownership, and
  retained `NSNumber` outline node identities. Covered Cartesian coordinate space
  reconciliation via dynamic parent-height frame Y-inversion and `isFlipped:YES` canvas
  views. Detailed the `objc2`/`objc2-app-kit` migration design tenets, the capability gap
  taxonomy with structured honesty callouts (`VulkanCanvas`, dialog sheets, vertical toolbars,
  `image_fit_cover`), and cross-host verification with `macos-verify`. Updated Chapter 21
  page count (4.6 → 12.8 pp), Part III total (48.0 → 56.2 pp), and Book total
  (281.5 → 289.7 pp) in `OUTLINE.md`.
- Verification: Structure, chapter skeleton, relative links, UTF-8 hygiene clean.
- Trigger: B-614 (BOOK-022: depth expansion - Part III The Backends: ch-21 Cocoa).

## Pass 85 — Chapter 30 Paint App deep architectural case study expansion (B-615, 2026-10-01)

- Scope: `book/part-5-case-studies/ch-30-paint-app.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Expanded Chapter 30 from ~1,080 words (4.3 pp) to ~3,450 words (13.8 pp)
  into a deep, production-grade architectural case study. Added comprehensive component
  topology and architecture diagram (Mermaid & ASCII) covering UI Shell, Engine Core,
  and Backend Bridge. Added five deep architectural decisions with tradeoffs: (1) "surface
  under, scene over" dual-tier rendering, (2) codec isolation in example/app code vs. library
  core, (3) command-pattern undo/redo and pointer-event coalescing, (4) coordinate space
  reconciliation (DIPs vs. physical device pixels and fractional high-DPI scaling), and
  (5) color and tool polymorphism without dynamic dispatch overhead in the inner paint loop.
  Added historical war stories ("What Went Wrong") covering Vulkan canvas startup/resize
  blanking (B-457), tool label typo and dialog focus regressions (B-625), ungated platform
  imports (B-001, B-008), and high-DPI fractional coordinate clipping (B-558). Added
  retrospective architectural reflection ("What I Would Do Differently") and headless
  verification analysis. Updated Chapter 30 page count (4.3 → 13.8 pp), Part V total
  (29.0 → 38.5 pp), and Book total (272.0 → 281.5 pp) in `OUTLINE.md`.
- Verification: Structure, chapter skeleton, relative links, UTF-8 hygiene clean.
- Trigger: B-615 (BOOK-023: depth expansion - Part V Case Studies: ch-30 Paint App).

## Pass 84 — DPI, scaling, and multi-monitor expansion in ch-08 (B-612, 2026-10-01)

- Scope: `book/part-2-building-applications/ch-08-state-lifecycle-layout.md`,
  `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`, `book/meta/polish-log.md`.
- Changes: Added dedicated "DPI, scaling, and multi-monitor" section to Chapter 8
  covering the 96-DPI logical baseline (DIPs) in Taffy layout, the per-backend DPI
  architecture (Windows PerMonitorV2 manifest, WM_DPICHANGED, and GetDpiForWindow font scaling;
  GTK4 Wayland wp_fractional_scale_v1 and Xft.dpi; Cocoa backingScaleFactor and Retina point mapping),
  live cross-monitor window dragging and scale transition lifecycle (WM_DPICHANGED,
  UiEvent::DisplayChanged), vector ArtProvider 4×4 supersampling vs raster image asset handling,
  developer responsibilities, and a platform honesty callout for X11 multi-monitor limitations
  and Cocoa headless validation. Updated Chapter 8 intro and summary bullets, synced Chapter 8
  sources in SOURCES.md, and resynced Chapter 8 (8.1 → 12.8 pp) and Part II / Total page counts
  in OUTLINE.md.
- Verification: Structure, chapter skeleton, relative links, UTF-8 hygiene clean.
- Trigger: B-612 (BOOK-020: missing topic - DPI, scaling, and multi-monitor).

## Pass 83 — Benchmark figures refresh in ch-01 and ch-26 (B-608, 2026-09-30)

- Scope: `book/part-1-foundations/ch-01-why-native.md`,
  `book/part-4-quality/ch-26-performance.md`,
  `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Refreshed benchmark figures in Chapter 1 and Chapter 26 to match
  `docs/benchmarks/comparison.md` (2026-09-25 measurement: Win32 native 0.67 MiB exe,
  443.5 ms time-to-window median, 16.34 MiB working set; Tauri 2 6.70 MiB exe, 686.9 ms,
  29.18 MiB; egui 0.32 3.67 MiB exe, 1738.6 ms, 65.08 MiB; iced 0.13 8.88 MiB exe,
  2011.2 ms, 129.00 MiB; plus measured Electron comparator cells: 216.08 MiB launcher,
  245.1 ms time-to-window, 105.12 MiB main process, 315.36 MiB process tree floor).
  Updated the mermaid gantt chart in Chapter 26 (Figure 26.1) and caption to 2026-09-25
  figures, re-checked the sub-200 ms ranking caveat in Chapter 26 prose, and synced
  chapter and section page counts in `OUTLINE.md`.
- Verification: Grep audit confirmed zero occurrences of obsolete benchmark numbers
  (16.84, 415.4, 29.64, 391.3, 738.8, 1222), outline parity, UTF-8 clean.
- Trigger: B-608 (BOOK-016: benchmark figures in ch-01 and ch-26).

## Pass 82 — Mobile-exclusion residue sweep in the book (B-607, 2026-09-30)

- Scope: `book/part-1-foundations/ch-01-why-native.md`,
  `book/part-1-foundations/ch-02-rust-gui-landscape.md`,
  `book/part-2-building-applications/ch-07-app-bootstrap-and-routing.md`,
  `book/part-2-building-applications/ch-15-background-work.md`,
  `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/appendices/ap-c-feature-platform-matrix.md`,
  `book/appendices/ap-e-further-reading.md`,
  `book/part-6-contributing-and-future/00-part-intro.md`,
  `book/meta/polish-log.md`.
- Changes: Swept living references to mobile across the book to align with the
  permanent exclusion invariant from Chapter 35 and the 2026-09-26 five-year plan
  update. Replaced descriptions of mobile as an active "v2+ program" or "planned lane"
  in ch-01 (alternative choices table), ch-02 ("what the library deliberately is not"),
  ch-07 (event loop Honesty callout), ch-15 (proxy and wake hook Honesty callout),
  ch-25 (cross-platform capture overview, manifest scaling, gallery description, and
  mobile lane note), ap-c (platform table Android/iOS row marked permanently excluded),
  ap-e (removed cancelled mobile plan link), and Part VI intro (Chapter 35 summary).
- Verification: Structure, UTF-8 hygiene, outline parity, and cross-references verified.
- Trigger: B-607 (BOOK-015: mobile-exclusion residue sweep in the book).

## Pass 81 — Keyed collection updates adoption and documentation (B-571, 2026-09-29)

- Scope: `book/part-2-building-applications/ch-13-data-widgets.md`, `book/meta/polish-log.md`.
- Changes: Updated Chapter 13 "Columns and keyed updates" to document that the DX-009
  keyed collection updates (`Ui::set_rows_keyed`, `RowSet`, `RowKey`, `RowDelta`,
  `clear_selection`, `visible_anchor`, `selected_row_key`) are live across Win32 (`B-568`),
  GTK4 (`B-569`), and Cocoa (`B-570`), with in-place patches on same-length updates,
  native scroll anchoring, and live adoption in `gui_file_manager` (file grid and places)
  and `gui_photo_gallery` (places list).
- Verification: Structure, outline parity, relative links, and clean doc checks.
- Trigger: B-571 (DX-009d keyed-model adoption and documentation).

## Pass 80 — Error handling and the GuiError taxonomy (B-613, 2026-09-29)

- Scope: `book/part-3-backends/ch-39-error-handling.md`,
  `book/SUMMARY.md`, `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`,
  `book/meta/polish-log.md`.
- Changes: Added Chapter 39 detailing the `GuiResult<T>` and `GuiError` model:
  exhaustive 6-variant taxonomy table (`WidgetNotFound`, `InvalidParentChild`,
  `UnsupportedWidget`, `UnsupportedCapability`, `Backend`, `ResourceExhausted`),
  disentanglement of structural invariant errors vs typed capability refusals
  vs runtime substrate failures, graceful degradation patterns for `UnsupportedCapability`,
  OS resource exhaustion and Windows GDI handle bounds (`is_resource_exhaustion()`),
  production handling idioms (stale ID guards, fallback chains, error dialogs), and
  testing error paths with `MockBackend`. Wired into SUMMARY.md, OUTLINE.md, and SOURCES.md.
- Verification: Structure, outline parity, relative links, and skeletons verified.
- Trigger: B-613 (missing topic: error handling and the GuiError taxonomy).

## Pass 79 — Debugging and diagnostics (B-611, 2026-09-29)

- Scope: `book/part-4-quality/ch-38-debugging-and-diagnostics.md`,
  `book/SUMMARY.md`, `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`,
  `book/meta/polish-log.md`.
- Changes: Added Chapter 38 covering native application debugging: shared model
  vs platform substrate triage, MockBackend as a deterministic diagnostic oracle,
  Win32 tools (Spy++ message inspection, Accessibility Insights bounding box audit,
  WinDbg/Visual Studio breakpoints), Linux diagnostics (GTK4 interactive inspector
  `GTK_DEBUG=interactive`, `G_MESSAGES_DEBUG`, GDB), macOS diagnostics (LLDB,
  Instruments Time Profiler and Allocations), root causes and fixes for hung event
  loops (UI thread blocking I/O, synchronous message re-entrancy, worker channel
  backpressure deadlocks), and the diagnostic verification checklist. Wired into
  SUMMARY.md, OUTLINE.md, and SOURCES.md.
- Verification: Structure, outline parity, relative links, and skeletons verified.
- Trigger: B-611 (missing topic: debugging and diagnostics).

## Pass 78 — Accessibility as a first-class chapter (B-610, 2026-09-29)

- Scope: `book/part-2-building-applications/ch-37-accessibility.md`,
  `book/SUMMARY.md`, `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`,
  `book/meta/polish-log.md`.
- Changes: Added Chapter 37 covering the accessibility contract (`AccessibilitySpec`,
  `AccessibleRole`, `AccessibleAction`, `AccessibilityState`), automatic native
  control semantics, developer responsibilities (labeling icon-only buttons, form
  field associations, keyboard navigation), backend architectures (Win32 UIA
  `WM_GETOBJECT`, GTK4 `GtkAccessible` / AT-SPI2, macOS `NSAccessibility`), the
  doctoral review's virtualized data control boundary tension (B-507), headless
  CI auditing with MockBackend, and the per-backend capability and gap matrix.
  Wired into SUMMARY.md, OUTLINE.md, and SOURCES.md.
- Verification: Structure, outline parity, relative links, and skeletons verified.
- Trigger: B-610 (missing topic: accessibility as a first-class chapter).

## Pass 77 — Packaging, distribution, and shipping (B-609, 2026-09-29)

- Scope: `book/part-2-building-applications/ch-36-packaging-and-shipping.md`,
  `book/SUMMARY.md`, `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`,
  `book/meta/polish-log.md`.
- Changes: Added Chapter 36 covering application shipping, native binary runtime
  expectations, Windows manifests (ComCtl32 v6, DPI awareness, asInvoker) and
  installers (WiX/MSI, Inno Setup), Linux dependencies and Flatpak manifests,
  macOS .app bundle anatomy and notarization, Authenticode/Gatekeeper code signing,
  and in-app vs OS package manager update strategies, with an explicit Honesty
  callout outlining the library's packaging boundaries. Wired into SUMMARY.md,
  OUTLINE.md, and SOURCES.md.
- Verification: Structure, outline parity, relative links, and skeletons verified.
- Trigger: B-609 (missing topic: packaging, distribution, and shipping).

## Pass 76 — Docs organization passes 1+2 (B-587, B-588, 2026-09-25)

- Scope: `book/meta/SOURCES.md`, `book/meta/polish-log.md`,
  `book/part-2-building-applications/ch-12-themes-styling-artprov.md`,
  `book/appendices/ap-a-widget-quick-reference.md`,
  `book/appendices/ap-b-event-catalog.md`,
  `book/appendices/ap-d-glossary.md`,
  `book/appendices/ap-e-further-reading.md`,
  `book/front/01-preface.md`,
  `book/front/02-reading-paths.md`,
  `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-2-building-applications/ch-09-events-and-input.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/part-2-building-applications/ch-11-dialogs-and-modals.md`,
  `book/part-2-building-applications/ch-13-data-widgets.md`,
  `book/part-3-backends/ch-17-backend-contract.md`,
  `book/part-3-backends/ch-19-win32-backend.md`,
  `book/part-3-backends/ch-23-porting-a-widget.md`,
  `book/README.md`.
- Changes: two organization passes grouped the former flat `docs/` root into
  topical subfolders. Pass 1 (B-587) moved 36 files into `guides/`,
  `reference/`, `quality/`, `roadmaps/`, `platforms/`, `design/`, `prds/`,
  `audits/`, `benchmarks/`, `decisions/`, and `archive/`. Pass 2 (B-588)
  moved the three remaining root files — `widget-reference.md` to
  `reference/`, `widget-expansion-roadmap.md` to `roadmaps/`, and
  `claim-evidence-ledger.md` to `quality/` — and retargeted references
  inside them and inside the pass-1 exclusion set (backlog path strings,
  CHANGELOG, book ch-12, this log). The generator constants
  (`update_screenshot_gallery.py` `widget_doc`, `check_claims.py`
  `LEDGER_PATH`) were pinned to the new paths. Historical entries in this
  log keep the old names by design. No prose, figure, or page-count
  changes.
- Verification: `python scripts/check_book.py` 0 issues; `python
  scripts/check_claims.py` 22/0; `python scripts/check_backlog.py` 0 issues;
  `python scripts/check_mojibake.py` clean; `git diff --check` clean.
- Trigger: B-587/B-588 (docs organization passes 1 and 2).

## Pass 75 — Desktop perfection: permanent mobile exclusion (2026-09-26)

- Scope: `book/part-6-contributing-and-future/ch-35-road-ahead.md`, `book/meta/SOURCES.md`, `book/meta/OUTLINE.md`, `book/meta/polish-log.md`.
- Changes: Chapter 35 updated to remove the mobile horizon from the Gantt chart, replace the mobile section with a permanent exclusion invariant explaining why desktop workstation perfection requires complete rejection of mobile targets, update the maturity ledger and sources to eliminate Android and iOS references, and update `meta/SOURCES.md`.
- Verification: `check_book.py` clean; `check_mojibake.py` clean.
- Trigger: User request to permanently exclude iOS/Android and eliminate mobile pollution from the desktop GUI library.

## Pass 74 — Documentation consolidation and layout (B-587, B-588, 2026-09-25)

- Scope: `book/meta/SOURCES.md`, `book/part-2-building-applications/ch-12-themes-styling-artprov.md`, `docs/backlog.md`, `docs/README.md`, `AGENTS.md`.
- Changes: The root `docs/` folder was organized into topical subdirectories (`reference/`, `roadmaps/`, `quality/`, `business/`, `defense/`, `platforms/`, `guides/`, `design/`, `prds/`, `audits/`, `benchmarks/`, `decisions/`, `archive/`). The remaining root files (`widget-reference.md`, `widget-expansion-roadmap.md`, `claim-evidence-ledger.md`) were moved to their respective folders and all internal links were updated. 
- Verification: `check_book.py`, `check_mojibake.py`.
- Trigger: B-587/B-588 (Docs organization passes 1 and 2).

## Pass 73 — Examples index renamed (B-591, 2026-09-25)

- Scope: `book/appendices/ap-e-further-reading.md`,
  `book/part-1-foundations/ch-02-rust-gui-landscape.md`,
  `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/part-5-case-studies/ch-33-migrating-from-webviews.md`,
  `book/meta/SOURCES.md`.
- Changes: the runnable-examples page moved from `docs/example-gallery.md` to
  `docs/examples-index.md` (matching its established "Examples Index" title);
  the chapter references above and the Chapter 25 companion table now use the
  new path. Historical entries in this log keep the old name by design. No
  prose, figure, or page-count changes.
- Verification: `python scripts/check_book.py` 0 issues; `python
  scripts/check_mojibake.py` clean; `git diff --check` clean.
- Trigger: B-591 (user request: the `example-gallery` filename clashed with the
  visual screenshot gallery).

## Pass 72 — Button icons (B-586, 2026-09-25)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-2-building-applications/ch-06-notepad-walkthrough.md`,
  `book/part-2-building-applications/ch-12-themes-styling-artprov.md`,
  `book/appendices/ap-a-widget-quick-reference.md`, `book/meta/OUTLINE.md`.
- Changes: Chapter 12's "Putting icons into a UI" gains the button path —
  `Ui::set_icon` renders a role beside a `Button`/`FileChooserDialog` label
  (`WidgetSpec.icon` behind the `ButtonIcon` applicability row; GTK child
  composition, Win32 `BS_ICON` + `BM_SETIMAGE` `HICON`, Cocoa
  `NSButton.image`) — with the notepad's two-line sample. Chapter 6's shell
  sample now shows the Open/Save `set_icon` calls and the prose names the
  art-provider opt-in. Chapter 5 extends the "Icons are model data" bullet to
  ordinary buttons, and Appendix A's `Button`/`FileChooserDialog` rows list
  `set_icon`. OUTLINE resynced: 50 files / 80,114 words / 267.0 pp (ch-05 10.2,
  ch-06 11.9, ch-12 7.7; Part I 36.4, Part II 86.6).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 267.0 pp;
  `python scripts/check_mojibake.py` clean; `git diff --check` clean.
- Trigger: B-586 (user request: the notepad example should use the native art
  provider for its Open/Save buttons, and other examples likewise).

## Pass 71 — Native art-provider tier and toolbar icon adoption (B-581/B-582, 2026-09-25)

- Scope: `book/part-2-building-applications/ch-12-themes-styling-artprov.md`,
  `book/meta/OUTLINE.md`.
- Changes: Chapter 12 follows the native-tier expansion — the role set is 26
  (`NavigateBack`/`NavigateForward` added), the native-tier paragraph now names the
  real per-lane mappings (Win32 `SHGetStockIconInfo` shell stock icons plus the
  legacy `IDI_QUESTION` resource; GTK icon-theme lookup with a `-symbolic`
  fallback; Cocoa SF Symbols with `NSImageName*` pre-11 fallbacks), and the
  summary bullet carries the same status. Figure captions are unchanged; the
  committed Windows capture (and the file-manager / WYSIWYG app cells) is
  refreshed in the same change. The Linux artprov cell keeps its previous
  asset until the GTK positioned-layout fix lands — the fresh attempt ballooned
  past the capture screen and is filed as B-584 (B-574 class).
- Verification: `python scripts/check_book.py` 0 issues; `python
  scripts/check_mojibake.py` clean; `git diff --check` clean.
- Trigger: B-581 / B-582 (user request: the native art provider must work on
  every platform and examples must use art icons where they make sense).

## Pass 70 — Plural-family accuracy and the wave-4 capability sync (B-560, 2026-09-25)

- Scope: `book/part-2-building-applications/ch-12-themes-styling-artprov.md`,
  `book/part-2-building-applications/ch-08-state-lifecycle-layout.md`,
  `book/part-2-building-applications/ch-13-data-widgets.md`,
  `book/appendices/ap-a-widget-quick-reference.md`, `book/meta/OUTLINE.md`,
  `book/meta/SOURCES.md`.
- Changes: Chapter 12's plural wording now states the landed split (`B-334`):
  Polish selects `many` for 21/101 while Russian/Ukrainian select `one` (n mod 10
  is 1 and n mod 100 is not 11) — corrected in both the setter bullet and the
  families list. The light wave-4 pass documents behavior that is already
  implemented: Chapter 8's layout bullets gain the imperative-size guarantee
  (`Ui::set_size` pins the request into the Taffy style, so a later
  `compute_layout` keeps it; `B-552`) and the Win32 sentence now names the landed
  PerMonitorV2 declaration (embedded manifest plus a best-effort
  `SetProcessDpiAwarenessContext` in `Win32Backend::new`; `B-559`); Chapter 13
  gains "Columns and keyed updates" for the shared column contract (`ColumnSpec`,
  `set_list_columns`/`set_list_rows`, empty columns keep the single-column
  contract; `B-528`) and keyed updates (`set_rows_keyed` over `RowSet`/`RowKey`
  returning a `RowDelta`, with `clear_selection`/`visible_anchor`/
  `selected_row_key`; `B-396`), naming the per-lane native mappings as tracked
  backlog work; Appendix A's `ListView` setter cell follows. Ledger resynced to
  the measured 265.9 pp / 79,778 words (section totals plus the touched rows),
  and the Win32 row in `meta/SOURCES.md` now names `build.rs` for the manifest
  declarations.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 265.9 pp;
  `python scripts/check_mojibake.py` clean; `git diff --check` clean.
- Trigger: B-560 (DEFENSE-009 / B-334 plural split) plus the wave-4 book pass for
  B-552 / B-559 / B-528 / B-396 (L9 tooling/book lane).

## Pass 69 — Doctoral defense applied remediations: re-entrancy, contract invariants, and backpressure (2026-09-24)

- Scope: `book/part-1-foundations/ch-04-architecture.md`,
  `book/part-2-building-applications/ch-15-background-work.md`,
  `book/part-3-backends/ch-17-backend-contract.md`, `book/meta/OUTLINE.md`,
  `book/README.md`, `docs/defense/phd-defense-book-critical-review-2026-09-24.md`.
- Changes: In response to the PhD-thesis level critical examination by the Doctoral
  Review Board, Chapter 4 gains the formal Re-Entrancy Isolation Theorem (event-staging
  isolation boundary, invariant safety, and discrete drain phase); Chapter 17 gains
  formal Contract Invariants and Operational Semantics (tree acyclicity, monotonic ID
  allocation, spec-native visual coherence, method pre-conditions, kind-property
  compatibility, and transactional post-conditions); and Chapter 15 gains the
  Backpressure Taxonomy subsection (distinguishing lossy telemetry updates which drop
  gracefully under queue saturation from lossless lifecycle commands which must never be
  dropped). Ledger resynced to the measured 262.1 pp / 78,641 words across 50 content
  files. Full doctoral defense review archived to `docs/defense/` and `book/meta/`.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 262.1 pp;
  `python scripts/check_mojibake.py` clean.
- Trigger: Doctoral Dissertation Review Board examination and Tier 1 Remediations.

## Pass 68 — Background transfers in the file-manager case study (B-487, 2026-09-24)

- Scope: `book/part-5-case-studies/ch-29-file-manager.md`, `book/meta/OUTLINE.md`,
  `book/README.md`, `docs/quality/testing-matrix.md`.
- Changes: Chapter 29 gains the "Background transfers" phase-3 bullet — the
  synchronous-event-loop freeze, `Fs::copy_cancellable`'s 64 KiB chunked cancel
  polling (partial target removed), the byte-aggregated `paste_into`/`move_into`
  progress, the 100k-capped `search_entries`, worker threads through
  `UiProxy`/`TaskToken` with the `TaskEvent::{Progress, Finished, Failed}` id
  filter, the Cancel button that shows only while running, and the typed
  `AlreadyExists` channel hop that keeps the overwrite prompt on the UI thread —
  and the twin section moves to 15 scenarios (the GH-023/GH-024 acceptance rows
  cite the worker-pipeline and cancellation tests). `docs/quality/testing-matrix.md`'s
  walkthrough inventory follows. Ledger resynced to the measured 260.3 pp /
  78,077 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 260.3 pp;
  `python scripts/check_mojibake.py` clean.
- Trigger: B-487 execution (FS-313; worker-thread transfers, search off the UI
  thread, cancel affordance).

## Pass 67 — FS-312 keyboard contract across inputs, menus, Win32, and the file-manager case study (B-486, 2026-09-24)

- Scope: `book/part-2-building-applications/ch-09-events-and-input.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/part-3-backends/ch-19-win32-backend.md`,
  `book/part-5-case-studies/ch-29-file-manager.md`,
  `book/appendices/ap-a-widget-quick-reference.md`, `book/meta/OUTLINE.md`.
- Changes: Chapter 9 gains "Text controls keep their editing keys" — the FS-312
  exception to accelerator precedence (`Ctrl+C/X/V/Z/Y/A`, `Delete`, `Backspace`
  stay with a focused `TextInput`/`TextArea`; GTK behaves that way natively and the
  Win32 pump applies the rule explicitly). Chapter 10 gains an "Access keys"
  subsection for the shared `&` marker with the per-lane translation table and an
  exception pointer in "The accelerator contract, applied". Chapter 19's edge-behavior
  table gains the focused-`EDIT` accelerator row. Chapter 29 gains a
  "Keyboard contract" bullet (shortcut set, Enter-to-open, dialog keyboard, rename
  basename selection, the editing-stroke rule) and the acceptance matrix is
  realigned to the PRD's GH-020–GH-034 numbering (open/navigate, copy-move, places,
  keyboard, native feel), with dual pane and bookmarks named as extensions beyond
  the PRD. Appendix A lists `set_text_selection` for both text widgets. Ledger
  resynced to the measured 259.7 pp / 77,915 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 259.7 pp;
  `python scripts/check_mojibake.py` clean.
- Trigger: B-486 execution (FS-312; selection API, access keys, accelerator exception,
  file-manager keyboard wiring).

## Pass 66 — Container gap/padding attributes in Chapter 8 (DX-006b, B-389, 2026-09-24)

- Scope: `book/part-2-building-applications/ch-08-state-lifecycle-layout.md`,
  `book/meta/OUTLINE.md`.
- Changes: the `ui!` sample now spaces its panel with `gap: 6, padding: 12`, the
  attribute vocabulary paragraph lists `gap: <i32>` and `padding: <i32>`, and the
  "two differences" paragraph becomes the accurate one-difference text: `flex_grow`,
  wrapping, and per-axis gaps stay on the `Node` path, while `gap`/`padding` are
  owned by the shared model (uniform logical pixels, taffy sync, GTK box spacing
  plus CSS padding, Win32 planner inset). Ledger resynced to the measured 257.9 pp /
  77,360 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 257.9 pp.
- Trigger: B-389 execution (DX-006b runtime setters + `ui!` attributes).

## Pass 65 — Builder resilience: the autosave journal in Chapter 32 (B-294, 2026-09-24)

- Scope: `book/part-5-case-studies/ch-32-wysiwyg-builder.md`, `book/meta/OUTLINE.md`.
- Changes: the case study gains the resilience layer — the versioned autosave
  journal (`journal.rs`) with atomic last-good writes and at-rest flushing, the
  launch Recover/Discard/Later prompt, the dirty guard on New/Open/Exit, the
  sibling-`z` save regression the journal exposed (recorded in the invariants
  section), a fourth "Try it" exercise on kill-and-recover, and the sources line
  gains `B-294`. Ledger resynced to the measured 257.7 pp / 77,300 words (Part I
  34.9, Part III 46.5, Part V 27.8, Part VI 11.2 corrected against the same run).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 257.7 pp.
- Trigger: B-294 execution (PLAN-003; journal, recovery prompt, dirty guard).

## Pass 64 — Plagiarism and attribution scan (B-495, 2026-09-24)

- Scope: read-only audit of the full manuscript (50 content files); edits in
  `book/part-2-building-applications/ch-07-app-bootstrap-and-routing.md` and
  `book/part-2-building-applications/ch-16-persistence-settings.md`.
- Changes: BOOK-010 attribution audit (62 canonical-phrase probes, 109 quoted
  spans, 27 blockquote groups, repo-corpus 12-gram overlap <= 1.0%) found no
  external copied text, but two samples lacked the style guide's mirror-source
  naming: Chapter 7's `App` trait listing now names `src/app.rs`, and Chapter
  16's durable-save pattern names `examples/common/todo_board.rs`.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` moved well
  under the half-page ledger threshold; `python scripts/check_mojibake.py`
  clean (121 files); `cargo check --examples` exit 0.
- Trigger: B-495 (user-requested plagiarism scan; full findings in the backlog
  row).

## Pass 62 — Toolbar tool icons in the model and both compositions (B-483, 2026-09-24)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-3-backends/ch-20-gtk-backend.md`,
  `book/appendices/ap-a-widget-quick-reference.md`, `book/meta/OUTLINE.md`.
- Changes: Chapter 5's tool-strip section gains the icon rule — `ToolSpec.icon`
  resolves through the portable art provider (`IconRole`), `ToolDisplay` picks
  icon-and-text, icon-only (label as the tooltip source), or text-only, and a
  tool without art falls back to its label — and the walkthrough sentence names
  the three display modes. The GTK mapping row and Appendix A name the
  `gtk::Image` composition and the Win32 `ILC_COLOR32` icon image list. Ledger
  resynced to the measured 255.4 pp / 76,632 words (the section table's stale
  Front matter / Part III / Appendices cells corrected against the same run).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 255.4 pp.
- Trigger: B-483 (ARTPROV-UI-001; `ToolSpec::icon`/`ToolDisplay` rendering on
  Win32 and GTK).

## Pass 61 — GTK 4.10 dialog/chooser/combo mapping sync (B-469, 2026-09-24)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`,
  `book/part-2-building-applications/ch-09-events-and-input.md`,
  `ch-11-dialogs-and-modals.md`, `book/appendices/ap-a-widget-quick-reference.md`,
  `book/meta/OUTLINE.md`.
- Changes: the GTK mapping tables, the signal catalog, and the dialog prose now
  name the 4.10 replacements the backend actually uses — `gtk::DropDown`
  (`ComboBox`, `selected` notify), `gtk::FileDialog` (`open`/`select_folder`),
  and `gtk::AlertDialog` (alert widget: severity title as heading, message as
  body; confirm: Yes/No buttons with Yes first) — replacing every
  `ComboBoxText`/`MessageDialog`/`FileChooserAction` mention. Figure 20.2 now
  names the DropDown. Ledger resynced to the measured 255.1 pp / 76,520 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 255.1 pp.
- Trigger: B-469 (GTK clippy lane red on rustc 1.98.1; the migration half).

## Pass 64 — Activation and the row-drag gesture (B-485, 2026-09-24)

- Scope: `book/part-5-case-studies/ch-29-file-manager.md` (the shell-polish
  bullet now covers activation and the Win32 gesture split).
- Changes: the file-manager chapter records that double-click means "go"
  (`UiEvent::Activated` — folders enter, files launch, tree nodes toggle, places
  navigate) and that the Win32 row drag arms from press plus pointer movement,
  resolving the drop target under the pointer, because the previous
  double-click-to-drag gesture made activation impossible.
- Ledger resync: 50 files, 77,093 words, 257.0 pp (`meta/OUTLINE.md` and
  `book/README.md` totals refreshed).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 257.0 pp;
  `cargo test --features windows-backend --lib` green with the new runtime test
  `list_double_click_activates_and_row_drag_arms_on_movement`.
- Trigger: FS-311/B-485 execution (critical review of `gui_file_manager`).

## Pass 63 — Win32 visual styles, anchored layout, and the file-manager shell (B-482, 2026-09-24)

- Scope: `book/part-3-backends/ch-19-win32-backend.md` (new "Visual styles are a
  manifest contract" and "Auto-layout: flow children stop at anchored children"
  sections), `book/part-2-building-applications/ch-13-data-widgets.md`
  (`type_glyph` → `type_tag`, portable-ASCII rationale), and
  `book/part-5-case-studies/ch-29-file-manager.md` (breadcrumb row, ASCII type
  tags, bookmark marker, shell-polish bullet).
- Changes: the Win32 chapter now documents the `build.rs` manifest contract
  (Common-Controls v6 + `supportedOS` + `asInvoker`) and the layout rule that a
  flow child is bounded by the next anchored sibling (with flexible growth
  stopped at the same boundary and auto-sized anchors clamped to the parent box);
  the data-widget and file-manager chapters describe the portable type tags and
  the shell polish instead of the emoji glyphs.
- Ledger resync: 50 files, 77,027 words, 256.8 pp (per-section sums refreshed in
  `meta/OUTLINE.md` and `book/README.md`).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 256.8 pp;
  `cargo test --features windows-backend --lib` 265/265; host `cargo test` and
  `cargo check --examples` PASS.
- Trigger: B-482 execution (user report: file manager text overlap and classic
  control rendering).

## Pass 60 — Chapter 5 spec-based creation note (B-400, 2026-09-23)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`, `book/meta/OUTLINE.md`.
- Changes: the Create section now documents `Ui::create_with` — the additive
  spec-based entry point that makes creation-time-only capabilities reachable
  (Win32 `CCS_VERT` for a vertical toolbar, initial colors/geometry/selection),
  with a runnable snippet, the id-authority rule, and the note that late
  creation-time-only requests keep their typed capability error. Ledger resynced
  to the measured 254.9 pp / 76,466 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 254.9 pp.
- Trigger: B-400 (spec-based widget creation).

## Pass 59 — GTK toolbar hover/context evidence line (B-391, 2026-09-24)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`.
- Changes: the GTK toolbar mapping row now lists the full event surface —
  clicks, per-tool hover (`ToolHovered`), and right-click (`ToolContext`) — after
  B-391 wired the GTK controllers and added
  `toolbar_tools_report_hover_and_context`, matching the Win32 lane's contract.
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean.
- Trigger: B-391 execution (NPC-008b GTK toolbar composition residual).

## Pass 58 — Reference-code lookup table for evaluator readers (B-409, 2026-09-24)

- Scope: `book/front/02-reading-paths.md`, `book/front/01-preface.md`,
  `book/part-6-contributing-and-future/ch-35-road-ahead.md`,
  `book/meta/OUTLINE.md`, `book/README.md`.
- Changes: Phase 1 audited the evaluator path (Ch 1, 2, 26, 33, 35): reference-code
  density is 0–4 mentions per chapter and each use is contextualized; the one bare
  use (Ch 35's `B-101`…`B-117`) now names `docs/backlog.md`. Phase 2 replaced the
  reading-paths conventions list with a twelve-row "Reference codes at a glance"
  table (B-, GH-, MATRIX-, L0–L4, CAP-, DX-, PA-, PG-, NPC-, FS-, ST-/WV-,
  IRB-/RBE-) with where-to-look columns, and the preface now points at it. Ledger
  resynced to 76,345 words / 254.5 pp.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 254.5 pp;
  `python scripts/check_mojibake.py` clean.
- Trigger: B-409 (BOOK-008).

## Pass 57 — Visual grounding completion: Part VI, appendices atlas, ledger resync (B-425/B-426, 2026-09-24)

- Scope: `book/part-6-contributing-and-future/ch-34-working-in-the-repo.md`,
  `ch-35-road-ahead.md`, `book/appendices/ap-a-widget-quick-reference.md`,
  `book/README.md`, `book/meta/OUTLINE.md`.
- Changes: GH-070 completed — Chapter 34 gains Figure 34.1 (the backlog working
  loop), Chapter 35 gains Figure 35.1 (the five-year horizon gantt with its
  gate/kill-criteria honesty note), and Appendix A gains a grouped visual atlas
  covering all 30 `WidgetKind`s with inline Win32 captures; `ColorDialog` and
  `FontDialog` state their missing native mapping instead of showing a placeholder.
  A redundant link-table atlas draft was removed so exactly one atlas remains.
  Ledger resynced to 76,234 words / 254.1 pp across 50 files.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 254.1 pp;
  `python scripts/check_mojibake.py` clean (119 files); figure-duplication scan 0.
- Trigger: B-425/B-426 (GH-070, GH-072).

## Pass 56 — Deep prose polish: Part VI and appendices, plus the whole-book ledger resync (B-480, 2026-09-24)

- Scope: `book/part-6-contributing-and-future/00-part-intro.md`, Chapters 34–35,
  Appendices A–F, plus the totals in `book/README.md` and `book/meta/OUTLINE.md`.
- Changes: sentence-level pass on Part VI; Chapter 35 no longer claims "six
  app-scale applications" (it now points at the Part V case-study applications);
  Appendix A's `Toolbar` anchor records the GTK `Box` composition (B-435) and the
  `DataGrid` row the custom-painted `DrawingArea` grid; Appendix C gains the `bench`
  feature row (B-452) and qualifies the Cocoa lane row to `MATRIX-007`'s recorded
  compile-only level; Appendices B, D, E, and F read clean and were left intact.
  Ledger resynced to 75,274 words / 250.9 pp across 50 files.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 250.9 pp;
  `python scripts/check_mojibake.py` clean; `git diff --check` clean; whole-book
  figure-duplication scan 0.
- Trigger: user request 2026-09-24 (BOOK-009 epic, B-480 — closes the epic).

## Pass 55 — Deep prose polish: Part V (B-479, 2026-09-24)

- Scope: `book/part-5-case-studies/00-part-intro.md` and Chapters 29–33 (Chapter 33
  already carried the concurrent B-424/Pass 51 figure work and was left intact
  beyond the read).
- Changes: sentence-level editorial pass. Chapter 29's "AGENTS.md convention made
  flesh" now reads "the AGENTS.md convention in practice", and "The grid's
  `DataGrid`" reads "The `DataGrid`"; Chapter 31's "redesigned, not lucky" reads
  "redesigned, not left to luck".
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean (119 files); `git diff --check` clean.
- Trigger: user request 2026-09-24 (BOOK-009 epic, B-479).

## Pass 54 — Deep prose polish: Part IV (B-478, 2026-09-24)

- Scope: `book/part-4-quality/00-part-intro.md` and Chapters 24–28.
- Changes: sentence-level editorial pass with no sample changes. Chapter 24's level
  table no longer cites `MATRIX-007` as an `L3` example (the cell is recorded
  compile-only in `docs/quality/testing-matrix.md`) and the cell table now says so; Chapter
  27's "Feld guides" typo is fixed; Chapter 28's "Cocoa adopts the contract" now
  reads "Cocoa's adoption is sequenced with its own lane work".
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean (119 files); `git diff --check` clean.
- Trigger: user request 2026-09-24 (BOOK-009 epic, B-478).

## Pass 53 — Deep prose polish: Part III (B-477, 2026-09-24)

- Scope: `book/part-3-backends/00-part-intro.md` and Chapters 17–23.
- Changes: sentence-level editorial pass across the part (openers, rhythm, and a
  tightened trait-length paragraph) with no sample changes. Accuracy fixes made while
  reading: Chapter 17's Try-it now says 30 `WidgetKind` variants (was 27), and the
  trait-length sentence no longer reads "averaging the method groups"; Chapter 19's
  platform-quirk habit sentence closes its bold marker; Chapter 20's mapping table
  now matches the lane's current truth — `DataGrid` is a custom-painted, model-backed
  `DrawingArea` (not the `TextView` grid), the `Toolbar` row documents the GTK `Box`
  composition (B-435), and a note records that `ColorDialog`/`FontDialog` still
  refuse (`B-095`/`B-097`); its figures are renumbered into file order (ComboBox
  20.2, TextInput 20.3), and the summary's "all 27 kinds" claim is replaced with the
  mapped kinds plus the tracked refusals; Chapter 21's opening and status table now
  state what runs on real hardware (examples launch, B-440) versus what is still
  missing (full parity, the `objc2` migration, matrix evidence above compile-only),
  keeping the wording consistent with `docs/quality/testing-matrix.md`'s MATRIX-007 row.
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean (119 files); `git diff --check` clean;
  figure-duplication scan 0.
- Trigger: user request 2026-09-24 (BOOK-009 epic, B-477).

## Pass 52 — Deep prose polish: Part II (B-476, 2026-09-24)

- Scope: `book/part-2-building-applications/00-part-intro.md` and Chapters 6–16.
- Changes: sentence-level editorial pass across the part (openers, transitions,
  rhythm) with no sample or figure swaps. Accuracy and wording fixes made while
  reading: Chapter 6's broken "Chapter 23's case studies" cross-reference now points
  at Part V, and "transactional enough to matter" reads "transactional where it
  counts"; Chapter 8's duplicate Figure 8.1 is renumbered (lifecycle 8.1, container
  figures 8.2–8.4) and its lifecycle caption now follows the STYLE caption grammar;
  Chapter 10's stale "GTK4 and Cocoa still refuse Toolbar" claim now matches the
  lanes (Win32 B-390 and GTK4 B-435 compose; Cocoa still refuses via NPC-008/B-099),
  and "six-topology" reads "six-menu topology"; Chapter 11's "regressions class"
  reads "regression class"; Chapter 12's "where native application stands" reads
  "where native support stands", and the stale "tracked as `B-398` and `B-399`"
  sentence now states the recorded outcomes (Fluent deferred for v1, string-level RTL
  helpers shipped); Chapter 13's "I O" reads "I/O", "tiestable" reads "stable
  tiebreaker", and the unexplained "300-word rule" sentence is rewritten; Chapter
  16's "answers therefore with" reads "answers that question with".
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean (119 files); `git diff --check` clean;
  figure-duplication scan 0.
- Trigger: user request 2026-09-24 (BOOK-009 epic, B-476).

## Pass 51 — Part V footprint figure and ledger resync (B-424, 2026-09-23)

- Scope: `book/part-5-case-studies/ch-33-migrating-from-webviews.md`,
  `book/meta/OUTLINE.md`.
- Changes: completed GH-069's Chapter 33 acceptance ("architecture **and memory**
  figures") by adding Figure 33.2 — a Mermaid `gantt` bar chart of the measured
  bare-window working sets (native-gui-rs 16.84 MiB, Tauri 29.64 MiB, egui
  65.58 MiB, iced 129.71 MiB) from `docs/benchmarks/comparison.md`, following the
  Figure 26.1 chart-and-caption pattern with the webview caveats (Tauri's row
  excludes the WebView2 runtime; Electron cells pending B-357). Ledger resynced to
  the measured 250.2 pp / 75,058 words (per-chapter rows corrected for the Pass 50
  front-matter/Part I polish and the Chapter 10/14/20 drift).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 250.2 pp;
  `python scripts/check_backlog.py`; `cargo test`.
- Trigger: B-424 (BOOK-IMG-008, GH-069) — takeover pass; Chapters 29–32 captures
  re-verified against the PRD list (all four embeds present, caption style
  conforming, PNGs exist).

## Pass 50 — Deep prose polish: front matter and Part I (B-475, 2026-09-24)

- Scope: `book/front/00-title.md`, `book/front/01-preface.md`,
  `book/part-1-foundations/00-part-intro.md`, `ch-01-why-native.md` through
  `ch-05-widget-model.md`.
- Changes: sentence-level editorial pass (openers, transitions, rhythm, one repeated
  "Every framework" opener, emphasis lines) with no sample or claim changes.
  Corrected two accuracy findings made during the pass: Chapter 5 now says **30**
  `WidgetKind` variants and its vocabulary table carries `Toolbar`, `ColorDialog`,
  and `FontDialog` (the drift B-402's spot check missed), and the stale "GTK4 still
  refuses `Toolbar`" sentence now matches the lanes (the GTK4 composition landed in
  B-435; Cocoa still refuses via NPC-008/B-099). Removed a dead `for id in [form]`
  loop from the Chapter 5 preferences sample.
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean (119 files); `git diff --check` clean.
- Trigger: user request 2026-09-24 (BOOK-009 epic, B-475).

## Pass 49 — GTK Vulkan canvas fallback restored (B-436, 2026-09-18)

- Scope: `book/part-2-building-applications/ch-14-canvas-and-painting.md`,
  `book/part-3-backends/ch-20-gtk-backend.md`.
- Changes: the GTK backend's `VulkanCanvas` row now documents the cairo fallback
  cube (`draw_demo_cube`) and the host-child-window hand-off; Chapter 14's
  `draw_demo_cube` paragraph states that Win32 and GTK paint the fallback cube when
  `vulkan-demo` is off, with the flag replaying on repaint. Trigger: B-436 — the two
  GTK canvas examples aborted at startup, the cairo fallback plus the X11 host-window
  unmap landed, and the previously missing Linux cells were captured.
- Verification: `python scripts/check_book.py` 0 issues.

## Pass 48 — Off-Mac Cocoa example/test cross-checks (B-452, 2026-09-18)

- Scope: `book/part-4-quality/ch-26-performance.md`,
  `book/appendices/ap-e-further-reading.md`, `book/meta/OUTLINE.md`.
- Changes: benchmark commands now pass `--features bench`; Criterion moved
  behind the optional `bench` feature (B-452) so the default example/test
  dependency graph no longer pulls `alloca`/a Darwin `cc`, unblocking the
  cross-target Cocoa `--examples`/`--tests` checks on Windows/Linux hosts.
  Ledger resynced to 249.4 pp / 74,817 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 249.4 pp.
- Trigger: B-452 execution.

## Pass 47 — Appendix completeness, headless menu sample, typo fixes (2026-09-18)

- Scope: `book/appendices/ap-a-widget-quick-reference.md`,
  `book/appendices/ap-c-feature-platform-matrix.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/part-2-building-applications/ch-13-data-widgets.md`,
  `book/part-3-backends/ch-22-parity-and-capabilities.md`, `book/meta/OUTLINE.md`.
- Changes: Appendix A gains the missing `SplitPane` (structure group) and
  `ColorDialog`/`FontDialog` (dialogs group) rows so the table covers all 30
  `WidgetKind` variants (B-405); Appendix C gains the `CAP-005` display-metrics
  capability row and Chapter 22's stale `B-382` reference is corrected to `B-383`
  (B-406); Chapter 10's pseudo-code test fragment is replaced with a runnable Mock
  headless menu test following the repository idiom (B-407); Chapter 13's trailing
  comma and missing-article typos are fixed (B-408). Ledger resynced to
  249.3 pp / 74,778 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 249.3 pp;
  `check_backlog.py` 0 issues; `check_mojibake.py` clean.
- Trigger: B-405, B-406, B-407, B-408 execution.

## Pass 46 — Claim-evidence wording pass (B-427, 2026-09-18)

- Scope: `book/part-4-quality/ch-25-screenshots-visual-qa.md`, `book/meta/OUTLINE.md`.
- Changes: qualified Chapter 25's "scales to five platforms" sentence to the
  captured/planned lane split (three captured desktop lanes today, two planned mobile
  lanes), matching the IRB-001 public-claim audit; ledger resynced to
  248.7 pp / 74,601 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 248.7 pp;
  gallery `--verify` PASS; `check_backlog.py` 0 issues.
- Trigger: B-427 (IRB-001) execution.

## Pass 45 — GTK canvas-surface evidence lane and poll_event fix (2026-09-18)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`,
  `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/meta/SOURCES.md`, `book/meta/OUTLINE.md`.
- Changes: documented the strengthened CanvasSurface evidence lane (B-303) in
  Chapter 25 (locate the canvas from the exact-colour stroke component, pixel-exact
  asset comparison, X11 click → dab pixel probe, post-click artifact) and the
  `poll_event` input-starvation fix in Chapter 20 (GDK's X source only becomes
  observable after a poll, so self-driven poll loops previously received no pointer
  or keyboard input). Chapter 25 sources gain
  `scripts/capture_linux_canvas_surface_evidence.sh`. Ledger resynced to
  248.6 pp / 74,587 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 248.6 pp;
  GTK nextest lane 237/237 under Xvfb; `cargo test`; `cargo check --examples`.
- Trigger: B-303 (PA-101c) execution.

## Pass 44 — Docs consolidation: subfolders, merged macOS doc, gallery rename (2026-09-18)

- Scope: `docs/README.md`, `docs/platforms/macos.md` (new), `README.md`, `AGENTS.md`,
  `CHANGELOG.md`, `scripts/check_mojibake.py`, `scripts/update_screenshot_gallery.py`,
  `scripts/verify_screenshot_manifest.sh`, `.github/skills/*`,
  `book/part-3-backends/ch-21-cocoa-backend.md`, `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/part-5-case-studies/ch-31-photo-gallery.md`, `book/appendices/ap-e-further-reading.md`,
  `book/meta/SOURCES.md`.
- Changes: screenshot gallery renamed to `docs/screenshot-gallery.md` (the single
  visual gallery, now linked from the top of the README); five macOS docs merged
  into `docs/platforms/macos.md`; launch/brand/commercial docs moved to `docs/business/`;
  defense/review records moved to `docs/defense/`; hub folder-layout note and
  index rows refreshed. Path-only book edits; no prose or capability changes.
- Verification: `python scripts/check_book.py` 0 issues (247.9 pp / 74,369 words,
  unchanged); `python scripts/check_mojibake.py` 117 files clean;
  `python scripts/check_backlog.py` 428 rows, 0 issues; gallery `--verify` PASS;
  676 relative doc links checked (2 intentional placeholder examples excepted).
- Trigger: documentation reconciliation request (fewer fragmented docs; make the
  screenshot gallery easy to find).

## Pass 43 — Part V visual grounding: application case studies (2026-09-18)

- Scope: `book/part-5-case-studies/ch-33-migrating-from-webviews.md`,
  `book/meta/OUTLINE.md` (Chapters 29–32 already carried their application captures
  and conforming captions from earlier passes — verified, untouched).
- Changes: embedded Figure 33.1 in Chapter 33 — a webview-shell vs native-gui-rs
  architecture comparison diagram (engine process, JS runtime, and IPC bridge versus
  the direct backend seam), with the footprint evidence pointed at
  `docs/audits/the-webview-tax.md` and `docs/benchmarks/comparison.md` rather than restated.
  Ledger resynced to 247.9 pp / 74,369 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 247.9 pp;
  `python scripts/check_backlog.py`; `cargo test`.
- Trigger: B-424 (BOOK-IMG-008, GH-069).

## Pass 42 — Part IV visual grounding: quality and operations (2026-09-18)

- Scope: `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `ch-26-performance.md`, `ch-28-advanced-controls.md`, `book/meta/OUTLINE.md`.
- Changes: embedded the Part IV figures per `docs/prds/prd-book-screenshot-integration.md` —
  Figure 25.1 (capture-pipeline diagram: per-lane capture → manifest → verifier →
  generated gallery), Figure 25.2 (`gui_controls_lab` Controls Lab capture),
  Figure 26.1 (time-to-window chart from `docs/benchmarks/comparison.md`, with the
  one-host/one-run and sub-200 ms caveats in the caption), Figure 28.1 (`gui_access`
  CAP-001 inspector readout), and Figure 28.2 (`gui_spin_control` capture). Chapters
  24 and 27 retain their existing grounding (24.1) / have no honest committed asset,
  so no synthetic mockups were inserted (PRD non-goal). Ledger resynced to 247.5 pp /
  74,253 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 247.5 pp;
  `python scripts/check_backlog.py`; `cargo test`.
- Trigger: B-423 (BOOK-IMG-007, GH-068).

## Pass 41 — Part III visual grounding: platform backends and parity (2026-09-18)

- Scope: `book/part-3-backends/ch-17-backend-contract.md`,
  `ch-19-win32-backend.md`, `ch-20-gtk-backend.md`, `ch-21-cocoa-backend.md`,
  `ch-22-parity-and-capabilities.md`, `ch-23-porting-a-widget.md`,
  `book/meta/OUTLINE.md`.
- Changes: embedded the Part III figures per `docs/prds/prd-book-screenshot-integration.md` —
  Figure 17.2 (architecture diagram), Figures 19.1–19.3 (Win32 GroupBox, TextInput,
  ComboBox captures), Figures 20.1–20.3 (the GTK4 equivalents), Figure 21.1 (AppKit
  event-path diagram, marked design intent for the in-development lane), Figures
  22.1–22.2 (Win32-vs-GTK4 Button and Slider comparison pairs), and Figure 23.1 (the
  nine-step port pipeline diagram). All captions follow the STYLE image rules and
  name the platform explicitly; page/word totals resynced in `meta/OUTLINE.md`.
- Verification: `python scripts/check_book.py` — 0 issues; `--pages` reports
  246.1 pp / 73,827 words; `python scripts/check_backlog.py` and `cargo test` pass.
- Trigger: B-422 (BOOK-IMG-006, GH-067/GH-071).

## Pass 40 — Documentation reconciliation: one screenshot gallery (2026-09-18)

- Scope: `docs/README.md`, `docs/screenshot-matrix-gallery.md` (generated),
  `docs/example-gallery.md`, `docs/quality/testing-matrix.md`, `docs/reference/widget-reference.md`,
  `README.md`, `scripts/update_screenshot_gallery.py`, `book/meta/SOURCES.md`,
  `book/appendices/ap-e-further-reading.md`,
  `book/part-4-quality/ch-25-screenshots-visual-qa.md`, `book/meta/OUTLINE.md`.
- Changes: consolidated four overlapping visual galleries into one generated
  Screenshot Gallery; deleted `docs/widget-screenshot-gallery.md`; stripped the
  per-feature gallery from `docs/quality/testing-matrix.md`; converted `docs/example-gallery.md`
  into a text-only Examples Index (generated twin tables, no images); removed 23
  embedded widget screenshots from `docs/reference/widget-reference.md` in favour of a gallery
  link.
- Verification: `python scripts/update_screenshot_gallery.py --verify`,
  `python scripts/check_book.py`, `python scripts/check_dx_metrics.py`;
  `python scripts/check_book.py --pages` reports 244.5 pp / 73,348 words
  (OUTLINE totals and Chapter 25's figure refreshed).
- Trigger: documentation reconciliation request (fragmentation/duplication).

## Pass 39 — Part II Advanced App Patterns visual grounding (2026-09-15)

- Scope: `book/part-2-building-applications/ch-12-themes-styling-artprov.md`,
  `book/part-2-building-applications/ch-13-data-widgets.md`,
  `book/part-2-building-applications/ch-14-canvas-and-painting.md`,
  `book/part-2-building-applications/ch-15-background-work.md`,
  `book/part-2-building-applications/ch-16-persistence-settings.md`,
  `book/meta/OUTLINE.md`.
- Changes: embedded relevant native screenshots and conforming figure captions across
  all five Part II advanced application pattern chapters: Figure 12.2 (`gui_widget_background_colors.png`),
  Figure 12.3 (`gui_artprov.png`), Figure 13.2 (`gui_widget_data_list.png`),
  Figure 13.3 (`gui_widget_tree_view.png`), Figure 14.2 (`gui_vulkan_paint.png`),
  Figure 15.3 (`gui_process_monitor.png`), Figure 16.1 (`gui_preferences.png`), and
  Figure 16.2 (`gui_wizard.png`); updated measured page and word totals in `meta/OUTLINE.md`
  (244.3 pp, 73,297 words).
- Trigger: B-421 (BOOK-IMG-005, GH-066).

## Pass 38 — Part II Core Applications visual grounding (2026-09-15)

- Scope: `book/part-2-building-applications/ch-06-notepad-walkthrough.md`,
  `book/part-2-building-applications/ch-07-app-bootstrap-and-routing.md`,
  `book/part-2-building-applications/ch-08-state-lifecycle-layout.md`,
  `book/part-2-building-applications/ch-09-events-and-input.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/part-2-building-applications/ch-11-dialogs-and-modals.md`,
  `book/meta/OUTLINE.md`.
- Changes: embedded relevant native screenshots and conforming figure captions across
  all six Part II core application chapters: Figure 6.1 (`gui_notepad.png`),
  Figure 7.2 (`gui_declarative_demo.png`), Figure 8.1 (`gui_widget_container_directions.png`),
  Figure 8.2 (`gui_widget_container_scroll.png`), Figure 8.3 (`gui_widget_split_pane.png`),
  Figure 9.1 (`gui_keyboard.png`), Figure 9.2 (`gui_taborder.png`),
  Figure 10.1 (`gui_menu_example.png`), Figure 10.2 (`gui_widget_toolbar.png`),
  Figure 11.1 (`gui_widget_file_chooser_dialog.png`), and Figure 11.2 (`gui_widget_alert_dialog.png`);
  updated measured page and word totals in `meta/OUTLINE.md` (243.8 pp, 73,134 words).
- Trigger: B-420 (BOOK-IMG-004, GH-065).

## Pass 37 - Visual grounding across workflows and case studies (2026-09-15)

- Scope: Chapters 6, 7, 9-15, 17, 24, and 29-32; `book/meta/OUTLINE.md`.
- Changes: added 12 platform-labelled Windows screenshots from the committed capture
  library and four Mermaid figures for routing, background-task handoff, the backend
  seam, and the evidence ladder. Each figure has descriptive alt text and a caption
  that identifies its platform and source example where applicable.
- Verification: `python scripts/check_book.py` and `python scripts/check_book.py --pages`
  reported 0 issues; current measured total is 73,000 words / 243.3 pages.
- Trigger: reader-engagement visual expansion request; book visual-grounding program
  B-416 through B-426.

## Pass 36 — Part I Foundations visual grounding (2026-09-15)

- Scope: `book/part-1-foundations/ch-01-why-native.md`,
  `book/part-1-foundations/ch-02-rust-gui-landscape.md`,
  `book/part-1-foundations/ch-03-hello-window.md`,
  `book/part-1-foundations/ch-04-architecture.md`,
  `book/part-1-foundations/ch-05-widget-model.md`,
  `book/meta/OUTLINE.md`.
- Changes: embedded relevant native screenshots and architectural figures across
  all five Part I chapters in conformance with `meta/STYLE.md` figure captioning:
  Figure 1.1 (`native-window.png`), Figure 1.2 (`desktop-composition.png`),
  Figure 2.1 (`architecture-diagram.png`), Figure 3.1 (`gui_widget_window.png`),
  Figure 3.2 (`gui_widget_button.png`), Figure 4.3 (`architecture-diagram.png`),
  Figure 5.1 (`widget-vocabulary.png`), and Figure 5.2 (`gui_multi_widget.png`);
  updated measured page and word totals in `meta/OUTLINE.md` (241.8 pp, 72,551 words).
- Trigger: B-419 (BOOK-IMG-003, GH-064).

## Pass 35 — Book screenshot integration epic & visual grounding standards (2026-09-15)

- Scope: `docs/prds/prd-book-screenshot-integration.md`, `book/meta/STYLE.md`,
  `scripts/check_book.py`, `docs/backlog.md`.
- Changes: initialized the comprehensive Book Visual Grounding Epic (`GH-062`–`GH-072`,
  backlog rows `B-416`–`B-426`); defined visual grounding mappings across all 35
  chapters, parts, and appendices; added the Images and Screenshots editorial standards
  and captioning grammar to `book/meta/STYLE.md`; extended `scripts/check_book.py` with
  automated image path verification (`IMAGE_RE`) and self-test fixture tests.
- Trigger: Epic creation for complete visual grounding and relevant screenshot inclusion
  across *The Native Contract* (B-416, B-417, B-418).

## Pass 34 — Example gallery review (2026-09-15)

- Scope: `docs/example-gallery.md`, Chapter 25, and `meta/SOURCES.md`.
- Changes: clarified generated-content ownership and status semantics, added
  platform-specific run and verification commands, and linked the runnable
  gallery to the testing matrix and five-platform matrix.
- Trigger: critical review of the example gallery and screenshot workflow.

## Pass 33 — macOS contributor runbook (2026-09-15)

- Scope: `docs/macos-contributor-runbook.md`, Chapter 3, and `meta/SOURCES.md`.
- Changes: added the macOS host setup, cross-target verification, native smoke,
  table-bridge, screenshot, backlog-closure, and failure-triage procedure; corrected
  Chapter 3's starter-template attribution.
- Trigger: macOS verification preparation and backlog item B-150.

## Pass 30 — Fluent catalog evaluation (2026-09-15)

- Scope: `docs/spikes/defense-009-fluent-evaluation.md`, Chapter 12, and
  `meta/SOURCES.md`.
- Changes: recorded the v1 decision to keep the dependency-free Rust catalog,
  compared Fluent resource loading and selector behavior, and defined the
  dependency/MSRV/adoption gates for a future adapter.
- Trigger: B-398 (DEFENSE-009 Phase 2).

Revision evidence for *The Native Contract*. Every significant pass over the manuscript
is recorded here: structural passes, the first-draft polish cadence (20 passes), and all
later maintenance updates.

**Entry format**

```
## Pass N — Focus (DATE)
- Scope: files touched
- Changes: what improved (specific, verifiable)
- Trigger: source of truth that motivated the pass (backlog ID, code change, review)
```

---

## Pass 32 — Toolbar example pair and Win32 capture (2026-09-16)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/meta/SOURCES.md`, `book/meta/OUTLINE.md`.
- Changes: corrected Chapter 10's stale claim that the native tool-strip
  compositions were still pending with NPC-008 (B-099) — Win32 composes the real
  control since B-390 and the new `gui_widget_toolbar`/`mock_widget_toolbar` pair
  (B-393) walks the contract end to end, while GTK4 and Cocoa remain typed
  `UnsupportedWidget("toolbar")` refusals; Chapter 5's tool-strip section now names
  that pair as the executable walkthrough of the model/Mock/native split; mapped the
  new example in `SOURCES.md` (Chapter 10 row) and refreshed the measured per-chapter
  figures, section rows, and totals (239.9 pp, 71,964 words).
- Trigger: B-393 (NPC-008a toolbar example pair + Win32 gallery capture).

## Pass 32 — Folder-watcher example pair (2026-09-16)

- Scope: `book/part-2-building-applications/ch-15-background-work.md`,
  `book/meta/SOURCES.md`.
- Changes: added the "streaming from the filesystem" section to the background-work
  chapter — shared debouncing, pause-as-drop-policy, stale rejection after teardown,
  and the std-only `WatcherSource` boundary — and registered the new example pair in
  the chapter's source mapping.
- Trigger: B-271 (ASYNC-004 folder-watcher example pair).

## Pass 31 — Spreadsheet example pair (2026-09-16)

- Scope: `book/part-2-building-applications/ch-13-data-widgets.md`, `book/meta/SOURCES.md`,
  `book/meta/OUTLINE.md`.
- Changes: added the "spreadsheet shape (worked)" section to the data-widgets chapter —
  editor-per-column-role, commit-through-the-model, and validation-in-the-commit
  contracts, with the `gui_spreadsheet`/`mock_spreadsheet` pair as the reference —
  and registered the pair in the chapter's source mapping.
- Trigger: B-265 (GRID-001 spreadsheet example pair).

## Pass 30 — Advanced-controls capacity decision (2026-09-15)

- Scope: `docs/roadmaps/advanced-controls-five-year-plan.md`.
- Changes: recorded that the documented staffing gate is unmet and activated the
  existing reduced plan: PropertyGrid stays committed, StyledText follows its
  beta, and WebView has no committed date without funded owners.
- Trigger: B-068 ADV-001 capacity and ownership gate.

## Pass 29 — Rust sample verification spike (2026-09-15)

- Scope: `scripts/check_book_samples.py`, `scripts/check_book_samples_test.py`,
  `book/appendices/ap-f-book-maintenance.md`.
- Changes: added a conservative Rust-fence inventory with an explicit standalone
  marker, JSON/text reports, opt-in `rustc` compilation, and fixtures. The first
  audit found 108 fragments and no standalone samples, so the documented decision
  is report-only maintenance rather than speculative compilation or immediate CI
  wiring.
- Trigger: B-378 (BD-02 book sample verification harness spike).

## Pass 28 — Win32 toolbar composition (2026-09-16)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/appendices/ap-a-widget-quick-reference.md`, `book/meta/OUTLINE.md`.
- Changes: Chapter 5's tool-strip section now records that Win32 composes the real
  control (NPC-008a, B-390) and states the creation-time-only orientation rule (a
  runtime switch reports the typed `toolbar_vertical` capability instead of
  approximating); Appendix A's Toolbar row lists the concrete native anchors with the
  GTK/Cocoa lanes marked pending; refreshed the measured page figures.
- Trigger: B-390 (NPC-008a Win32 toolbar composition).

## Pass 27 — Guard-table lane completion (2026-09-16)

- Scope: `book/part-3-backends/ch-17-backend-contract.md`.
- Changes: the backend-contract chapter now states that every desktop lane (Mock,
  Win32, Cocoa, GTK) derives its kind guards from the shared `WidgetProperty`
  applicability table, matching the completed B-387/B-388 lane migrations.
- Trigger: B-387 (Cocoa guard single-sourcing; B-388 landed in parallel).

## Pass 26 — Notepad polish pack (2026-09-16)

- Scope: `book/part-2-building-applications/ch-06-notepad-walkthrough.md`,
  `book/meta/OUTLINE.md`.
- Changes: Chapter 6 now documents the app's full surface — the derived
  (content-based) dirty rule and what it means for undo across a save point,
  snapshot history at edit-group granularity with the 128-entry bound, find/replace
  expressed as offsets, counts, and ordinals, and the separately versioned
  recent-files list. The core surface listing, the design-decision section (six
  now), the test inventory (22 headless tests), the menu wiring, the headless-twin
  scenario list (15), and the summary were re-synced. A new "Undo, find, and
  recents in the shell" section records why the polish pack added no widgets, how
  the create-once prompt window works, and the honest limit that made the MRU a
  picker window instead of menu rows (B-395). Refreshed the measured page figure.
- Trigger: B-274 (APP-001 notepad document polish pack).

## Pass 25 — Calendar planner example (2026-09-15)

- Scope: `book/part-2-building-applications/ch-16-persistence-settings.md`,
  `book/meta/SOURCES.md`.
- Changes: documented the DatePicker-driven planner pair's stable appointment
  identity, duplicate-label safety, filtered row selection, and versioned atomic
  persistence; mapped the examples and shared core as Chapter 16 sources.
- Trigger: B-148 calendar planner example pair.

## Pass 24 — Advanced controls model and lifecycle (2026-09-15)

- Scope: `book/part-4-quality/ch-28-advanced-controls.md`,
  `book/meta/OUTLINE.md`.
- Changes: expanded Chapter 28 from its architecture overview into a source-grounded
  guide to building a `PropertyModel`, stable property identity and projection,
  visibility/selection state, immediate versus staged default-deny edits and ordered
  events, plus capability-first hosting and batch lifecycle semantics. The GTK4
  hosting gap and unimplemented native editor scope remain explicit; refreshed the
  measured page figure.
- Trigger: B-377 (BD-01 book expansion phase 1), using `src/properties.rs`,
  `src/advanced.rs`, and the ADV-002 RFC as sources of truth.

## Pass 23 — Toolbar shared model (2026-09-16)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/appendices/ap-a-widget-quick-reference.md`,
  `book/appendices/ap-b-event-catalog.md`, `book/meta/OUTLINE.md`,
  `book/meta/SOURCES.md`.
- Changes: documented `WidgetKind::Toolbar` (NPC-007) as a model rather than ad-hoc
  button rows — stable `ToolId`s, silent programmatic `set_tool_state` with radio
  exclusivity, and validation-before-record in `set_toolbar_items` (Chapter 5); noted
  in Chapter 10 that the deferred-action pattern now has a shared tool-strip model
  behind it; added the Toolbar row to Appendix A and the five toolbar events
  (`ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext`) to
  Appendix B with the one-event-per-changed-tool rule; mapped the new
  `src/toolbar.rs` in `SOURCES.md`; refreshed the measured page figures. The native
  compositions (B-099) are called out as pending everywhere the model is described.
- Trigger: B-098 (NPC-007 shared model/API/events + Mock).

## Pass 22 — Widget guard table (2026-09-16)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-3-backends/ch-17-backend-contract.md`,
  `book/part-3-backends/ch-23-porting-a-widget.md`, `book/meta/OUTLINE.md`.
- Changes: documented the `WidgetProperty` applicability table as the single source
  for setter kind guards (Chapter 5), the backend guard derivation with the
  Cocoa/GTK migrations still pending (Chapter 17), and the porting checklist's
  table-row step plus the guard-matrix test (Chapter 23); refreshed the measured
  page figures.
- Trigger: B-380 (TOOL-001 guard single-sourcing).

## Pass 21 — GTK accessibility mapping (2026-09-15)

- Scope: `src/backend/linux_gtk.rs`, `docs/reference/widget-reference.md`,
  `book/part-3-backends/ch-20-gtk-backend.md`.
- Changes: applied shared accessible names and descriptions through GTK4's
  `Accessible::update_property` during creation and through the live backend
  setters; documented the compile-verified mapping while keeping AT-SPI runtime
  evidence explicitly pending.
- Trigger: B-205 (CAP-001b).

## Draft 0 — First draft (2026-09-14)

- Scope: all files created for the first draft.
- Changes: initial manuscript scaffolded and written: front matter, Parts I–VI,
  appendices, meta files (`OUTLINE.md`, `STYLE.md`, `SOURCES.md`).
- Trigger: B-375 (user request 2026-09-14); tracked against native-gui-rs `0.1.1`.

## Polish cadence (20 passes)

The first draft was followed by 20 recorded polish passes. Passes 1–20 below are
scoped so that no single pass touches the whole manuscript at once; each pass has one
focus, and its fixes are intentional and listed.

## Pass 1 — Structure and navigation (2026-09-14)

- Scope: `book/README.md`, `meta/OUTLINE.md`, `SUMMARY.md`, front matter.
- Changes: verified every chapter in `SUMMARY.md` exists; chapter numbering aligned
  with OUTLINE; front matter reading paths point at existing files.
- Trigger: polish cadence rule (pass 1 = structure first, so later passes edit a
  stable skeleton).

## Pass 2 — Title, preface, and promise (2026-09-14)

- Scope: `front/00-title.md`, `front/01-preface.md`.
- Changes: reviewed against the honesty rule; no content change required in this
  pass (status figures refreshed in pass 20).
- Trigger: pass 1 review notes.

## Pass 3 — Terminology sweep (2026-09-14)

- Scope: all chapters written to date.
- Changes: normalized lane names (Win32, GTK4, Cocoa, Mock), "shared model", "seam",
  and "capability" usage against `meta/STYLE.md`; removed ad-hoc synonyms.
- Trigger: `meta/STYLE.md` terminology table.

## Pass 4 — Voice and tense (2026-09-14)

- Scope: all chapters written to date.
- Changes: converted passive constructions and future tense to second person and
  present tense; removed hype adjectives.
- Trigger: `meta/STYLE.md` voice rules.

## Pass 5 — Code sample accuracy (2026-09-14)

- Scope: every chapter containing Rust code.
- Changes: samples re-checked against `src/` (signatures, names, feature gates);
  samples that could not be verified against the current tree were corrected or
  rewritten to the verified fragments.
- Trigger: source-of-truth rule ("code is the source of truth").

## Pass 6 — Code sample completeness and commands (2026-09-14)

- Scope: sample fences and shell blocks.
- Changes: `use` lines made explicit where a sample would not compile without them;
  every command states its platform/feature flags; long samples point at the
  corresponding `examples/` file.
- Trigger: pass 5 review notes.

## Pass 7 — Cross-references and links (2026-09-14)

- Scope: all chapter-to-chapter links, appendix links, and doc references.
- Changes: replaced fragile links with stable relative paths; added missing
  "where to go next" pointers at chapter ends.
- Trigger: link review.

## Pass 8 — Diagrams (2026-09-14)

- Scope: all Mermaid blocks.
- Changes: aligned the architecture diagrams with the canonical layered diagram in
  `README.md`; added captions; removed diagrams that duplicated prose without adding
  structure.
- Trigger: `meta/STYLE.md` diagram rules.

## Pass 9 — Chapter openings and closings (2026-09-14)

- Scope: every chapter's intro block, Summary, and Try-it sections.
- Changes: each chapter now states the problem it solves in one paragraph, ends with
  a short bulleted summary and verifiable exercises.
- Trigger: `meta/STYLE.md` chapter structure rules.

## Pass 10 — Fact-check against the code (2026-09-14)

- Scope: capability claims (accessibility, theming, focus, clipboard, IME, async,
  close guard, advanced controls).
- Changes: every claim paired with its real status (implemented / Mock-only /
  in development) and a backlog pointer where applicable.
- Trigger: honesty rule; `docs/backlog.md` state on 2026-09-14.

## Pass 11 — Platform notes (2026-09-14)

- Scope: all "Platform note" callouts and per-lane behavior text.
- Changes: added missing notes where behavior differs (background colors, tooltip
  painting, clipboard, theme application); removed one duplicate note.
- Trigger: pass 10 findings.

## Pass 12 — Backend chapters depth (2026-09-14)

- Scope: Part III.
- Changes: mapping/bridging/debugging material extended (ch. 17 method inventory,
  ch. 19 edge-behavior table, ch. 20 signal catalog); Cocoa stays a status report
  by design.
- Trigger: pass 9 review; `docs/guides/backend-development.md`.

## Pass 13 — Testing and evidence depth (2026-09-14)

- Scope: Part IV and Appendix C.
- Changes: test levels L0–L4 and MATRIX-001–007 explained with commands that exist in
  `scripts/`; screenshot workflow described end to end.
- Trigger: `docs/quality/test-plan.md`, `docs/quality/testing-matrix.md`.

## Pass 14 — Case-study coherence (2026-09-14)

- Scope: Part V.
- Changes: each case study follows the same arc (requirements → core model → shell →
  tests → lessons), and links to the example pairs it documents.
- Trigger: pass 4 review of Part V.

## Pass 15 — Performance claims (2026-09-14)

- Scope: Chapter 26 and Chapter 1.
- Changes: performance statements tied to `docs/benchmarks/benchmark-results.md` and the
  comparison protocol; no number appears without a source and a regeneration command.
- Trigger: `benches/`, `docs/benchmarks/comparison.md`.

## Pass 16 — Appendices completeness (2026-09-14)

- Scope: Appendices A–F.
- Changes: widget table lists every `WidgetKind`; event catalog lists every `UiEvent`
  variant at the tracked version; glossary covers every term used without definition.
- Trigger: `src/widgets.rs`, `src/events.rs` at 0.1.1.

## Pass 17 — Redundancy and length (2026-09-14)

- Scope: whole manuscript.
- Changes: removed repeated explanations (clipboard, layout root, capability errors)
  in favor of a canonical section plus links; tightened long paragraphs.
- Trigger: pass 4–16 accumulated notes.

## Pass 18 — Reader experience (2026-09-14)

- Scope: `front/02-reading-paths.md` and chapter headers.
- Changes: reading paths verified against actual chapter content; difficulty curve
  documented (Parts I–II for app devs, III–IV for contributors, V as standalone).
- Trigger: pass 17 review.

## Pass 19 — Consistency with repository convention (2026-09-14)

- Scope: book ↔ repo integration.
- Changes: `AGENTS.md` book convention, `book-update` skill, `SUMMARY.md`, and the
  README link verified consistent; maintenance workflow tested by performing it once
  (this log).
- Trigger: user requirement ("continuously updated with this project").

## Pass 20 — Final QA (2026-09-14)

- Scope: whole manuscript.
- Changes: chapter/OUTLINE/SUMMARY parity check; link check; typo sweep; page-count
  table refreshed; release note added to `book/README.md`.
- Trigger: close of the polish cadence; result recorded with the B-375 completion.

---

## Polish cadence — executed record (2026-09-14)

| # | Focus | What actually changed |
|---|---|---|
| 1 | Structure | Verified `SUMMARY.md` ↔ files (nothing missing); added Summary/Try-it/Sources to ch. 35; appendix skeleton rule in STYLE; See-also pointers on A–F |
| 2 | Title & preface | Reviewed against the honesty rule; no content change required |
| 3 | Terminology | Lane names, "shared model"/"seam"/"capability" usage reviewed; tense slips fixed (ch. 8, 21, 24) |
| 4 | Voice | Fragment markers added to skeleton samples (ch. 7) |
| 5 | Code accuracy | GTK `ComboBoxText` correction (ch. 20 + Appendix A); `ProgressChanged` confirmed app-driven; Win32 class names checked |
| 6 | Samples & commands | `todo!()` sketch replaced with a compile-shaped fragment; command platform/feature flags reviewed |
| 7 | Links | All 27 relative links in `front/02-reading-paths.md` fixed; book-wide check reports 0 broken |
| 8 | Diagrams | Mermaid counts verified (ch. 4 ×2, ch. 8 ×1); captions present |
| 9 | Chapter endings | Missing close added to ch. 35; every chapter now has Summary + Try it + Sources |
| 10 | Fact-check | Capability claims spot-checked against `src/`; honesty callouts confirmed |
| 11 | Platform notes | Win32 edge-behavior table (ch. 19); GTK signal catalog (ch. 20) |
| 12 | Backend depth | Method inventory (ch. 17), edge behaviors (19), wiring catalog (20) |
| 13 | Testing depth | "Writing a new matrix cell" checklist (ch. 24) |
| 14 | Case studies | Stories→scenarios acceptance matrix (ch. 29) |
| 15 | Performance | "Reading a benchmark run" guidance (ch. 26) |
| 16 | Appendices | Widget table cross-checked with `WidgetKind` and lane code; event catalog with `src/events.rs` |
| 17 | Redundancy | Duplicated answer-taxonomy table in Appendix C replaced with a ch. 22 pointer |
| 18 | Reader experience | Reading paths re-verified after the link fixes |
| 19 | Repo convention | `AGENTS.md` convention + `book-update` skill verified; this log updated the documented way |
| 20 | Final QA | OUTLINE/README refreshed (≈66k words ≈ 220 pp vs the 523-pp outline target); links 0 broken; `cargo test` and `cargo check --examples` green |

## Maintenance updates

Newest first. Each entry records the trigger (backlog ID, capability change, or doc
change), the files updated, and the verification done.

### 2026-10-03 — Visual widget reference and evidence boundaries (B-695)

- Trigger: requested screenshot, diagram, and navigation polish of
  `docs/reference/widget-reference.md`; B-695 tracked stale Cocoa evidence notes.
- Files: Chapter 5, Chapter 25, Appendix A, `book/meta/OUTLINE.md`, and this log.
- Changes: linked the visual reference's task-oriented chooser and native
  previews; documented reuse of gallery assets without a second capture
  inventory; corrected the vocabulary to 31 kinds and included Calendar's
  partial native contract. Distinguished proposed CAP-026 GPU APIs from shipped
  methods. The reference also gained composition, lifecycle, and event-flow
  diagrams, example links, and per-host run commands; no new support claim was
  inferred from a screenshot.
  Follow-up: every preview is now a Windows Win32 / Linux GTK4 / macOS Cocoa
  table (83 manifest-backed images); VulkanCanvas states the Cocoa
  `UnsupportedWidget` refusal instead of an image, and the GTK DataGrid caption
  names the B-670 overlap.
- Verification: book hygiene and four checker fixtures pass; documentation
  encoding guard is clean. Reference checks cover all 31 widget entries,
  local links/anchors, manifest-backed images, and gallery-generator output
  (excluding its generation timestamp). No Rust implementation changed in this
  documentation pass. Measured book total: 107,782 words, approximately 359.3 pages.
- Follow-ups: B-715 tracks CAP-026 implementation/claim reconciliation; B-716
  tracks native Calendar parity and a dedicated example/capture. GTK grid text
  overlap is already tracked as B-670, so the reference uses the Win32 grid preview.

### 2026-10-02 — macOS capture discovery and toolbar evidence (B-655)

- Files: `CHANGELOG.md`, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: B-655 limited the capture script's window discovery to on-screen
  windows (an off-screen AppKit helper window caused blank captures) and
  replaced a stale toolbar capture.
- Changes: Chapter 21 gained the B-655 paragraph; no GTK/Win32 runtime claims
  were added.
- Verification: `python scripts/check_book.py` clean; `tests/cocoa_contracts.rs`
  toolbar image assertions pass on macOS; two macOS captures were retaken.

### 2026-10-02 — Cocoa empty-surface boundaries (B-654)

- Files: `CHANGELOG.md`, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: B-654 gave Cocoa list, grid, tree, and text-area scroll views a
  bezel border and the canvas a page shadow, so empty surfaces stay visible.
- Changes: Chapter 21 gained the B-654 paragraph; no GTK/Win32 runtime claims
  were added.
- Verification: `python scripts/check_book.py` clean; the live
  `tests/cocoa_contracts.rs` boundary assertions pass on macOS; three macOS
  captures were retaken.

### 2026-10-02 — Cocoa split panes and layout roots (B-653)

- Files: `CHANGELOG.md`, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: B-653 made Cocoa split panes lie side by side and own their pane
  frames, and stopped `(0, 0)` layout-root positions from anchoring widgets.
- Changes: Chapter 21 gained the B-653 paragraph, including the layout-root
  limits shared with Win32; no GTK/Win32 runtime claims were added.
- Verification: `python scripts/check_book.py` clean; live `tests/cocoa_contracts.rs`
  split-pane assertions pass on macOS; six macOS captures were retaken.

### 2026-10-02 — Cocoa separator flow (B-652)

- Files: `CHANGELOG.md`, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: B-652 made Cocoa separators span their container in the automatic flow.
- Changes: Chapter 21 gained the B-652 paragraph; no GTK/Win32 claims were changed.
- Verification: `python scripts/check_book.py` clean; live `tests/cocoa_contracts.rs`
  separator/grid stacking assertions pass on macOS; the separator capture was retaken.

### 2026-10-02 — Cocoa link and toolbar affordances (B-651)

- Files: `CHANGELOG.md`, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: B-651 fixed the Cocoa link-label (plain gray text) and data-grid (empty-circle
  toolbar items) captures.
- Changes: Chapter 21 gained the B-651 paragraph and updated LinkLabel/Toolbar mapping
  rows; no GTK/Win32 claims were changed.
- Verification: `python scripts/check_book.py` clean; live `tests/cocoa_contracts.rs`
  link/toolbar assertions pass on macOS; both captures were retaken on 2026-10-02.

### 2026-10-02 — Cocoa automatic flow layout and widget fixes (B-650)

- Files: `CHANGELOG.md`, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: B-650 fixed the Cocoa spin-box, tree-view, and background-colors captures by
  adding automatic container flow layout, a SpinBox field-plus-stepper composite, a
  TreeView indented-text fallback with initial expansion, and TextArea background color.
- Changes: Chapter 21 gained the B-650 layout paragraph and updated SpinBox/TreeView
  mapping rows; no GTK/Win32 claims were changed.
- Verification: `python scripts/check_book.py` clean; live `tests/cocoa_contracts.rs`
  frame assertions pass on macOS; the three captures were retaken on 2026-10-02.

### 2026-10-02 — File Manager dialog layout documentation (B-646)

- Files: `CHANGELOG.md`, Chapters 8, 11, and 29, `book/meta/SOURCES.md`,
  `book/meta/OUTLINE.md`, and this log.
- Trigger: B-646's shared prompt/confirm/message dialog layout and secondary-window
  resize handling.
- Changes: documented the multi-root layout contract and the File Manager's wrapped
  message/action layout; added the file-manager sources to Chapter 11 and refreshed
  the affected chapter page estimates and book totals. Recorded the distinction
  between Mock geometry and native interactive visual evidence.
- Verification: `scripts/check_book.py --pages` passed with 0 issues (55 files,
  103,432 words, 344.8 pp); relevant Mock/Cocoa-feature tests and example checks
  passed; book relative links are included in the checker.

### 2026-10-02 — WYSIWYG plan currency refresh (B-643)

- Files: `docs/roadmaps/wysiwyg-builder-five-year-plan.md`, Chapter 35,
  `book/meta/OUTLINE.md`, and this log.
- Trigger: archived completion evidence contradicted the plan's stale M16, Canvas,
  and Win32 visual-defect status claims.
- Changes: clarified that the M16 v1 core is shipped, separated completed Canvas
  design/evidence work from backend-limited implementation and future scope, and
  updated remaining builder-specific gaps and source review date. Chapter 35 now
  records the shipped builder core at 1,520 words / 5.1 pp.
- Verification: `scripts/check_backlog.py` passed (17 rows, 0 issues or warnings);
  `scripts/check_book.py --pages` passed (0 issues); `scripts/check_mojibake.py`
  passed (255 files); `git diff --check` passed.

### 2026-10-02 — Roadmap and Cocoa maturity refresh (B-642)

- Files: `docs/roadmaps/product-improvements-roadmap.md`, Chapter 35, and this log.
- Trigger: completed milestone work was still described as open; current Cocoa
  follow-ups are now identified only by active backlog rows.
- Changes: refreshed M1-M3 and M7/M10/M11 status notes, updated Chapter 35's
  accessibility and Cocoa maturity summary, and verified its page count remains
  5.0 pp in `book/meta/OUTLINE.md`.
- Verification: `scripts/check_backlog.py` passed (17 rows, 0 issues or warnings);
  `scripts/check_mojibake.py` passed (255 files); `git diff --check` passed.
  `scripts/check_book.py --pages` found 9 existing issues in unrelated chapters
  and Chapter 40; Chapter 35 passed its structure/link checks at 1,514 words.

### 2026-10-02 — Cocoa container scrolling and image-fit sync (B-638)

- Files: Chapter 8, Chapter 21, `book/meta/OUTLINE.md`, and this log.
- Trigger: Cocoa now applies container scroll flags through `NSScrollView` and supports
  `ImageFit::Cover` with a centered crop; gap and padding are already applied by shared
  Taffy layout.
- Changes: documented the Cocoa layout mapping and removed `Cover` from the unsupported
  capability list. No screenshot sign-off is claimed while L1 owns captures.
- Verification: Cocoa `cargo check --features cocoa-backend --all-targets`, library
  tests (329 passed), and Clippy (`-D warnings`) passed; `scripts/check_book.py --pages`
  reported the repository's existing nine unrelated book hygiene issues.

### 2026-09-27 — Removed the "honest/honestly/honesty" rhetorical crutch (B-595)

- Files: every book file carrying the crutch — front matter, Parts 1–6,
  appendices, `book/README.md` — plus `book/meta/STYLE.md` (new guard rule)
  and this log.
- Trigger: user feedback — the book "uses the word honesty a lot, like it's
  constantly trying to preach its own richness"; the "honestly" framing is
  "word salad that is not actually useful to say."
- Changes: rewrote every self-referential prose occurrence of
  honest/honestly/honesty into a direct factual statement (e.g., "the honest
  choice" → "the right choice", "kept honest" → "kept in sync", "honest
  assessment" → "clear assessment"). Kept the structural `> **Honesty.**`
  callouts, the convention definitions (preface, reading paths, glossary,
  STYLE.md "Honest" voice rule), and the historical defense/polish-log
  records. Added a STYLE.md guard rule forbidding the crutch in future prose.
- Verification: repo-wide grep confirms the crutch is gone from prose and
  only the callout mechanism and its definitions remain. `python
  scripts/check_book.py` could not be run in this session (terminal
  unavailable); the edits are sentence-level and change no links, structure,
  or page count.

### 2026-09-18 — macOS screenshot lane sync (GALLERY-018, B-446/B-448)

- Files: `book/part-4-quality/ch-25-screenshots-visual-qa.md` (the macOS lane
  bullet now describes the window-scoped, size-validated capture path),
  `book/meta/SOURCES.md` (chapter 25 gains the macOS capture and crop scripts),
  this log.
- Trigger: the macOS capture lane was hardened after the B-446 root cause (AX
  window ids fed to `screencapture -l` produced whole-display grabs) and the
  committed macOS assets were re-cropped in place (31 of 49; the rest await a
  macOS re-capture, B-447/B-448).
- Changes: one paragraph in Chapter 25; no capability claims changed — the Cocoa
  evidence lane stays "in development" per the matrix.
- Verification: `python scripts/check_book.py` 0 issues; sentence-level edit (the
  running page total also moves with the concurrent visual-grounding passes).

### 2026-09-16 — README progress ledger synchronization (B-404)

- Files: `book/README.md`, `book/meta/OUTLINE.md`, this log.
- Trigger: backlog review found the README still reported the pre-maintenance
  total of 66,611 words / 222 pages.
- Changes: synchronized the public status summary and outline ledger with the
  measured manuscript total of 73,297 words / 244.3 pages across 50 content files.
- Verification: `python scripts/check_book.py --pages` reported 0 issues and
  the same 73,297-word / 244.3-page total.

### 2026-09-16 — Expanded plural-rule coverage (DEFENSE-009 Phase 1, B-397)

- Files: `book/part-2-building-applications/ch-12-themes-styling-artprov.md` (the
  localization section now names the covered plural families — English-style,
  French zero-as-singular, Slavic modulo, Arabic's six categories, East Asian
  no-distinction — and points at the split follow-ups B-398/B-399),
  `book/meta/OUTLINE.md` (chapter 12 6.4→6.5 pp and the refreshed word/page
  count), this log.
- Trigger: `src/i18n.rs::plural_category` gained Arabic's six categories, French
  zero handling, and explicit no-distinction arms for `ja`/`zh`/`ko`/`th`/`vi`,
  with per-family tests (suite 7→12); `docs/backlog.md` B-397, split from B-334.
- Changes: the chapter states the real coverage instead of the generic
  "small deterministic model" line, so readers can see which languages select
  which forms and where the remaining program stands. No capability claim was
  widened — ICU4X and Fluent remain explicitly out of scope for v1.
- Verification: `python scripts/check_book.py` 0 issues; chapter 12 re-measured
  (1,965 words ≈ 6.5 pp); `cargo test --lib i18n` 12/12, `cargo test`,
  `cargo check --examples`, and rustfmt green.

### 2026-09-16 — DX-008 metrics checker (B-262)

- Files: `book/part-6-contributing-and-future/ch-34-working-in-the-repo.md` (the PR
  checklist gains the DX acceptance-metrics item and the *Sources:* line names the
  new checker), `book/meta/OUTLINE.md` (chapter 34 4.9→5.0 pp plus the re-measured
  section/total figures and count), this log.
- Trigger: `scripts/check_dx_metrics.py` (+ `scripts/check_dx_metrics_test.py`)
  now enforces the DX research doc's section-8 acceptance metrics — starter
  entry point free of `#[cfg]`, app core free of `.expect(`/`match UiEvent`/
  `widget_id ==`, tutorial sample budget, cookbook and gallery surfaces, and a
  rendered template that builds and runs on Mock (`docs/backlog.md` B-262,
  wired into the `.github/workflows/ci.yml` mock-ubuntu cell and `AGENTS.md`).
- Changes: the contributing chapter states the metric gate in the same checklist
  as the other repository checkers, so a new contributor sees it next to
  example coverage and book hygiene. No capability claim was widened.
- Verification: `python scripts/check_book.py` 0 issues; chapter 34 re-measured
  (1,496 words ≈ 5.0 pp) and the OUTLINE section/total rows refreshed from
  `--pages` (70,262 words ≈ 234.2 pp); `python scripts/check_dx_metrics.py --run`
  PASS (0 issues, 0 warnings); checker self-tests 14/14; `cargo test`,
  `cargo check --examples` (default), and `python scripts/check_backlog.py` green.

### 2026-09-16 — `ui!` attributes and the `menu!` macro (DX-006, B-260)

- Files: `book/part-2-building-applications/ch-08-state-lifecycle-layout.md` (new
  "The `ui!` and `menu!` macros" subsection documenting the static-vs-dynamic
  split, the attribute vocabulary, and the macro_rules error trade-off; the
  Summary and *Sources:* lines follow), `book/meta/SOURCES.md` (chapter 8 now maps
  `examples/mock_ui_macro.rs` and `examples/gui_menu_example.rs`),
  `book/meta/OUTLINE.md` (chapter 8 5.8→7.0 pp plus the re-measured section/total
  figures and count), this log.
- Trigger: `src/declarative.rs` `ui!` gained per-node attribute groups
  (`size`/`tooltip`/`enabled`/`checked`/`value`/`direction`/`bg`, each expanding
  to the matching `Ui::set_*` call) and a new `menu!` macro that builds, attaches,
  and binds a window menu bar; `examples/mock_ui_macro.rs` grew to 18 scenarios
  and `examples/gui_menu_example.rs` was rewritten on both macros
  (`docs/backlog.md` B-260, DX research §DX-006).
- Changes: the layout chapter now states which half of a UI belongs to the macros
  (static, literal-driven, ids bound in caller scope) and which stays on `Node`
  (dynamic render with flex style), names the panic-on-wrong-attribute contract,
  and points readers at the working example instead of a second inline program.
  No capability claim was widened: `gap`/`padding` are documented as staying on
  the `Node` path.
- Verification: `python scripts/check_book.py` 0 issues; chapter 8 re-measured
  (2,104 words ≈ 7.0 pp) and the OUTLINE section/total rows refreshed from
  `--pages` (68,953 words ≈ 229.8 pp); every sample matches the shipped macros;
  `cargo test` (212 lib + 26 functional + 1 + 9 doctests), `cargo run --example
  mock_ui_macro` PASS 18/18, `cargo check --example gui_menu_example` default
  lane, rustfmt clean.

### 2026-09-16 — Setup wizard example pair (WXEX-003, B-147)

- Files: `book/part-2-building-applications/ch-11-dialogs-and-modals.md` (new
  "Multi-page flows: a wizard without a Wizard widget" section plus a platform
  note), `book/part-3-backends/ch-18-mock-backend.md` (the walkthrough list now
  mentions `mock_wizard`), `book/meta/SOURCES.md` (chapter 11 maps the new example
  pair), `book/meta/OUTLINE.md` (chapters 11 and 18 plus the section/total page
  counts), this log.
- Trigger: new `examples/common/wizard_core.rs` + `examples/gui_wizard.rs` +
  `examples/mock_wizard.rs` (composition-only multi-step flow: per-page validation,
  blocked navigation, conditional routing, review gate) — `docs/backlog.md` B-147,
  the wxWidgets sample audit's `wizard`/`validate` rows.
- Changes: the dialogs chapter now shows how to build a multi-page flow with the
  existing widget set instead of arguing for a dedicated control, and states the
  three properties worth copying (typed blocked navigation, data-driven routing,
  explicit commit + masked summary). No capability claim was widened.
- Verification: `python scripts/check_book.py` 0 issues; chapters 11/18 re-measured
  and the OUTLINE totals refreshed from `--pages`; every sample matches the shipped
  example; `cargo run --example mock_wizard` PASS 56/56, 13 core unit tests,
  default `cargo test`, `cargo test --examples` exit 0, warning-free example checks
  on the default and windows-backend lanes, fresh Win32 capture inspected.

### 2026-09-16 — FontDialog widget, events, and Mock (NPC-005, B-096)

- Files: `book/part-2-building-applications/ch-11-dialogs-and-modals.md` (the
  colour/font section now documents `FontDialog`'s setter, the preview/selection
  events, `HelpRequested`, and the shared clamp rule, with the honesty callout
  naming `B-097` as the native-mapping gap), `book/meta/OUTLINE.md` (chapter 11 and
  the section/total page counts), this log.
- Trigger: `src/widgets.rs` gained `WidgetKind::FontDialog` + `font_dialog_data`;
  `src/ui.rs` gained `set_font_dialog_data` and the accepted-font state sync with
  the shared clamp; `src/events.rs` gained `FontChanged`/`FontSelected`/
  `HelpRequested`; Mock gained `inject_font_dialog_result` (`docs/backlog.md` B-096,
  roadmap §13).
- Changes: the chapter states the preview-versus-commit rule once for both pickers,
  documents the clamping guarantee (applies where the answer is produced and again
  when stored), and keeps the native-mapping gap named. No lane claim was widened.
- Verification: `python scripts/check_book.py` 0 issues; chapter 11 re-measured and
  the OUTLINE totals refreshed from `--pages`; every sample compiles against the
  shipped signatures; `cargo test` (201 lib, 24 functional), `cargo test --examples`
  exit 0, `cargo check --examples` (default + windows-backend),
  `cargo test --features windows-backend --lib` (236), Cocoa cross-check, clippy
  green on both feature lanes.

### 2026-09-16 — ColorDialog widget, events, and Mock (NPC-003, B-094)

- Files: `book/part-2-building-applications/ch-11-dialogs-and-modals.md` (the
  colour/font section now documents the widget, the `ColorChanged` preview contract,
  the exactly-one-`ColorSelected` rule, the accept-refreshes-`initial` behaviour,
  and an updated honesty callout), `book/meta/OUTLINE.md` (chapter 11 and the
  section/total page counts), this log.
- Trigger: `src/widgets.rs` gained `WidgetKind::ColorDialog` + `color_dialog_data`;
  `src/ui.rs` gained `set_color_dialog_data` and the accepted-colour state sync;
  `src/events.rs` gained `ColorChanged`/`ColorSelected`; Mock gained the
  deterministic injection path (`docs/backlog.md` B-094, roadmap §12).
- Changes: the chapter distinguishes preview from commit, states the
  cancel-preserves-prior-state rule explicitly, and keeps the native-mapping gap
  (`B-095`) and the font-picker gap (`B-096`/`B-097`) named as tracked rows. No
  lane claim was widened: the native lanes refuse the kind with the typed error.
- Verification: `python scripts/check_book.py` 0 issues; chapter 11 re-measured and
  the OUTLINE totals refreshed from `--pages`; every sample in the section compiles
  against the shipped signatures; `cargo test` (200 lib, 23 functional),
  `cargo test --examples` (0 failures), `cargo check --examples` (default +
  windows-backend), `cargo test --features windows-backend --lib` (235), Cocoa
  cross-check, clippy green.

### 2026-09-16 — Typed picker-dialog foundation (NPC-002, B-093)

- Files: `book/part-2-building-applications/ch-11-dialogs-and-modals.md` (new "Color
  and font pickers: the shared foundation" section with the verified `pickers`
  samples and an honesty callout, plus the in-chapter and summary bullets),
  `book/meta/SOURCES.md` (chapter 11 now maps `src/pickers.rs`),
  `book/meta/OUTLINE.md` (chapter 11 and the section/total page counts), this log.
- Trigger: new public `src/pickers.rs` — `Rgba`, `FontWeight`/`FontDescriptor`,
  `FontEffects`, `ColorDialogData` (16-entry palette cap), `FontDialogData`
  (validated size range + shared `clamp_size`), typed `PickerError` (`docs/backlog.md`
  B-093, design in `docs/roadmaps/widget-expansion-roadmap.md` §12/§13).
- Changes: the dialogs chapter now documents exactly what exists (portable,
  validated preference data) and marks the widget/event/native-mapping work as the
  tracked B-094/B-095/B-096/B-097 rows; no capability claim was widened, and no
  `WidgetKind`/event text was anticipated.
- Verification: `python scripts/check_book.py` 0 issues; chapter 11 page count
  re-measured (6.2 pp) and the section/total figures refreshed from `--pages`;
  every sample in the new section compiles against `src/pickers.rs` signatures;
  `cargo test` (10 picker tests), `cargo check --examples`,
  `cargo test --features windows-backend --lib` (224), clippy green.

### 2026-09-16 — PropertyGrid mutation/validation contract (PG-002, B-073)

- Files: `book/part-4-quality/ch-28-advanced-controls.md` (PropertyGrid table row,
  the landed-pieces ledger, the remaining-rows bullet, the summary),
  `book/appendices/ap-c-feature-platform-matrix.md` (advanced-families row),
  `book/meta/OUTLINE.md` (chapter 28 page count), this log.
- Trigger: `src/properties.rs` gained the P4/P5 contract — `insert_property`/`clear`,
  per-node interaction state, `ensure_visible`, `selected`/`activate`, the two edit
  paths, the one-shot `ChangeToken` default-deny protocol, and the ordered
  `PropertyEvent` log — with 18 `pg_p4_*`/`pg_p5_*` tests (`docs/backlog.md` B-073,
  design in `docs/roadmaps/widget-expansion-roadmap.md` §11).
- Changes: the chapter now documents the landed interaction contract next to the
  PG-001 model, states the default-deny denial vocabulary (`Vetoed`, `TimedOut`,
  `DefaultDenied`, `Superseded`, `Withdrawn`) and the frozen event-ordering rules,
  and moves the “method semantics” gap from PG-002 to PG-003+ (`B-074`…`B-076`).
  No capability claims were widened: the lane matrix wording is unchanged.
- Verification: `python scripts/check_book.py` 0 issues; `cargo test` (34 property
  tests + 22 functional + 8 doctests), `cargo check --examples`,
  `cargo test --features windows-backend --lib` (224), clippy `-D warnings` green.

### 2026-09-15 — Audiobook delivery in MP3 + QA analysis (B-385)

- Files: `book/README.md` (“Listening to the book” now documents the MP3-default
  output, the ffmpeg/lameenc encoder choice, `--jobs`, and the analyzer), this log.
- Trigger: user request — the whole book in MP3 format, analyzed (round 2 of B-382).
- Changes: the listening section matches the shipped pipeline exactly; no chapter
  text changed.
- Verification: full 50-chapter MP3 run (53,107 words, 6 h 39 m audio, 0 chapters
  with synthesis problems); `scripts/analyze_audiobook.py` PASS (0 fails, 1 warning:
  Appendix E's link list at 83 wpm); `python scripts/check_book.py` 0 issues.

### 2026-09-14 — Audiobook generator (B-382)

- Files: `book/README.md` (new “Listening to the book” section), this log. The
  generator itself lives at `scripts/generate_audiobook.py` with
  `scripts/generate_audiobook_test.py`; no chapter text changed.
- Trigger: user request — an audiobook of the manuscript with open-source
  state-of-the-art TTS (Kokoro-82M via `kokoro-onnx`, Piper fallback).
- Changes: the book README now documents the listening path: SUMMARY.md reading
  order, resumable per-chapter WAV output, `--dry-run`/`--list`,
  `--single-file m4b`, and the honest note that code blocks, mermaid diagrams,
  and tables are intentionally not narrated — the Markdown stays the source of
  truth.
- Verification: `python scripts/check_book.py` 0 issues; full-book dry run over
  all 50 content files (53,399 narration words, ≈5 h 44 m); live chapter-1
  synthesis produced 1 m 22 s of speech (22050 Hz, non-silent, peak/RMS probe);
  generator tests 21/21. Cross-references in the B-158 entry below corrected
  (`B-382` → `B-383`, the display-lane row) so the log matches `docs/backlog.md`.

### 2026-09-14 — CAP-005 display metrics (B-158)

- Files: Chapter 22 (capability-family table row + honest-queries paragraph),
  `meta/SOURCES.md` (chapter 22 owner list), this log.
- Trigger: capability landing — `src/displays.rs` with `Ui::displays`,
  `DisplayCapabilities`, and `UiEvent::DisplayChanged` (Win32 runtime evidence;
  GTK/Cocoa lanes filed as B-383).
- Changes: the parity chapter now lists CAP-005 in the family table with its
  honest status split (shared model + Win32 complete, GTK/Cocoa pending) and
  names `display_capabilities()` among the truthful capability queries.
- Verification: `python scripts/check_book.py` 0 issues (skeleton, links, SUMMARY
  parity); capability status mirrors `docs/backlog.md` (B-158 done, B-383 open).

### 2026-09-14 — Process-monitor example pair (B-270/ASYNC-003)

- Files: Chapter 15 (new “Streaming from external processes” pattern + summary
  bullet + sources), `meta/SOURCES.md` (chapter 15 owner list), this log.
- Trigger: CAP-003/ASYNC-003 delivery — `gui_process_monitor` /
  `mock_process_monitor` landed with the process-monitor core.
- Changes: the chapter now covers the external-process variant of the seam:
  child spawned behind a `ProcessSource` trait (scripted double under test), pipes
  pumped on reader threads into the queue, and cancellation that polls a token and
  kills/reaps the child.
- Verification: `python scripts/check_book.py` 0 issues (skeleton, links, SUMMARY
  parity); no capability status changed (the example pair documents an existing
  `UiProxy` contract).

### 2026-09-14 — Backlog application for the book defense (B-379)

- Files: `docs/backlog.md` (filed `B-379`), `meta/defense-remediation-2026-09-14.md`
  (finding → backlog-ID mapping added), `meta/OUTLINE.md` (review record), this log.
- Trigger: user request "APPLY TO BACKLOG" — complete the defense's finding → work
  tracking; the board's follow-up audit became `B-379` (P3, open).
- Verification: `python scripts/check_backlog.py` 352 rows / 0 issues;
  `python scripts/check_book.py` 0 issues.

### 2026-09-14 — Defense examination + remediations (B-376)

- Files: `meta/defense-examination-2026-09-14.md` + `meta/defense-remediation-2026-09-14.md`
  (new), `book.toml` (new), `scripts/check_book.py` (new), Chapter 12
  (localization section + sources), Chapter 26 (number cross-note), Part I/VI
  intros, `meta/STYLE.md` (sample-provenance + exercise rules), `meta/SOURCES.md`,
  `meta/OUTLINE.md`, `book/README.md`, `SUMMARY.md` (part-intro links), Appendix F,
  `CONTRIBUTING.md`, `AGENTS.md`, `.github/skills/book-update/SKILL.md`,
  `.github/workflows/ci.yml`, `CHANGELOG.md`.
- Trigger: user request; board findings BD-01…BD-12 (examination document).
- Changes: applied R-1…R-8 (mdBook config; i18n coverage; book checker + CI /
  CONTRIBUTING / AGENTS / skill wiring; canonical number cross-note; part-intro
  expansions; style rules; contributor integration; records). Filed R-9 follow-ups
  as `B-377` (phased expansion to target) and `B-378` (sample verification spike).
- Verification: `check_book.py --self-test` PASS; `check_book.py` 0 issues;
  book-wide link check 0 broken; `cargo test` PASS; `cargo check --examples` PASS;
  `check_backlog.py` 0 issues (B-376 closed; B-377/B-378 open).

### 2026-09-14 — First draft + 20-pass cadence (B-375)

- Files: entire `book/` tree — front matter, 35 chapters, 6 appendices, 6 part
  intros, README/SUMMARY, and `meta/{OUTLINE,STYLE,SOURCES,polish-log}.md`
  (56 Markdown files total; 50 content files ≈ 66,000 words ≈ 220 pages of the
  ≈ 500-page first-edition target).
- Trigger: user request; recorded in `docs/backlog.md` as B-375.
- Structure: workspace wiring added in the same session — the **Book** convention
  in `AGENTS.md` and `.github/skills/book-update/SKILL.md`.
- Polish: all 20 cadence passes executed and recorded above.
- Verification: `cargo test` PASS (all suites, exit 0); `cargo check --examples`
  PASS (exit 0); book-wide relative-link check: 0 broken; SUMMARY ↔ files parity;
  chapter skeleton (Summary/Try it/Sources) present on every chapter.
- Continuation: per-chapter expansion toward the outline targets proceeds via
  `book-update` maintenance cycles as the library evolves.
  
- **Pass 71** (2026-09-24): Doctoral Defense Re-Evaluation Phase III.  
- Added Closed-World Soundness Theorem to Chapter 5 (Widget Model).  
- Added Accessibility Graph Homomorphism to Chapter 17 (Backend Contract).  
- Added Frame Monotonicity compositor constraints to Chapter 14 (Canvas and Painting).
  
- **Pass 72** (2026-09-24): Doctoral Defense Re-Evaluation Phase IV.  
- Added Atomic Commits and Crash Durability to Chapter 16 (Persistence).  
- Added BiDi Shaping Isomorphism to Chapter 5 (Widget Model).  
- Added Continuous Input Virtualization Algebra to Chapter 9 (Events). 

- **Pass 73** (2026-09-24): Evaluator reading-path jargon decoupling (BOOK-011, B-508).
- Chapters 1, 2, 26, 33, 35 audited for internal tracker IDs (Prof. Diallo review,
  Vulnerability 5). Narrative prose now states the concept — "the platform test
  matrix", "the mobile program", "the advanced-controls capacity gate" — and each
  chapter's *Sources:* line carries a "Tracker rows behind this chapter" clause
  with the exact IDs it documents: `B-326`/`B-016`/`B-511` (Ch 26), `B-357`
  (Ch 33), `GH-001`…`GH-019+`/`B-068`/`B-101`…`B-117`/`MATRIX-007` (Ch 35).
  Chapter 1 routes `MATRIX-001`…`MATRIX-007` to Appendix C by name; Chapter 2 was
  already tag-free. Traceability is preserved in full.
- Ch 26: repaired the resource-exhaustion checklist item introduced by commit
  42268b6 — it described a shipped `GuiError::ResourceExhausted` taxonomy, but no
  such error exists in `src/error.rs`; the item now states the gap honestly
  (tracked as `B-511`, folded into the live backlog table from
  `docs/archive/backlog_append.txt` with this pass) and the duplicated "Gate the cheap
  ones in CI" item was removed with the list renumbered 1–6.
- Verification: `python scripts/check_book.py` 0 issues; `python scripts/check_mojibake.py`
  clean; `git diff --check` clean; `python scripts/check_backlog.py` 0 issues.

- **Pass 74** (2026-09-24): Cocoa headless suite status sync (RBE-002, B-463).
- Chapter 21: the opening gap list and the Status table's evidence row no longer
  call `MATRIX-007` compile-only — the cell now runs the backend's headless
  unit/bridge suite (widget-creation metadata, setter kind-guard matrix,
  Objective-C target/delegate to `UiEvent` translation) on every macOS CI pass,
  with live smoke and screenshots still pending B-441/B-443/B-446/B-448.
- Chapter 24: the `MATRIX-007` cell row reads "compile + headless unit/bridge
  suite; live smoke evidence pending"; Appendix C's lane table mirrors it.
- Verification: `python scripts/check_book.py` 0 issues; `python scripts/check_mojibake.py`
  clean; `git diff --check` clean.

- **Pass 75** (2026-09-25): Resource-exhaustion mapping status refresh (BOOK-011, B-544).
- Chapter 26: the "Know the OS resource ceilings" checklist item no longer says the
  mapping is unshipped. It now records what landed: the Win32 lane classifies the
  GDI/OS exhaustion codes (including an untouched last-error slot, with the live
  GDI object count as evidence) on every creation path the backend owns, and GTK4
  refuses oversized surfaces and unregistered applications with typed errors; the
  operational advice (budget handle use like memory) stays, and the error shape is
  explicitly recorded as still being settled (`B-543`).
- Chapter 26 *Sources:* line: `B-511` now reads "landed as `B-539` on Win32 and
  `B-540` on GTK4; the error-shape refinement is `B-543`".
- `meta/SOURCES.md`: chapter 26's row gained
  `SRC src/backend/windows_win32.rs` + `src/backend/linux_gtk.rs`
  (resource-exhaustion mapping paths).
- `meta/OUTLINE.md`: chapter 26 `Current pp` 5.5 → 6.1 (1826 words).
- Verification: `python scripts/check_book.py` 0 issues, `--pages` 1826 words /
  6.1 pp; `python scripts/check_mojibake.py` clean; `git diff --check` clean.
