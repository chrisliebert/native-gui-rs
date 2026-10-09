# Decision Contract: CAP-002b Native Focus Application, Focus Traversal, and Cross-Platform Event Evidence

- **ID:** B-224 / CAP-002b
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L1 cap-002b-native-focus
- **Scope:** `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/{native-gui-mock,native-gui-win32,native-gui-gtk,native-gui-cocoa}/src/lib.rs`

---

## 1. Context and Problem Statement

Keyboard navigation and focus management are fundamental pillars of desktop accessibility and usability. Users navigate between interactive controls using the Tab / Shift+Tab keys, directional keys, access keys, or pointer clicks. To maintain an intuitive experience, the GUI framework must provide:
1. Deterministic focusability rules matching platform native expectations.
2. Programmatic focus requests and traversal (`focus`, `focus_next`, `focus_previous`, `focus_order`).
3. Clean synchronization between the native OS focus manager (which may shift focus due to user clicks or window activation) and the application's logical state.
4. Predictable, lossless notification delivery via `UiEvent::FocusChanged { widget_id, focused }`.

Historically, differing OS focus implementations present severe behavioral divergence:
- **Win32**: Focus is tied to HWND window handles. Navigable controls require the `WS_TABSTOP` window style. Focus changes trigger `WM_SETFOCUS` and `WM_KILLFOCUS`. Subclassed controls and custom window procedures process these messages independently. Calling `SetFocus` on a disabled or invisible window fails or yields unexpected behavior.
- **Linux GTK4**: Focus is governed by the `gtk::WidgetExt` API (`set_can_focus`, `grab_focus`, `is_focus`) and signaled via `GtkEventControllerFocus` controllers (`enter`, `leave`). GTK separates focusability from default widget activation and handles composite widgets (e.g. entry inside combo boxes) hierarchically.
- **macOS (Cocoa)**: AppKit uses the `NSResponder` chain and `[NSWindow makeFirstResponder:]`. Controls declare focus readiness via `acceptsFirstResponder` and `refusesFirstResponder`. AppKit does not emit a generic window-level notification when the first responder changes due to mouse clicks or Tab cycles, requiring explicit delegate/subclass interception.
- **Headless Mock**: Testing and CI environments require an authoritative reference model that accurately models tab ordering, wrap-around, disabled-subtree exclusion, and deterministic loss-before-gain event ordering without depending on a physical display server.

This normative decision contract defines the cross-platform specification, backend integration invariants, error handling, and conformance test scenarios for native focus application in `native-gui`.

---

## 2. Shared Focus Model and Invariants

### 2.1 Focusability Vocabulary and Precedence

The focusability of a widget in `native-gui` is governed by a two-tier evaluation hierarchy:

1. **Per-Kind Natural Defaults (`crates/native-gui-core/src/focus.rs::default_focusable`)**:
   Standard interactive controls default to focusable (`true`):
   - `Button`, `Checkbox`, `RadioButton`, `TextInput`, `TextArea`, `Slider`, `SpinBox`, `ComboBox`, `DatePicker`, `LinkLabel`, `ListView`, `DataList`, `DataGrid`, `TreeView`, `Canvas`, `VulkanCanvas`.
   Non-interactive or pure container widgets default to non-focusable (`false`):
   - `Window`, `Container`, `Label`, `ProgressBar`, `Separator`, `GroupBox`, `Tabs`, `Image`, `SplitPane`, `AlertDialog`, `FileChooserDialog`, `FontDialog`, `Toolbar`.

2. **Explicit Metadata Override (`WidgetSpec.focusable`)**:
   Applications may explicitly override focusability via `WidgetSpec.with_focusable(bool)` at creation or dynamically at runtime via `Ui::set_focusable(widget_id, bool)`.
   When `spec.focusable` is `Some(val)`, `val` takes precedence over `default_focusable(kind)`.

```rust
pub fn is_focusable(spec: &WidgetSpec) -> bool {
    spec.enabled && spec.visible && spec.focusable.unwrap_or_else(|| default_focusable(spec.kind))
}
```

### 2.2 Traversal Order and Tab Navigation

1. **Creation-Order Traversal**: In the absence of an explicit tab order metadata list, the natural focus order corresponds to the depth-first creation order of all attached widgets currently in the widget tree.
2. **Eligibility Filtering**: Any widget that is disabled (`enabled == false`), hidden (`visible == false`), or non-focusable (`is_focusable == false`) is strictly pruned from the focus candidate list.
3. **Wrap-Around Navigation**:
   - `Ui::focus_next()`: Advances focus to the next eligible widget in traversal order. If the currently focused widget is the last eligible widget, focus wraps around to the first eligible widget.
   - `Ui::focus_previous()`: Shifts focus to the preceding eligible widget in traversal order. If the currently focused widget is the first eligible widget, focus wraps around to the last eligible widget.
4. **Empty Order Handling**: If no widgets in the hierarchy meet the eligibility criteria, `focus_next()` and `focus_previous()` execute as safe no-ops and return `Ok(None)`.

### 2.3 Loss-Before-Gain Event Invariant

Whenever focus moves from Widget $A$ to Widget $B$ ($A \ne B$):
- **Rule 1 (Order)**: The defocus notification for $A$ (`UiEvent::FocusChanged { widget_id: A, focused: false }`) **MUST strictly precede** the focus acquisition notification for $B$ (`UiEvent::FocusChanged { widget_id: B, focused: true }`).
- **Rule 2 (Atomicity)**: At no point shall a query to `Ui::focused()` report multiple simultaneous focused widgets.
- **Rule 3 (Deduplication)**: Setting focus to a widget that is already focused is an idempotent no-op; no redundant `FocusChanged` event is emitted.

---

## 3. Win32 Implementation Details

### 3.1 Style Flags and Native Focus Transitions

In `crates/native-gui-win32/src/lib.rs`:
- **Style Flag Application (`set_focusable`)**:
  When focusability is enabled on an HWND, `WS_TABSTOP` is added to the window's style via `GetWindowLongPtrW` / `SetWindowLongPtrW(GWL_STYLE, ...)`:
  ```rust
  let current_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
  let new_style = if focusable {
      current_style | (WS_TABSTOP.0 as isize)
  } else {
      current_style & !(WS_TABSTOP.0 as isize)
  };
  SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
  ```
- **Native SetFocus (`set_focus`)**:
  `Win32Backend::set_focus` performs pre-flight validation against widget visibility and enabled state. If the target widget is hidden or disabled, it returns `GuiError::UnsupportedWidget("cannot focus disabled or invisible widget")`.
  On success, it invokes `Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd))`.

### 3.2 Message Interception and Bridging

Native focus changes triggered by user clicks or keyboard navigation arrive via `WM_SETFOCUS` and `WM_KILLFOCUS`:
1. Custom window classes (`Window`, `Container`, `Canvas`, `DataGrid`) intercept these in `window_proc` and `data_grid_window_proc`.
2. Standard Windows controls (`Button`, `Edit`, `ListBox`, `ComboBox`, `Static`) intercept these in the installed subclass procedure (`control_subclass_proc`).
3. To prevent re-entrant event loop corruption, intercepted focus messages are reposted to the window queue via internal application messages:
   - `WM_BRIDGED_FOCUS_IN` (`WM_USER + 0x8010`): maps to `UiEvent::FocusChanged { widget_id, focused: true }`.
   - `WM_BRIDGED_FOCUS_OUT` (`WM_USER + 0x8011`): maps to `UiEvent::FocusChanged { widget_id, focused: false }`.
4. When `DefWindowProcW` or the original control proc executes, it properly repaints the standard Windows dotted focus rectangle.

---

## 4. Linux GTK4 Implementation Details

### 4.1 WidgetExt and CanFocus Property

In `crates/native-gui-gtk/src/lib.rs`:
- **Focusability Configuration**:
  `LinuxGtkBackend::set_focusable` delegates directly to GTK4:
  ```rust
  widget.set_can_focus(focusable);
  ```
  For composite widgets, such as `GtkDropDown` or search bars, `set_can_focus` is applied to the focusable inner child.
- **Programmatic Grab**:
  `LinuxGtkBackend::set_focus` executes:
  ```rust
  let success = widget.grab_focus();
  if !success {
      return Err(GuiError::Backend("GTK grab_focus rejected".into()));
  }
  ```

### 4.2 GtkEventControllerFocus Integration

To observe organic focus transitions:
1. During widget creation (`create_widget`), an instance of `gtk::EventControllerFocus` is instantiated and attached to the native `gtk::Widget`:
   ```rust
   let focus_ctrl = gtk::EventControllerFocus::new();
   let queue_in = event_queue.clone();
   let wid_in = widget_id;
   focus_ctrl.connect_enter(move |_| {
       queue_in.borrow_mut().push_back(UiEvent::FocusChanged {
           widget_id: wid_in,
           focused: true,
       });
   });
   let queue_out = event_queue.clone();
   let wid_out = widget_id;
   focus_ctrl.connect_leave(move |_| {
       queue_out.borrow_mut().push_back(UiEvent::FocusChanged {
           widget_id: wid_out,
           focused: false,
       });
   });
   widget.add_controller(focus_ctrl);
   ```
2. GTK automatically handles focus loss when windows are deactivated or top-level modals appear.

---

## 5. macOS Cocoa Implementation Details

### 5.1 NSWindow Responder Chain

In `crates/native-gui-cocoa/src/lib.rs`:
- **Responder Activation (`set_focus`)**:
  When `set_focus` is called on a valid widget:
  ```objc
  NSView *targetView = lookup_view(widget_id);
  NSWindow *window = [targetView window];
  if ([targetView acceptsFirstResponder]) {
      BOOL success = [window makeFirstResponder:targetView];
      if (!success) {
          return Err(GuiError::Backend("makeFirstResponder rejected by view".into()));
      }
  } else {
      return Err(GuiError::UnsupportedWidget("view refuses first responder".into()));
  }
  ```
- **Control Focusability (`set_focusable`)**:
  AppKit standard controls inherit `acceptsFirstResponder` based on their `is_control` status. `set_focusable(false)` configures custom views (`NativeGuiCanvasView`, `NSTableView`) to return `NO` for `acceptsFirstResponder` and sets `refusesFirstResponder = YES` on standard controls where supported.

### 5.2 Cocoa Event Queue Bridging

AppKit does not have a global `NSWindowDidMoveFirstResponderNotification`. Focus events are bridged using two complementary channels:
1. **Programmatic Transitions**: `set_focus` explicitly synthesizes the `FocusChanged { focused: false }` for the prior responder and `FocusChanged { focused: true }` for the new responder into the thread-local queue.
2. **Subclassed Controls & Custom Views**: Custom classes (`NativeGuiCanvasView`, `NativeGuiTableBridge`) override `becomeFirstResponder` and `resignFirstResponder`, posting `FocusChanged` directly to `pump_native_events`.

---

## 6. Headless Mock Reference Model

The `MockBackend` in `crates/native-gui-mock/src/lib.rs` serves as the authoritative behavioral reference:
1. **Focus Storage**: Retains `current_focus: Option<WidgetId>`.
2. **State Updates**:
   - `set_focus(id)`: Verifies widget exists, is visible, and is enabled. If `current_focus` was `Some(prev)` and `prev != id`, pushes `FocusChanged { widget_id: prev, focused: false }`. Sets `current_focus = Some(id)` and pushes `FocusChanged { widget_id: id, focused: true }`.
   - `set_focusable(id, val)`: Updates metadata in the mock registry. If `current_focus == Some(id)` and `val == false`, clears focus and emits `FocusChanged { widget_id: id, focused: false }`.
3. **Deterministic Testing**: Allows simulating complex focus cycles, rapid multi-widget hops, and disabled-state invalidation in CI without native display servers.

---

## 7. Lifecycle Teardown and Tree Mutations

When a widget is removed from the UI via `Ui::remove(widget_id)`:
1. **Descendant Cascade**: If any widget in the subtree being removed currently holds focus (`ui.focused() == Some(target)`):
   - `Ui::remove` **MUST** clear the focus reference (`self.focused_widget = None`).
   - Emit `UiEvent::FocusChanged { widget_id: target, focused: false }`.
2. **Disabled Transition**:
   - If a currently focused widget is disabled via `Ui::set_enabled(widget_id, false)`, it immediately loses focus.
   - An event `UiEvent::FocusChanged { widget_id, focused: false }` is queued.

---

## 8. Public API Contract Summary

```rust
impl<B: Backend> Ui<B> {
    /// Configures whether a widget can receive keyboard focus.
    pub fn set_focusable(&mut self, id: WidgetId, focusable: bool) -> GuiResult<()>;

    /// Returns whether the widget can currently receive keyboard focus.
    pub fn is_focusable(&self, id: WidgetId) -> GuiResult<bool>;

    /// Programmatically shifts keyboard focus to the target widget.
    pub fn focus(&mut self, id: WidgetId) -> GuiResult<()>;

    /// Returns the WidgetId of the currently focused control, if any.
    pub fn focused(&self) -> Option<WidgetId>;

    /// Returns the current creation-order focus traversal chain.
    pub fn focus_order(&self) -> Vec<WidgetId>;

    /// Moves focus to the next eligible control in the traversal order.
    pub fn focus_next(&mut self) -> GuiResult<Option<WidgetId>>;

    /// Moves focus to the previous eligible control in the traversal order.
    pub fn focus_previous(&mut self) -> GuiResult<Option<WidgetId>>;
}
```

---

## 9. Error Handling and Edge Cases

| Scenario | Expected Behavior |
|---|---|
| Focus non-existent widget | Returns `Err(GuiError::WidgetNotFound(id))`. |
| Focus disabled widget (`enabled: false`) | Returns `Err(GuiError::UnsupportedWidget("widget is disabled"))`. State untouched. |
| Focus invisible widget (`visible: false`) | Returns `Err(GuiError::UnsupportedWidget("widget is hidden"))`. State untouched. |
| Focus non-focusable widget (`is_focusable: false`) | Returns `Err(GuiError::UnsupportedWidget("widget is not focusable"))`. State untouched. |
| Redundant focus call on current focused widget | Idempotent `Ok(())`. No events generated. |
| `focus_next()` with only 1 focusable widget | Retains focus on the single widget. No redundant events emitted. |
| `focus_next()` with 0 focusable widgets | Returns `Ok(None)`. Focused state remains `None`. |
| Removal of parent of focused child | Subtree cascade clears focus, emitting `FocusChanged { focused: false }`. |

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `CAP-FOC-001` | Natural Focusability Defaults | Verify `Button`, `TextInput`, `Canvas` return `true`; `Label`, `ProgressBar`, `Container` return `false`. |
| `CAP-FOC-002` | Explicit Focusable Override | Set `set_focusable(label, true)` and `set_focusable(button, false)`; assert `is_focusable` reflects overrides. |
| `CAP-FOC-003` | Traversal Chain Calculation | Create Window with 4 controls; verify `focus_order()` matches depth-first creation order. |
| `CAP-FOC-004` | Pruning Disabled Widgets from Traversal | Disable control 2; verify `focus_order()` skips control 2. |
| `CAP-FOC-005` | Pruning Hidden Widgets from Traversal | Hide control 3 via `set_visible(false)`; verify `focus_order()` excludes control 3. |
| `CAP-FOC-006` | Forward Traversal and Wrap-Around | Call `focus_next()` repeatedly across 3 controls; verify progression 1 -> 2 -> 3 -> 1. |
| `CAP-FOC-007` | Backward Traversal and Wrap-Around | Call `focus_previous()` from control 1; verify jump to control 3 -> 2 -> 1. |
| `CAP-FOC-008` | Loss-Before-Gain Event Sequencing | Switch focus from widget A to B; assert event queue receives `FocusChanged { A, false }` before `FocusChanged { B, true }`. |
| `CAP-FOC-009` | Redundant Focus Request Idempotency | Call `focus(A)` when A is already focused; verify event queue length does not increase. |
| `CAP-FOC-010` | Focus Request on Disabled Control Rejection | Attempt `focus(disabled_btn)`; assert returns `Err(UnsupportedWidget)`; focus remains on prior control. |
| `CAP-FOC-011` | Invalidation on Dynamic Disabling | When control A is focused, call `set_enabled(A, false)`; verify A loses focus and `FocusChanged { A, false }` is emitted. |
| `CAP-FOC-012` | Invalidation on Widget Removal | Remove focused widget; verify `ui.focused()` is `None` and blur event is dispatched. |
| `CAP-FOC-013` | Subtree Invalidation on Container Removal | Focus child in container; remove container; verify child loses focus cleanly without dangling references. |
| `CAP-FOC-014` | Win32 WS_TABSTOP Native Synchronization | Verify Win32 `set_focusable` alters `WS_TABSTOP` window style bits and `SetFocus` moves Windows caret/focus. |
| `CAP-FOC-015` | GTK4 / Cocoa Native Signal Reflection | Verify native enter/leave signal on `GtkEventControllerFocus` or `becomeFirstResponder` queues `FocusChanged`. |
