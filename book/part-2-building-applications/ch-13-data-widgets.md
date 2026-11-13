# Chapter 13 — Data Widgets: Lists, Trees, and Grids

![Chapter 13 Illustration](../media/ch13-1792461527709-1dcb8437.jpg)

> **The Council of Records**  
> *Cloaked figures gather in solemn assembly around an immense oak conference table beneath gothic lancet windows. At the head sits a leader with a bell talisman, while an officer gestures toward an open ledger of covenants. Maps with wax seals cover the board, and in the foreground, a single pristine white rose is cataloged under a glass bell jar labeled "NULL & VOID".*
>
> **The Engineering Reality**  
> The ledger on the council table is the whole story of the kingdom, and a clerk reads only the page in front of them. Most desktop apps are a ledger too: files, messages, tasks, rows of numbers. This chapter covers the four data widgets — `DataList`, `ListView`, `TreeView`, and `DataGrid` — how to feed them, how selection and drag-and-drop work, and how a virtual grid model lets a big table hand the screen only the rows it is showing.

Most desktop applications are, at heart, a table. Files, messages, tasks, inventory,
results — the data widget is where your core model meets the user's eyes, and where
scale, selection, and identity bugs concentrate. This chapter covers the shared
data-widget family — `DataList`, `ListView`, `TreeView`, `DataGrid` — their models,
their event contracts, their drag-and-drop integration, and the patterns that keep
large data sets manageable.

**In this chapter:**

- The data widget family and when to reach for each.
- Row content APIs: items, columns, keyed rows, and virtual models.
- Selection: single, multi, activation, and identity rules.
- Trees: `TreeItem` and the indented-rows first cut.
- Grids: attributes, editors, renderers, spans — and the `DataGridModel` trait.
- Drag-and-drop between data widgets, and external file drops.
- Rendering discipline: write only what changed, and how to test it.

## The family

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Data grid on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png)](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png)<br><sub>Win32 Native</sub> | [![Data grid on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_data_grid.png)](../../docs/screenshots/macos/widgets/gui_widget_data_grid.png)<br><sub>Cocoa AppKit</sub> | [![Data grid on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_data_grid.png)](../../docs/screenshots/linux/widgets/gui_widget_data_grid.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 13.1: The DataGrid widget (gui_widget_data_grid) across Windows Win32, macOS Cocoa, and Linux GTK4, showing the same five task rows under ID, Task, Owner, Status and Priority columns. Only the macOS capture shows a selected row, taken after a status sort. The Windows and Linux captures show the grid at launch with no selection.*

| Widget | Native mapping (Win32 / GTK4 / Cocoa) | Use for |
|---|---|---|
| `DataList` | `LISTBOX` / `ListBox` / `NSTableView` | Simple homogeneous lists (places, bookmarks, choices) |
| `ListView` | `LISTBOX`, or report-mode `SysListView32` once it has columns / `ListBox` / `NSTableView` | Rows with several columns; drag sources/targets |
| `TreeView` | `LISTBOX` with indented rows / `ListBox` with indented rows / `NSOutlineView` | Hierarchies (folders, outlines) |
| `DataGrid` | the library's own `NativeGuiDataGrid` window class / a custom-drawn `DrawingArea` / `NSTableView` with grid lines | Tabular data with cell-level features |

On Win32 and GTK the tree is still the "first cut" this chapter describes below:
indented, selectable rows rather than the platform's expand-and-collapse tree
control. Cocoa already uses a real outline view.

They share the event vocabulary from Chapter 9 (`SelectionChanged`,
`MultiSelectionChanged`, `Activated`, `GridCell*`), the drag-and-drop pair
(`DragStarted`/`Dropped`), and the identity rule: **prefer indices, never titles.**
They differ in content model and capability richness, which is exactly what the rest
of this chapter maps out.

## Content: items, rows, and models

Three levels of content API exist, and choosing correctly decides your app's
scalability.

### Items and rows (eager)

```rust
ui.set_data_list_items(list, &["Home".into(), "Documents".into()])?;

ui.set_data_grid_rows(grid, &[
    vec!["report.txt".into(), "12 KB".into(), "2026-09-14".into()],
    vec!["notes.md".into(),  "4 KB".into(),  "2026-09-13".into()],
])?;
```

Eager content is simple and right for hundreds of rows. The whole vector crosses the
seam on each write, so it is also a place to apply the sync discipline: rebuild only
when the data changed (below).

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![DataList on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_data_list.png)](../../docs/screenshots/windows/widgets/gui_widget_data_list.png)<br><sub>Win32 Native</sub> | [![DataList on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_data_list.png)](../../docs/screenshots/macos/widgets/gui_widget_data_list.png)<br><sub>Cocoa AppKit</sub> | [![DataList on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_data_list.png)](../../docs/screenshots/linux/widgets/gui_widget_data_list.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 13.2: The DataList widget rendering homogeneous list items across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_data_list).*

### Columns and keyed updates

Two newer shared-model paths build on the same write. A `ListView` spec can carry
**columns** (`ColumnSpec`: title plus optional width) and a matching `list_rows`
matrix — an empty column list keeps the shipped single-column contract, missing
trailing cells render empty, and extras are ignored (`B-528`). **Keyed updates**
run the other way: `Ui::set_rows_keyed` diffs a keyed `RowSet` (`RowKey`
identity), forwards only the changed rows, and returns a `RowDelta`; the
companion reads `clear_selection`, `visible_anchor`, `rows_end_visible`, and
`selected_row_key` keep selection and scroll position observable across the patch
(`B-396`, B-737). `rows_end_visible` lets a live log or chat decide whether new
rows should follow the tail. If native scroll restoration fails after a keyed
write, `set_rows_keyed` returns that error rather than silently discarding it;
the row model still reflects the rows already applied. Native
mappings are live across Win32 (`B-568`), GTK4 (`B-569`), and Cocoa (`B-570`),
with in-place patches on same-length updates, native scroll anchoring, and
real-app adoption in the file manager and photo gallery (`B-571`).

Under B-1278, the incremental row-delta calculus (`diff_row_ops` and
`apply_row_ops`) is backed by a formal differential and property bisimulation
test suite (`crates/native-gui-core/tests/row_delta_bisimulation.rs`). Across
10,000 pseudo-random mutations—arbitrary insertions, deletions, re-orderings,
and slice swaps—the property test asserts strict observational bisimulation
between applying fine-grained row-delta operations and performing full vector
replacement: both paths yield identical sequence ordering, element state, and key
invariants.

### Trees

`TreeView` content is hierarchical:

```rust
use native_gui::TreeItem;

let tree = TreeItem::new("Projects")
    .with_child(TreeItem::new("Native GUI").with_child(TreeItem::new("src")))
    .with_child(TreeItem::new("notes"));

ui.set_tree_items(tree_view, &[tree])?;
```

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![TreeView on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png)](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png)<br><sub>Win32 Native</sub> | [![TreeView on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_tree_view.png)](../../docs/screenshots/macos/widgets/gui_widget_tree_view.png)<br><sub>Cocoa AppKit</sub> | [![TreeView on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_tree_view.png)](../../docs/screenshots/linux/widgets/gui_widget_tree_view.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 13.3: TreeView presentation across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_tree_view); Cocoa renders native disclosure triangles, whereas Windows and GTK display flat indented text rows without visible expand/collapse affordances.*

> **Honesty.** The first cut renders trees as *selectable indented rows* — the
> library flattens `TreeItem`s with `indented_rows()` (two spaces per depth) and
> reports plain row selections. Expand/collapse event models are designed in
> `docs/roadmaps/widget-expansion-roadmap.md` (FS-006) and land as capabilities arrive. The
> file manager demonstrates the working pattern: rebuild `set_tree_items` with the
> expanded set each time navigation changes, and map row indices to paths in
> parallel (Chapter 29).

### Virtual models (lazy)

`DataGrid` accepts a **model** — the extensibility path for large or computed data.
The trait is deliberately small:

```rust
pub trait DataGridModel {
    fn row_count(&self) -> usize;
    fn col_count(&self) -> usize;
    fn value_at(&self, row: usize, col: usize) -> String;

    // Optional phases, each with a default:
    fn get_attr(&self, _row: usize, _col: usize) -> Option<GridCellAttr> { None }
    fn set_value_at(&mut self, _row: usize, _col: usize, _value: String) {}
    fn get_editor(&self, _row: usize, _col: usize) -> Option<GridCellEditor> { None }
    fn get_renderer(&self, _row: usize, _col: usize) -> Option<GridCellRenderer> { None }
    fn cell_span(&self, _row: usize, _col: usize) -> (usize, usize) { (1, 1) }
}
```

`SimpleDataGridModel { rows: Vec<Vec<String>> }` implements the required trio over a
string matrix — the compatibility bridge to the eager API. Implement the trait
yourself when rows are computed (a virtualized log view), when cells carry
attributes (`GridCellAttr`: background/text colors, alignment, bold/italic/size),
when cells are editable (`GridCellEditor::Text`/`Boolean`/`Enum`/`Number`), or when
cells render richly (`GridCellRenderer::Text`/`Boolean`/`Canvas` — yes, a canvas
scene per cell).

The optional-method design is the same additive-contract instinct as the `Backend`
trait, one level down: implement three methods and you have a grid; implement
seven and you have a spreadsheet.

```mermaid
flowchart LR
    subgraph MODEL["DataGridModel (1,000,000 Logical Rows)"]
        R_ALL["Row 0 .. Row 999,999\nrow_count(), col_count(), value_at()"]
    end

    subgraph VIEWPORT["Visible Viewport Window (e.g. 25 Rows Visible)"]
        direction TB
        V_SLICING["Backend scroll position\nwhich rows are on screen"]
        V_ROWS["Cells drawn this frame\ne.g. rows 1,420 .. 1,445"]
        V_SLICING --> V_ROWS
    end

    subgraph OS_SURFACE["Native Toolkit Display"]
        OS_GRID["Win32 NativeGuiDataGrid / GTK DrawingArea / NSTableView"]
    end

    MODEL -->|lazy on-demand queries| V_SLICING
    V_ROWS -->|draw and bind| OS_GRID
```
*Figure 13.4: A virtual `DataGridModel`: the backend keeps the model and asks `value_at` only for the cells it is about to draw, so a long table never has to be copied into the widget up front.*

### The spreadsheet shape (worked)

The `gui_spreadsheet` example pair (`apps/native-gui-examples/examples/common/spreadsheet_core.rs`) turns that
sentence into a working sheet: a header row, editable data rows, and a computed
totals row in one `DataGridModel`. Three contracts are worth copying:

- **Editor per column role.** `get_editor` returns `Text` for the item column,
  `Number { min, max, step }` for quantity and price, `Boolean` for the tax flag,
  and `None` wherever the sheet stays computed (header row, totals row, totals
  column). `get_attr` formats the header and totals rows bold, right-aligns the
  numeric columns, and leaves everything else on the lane default.
- **Commit through the model, not around it.** A backend that owns the editor
  writes the commit into `set_value_at` and then emits `GridCellEditingFinished`;
  pressing Escape tears the editor down without either call. The app re-applies the
  committed text (idempotently) so its own copy, the derived totals, and the status
  line move together — and a cancelled edit is a genuine no-op.
- **Validation lives in the commit.** Rejecting `0` or `abc` for a quantity is a
  model decision (`EditOutcome::Rejected`), not a dialog: the stored value and the
  derived cells stay untouched and the reason lands in the status line.

The headless twin (`mock_spreadsheet`) walks ten scenarios over the same rules.
`MockBackend` validates `set_data_grid_model` without retaining the model, so the
walkthrough drives the app-side copy directly — the same copy the native twin keeps
beside the backend's rendering model.

The shell in `apps/native-gui-examples/examples/common/spreadsheet_app.rs` keeps a separate selection
line below the grid, so an edit or copy message cannot hide the selected addresses
and unique cell count. On Win32, GTK4, and Cocoa, click selects one cell, Shift-click
extends a rectangle, Ctrl/Cmd-click toggles individual cells, and dragging selects
a rectangle. `GridSelectionChanged` supplies the complete cell set. A rectangle
is displayed as `A2:C3`; disconnected cells are listed individually.

Use **Copy cells** or **Ctrl+C** while the grid has focus to export that selection
as quoted TSV. Tabs separate columns and CRLF separates rows; embedded quotes,
tabs and newlines are escaped. For disconnected selections, blank fields preserve
the gaps inside the bounding rectangle. Copy reads current model values,
including computed totals. Empty selections and clipboard errors produce a
status message without overwriting the selection line.

> **Platform note.** GTK mouse gestures and exact clipboard text are verified by
> the test in `apps/native-gui-examples/tests/spreadsheet_selection.rs` (run explicitly under
> Xvfb with xdotool). Win32 is verified on Windows workstations. Cocoa achieves full
> cell-range selection, editing, and attribute formatting parity through its
> `NSTableView` column/cell selection bridge (`DataGridModel` / `GridCellAttr`, B-874, B-1052).

The CSV workbench example pair (`gui_csv_editor` and `mock_csv_editor`) uses a
disk-backed document core in `apps/native-gui-examples/examples/common/csv_editor/`. It previews a
bounded import before confirmation, pages a bounded number of records into the
grid, and provides a cell inspector, edit history, and explicit copy/paste
actions. The interaction layer keeps a rectangular selection by stable record
ID, clamps keyboard navigation, maps conventional undo/redo/copy/paste/select-all
shortcuts, and caps quoted TSV operations at 1 MiB and 16,384 cells. Paste is
parsed with CSV quoting rules and applied as one transaction; it refuses to add
rows or columns. Every art-capable command button carries a stock-art role
(Chapter 12), so the same shell reads as native chrome on each lane.

You can also use the File, Edit, and View menus to run the same commands.
Open CSV and Export visible activate the existing file choosers; the other
menu commands reuse the button handlers. File > Close follows the window's
unsaved-edit confirmation, so cancelling leaves the document open. Menu
shortcuts include Ctrl+O, Ctrl+Shift+E, Ctrl+Z, Ctrl+Y, Ctrl+C, and Ctrl+V;
the backend maps the accelerator notation to its native conventions.
Mock tests replay the action tour through both buttons and menu items and
require identical visible state.

This is an early editor shell, not a finished spreadsheet or a large-file
responsiveness claim. Indexing the next page is synchronous, import choices
currently accept the detected recommendation, and the shell does not write edits
back to the source file: Close asks you to discard them, and **Export visible**
writes a new file instead. The core underneath has moved further — its
`persistence.rs` module (crash-resistant saving, external-change protection,
spreadsheet-safe export) and the B-704–B-708 rows are closed — but the shell has
not been wired to that save path yet. The GTK and Mock lanes compile and the Mock
walkthrough exercises the shared workflow; Win32/Cocoa runtime editing and native
capture evidence are not yet established.

## Selection, activation, identity

Selection events and their contracts (all from Chapter 9, restated with the data
widgets in hand):

```rust
// Single selection and pickers:
UiEvent::SelectionChanged { widget_id, selected: Option<String>, index: Option<usize> }
// Multi-select lists/trees (enabled by set_selected_indices / backend modes):
UiEvent::MultiSelectionChanged { widget_id, indices: Vec<usize> }
// Double-click / row activation:
UiEvent::Activated { widget_id, index: Option<usize> }
```

Rules that keep selection bugs out of your app:

- **`index` is authoritative; `selected` is a label.** Titles are not unique — this
  repository's file manager once identified rows by name, and an early review
  (`B-017`) fixed the whole family of bugs by making position the identity. If the
  lane cannot report an index, your fallback logic lives behind one helper — the
  file manager's `row_index` — never scattered through handlers.
- **Keep a stable key in your model.** Indices shift when the list is filtered or
  rebuilt; the durable pattern is `Vec<Row>` in your core plus a parallel
  `Vec<Key>` (paths, ids), mapping index → key at the boundary. The todo board's
  id-based actions (`B-016`) are the reference: queued double-clicks can no longer
  act on the wrong task because actions carry ids, not positions.
- **Multi-select needs explicit wiring.** `set_selected_indices` both selects and
  switches the widget into multi-select mode on lanes that support it
  (`LBS_MULTIPLESEL` on Win32, `SelectionMode::Multiple` on GTK); the event reports
  the full set, not a delta.

## Drag and drop

Row drag-and-drop is a two-sided declaration plus an event pair:

```rust
ui.set_row_drag(grid, true, false)?;    // grid rows can be dragged out
ui.set_row_drag(tree, false, true)?;    // tree accepts drops
```

- `DragStarted { widget_id, indices }` — the drag began, carrying the dragged rows
  (usually the current selection). Applications can ignore it; it exists for drag
  affordances.
- `Dropped { widget_id, target_index, source_indices }` — rows landed on a target
  row. **The app performs the move** through its core model and refreshes
  (immediately, in the next render step).

The event payloads carry *indices*, and that is a feature: the move semantics —
moves vs copies, cross-folder legality, overwrite policy — are application domain
decisions that belong in your core. The file manager's `Dropped` handler maps screen
rows through `visible_entries()`, refuses into-own-subtree moves in the core, and
refreshes; its headless twin exercises the move without a single pointer event
(Chapter 29). Underneath, lanes implement the mechanics: GTK uses a `DragSource`
with a custom MIME type plus per-row drop targets; Win32's first cut bridges
`LBN_DBLCLK`/`WM_LBUTTONUP` with hit-testing; Cocoa implements the table view's
drag-and-drop data-source methods; all three feed the same `UiEvent` pair.

External file drops have their own switch and their own event:

```rust
ui.set_file_drop_target(window, true)?;
// ...
UiEvent::FilesDropped { widget_id, paths } => { /* import the files */ }
```

This is the OS shell handing you absolute paths from Explorer, Finder, or Nautilus —
the one data-widget-adjacent flow where the source is outside your process.

## Rendering discipline

A data widget rebuilt per frame destroys exactly the state users feel: scroll
position, hover, text selection inside cells. The repository learned this the
expensive way and codified the fix; adopt it from day one.

**Rebuild only what changed.** The todo board's `render()` sends every column's rows
through `Bindings::rows`, which skips any list whose rows have not changed, and
returns a write count; its headless twin *asserts* that an idle render performs zero
writes (`B-016`, DX-005). Implementations of this pattern:

- Route every content write through one `render()`.
- Let `Bindings::rows` (and its `text`/`checked`/`value`/`enabled` siblings) skip
  unchanged values; that is usually all you need.
- Add your own dirty flag only where *building* the rows is expensive (formatting
  thousands of cells, reading the disk), so you skip the work, not just the write.
- Assert the idle-write count in a headless test. If your test can't observe zero,
  your UI is doing per-frame native writes.

**Never rebuild to reflect selection.** Selection is state *in* the widget; rebuilding
rows resets it. Update selection with `set_selected_index`/`set_selected_indices`,
and if your backend's selection event is the source of truth for your model, treat
rebuilds as model changes — not as a refresh mechanism.

## A worked shape: the file grid

Putting the chapter together, here is the file manager's grid, condensed to its
skeleton:

<!-- sample: standalone crate=native-gui -->
```rust
// Core: Vec<Entry> + selection + sort
// Widget: ListView (rows: kind glyph + name | size | modified)
// Sync: render() writes rows only when `entries_dirty`
// Events:
//   SelectionChanged { index } -> model.select(index)
//   Activated { index }        -> model.open(index)
//   Dropped { target_index, source_indices } -> model.move_paths(...)
//   FilesDropped { paths }     -> model.import(paths)
```

The widget code is one screen; the decisions — sorting, hidden files, overwrite
policy, move legality — all live in the core and are covered by its 18 unit tests.
That ratio is the chapter's real lesson.

## A sort-and-filter pipeline

Every data-heavy screen eventually grows the same pipeline, and its order is a
correctness question, not a style choice. The file manager's listing and the grid
demo's task table both converge on this shape:

```text
walk/scan (I/O)  →  Vec<Row> (full data, stable keys)
                          │  filter(predicate over row fields)
                          ▼
                      Vec<&Row>           (borrowed view, original order kept)
                          │  sort_by(active sort key, stable tiebreaker)
                          ▼
                      Vec<&Row>           (display order)
                          │  map(display strings) + prefix glyphs
                          ▼
                      set_rows(...)       (one write per rebuild)
```

Why this order, and where each part lives:

1. **Scan once; keep everything.** Filtering and sorting operate on the in-memory
   copy, so toggling a filter never touches the filesystem again. For huge sets,
   this is where the gallery's bounded/streamed scanning differs (Chapter 31) — but
   for thousands of rows, one pass is right.
2. **Filter as a view, not a mutation.** `Vec<&Row>` borrows; the underlying rows
   stay stable. Rebuilding the display never loses data.
3. **Sort with a stable tiebreaker.** Sort by the active key, then by a stable key
   (name, id) so equal rows do not shuffle between renders — the kind of detail
   users notice as "the list twitches".
4. **Map to display strings at the boundary.** Formatting (sizes, dates, type
   tags) happens in one function — one place to fix a format bug; the file
   manager's `format_row` and `type_tag` are exactly this seam. The tag set is
   deliberately plain ASCII: a GDI list box cannot render emoji, so the portable
  strings are the right choice (Chapter 19, `B-482`).
5. **Write once.** The pipeline ends in a single `set_rows`/`set_data_grid_rows`
   call. Per-row writes are how scroll positions die (Chapter 27, #2).

Selection deserves one explicit rule in this pipeline: **selection is stored by
stable key, re-selected after the write.** If filtering hides the selected row,
keep the key and re-select when it reappears; if a sort moves it, re-select by key
at its new index. The alternative — letting the widget keep a stale index — produces
the classic bug where Rename acts on whichever file happened to land at that
position after the re-sort (the class the file manager closed for good in
`B-017`).

A minimal implementation against the shared model:

```rust
// Core (pure, unit-tested):
pub fn visible_rows(&self) -> Vec<usize> {
    let mut idx: Vec<usize> = self.rows.iter().enumerate()
        .filter(|(_, r)| self.matches_filter(r))
        .map(|(i, _)| i)
        .collect();
    idx.sort_by(|&a, &b| self.cmp_rows(&self.rows[a], &self.rows[b]));
    idx
}

// Shell (one write per rebuild):
let rows = model.visible_rows().into_iter()
    .map(|i| model.display_row(i))
    .collect::<Vec<_>>();
bindings.rows(ui, grid, &rows)?;      // change-only write
```

The split matters: `visible_rows` is a testable page of logic with no widgets at
all, and the shell's half is three lines that cannot go wrong quietly.

## Summary

- Four data widgets share one event vocabulary and one identity rule: prefer
  `index` over text, keep stable keys in your core, map at the boundary.
- Content comes in three levels: eager items/rows, `TreeItem` hierarchies (first
  cut: indented selectable rows), and the virtual `DataGridModel` with optional
  attribute/editor/renderer/span phases.
- Selection is widget state: update it with the selection setters, enable multi-
  select explicitly, and never rebuild to reflect it.
- Drag-and-drop is declared with `set_row_drag` and delivered as
  `DragStarted`/`Dropped` index payloads; the *move* is your core's job. External
  drops arrive as `FilesDropped` after `set_file_drop_target`.
- Rendering discipline: change-only writes through `Bindings`, dirty flags only
  for expensive row building, and a headless assertion that idle frames write
  nothing.

## Try it

1. Implement `DataGridModel` over a `Vec<LogLine>` where `value_at` formats lazily.
   Attach it with `ui.set_data_grid_model`, then add `get_attr` to zebra-stripe
   rows. No rebuild is needed on resize.
2. Build a two-list drag flow (drag rows from list A onto list B) using
   `set_row_drag` and a Mock test that pushes `DragStarted` and `Dropped` events —
   proving move semantics without native drag machinery.
3. Add an idle-render assertion to an existing example: count writes in `render()`,
   dispatch one no-op event pass, and assert zero. Then find one place where the
   example currently violates it and fix it.

*Sources:* `crates/native-gui-core/src/widgets.rs` (`TreeItem`, `DataGridModel`, `GridCell*`),
`crates/native-gui-core/src/ui.rs` (content/selection/drag APIs), `crates/native-gui-core/tests/row_delta_bisimulation.rs`,
`apps/native-gui-examples/examples/common/data_grid_demo.rs`, `apps/native-gui-examples/examples/common/file_manager_core.rs`, `apps/native-gui-examples/examples/gui_widget_data_grid.rs`,
`apps/native-gui-examples/examples/common/csv_editor/**`, `apps/native-gui-examples/tests/csv_interaction.rs`, `docs/backlog.md` (B-1278).

**Next:** [Chapter 14 — Canvas, Surfaces, and Custom Painting](ch-14-canvas-and-painting.md) →
