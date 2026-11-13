# Chapter 29 — Case Study: A File Manager

![Chapter 29 Illustration](../media/ch29-1792464250107-9a05bf93.jpg)

> **The Exchange of Domains**  
> *In a stone-walled tower room adorned with castle tapestries, two figures sit opposite each other across a broad wooden table. A woman in an emerald cloak embroidered with ravens studies a treaty, while a scarred gentleman offers a glass vial of glowing purple elixir. Between them lies a map partitioned into colored domains, charting the careful custody and transfer of precious artifacts.*
>
> **The Engineering Reality**  
> Two parties, one map, and a careful agreement about who holds what: that is a file manager. Files move between folders and panes, and every move needs rules. This chapter builds the repository's largest app in three phases: a browsing core you can test without a disk, then folder trees, tabs, search, and properties, then context menus, drag-and-drop, bookmarks, and two side-by-side panes, all with native controls.

Everyone has used a file manager: Explorer on Windows, Finder on a Mac, Files on
Linux. It looks simple until you build one. What happens when you paste a file into
a folder that already has one with that name? When you drag a folder into itself?
When a copy is halfway done and the user hits Cancel?

The file manager is the repository's largest app and its best-documented one. It
started from fifteen user stories (`GH-020`…`GH-034`), short descriptions of what a
user wants to do, collected in a PRD (product requirements document) and built in
three phases. Along the way, some of what the app needed did not exist in the
library yet, so the library grew. If Part II taught you the parts, this chapter
shows the assembly, including the places where the assembly needed *new machinery*.
That is usually the most instructive part of any real project.

**In this chapter:**

- Phase 1: the browsing core behind an `Fs` trait.
- Phase 2: folder trees, tabs, search, properties — and the library gaps they forced.
- Phase 3: context menus, drag-and-drop, bookmarks, dual panes.
- The headless twin and what its scenarios cover.
- Five decisions worth stealing.

## The shape

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Dual-pane file manager on Windows Win32](../../docs/screenshots/windows/apps/gui_file_manager.png)](../../docs/screenshots/windows/apps/gui_file_manager.png)<br><sub>Win32 Native</sub> | [![Dual-pane file manager on macOS Cocoa](../../docs/screenshots/macos/apps/gui_file_manager.png)](../../docs/screenshots/macos/apps/gui_file_manager.png)<br><sub>Cocoa AppKit</sub> | [![Dual-pane file manager on Linux GTK4](../../docs/screenshots/linux/apps/gui_file_manager.png)](../../docs/screenshots/linux/apps/gui_file_manager.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 29.1: The File Manager case study running across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_file_manager).* 

```text
examples/common/file_manager_core.rs      the model: Fs trait, RealFs, MockFs, FileManagerModel
examples/common/file_manager_ops.rs       shared UI helpers: places, row formatting, prompt dialogs, progress
examples/common/file_manager_bookmarks.rs versioned bookmark persistence
examples/gui_file_manager.rs              the native shell (menus, panes, grid, tree, tabs)
examples/mock_file_manager.rs             the headless walkthrough (21 scenarios)
```

```mermaid
flowchart TD
    subgraph MODEL["File Manager Core (common/file_manager_core.rs)"]
        FMM["FileManagerModel\nCurrent Dir, Selection, History, Bookmarks"]
        FS["Fs Trait\nlist(), rename(), copy(), delete()"]
        RFS["RealFs (std::fs)"]
        MFS["MockFs (In-Memory Tree)"]
        
        FMM --> FS
        FS -.-> RFS
        FS -.-> MFS
    end

    subgraph WORKER["Background Scanner"]
        PROXY["UiProxy (Bounded Channel)\nStreams directory entries without UI freeze"]
    end

    subgraph SHELL["Dual-Pane Native Shell (gui_file_manager.rs)"]
        TREE["Left Pane: TreeView / Places\n(Hierarchical navigation)"]
        GRID["Right Pane: DataGrid / ListView\n(Virtualized entry list)"]
        MENU["Menus & Native Context Actions\n(Copy, Paste, Trash, Rename)"]
    end

    MODEL --> PROXY
    PROXY --> SHELL
```
*Figure 29.2: File Manager Architecture: decoupling filesystem operations behind the `Fs` trait with asynchronous directory streaming into dual-pane native presentation.*

The core line count is modest and the test count is not: 29 `#[cfg(test)]`
scenarios in the core alone. That ratio — model small, tests heavy — is the case
study's first and most important number.

## Phase 1 — Browsing core (`FS-001`)

The requirement, from the PRD: navigation, places, breadcrumbs, open, new folder,
rename, trash delete, copy/move, filter, status bar — with a **backend-agnostic
core** behind a filesystem abstraction, because tests must not touch the real
filesystem.

The answer:

```rust
pub trait Fs {
    fn list(&self, dir: &Path) -> Result<Vec<Entry>, FsError>;
    fn create_dir(&self, path: &Path) -> Result<(), FsError>;
    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError>;
    fn copy(&self, from: &Path, to: &Path) -> Result<(), FsError>;
    fn delete(&self, path: &Path) -> Result<DeleteOutcome, FsError>;
    // ...
}

pub struct RealFs;   // std::fs + `open`/`trash` crates
pub struct MockFs;   // in-memory tree for tests and the twin
```

`FileManagerModel` owns the state — current directory, selection, history (back and
forward stacks), clipboard (cut/copy), filter, hidden-file visibility, operation
progress, and the last error — and every operation is a model method returning
domain outcomes (`DeleteOutcome::Trashed` / `PermanentlyDeleted`,
`AlreadyExists`, `TrashFailed`, …).

Three things this bought immediately:

1. **`MockFs` makes the twin real.** `mock_file_manager` exercises browse, navigate,
   filter, hidden, open, new folder, rename, copy/cut/paste, trash delete, back/
   forward history, permanent delete, multi-select, and error paths — fifteen
   scenarios, zero disk I/O, deterministic everywhere.
2. **Policy questions got one home.** Cross-device moves, overwrite collisions,
   refusing to move a folder into its own subtree — all live in the core with unit
   tests, not in event handlers.
3. **The shell could stay a shell.** The GUI file (`gui_file_manager.rs`) is menus,
   panes, and event translation written against model methods whose semantics were
   already proven.

## Phase 2 — Trees, tabs, search, properties

Phase 2 is where the application *pulled* library capabilities into existence, and
the backlog rows read like a works-cited list of Part II:

- **Folder tree sidebar** needed tree content → the library gained `TreeItem` +
  `Ui::set_tree_items` with the indented-rows first cut (`B-039`, FS-201). The app
  then built expansion as *rebuild-with-expanded-set* against that contract — a
  pattern that names the first cut's limits (Chapter 13's note comes from here).
- **Multi-tab browsing** needed independent per-tab state → the model simply became
  `Vec<FileManagerModel>` with an active index; the tab *bar* was rebuilt from
  buttons (the `Tabs` widget has no label setter at the time — a library gap the
  app documented instead of hacking around, `B-042`).
- **Recursive search** needed cancellation and progress → `FileManagerModel::search`
  with a bounded walk (100k entries), a progress callback, and a cancel flag — the
  Chapter 15 patterns exercised end to end.
- **Properties dialog** reused the phase-1 dialog helpers; **multi-select** gained
  `selected_indices` + `MultiSelectionChanged` (`B-040`, FS-202).

The lesson the phase teaches: when the app needs behavior the API lacks, the project
*extends the library first* (doc-first in the roadmap), then consumes it — never a
`#[cfg]` workaround inside the example. The backlog rows exist; the pattern is the
AGENTS.md convention in practice.

## Phase 3 — Ops, drag-and-drop, polish

The third phase is the most "real application" of all, because it is about direct
manipulation:

- **Context menus** (`B-046`): `Ui::attach_context_menu(widget, menu)` landed with
  Mock/GTK/Win32 parity; the app attached one ops menu (Open/Rename/Copy/Cut/Paste/
  Delete/Properties) to the grid, the places list, *and* the tree.
- **Drag-and-drop** (`B-047`/`B-048`): `set_row_drag` declared the grid as source and
  tree/places as targets; `Dropped` events map screen rows through
  `visible_entries()` and move via `FileManagerModel::move_paths_to` — cross-device
  fallback, progress callback, and subtree-refusal all in the core.
- **Bookmarks** (`B-049`/`B-050`): versioned JSON under `app_data_dir`, validation on
  load, dedupe on add (Chapter 16's pattern); the Go menu adds/removes, the places
  list shows them after Home with an ASCII marker.
- **Dual pane**: a second grid pre-created hidden (no re-parenting), with its own
  model; the View menu toggles it. Creating both panes up front and toggling
  visibility is the pattern; window surgery is not.
- **Shell polish** (`B-482`/`B-485`): the breadcrumb chain moved to its own row below the
  navigation row (four buttons plus path and filter fields left no room, and the
  last crumbs were pushed past the window edge), grid rows lead with a plain
  `dir`/`img`/`txt`/`zip`/`snd`/`vid`/`pdf` tag instead of an emoji glyph — a GDI
  list box has no color-emoji fallback, so the emoji set rendered as tofu boxes on
  the Windows lane — and double-click finally means "go": the shell consumes
  `UiEvent::Activated` to enter folders, launch files, toggle tree nodes, and
  switch places. That needed the Win32 gesture split too: a row drag now arms from
  press plus pointer movement (the old double-click-to-drag made activation
  impossible), and the release hit-tests the control under the pointer so rows
  drag from the grid onto the tree or places.
- **Keyboard contract** (`B-486`): GH-032's shortcut set is registered on the menu
  items — `Ctrl+O` open, `Ctrl+Shift+N` new folder, `F2` rename, `Delete`,
  `Ctrl+C/X/V`, `F5` refresh, `Ctrl+F` find, plus `Ctrl+T`/`Ctrl+W` — and every menu
  label carries the shared `&` access key. Enter on the grid opens the selection
  (arrows stay native), the editable path bar navigates through `TextSubmitted`,
  and the shared prompt dialog is keyboard-complete: focus moves into the input on
  show, Enter submits, Escape cancels from any focused widget, and the rename
  prefill selects the basename so typing replaces the name and keeps the extension.
  The wiring surfaced a lane-level rule worth knowing: a registered accelerator
  must not steal a focused text control's editing keys (`Ctrl+C/X/V`, `Delete`, ...),
  or pasting into the rename field would also run the app's file Paste — the Win32
  pump now exempts exactly that class (FS-312, Chapter 9).
- **Dialog layout** (`B-646`): the shared helper handles prompt, confirm, and message
  modes in one secondary window. It wraps long and multiline messages, lays out OK
  and Cancel in separate positions, computes geometry before showing, and registers
  the dialog as another layout root. A dialog-specific resize handler reflows the
  current message and actions while preserving the prompt's input focus and the
  confirm/message OK focus. The focused helper tests assert message preservation,
  positive geometry, button separation, and non-overlap across modes and sizes.
  These are Mock geometry checks; the Cocoa-feature test/build lane does not by
  itself prove live AppKit text bounds or a state-specific screenshot.
- **Background transfers** (`B-487`): paste, move, and search ran synchronously in
  the event loop, so a large copy froze the window — the clearest argument this app
  makes for the task pipeline. The core grew caller-owned seams —
  `Fs::copy_cancellable` chunks real copies at 64 KiB and polls a cancel predicate
  per chunk (removing the partial target), `paste_into`/`move_into` aggregate byte
  totals across items, and `search_entries` reports `(visited, cap)` against the
  100k `SEARCH_SCAN_CAP` — and the shell spawns workers through
  `Ui::task_proxy`/`TaskToken`, filtering `TaskEvent::{Progress, Finished, Failed}`
  by the active token's id. A Cancel button appears only while an operation runs;
  the typed `AlreadyExists` error travels back over a channel so only the UI thread
  reopens the overwrite prompt; the twin gained the two worker-pipeline scenarios
  (progress to 100, then a pre-cancelled token stopping the copy cleanly).

One decision in this phase deserves its own paragraph, because it is exactly the
kind of judgment call this book exists to make legible: **the file grid switched
from `DataGrid` to `ListView`.** The `DataGrid` had no row-selection/drag
events on GTK at the time; rather than bend the library in a hurry or fake drag with
gestures, the app used `ListView` with fixed-width composed rows (`Type | Size |
Modified`, the leading type tag replacing the earlier emoji glyph). The trade-off —
losing cell-level features, gaining per-row identity and
drag — was recorded, and `B-031` (DataGrid selection/activation events) tracks the
library work that would allow the reverse. **Applications may choose around a gap;
they must document the choice.** That is the rule.

## The twin

`mock_file_manager` runs with default features and reports:

```text
mock_file_manager PASS — 21 scenarios, 10 widgets, 3 visible entries, status: 3 items (4.2 KB)
```

Its scenario list doubles as the acceptance test the PRD asked for: listing, hidden
exclusion, navigation/sorting, open outcome, new folder + rename + trash deletion
with outcome assertions, copy-paste, filter, hidden toggle, cut-paste move
semantics, history, permanent delete, multi-select totals, empty-selection errors —
a drag-move plus Mock assertions for context-menu and drag wiring, and the two
worker-pipeline scenarios (a real thread posting monotonic progress to 100, then a
pre-cancelled token leaving no partial target). It is also the
repository's designated proof that the FS-001 "testable core" promise mostly held:
the copy, move, delete, and cancel paths had headless tests before they had GUI
bugs. The rename collision above is the exception that shows why the rule matters,
because it is exactly the case no scenario covered.

## Five decisions worth stealing

1. **Abstract the platform you touch most.** The `Fs` trait (with `MockFs`) is what
   makes a filesystem app testable; the same move applies to clocks, networks,
   and registries.
2. **Ship the reduced first cut, name it in the docs, keep the contract.**
   `TreeItem`'s indented rows shipped real value while the full tree model was
   designed; the caveat traveled with it.
3. **Put every policy in the core.** Overwrite, subtree, cross-device: model
   methods with tests — the event loop never decides policy.

   > **Honesty.** Rename does not follow this rule yet. At this edition's code,
   > `rename_selected` and `rename_path` in
   > `apps/native-gui-examples/examples/common/file_manager_core.rs` call
   > `Fs::rename` without checking whether the new name is already taken. On Linux
   > the real filesystem then replaces the existing file without asking. A
   > November 2026 exercise pass found this, and backlog row `B-1451` tracks the fix
   > that gives rename the same overwrite prompt that paste already has.
4. **One shared helper module per app family.** `file_manager_ops.rs` (dialogs,
   row formatting, progress math) prevented the same dialog choreography from being
   written four times. When two handlers want the same widget dance, extract the
   dance.
5. **Document around gaps, don't contort around them.** The `DataGrid`→`ListView`
   pivot, the button-based tab bar, the create-once dialog windows: each is a
   recorded decision with a backlog pointer, not a hidden hack.

## Stories to scenarios: the acceptance matrix

The PRD's fifteen user stories and the twin's scenarios form a structured traceability matrix;
this table is how the file manager reads at the tracked version. Use it as the template
for your own app: every story names the scenario that proves it, and scenarios can serve
multiple related stories.

| Story (PRD) | Twin scenario | Also proven by |
|---|---|---|
| GH-020 browse/navigate | listing + hidden exclusion, navigation/sorting, back/forward history | core unit tests, Enter/double-click open (`B-485`) |
| GH-021 open with the default app | open outcome | core tests |
| GH-022 create, rename, delete | new folder + rename round trip, trash delete with `DeleteOutcome`, permanent delete, empty-selection errors | confirm-flow scenarios, ops helper tests |
| GH-023 copy/move with progress | copy-paste, cut-paste move semantics, drag-move + subtree refusal | `move_paths_to` tests, worker-pipeline scenarios + `copy_cancellable` tests (`B-487`) |
| GH-024 filter and search | filter, bounded recursive search | progress/cancel paths, `search_entries` cancellation test |
| GH-025 places, breadcrumbs, status | filter + multi-select totals, status strip | core tests |
| GH-026 tabs | per-tab model independence | shell smoke |
| GH-027 folder tree | tree rebuild with expanded set | Mock tree assertions |
| GH-028 multi-select | multi-select size in status | `B-040` functional test |
| GH-029 properties | per-file + aggregate properties | ops helper tests |
| GH-030 context menu | ops menu routes | Mock attach assertions |
| GH-031 drag-and-drop | drag-move + subtree refusal | `move_paths_to` tests |
| GH-032 keyboard operation | shortcut set + dialog keyboard routing | shell wiring, Win32 editing-stroke test (`B-486`) |
| GH-033 headless verification | the walkthrough itself | CI |
| GH-034 native feel on Linux/Windows | per-lane captures and shell parity | screenshot gallery |

Dual pane and bookmarks are app extensions beyond the PRD stories: the twin covers
them through shell smoke and unit tests, and they are named here rather than folded
into a story they do not belong to.

Reading the matrix in reverse is just as useful: when a story changes in the PRD,
the row tells you exactly which scenario must change with it — and when a scenario
is flaky or must be deferred, the row names the user-visible promise at stake.

## Summary

- The file manager was built in three phases: a browsing core, then trees, tabs, and
  search, then file operations, drag-and-drop, bookmarks, and dual panes. Its shape
  is the one every case study uses: an `Fs` trait with a fake `MockFs`, a core full
  of rules (29 unit tests), small shared UI helpers, a thin native shell, and a
  headless twin with 21 scenarios.
- Phase 2 shows how an app improves a library: the app needs something, the design
  is written down first, the library gains it (`TreeItem`, multi-select, search
  support), and the app uses it.
- Phase 3 shows direct manipulation. Context menus and drags arrive as events that
  carry row indexes, and the actual *moves* happen in the core.
- When `DataGrid` could not do the job yet, the app switched to `ListView` and wrote
  down why. That is the model for working around a gap.
- The twin's scenarios are the PRD's acceptance criteria turned into code you can
  run. Where a case is missing, such as renaming onto an existing name, a bug can
  slip through.

## Try it

1. Run the walkthrough and read the scenario names; match each to the PRD story
   (`GH-020`…`GH-034`) it satisfies. Note which stories needed *library* rows as well
   as app rows.
2. Read `file_manager_ops.rs`'s dialog builder and trace one confirm flow
   (delete-with-fallback) through tokens, model outcomes, and the twin.
3. Take your own app and apply the five decisions as a checklist; identify the
   abstraction you are missing (your `Fs`) and the policy currently hiding in a
   handler.

*Sources:* `docs/prds/prd-file-manager.md`, `apps/native-gui-examples/examples/common/file_manager_core.rs`,
`apps/native-gui-examples/examples/common/file_manager_ops.rs`, `apps/native-gui-examples/examples/common/file_manager_bookmarks.rs`,
`apps/native-gui-examples/examples/gui_file_manager.rs`, `apps/native-gui-examples/examples/mock_file_manager.rs`,
`docs/backlog.md` (`B-022`, `B-039`…`B-050`, `B-646`).

**Next:** [Chapter 30 — Case Study: A Paint App](ch-30-paint-app.md) →
