# Polish Log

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
