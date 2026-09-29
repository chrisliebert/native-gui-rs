# Chapter 37 — Accessibility

Every desktop application interacts with a diverse population of users, including individuals who navigate using screen readers, braille displays, voice control, or high-contrast screen magnifiers. A graphical library that renders controls must expose semantic information to the operating system's assistive technology (AT) subsystem: what a control is (its role), what it is called (its accessible name), what it is currently doing (its state), and what actions can be performed on it. *native-gui-rs* provides a unified accessibility model (CAP-001) that bridges the shared widget tree into platform-native accessibility APIs: UI Automation and MSAA on Windows, AT-SPI2 on Linux, and `NSAccessibility` on macOS. This chapter explains how the accessibility contract works, what the library handles automatically, what you must provide as an application author, and where the boundaries of native virtualization lie.

**In this chapter:**
- **The accessibility contract.** Understanding `AccessibilitySpec`, `AccessibleRole`, `AccessibleAction`, and `AccessibilityState`.
- **Automatic platform semantics.** How native controls inherit system accessibility for free versus where explicit annotations are required.
- **Developer responsibilities.** Labeling icon-only buttons, providing descriptive hints, maintaining logical tab traversal, and announcing dynamic state changes.
- **Backend bridge architectures.** Tracing accessibility queries across Windows (UIA/MSAA), Linux (GTK4/AT-SPI2), macOS (`NSAccessibility`), and the Mock test oracle.
- **The virtualization challenge.** Why high-volume virtualized grids and tree views present a known architectural tension (B-507) for assistive technology.
- **The accessibility gap matrix.** An explicit accounting of current capabilities and limitations across all supported platforms.

---

## 1. The Accessibility Architecture: Roles, Names, and States

In web development, accessibility is frequently added via WAI-ARIA attributes on HTML tags. In native desktop development, each operating system exposes its own accessibility COM interfaces, DBus buses, or Objective-C protocols. To bridge these disparate subsystems without burdening application code with platform FFI, *native-gui-rs* defines a backend-agnostic semantic layer in `src/access.rs`:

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
// From src/access.rs
let role = AccessibleRole::for_kind(spec.kind);
assert_eq!(AccessibleRole::for_kind(WidgetKind::Button), AccessibleRole::Button);
assert_eq!(AccessibleRole::for_kind(WidgetKind::DataGrid), AccessibleRole::Table);
assert_eq!(AccessibleRole::for_kind(WidgetKind::Tabs), AccessibleRole::TabList);
```

Because the mapping is exhaustive, introducing a new widget kind without an accessible role fails compilation.

---

## 2. What the Library Provides Automatically

When using native operating system controls, you inherit significant accessibility infrastructure without writing any custom code:

1. **Native OS control identities.** When *native-gui-rs* creates a Win32 `BUTTON` or a `GtkButton`, Windows and GTK automatically register the control with their respective accessibility daemons. Screen readers (such as Windows Narrator, NVDA, JAWS, or Linux Orca) recognize standard buttons, checkboxes, and text boxes immediately.
2. **Text-derived accessible names.** If a widget has visible text (such as a labeled `Button`, `Label`, `RadioButton`, or `Checkbox`), the library uses that text as the default accessible name. If you label a button `"Submit Order"`, a screen reader announces:
   > *"Submit Order, button"*
3. **State reflection.** When you toggle a checkbox via `ui.set_checked(id, true)` or disable a control via `ui.set_enabled(id, false)`, the native control updates its own native state flags (`STATE_SYSTEM_CHECKED` / `UIA_ToggleToggleStateOn`, `STATE_SYSTEM_UNAVAILABLE`). The screen reader detects this change and announces:
   > *"Accept terms, checkbox, checked"*
4. **Tab order navigation.** By default, focusable controls participate in logical tab navigation. Screen readers follow the keyboard focus, reading controls in the visual reading order configured in layout.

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

Each platform backend bridges *native-gui-rs* accessibility structures into its native subsystem:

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

In GTK4, the legacy ATK (Accessibility Toolkit) was retired in favor of native `GtkAccessible` interfaces built directly into `GtkWidget`. Every GTK4 control directly implements `GtkAccessible`. When *native-gui-rs* updates an accessible name:

```rust
// Conceptual bridge in src/backend/linux_gtk.rs
gtk_widget.update_property(&[
    gtk::accessible::Property::Label(&spec.accessibility.name.unwrap_or_default()),
    gtk::accessible::Property::Description(&spec.accessibility.description.unwrap_or_default()),
]);
```

The GTK4 display server automatically synchronizes these properties over the system DBus to the user's `at-spi2-registryd` daemon, where Orca reads them.

### macOS: NSAccessibility

On macOS, AppKit controls inherit from `NSAccessibilityElement`. The Cocoa backend implements the `NSAccessibility` protocol:

```text
[view setAccessibilityLabel: @"Submit Order"];
[view setAccessibilityRole: NSAccessibilityButtonRole];
[view setAccessibilityHelp: @"Processes your payment"];
```

---

## 5. The Virtualized Control Boundary (B-507)

The most demanding challenge in desktop accessibility involves **virtualized data controls** (`DataGrid`, `ListView`, and `TreeView`).

In a non-virtualized list of 20 items, 20 native child controls exist in the operating system's window tree. Assistive tools can walk the parent-child hierarchy, count total items, and announce:
> *"List item 3 of 20"*

However, as discussed in Chapter 13, production desktop applications routinely handle datasets with 100,000 or 1,000,000 rows. Instantiating a native control for every row would consume hundreds of megabytes of memory and freeze the UI thread. The *native-gui-rs* `DataGrid` therefore uses **virtualization**: it instantiates only the ~30 cells visible inside the active viewport, rebinding them to different row indices during scroll operations.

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

This virtualization creates an architectural tension (highlighted in doctoral defense review findings and tracked under backlog item B-507):

1. **Viewport truncation:** If assistive technology inspects the native control tree, it sees only the 30 active rows. A blind user pressing "Down Arrow" past the bottom of the visible screen may hear nothing if offscreen rows do not yet exist as accessibility nodes.
2. **Collection interfaces:** To solve this, platform accessibility APIs specify specialized virtualized collection interfaces:
   - On Windows: `IItemContainerProvider` and `IVirtualizedItemProvider`.
   - On Linux: `org.a11y.atspi.Collection`.
   - On macOS: `NSAccessibilityTable` row virtualization.

> **Honesty.** In the current release of *native-gui-rs*, `DataGrid` accessibility is bounded by the visible viewport. Navigating cells with the keyboard updates the active cell, but full offscreen table enumeration via `IVirtualizedItemProvider` / AT-SPI Collection is planned under B-507 and is not yet implemented. Applications requiring full programmatic table inspection for screen readers should provide search/filter controls or a paginated document export.

---

## 6. The Accessibility Gap Matrix

The following table documents the verified accessibility status across all supported *native-gui-rs* backends:

| Capability | Mock Backend | Win32 Backend | GTK4 Backend | Cocoa Backend |
|---|---|---|---|---|
| **Role mapping (`AccessibleRole`)** | Complete (all 29 kinds) | Mapped via UIA / MSAA | Mapped via `GtkAccessibleRole` | In development |
| **Custom accessible names (`set_accessible_name`)** | Verified in memory | Supported (`WM_GETOBJECT`) | Supported (`GtkAccessible`) | In development |
| **Custom descriptions (`set_accessible_description`)** | Verified in memory | Supported (HelpText) | Supported (Description) | In development |
| **State projection (enabled, checked, selected)** | Verified via unit tests | Native control state | Native control state | In development |
| **Tab order traversal** | Logical tree order | Supported (`WS_TABSTOP`) | Supported (`gtk_widget_set_focusable`) | Native AppKit loop |
| **Screen reader announcements** | N/A (headless) | Verified (NVDA / Narrator) | Verified (Orca) | Pending macOS GA |
| **Virtualized item provider (`DataGrid` B-507)** | Viewport-only | Viewport-only | Viewport-only | Viewport-only |
| **Custom canvas scene accessibility** | Primitives tracked | Unsupported (B-129) | Unsupported (B-129) | Unsupported (B-129) |

---

## 7. Verifying Accessibility in Headless CI

A major advantage of the *native-gui-rs* architecture is that accessibility metadata is not locked inside an OS display server; it exists directly on `WidgetSpec`. You can verify that your application has labeled all required controls using the headless `MockBackend` in standard unit tests:

```rust
#[cfg(test)]
mod tests {
    use native_gui_rs::widgets::*;
    use native_gui_rs::access::AccessibleRole;
    use native_gui_rs::ui::Ui;
    use native_gui_rs::backend::MockBackend;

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

- **Accessibility is a core semantic contract.** *native-gui-rs* maps every `WidgetKind` to an `AccessibleRole` and projects dynamic states (`enabled`, `checked`, `selected`) at query time.
- **Native controls provide baseline semantics.** Operating systems automatically announce standard buttons, checkboxes, and text inputs that carry visible text.
- **Icon-only controls require explicit names.** When using art-provider icons without caption text, you must explicitly call `Ui::set_accessible_name` and `Ui::set_accessible_description`.
- **Backend bridges reflect OS idioms.** Windows bridges through UIA and `WM_GETOBJECT`, Linux bridges through GTK4 and AT-SPI2, and macOS bridges through `NSAccessibility`.
- **Virtualized collections face viewport boundaries.** Offscreen rows in large `DataGrid` instances are not instantiated as physical native accessibility nodes, leaving assistive inspection bounded by the visible window until B-507 lands.
- **Mock tests provide automated accessibility auditing.** Because accessibility metadata lives in the shared model, you can assert that all interactive widgets have accessible names in headless CI tests.

---

## Try it

1. **Verify accessible name projection in the Mock backend.** Write a test using `MockBackend` that creates an icon-only button, attaches `IconRole::Save`, sets an accessible name `"Save Project"`, and asserts that `spec.accessibility.name == Some("Save Project".to_string())`.
2. **Inspect Win32 controls with Accessibility Insights.** On Windows, download the free *Accessibility Insights for Windows* tool. Launch `cargo run --example gui_notepad --features windows-backend`. Hover over the Open and Save buttons to verify that the UIA Name and ControlType properties match their visual representations.
3. **Verify Orca screen reader output on Linux.** On a Linux desktop with Orca enabled (`Super+Alt+S`), run `cargo run --example gui_widget_button --features gtk-backend`. Press Tab to cycle focus and confirm Orca speaks the button label and state cleanly.

---

*Sources:* `src/access.rs`, `src/widgets.rs`, `src/ui.rs`, `src/backend/windows_win32.rs`, `src/backend/linux_gtk.rs`, `src/backend/macos_cocoa.rs`, `book/meta/defense-critical-review-2026-09-24.md`.
