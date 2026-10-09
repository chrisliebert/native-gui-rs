# Decision Contract: COCOA-005 macOS Context Menus and Row Drag/Drop Parity

- **ID:** B-189 / COCOA-005
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L1 cocoa-005-context-menu-drag
- **Scope:** `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`

---

## 1. Context and Problem Statement

Desktop graphical applications require native contextual interactions:
1. **Context Menus**: Right-clicking (or Control-clicking on macOS) an arbitrary widget or collection row must display a native floating context menu. Selecting an item from this menu must trigger the exact same semantic command as menu-bar activations (`UiEvent::MenuItemSelected`).
2. **Row Drag-and-Drop**: Collection controls (`ListView`, `DataList`, `DataGrid`, `TreeView`) require fluid, reorderable drag-and-drop operations, reporting `DragStarted` when rows are lifted and `Dropped` when rows are placed onto a target index.

On macOS (Cocoa/AppKit), context menus and drag operations differ fundamentally from Win32 and GTK4:
- In Win32, context menus are triggered via `WM_CONTEXTMENU` and displayed using `TrackPopupMenuEx`; drag operations use OLE `IDropSource` / `IDropTarget`.
- In GTK4, context gestures use `GtkGestureClick` (button 3) and popover menus (`GtkPopoverMenu`), while drag-and-drop uses `GtkDragSource` and `GtkDropTarget`.
- In Cocoa, `NSView` provides an intrinsic `menu` property (`[view setMenu:menu]`). When right-clicked, AppKit automatically performs view hit-testing and presents the `NSMenu`. For collection views (`NSTableView` / `NSOutlineView`), right-clicking must identify the clicked row index and adjust selection if necessary. Drag-and-drop relies on `NSPasteboard` writing protocols (`tableView:pasteboardWriterForRow:`, `draggingSession:willBeginAtPoint:`, `validateDrop:`, `acceptDrop:`).

Without a normative contract, cross-platform implementations diverge:
- Context menu clicks might fail to propagate the triggering `WidgetId`.
- Collection rows might present context menus for unselected items without updating selection.
- Drag sessions might leak memory or fail to report original source indices.

This contract defines the normative specification for Cocoa context menu attachment, hit-testing, action bridging, and collection row drag-and-drop.

---

## 2. Architecture of Context Menu Attachment

### 2.1 View-Level Menu Binding

In `crates/native-gui-cocoa/src/lib.rs`, `attach_context_menu(widget_id, menu_id)` establishes an association between the target widget's native view and a pre-compiled `NSMenu`:

```rust
// Contractual attachment logic:
pub fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
    let native_view = self.get_view(widget_id)?;
    let ns_menu = self.get_or_build_menu(menu_id)?;
    
    unsafe {
        // Assign NSView.menu property
        let _: () = msg_send![native_view, setMenu: ns_menu];
    }
    
    self.context_menus.insert(widget_id, menu_id);
    Ok(())
}
```

### 2.2 Hierarchical and Window-Level Fallbacks

- **Window Widgets**: An `NSWindow` does not inherit from `NSView` and has no `setMenu:` selector. For window widgets, the menu is attached to the window's `contentView`:
  ```rust
  let content_view: id = msg_send![window, contentView];
  let _: () = msg_send![content_view, setMenu: ns_menu];
  ```
- **Scroll-Enclosed Collections**: For `ListView`, `DataList`, `DataGrid`, and `TreeView`, the collection is hosted within an `NSScrollView`. The context menu is attached directly to the inner `NSTableView` / `NSOutlineView` document view, ensuring hit-testing occurs against row geometry rather than scrollbar track elements.

---

## 3. Selector and Action Translation Contract

### 3.1 Retained Action Target Routing

Every `NSMenuItem` constructed within the Cocoa backend is assigned the shared retained target `NativeGuiActionTarget` and the selector `native_guiHandleMenuAction:`:

```rust
let item: id = msg_send![class!(NSMenuItem), alloc];
let _: id = msg_send![item, initWithTitle: title_nsstr action: sel!(native_guiHandleMenuAction:) keyEquivalent: key_nsstr];
let _: () = msg_send![item, setTarget: action_target];
let _: () = msg_send![item, setTag: item_id.0 as isize];
```

### 3.2 Uniform Event Delivery

When a user selects an item from a context menu, AppKit invokes `native_guiHandleMenuAction:` on `NativeGuiActionTarget`. The bridge extracts the integer tag and dispatches `UiEvent::MenuItemSelected`:

```rust
UiEvent::MenuItemSelected {
    widget_id: active_context_widget.unwrap_or(widget_id),
    item_id: MenuItemId(tag as u32),
}
```

This guarantees 100% semantic equivalence between top-level menu-bar activations and context-menu activations.

---

## 4. Collection-Level Context Hit-Testing

### 4.1 Right-Click Row Detection

When a right-click occurs over an `NSTableView`:
1. AppKit calls `[tableView menuForEvent:event]`.
2. The custom `NativeGuiTableBridge` intercepts the call, converts the event window location to table view local coordinates via `[tableView convertPoint:[event locationInWindow] fromView:nil]`.
3. The table view queries `[tableView rowAtPoint:point]`.
4. If `row >= 0`:
   - If the right-clicked row is not already part of the selection, the table view modifies selection to include only this row, emitting `UiEvent::SelectionChanged`.
   - If the row is already part of a multi-selection, the multi-selection is preserved.
5. The method returns the context `NSMenu`.

### 4.2 Background Right-Click Invariant

If `row < 0` (the click occurred in the empty area below the last item):
- The table view does not clear the selection.
- The context menu is still displayed if attached to the container view, but row-specific actions (e.g., "Edit Row", "Delete Row") must be dynamically disabled via `validateMenuItem:`.

---

## 5. Drag-and-Drop Bridge Protocol

### 5.1 Custom Pasteboard Identifier

Row drag-and-drop operations on macOS use a private, collision-free Uniform Type Identifier (UTI):
```
rs.native-gui.table-row
```

### 5.2 Drag Initiation (`tableView:pasteboardWriterForRow:`)

When `set_row_drag(widget_id, true, _)` is active:
1. AppKit queries `tableView:pasteboardWriterForRow:` for each dragged row.
2. The bridge constructs an `NSPasteboardItem`:
   ```rust
   let pb_item: id = msg_send![class!(NSPasteboardItem), new];
   let row_str = format!("{}", row);
   let ns_str = NSString::from_str(&row_str);
   let uti = NSString::from_str("rs.native-gui.table-row");
   let _: () = msg_send![pb_item, setString: ns_str forType: uti];
   ```
3. Delegate method `tableView:draggingSession:willBeginAtPoint:forRowIndexes:` fires:
   ```rust
   let indices = parse_index_set(row_indexes);
   self.event_queue.push(UiEvent::DragStarted { widget_id, indices });
   ```

### 5.3 Drop Validation and Acceptance

When the cursor moves over a target drop destination:
1. `tableView:validateDrop:proposedRow:proposedDropOperation:` is invoked.
2. The bridge verifies that the dragging pasteboard contains `rs.native-gui.table-row`.
3. If valid, it returns `NSDragOperationMove`.
4. Upon release, `tableView:acceptDrop:row:dropOperation:` is invoked:
   - Reads serialized source row indices from the pasteboard.
   - Calculates target insertion row.
   - Emits:
     ```rust
     UiEvent::Dropped {
         widget_id,
         target_index: proposed_row as usize,
         source_indices,
     }
     ```

---

## 6. Shared UiEvent Contract and Parity

| Event | macOS Cocoa Mapping | Win32 Parity Seam | Linux GTK4 Parity Seam |
|---|---|---|---|
| `MenuItemSelected` | `native_guiHandleMenuAction:` via `NSMenuItem.tag` | `WM_COMMAND` (LOWORD(wParam)) | `g_signal_connect("activate")` |
| `DragStarted` | `draggingSession:willBeginAtPoint:` | `IDropSource::QueryContinueDrag` | `GtkDragSource::drag-begin` |
| `Dropped` | `tableView:acceptDrop:row:` | `IDropTarget::Drop` | `GtkDropTarget::drop` |

---

## 7. Lifecycle, Teardown, and Memory Safety

1. **Menu Detachment on Widget Removal**:
   When `Ui::remove(widget_id)` is invoked:
   - The view's `menu` property is set to `nil`: `[view setMenu:nil]`.
   - The entry in `context_menus` map is purged.
   - Any retained `NSMenu` instances held solely by this attachment are decremented and released.
2. **Session Cleanup on Window Close**:
   If an active drag session is in progress when the parent window is ordered out or closed, the session is cancelled via `[[event draggingSession] cancelDrag]` to prevent dangling coordinate lookups.

---

## 8. Capability Reporting and Error Matrix

| Capability | macOS Support | Fallback / Error Behavior |
|---|---|---|
| View Context Menu | Fully Supported | `NSView.menu` |
| Table Row Context Menu | Fully Supported | Row hit-testing via `rowAtPoint:` |
| Intrasite Row Reorder | Fully Supported | Pasteboard UTI `rs.native-gui.table-row` |
| Cross-App Drag / Drop | Unsupported | Internal types only; returns `UnsupportedCapability` if requested |
| Custom Drag Visuals | Planned | Default AppKit badge preview |

---

## 9. Edge Cases and Defensive Invariants

| Edge Case | Contractual Invariant |
|---|---|
| Right-click on disabled widget | Context menu is suppressed; `[view menu]` returns `nil`. |
| Escape pressed during drag | Drag cancels cleanly; `Dropped` event is NOT dispatched; no leak. |
| Re-attaching context menu | Previous `NSMenu` is replaced; no duplicate handlers. |
| Dropping onto identical index | `Dropped` event still emits with `target_index == source_index`; application layer decides no-op. |
| Out-of-bounds drop target | Clamped to `numberOfRows` (drop at end of collection). |

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `COCOA-CTX-001` | View Context Menu Attachment | Call `attach_context_menu(btn, menu)`; assert `[view menu] != nil`. |
| `COCOA-CTX-002` | Window Context Menu Attachment | Attach context menu to window; assert attached to `contentView`. |
| `COCOA-CTX-003` | Context Menu Item Selection | Select item with ID 104; assert `MenuItemSelected { item_id: 104 }` emitted. |
| `COCOA-CTX-004` | Table Row Hit-Testing | Right-click coordinate inside Row 3; assert Row 3 is selected. |
| `COCOA-CTX-005` | Table Background Right-Click | Right-click below last row; assert existing selection is preserved. |
| `COCOA-CTX-006` | Preserved Multi-Selection Context | Multi-select Rows 1, 2; right-click Row 2; assert multi-selection remains. |
| `COCOA-CTX-007` | Unselected Row Right-Click | Multi-select Rows 1, 2; right-click Row 5; assert selection resets to Row 5. |
| `COCOA-CTX-008` | Row Drag Initiation Event | Initiate drag on Row 2; assert `UiEvent::DragStarted { indices: [2] }` emitted. |
| `COCOA-CTX-009` | Multi-Row Drag Initiation | Drag selected Rows 0, 3; assert `DragStarted { indices: [0, 3] }` emitted. |
| `COCOA-CTX-010` | Custom UTI Registration | Inspect pasteboard during drag; assert type `rs.native-gui.table-row` exists. |
| `COCOA-CTX-011` | Drop Acceptance Event | Release dragged rows onto Row 7; assert `UiEvent::Dropped { target_index: 7 }`. |
| `COCOA-CTX-012` | Drop Cancellation via Escape | Cancel drag session; assert NO `Dropped` event is emitted. |
| `COCOA-CTX-013` | Disabled Widget Context Suppression | Set `set_enabled(widget, false)`; assert right-click does not open menu. |
| `COCOA-CTX-014` | Widget Teardown Menu Cleanup | Call `Ui::remove(widget)`; assert `[view menu]` is nullified. |
| `COCOA-CTX-015` | Rapid Menu Replacement | Call `attach_context_menu` repeatedly; verify clean replacement without leak. |
