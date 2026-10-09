# Decision Contract: CAP-001d Cocoa NSAccessibility Mapping, Role Taxonomy, and Verification Protocol

- **ID:** B-207 / CAP-001d
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L4 cap-001d-cocoa-accessibility
- **Scope:** `crates/native-gui-core/src/access.rs`, `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`

---

## 1. Context and Problem Statement

Accessibility on macOS is provided by the VoiceOver screen reader, Switch Control, and accessibility inspectors communicating via Apple's Accessibility APIs. On modern macOS (OS X 10.10+), AppKit exposes the formal `NSAccessibility` protocol (`NSAccessibilityElement`, `NSAccessibilityProtocol`), which replaces legacy informal NSAccessibility attribute methods (`accessibilityAttributeValue:`).

To ensure that applications created with `native-gui` are first-class citizens on macOS:
1. Every widget must expose an appropriate `NSAccessibilityRole` corresponding to its semantic `AccessibleRole`.
2. Accessible labels (`accessibilityLabel`) and help descriptions (`accessibilityHelp`) must faithfully reflect application metadata configured via `WidgetSpec.accessibility` or dynamic setters (`set_accessible_name`, `set_accessible_description`).
3. Layout containers and decorative elements must not pollute the VoiceOver accessibility hierarchy (`isAccessibilityElement = NO`), while interactive controls must remain accessible (`isAccessibilityElement = YES`).
4. Custom controls, such as `NativeGuiCanvasView`, must implement programmatic accessibility protocols rather than decaying into invisible visual dead zones.

This normative decision contract defines the mapping of the shared accessibility model (`crates/native-gui-core/src/access.rs`) to AppKit's `NSAccessibility` protocol, the dynamic setter lifecycle, container hierarchy rules, and the verification test suite.

---

## 2. Shared Accessibility Architecture and Role Taxonomy

### 2.1 The Portable Role Model

`crates/native-gui-core/src/access.rs` establishes the portable `AccessibleRole` enumeration. In macOS AppKit, each role maps to a standard `NSAccessibilityRole` string constant:

| AccessibleRole (Shared) | AppKit NSAccessibilityRole | Description / VoiceOver Announcement |
|---|---|---|
| `Button` | `NSAccessibilityButtonRole` | Push button, toggle button, action control |
| `Checkbox` | `NSAccessibilityCheckBoxRole` | Two-state or three-state checkbox |
| `RadioButton` | `NSAccessibilityRadioButtonRole` | Mutually exclusive radio option |
| `StaticText` | `NSAccessibilityStaticTextRole` | Read-only static label text |
| `TextInput` | `NSAccessibilityTextFieldRole` | Single-line editable text field |
| `TextArea` | `NSAccessibilityTextAreaRole` | Multi-line editable document text view |
| `Slider` | `NSAccessibilitySliderRole` | Continuous or discrete range slider |
| `SpinBox` | `NSAccessibilityIncrementorRole` | Stepper / up-down increment control |
| `ProgressBar` | `NSAccessibilityProgressIndicatorRole` | Determinate or indeterminate progress bar |
| `ComboBox` | `NSAccessibilityPopUpButtonRole` | Dropdown selection list |
| `Tabs` | `NSAccessibilityTabGroupRole` | Tab strip container |
| `Image` | `NSAccessibilityImageRole` | Graphical illustration or raster image |
| `Link` | `NSAccessibilityLinkRole` | Clickable hyperlink (`LinkLabel`) |
| `List` | `NSAccessibilityListRole` | Single-column list view (`ListView`, `DataList`) |
| `Table` | `NSAccessibilityTableRole` | Tabular data grid (`DataGrid`) |
| `Tree` | `NSAccessibilityOutlineRole` | Hierarchical outline view (`TreeView`) |
| `Splitter` | `NSAccessibilitySplitGroupRole` | Resizable split container (`SplitPane`) |
| `Window` | `NSAccessibilityWindowRole` | Top-level application window |
| `Dialog` | `NSAccessibilityWindowRole` | Modal dialog or alert sheet |
| `Group` | `NSAccessibilityGroupRole` | Labeled container (`GroupBox`) |
| `Toolbar` | `NSAccessibilityToolbarRole` | Action button strip |
| `Canvas` | `NSAccessibilityGroupRole` | Custom drawing area (hosts semantic children) |

### 2.2 Accessibility Element Criteria

In AppKit, whether a view is inspected by assistive technologies is governed by `isAccessibilityElement`:
```objc
- (BOOL)isAccessibilityElement {
    // 1. If explicitly configured in spec:
    if (has_accessible_name || has_accessible_role) return YES;
    // 2. Standard interactive controls are always elements:
    if (is_control(self.kind)) return YES;
    // 3. Unnamed layout containers and separators are ignored:
    return NO;
}
```
This ensures screen readers do not narrate empty structural `Container` or `Separator` widgets.

---

## 3. NSAccessibility Protocol Implementation in AppKit

### 3.1 Standard Controls

Standard AppKit views (`NSButton`, `NSTextField`, `NSSlider`, `NSProgressIndicator`, `NSComboBox`) natively implement `NSAccessibility`. `MacosBackend` decorates these controls:
- **`set_accessible_name`**:
  ```objc
  [view setAccessibilityLabel:[NSString stringWithUTF8String:name]];
  ```
- **`set_accessible_description`**:
  ```objc
  [view setAccessibilityHelp:[NSString stringWithUTF8String:desc]];
  ```
- **Fallback Name Resolution**: If no explicit accessible name is provided, AppKit standard controls naturally fall back to their visible title, button title, or window title.

### 3.2 Custom Views (`NativeGuiCanvasView`, `NSTableView`)

Custom views declared via the Objective-C runtime implement the formal protocol directly:
```objc
- (NSString *)accessibilityLabel {
    return lookup_accessible_name(self.native_guiWidgetId);
}

- (NSString *)accessibilityHelp {
    return lookup_accessible_description(self.native_guiWidgetId);
}

- (NSAccessibilityRole)accessibilityRole {
    AccessibleRole role = lookup_accessible_role(self.native_guiWidgetId);
    return map_role_to_cocoa(role);
}

- (BOOL)isAccessibilityEnabled {
    return lookup_widget_enabled(self.native_guiWidgetId);
}
```

---

## 4. Hierarchy and Parent-Child Accessibility Navigation

VoiceOver navigates hierarchies using `accessibilityParent` and `accessibilityChildren`:
1. **Window Root**: The `NSWindow`'s accessibility parent is the application instance (`NSApp`). Its children are its content view and native toolbar.
2. **Containers**: `NSView` containers vend an `NSArray` of their attached child views in visual layout order (top-to-bottom, left-to-right).
3. **Table & Outline Views**:
   - `NSTableView` vends rows (`NSAccessibilityRow`) as children.
   - Each row vends cells (`NSAccessibilityCell`).
   - VoiceOver automatically announces column headers and row positions (e.g. "Row 2 of 50").
4. **Canvas Semantics Bridge (B-129)**:
   When `Ui::set_canvas_semantics` is called, `NativeGuiCanvasView` dynamically instantiates virtual `NSAccessibilityElement` children matching each `SemanticNode`, assigning bounding rectangles transformed to screen coordinates.

---

## 5. Value and State Synchronization

When widgets change value or state, accessibility attributes update in tandem:
- **`Ui::set_enabled(widget_id, bool)`**:
  Synchronizes `accessibilityEnabled`. VoiceOver announces "dimmed" or "unavailable" for disabled controls.
- **`Ui::set_value` (Slider / ProgressBar)**:
  Updates `accessibilityValue`. For determinate progress bars, AppKit automatically reads progress percentages.
- **`Ui::set_checked` (Checkbox / RadioButton)**:
  Updates `accessibilityValue` to `@(1)` (checked) or `@(0)` (unchecked).

---

## 6. Live macOS Smoke Verification Protocol

Because Windows and Linux CI environments cross-compile macOS binaries without an active Quartz display server, runtime accessibility assertions require the **macOS Live Smoke Protocol**:

1. **Test Runner Target**: Executes in the `cocoa-macos` CI cell (`macos-latest`) or during an interactive contributor session on Apple Silicon / Intel macOS.
2. **Programmatic AX Read-Back Harness**:
   Instead of launching VoiceOver, tests verify accessibility properties using AppKit's own API on the main thread:
   ```rust
   #[test]
   #[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
   fn test_cocoa_accessibility_readback() {
       let mut backend = MacosBackend::default();
       let mut ui = Ui::new(backend);
       let window = ui.create_window("AX Test", 400, 300).unwrap();
       let button = ui.create_widget(WidgetKind::Button, Some("Submit")).unwrap();
       ui.attach(window, button).unwrap();

       ui.set_accessible_name(button, "Submit Form").unwrap();
       ui.set_accessible_description(button, "Submits payment information").unwrap();

       // Read-back verification via AppKit protocol:
       let view = ui.backend().lookup_view(button);
       unsafe {
           let label: id = msg_send![view, accessibilityLabel];
           let label_str = nsstring_to_rust(label);
           assert_eq!(label_str, "Submit Form");

           let help: id = msg_send![view, accessibilityHelp];
           let help_str = nsstring_to_rust(help);
           assert_eq!(help_str, "Submits payment information");

           let role: id = msg_send![view, accessibilityRole];
           let role_str = nsstring_to_rust(role);
           assert_eq!(role_str, "AXButton");
       }
   }
   ```

---

## 7. Error Handling and Edge Cases

| Condition | Behavior |
|---|---|
| Setting accessible name on non-existent widget | Returns `Err(GuiError::WidgetNotFound(id))`. |
| Empty string passed to `set_accessible_name` | Clears custom label; control reverts to standard title fallback. |
| VoiceOver focus on disabled control | Announces control as dimmed; actions are rejected by the backend. |
| Rapid metadata updates | `accessibilityLabel` updates synchronously; zero memory leaks or dangling NSString allocations. |
| Unparented custom view | `accessibilityParent` returns `nil` safely without crashing. |

---

## 8. Conformance to macOS Human Interface Guidelines (HIG)

1. **Concise Labels**: Accessible labels must describe the action or content concisely without repeating the role (e.g. "Play", NOT "Play Button").
2. **Contextual Help**: Descriptions provide supplemental context only when the label is insufficient (e.g. "Pressing Enter sends the message immediately").
3. **Keyboard Focus Echo**: Moving focus via Tab or `Ui::focus` triggers immediate VoiceOver cursor relocation to the active control.

---

## 9. Public API Contract Summary

```rust
impl<B: Backend> Ui<B> {
    /// Sets the accessible announcement label for a widget.
    pub fn set_accessible_name(&mut self, id: WidgetId, name: impl Into<String>) -> GuiResult<()>;

    /// Sets the extended accessibility help/tooltip description for a widget.
    pub fn set_accessible_description(&mut self, id: WidgetId, description: impl Into<String>) -> GuiResult<()>;

    /// Returns the active accessibility specification for a widget.
    pub fn accessibility(&self, id: WidgetId) -> GuiResult<&AccessibilitySpec>;
}
```

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `COCOA-AX-001` | Role Mapping Taxonomy | Verify all 21 `AccessibleRole` variants map to valid `NSAccessibilityRole` constants. |
| `COCOA-AX-002` | Button Accessible Name Application | Set accessible name on Button; verify `[view accessibilityLabel]` equals the configured string. |
| `COCOA-AX-003` | Button Visible Text Fallback | Create Button with text "Cancel" and no explicit accessible name; verify label defaults to "Cancel". |
| `COCOA-AX-004` | Accessible Description Binding | Set accessible description on TextInput; verify `[view accessibilityHelp]` matches string. |
| `COCOA-AX-005` | Layout Container Element Exclusion | Create Container with no accessible name; verify `[view isAccessibilityElement]` returns `NO`. |
| `COCOA-AX-006` | Explicitly Labeled Container Inclusion | Set accessible name on Container; verify `[view isAccessibilityElement]` flips to `YES`. |
| `COCOA-AX-007` | Checkbox Role and Value Reporting | Verify Checkbox reports `NSAccessibilityCheckBoxRole` and value reflects toggle state (0 or 1). |
| `COCOA-AX-008` | RadioButton Group Accessibility | Verify RadioButton reports `NSAccessibilityRadioButtonRole` and value reflects selection. |
| `COCOA-AX-009` | Slider Range Value Reporting | Set slider value to 75.0; verify `[view accessibilityValue]` reports `@(75.0)`. |
| `COCOA-AX-010` | Disabled State Reflection | Disable control via `set_enabled(false)`; verify `[view isAccessibilityEnabled]` returns `NO`. |
| `COCOA-AX-011` | Custom CanvasView NSAccessibility Implementation | Verify `NativeGuiCanvasView` responds to `accessibilityLabel` and `accessibilityRole`. |
| `COCOA-AX-012` | Table View Row Accessibility Delegation | Verify `NSTableView` rows report `NSAccessibilityRowRole` and expose cell children. |
| `COCOA-AX-013` | Outline View Tree Item Role Delegation | Verify `NSOutlineView` nodes report `NSAccessibilityOutlineRole` with disclosure state. |
| `COCOA-AX-014` | Dynamic Accessibility Updates | Call `set_accessible_name` on an already displayed widget; verify new string takes effect immediately. |
| `COCOA-AX-015` | Read-Back Verification Integrity | Verify all read-back queries in the macOS smoke harness execute cleanly without memory leaks. |
