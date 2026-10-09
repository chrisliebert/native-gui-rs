# Decision Contract: NPC-008c Cocoa Toolbar Composition and Smoke Protocol

- **ID:** B-392 / NPC-008c
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L2 npc-008c-cocoa-toolbar
- **Scope:** `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`

---

## 1. Context and Problem Statement

Toolbars are primary desktop navigation and action surfaces. While Win32 utilizes common control `TOOLBARCLASSNAMEW` (`HWND`) and Linux GTK4 composes a `GtkBox` containing `Button` / `MenuButton` controls, macOS Cocoa represents toolbars via `NSToolbar`, an AppKit object owned directly by an `NSWindow` rather than an `NSView` hierarchy child.

This architectural difference creates unique integration challenges:
1. **Window-Owned vs View-Owned**: In `native-gui`, layout trees are composed of `WidgetId`s attached via flexbox (`taffy`). `NSToolbar` cannot be placed arbitrarily inside an `NSView` subhierarchy; it must attach directly to `[window setToolbar:]`.
2. **Identifier Minting**: AppKit requires unique `NSToolbarItemIdentifier` strings for every toolbar item and queries an `NSToolbarDelegate` to vend items dynamically.
3. **Dropdown Tools**: macOS 10.15 introduced `NSMenuToolbarItem`, enabling modern split/dropdown toolbar items, whereas older systems require custom views.
4. **Orientation Invariance**: AppKit toolbars are strictly horizontal and positioned in the window title bar / unified header; vertical toolbars do not exist in standard AppKit.
5. **Validation and Action Routing**: AppKit's automatic menu/toolbar validation loop can inadvertently enable disabled tools unless `validateToolbarItem:` is explicitly implemented.

This contract defines the normative specification for Cocoa `NSToolbar` composition, item delegation, event dispatch, typed capability refusals, and live verification protocol.

---

## 2. Architecture of Window-Owned NSToolbar

### 2.1 The Placeholder View Pattern

To participate in the backend-agnostic widget hierarchy without violating AppKit constraints:
- `WidgetKind::Toolbar` instantiates a zero-height placeholder `NSView` inside the window's layout tree to maintain layout node parity (the placeholder is a plain `NSView`; no custom class is registered).
- The actual native `NSToolbar` is instantiated and retained within `MacosBackend::toolbars: HashMap<WidgetId, id>`.
- Attachment occurs at `Ui::add_child` or `Ui::show`: the backend walks the widget hierarchy to identify the ancestor `NSWindow` and calls:
  ```rust
  let _: () = msg_send![window, setToolbar: ns_toolbar];
  ```

### 2.2 Window Teardown and Detachment

When a toolbar or its parent window is removed:
```rust
// On remove(toolbar_id):
if let Some(ns_toolbar) = self.toolbars.remove(&toolbar_id) {
    if let Some(window) = self.find_ancestor_window(toolbar_id) {
        let _: () = msg_send![window, setToolbar: nil];
    }
    let _: () = msg_send![ns_toolbar, setDelegate: nil];
    let _: () = msg_send![ns_toolbar, release];
}
```
This guarantees no dangling delegate callbacks occur after widget disposal.

---

## 3. Item Identifier Minting & Delegation Model

### 3.1 Deterministic Identifier Minting

AppKit identifies toolbar items via string keys. To prevent collisions across multiple toolbars and ensure stateless reconstruction, identifiers are minted as:
```
native_gui.tool.<widget_id>.<tool_id>
```
For example, tool ID 4 on toolbar widget 12 receives identifier `native_gui.tool.12.4`. Standard separators utilize AppKit's intrinsic identifier `NSToolbarSeparatorItemIdentifier`.

### 3.2 The NativeGuiToolbarDelegate Contract

A registered Objective-C delegate class `NativeGuiToolbarDelegate` implements the formal `NSToolbarDelegate` methods:

| Delegate Method | Return Value / Behavior |
|---|---|
| `toolbarAllowedItemIdentifiers:` | Vends an `NSArray` of all minted identifiers + standard separators. |
| `toolbarDefaultItemIdentifiers:` | Vends the initial item ordering configured in `WidgetSpec.toolbar_items`. |
| `toolbarSelectableItemIdentifiers:` | Vends identifiers corresponding to toggleable/checkable tools. |
| `toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:` | Vends configured `NSToolbarItem` or `NSMenuToolbarItem`. |

---

## 4. Dropdown Tools and NSMenuToolbarItem

For tools marked as `ToolKind::Dropdown`:
1. **macOS 10.15+ Path**: Instantiates `NSMenuToolbarItem`.
   - Attaches an `NSMenu` populated from the associated `MenuId`.
   - Configures `[item setShowsIndicator:YES]`.
2. **Action Precedence**:
   - Clicking the primary icon button fires `UiEvent::ToolActivated`.
   - Clicking the dropdown chevron/indicator reveals the `NSMenu` and fires `UiEvent::ToolDropdown { widget_id, tool_id }`.

---

## 5. Shared Action Target and Event Translation

All toolbar items route clicks through the retained `NativeGuiActionTarget` with selector `native_guiHandleToolbarAction`:

```rust
// Event extraction in Action Target:
let tag: isize = msg_send![sender, tag];
let tool_id = ToolId(tag as u32);
let (widget_id, is_checkable, radio_group) = self.resolve_tool_metadata(sender)?;

if is_checkable {
    let new_state = self.toggle_tool(widget_id, tool_id, radio_group);
    self.event_queue.push(UiEvent::ToolToggled { widget_id, tool_id, state: new_state });
} else {
    self.event_queue.push(UiEvent::ToolActivated { widget_id, tool_id });
}
```

### 5.1 Radio Exclusivity Invariant

When a tool belonging to a radio group is activated:
- The clicked tool's state changes to `true`.
- Any previously selected peer within the same radio group is unselected (`state: false`).
- A `ToolToggled` event is emitted for each modified tool in toolbar order, guaranteeing identical semantics to Win32 and GTK4.

### 5.2 Explicit Validation Override

AppKit invokes `validateToolbarItem:` before rendering. The delegate answers based on the stored `WidgetSpec`:
```rust
// Returning NO prevents AppKit from auto-enabling disabled items
[actionTarget validateToolbarItem:item] -> (tool.enabled && tool.visible) ? YES : NO
```

---

## 6. Orientation & Typed Capabilities

AppKit supports only horizontal toolbars embedded in the window frame.

- **Refusal Contract**:
  - Declarative specification: If a toolbar is created with `orientation: ContainerDirection::Vertical`, creation fails immediately with:
    ```rust
    Err(GuiError::UnsupportedCapability("toolbar_vertical"))
    ```
  - Runtime setter: Calling `Ui::set_toolbar_orientation(toolbar_id, ContainerDirection::Vertical)` returns:
    ```rust
    Err(GuiError::UnsupportedCapability("toolbar_vertical"))
    ```
  - Re-applying `ContainerDirection::Horizontal` is a benign no-op returning `Ok(())`.

---

## 7. Hover and Overflow Behaviors

### 7.1 Hover Events Gate

AppKit's `NSToolbarItem` does not expose hover tracking notifications without private APIs. Therefore:
- The capability `toolbar_hover_events` is honestly reported as **Unsupported** on macOS.
- `UiEvent::ToolHovered` is NOT emitted on macOS, and documentation explicitly documents this platform boundary.

### 7.2 Native AppKit Overflow

When the window width is insufficient to display all items:
- AppKit automatically collapses overflowing items into a trailing chevron button (`>>`).
- Selecting an item from the overflow menu triggers the exact same `native_guiHandleToolbarAction:` target, emitting normal `ToolActivated` / `ToolToggled` events.

---

## 8. State Synchronization & Mutability

### 8.1 Rebuilding Tools via `set_toolbar_items`

When `Ui::set_toolbar_items(widget_id, items)` is called:
1. Old toolbar items are removed via `[toolbar removeItemAtIndex:]` in reverse order.
2. The delegate's internal manifest is refreshed with new minted identifiers.
3. New items are inserted via `[toolbar insertItemWithItemIdentifier:atIndex:]`.
4. Stored enable/disable and check states are re-applied.

---

## 9. Live macOS Smoke Protocol

Verification on physical or CI macOS machines must follow this 5-step test sequence:
1. **Window Attachment**: Launch window with toolbar; assert `[window toolbar] != nil` and toolbar is visible in unified titlebar.
2. **Item Clicking**: Click standard tool; assert `UiEvent::ToolActivated` is received with matching `ToolId`.
3. **Toggle & Radio Switching**: Click checkable tool; assert `ToolToggled { state: true }`. Click radio peer; assert previous peer emits `false` and new peer emits `true`.
4. **Dropdown Verification**: Click dropdown tool chevron; assert menu displays and `ToolDropdown` is logged.
5. **Disabled State Invariant**: Set tool `enabled = false`; attempt click; assert visually dimmed and no event emitted.

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `COCOA-TB-001` | Toolbar Window Attachment | Show window with toolbar; verify `[window toolbar]` is non-nil. |
| `COCOA-TB-002` | Item Identifier Round-Trip | Mint identifier for widget 5, tool 10; verify parses back to `(5, 10)`. |
| `COCOA-TB-003` | Delegate Item Vending | Delegate queried for minted ID; verify returns valid `NSToolbarItem`. |
| `COCOA-TB-004` | Standard Separator Insertion | Spec contains separator; verify inserts `NSToolbarSeparatorItemIdentifier`. |
| `COCOA-TB-005` | Plain Tool Activation | Click plain button; verify `UiEvent::ToolActivated { tool_id }` emitted. |
| `COCOA-TB-006` | Toggle Tool Event | Click toggle button; verify `UiEvent::ToolToggled { state: true }` emitted. |
| `COCOA-TB-007` | Radio Exclusivity Enforcement | Toggle active radio tool; verify peer emits `false` and target emits `true`. |
| `COCOA-TB-008` | Dropdown Menu Item Creation | Create dropdown tool; verify item is kind of `NSMenuToolbarItem`. |
| `COCOA-TB-009` | Dropdown Click Event | Click dropdown indicator; verify `UiEvent::ToolDropdown` emitted. |
| `COCOA-TB-010` | Vertical Orientation Refusal | Create or set vertical toolbar; verify returns `UnsupportedCapability("toolbar_vertical")`. |
| `COCOA-TB-011` | Horizontal Orientation No-Op | Call `set_toolbar_orientation(Horizontal)`; assert returns `Ok(())`. |
| `COCOA-TB-012` | Disabled Item Validation | Disabled tool queried via `validateToolbarItem:`; assert returns `NO`. |
| `COCOA-TB-013` | Dynamic Item List Replacement | Call `set_toolbar_items` with new list; verify toolbar reflects new count. |
| `COCOA-TB-014` | Overflow Item Routing | Trigger item through AppKit overflow menu; verify event emits identically. |
| `COCOA-TB-015` | Toolbar Teardown Cleanup | Remove toolbar widget; verify `[window toolbar]` is set to `nil` and freed. |
