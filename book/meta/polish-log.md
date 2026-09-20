# Polish Log

## Pass 72 — Reference-code glossary (B-409, 2026-09-20)

- Scope: `book/front/02-reading-paths.md`, `book/meta/STYLE.md`,
  `book/meta/OUTLINE.md`.
- Changes: the reading-paths guide's "Conventions you will see" bullet list
  became a **Reference codes** quick-lookup table (prefix → meaning → where it
  lives) covering `GH`, `B`, `MATRIX`/`L0–L4`, `CAP`, `DX`, `NPC`, `PA`, `PG`,
  and `RBE`, plus the evidence-level vocabulary with a pointer to the
  claim-to-evidence ledger. A short density note records the evaluator-path
  audit: eleven code uses across Chapters 1, 2, 26, 33, and 35 — every one
  carrying its meaning in the surrounding sentence — against the deep tracker
  citations in Chapters 22 (23), 24, 28 (21), and 34; no inlining was needed,
  so the audit's Phase 1 outcome is the measured distribution rather than
  edits. The style guide's terminology table gained the tracker-code row so
  maintainers know where the definitions live. Ledger resynced to 261.5 pp /
  78,443 words (Front matter 8.0).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` TOTAL 50
  files / 78,443 words / 261.5 pp; `check_mojibake.py` clean.
- Trigger: B-409 (BOOK-008) closed.

## Pass 71 — Checkable and radio menu items (B-278, 2026-09-20)

- Scope: `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/meta/OUTLINE.md`; `docs/widget-reference.md`,
  `docs/widget-expansion-roadmap.md` §15, `README.md`, and the claim ledger
  outside the book.
- Changes: Chapter 10 gains a "Checkable and radio rows" subsection — state on
  the item (menus are action ids), the change-list and non-destructive
  declaration rules, the one-event `MenuItemToggled` vs `MenuItemSelected`
  contract, and the per-lane rendering reality (check marks on GTK/Cocoa,
  `MF_RADIOCHECK` on Win32, Mock injection for oracles) — plus a coverage
  bullet. The widget reference, roadmap section 15, the README capability
  bullet, and ledger CL-020 were synced. Ledger resynced to 260.8 pp / 78,248
  words (Chapter 10 8.0, Part II 84.7).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` TOTAL 50
  files / 78,248 words / 260.8 pp; `check_backlog.py` and `check_claims.py` 0
  issues.
- Trigger: B-278 (CAP-027) landed.

## Pass 70 — Incremental WYSIWYG preview (B-295, 2026-09-20)

- Scope: `book/part-5-case-studies/ch-32-wysiwyg-builder.md`,
  `book/meta/OUTLINE.md`; the code change lives in
  `examples/common/wysiwyg_editor/preview.rs` (outside the book).
- Changes: Chapter 32's Preview bullet now describes the diffed Run refresh —
  `apply_preview` on the first Run, `apply_preview_diff` afterwards, one
  coalesced operation per changed node, children-first removals, zero operations
  for an edit-free refresh, and the full rebuild as the fallback oracle. Ledger
  resynced to 259.8 pp / 77,933 words (Chapter 32 5.2, Part V 27.4); the measured
  section totals were re-read from `--pages` after concurrent chapter edits.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` TOTAL 50 files /
  77,933 words / 259.8 pp.
- Trigger: B-295 (PLAN-004).

## Pass 69 — GTK keyed-row lane (B-528, 2026-09-20)

- Scope: `book/part-2-building-applications/ch-13-data-widgets.md`,
  `book/meta/OUTLINE.md`; the widget reference and DX-009 design note outside
  the book.
- Changes: Chapter 13's "Keyed updates (identity-first)" subsection now states
  the delivered split — the shared core plus Mock reference (B-523) and the GTK
  lane's native half (B-528: row-widget reuse, native selection follow and
  clear, scroll-anchor capture/re-anchor, in-place DataGrid model patch) — plus
  `Ui::keyed_row_capabilities` as the per-lane capability report, with Win32 and
  Cocoa named as the remaining lanes (B-529/B-530). The DX-009 per-lane mapping
  now describes the `ListBox` reality of the GTK lane instead of a `ListStore`
  splice, which the design note had assumed.
- Verification: `cargo test` 248 lib + 27 functional + 9 doc, `cargo check
  --examples` (default and `gtk-backend`), four new GTK runtime tests plus the
  list/focus/menu/IME regression set process-isolated, `cargo clippy
  --all-targets -- -D warnings` and the `gtk-backend` variant clean, Cocoa
  cross-check pass; `python scripts/check_book.py` 0 issues.
- Trigger: B-528 (DX-009b-2a; the B-524 split).

## Pass 68 — Design model moves into the library (B-484, 2026-09-20)

- Scope: `book/part-5-case-studies/ch-32-wysiwyg-builder.md`.
- Changes: Chapter 32's package-layout block now shows the design model living
  in the library (`src/design/` as `native_gui_rs::design`, B-484) with the
  example keeping re-export shims, so the chapter's layering story matches the
  new module boundary.
- Verification: `cargo test --lib` 247 passed (incl. the 8 moved `design::`
  tests), `cargo test --example mock_wysiwyg_editor` 44 passed,
  `cargo check --examples` and `cargo check --example gui_wysiwyg_editor
  --features gtk-backend` pass; `python scripts/check_book.py` 0 issues.
- Trigger: B-484 (MCP-006 move; the tools half split to B-527).

## Pass 67 — Backend trait method-group index (B-414, 2026-09-20)

- Scope: `book/part-3-backends/ch-17-backend-contract.md`, `book/meta/OUTLINE.md`;
  the trait's doc comment in `src/ui.rs` (outside the book).
- Changes: the trait doc comment now opens with the 13 functional subsystems
  (82 methods, exact coverage asserted while writing the index) and the honest
  default rule per group; Chapter 17's method-groups section gained the matching
  index table mapping each subsystem to its walkthrough subsection, so a new
  backend contributor can read and implement one group at a time. Ledger resynced
  to 258.6 pp / 77,591 words (Part III 46.0, Chapter 17 8.8).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` TOTAL 50 files /
  77,591 words / 258.6 pp; `cargo check --lib`; rustfmt clean on `src/ui.rs`.
- Trigger: B-414 (DEFENSE2-001).

## Pass 66 — Keyed collection updates (B-523, 2026-09-20)

- Scope: `book/part-2-building-applications/ch-13-data-widgets.md`,
  `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`.
- Changes: new Chapter 13 subsection "Keyed updates (identity-first)" documenting
  `Ui::set_rows_keyed` for `DataList`/`ListView`/`DataGrid` — application-owned
  `RowKey` identity, order-from-caller, the `RowDelta` classification, the free
  no-op, selection-follow by key with explicit clear events, multi-select
  filtering, and the `clear_selection`/`visible_anchor` accessors — with the
  honest status note that the shared core + Mock reference landed first and
  per-lane keyed patching follows in B-524. Ledger resynced to 258.1 pp /
  77,422 words (Part II 83.4, Chapter 13 8.7); Chapter 13's source-map row gained
  `src/rows.rs`.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` TOTAL 50 files /
  77,422 words / 258.1 pp; image sweep unchanged.
- Trigger: B-523 landed (`src/rows.rs`, `Ui::set_rows_keyed`, Mock oracle).

## Pass 65 — Book visual-grounding epic verification (B-426, 2026-09-20)

- Scope: whole book (`book/**`); `book/meta/OUTLINE.md` verified, not changed (the
  ledger was reconciled in Passes 63–64).
- Changes: closing verification for the GH-062–GH-072 epic (`B-416`, children
  `B-417`–`B-426`): full-book sweep of 95 Markdown image references across 36 files —
  every target resolves and no linked asset exceeds the GH-072 300 KB budget — plus
  17 Mermaid figure blocks on the four established diagram types
  (flowchart/gantt/sequenceDiagram/stateDiagram-v2). Ledger state confirmed at
  50 content files, 77,157 words ≈ 257.2 pp. No prose changes in this pass.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` TOTAL 50 files /
  77,157 words / 257.2 pp; image sweep 95/95 resolve, 0 over budget;
  `python scripts/check_backlog.py` 0 issues. `mdbook` is not installed on this
  host, so GH-072's `mdbook build book` check stays conditional on a host that has
  it (the checker covers link and image resolution meanwhile).
- Trigger: B-426 (BOOK-IMG-010) closing the `B-416` epic.

## Pass 64 — Part VI and Appendix A visual grounding (B-425, 2026-09-20)

- Scope: `book/part-6-contributing-and-future/ch-34-working-in-the-repo.md`,
  `ch-35-road-ahead.md`, `book/appendices/ap-a-widget-quick-reference.md`,
  `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`.
- Changes: added Figure 34.1 (the contributor tooling pipeline — claim, doc-first,
  Mock-first implementation, lane verification, automated checkers, same-change
  docs, PR with the stated evidence rung) and Figure 35.1 (the roadmap stack as
  three horizons: desktop v1 with named gaps, the gated 2026-2031 programs,
  research-only mobile). Completed Appendix A's visual atlas: one committed capture
  per `WidgetKind` (26 Windows Win32 cells from the `gui_widget_*` example lane,
  plus the current Linux GTK4/XFCE4 `Toolbar` cell because the Windows cell predates
  the creation-time migration, `B-517`), with the three capture-less kinds
  (`Canvas`, `ColorDialog`, `FontDialog`) carrying explicit status text instead of a
  stand-in. Source map row for Appendix A gained the gallery and widget examples.
  Ledger resynced to 257.2 pp / 77,157 words (Part V 27.2, Part VI 11.2,
  Appendices 15.3).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 257.2 pp;
  atlas image-target sweep (all 27 paths resolve); `python scripts/check_backlog.py`;
  `python scripts/check_mojibake.py`.
- Trigger: B-425 (BOOK-IMG-009, GH-070).

## Pass 63 — Part V footprint case study (B-424, 2026-09-20)

- Scope: `book/part-5-case-studies/ch-33-migrating-from-webviews.md`,
  `book/meta/OUTLINE.md` (Chapters 29–32 application captures re-verified present
  with conforming captions — untouched).
- Changes: added the two measured footprint figures GH-069 asked for — Figure 33.2
  (idle working-set medians: native-gui-rs 16.84 MiB, Tauri 29.64 MiB, egui
  65.58 MiB, iced 129.71 MiB) and Figure 33.3 (release executable size:
  native-gui-rs 0.67 MiB, egui 3.67 MiB, Tauri 6.68 MiB, iced 8.88 MiB) — both
  charted from the measured rows in `docs/benchmarks/comparison.md` (2026-09-14
  Windows 11 ARM64 reference host), with the exclusion caveats (WebView2 runtime
  for Tauri, GTK4 for the Linux native lane) and the Electron not-measured note
  (B-357) kept in the captions. Ledger resynced to 254.4 pp / 76,335 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 254.4 pp;
  `python scripts/check_backlog.py`; Chapter 29–33 image-target sweep.
- Trigger: B-424 (BOOK-IMG-008, GH-069).

## Pass 63 — GTK DatePicker calendar affordance (B-351, 2026-09-20)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`,
  `book/appendices/ap-a-widget-quick-reference.md`.
- Changes: the GTK mapping row for `DatePicker` records the calendar-icon
  popover added in B-351 and the settled-date `DateChanged` contract (partial
  keystrokes no longer report), so the backend tables match the re-captured
  live cell.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` resynced the
  ledger to 258.7 pp / 77,603 words (50 content files); the GTK lane
  `cargo nextest run --profile ci --no-default-features --features gtk-backend`
  carries the three new `date_picker_*` tests.
- Trigger: B-351 landed (GTK DatePicker affordance plus validation gate).

## Pass 62 — Spec-based creation (B-400, 2026-09-19)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`.
- Changes: Chapter 5's spec paragraph and Create section now name
  `Ui::create_with_spec` as the entry point for creation-time-only state (Win32
  `CCS_VERT` for a vertical toolbar), with the id-stamping and atomic-failure
  contract spelled out. Ledger resynced to 253.4 pp / 76,009 words (Part I
  35.0).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 253.4 pp;
  GTK lane `cargo nextest run --features gtk-backend --lib` 266/266.
- Trigger: B-400 landed (spec-based creation API plus the `gui_widget_toolbar`
  migration to creation-time state).

## Pass 61 — GTK display-metrics lane (B-383, 2026-09-19)

- Scope: `book/appendices/ap-c-feature-platform-matrix.md`,
  `book/part-3-backends/ch-22-parity-and-capabilities.md`.
- Changes: both capability tables record the landed GTK monitor enumeration and
  change events and point the remaining Cocoa lane at B-516 (split from B-383
  when the GTK half landed). Ledger resynced to 253.1 pp / 75,927 words
  (formatting-only moves elsewhere).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 253.1 pp; GTK
  lane `cargo nextest run --features gtk-backend --lib` 264/264.
- Trigger: B-383 GTK half landed (gdk monitor enumeration + change bridge).

## Pass 60 — GTK toolbar interactions (B-391, 2026-09-19)

- Scope: `book/part-1-foundations/ch-05-widget-model.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`.
- Changes: Chapters 5 and 10 no longer say GTK4 refuses `WidgetKind::Toolbar`;
  both describe the landed `gtk::Box` composition — plain tools as buttons,
  checkable tools as toggles with model-driven radio exclusivity, per-tool hover
  and right-click reporting, `ToolDisplay` presentation, and the dropdown
  chevron on the proven click path — while Cocoa keeps its typed refusal until
  the `NSToolbar` composition lands (B-392). Ledger resynced to 253.0 pp /
  75,911 words (Part I 34.7, Part II 82.6).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 253.0 pp; GTK
  lane `cargo nextest run --features gtk-backend --lib` 263/263.
- Trigger: B-391 landed (GTK toolbar interactions plus the re-captured Linux
  cell for `gui_widget_toolbar`).

## Pass 59 — GTK drawing-area accessibility limit (B-499, 2026-09-19)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`, `book/meta/OUTLINE.md`,
  `book/README.md`.
- Changes: Chapter 20's accessibility section now documents the `GtkDrawingArea`
  limit — `Canvas`/`VulkanCanvas` cannot be named or described because upstream
  GTK gives them no accessible implementation, so creation skips the silent
  no-op property write and the live setters return the typed
  `GuiError::UnsupportedCapability` instead of pretending the name reached the
  tree. The stale "runtime evidence still required" platform note now points at
  the captured AT-SPI artifact (B-205). Ledger resynced to 252.7 pp / 75,807
  words (Part III 45.2).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 252.7 pp; GTK
  lane `cargo nextest run --features gtk-backend --lib` 259/259.
- Trigger: B-499 landed (typed capability reporting for GTK drawing areas), with
  the B-500 application-name plumbing folded into the same chapter section.

## Pass 58 — Golden-baseline visual regression checks (B-429/B-329, 2026-09-19)

- Scope: `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/meta/OUTLINE.md`, `book/README.md`.
- Changes: Chapter 25's human-review loop gains its automation coda — the
  golden-baseline check (`scripts/compare_screenshots.py`, dHash + 32×32 mean
  difference, explicit thresholds, side-by-side diff artifacts, blessing as a
  review step). Ledger resynced to 252.4 pp / 75,708 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 252.4 pp.
- Trigger: B-429 landed and closed B-329 (DEFENSE-004).

## Pass 57 — GTK radio indicator via per-parent groups (B-339, 2026-09-19)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`.
- Changes: Chapter 20's RadioButton mapping row now names the per-parent
  radio group the backend installs (an invisible anchor so single radios work
  too) instead of the vague "radio styling" note. Ledger unchanged at
  252.1 pp / 75,629 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 252.1 pp.
- Trigger: B-339 landed (GTK radios now render the circular indicator and
  siblings are exclusive like Win32 auto-radios).

## Pass 56 — Dynamic menu rows on GTK and Cocoa (B-466, 2026-09-19)

- Scope: `book/part-2-building-applications/ch-06-notepad-walkthrough.md`,
  `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`,
  `book/meta/OUTLINE.md`, `book/README.md`.
- Changes: Chapter 10's MENU-002 paragraph now names the per-lane mappings
  (Win32 `ModifyMenuW`/`InsertMenuW`/`DeleteMenu`, GTK's `gio::Menu` rebuild
  from an ordered mirror, Cocoa `NSMenu` mutation) and Chapter 6 no longer says
  the notepad picker is the only fallback beyond Win32/Mock - with B-466 both
  GTK and Cocoa serve the mutable-row contract, so the picker appears only on a
  lane that refuses the capability. Ledger resynced to 252.1 pp / 75,625 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 252.1 pp.
- Trigger: B-466 GTK arm landed (B-395's deferred lanes).

## Pass 55 — GTK 4.10 deprecation migration (B-469/B-439, 2026-09-19)

- Scope: `book/part-3-backends/ch-20-gtk-backend.md`,
  `book/part-2-building-applications/ch-11-dialogs-and-modals.md`,
  `book/part-2-building-applications/ch-09-events-and-input.md`,
  `book/appendices/ap-a-widget-quick-reference.md`, `book/meta/OUTLINE.md`,
  `book/README.md`.
- Changes: Chapter 20's mapping/event tables and dialog notes now name the GTK
  4.10 replacements - `gtk::DropDown` (ComboBox, `notify::selected`), the confirm
  flow's `gtk::AlertDialog` (`choose` - `DialogResponse`), and `gtk::FileDialog`
  for file choosers - with Chapter 9, Chapter 11, and Appendix A corrected the
  same way. The alert display keeps `GtkMessageDialog` for its severity channel
  (scoped allowance, B-481). Ledger resynced to 251.9 pp / 75,575 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 251.9 pp.
- Trigger: B-469 (clippy gate green) and B-439 (0 GTK deprecation warnings) on
  the Linux lane.

## Pass 54 — Architecture documentation section with visuals (B-496, 2026-09-19)

- Scope: `book/part-1-foundations/ch-04-architecture.md`, `book/meta/SOURCES.md`.
- Changes: Chapter 4's layers section now points at the repository's new architecture
  section — `docs/architecture/overview.md`, whose Mermaid figures cover the module
  dependency map, the seam's default taxonomy, the guard/typed-error call anatomy, the
  widget and window lifecycle state machines, the concurrency and publish-order
  pipeline, and the compile-time build topology (every figure verified against `src/`
  at this revision), plus the `docs/architecture/` hub with the ADR registry — and the
  chapter's *Sources* line lists both. SOURCES gains the overview and hub as
  co-maintained sources of Chapter 4 so the figure set and the chapter stay in step.
  The founding decision record moved to `docs/architecture/ADR-001-widgetspec-typing.md`
  with a pointer stub at the old path. Ledger unchanged (word delta well under 0.1 pp).
- Verification: relative links checked by inspection against the tree; `python
  scripts/check_book.py` was not run in this session (no terminal available) — run it
  before release together with `python scripts/check_backlog.py` and
  `python scripts/check_mojibake.py`.
- Trigger: user request 2026-09-19 ("make sure architecture is well documented with
  good visuals"); filed as ARCH-DOC-001 (B-496).

## Pass 53 — Wave-2 figures: front matter, part heroes, first Cocoa and parity set (B-488, 2026-09-19)

- Scope: `book/front/01-preface.md`, all six `book/part-*/00-part-intro.md`,
  `book/part-2-building-applications/ch-06-notepad-walkthrough.md`,
  `book/part-3-backends/ch-21-cocoa-backend.md`,
  `book/part-3-backends/ch-22-parity-and-capabilities.md`, `book/meta/STYLE.md`,
  `book/meta/OUTLINE.md`.
- Changes: first slice of `docs/book-figure-expansion-plan.md` (W2-01–W2-05).
  The preface and every part intro now open with a figure; STYLE defines the
  `F.<n>` / `P<part>.<n>` numbering those use. Chapter 6 pairs the Windows
  Notepad with its GTK4 twin; Chapter 21 gains the lane's first real captures
  (Button and Notepad on Cocoa, labeled in development); Chapter 22 extends the
  parity set to three lanes with Checkbox and adds TextInput and Tabs pairs.
  Ledger resynced: 251.8 pp / 75,525 words.
- Verification: `python scripts/check_book.py` 0 issues; every new image path
  resolves; `python scripts/check_mojibake.py` clean.
- Trigger: B-488 (BOOK-IMG-011) first slice.

## Pass 52 — Linux XFCE4 live-desktop capture lane (B-474, 2026-09-19)

- Scope: `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/meta/SOURCES.md`, `book/meta/OUTLINE.md`.
- Changes: Chapter 25's cross-platform capture list now names the second GTK4
  lane — `scripts/capture_linux_xfce4_screenshots.sh`, captured on a real
  XFCE4/X11 session (PID-scoped `wmctrl` window lookup, `xwd` grab converted by
  `scripts/xwd_to_png.py`, panel-edge crop) — the manifest-contract paragraph
  now says *four captured desktop lanes* (Windows, two Linux GTK4 variants,
  macOS), and the gallery table row lists both Linux lanes. SOURCES gains the
  lane scripts. Ledger resynced to 250.3 pp / 75,086 words (Chapter 25: 6.2 pp).
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 250.3 pp.
- Trigger: LANE-001 (B-474) — the live-desktop lane shipped 55/56 cells and the
  generated gallery now renders six columns (both GTK4 lanes populated).

## Pass 51 — macOS lane review: session protocol, pump fix, capture quarantine (B-478/B-479/B-480, 2026-09-19)

- Scope: `book/part-3-backends/ch-21-cocoa-backend.md`, `book/meta/OUTLINE.md`,
  `book/README.md`.
- Changes: Chapter 21's verify-from-any-host section gains the on-Mac
  counterpart — a pointer to the **Mac Session Protocol** in `docs/macos.md`
  (gated phases, evidence tiers, capture privacy sweep) and the reason it is
  strict (compile-only "done" claims, unusable desktop grabs, and the event-pump
  defect that left windows unclosable, B-478/B-479/B-480). Ledger resynced to
  249.9 pp / 74,983 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 249.9 pp.
- Trigger: critical review of the 2026-09-17/19 on-Mac sessions (protocol added,
  pump fetched events with `dequeue:NO`, 18 invalid captures removed).

## Pass 50 — Screenshot asset tree deduplicated (B-445/B-475/B-476, 2026-09-19)

- Scope: `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/appendices/ap-d-glossary.md`.
- Changes: Chapter 25's capture-pipeline step 3 now marks
  `docs/screenshots/widgets/` as the widget-manifest lane's generated,
  git-ignored output while the canonical per-lane assets stay under
  `docs/screenshots/<lane>/`; Appendix D's Manifest entry notes the generated
  status. Trigger: the legacy GTK mirror, the `_000` pre-crop alternates, and
  the flat Windows mirror were retired in the same session (B-445/B-475/B-476).
  Ledger unchanged (word delta well under 0.1 pp).
- Verification: `python scripts/check_book.py` 0 issues.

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

- Scope: `docs/README.md`, `docs/macos.md` (new), `README.md`, `AGENTS.md`,
  `CHANGELOG.md`, `scripts/check_mojibake.py`, `scripts/update_screenshot_gallery.py`,
  `scripts/verify_screenshot_manifest.sh`, `.github/skills/*`,
  `book/part-3-backends/ch-21-cocoa-backend.md`, `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `book/part-5-case-studies/ch-31-photo-gallery.md`, `book/appendices/ap-e-further-reading.md`,
  `book/meta/SOURCES.md`.
- Changes: screenshot gallery renamed to `docs/screenshot-gallery.md` (the single
  visual gallery, now linked from the top of the README); five macOS docs merged
  into `docs/macos.md`; launch/brand/commercial docs moved to `docs/business/`;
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
  `docs/the-webview-tax.md` and `docs/benchmarks/comparison.md` rather than restated.
  Ledger resynced to 247.9 pp / 74,369 words.
- Verification: `python scripts/check_book.py` 0 issues; `--pages` 247.9 pp;
  `python scripts/check_backlog.py`; `cargo test`.
- Trigger: B-424 (BOOK-IMG-008, GH-069).

## Pass 42 — Part IV visual grounding: quality and operations (2026-09-18)

- Scope: `book/part-4-quality/ch-25-screenshots-visual-qa.md`,
  `ch-26-performance.md`, `ch-28-advanced-controls.md`, `book/meta/OUTLINE.md`.
- Changes: embedded the Part IV figures per `docs/prd-book-screenshot-integration.md` —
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
- Changes: embedded the Part III figures per `docs/prd-book-screenshot-integration.md` —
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
  `docs/example-gallery.md`, `docs/testing-matrix.md`, `docs/widget-reference.md`,
  `README.md`, `scripts/update_screenshot_gallery.py`, `book/meta/SOURCES.md`,
  `book/appendices/ap-e-further-reading.md`,
  `book/part-4-quality/ch-25-screenshots-visual-qa.md`, `book/meta/OUTLINE.md`.
- Changes: consolidated four overlapping visual galleries into one generated
  Screenshot Gallery; deleted `docs/widget-screenshot-gallery.md`; stripped the
  per-feature gallery from `docs/testing-matrix.md`; converted `docs/example-gallery.md`
  into a text-only Examples Index (generated twin tables, no images); removed 23
  embedded widget screenshots from `docs/widget-reference.md` in favour of a gallery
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

- Scope: `docs/prd-book-screenshot-integration.md`, `book/meta/STYLE.md`,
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

- Scope: `docs/advanced-controls-five-year-plan.md`.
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

- Scope: `src/backend/linux_gtk.rs`, `docs/widget-reference.md`,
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
- Trigger: pass 9 review; `docs/backend-development.md`.

## Pass 13 — Testing and evidence depth (2026-09-14)

- Scope: Part IV and Appendix C.
- Changes: test levels L0–L4 and MATRIX-001–007 explained with commands that exist in
  `scripts/`; screenshot workflow described end to end.
- Trigger: `docs/test-plan.md`, `docs/testing-matrix.md`.

## Pass 14 — Case-study coherence (2026-09-14)

- Scope: Part V.
- Changes: each case study follows the same arc (requirements → core model → shell →
  tests → lessons), and links to the example pairs it documents.
- Trigger: pass 4 review of Part V.

## Pass 15 — Performance claims (2026-09-14)

- Scope: Chapter 26 and Chapter 1.
- Changes: performance statements tied to `docs/benchmark-results.md` and the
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

### 2026-09-20 — Per-tool accessible names in the toolbar model (DEFENSE2-003, B-412)

- Files: `book/part-1-foundations/ch-05-widget-model.md` (a fourth model
  property bullet documents `ToolSpec::accessible_label` /
  `accessible_name()`), this log; `docs/widget-reference.md` and `CHANGELOG.md`
  mirror the API outside the book.
- Trigger: the shared toolbar model gained an optional announced-name override
  for icon-only tools; GTK applies the resolved name to the composed tool
  button (label child, the B-205 naming rule), with an empty label holder for
  icon-only presentations.
- Changes: one bullet; page counts unchanged; no capability-status change
  (Win32 and Cocoa keep the visible label until their own per-tool naming).
- Verification: `python scripts/check_book.py` 0 issues; `cargo test` (277
  lib/functional) and the GTK lane (302) green including the three new tests.

### 2026-09-20 — GTK keyboard bridge reports at capture phase (CAP-002c, B-526)

- Files: `book/part-3-backends/ch-20-gtk-backend.md` (the signal-queueing
  section gains the capture-phase keyboard note plus a keyboard row in the
  signal wiring catalog), this log; `docs/widget-reference.md` and
  `docs/widget-expansion-roadmap.md` mirror the same status outside the book.
- Trigger: the new real-X-events smoke proved the GTK lane dropped `KeyDown` on
  typed strokes — the entry's input context consumes the press while committing
  the text — and let a claimed accelerator leak `KeyDown`; the lane now reports
  in the capture phase and resolves registered accelerators itself, matching
  the Chapter 9/10 contract the book already documents.
- Changes: one paragraph and one table row; page counts unchanged; no
  capability status change (the macOS keyboard evidence stays pending).
- Verification: `python scripts/check_book.py` 0 issues; the GTK lane
  (`cargo nextest run --profile ci --no-default-features --features gtk-backend
  --lib`) green including the new smoke.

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
  B-093, design in `docs/widget-expansion-roadmap.md` §12/§13).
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
  design in `docs/widget-expansion-roadmap.md` §11).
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

## Pass 48 — capture-lane fixture and GTK selection parity (B-473/B-450)

- Chapters touched: 25 (screenshots / visual QA).
- Source changes: GTK list widgets no longer report boot-time or programmatic
  selections (Mock/Win32 parity), the photo gallery's thumbnail drain was
  fixed so tiles surface, and both GTK capture lanes are hermetic with a
  fixture seeded from the committed captures themselves
  (`scripts/seed_gallery_fixture.py`).
- Docs synced: `docs/testing-matrix.md` (lane notes), the example header
  (`NGRS_GALLERY_TRACE`), and `CHANGELOG.md`.
- Evidence: the recaptured XFCE4 `gui_photo_gallery` cell (56/56), GTK tests
  process-isolated, `mock_photo_gallery` generation regression test, and the
  live lane probes recorded in `docs/backlog.md` B-473/B-450.
