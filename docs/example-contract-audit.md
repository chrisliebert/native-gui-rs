# Example contract audit

Status: audited 2026-09-19 (EXAMPLE-AUDIT-001, backlog B-509; parent B-432).
Sibling rows: B-510 (WYSIWYG workflow closure, done), B-511 (mechanical
reconciliation of the wording this audit dispositions, open).

This document compiles the workflows the README, the example gallery, the PRDs,
and the coverage ledgers claim for the **app-style** `gui_*` / `mock_*` example
pairs and maps each one to the executable check that proves it. Widget pairs
(`gui_widget_*` / `mock_widget_*`) are out of scope: their contract is the
per-widget matrix in `docs/testing-matrix.md` plus the walkthroughs listed in
`scripts/run_mock_widget_examples.sh`.

## 1. Method

Claim sources, in order of authority:

1. `docs/prd-file-manager.md`, `docs/prd-paint-app.md`,
   `docs/prd-photo-gallery.md`, `docs/showcase-app-design.md` — acceptance
   criteria and design contracts (`GH-nnn`, `PG-nnn`, `PA-nnn`).
2. `README.md` § *App-style demo* bullets and the README example table.
3. `docs/example-gallery.md` (generated from the screenshot manifest) and the
   per-app lead-ins in `docs/testing-matrix.md`.
4. Coverage ledgers: `docs/wysiwyg-coverage.md` (generated, drift-tested) and
   the pair/runner coverage enforced by `scripts/check_example_coverage.py`.

Check classes:

| Class | What it is | Where it runs |
|-------|------------|---------------|
| `L0` | `#[cfg(test)]` unit tests in `examples/common/**` | `cargo test --example <mock_*>` and the CI test lanes |
| `L1` | The headless walkthrough binary (`mock_<app>`) | `bash scripts/run_mock_widget_examples.sh` (`set -euo pipefail`); CI Linux mock cell |
| `L2` | Shared-library tests the example relies on | `cargo test` / `cargo nextest run --profile ci` |
| `NAT` | Native shell paths (menus, choosers, dialogs, hover, drag events) | Compile lanes (`cargo check --examples --features gtk-backend`, windows/macOS checks), GTK headless smoke (`scripts/run_widget_examples_headless.sh`), capture lanes |
| `LEDGER` | Generated coverage ledgers | Drift tests inside the example (`--coverage`) plus the checker scripts |

Dispositions:

- **verified** — the claim has an executable check in this repository.
- **verified (native-only residue)** — the headless half is checked; the
  native interaction layer is covered by compile/smoke/capture lanes only.
- **gap** — no executable check exists; a follow-up row was filed.
- **not a v1 claim** — the PRD plans it for a later phase; the example does not
  claim it yet.

Evidence snapshot (2026-09-19, Linux host, this audit):

- `bash scripts/run_mock_widget_examples.sh` — all 52 walkthroughs pass
  (`mock_showcase PASS — 77 scenarios` last, `All mock widget examples completed.`).
- `cargo test` — 223 lib + 26 functional + 9 doc tests pass (the scratch
  `zz_scratch_taffy_probe` target was removed under B-521).
- `cargo check --examples` — default features and `gtk-backend` pass.
- `python3 scripts/check_example_coverage.py` — clean (warnings are the
  documented exclusions).

## 2. Generated coverage (what CI already enforces)

`scripts/check_example_coverage.py` enforces the mechanical contract:

- every `gui_widget_*` example has a `mock_widget_*` twin (and vice versa);
- every `mock_*.rs` example is wired into `scripts/run_mock_widget_examples.sh`;
- every `gui_*.rs` example is wired into at least one native runner script;
- deliberate exclusions and tracked gaps carry a documented reason.

`scripts/update_screenshot_gallery.py --verify` (run by the capture lanes and
`gallery_verify`) keeps `docs/screenshot-gallery.md` and the manifest in sync
with the committed captures.

What none of the checkers enforce is **workflow semantics** — that a bullet
like "undo/redo" or "versioned atomic persistence" is actually exercised. That
is the gap this matrix closes by naming the check for every claim.

## 3. The matrix

### 3.1 Calculator — `gui_calculator` / `mock_calculator`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Keypad token stream evaluates expressions with precedence, unary minus, parentheses, decimals | README listing; `mock_calculator` doc header | L1 scenarios 1–2; `calculator_core.rs` (`L0`, 15 tests) | verified |
| Unary buttons (√, x², %) operate on the entry | README listing | L1 scenario 3 | verified |
| Errors are surfaced to the display, never raw control tokens (N-01) | `mock_calculator` doc header | L1 scenario 4 | verified |
| Chaining continues from the last result; paste replaces the entry through the same path as the GUI; Clear resets to 0 | README listing | L1 scenarios 5–7 | verified |

### 3.2 Notepad — `gui_notepad` / `mock_notepad`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Backend-agnostic document core with open/save semantics and dirty tracking | README bullet | L1 scenarios 1–7, 10; `notepad_core.rs` (`L0`, 22 tests) | verified |
| Undo/redo groups edits; a typing burst collapses into one step | README bullet | L1 scenarios 8–9 | verified |
| Find & replace: find-next wrap, case sensitivity, replace-all as one undo step, replace-next | README bullet | L1 scenarios 11–13 | verified |
| Recent files dedupe, cap, and persist as versioned JSON | README bullet | L1 scenario 14 | verified |
| File/Edit menus and native open/save dialogs | README bullet | `NAT`: GTK headless smoke starts `gui_notepad`; menu wiring is compile-checked | verified (native-only residue) |

### 3.3 TODO board — `gui_todo_board` / `mock_todo_board`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Kanban board with To Do / In Progress / Done columns; add and move tasks | README bullet | L1 scenarios 1, 4, 8 (seed, select + move, one-move-per-batch regression); column counts and status text asserted throughout | verified |
| Backend-agnostic app core drives the render (retained bindings; idle render is a no-op) | README bullet | L1 scenarios 2, 5 (mutation count, idle-render == 0) | verified |
| JSON persistence with version rejection | README bullet | L1 scenarios 11–12 (round-trip, foreign-version reject) | verified |
| Progress tracking in the status line | README bullet | L1 scenario 3 compares against `status_text(&state)`; scenario 10 covers the empty-selection feedback | verified |
| Built as the project-template starting point | README bullet | `python3 scripts/check_dx_metrics.py --run` (starter template renders, builds, runs on Mock) | verified |
| Native menus | README bullet | `NAT`: compile lanes + GTK headless smoke | verified (native-only residue) |

Note: `mock_todo_board` now prints `mock_todo_board PASS — 12 scenarios` (normalized under B-512).

### 3.4 File manager — `gui_file_manager` / `mock_file_manager`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Browse any folder with name/size/type/modified columns; hidden entries excluded; directories first | README bullet; GH-020 | L1 scenarios 1–2; `file_manager_core.rs` (`L0`, 21 tests) | verified |
| Open a file with the OS default app (dispatched from the core) | README bullet; GH-021 | L1 scenario 3 | verified |
| New folder, rename, delete to trash; permanent delete as the explicit alternative | README bullet; GH-022 | L1 scenarios 4, 10 | verified |
| Copy and move (cut/paste) with the source removed | README bullet; GH-023 | L1 scenarios 5, 8 | verified |
| Filter as you type; recursive search in the core | README bullet; GH-024 | L1 scenario 6; `MockFs` search tests in `file_manager_core.rs` | verified |
| Places sidebar (bookmarks) and status bar | README bullet; GH-025 | `file_manager_bookmarks.rs::bookmarks_round_trip_and_validation`; L1 scenario 11 (combined-size status text) | verified |
| Back/forward history navigation | GH-020 | L1 scenario 9 | verified |
| Multi-select bulk operations; empty-selection operations fail cleanly | GH-028 | L1 scenarios 11–12 | verified |
| Drag a grid row onto a folder row to move it | GH-031 | L1 scenario 13 (core command); the native drag events are `NAT` | verified (native-only residue) |
| Context menus, tabs, folder tree, properties dialog, dual-pane | GH-026/GH-027/GH-029/GH-030 | Delivered under B-041/B-042/B-044/B-046–B-050; headless halves in the walkthrough/tests, native halves in the capture lanes | verified (native-only residue) |
| Complete workflow testable headlessly; destructive operations confirmed | GH-033 | L1 walkthrough (14 labelled scenarios: 13 file operations plus the Mock-backend mirror); confirmations are `NAT` | verified |

### 3.5 WYSIWYG designer — `gui_wysiwyg_editor` / `mock_wysiwyg_editor`

Closed by B-510 on 2026-09-19; the per-claim table lives in
[`docs/wysiwyg-editor-design.md`](wysiwyg-editor-design.md) § 6.2. Summary:
palette placement, hit-test selection, drag/resize through the state machine,
inspector text + checked edits, widget-tree rows, preview field application,
save/open round-trip, and the retained canvas scene each have a walkthrough
scenario and/or unit test; the `Builder`/`Preview` ledger columns are exercised
end to end by `coverage::tests::builder_ingests_every_palette_kind_end_to_end`.
The native chooser/menu paths are `NAT`.

### 3.6 Controls lab — `gui_controls_lab` / `mock_controls_lab`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Categorized browser of every portable widget kind | README bullet | L1 scenario 1 (catalog covers every abstractable kind); `controls_lab.rs` (`L0`, 8 tests) | verified |
| Search combines with the category filter; selection maps through the filter | README bullet | L1 scenarios 2–4 | verified |
| Live preview builds the selected kind on the shared API; lifecycle is clean | README bullet | L1 scenarios 8, 10 | verified |
| Inspector controls: text/value/enabled/visible | README bullet | L1 scenarios 6, 9 | verified |
| Event log driven by real `Ui` events | README bullet | L1 scenario 7 | verified |
| Reset restores defaults but keeps the selection | README bullet | L1 scenario 11 | verified |

### 3.7 Showcase — `gui_showcase` / `mock_showcase`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Composed shell: menu bar, toolbar (navigation/density/checkable/disabled tools), navigation rail, bounded event log, status bar | README bullet; `docs/showcase-app-design.md` | L1 scenarios 4–7, 13; `showcase/log.rs` (`L0`, 4 tests) | verified |
| Thirteen live pages (Overview, Controls, Dialogs, Data, Layout, Canvas, Async, Input, Look & Feel, A11y & i18n, Declarative, GPU, Evidence) | README bullet | L1 scenarios 8–12 (77 checks total; registry + per-page flows) | verified |
| Versioned preferences under `Ui::app_data_dir()` | README bullet | L1 scenarios 3, 14–15; `showcase/persist.rs` (`L0`, 3 tests) | verified |
| `NGRS_SHOWCASE_*` capture contract | README bullet | L1 scenario 1 (environment contract); `NGRS_SHOWCASE_SELF_DEMO` GTK smoke | verified |
| Committed hero capture | B-506 record | `docs/screenshots/linux-xfce4/apps/gui_showcase.png` + `gallery_verify` | verified |
| Flow-first sizing so the full chrome fits one viewport | Known limitation | Filed as B-507 (SHOWCASE-006): the GTK flow layout measures 1245x4833, so the hero is a top-viewport crop | gap (filed) |
| Book integration | Follow-up | Filed as B-508 (SHOWCASE-007) | gap (filed) |

### 3.8 Preferences — `gui_preferences` / `mock_preferences`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Tabbed General/Editor/Advanced dialog with a collapsible advanced section | README bullet | L1 scenarios 1, 6; `preferences_core.rs` (`L0`, 11 tests) | verified |
| Per-field validation with explanations | README bullet | L1 scenario 3 | verified |
| Dirty tracking against the saved snapshot; reset/revert semantics | README bullet | L1 scenarios 2, 5 | verified |
| Versioned atomic persistence under `Ui::app_data_dir()` | README bullet | L1 scenarios 7–12 (tmp+rename, foreign version, malformed, failed write) | verified |

### 3.9 Setup wizard — `gui_wizard` / `mock_wizard`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Composition-only wizard (no `WidgetKind::Wizard`) with per-page validation and blocked forward navigation | README bullet | L1 scenarios 1–2; `wizard_core.rs` (`L0`, 13 tests) | verified |
| Conditional routing (free plan skips billing); Back mirrors the route | README bullet | L1 scenarios 3–5 | verified |
| Review gate and commit; masked summary | README bullet | L1 scenarios 7, 10 | verified |
| Cancel from any page; done page refuses navigation | README bullet | L1 scenarios 8–9 | verified |

### 3.10 Calendar planner — `gui_calendar_planner` / `mock_calendar_planner`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| DatePicker-driven appointment planner with validated add/edit flows | README bullet | L1 walkthrough (9 labelled checks, one `[pass]` line each); `calendar_planner_core.rs` (`L0`, 2 tests) | verified |
| Stable duplicate-title selection | README bullet | L1 label *duplicate titles retain stable distinct identities* plus the selection/edit/delete checks | verified |
| Versioned atomic persistence | README bullet | L1 labels *atomic save clears dirty state* and *versioned persistence round-trips appointments* | verified |

Note: the walkthrough prints labelled `[pass]` lines and closes with `PASS - 9 scenarios`.

### 3.11 Spreadsheet — `gui_spreadsheet` / `mock_spreadsheet`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Editable sheet on `GridCellEditor`/`GridCellAttr`: text, number, checkbox cells | README bullet | L1 scenarios 1–2, 8; `spreadsheet_core.rs` (`L0`, 10 tests) | verified |
| Enter commits; Escape cancels without a finished event | README bullet | L1 scenarios 3, 5 | verified |
| Invalid commits are rejected and leave the stored value alone | README bullet | L1 scenario 4 | verified |
| Per-cell header/currency formatting; totals cells and rows are read-only | README bullet | L1 scenarios 6–7, 10 | verified |
| Derived row/grand totals follow commits | README bullet | L1 scenario 3; ordering tests in `spreadsheet_core.rs` | verified |

### 3.12 Folder watcher — `gui_folder_watcher` / `mock_folder_watcher`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Worker thread streams debounced added/removed/modified rows through `UiProxy` | README bullet | L1 scenarios 1, 5–7; `folder_watcher_core.rs` (`L0`, 9 tests) | verified |
| Pause/resume with counted (never rendered) drops | README bullet | L1 scenarios 2–3 | verified |
| Teardown rejects late events as stale | README bullet | L1 scenario 4 | verified |
| Counters partition every raw event | README bullet | L1 scenario 8 | verified |
| std-only poller keeps the crate dependency-free | README bullet | compile lanes; the poller has no external deps in `Cargo.toml` | verified |

### 3.13 Paint — `gui_paint` / `mock_paint`

PRD: `docs/prd-paint-app.md` (GH-050…GH-061).

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Open an image and start editing it | GH-050 | L1 scenarios 2–4; `paint_core.rs` (`L0`, 27 tests) | verified |
| Pencil/eraser with an adjustable disc brush; deltas clamp | GH-051 | L1 scenarios 5–6, 17 | verified |
| Line/rectangle/ellipse tools: outline vs filled semantics | GH-052 | L1 scenarios 7–8 | verified |
| Flood fill bounded by an enclosed outline | GH-053 | L1 scenario 9 | verified |
| 16-colour palette and eyedropper that does not touch history | GH-054 | L1 scenario 10; `paint_shell_core::palette_is_the_documented_swatch_set` | verified |
| Undo/redo restores exact pixels; bounded byte-capped history | GH-055 | L1 scenarios 11–12 | verified |
| Save/Save As through the in-window prompt; dirty tracking; close guard | GH-056 | L1 scenarios 19, 21; `paint_shell_core.rs` (`L0`, 14 tests) | verified |
| New/clear canvas; clear is one undoable operation | GH-057 | L1 scenarios 1, 13 | verified |
| Status and pointer feedback; chrome text tracks name/tool/dirty | GH-058 | L1 scenario 18; `chrome_texts`/`status_with_pointer` tests | verified |
| Keyboard-first editing (tool letters, Ctrl+Z/Ctrl+S, brackets) | GH-059 | L1 scenarios 16, 20, 22 (all backend key names) | verified |
| Headless proof | GH-060 | L1 walkthrough (22 scenarios) | verified |
| Toolbar tool buttons and menus | README bullet | `NAT`: compile lanes + capture lane (`docs/screenshots/**/apps/gui_paint.png`) | verified (native-only residue) |
| Selection, move/crop, text tool, zoom/pan | GH-061 | PA-103 stretch (B-251, open) | not a v1 claim |

### 3.14 Photo gallery — `gui_photo_gallery` / `mock_photo_gallery`

PRD: `docs/prd-photo-gallery.md` (GH-036…GH-049).

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Open and browse a folder; scan filters extensions and hidden entries; cancellation stops the walk | GH-036 | L1 scenarios 1–2, 12; `library.rs` (`L0`, 9 tests, incl. real temp-tree scan) | verified |
| Thumbnails build in the background and are cached; decode failures contained | GH-037 | L1 scenarios 9–11; `thumbs.rs` (`L0`, 9 tests) | verified |
| Select and inspect a photo; ratings/filter counts in the inspector | GH-038 | L1 scenarios 3–4, 13; `state.rs` (`L0`, 10 tests) | verified |
| View large and navigate with the keyboard; fit/1:1 | GH-039 | L1 scenarios 6, 14, 16 | verified |
| Slideshow with interval, end-of-album, replay | GH-040 | L1 scenario 15; `shell.rs` slideshow tests | verified |
| Rate and favorite photos that are remembered | GH-041 | L1 scenario 7; `ratings.rs` (`L0`, 9 tests) | verified |
| Search, filter, and sort | GH-042 | L1 scenarios 3–4 | verified |
| Albums in the collections sidebar | GH-043 | `shell.rs::open_album_scans_the_album_root_and_ignores_missing_rows` | verified |
| Operate entirely from the keyboard (normalized key names) | GH-044 | L1 scenario 16 | verified |
| Fail gracefully, never lose work | GH-045 | L1 scenario 10; temp-file round-trips in `ratings.rs` | verified |
| Stay responsive with very large libraries | GH-046 | L1 scenarios 2, 11 (queue-only pool, coalescing, stale-generation rejection) | verified |
| Native fidelity, accessibility, theming | GH-047 | `NAT`: capture lanes (`docs/screenshots/**/apps/gui_photo_gallery.png`) | verified (native-only residue) |
| Prove the workflow headlessly in CI | GH-048 | L1 walkthrough (16 scenario groups, named PASS lines) + runner wiring | verified |
| Ship docs, screenshots, release evidence | GH-049 | `docs/testing-matrix.md` app row, gallery row, B-241/B-243 records | verified |
| EXIF orientation, decode-size limits, zoom/pan | PG-116/PG-117 | B-244/B-245 stretch rows (open) | not a v1 claim |

### 3.15 Background tasks — `gui_background_tasks` / `mock_background_tasks`

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Workers report progress through `UiProxy` without touching `Ui`; commands stay inert until the UI thread drains | README bullet | L1 scenarios 1–6, 10; `background_jobs.rs` (`L0`, 3 tests) | verified |
| Cooperative cancellation before/while running | README bullet | L1 scenarios 6–7 | verified |
| Teardown: posts fail closed and workers stop; commands for removed widgets are rejected, not fatal | README bullet | L1 scenarios 11–13 | verified |
| Bounded queue reports overflow and recovers | README bullet | L1 scenario 12 | verified |

### 3.16 Process monitor — `gui_process_monitor` / `mock_process_monitor`

Gallery-listed pair (not bulleted in the README app list).

| Claim | Source | Executable check | Disposition |
|-------|--------|------------------|-------------|
| Streams real child-process output with typed spawn failures | gallery row; example doc | L1 scenarios 1–5; `process_monitor.rs` (`L0`, 9 tests) | verified |
| Cancellation at every stage (before first line, mid-flow, quiet child) | example doc | L1 scenarios 6–10 | verified |

### 3.17 Capability demo pairs

These pairs demonstrate one shared capability each (README § *Events and menus*
and the CAP bullets). Same check classes.

| Pair | Claim | Executable check | Disposition |
|------|-------|------------------|-------------|
| `gui_taborder` / `mock_taborder` | Creation-order traversal, disabled-subtree skipping, `set_focusable` overrides, focus events | L1 scenarios 1–11 | verified |
| `gui_keyboard` / `mock_keyboard` | `KeyDown -> Char -> KeyUp` ordering, IME preedit/commit lifecycle, contract guards, bounded log | L1 scenarios 1–11 | verified |
| `gui_access` / `mock_access` | Portable roles, names/descriptions, state projection, action vocabulary, live `set_enabled` effect | L1 scenarios 1–10; `access_core.rs` (`L0`, 5 tests) | verified |
| `gui_artprov` / `mock_artprov` | Role rasters per DPI variant and theme; re-resolution on mode change; BMP bridge; typed Mock no-OS-art error | L1 scenarios 1–9 | verified |
| `mock_i18n` (no native twin; the native surface is the Showcase A11y & i18n page) | Locale chain, plurals, number/date formatting, runtime switch re-render | L1 scenarios 1–5; `src/i18n.rs` (`L2`, 16 tests) | verified |
| `mock_ui_macro` (no native binary; the native surfaces are `gui_declarative_demo` and the Showcase Declarative page) | `ui!` tree build, id binding, store notifications, `menu!` | L1 scenarios 1–5 | verified |

## 4. PRD scope notes

- **File manager** (`GH-020`…`GH-034`): every story maps to a delivered row
  (B-023…B-050) and an L0/L1 check or a native-lane residue; nothing in the PRD
  is claimed but unproven.
- **Paint** (`GH-050`…`GH-061`): `GH-050`…`GH-060` are covered above; `GH-061`
  is the PA-103 stretch row (B-251, open) and is explicitly out of v1.
- **Photo gallery** (`GH-036`…`GH-049`): `GH-036`…`GH-048` are covered;
  `PG-116`/`PG-117` are optional stretch rows (B-244/B-245, open).
- **WYSIWYG** (`GH-035`): closed by B-510 and design § 6.2.
- **Showcase**: the two known gaps (B-507 sizing, B-508 book) are filed and
  referenced in §3.7 instead of being silently accepted.

## 5. Findings and follow-ups

Audit result: no claim was found to be **unproven**. Two classes of follow-up
were identified:

1. **B-507 / B-508** (already filed by the SHOWCASE-005 capture session): the
   showcase hero is a top-viewport crop until the flow-first sizing lands, and
   the book integration waits on that.
2. **EXAMPLE-AUDIT-004** (filed by this audit, B-512): walkthrough evidence
   ergonomics. `mock_todo_board` predated the numbered-scenario convention (no
   scenario labels, no `PASS — N scenarios` line) and `mock_file_manager`
   labelled 14 steps but reported 13 scenarios, so a reader (or an audit like
   this one) could not cite named checks for those pairs. **Implemented
   2026-09-19**: `mock_todo_board` now numbers its 12 scenarios and prints
   `mock_todo_board PASS — 12 scenarios`; `mock_file_manager`'s mirror step is
   scenario 14 and the reported count matches. The original item also listed
   `mock_calendar_planner`, which in fact already printed labelled `[pass]`
   lines — the audit wording was wrong there, and this document now cites those
   labels.

No downgrade-needed dispositions were required: every README, PRD, design, and
ledger claim in the audited set is backed by an executable check or an explicit
native-lane residue.

## 6. Maintenance

- Re-run the snapshot commands in §1 before relying on this document; the
  authoritative live status is `docs/backlog.md` and the CI matrix.
- When an app-style claim changes (README bullet, PRD acceptance criterion,
  gallery lead-in), update its row here in the same change.
- B-511 owns wiring this document into `docs/test-plan.md` and reconciling the
  wording of the docs it dispositions.
