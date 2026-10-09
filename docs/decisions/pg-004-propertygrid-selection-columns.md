# PG-004 Decision Contract: PropertyGrid Selection, Columns, Sort/Filter, and Batch Operations (P6–P8)

- **Backlog row:** B-075 (PG-004), lane L7 (adv-propertygrid) of the 2026-09-28 wave.
- **Status:** **Design contract landed 2026-09-28 — implementation NOT started.** This document is the normative specification and acceptance contract that the P6–P8 PropertyGrid implementation rows must satisfy.
- **Scope:** Capability groups P6 ("Selection"), P7 ("Columns and splitters"), and P8 ("Sort, filter, and batch") of the PropertyGrid advanced control family (`docs/roadmaps/advanced-controls-five-year-plan.md`), building upon the shared model in `crates/native-gui-core/src/properties.rs` (PG-001/PG-002, B-072/B-073) and the native editor contract in `docs/decisions/pg-003-native-property-grid-editors.md` (PG-003, B-074).
- **Sources read:** `docs/roadmaps/advanced-controls-five-year-plan.md` (P6–P8 manifest), `crates/native-gui-core/src/properties.rs` (`PropertyId`, `PropertyValue`, `PropertyModel`, `ProjectionMode`, `PropertyRow`, `PropertyEvent`), `crates/native-gui-core/src/widgets.rs` (`RowKey`, `RowSet`, `set_rows_keyed`, `ColumnSpec`), `crates/native-gui-core/src/ui.rs`, `docs/quality/advanced-controls-test-plan.md` (Cases PG-P6-001..005, PG-P7-001..005, PG-P8-001..007), `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002, `BatchScope`), `docs/decisions/pg-003-native-property-grid-editors.md`.

---

## 1. Problem Statement

A typed property model (PG-001/PG-002) and platform-native inline editors (PG-003) provide the core data and editing mechanisms for individual properties. However, real-world desktop property inspectors (e.g. IDE inspectors, visual GUI designers like `gui_wysiwyg_editor`, CAD toolbars, and database object viewers) require four interrelated capabilities to be usable at scale:

1. **Selection (P6):** Managing single and multiple selected properties using stable `PropertyId`s; keyboard range selection (Shift+Arrows); programmatic focus; and deterministic behavior when selected properties become hidden, collapsed, filtered out, or deleted.
2. **Columns and Splitters (P7):** Dividing the control into two or more resizable columns (Label, Value, and optional secondary columns like Units or Description); interactive drag and programmatic splitter repositioning; persisted splitter ratios; in-place label renaming; and robust layout under 200% DPI scaling and narrow viewports.
3. **Sort and Filter (P8):** Toggling between hierarchical/categorized order and flat alphabetical order; case-insensitive substring searching; modified-only filtering; and handling active in-progress editors when filtering hides the edited property.
4. **Batch Operations and Virtualization Foundation (P8):** Providing `freeze()` / `thaw()` transaction scopes to coalesce redraws, layout reflows, and event storms during bulk updates; and establishing a virtualization architecture capable of holding 10,000 properties without UI freeze.

This document specifies the exact shared vocabulary, invariants, event sequences, and per-backend mappings for capability groups P6, P7, and P8.

---

## 2. Source Audit: What Exists Today vs. Gaps Closed

### Existing Foundations

| Area | Current State | Where |
|---|---|---|
| Single selection | `PropertyModel::selected() -> Option<PropertyId>`, `set_selected(Option<PropertyId>)`. Emits `PropertyEvent::SelectionChanged`. | `crates/native-gui-core/src/properties.rs` |
| Projections | `ProjectionMode::Categorized` (hierarchical with category headers) and `ProjectionMode::CategoryFree` (flat). | `crates/native-gui-core/src/properties.rs` |
| Row representation | `PropertyRow` exposes `id`, `depth`, `kind`, `label`, `editor`, `value`, `enabled`, `read_only`, `modified`, `selected`, `validation`. | `crates/native-gui-core/src/properties.rs` |
| Batch architecture | `BatchScope` concept defined in ADV-002 RFC for advanced controls. | `docs/spikes/advanced-control-architecture-rfc.md` |
| Keyed collection precedent | `set_rows_keyed` (B-396) preserves selection and scroll anchor by application key across diffs. | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` |
| Native editor lifecycle | Inline editor flyweight hosting, commit/cancel triggers, and focus-preserving validation rollback. | `docs/decisions/pg-003-native-property-grid-editors.md` |

### Gaps Closed by this PG-004 Contract

1. **Multi-Selection Model:** Extends `PropertyModel` to support multi-selection (`BTreeSet<PropertyId>`), range selection anchors, and selection modes (`Single`, `Multiple`).
2. **Selection Survivability Invariants:** Specifies behavior when selected properties are collapsed, hidden, filtered, or deleted.
3. **Splitter & Column Contract:** Defines `PropertyGridColumn`, splitter dragging, auto-fitting, persistence format, and label editing.
4. **Sort and Filter Pipeline:** Formats `SortMode` and `PropertyFilter`, defining their interaction with hierarchy and in-progress editors.
5. **Freeze/Thaw Coalescing:** Implements bulk update scopes that suppress layout/event thrashing and emit a single coalesced update.
6. **Virtualization Foundation:** Defines the O(log N) viewport projection algorithm enabling 10,000-property scalability.

---

## 3. Capability Group P6: Selection Model & Invariants

```
 +---------------------------------------------------------------------------------+
 | Selection Mode: Multiple                                                        |
 | Anchor: PropertyId(102) [Selected]                                              |
 |                                                                                 |
 |  [v] Transform (Category)                                                       |
 |      Position X : 120.0        <-- Unselected                                   |
 |    * Position Y : 45.0         <-- Selected (PropertyId 102, Anchor)            |
 |    * Position Z : 0.0          <-- Selected (Shift-selected range, Id 103)      |
 |  [>] Appearance (Collapsed)                                                     |
 |    * Hidden Child : #FF00FF    <-- Retained in selection set, not in visual view|
 +---------------------------------------------------------------------------------+
```

### 3.1 Selection Vocabulary
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SelectionMode {
    /// Exactly zero or one property may be selected at any time.
    Single,
    /// Arbitrary multiple properties may be selected via Ctrl/Shift modifiers.
    Multiple,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionState {
    /// Stable identifiers of currently selected properties (sorted, unique).
    pub selected: BTreeSet<PropertyId>,
    /// The active anchor item used for Shift+Arrow range expansions.
    pub anchor: Option<PropertyId>,
    /// The focused item receiving keyboard events.
    pub focused: Option<PropertyId>,
}
```

### 3.2 Selection Invariants
1. **Stable ID Anchor:** Selection is stored as a set of `PropertyId`s, never visible row indices. Reordering, sorting, expanding/collapsing, or inserting sibling properties never alters the identity of selected properties.
2. **Category Selection:** Category nodes (`PropertyNodeKind::Category`) may receive focus and selection. Selecting a category does *not* automatically select its children (no cascading selection).
3. **Hidden / Collapsed Properties:**
   - If a selected property is hidden (`is_hidden == true`) or inside a collapsed ancestor subtree, its `PropertyId` **remains in the model's selection set**.
   - However, the visible row presentation highlights only properties that are currently visible.
   - If the user performs a visible range selection (e.g. `Shift+Down` across a collapsed category), hidden/collapsed sub-items are **skipped** from the newly added range.
4. **Deletion Pruning:** When `remove_property(id)` or `clear()` is executed:
   - The removed IDs are immediately pruned from `selected`, `anchor`, and `focused`.
   - If the focused item was removed, focus falls back to the nearest surviving sibling or parent.
   - Exactly one `PropertyEvent::SelectionChanged { selected }` is emitted before the structural `Removed` event.
5. **Active Editor Conflict:**
   - If an inline editor is currently active on property $A$, and the user clicks property $B$ or navigates away via keyboard:
   - The grid attempts to commit $A$ via `request_change`.
   - **If the commit is vetoed or rejected:** The selection change is **aborted**. Focus remains on $A$, the editor remains active, and $B$ is not selected.

### 3.3 Keyboard Range Selection Protocol
- `Up` / `Down`: In `Single` mode, moves selection and focus to the previous/next visible row. In `Multiple` mode without modifiers, clears previous selection and selects the new row.
- `Shift + Up` / `Shift + Down`: Extends selection from `anchor` to the current focused row over all visible rows in between.
- `Ctrl + Click` / `Ctrl + Space`: Toggles selection state of the clicked/focused property without affecting other selected items. Sets `anchor` to this property.
- `Ctrl + A`: In `Multiple` mode, selects all visible editable properties.

---

## 4. Capability Group P7: Columns, Splitters, and Label Editing

```
 0px                   180px (Splitter)               400px (Right Edge)
  |                      |                              |
  +----------------------+------------------------------+
  | Property Label       | Property Value               |  <-- Header (Optional)
  +----------------------+------------------------------+
  | [v] Window           |                              |
  |     Title            | "My Application"             |
  |     Width  <->       | 1024                         |  <-- Splitter drag handle
  |     Height           | 768                          |
  +----------------------+------------------------------+
```

### 4.1 Column Schema and Capabilities
PropertyGrid supports configurable column layouts:
- **Default (2 Columns):** Column 0 = Property Label / Name; Column 1 = Property Value & Inline Editor.
- **Extended (3+ Columns):** Column 0 = Label; Column 1 = Value; Column 2 = Units (e.g. `"px"`, `"ms"`); Column 3 = Status / Diff marker.

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyGridColumn {
    pub title: String,
    pub width: ColumnWidth,
    pub resizable: bool,
    pub min_width_px: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ColumnWidth {
    /// Fixed width in device-independent pixels.
    Fixed(u32),
    /// Proportional share of remaining control width (e.g. 50%).
    Proportional(f32),
}
```

### 4.2 Splitter Interaction & Persistence
1. **Interactive Drag:**
   - The boundary between Column 0 and Column 1 serves as an interactive splitter.
   - Hovering displays the horizontal resize cursor (`Cursor::ResizeHorizontal` / Win32 `IDC_SIZEWE` / GTK `col-resize`).
   - Dragging updates the column width in real time with minimum width clamping (`min_width_px`, default 60px).
2. **Double-Click Auto-Fit:**
   - Double-clicking the splitter auto-sizes Column 0 to fit the longest visible property label plus indentation and expander icons.
3. **Persistence State:**
   - The control serializes its column configuration into a compact record:
     ```rust
     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct PropertyGridColumnState {
         pub splitter_position_px: u32,
         pub splitter_ratio: f32,
     }
     ```
   - Restoring column state clamps the splitter position to the new window dimensions, preventing off-screen splitters.

### 4.3 In-Place Label Renaming
While property values are the primary editing target, dynamic inspectors (such as dictionary maps, environment variables, or custom component props in `gui_wysiwyg_editor`) require renaming property keys:
- **Trigger:** Selected property row receives a slow second click on the label, or user presses `Shift + F2`.
- **Active Control:** Transient single-line text entry over the label cell.
- **Validation:**
  - Label text must be non-empty and must not collide with sibling property labels under the same parent category.
  - Commits emit `PropertyEvent::LabelChanged { id, old_label, new_label }`.
  - Pressing `Escape` cancels label editing without changes.

---

## 5. Capability Group P8: Sorting, Filtering, and Batch Scopes

### 5.1 Sort Modes
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertySortMode {
    /// Preserves hierarchical category structure; properties appear in insertion order.
    Categorized,
    /// Preserves categories, but sorts sibling properties alphabetically by label.
    CategorizedAlphabetical,
    /// Flattens the view into a single category-free list sorted alphabetically A-Z.
    Alphabetical,
}
```
- In `Alphabetical` mode, category rows are omitted. Each property displays its qualified path (e.g. `"Transform / Position X"`) or regular label with category tooltip.
- Switching sort modes **never mutates the underlying tree structure in `PropertyModel`**; it only changes the pre-order traversal index in the visible projection.

### 5.2 Filtering Architecture
Filtering allows users to instantly locate properties in large models:
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyFilter {
    /// Case-insensitive substring query against property label.
    pub query: String,
    /// When true, hides properties whose values equal their default / unmodified state.
    pub modified_only: bool,
    /// Optional tag/category filter.
    pub category_filter: Option<String>,
}
```

#### Filter Invariants & Active Editor Behavior
1. **Ancestor Visibility:** If a child property matches the filter, all of its ancestor categories are automatically rendered (expanded or visible) so the user sees the hierarchical context.
2. **Active Editor Protection:**
   - If property $X$ is being edited in an active inline editor, and a new filter is typed that would exclude $X$:
   - The control attempts to commit $X$ immediately.
   - If $X$ fails validation (vetoed), **$X$ is temporarily retained in the visible view** with its validation error badge, regardless of the filter query. The view will not conceal an invalid edit.

### 5.3 Batch Operations & Redraw Coalescing (`freeze` / `thaw`)
When loading a new document, importing JSON, or applying bulk configuration updates, performing per-property redraws and event dispatches causes visual flickering and severe latency:

```rust
pub struct PropertyGridBatch<'a, B: Backend> {
    grid: &'a mut PropertyGrid<B>,
}

impl<B: Backend> PropertyGrid<B> {
    /// Suspends visual updates and event emissions until the returned scope drops.
    pub fn batch(&mut self) -> PropertyGridBatch<'_, B>;
}
```

#### Batch Semantics
1. **Suppression:** Inside a batch scope, calls to `add_property`, `set_value`, `set_expanded`, and `set_selected` mutate the internal arena and dirty flags, but:
   - Zero OS paint messages (`InvalidateRect`, `queue_draw`) are sent.
   - Intermediate `Changing`/`Changed` events are queued in an internal buffer.
2. **Coalesced Commit:** Upon `drop()` of `PropertyGridBatch` (or explicit `thaw()`):
   - The visible projection is recalculated in a single pass.
   - If 100 properties changed, intermediate transitions collapse into a single coalesced update.
   - Exactly one repaint is triggered.
   - A single `PropertyEvent::BatchCompleted { modified_count }` is appended to the event log.

---

## 6. Virtualization Foundation (10,000-Property Architecture)

In large applications, a PropertyGrid may hold thousands of properties across hundreds of categories (e.g. inspecting an entire complex scene graph or game entity). 

### 6.1 Viewport Projection & Windowing
To achieve the 1,000 ms populate and 50 ms edit budget on a 10,000-property dataset:
1. **Flyweight Row Records:** The model retains lightweight `PropertyNode` structs in an arena `Vec`. No native OS window handles (`HWND`, `GtkWidget*`, `NSView*`) exist for idle rows.
2. **Flattened Index Cache:** The grid maintains a flat vector of visible row IDs: `visible_cache: Vec<PropertyId>`.
   - Collapsed categories skip their entire subtree during index generation.
   - Rebuilding `visible_cache` for 10,000 items takes < 2 ms in pure Rust.
3. **Viewport Clipping:**
   - At a standard row height of 24px and a viewport height of 720px, exactly 30 rows are visible simultaneously.
   - The grid allocates a virtual scroll range of $N \times 24\text{px}$.
   - Only the $30 + 4\text{ (overscan)}$ visible rows are rendered to the native graphics context / platform table.
   - At most **one** native inline editor handle is created at any time (only for the currently active editing cell).

---

## 7. Per-Backend Implementation Matrix

| Capability | Mock Backend | Windows (Win32) | Linux (GTK4) | macOS (Cocoa) |
|---|---|---|---|---|
| **Multi-selection** | `BTreeSet<PropertyId>` tracking in Mock state | Windows List/Table multi-select (`LBS_EXTENDEDSEL` / `LVS_EX_FULLROWSELECT`) | `GtkMultiSelection` over `GtkSelectionModel` | `NSTableView` with `allowsMultipleSelection = YES` |
| **Splitter control** | In-memory pixel position & ratio | Custom child divider window capturing mouse via `SetCapture` | `GtkPaned` or custom gesture drag controller | `NSSplitView` or table column resize handles |
| **Label editing** | Mock buffer rename event | Floating `EDIT` control over Column 0 | `GtkEditableLabel` or cell overlay `GtkEntry` | Table cell field editor delegate |
| **Sorting** | Projected row ordering in `MockBackend` | Owner-drawn list virtual index array sorting | `GtkSortListModel` or custom sorted slice | `NSTableView` sort descriptors or sorted model array |
| **Filtering** | Substring predicate filter on rows | Virtual row index filtering array | `GtkFilterListModel` / `GtkCustomFilter` | Filtered index array backing table dataSource |
| **Batch scope** | `freeze()` suppresses event log and buffer | `WM_SETREDRAW` (`FALSE`/`TRUE`) + `LockWindowUpdate` | `g_object_freeze_notify` + deferred layout | `[tableView beginUpdates]` / `[tableView endUpdates]` |
| **Virtualization** | Slice calculation `visible_range(top, count)` | `LVS_OWNERDATA` virtual list or custom scroll window | `GtkListView` / `GtkColumnView` with recycled factories | `NSTableView` recycled `NSTableCellView`s |

---

## 8. Conformance Test Suite (PG-P6-001..005, PG-P7-001..005, PG-P8-001..007)

The implementation must pass the 17 normative test cases specified in `docs/quality/advanced-controls-test-plan.md` §7:

### Selection Cases (P6)
- **PG-P6-001 (`test_single_selection_movement`):** Navigate with Up/Down arrows; verify selection updates to exactly one item and emits `SelectionChanged`.
- **PG-P6-002 (`test_multi_selection_keyboard_range`):** Select property 2, hold Shift, press Down twice; verify properties 2, 3, 4 are in selection set.
- **PG-P6-003 (`test_selection_survives_collapse`):** Select child property; collapse parent category; verify child ID remains in `model.selected_ids()`.
- **PG-P6-004 (`test_selection_pruned_on_removal`):** Select property; call `remove_property(id)`; verify selection is pruned and `SelectionChanged` precedes `Removed`.
- **PG-P6-005 (`test_selection_change_aborted_on_invalid_editor`):** Active editor has invalid text (vetoed); user attempts to select another row; verify focus stays on invalid editor and selection does not change.

### Columns and Splitters Cases (P7)
- **PG-P7-001 (`test_column_splitter_drag`):** Simulate dragging splitter from 150px to 220px; verify Column 0 width updates to 220px.
- **PG-P7-002 (`test_splitter_minimum_width_clamping`):** Attempt to drag splitter to 10px; verify position clamps at `min_width_px` (60px).
- **PG-P7-003 (`test_splitter_auto_fit`):** Trigger auto-fit action; verify Column 0 expands to fit the widest visible label + padding.
- **PG-P7-004 (`test_column_state_persistence_roundtrip`):** Save column state to JSON, resize window, restore column state; verify relative ratio is preserved.
- **PG-P7-005 (`test_in_place_label_rename`):** Activate label editing; rename `"Width"` to `"InitialWidth"`; verify `LabelChanged` event and model label updated. Duplicate sibling label fails validation.

### Sort, Filter, and Batch Cases (P8)
- **PG-P8-001 (`test_sort_mode_categorized_vs_alphabetical`):** Populate tree with categories; switch to `Alphabetical`; verify visible rows flatten into A-Z sorted list with categories removed. Switch back; verify categories restored.
- **PG-P8-002 (`test_substring_filter_visibility`):** Apply filter query `"pos"`; verify only properties containing `"pos"` and their parent categories are returned in visible rows.
- **PG-P8-003 (`test_modified_only_filter`):** Modify 2 out of 20 properties; apply `modified_only = true`; verify visible rows show exactly the 2 modified items.
- **PG-P8-004 (`test_filter_preserves_active_invalid_editor`):** Edit property $X$ with invalid input; apply filter that excludes $X$; verify $X$ remains visible and active until resolved.
- **PG-P8-005 (`test_batch_scope_coalescing`):** Inside `batch()`, insert 500 properties and mutate 100 values; verify zero redraw calls during batch and exactly one redraw on scope exit.
- **PG-P8-006 (`test_batch_recovers_after_panic_or_error`):** If an error occurs inside a batch, verify the grid thaws gracefully without leaving window drawing locked.
- **PG-P8-007 (`test_10000_property_virtualization_benchmark`):** Populate 10,000 properties; assert population time < 1,000 ms; assert scrolling through viewport allocates fewer than 100 native cell elements.

---

## 9. Architectural Boundaries & Non-Goals

### In Scope for PG-004
- Single and multi-selection models, stable `PropertyId` tracking, range selection.
- Two-column and multi-column splitters, dragging, auto-fit, and persistence.
- In-place label editing and duplicate sibling label validation.
- Sort modes (`Categorized`, `Alphabetical`) and filter predicates.
- Batch update scopes (`freeze`/`thaw`) with event and paint coalescing.
- Virtualization foundations for large item counts.

### Out of Scope (Owned by Subsequent Backlog Rows)
- **Extensibility, Custom Codecs & Theming (B-076, PG-005):** User-defined editor registration, theme tokens, color swatch customization.
- **WYSIWYG Inspector Migration (B-076, PG-005):** Full replacement of `gui_wysiwyg_editor`'s inspector with `WidgetKind::PropertyGrid`.
