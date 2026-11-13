# Appendix H — Try it Solutions

Worked answers and pointers for each chapter's **Try it** section. Every command and
path below was checked against this repository tree at the time of writing; where a
step is observational (read / sketch / compare), the solution names the file or API
to open rather than inventing output.

> **Chris — please review before sale.** These are assistant-drafted solutions grounded
> in current examples and APIs. Prefer your wording for judgment calls, platform quirks,
> and any anecdote-level tips. Mark wrong answers in review comments; do not treat this
> appendix as already customer-facing.

Navigation: chapter numbers match `book/SUMMARY.md`.

---

## Chapter 1 — Why Native

1. Open `docs/benchmarks/comparison.md`. Rows marked `not measured` / TBD are not
   claims — only numeric cells are evidence. Match your OS column.
2. Observation exercise: note RSS / process count of a webview app vs a native example
   such as `gui_widget_window` after thirty seconds idle.
3. Platform-gated run (pick one):
   ```bash
   cargo run --release --features windows-backend --example gui_widget_window
   cargo run --release --features gtk-backend --example gui_widget_window
   cargo run --release --features cocoa-backend --example gui_widget_window
   ```
   Compare wall-clock to first window against the benchmark doc protocol.

## Chapter 2 — Rust GUI Landscape

1. `docs/examples-index.md` lists runnable examples; run three with your lane's feature.
2. `docs/audits/wxwidgets-sample-audit.md` (and sibling audits) classify families as
   Covered / Composable / Blocked / Out of scope — pick one Blocked/Composable and note
   the reason column.
3. Product judgment: no single repo file answers this; write the three screens yourself.

## Chapter 3 — Hello, Window

1. ```bash
   cargo run --example first_app
   cargo run --features gtk-backend --example first_app   # or windows-backend / cocoa-backend
   ```
2. Add a `Msg::Dec` (name as you like), a second `Button` + route, and an `update` arm that
   decrements — mirror the existing increment path in `apps/native-gui-examples/examples/first_app.rs` (or the
   current first-app path listed in `docs/examples-index.md`).
3. Returning a non-window id from `build` should fail in `app::run`; read the error string
   and the guard in `crates/native-gui-core` app runner / `Ui` show path.

## Chapter 4 — Architecture

1. Re-exports live in `crates/native-gui/src/lib.rs` — map `Routes`, `App`, `Ui`, `Theme`,
   `MockBackend` back to `native-gui-core` / backend crates.
2. In `crates/native-gui-core/src/ui.rs`, `Backend` methods with bodies are the defaults;
   sort samples into delegate/no-op vs capability query vs refusing setter (Chapter 17).
3. `rg 'cfg\\(target_os|cfg_attr' apps/native-gui-examples/examples` finds a few hits.
   Most are OS facts rather than GUI choices: `#![cfg_attr(...)]` headers that mark a
   `gui_*` binary as needing a native backend, `/proc` reads in the process monitor,
   and per-OS file rules in the batch renamer. The File Manager's Windows-only
   high-contrast theme tweak is the one clear GUI-level exception worth discussing.

## Chapter 5 — Widget Model

1. Mock smoke: `Ui::new(MockBackend::default())`, create widgets, call a mismatched setter
   (e.g. `set_data_list_items` on a `Label`) and expect a kind-guard error.
2. `WidgetSpec::new(..., WidgetKind::AlertDialog)` — inspect defaults for `alert_level` /
   accessibility in `crates/native-gui-core/src/widgets.rs`.
3. `apps/native-gui-examples/examples/gui_text_editor.rs` — search `SelectionChanged`;
   prefer id/index based matching over title text (pitfall guide, Chapter 27).

## Chapter 6 — Notepad Walkthrough

1. ```bash
   cargo run --example mock_text_editor
   cargo run --features gtk-backend --example gui_text_editor
   ```
2. Add `word_count` on the document core under `apps/native-gui-examples/examples/common/` (text editor core) with
   a unit test; shell only displays it.
3. Break dirty tracking in the core; `cargo test` on the core tests should fail without a
   GUI.

## Chapter 7 — Bootstrap and Routing

1. Extend `first_app` with `Checkbox` + `Toggled` → message → `update`.
2. Wrap writes in `Bindings` and assert `skipped()` on a redundant pass.
3. Read precedence notes in `crates/native-gui-core/src/routes.rs`.

## Chapter 8 — State, Lifecycle, Layout

1. Edit `apps/native-gui-examples/examples/gui_declarative_demo.rs` (Cargo example `gui_declarative_demo`): outer `Container::horizontal()` + `flex_wrap`;
   resize with a registered layout root — reflow should need no manual geometry.
2. `Signal<String>` in `crates/native-gui-core/src/state.rs` is change-gated: two
   subscribers, `set` same value twice → second set should not notify (confirm via log
   count).
3. The todo board core (`apps/native-gui-examples/examples/common/todo_board.rs`) now
   relies on layer 2: `render` calls every `Bindings` writer and unchanged values are
   skipped, so the old per-column dirty flags (layer 1) became redundant;
   `mark_all_dirty` simply clears the cache after a load. Layer 3 adds layout that
   recomputes only on real resizes, not every frame.

## Chapter 9 — Events and Input

1. Mock test: push `KeyDown`, `Char`, `KeyUp` in order; then a menu event; assert handler
   order (see Mock event push APIs in Chapter 18 / `MockBackend`).
2. Todo board commit-vs-echo: find input handling that updates the model on commit, not
   every key (same core as Ch. 8).
3. Two outstanding `show_confirm_dialog` tokens — route each `DialogResponse` by token
   (Chapter 11 patterns).

## Chapter 10 — Menus and Shortcuts

1. Notepad/text editor: Edit → Select All via menu id → `ui.set_text_selection` over the
   whole text (mind that it counts characters, not bytes; Chapter 6).
2. Context menu on text area; Mock-dispatch `MenuItemSelected`.
3. `set_menu_item_enabled` from document dirty flag.

## Chapter 11 — Dialogs

1. Counter + dirty + close guard / confirm (Ch. 3 app + Ch. 11 APIs).
2. Create-once prompt window; Mock walkthrough three renames.
3. `TrashFailed` in `apps/native-gui-examples/examples/common/file_manager_ops.rs` — error path vs user cancel.

## Chapter 12 — Themes, Styling, Art

1. `Theme::light()` vs custom `accent`/`background`; catch `UnsupportedCapability`.
2. Art provider tests / `apps/native-gui-examples/examples/gui_artprov.rs` / `apps/native-gui-examples/examples/mock_artprov.rs` — render
   `IconRole::Warning` at Small scale 1 and 2 across themes; bytes should differ by theme.
3. Subscribe to `ThemeChanged`; on lanes without `change_events`, use startup
   `system_theme_mode()`.

## Chapter 13 — Data Widgets

1. Implement `DataGridModel` over `Vec<...>`; `set_data_grid_model`.
2. Two-list drag with `set_row_drag`; Mock `DragStarted`/`Dropped`.
3. Idle-render write counter assertion (Bindings / twin patterns).

## Chapter 14 — Canvas

1. Build a `CanvasScene` polyline chart; drive from a `Signal`.
2. Hit-test on `PointerMove` for tooltips — keep hit-test in core/ sensibly pure.
3. Vulkan demo handle match — Mock variant path in the GPU example.

## Chapter 15 — Background Work

1. Mock worker posts text updates + `Finished`; drain with `dispatch_events`.
2. Overflow → `TaskSendError::Full` on lossy posts; the final `finish_lossless(&token, timeout)`
   retries until the UI thread drains, so `Finished` still arrives.
3. Debounced idle-timer persistence pattern.
4. Job Runner tour test as cited in the chapter Try it.

## Chapter 16 — Persistence

1. Versioned JSON under `app_data_dir()` for the counter.
2. Foreign-version fixture on todo board twin.
3. 500 ms debounce autosave.
4. `cargo test -p native-gui-examples --test csv_document` — stable record ids / undo; the
   save path lives in `apps/native-gui-examples/examples/common/csv_editor/persistence.rs`.

## Chapter 36 — Packaging

Follow the chapter's platform-specific inspect commands (manifest / `ldd` / `.app` layout).
Do not claim notarization success without a Mac signing identity.

## Chapter 37 — Accessibility

1. Mock: icon-only button needs accessible name projection.
2–4. Tooling steps are host-specific (Accessibility Insights, AT-SPI, `cocoa_contracts`).

## Chapter 17 — Backend Contract

1. Count `Backend` methods with default bodies in `crates/native-gui-core/src/ui.rs`; classify
   five into the three default flavors (Chapter text).
2. Trace `set_selected_indices` through `Ui` into `crates/native-gui-win32`, `-gtk`, `-cocoa`
   (and Mock): kind guard → state update → native call.
3. Sketch 34 `WidgetKind` arms; compare to `.github/skills/add-widget/SKILL.md` mapping tables.

## Chapter 18 — Mock Backend

1. Ordering test with pushed events.
2. Add a scenario to a nearby `mock_*` example; run default features.
3. Silent `Ok(())` setter — route a write and show Mock/oracle tests catch missing records.

## Chapters 19–23 (backends / porting)

Use each chapter's cited paths (`crates/native-gui-win32`, `-gtk`, `-cocoa`, Mock, add-widget
skill). For Cocoa Try it: `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend`;
read `plan_flow` / `plan_split`; run `cocoa_contracts` on macOS/CI.

## Chapter 24 — Test Matrix

1. Follow the chapter's worked `placeholder_text` (or analogous) mutation: L1 test in core →
   implement native mapping → L0 feature checks.
2. `cargo test --features cocoa-backend --test cocoa_contracts` (macOS/CI).
3. ```bash
   cargo test
   cargo check --examples
   python scripts/check_example_coverage.py
   ```
4. Windows stale lock: `powershell scripts/check_stale_target_processes.ps1 -Kill` after
   reproducing `LNK1104`.
5. Map `.github/workflows/ci.yml` jobs to `MATRIX-nnn` in `docs/quality/testing-matrix.md`.

## Chapters 25–28, 38, 40

Follow each Try it's named scripts (`update_screenshot_gallery.py`, benches under
`docs/benchmarks/`, `safety_evidence.sh`, inspector env vars). Record numbers only from
your machine or committed benchmark docs — never invent timings.

## Chapters 29–33 (case studies / migration)

1. Run the cited `mock_*` twins; match scenarios to PRD/story ids where listed.
2. Trace dialog tokens / commands through `*_ops.rs` / `commands.rs`.
3. Migration audits: `docs/audits/*-sample-audit.md`.

## Chapters 34–35

Hygiene: `python scripts/check_backlog.py`. Roadmaps under `docs/roadmaps/`. Skills under
`.github/skills/`.

## Chapter 39 — Error Handling

Worked patterns follow `GuiError` in `crates/native-gui-core/src/error.rs` and the chapter's
Try it (typed refusal vs panic).

## Chapter 41 — Wasm and TUI

Run package tests cited in the chapter (`native-gui-web`, `native-gui-tui`); treat TUI as
in-development where the chapter says so.

---

*Sources:* each chapter's Try it block; paths verified against the repo layout for examples,
`crates/native-gui-core`, `crates/native-gui/tests`, `docs/quality/testing-matrix.md`,
`scripts/check_example_coverage.py`, `.github/skills/add-widget/SKILL.md`.

**See also:** Appendix I (cheat sheet), Appendix J (index).
