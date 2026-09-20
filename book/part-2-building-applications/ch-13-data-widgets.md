# Chapter 13 — Data Widgets: Lists, Trees, and Grids

Most desktop applications are, at heart, a table. Files, messages, tasks, inventory,
results — the data widget is where your core model meets the user's eyes, and where
scale, selection, and identity bugs concentrate. This chapter covers the shared
data-widget family — `DataList`, `ListView`, `TreeView`, `DataGrid` — their models,
their event contracts, their drag-and-drop integration, and the patterns that keep
large data sets honest.

**In this chapter:**

- The data widget family and when to reach for each.
- Row content APIs: items, rows, and virtual models.
- Selection: single, multi, activation, and identity rules.
- Trees: `TreeItem` and the indented-rows first cut.
- Grids: attributes, editors, renderers, spans — and the `DataGridModel` trait.
- Drag-and-drop between data widgets, and external file drops.
- Rendering discipline: rebuild-dirty-only, and how to test it.

## The family

![Data grid with native Windows rendering](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png)
*Figure 13.1: The DataGrid widget with rows and cell selection on Windows Win32 (gui_widget_data_grid).* 

| Widget | Native mapping | Use for |
|---|---|---|
| `DataList` | Win32 `LISTBOX` / GTK `ListBox` | Simple homogeneous lists (places, bookmarks, choices) |
| `ListView` | list control variants / `ListBox` with richer rows | Rows with several columns; drag sources/targets |
| `TreeView` | `SysTreeView32`-class pickers / `ListBox` indented rows | Hierarchies (folders, outlines) |
| `DataGrid` | dedicated grid class / `TextView`-based grid | Tabular data with cell-level features |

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

![DataList widget with selection on Windows](../../docs/screenshots/windows/widgets/gui_widget_data_list.png)
*Figure 13.2: The DataList widget rendering homogeneous list items on Windows Win32 (gui_widget_data_list).*

### Keyed updates (identity-first)

Eager writes reload the whole list: scroll position resets, row widgets rebuild, and
apps keep parallel index-to-identity vectors by hand. `Ui::set_rows_keyed` is the
identity-first alternative for `DataList`, `ListView`, and `DataGrid`:

```rust
use native_gui_rs::{RowDelta, RowSet};

let delta: RowDelta = ui.set_rows_keyed(list, &[
    RowSet::new(1, &["Backlog"]),
    RowSet::new(2, &["Doing"]),
])?;
```

Identity is an application-owned `RowKey`; the submitted vector defines display
order, cells replace verbatim, and the returned `RowDelta` classifies what changed
(`inserted`/`updated`/`removed`/`moved`/`unchanged`). Two properties make it worth
adopting:

- **A no-op is free.** Equal keys, order, and cells return an all-zero delta and
  perform no backend write at all — the sync discipline below, extended from "did
  the data change" to "did the diff change anything".
- **Selection keeps the key, not the index.** A surviving key follows its row
  through inserts, removals, and reorders (one `SelectionChanged` when its index
  moved); a removed key clears the selection with an explicit
  `SelectionChanged { selected: None, index: None }` instead of a silent reset; and
  multi-select membership is filtered by key with a `MultiSelectionChanged` only
  when the index set actually changed. Duplicate keys are rejected before anything
  is touched, so a rejected call is always non-destructive.

`Ui::clear_selection` clears selection state explicitly, and `Ui::visible_anchor`
reports the scroll anchor where a lane can observe it (capability id
`scroll_anchor`; `Ok(None)` means no anchor to preserve, the typed capability error
means the lane cannot report one). `Ui::keyed_row_capabilities` reports what the
lane underneath does natively — in-place patching, a native selection clear, and a
scroll re-anchor — so an application can tell where the shared semantics still ride
on a whole-set reload.

The shared model and Mock reference landed first (B-523). The GTK lane then landed
the native half (B-528): `DataList`/`ListView` reuse their row widgets (only
inserted rows are created and removed rows dropped), the native selection follows
the surviving key, the scroll anchor is captured before an apply and pinned back
onto the anchor key's new row afterwards, and `DataGrid` patches its model in
place. Win32 item patching and the Cocoa update-batch lane land separately (B-529,
B-530); until then those lanes apply keyed sets through the whole-set setters with
the same classification and selection rules.

### Trees

`TreeView` content is hierarchical:

```rust
use native_gui_rs::TreeItem;

let tree = TreeItem::new("Projects")
    .with_child(TreeItem::new("native-gui-rs").with_child(TreeItem::new("src")))
    .with_child(TreeItem::new("notes"));

ui.set_tree_items(tree_view, &[tree])?;
```

![TreeView hierarchical outline on Windows](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png)
*Figure 13.3: Hierarchical TreeView outline with expandable nodes on Windows Win32 (gui_widget_tree_view).*

> **Honesty.** The first cut renders trees as *selectable indented rows* — the
> library flattens `TreeItem`s with `indented_rows()` (two spaces per depth) and
> reports plain row selections. Expand/collapse event models are designed in
> `docs/widget-expansion-roadmap.md` (FS-006) and land as capabilities arrive. The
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

### The spreadsheet shape (worked)

The `gui_spreadsheet` example pair (`examples/common/spreadsheet_core.rs`) turns that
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
  repository's file manager once identified rows by name, and a defense review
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
`LBN_DBLCLK`/`WM_LBUTTONUP` with hit-testing; both feed the same `UiEvent` pair.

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

**Rebuild only what changed.** The todo board's `render()` rebuilds only columns
whose data is dirty and returns a write count; its headless twin *asserts* that an
idle render performs zero writes (`B-016`). Implementations of this pattern:

- Track a dirty flag per data widget (per column/pane in complex views) in your core.
- Route every content write through one `render()` that consults the flags.
- Combine with `Bindings.rows` for the common single-list case.
- Assert the idle-write count in a headless test. If your test can't observe zero,
  your UI is doing per-frame native writes.

**Never rebuild to reflect selection.** Selection is state *in* the widget; rebuilding
rows resets it. Update selection with `set_selected_index`/`set_selected_indices`,
and if your backend's selection event is the source of truth for your model, treat
rebuilds as model changes — not as a refresh mechanism.

## A worked shape: the file grid

Putting the chapter together, here is the file manager's grid, condensed to its
skeleton:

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
walk/scan (I O)  →  Vec<Row> (full data, stable keys)
                          │  filter(predicate over row fields)
                          ▼
                      Vec<&Row>           (borrowed view, original order kept)
                          │  sort_by(active sort key, tiestable)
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
4. **Map to display strings at the boundary.** Formatting (sizes, dates, glyph
   prefixes) happens in one function — the 300-word rule: one place to fix a format
   bug; the file manager's `format_row` and `type_glyph` are exactly this seam.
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
- Rendering discipline: dirty-flag rebuilds, change-only writes, and a headless
  assertion that idle frames write nothing.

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

*Sources:* `src/widgets.rs` (`TreeItem`, `DataGridModel`, `GridCell*`),
`src/ui.rs` (content/selection/drag APIs), `examples/common/data_grid_demo.rs`,
`examples/common/file_manager_core.rs`, `examples/gui_widget_data_grid.rs`.

**Next:** [Chapter 14 — Canvas, Surfaces, and Custom Painting](ch-14-canvas-and-painting.md) →
