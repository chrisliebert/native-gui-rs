# Win32 modular refactor plan

**Status: planned readiness item — the refactor is explicitly *not* executed by
this document.** It defines the module boundaries, the extraction sequence, and
the file-size trigger that will start the work. Backlog: `B-415` (PhD
re-examination 2026-09-16, Platform Abstraction & QA Reviewer Q1.3). Companion guidance:
`docs/guides/backend-development.md` and the AGENTS.md platform-work convention.

## Why

`crates/native-gui-win32/src/lib.rs` is the largest file in the repository and keeps
growing with every Win32 capability wave. Measured 2026-09-24:

| File | Lines |
|---|---|
| `crates/native-gui-win32/src/lib.rs` | 12,500 |
| `crates/native-gui-gtk/src/lib.rs` | 4,804 |
| `crates/native-gui-cocoa/src/lib.rs` | 4,257 |
| `crates/native-gui-mock/src/lib.rs` | 1,171 |
| `crates/native-gui-core/src/ui.rs` | 4,958 |

A single file past ~15,000 lines stops fitting a contributor's working memory:
navigation, review diffs, and merge conflicts all degrade. The other lanes are
comfortably below the threshold, so this is a Win32 problem, not an architecture
problem.

## Invariants the extraction must preserve

1. **One crate, one compilation unit.** Submodules are `mod` declarations
   inside the same backend module — the compilation-unit property and the
   `#[cfg(target_os = "windows")]` gates in `mod.rs` stay exactly as they are.
2. **No public API change.** `Win32Backend` and every `Backend` impl method keep
   their paths and signatures. Moves are `pub(crate)`-visible only where needed;
   nothing new is exported.
3. **One lane root.** `crates/native-gui-win32/src/lib.rs` remains the lane root that
   contributors open first: it keeps the module declarations, the `Win32Backend`
   struct with its state maps, and `pub use` re-exports so existing paths keep
   working. The "one file per lane" convention becomes "one *root* file per
   lane, with cohesive submodules named in it."
4. **No behavior change.** Extraction commits do not alter a single guard,
   message mapping, or paint path. Any behavior fix discovered during the work
   gets its own commit and backlog row.

## Target module boundaries

Proposed layout (names are provisional; line estimates are where the code lives
today):

| Module | Contents | Approx. lines |
|---|---|---|
| `windows_win32.rs` (root) | Module declarations, `Win32Backend` struct + state maps, `Backend` impl dispatch, re-exports | 1,500 |
| `win32/classes.rs` | Window-class registration, `NativeGuiRsApp`, `NativeGuiDataGrid` class, `window_proc` / `data_grid_window_proc` entry points | 1,200 |
| `win32/controls.rs` | `create_widget` and per-kind construction helpers, standard-control subclass installation | 1,800 |
| `win32/setters.rs` | Property application: text, checked, value/range/step, selection, backgrounds, tooltips, enabled/visibility | 1,600 |
| `win32/content.rs` | Data list/grid/tree/tab content, `DataGridModel` plumbing, per-cell metrics | 1,400 |
| `win32/menus.rs` | Menu creation/attachment, dynamic rows, context menus, `WM_COMMAND` menu mapping | 900 |
| `win32/dialogs.rs` | Confirm dialogs, file chooser, picker data, close guards | 900 |
| `win32/painting.rs` | GDI canvas replay, `WM_CTLCOLOR*` brush handling, DataGrid paint, demo cube | 1,400 |
| `win32/accessibility.rs` | `A11ySnapshot`, `IAccessible` implementation, `WM_GETOBJECT`, accessibility subclass composition | 1,300 |
| `win32/events.rs` | `WM_BRIDGED_*` constants, `map_message_to_event`, input translation, focus bridging | 1,200 |
| `win32/layout.rs` | `layout_plan`/reflow helpers, DPI conversion, natural sizes | 800 |

The split follows the clusters reviewers already cite in bug reports ("the
bridging path", "the paint path", "the accessibility subclass"), so module names
become shared vocabulary rather than an invented taxonomy.

## Extraction sequence

Each step is independently shippable and reversible; stop at any step without
leaving the tree inconsistent.

1. **Skeleton.** Create `crates/native-gui-win32/src/` with an empty `mod.rs`-equivalent
   declaration block in the root file; move only free helpers (wide-string
   formatting, DPI math) into `layout.rs`. *Verification:* the standard Win32
   lane below.
2. **Accessibility.** Move `A11ySnapshot`, the COM implementation, the
   `WM_GETOBJECT` answers, and the accessibility subclass composition.
3. **Painting.** Move GDI canvas replay, `WM_CTLCOLOR*` handling, the DataGrid
   painter, and `draw_demo_cube`.
4. **Menus.** Move menu construction/attachment, dynamic rows, and the
   `WM_COMMAND` menu map.
5. **Content and setters.** Move content APIs and the setter family (together —
   they share the per-kind state helpers).
6. **Dialogs and events.** Move the dialog/picker/guard code and the
   `map_message_to_event` bridging cluster.
7. **Classes and controls.** Move window-class registration and construction
   helpers last, when everything else has settled around them.

*Per-step verification (Windows host):*

```powershell
cargo check --features windows-backend --lib
cargo test --features windows-backend --lib
cargo check --examples --features windows-backend
cargo clippy --all-targets --features windows-backend -- -D warnings
powershell -NoProfile -File scripts/run_windows_widget_examples.ps1   # smoke, end of refactor
```

Plus a line-count checkpoint per step (`windows_win32.rs` should shrink
monotonically) and a grep proving no moved item changed `cfg` gating.

## Execution trigger

- **Hard trigger:** `windows_win32.rs` reaches **14,000 lines** (measured with
  `wc -l` at a release checkpoint or when a contributor files it).
- **Soft triggers:** two consecutive PRs whose diffs touch three or more distant
  regions of the file, or repeated review comments about navigation.

Until the trigger fires, the file is cold storage: no speculative extraction.
When it fires, claim a backlog row per step (seven rows), land them in
sequence, and update `docs/guides/backend-development.md` §3, AGENTS.md's
one-file-per-lane phrasing, and Chapter 19's structure paragraph in the same
session as step 1.

## Non-goals

- No behavior changes, no API changes, no new crates, no file renames beyond the
  new submodules.
- No GTK/Cocoa extraction: both lanes are below the threshold and their
  single-file shape still serves contributors.
- No speculative abstraction layer over the Win32 API — modules organize
  existing code, they do not wrap it.

## Risks

| Risk | Mitigation |
|---|---|
| Merge conflicts with in-flight lane work | Execute only when no Win32 row is claimed; one step per backlog item |
| Moves silently change behavior | Moves are verbatim; the per-step test/clippy/smoke gates compare before/after |
| Test visibility across modules | Keep `#[cfg(test)]` modules with their moved code; the lane's test count must stay constant per step |
| Contributor confusion mid-refactor | The root file's module block is the map; CONTRIBUTING gets a one-paragraph note when step 1 lands |

*Sources:* `crates/native-gui-win32/src/lib.rs` (measured 2026-09-24),
`docs/guides/backend-development.md`, `docs/backlog.md` (`B-415`),
[`native-gui-docs/defense/defense-reexamination-2026-09-16.md`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/defense/defense-reexamination-2026-09-16.md).
