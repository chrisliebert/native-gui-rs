# Decision Contract: COCOA-003c macOS Table-View Collection Bridge and Data Delegation

- **ID:** B-200 / COCOA-003c
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L3 cocoa-003c-table-view-bridge
- **Scope:** `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`

---

## 1. Context and Problem Statement

Desktop collection widgets—`ListView`, `DataList`, `DataGrid`, and `TreeView`—present structured collections of records, trees, and tabular data. In `native-gui`, these widgets share a high-level API for item population, multi-selection, row drag-and-drop, and cell/row activation.

On macOS (Cocoa/AppKit), collection rendering is governed by `NSTableView` and `NSOutlineView` hosted within an `NSScrollView`. AppKit relies entirely on the Objective-C runtime delegate and data source patterns:
1. `NSTableViewDataSource` and `NSTableViewDelegate` are informal / formal Objective-C protocols requiring explicit selector signatures (`numberOfRowsInTableView:`, `tableView:objectValueForTableColumn:row:`, `tableViewSelectionDidChange:`).
2. Rust FFI to Objective-C cannot utilize static Rust trait dispatch; selectors must be dynamically registered via the Objective-C runtime (`objc::declare::ClassDecl`) to avoid silent selector lookup failures.
3. Hierarchical trees (`NSOutlineView`) require unique, stable object identities (`id` pointers, traditionally wrapped `NSNumber` instances) to track node expansion, child counts, and hierarchical item lookups (`outlineView:numberOfChildrenOfItem:`).
4. Interactive operations (row drag-and-drop) depend on `NSPasteboard` writing protocols (`NSPasteboardItemDataProvider` or `pasteboardWriterForRow:`) and coordinate mapping.

Without a normative contract, macOS collection implementations suffer from:
- Silent selector mismatch: Empty table views or missing delegate callbacks due to subtle parameter type or selector spelling discrepancies.
- Memory leaks: Retained `NSNumber` tree item tokens lingering across item replacement or widget removal.
- Inconsistent event delivery: Single-click row changes failing to emit both `SelectionChanged` and `MultiSelectionChanged`, or double-clicks failing to trigger `Activated`.

This contract defines the normative specification for the AppKit table-view collection bridge, runtime delegate architecture, setter implementations, event translation, and conformance verification.

---

## 2. Architecture of the NativeGuiTableBridge

### 2.1 Runtime Class Registration

In `crates/native-gui-cocoa/src/lib.rs`, a custom Objective-C class `NativeGuiTableBridge` is registered with the Objective-C runtime:
```rust
let superclass = class!(NSObject);
let mut decl = ClassDecl::new("NativeGuiTableBridge", superclass)
    .expect("NativeGuiTableBridge class declaration");
decl.add_ivar::<usize>("native_guiWidgetId");
// Register explicit selector implementations:
// ... Data Source methods ...
// ... Delegate methods ...
// ... Drag & Drop methods ...
decl.register();
```

### 2.2 Dual Table and Outline View Hosting

- **Linear Collections (`ListView`, `DataList`, `DataGrid`)**:
  Instantiated as an `NSTableView` configured with:
  - Enclosing `NSScrollView` with vertical scrolling (`hasVerticalScroller = YES`) and automatic horizontal scrolling as needed.
  - Cell-based rendering via `NSTextFieldCell` to guarantee sub-millisecond drawing throughput across thousands of items.
  - Column configuration: 1 column for `ListView` and `DataList`; $N$ explicit `NSTableColumn` instances for `DataGrid`.
  - Row height default: 22.0 logical points.
- **Hierarchical Collections (`TreeView`)**:
  Instantiated as an `NSOutlineView` (a subclass of `NSTableView`) within an `NSScrollView`, enabling native disclosure triangles and indented tree nodes.

---

## 3. Objective-C Protocol and Selector Contract

The `NativeGuiTableBridge` instance implements the exact selector signatures required by AppKit:

### 3.1 NSTableViewDataSource Methods

| Objective-C Selector | Purpose | Rust Bridge Behavior |
|---|---|---|
| `numberOfRowsInTableView:` | Reports total item count. | Queries `collection_rows.len()` for the associated `widget_id`. |
| `tableView:objectValueForTableColumn:row:` | Vends cell display text. | Retrieves text for row index and column identifier; returns autoreleased `NSString`. |
| `tableView:pasteboardWriterForRow:` | Vends drag item for row. | Vends an `NSPasteboardItem` carrying custom UTI `rs.native-gui.table-row`. |

### 3.2 NSTableViewDelegate Methods

| Objective-C Selector | Purpose | Rust Bridge Behavior |
|---|---|---|
| `tableViewSelectionDidChange:` | Notifies row selection change. | Reads `selectedRowIndexes`. Posts `SelectionChanged` and `MultiSelectionChanged`. |
| `tableView:heightOfRow:` | Dynamic row height. | Returns custom configured row height or default 22.0 pt. |
| `tableView:isGroupRow:` | Identifies section headers. | Returns `YES` for frozen header rows in DataGrid; `NO` otherwise. |
| `native_guiHandleActivation:` | Action for `doubleAction`. | Reads `clickedRow`; if valid, posts `UiEvent::Activated { widget_id, index: Some(row) }`. |

### 3.3 NSOutlineViewDataSource & Delegate Methods

| Objective-C Selector | Purpose | Rust Bridge Behavior |
|---|---|---|
| `outlineView:numberOfChildrenOfItem:` | Child count for item. | If item is `nil`, returns root node count; else reads children of represented `TreeItem`. |
| `outlineView:isItemExpandable:` | Expandability check. | Returns `YES` if the represented node has children $> 0$. |
| `outlineView:child:ofItem:` | Vends child node handle. | Vends retained `NSNumber` identity wrapping node index. |
| `outlineView:objectValueForTableColumn:byItem:` | Label text for node. | Reads `TreeItem.label` and returns autoreleased `NSString`. |

---

## 4. Setter Operations and Data Synchronization

### 4.1 DataList and ListView Setters

- **`set_data_list_items(widget_id, items)`**:
  Updates the retained `Vec<String>` in `collection_rows`. Invokes `[tableView reloadData]`. If the previous selection is out of bounds, selection is clamped to `None`.
- **`set_selected_index(widget_id, index)`**:
  Clears previous selection and applies `[tableView selectRowIndexes:index byExtendingSelection:NO]`. Calls `[tableView scrollRowToVisible:index]` to ensure the newly selected item is within the viewport.
- **`set_selected_indices(widget_id, indices)`**:
  Constructs an `NSMutableIndexSet`, populates requested indices, and applies `[tableView selectRowIndexes:index_set byExtendingSelection:NO]`.

### 4.2 DataGrid Model and Dimensionality

- **`set_data_grid_rows(widget_id, rows)`**:
  Populates a grid from 2D row/column data. Rebuilds `NSTableColumn` instances if the column count changed. Invokes `[tableView reloadData]`.
- **`set_data_grid_row_height(widget_id, height)`**:
  Updates retained row height and calls `[tableView noteHeightOfRowsWithIndexesChanged:...]`.
- **`set_data_grid_col_width(widget_id, col_idx, width)`**:
  Locates the `NSTableColumn` at `col_idx` and invokes `[column setWidth:width]`.
- **`set_data_grid_frozen_panes(widget_id, leading_rows, leading_cols)`**:
  - `leading_rows`: Configured as floating group rows via `tableView:isGroupRow:`.
  - `leading_cols > 0`: Returns `Err(GuiError::UnsupportedCapability("data_grid_frozen_columns"))` as `NSTableView` does not support horizontal frozen column pinning without multi-table coordination.
- **`set_data_grid_selection(widget_id, cell_ranges)`**:
  Returns `Err(GuiError::UnsupportedCapability("cell_range_selection"))` because `NSTableView` natively operates in row-selection mode.

### 4.3 TreeView Flattening and Retained Identities

- **`set_tree_items(widget_id, items)`**:
  1. Traverses the nested `TreeItem` hierarchy depth-first.
  2. Allocates stable `NSNumber` tokens identifying each tree node.
  3. Stores the tree map in the backend registry.
  4. Calls `[outlineView reloadData]`.
  5. Automatically expands items to match initial expansion metadata.

---

## 5. Drag and Drop Protocol

When `Ui::set_row_drag(widget_id, is_source, is_target)` is enabled:
1. **Source Registration**:
   `[tableView registerForDraggedTypes:@[@"rs.native-gui.table-row"]]`.
2. **Drag Initiation (`tableView:pasteboardWriterForRow:`)**:
   When a drag gesture starts, the bridge serializes selected row indices into the pasteboard.
   The delegate method `tableView:draggingSession:willBeginAtPoint:forRowIndexes:` emits:
   ```rust
   UiEvent::DragStarted { widget_id, indices }
   ```
3. **Drop Acceptance (`acceptDrop:`)**:
   The delegate extracts source indices from the pasteboard, calculates target insertion index, and emits:
   ```rust
   UiEvent::Dropped { widget_id, target_index, source_indices }
   ```

---

## 6. Lifecycle Teardown and Resource Management

1. **Identity Release**: On `remove(widget_id)`:
   - Any retained `NSNumber` tokens associated with tree items are explicitly released.
   - The `NativeGuiTableBridge` instance is detached from `[tableView setDelegate:nil]` and `[tableView setDataSource:nil]`.
   - The table view is unhooked from its parent `NSScrollView`.
2. **Zero Dangling Selectors**: Detaching delegate and data source pointers prior to view deallocation guarantees no asynchronous OS pump ticks trigger callbacks into destroyed Rust state.

---

## 7. Public Event Translation Summary

```rust
// User clicks a single row:
UiEvent::SelectionChanged {
    widget_id,
    selected: Some("Selected Text".into()),
    index: Some(row_index),
}

// User Cmd+clicks or Shift+clicks multiple rows:
UiEvent::MultiSelectionChanged {
    widget_id,
    indices: vec![1, 2, 4],
}

// User double-clicks a row:
UiEvent::Activated {
    widget_id,
    index: Some(row_index),
}
```

---

## 8. Capability Reporting and Error Matrix

| Capability / API | macOS Support Status | Fallback / Error Behavior |
|---|---|---|
| Single row selection | Fully Supported | N/A |
| Multi-row selection | Fully Supported | N/A |
| Row drag and drop | Fully Supported | UTI `rs.native-gui.table-row` |
| Row height customization | Fully Supported | Delegate `heightOfRow` |
| Column width sizing | Fully Supported | `NSTableColumn.setWidth:` |
| Frozen rows | Fully Supported | Group row float |
| Frozen columns | Unsupported | `Err(UnsupportedCapability("data_grid_frozen_columns"))` |
| Disjoint cell range selection | Unsupported | `Err(UnsupportedCapability("cell_range_selection"))` |

---

## 9. Error Handling and Edge Cases

| Condition | Behavior |
|---|---|
| `set_selected_index` with out-of-bounds index | Clears selection; returns `Ok(())` without panicking. |
| Empty items passed to `set_data_list_items` | Clears table view immediately; `numberOfRowsInTableView` returns 0. |
| Double-click on empty table background | Ignored; `Activated` event is NOT generated when clicked row is -1. |
| Rapid `set_tree_items` replacement | All previous `NSNumber` identities are deallocated before new nodes are populated. |
| Multi-select disabled on single-select list | Multi-click treats selection as replacement; `MultiSelectionChanged` is not dispatched. |

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `COCOA-TBL-001` | NSTableView Dynamic Class Creation | Verify `NativeGuiTableBridge` class registers successfully with runtime ivars. |
| `COCOA-TBL-002` | List Row Population Count | Call `set_data_list_items` with 5 items; verify `numberOfRowsInTableView:` returns 5. |
| `COCOA-TBL-003` | Cell String Value Vend | Request object value for row 2, col 0; verify returns matching `NSString`. |
| `COCOA-TBL-004` | Selection Changed Single Event | Select row 3; verify `UiEvent::SelectionChanged { index: Some(3) }` is emitted. |
| `COCOA-TBL-005` | Multi-Selection Index Set Translation | Select rows 1, 3, 5; verify `UiEvent::MultiSelectionChanged { indices: [1, 3, 5] }` emitted. |
| `COCOA-TBL-006` | Double-Click Activation Action | Trigger `doubleAction` on row 4; verify `UiEvent::Activated { index: Some(4) }` is emitted. |
| `COCOA-TBL-007` | Double-Click on Background Invariant | Trigger `doubleAction` at negative row coordinate (-1); verify NO `Activated` event is emitted. |
| `COCOA-TBL-008` | Tree Flattening Node Integrity | Populate 3-level tree; verify depth-first ordering and child count queries match. |
| `COCOA-TBL-009` | Tree Expandability Query | Verify `isItemExpandable:` returns `YES` for branch nodes and `NO` for leaf nodes. |
| `COCOA-TBL-010` | Custom Row Height Delegate Delivery | Call `set_data_grid_row_height(32.0)`; verify `heightOfRow:` returns 32.0 pt. |
| `COCOA-TBL-011` | Column Width Adjustment | Call `set_data_grid_col_width(0, 150.0)`; verify `NSTableColumn.width` equals 150.0. |
| `COCOA-TBL-012` | Frozen Columns Typed Refusal | Attempt `set_data_grid_frozen_panes` with leading_cols = 2; assert returns `UnsupportedCapability`. |
| `COCOA-TBL-013` | Cell Range Selection Typed Refusal | Attempt `set_data_grid_selection`; assert returns `UnsupportedCapability("cell_range_selection")`. |
| `COCOA-TBL-014` | Drag and Drop UTI Serialization | Initiate row drag; verify pasteboard contains `rs.native-gui.table-row` payload. |
| `COCOA-TBL-015` | Teardown and Delegate Nullification | Call `Ui::remove` on ListView; verify table delegate and data source pointers are set to `nil`. |
