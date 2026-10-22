# Chapter 37 — Accessibility

![Chapter 37 Illustration](../media/ch37-1792464368952-5ef78a56.jpg)

> **The Chorus of Voices**  
> *Standing upon the stone flagstones of a ruined classical amphitheater at sunset, a traveler in a green cloak cups her ear to catch the melodic strains of a ghostly choir. Translucent hooded spirits sing with open oval mouths, their musical notes floating upward into the twilight. Deprived of clear vision in the fading dusk, she navigates the space guided entirely by the clear voices of the choir.*
>
> **The Engineering Reality**  
> Accessibility is not an optional afterthought; it is fundamental to the native contract. When assistive technologies (screen readers, voice control) inspect an application, they rely on semantic trees rather than raw pixels. Chapter 37 explores Native GUI's accessibility architecture: mapping widgets to Microsoft UI Automation on Windows, NSAccessibility on macOS, and AT-SPI on Linux.

Every desktop application interacts with a diverse population of users, including individuals who navigate using screen readers, braille displays, voice control, or high-contrast screen magnifiers. A graphical library that renders controls must expose semantic information to the operating system's assistive technology (AT) subsystem: what a control is (its role), what it is called (its accessible name), what it is currently doing (its state), and what actions can be performed on it. *Native GUI* provides a unified accessibility model (CAP-001) that bridges the shared widget tree into platform-native accessibility APIs: UI Automation and MSAA on Windows, AT-SPI2 on Linux, and `NSAccessibility` on macOS. This chapter explains how the accessibility contract works, what the library handles automatically, what you must provide as an application author, and where the boundaries of native virtualization lie.

**In this chapter:**
- **The accessibility contract.** Understanding `AccessibilitySpec`, `AccessibleRole`, `AccessibleAction`, and `AccessibilityState`.
- **Automatic platform semantics.** How native controls inherit system accessibility for free versus where explicit annotations are required.
- **Developer responsibilities.** Labeling icon-only buttons, providing descriptive hints, maintaining logical tab traversal, and announcing dynamic state changes.
- **Backend bridge architectures.** Tracing accessibility queries across Windows (UIA/MSAA), Linux (GTK4/AT-SPI2), macOS (`NSAccessibility`), and the Mock test oracle.
- **The virtualization challenge.** Why high-volume virtualized grids and tree views present a known architectural tension (B-507) for assistive technology.
- **The accessibility gap matrix.** An explicit accounting of current capabilities and limitations across all supported platforms.

---

## 1. The Accessibility Architecture: Roles, Names, and States

In web development, accessibility is frequently added via WAI-ARIA attributes on HTML tags. In native desktop development, each operating system exposes its own accessibility COM interfaces, DBus buses, or Objective-C protocols. To bridge these disparate subsystems without burdening application code with platform FFI, *Native GUI* defines a backend-agnostic semantic layer in `crates/native-gui-core/src/access.rs`:

```mermaid
flowchart LR
    Widget[WidgetSpec] --> Spec[AccessibilitySpec<br>name, description, role]
    Widget --> State[AccessibilityState<br>enabled, checked, selected]
    Spec & State --> Seam[Backend Trait Seam]
    Seam --> Win32[Win32: UIA / MSAA WM_GETOBJECT]
    Seam --> GTK[GTK4: GtkAccessible / AT-SPI2]
    Seam --> Cocoa[macOS: NSAccessibility Protocol]
    Seam --> Mock[Mock: Semantic Oracle Assertions]
```
*Figure 37.1: The accessibility pipeline from shared metadata to platform assistive technology.*

The core of the model consists of four structures:

1. **`AccessibleRole`**: An exhaustive enumeration defining the semantic purpose of a widget (such as `Button`, `CheckBox`, `Slider`, `Table`, `Dialog`, or `Text`).
2. **`AccessibilitySpec`**: Metadata attached directly to `WidgetSpec` containing an optional explicit name, an optional description, and the derived role.
3. **`AccessibleAction`**: The set of actions an assistive tool can execute against the control (`Press`, `Toggle`, `Increment`, `Decrement`, `Expand`, `Collapse`, `Select`, `Open`).
4. **`AccessibilityState`**: A dynamic projection computed from the live widget at query time, reflecting whether the control is enabled, checked, or selected.

### Role Derivation

Every `WidgetKind` in the library is exhaustively mapped to a portable `AccessibleRole`:

```rust
// From crates/native-gui-core/src/access.rs
let role = AccessibleRole::for_kind(spec.kind);
assert_eq!(AccessibleRole::for_kind(WidgetKind::Button), AccessibleRole::Button);
assert_eq!(AccessibleRole::for_kind(WidgetKind::DataGrid), AccessibleRole::Table);
assert_eq!(AccessibleRole::for_kind(WidgetKind::Tabs), AccessibleRole::TabList);
```

Because the mapping is exhaustive, introducing a new widget kind without an accessible role fails compilation.

---

## 2. What the Library Provides Automatically

When using native operating system controls, you inherit significant accessibility infrastructure without writing any custom code:

1. **Native OS control identities.** When *Native GUI* creates a Win32 `BUTTON` or a `GtkButton`, Windows and GTK automatically register the control with their respective accessibility daemons. Screen readers (such as Windows Narrator, NVDA, JAWS, or Linux Orca) recognize standard buttons, checkboxes, and text boxes immediately.
2. **Text-derived accessible names.** If a widget has visible text (such as a labeled `Button`, `Label`, `RadioButton`, or `Checkbox`), the library uses that text as the default accessible name. If you label a button `"Submit Order"`, a screen reader announces:
   > *"Submit Order, button"*
3. **State reflection.** When you toggle a checkbox via `ui.set_checked(id, true)` or disable a control via `ui.set_enabled(id, false)`, the native control updates its own native state flags (`STATE_SYSTEM_CHECKED` / `UIA_ToggleToggleStateOn`, `STATE_SYSTEM_UNAVAILABLE`). The screen reader detects this change and announces:
   > *"Accept terms, checkbox, checked"*
4. **Tab order navigation.** By default, focusable controls participate in logical tab navigation. Screen readers follow the keyboard focus, reading controls in the visual reading order configured in layout.
5. **Dynamic change notifications (B-690).** When `Ui::set_text`, `Ui::set_value` or `Ui::set_focus` succeeds, `Ui` forwards an `AccessibleNotification` (`TextChanged`, `ValueChanged`, `FocusChanged`) to `Backend::post_accessible_notification`. Shown alert and confirm dialogs are posted as `Announcement(String)`. GTK synchronizes the current text/value properties and sends medium-priority announcements through `GtkAccessible`; native focus transitions produce AT-SPI focus-state events.

> **Honesty.** `post_accessible_notification` is deliberately best-effort. The trait default returns `Ok(())`, because many native controls already announce programmatic changes themselves, and delivery is not a portable capability result. Mock records every request so tests can assert on it. Cocoa posts the matching AppKit `NSAccessibility…Notification` (verified in `crates/native-gui/tests/cocoa_contracts.rs`). GTK4 updates and announcements were observed through a PyAT-SPI listener under Xvfb, including accessible text/value queries and focus/announcement events; this does not verify Orca speech or phrasing. Win32 implements dynamic notifications via MSAA `NotifyWinEvent` and UI Automation bridges (`UiaRaiseAutomationEvent`, `UiaRaiseAutomationPropertyChangedEvent`, `UiaRaiseNotificationEvent`), verified in `crates/native-gui-win32/src/lib.rs` (B-721; this verifies the event/UIA hooks, not NVDA or Narrator spoken output). GTK announcements require GTK 4.14 or newer.

---

## 3. Developer Responsibilities

While standard controls provide default semantics, complex interfaces frequently break accessibility if the developer does not provide explicit annotations.

### The Icon-Only Button Trap

With the introduction of the native art provider (ARTPROV-UI-005), buttons can render stock-art icons (`IconRole::File`, `IconRole::Delete`, `IconRole::Save`). If you create a button with an icon and omit a text caption, the button has no visible text for the operating system to announce:

```rust
// Problematic: An icon button with no text or accessible name
let delete_btn = ui.create_widget(WidgetSpec::new(WidgetId(10), WidgetKind::Button))?;
ui.set_icon(delete_btn, Some(IconRole::Delete))?;
// Screen reader announces: "Button" or "Unlabeled graphic"
```

To make icon-only tools accessible, you must supply an explicit accessible name:

```rust
// Accessible: Explicit name and description provided
ui.set_accessible_name(delete_btn, "Delete selected file")?;
ui.set_accessible_description(delete_btn, "Permanently removes the highlighted item from disk")?;
// Screen reader announces: "Delete selected file, button. Permanently removes the highlighted item from disk"
```

Tools inside a `Toolbar` are not widgets, so `set_accessible_name` cannot reach them:
an icon-only command names itself on the tool spec, and the shared model resolves the
announcement. `ToolSpec::accessible_name()` prefers an explicit
`ToolSpec::accessible_label`, falls back to the visible label, and finally to a stable
`tool <id>` string, so the tool is never empty-named even on a lane that does not map
the override yet (B-412). Follow-on B-1009 implemented Cocoa tool accessible names on
native `NSToolbarItem` via `setAccessibilityLabel:`, verified by
`crates/native-gui-cocoa/examples/toolbar_accessibility_smoke.rs`; Win32 and GTK4
toolbar-button name mapping residuals are tracked under B-1034:

```rust
// Accessible: the icon-only tool carries its own name in the shared model
let items = vec![ToolbarItem::Tool(
    ToolSpec::new(ToolId(1), "")
        .with_icon(IconRole::Delete)
        .with_accessible_label("Delete selected file"),
)];
ui.set_toolbar_items(toolbar, items)?;   // ToolUpdate::with_accessible_label patches it later
```

### Form Input Labeling

A `TextInput` or `TextArea` rarely carries its own label inside the edit box. Visual users rely on a `Label` placed adjacent to the input. For assistive technology, you should set the accessible name on the input control so that focusing the field announces its purpose:

```rust
let name_input = ui.create_widget(WidgetSpec::new(WidgetId(20), WidgetKind::TextInput))?;
ui.set_accessible_name(name_input, "Full Name")?;
```

### Keyboard Shortcuts and Tooltips

Tooltips configured via `ui.set_tooltip(id, "Ctrl+S")` are automatically mapped to description fields on platforms that support tooltip introspection, allowing keyboard-only users to discover accelerators without hovering a mouse pointer.

---

## 4. Backend Bridge Architectures

Each platform backend bridges *Native GUI* accessibility structures into its native subsystem:

| Platform | Assistive Subsystem | Bridge Mechanism | Primary Native APIs |
|---|---|---|---|
| **Windows** | UI Automation (UIA) & MSAA | `WM_GETOBJECT` message handler & UIA Provider | `UiaReturnRawElementProvider`, `IRawElementProviderSimple` |
| **Linux** | AT-SPI2 (Assistive Technology Service Provider Interface) | `GtkAccessible` interface implementation | `gtk_accessible_update_property`, `GtkAccessibleRole` |
| **macOS** | NSAccessibility | `NSAccessibility` informal protocol & elements | `setAccessibilityLabel:`, `setAccessibilityRole:` |
| **Mock** | Headless Testing Harness | In-memory `AccessibilitySpec` store | `widget.accessibility.name.as_deref()` |

### Windows: The UIA Provider Pattern

On Windows, accessibility queries arrive asynchronously via the `WM_GETOBJECT` window message. When a screen reader (such as Narrator or NVDA) queries a window, the Win32 backend intercepts `WM_GETOBJECT`. For standard Win32 controls, the default window procedure (`DefWindowProcW`) provides baseline MSAA support. For custom controls or overridden names, the backend returns an implementation of `IRawElementProviderSimple`:

- `GetPropertyValue(UIA_NamePropertyId)` returns the custom accessible name as a `BSTR`.
- `GetPropertyValue(UIA_HelpTextPropertyId)` returns the description.
- `GetPropertyValue(UIA_ControlTypePropertyId)` returns the UIA control type (`UIA_ButtonControlTypeId`, `UIA_TableControlTypeId`).
- `GetPatternProvider(UIA_InvokePatternId)` exposes programmatic invocation for button clicks.

### Linux: GTK4 and AT-SPI2

In GTK4, the legacy ATK (Accessibility Toolkit) was retired in favor of native `GtkAccessible` interfaces built directly into `GtkWidget`. Every GTK4 control directly implements `GtkAccessible`. When *Native GUI* updates an accessible name:

```rust
// Conceptual bridge in crates/native-gui-gtk/src/lib.rs
gtk_widget.update_property(&[
    gtk::accessible::Property::Label(&spec.accessibility.name.unwrap_or_default()),
    gtk::accessible::Property::Description(&spec.accessibility.description.unwrap_or_default()),
]);
```

The GTK4 display server automatically synchronizes these properties over the system DBus to the user's `at-spi2-registryd` daemon, where Orca reads them.

### macOS: NSAccessibility and Live Attribute Propagation

On macOS, AppKit controls inherit from `NSAccessibilityElement` or conform to the informal `NSAccessibility` protocol. Rather than relying on static stubs, the Cocoa backend (`crates/native-gui-cocoa/src/lib.rs`) implements direct, dynamic attribute propagation through `apply_accessible_metadata`:

- **Accessible names (`set_accessible_name`):** Dispatches `setAccessibilityLabel:` with an `NSString` containing the explicit name (or defaults to the widget's text caption). VoiceOver speaks this label when the user navigates to the control.
- **Accessible descriptions (`set_accessible_description`):** Dispatches `setAccessibilityHelp:` with an `NSString` containing explanatory hints or tooltips.
- **Semantic roles (`AccessibleRole`):** Mapped via `role_override_for_kind` to native AppKit role strings dispatched through `setAccessibilityRole:` (for instance, `AXButton`, `AXTextField`, `AXStaticText`, `AXImage`, `AXGroup`, `AXLink`, and `AXWindow`).
- **Titled controls:** Native controls with text captions (`NSButton`, `NSTextField`, `NSWindow`) automatically expose `accessibilityTitle` reflecting their live text.
- **Custom drawing surfaces (`WidgetKind::Canvas`):** In AppKit, custom `NSView` subclasses are not accessibility elements by default. Standard controls opt in automatically, but for `Canvas`, the backend explicitly invokes `[view setAccessibilityElement: YES]`. This single instruction ensures that canvas scenes bearing accessible names and descriptions are recognized by VoiceOver as `AXImage` elements rather than invisible background chrome.
- **Live dynamic mutation:** When an application calls `ui.set_accessible_name(id, ...)` or `ui.set_accessible_description(id, ...)`, the Cocoa backend immediately pushes the updated `NSString` to the underlying `NSView` on the main thread, updating the accessibility tree in real time without recreating the control.

#### Live Contract Verification (crates/native-gui/tests/cocoa_contracts.rs)

The project tests this bridge directly against the macOS display server using bare-metal AppKit contract assertions (`accessibility_attribute_propagation_contract` in `crates/native-gui/tests/cocoa_contracts.rs`, B-663). Rather than mocking the operating system, the test creates live native controls, attaches them to an `NSWindow`, and inspects the live `NSView` hierarchy via the Objective-C runtime:

```rust
// In crates/native-gui/tests/cocoa_contracts.rs (B-663)
unsafe fn read_accessibility_snapshot(view: *mut objc2::runtime::AnyObject) -> LiveAccessibilitySnapshot {
    let label = nsstring_to_string(msg_send![view, accessibilityLabel]);
    let title = if msg_send![view, respondsToSelector: sel!(accessibilityTitle)] {
        nsstring_to_string(msg_send![view, accessibilityTitle])
    } else {
        String::new()
    };
    let help = nsstring_to_string(msg_send![view, accessibilityHelp]);
    let role = query_effective_role(view);
    let is_element: bool = if msg_send![view, respondsToSelector: sel!(isAccessibilityElement)] {
        msg_send![view, isAccessibilityElement]
    } else {
        false
    };

    LiveAccessibilitySnapshot { label, title, help, role, is_element }
}
```

The test exercises both declarative initialization (`create_with`) and runtime imperative mutation (`ui.set_accessible_name`, `ui.set_accessible_description`), asserting exact attribute propagation across every major widget kind:

```rust
// Verified live AppKit contract assertions in crates/native-gui/tests/cocoa_contracts.rs
let btn_snap = read_accessibility_snapshot(btn_view);
assert_eq!(btn_snap.label, "Submit Document");
assert_eq!(btn_snap.title, "Submit Form");
assert_eq!(btn_snap.help, "Uploads and saves the current form data");
assert_eq!(btn_snap.role, "AXButton");

let input_snap = read_accessibility_snapshot(input_view);
assert_eq!(input_snap.label, "User Name");
assert_eq!(input_snap.help, "Enter your full legal name");
assert_eq!(input_snap.role, "AXTextField");

let canvas_snap = read_accessibility_snapshot(canvas_view);
assert_eq!(canvas_snap.label, "Live Telemetry");
assert_eq!(canvas_snap.help, "Real-time rendering of memory and CPU graphs");
assert_eq!(canvas_snap.role, "AXImage");
assert!(canvas_snap.is_element, "Canvas must explicitly opt in to isAccessibilityElement");

// Dynamic mutation assertion
ui.set_accessible_name(btn, "Dismiss Modal")?;
ui.set_accessible_description(btn, "Dismisses the active modal sheet")?;
let updated = read_accessibility_snapshot(btn_view);
assert_eq!(updated.label, "Dismiss Modal");
assert_eq!(updated.help, "Dismisses the active modal sheet");
```

This live contract test provides compile-time and runtime proof that metadata assigned in Rust propagates uncorrupted to macOS assistive technologies.

---

## 5. The Virtualized Control Boundary (B-507)

The most demanding challenge in desktop accessibility involves **virtualized data controls** (`DataGrid`, `ListView`, and `TreeView`).

In a non-virtualized list of 20 items, 20 native child controls exist in the operating system's window tree. Assistive tools can walk the parent-child hierarchy, count total items, and announce:
> *"List item 3 of 20"*

However, as discussed in Chapter 13, production desktop applications routinely handle datasets with 100,000 or 1,000,000 rows. Instantiating a native control for every row would consume hundreds of megabytes of memory and freeze the UI thread. The *Native GUI* `DataGrid` therefore uses **virtualization**: it instantiates only the ~30 cells visible inside the active viewport, rebinding them to different row indices during scroll operations.

```mermaid
flowchart TD
    subgraph Model["Application Model (100,000 Rows)"]
        R1["Row 0 .. 99,999 in Memory"]
    end
    subgraph Viewport["Physical UI Viewport (30 Visible Cells)"]
        V1["Cell 0 (Row 142)"]
        V2["Cell 1 (Row 143)"]
        V3["Cell 29 (Row 171)"]
    end
    subgraph AT["Screen Reader Perception"]
        S1["Visible Viewport Realized: 30 rows"]
        S2["Offscreen Un-realized: 99,970 rows ?"]
    end
    Model -->|Virtual Scroll Window| Viewport
    Viewport --> AT
```
*Figure 37.2: The virtualization impedance mismatch: assistive technology expects the full semantic collection, while the graphics engine instantiates only the visible viewport.*

This virtualization creates an architectural tension (highlighted in an early accessibility review and tracked under backlog item B-507):

1. **Viewport truncation:** If assistive technology inspects the native control tree, it sees only the 30 active rows. A blind user pressing "Down Arrow" past the bottom of the visible screen may hear nothing if offscreen rows do not yet exist as accessibility nodes.
2. **Collection interfaces:** To solve this, platform accessibility APIs specify specialized virtualized collection interfaces:
   - On Windows: `IItemContainerProvider` and `IVirtualizedItemProvider`.
   - On Linux: `org.a11y.atspi.Collection`.
   - On macOS: `NSAccessibilityTable` row virtualization.

> **Honesty.** In the current release of *Native GUI*, `DataGrid` accessibility is bounded by the visible viewport. Navigating cells with the keyboard updates the active cell, but full offscreen table enumeration via `IVirtualizedItemProvider` / AT-SPI Collection is planned under B-507 and is not yet implemented. Applications requiring full programmatic table inspection for screen readers should provide search/filter controls or a paginated document export.

---

## 6. The Accessibility Gap Matrix

The following table documents the verified accessibility status across all supported *Native GUI* backends. Every cell records an explicit evidence tier (`L0`–`L3`) and a resolvable source file in the repository. The testing and visual ground truth across all platforms corresponds to `docs/screenshots/manifest.json` (SHA-256 `4e9c07095ef871aad3a12db6f07ccc573ece3c449737949d0e570110c3d0d450`).

| Capability | Mock Backend | Win32 Backend | GTK4 Backend | Cocoa Backend |
|---|---|---|---|---|
| **Role mapping (`AccessibleRole`)** | Complete (all 33 kinds)<br/>`L1`: `crates/native-gui-core/src/access.rs` | Supported (`WM_GETOBJECT` / UIA)<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | Supported (`GtkAccessibleRole`)<br/>`L3`: `crates/native-gui-gtk/src/lib.rs` | Supported (`NSAccessibilityRole`, B-663)<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |
| **Custom accessible names (`set_accessible_name`)** | Verified in memory<br/>`L1`: `crates/native-gui-core/src/ui.rs` | Supported (`WM_GETOBJECT`)<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | Supported (`GtkAccessible`, B-205)<br/>`L3`: `crates/native-gui-gtk/src/lib.rs` | Supported (`accessibilityLabel`, B-663)<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |
| **Custom descriptions (`set_accessible_description`)** | Verified in memory<br/>`L1`: `crates/native-gui-core/src/ui.rs` | Supported (HelpText / UIA)<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | Supported (Description, B-205)<br/>`L3`: `crates/native-gui-gtk/src/lib.rs` | Supported (`accessibilityHelp`, B-663)<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |
| **State projection (enabled, checked, selected)** | Verified via unit tests<br/>`L1`: `crates/native-gui-core/src/widgets.rs` | Native control state<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | Native control state<br/>`L3`: `crates/native-gui-gtk/src/lib.rs` | Native AppKit control state<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |
| **Tab order traversal** | Logical tree order<br/>`L1`: `crates/native-gui-core/src/focus.rs` | Supported (`WS_TABSTOP`)<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | Supported (`gtk_widget_set_focusable`)<br/>`L3`: `crates/native-gui-gtk/src/lib.rs` | Native AppKit key loop<br/>`L3`: `crates/native-gui-cocoa/src/lib.rs` |
| **Dynamic change notifications (`post_accessible_notification`, B-690)** | Recorded for assertions<br/>`L1`: `crates/native-gui-mock/src/lib.rs` | Supported (`NotifyWinEvent` / UIA, B-721)<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | AT-SPI property events observed (B-205)<br/>`L3`: `crates/native-gui/tests/gtk_contracts.rs` | AppKit notifications (B-663)<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |
| **Screen reader announcements** | Recorded events<br/>`L1`: `crates/native-gui-mock/src/lib.rs` | Supported via event bridges (B-721); spoken output unverified<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | AT-SPI announcement events observed; spoken output unverified<br/>`L3`: `crates/native-gui/tests/gtk_contracts.rs` | Supported via AppKit notifications (B-663); spoken output unverified<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |
| **Virtualized item provider (`DataGrid` B-507)** | Viewport-only<br/>`L1`: `crates/native-gui-core/src/widgets.rs` | Viewport-only (MSAA)<br/>`L3`: `crates/native-gui-win32/src/lib.rs` | Viewport-only (AT-SPI)<br/>`L3`: `crates/native-gui-gtk/src/lib.rs` | Viewport-only (`NSAccessibilityTable`)<br/>`L3`: `crates/native-gui-cocoa/src/lib.rs` |
| **Per-tool toolbar accessible names (`ToolSpec::accessible_label`)** | Resolved in model (B-412)<br/>`L1`: `crates/native-gui-core/src/toolbar.rs` | Not yet mapped to buttons (B-1034)<br/>`L0`: `crates/native-gui-win32/src/lib.rs` | Not yet mapped to buttons (B-1034)<br/>`L0`: `crates/native-gui-gtk/src/lib.rs` | Supported on `NSToolbarItem` (B-1009)<br/>`L3`: `crates/native-gui-cocoa/examples/toolbar_accessibility_smoke.rs` |
| **Custom canvas scene accessibility** | Primitives tracked<br/>`L1`: `crates/native-gui-core/src/canvas.rs` | Subtrees unsupported; decision contract (B-129)<br/>`L0`: `docs/decisions/draw-011-canvas-accessibility-semantics.md` | Subtrees unsupported; decision contract (B-129)<br/>`L0`: `docs/decisions/draw-011-canvas-accessibility-semantics.md` | Monolithic `AXImage` element (B-663)<br/>`L3`: `crates/native-gui/tests/cocoa_contracts.rs` |

---

## 7. Verifying Accessibility in Headless CI

A major advantage of the *Native GUI* architecture is that accessibility metadata is not locked inside an OS display server; it exists directly on `WidgetSpec`. You can verify that your application has labeled all required controls using the headless `MockBackend` in standard unit tests:

<!-- sample: standalone crate=native-gui -->
```rust
#[cfg(test)]
mod tests {
    use native_gui::widgets::*;
    use native_gui::access::AccessibleRole;
    use native_gui::ui::Ui;
    use native_gui::backend::MockBackend;

    #[test]
    fn verify_all_buttons_have_accessible_names() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        // Build application UI...
        let btn = ui.create_widget(WidgetSpec::new(WidgetId(1), WidgetKind::Button)).unwrap();
        ui.set_accessible_name(btn, "Export Report").unwrap();

        // Audit the widget tree
        let spec = ui.widget(btn).expect("widget exists");
        assert_eq!(spec.accessibility.role, AccessibleRole::Button);
        assert!(
            spec.accessibility.name.is_some() || spec.text.is_some(),
            "Button {:?} lacks an accessible name or label text!",
            btn
        );
    }
}
```

This ensures that missing accessible labels are caught in automated CI pipelines without requiring manual screen-reader testing on every pull request.

---

## Summary

- **Accessibility is a core semantic contract.** *Native GUI* maps every `WidgetKind` to an `AccessibleRole` and projects dynamic states (`enabled`, `checked`, `selected`) at query time.
- **Native controls provide baseline semantics.** Operating systems automatically announce standard buttons, checkboxes, and text inputs that carry visible text.
- **Icon-only controls require explicit names.** When using art-provider icons without caption text, you must explicitly call `Ui::set_accessible_name` and `Ui::set_accessible_description` — except for `Toolbar` tools, which are not widgets and instead carry `ToolSpec::accessible_label`, resolved by `ToolSpec::accessible_name()`.
- **Backend bridges reflect OS idioms.** Windows bridges through UIA and `WM_GETOBJECT`, Linux bridges through GTK4 and AT-SPI2 with protocol-level dynamic property and announcement evidence (not verified Orca speech), and macOS bridges through `NSAccessibility` with verified live attribute propagation (`NSAccessibilityLabel`, `NSAccessibilityHelp`, `NSAccessibilityTitle`, `NSAccessibilityRole`).
- **Virtualized collections face viewport boundaries.** Offscreen rows in large `DataGrid` instances are not instantiated as physical native accessibility nodes, leaving assistive inspection bounded by the visible window until B-507 lands.
- **Mock tests provide automated accessibility auditing.** Because accessibility metadata lives in the shared model, you can assert that all interactive widgets have accessible names in headless CI tests.

---

## Try it

1. **Verify accessible name projection in the Mock backend.** Write a test using `MockBackend` that creates an icon-only button, attaches `IconRole::Save`, sets an accessible name `"Save Project"`, and asserts that `spec.accessibility.name == Some("Save Project".to_string())`.
2. **Inspect Win32 controls with Accessibility Insights.** On Windows, download the free *Accessibility Insights for Windows* tool. Launch `cargo run --example gui_text_editor --features windows-backend`. Hover over the Open and Save buttons to verify that the UIA Name and ControlType properties match their visual representations.
3. **Inspect GTK dynamic accessibility through AT-SPI.** Run `xvfb-run -a cargo test --no-default-features --features gtk-backend --test gtk_contracts` on Linux with GTK 4.14+. With a PyAT-SPI listener registered, inspect the text/value queries and focus/announcement events. This verifies the AT-SPI bridge, not Orca's spoken output.
4. **Verify live AppKit accessibility contracts on macOS.** On macOS, run `cargo test --test cocoa_contracts --features cocoa-backend`. Inspect `accessibility_attribute_propagation_contract` in `crates/native-gui/tests/cocoa_contracts.rs` to observe how `LiveAccessibilitySnapshot` queries live `accessibilityLabel`, `accessibilityHelp`, and `accessibilityRole` directly through the Objective-C runtime.

---

*Sources:* `crates/native-gui-core/src/access.rs`, `crates/native-gui-core/src/canvas.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/toolbar.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui/tests/gtk_contracts.rs`, `crates/native-gui/tests/cocoa_contracts.rs`, `crates/native-gui-cocoa/examples/toolbar_accessibility_smoke.rs`, `docs/decisions/draw-011-canvas-accessibility-semantics.md`, `docs/screenshots/manifest.json`, `Cargo.toml`, `docs/backlog.md` (`B-129`, `B-205`, `B-412`, `B-507`, `B-663`, `B-690`, `B-720`, `B-721`, `B-1009`, `B-1034`).

**Next:** [Part III — The Backends](../part-3-backends/00-part-intro.md) →

