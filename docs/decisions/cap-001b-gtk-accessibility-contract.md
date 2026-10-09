# Decision Contract: CAP-001b GTK Accessible Name/Description Application and AT-SPI Evidence

- **ID:** B-205 / CAP-001b
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L1 cap-001b-gtk-accessibility
- **Scope:** `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-core/src/access.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `docs/quality/testing-matrix.md`

---

## 1. Context and Problem Statement

Desktop accessibility (A11Y) is a first-class requirement for `native-gui` applications. Assistive technologies (screen readers like Orca on Linux, NVDA/JAWS on Windows, VoiceOver on macOS; braille displays; switch access devices) rely on the operating system's native accessibility infrastructure to inspect, navigate, and interact with graphical user interfaces.

Under Linux / GNOME / FreeDesktop environments, the standard accessibility architecture is **AT-SPI2** (Assistive Technology Service Provider Interface), mediated over the system D-Bus. In GTK4, accessibility is implemented via the `GtkAccessible` interface, which is natively implemented by every `GtkWidget`.

The core accessibility model in `crates/native-gui-core/src/access.rs` (delivered under `B-204` / CAP-001a) establishes the backend-agnostic abstractions:
- `AccessibleRole`: Portable semantic roles (e.g. `Button`, `Checkbox`, `StaticText`, `Entry`, `Slider`, `Container`, `Window`, `Canvas`).
- `AccessibilitySpec`: Retained metadata containing `name: Option<String>`, `description: Option<String>`, and `role: AccessibleRole`.
- Live mutators: `Ui::set_accessible_name(widget_id, name)` and `Ui::set_accessible_description(widget_id, desc)`.

### Problem Statement

While Win32 MSAA/UIA (`B-206`) and Cocoa NSAccessibility (`B-207`) have dedicated architectural contracts and evidence:
1. **GTK4 Property Binding**: GTK4 does not expose legacy GTK3 `AtkObject` APIs. Instead, applications must update `GtkAccessible` properties using `gtk_accessible_update_property`.
2. **Dynamic Live Synchronization**: When `Ui::set_accessible_name` or `Ui::set_accessible_description` is called at runtime, the underlying `GtkAccessible` must update immediately and notify the AT-SPI2 registry over D-Bus without requiring widget recreation.
3. **Role Projection**: Mapping portable `AccessibleRole` variants to `gtk::AccessibleRole` must be bijective where direct equivalents exist, with documented normative fallbacks for custom surfaces like `Canvas`.
4. **Headless Verification**: The Linux CI matrix operates headless under Xvfb. A verification protocol must validate AT-SPI property emission via an isolated session D-Bus daemon (`at-spi-bus-launcher`) and headless Mock oracle assertions.

---

## 2. GTK4 Accessible Property Application

Every widget managed by `LinuxGtkBackend` in `crates/native-gui-gtk/src/lib.rs` implements `gtk::Accessible`. To bind accessible metadata:

### Property Mapping
- Accessible Name maps to `gtk::AccessibleProperty::Label`.
- Accessible Description maps to `gtk::AccessibleProperty::Description`.

```rust
// Signature in LinuxGtkBackend
fn set_accessible_name(&mut self, widget_id: WidgetId, name: Option<&str>) -> GuiResult<()> {
    let widget = self.get_widget(widget_id)?;
    if let Some(label) = name {
        widget.update_property(&[gtk::accessible::Property::Label(label)]);
    } else {
        widget.reset_property(gtk::accessible::Property::Label(""));
    }
    Ok(())
}

fn set_accessible_description(&mut self, widget_id: WidgetId, desc: Option<&str>) -> GuiResult<()> {
    let widget = self.get_widget(widget_id)?;
    if let Some(description) = desc {
        widget.update_property(&[gtk::accessible::Property::Description(description)]);
    } else {
        widget.reset_property(gtk::accessible::Property::Description(""));
    }
    Ok(())
}
```

### Invariants
1. **Immediate Property Application**: Calling `set_accessible_name` applies synchronously via `gtk_accessible_update_property`.
2. **Empty String vs None**: `None` resets the property to the toolkit default; an empty string (`Some("")`) explicitly clears the accessible label.
3. **Creation Seeding**: During `Ui::create_with_spec`, if `spec.accessibility` contains a name or description, properties are applied immediately prior to widget mapping/realization.

---

## 3. Role Projection Table

The portable `AccessibleRole` enum maps to `gtk::AccessibleRole` as follows:

| Portable `AccessibleRole` | GTK4 `gtk::AccessibleRole` | Notes |
|:---|:---|:---|
| `Button` | `Button` | Native push buttons |
| `Checkbox` | `Checkbox` | Check buttons |
| `RadioButton` | `RadioButton` | Radio button groups |
| `StaticText` | `Static` | Labels, headers |
| `Entry` | `TextBox` | Single-line text input |
| `TextArea` | `TextBox` | Multi-line text area |
| `Slider` | `Slider` | Range input |
| `SpinBox` | `SpinButton` | Numeric steppers |
| `ProgressBar` | `ProgressBar` | Progress indicators |
| `ComboBox` | `ComboBox` | Dropdown selectors |
| `Tabs` | `TabList` | Tab containers |
| `Image` | `Img` | Image displays |
| `ListView` | `List` | Collection lists |
| `TreeView` | `Tree` | Hierarchical outline |
| `DataGrid` | `Grid` | Tabular data grid |
| `SplitPane` | `Group` | Split container |
| `Window` | `Window` | Top-level application window |
| `Container` | `Group` | Layout container |
| `Canvas` | `Widget` | Custom drawing surface |

For custom drawn content within `Canvas`, AT-SPI2 exposes a virtual accessible child tree using semantic boundaries established by `DRAW-011` (`B-129`).

---

## 4. AT-SPI2 D-Bus Architecture

Under Linux desktop sessions:
1. Applications communicate with `org.a11y.Bus` over session D-Bus.
2. The AT-SPI bridge registers the application root under `/org/a11y/atspi/accessible/root`.
3. Each `GtkWidget` receives an object path `/org/a11y/atspi/accessible/<window_id>/<widget_id>`.
4. Live property updates emit the D-Bus signal `org.a11y.atspi.Event.Object:PropertyChange:accessible-name` and `accessible-description`.

---

## 5. Headless Mock Reference Oracle

In unit and functional tests (`MockBackend`), accessible metadata is maintained in memory without toolkit FFI:
```rust
pub struct MockAccessibilityState {
    pub name: Option<String>,
    pub description: Option<String>,
    pub role: AccessibleRole,
}
```
- `Ui::set_accessible_name` updates `MockBackend.accessibility_records` and validates kind compatibility.
- Attempting to set accessibility metadata on a non-existent `WidgetId` returns `GuiError::WidgetNotFound`.
- Tests assert:
  1. Setting name or description retains exact strings.
  2. Clearing with `None` removes the entry.
  3. Re-querying via `Ui::accessibility(widget_id)` reflects mutations immediately.

---

## 6. Headless Linux / Xvfb Test Harness

CI test execution for GTK accessibility uses:
1. `xvfb-run -a cargo test --features gtk-backend`
2. `at-spi-bus-launcher --launch-immediately` inside the headless container session.
3. Introspection via `at-spi2-core` test client checking:
   - D-Bus object registration for `gui_access` widgets.
   - Property verification matching `AccessibilitySpec`.
   - Signal emission verification when mutating accessible names dynamically.

---

## 7. Error Handling and Containment

1. **Unsupported Capabilities**: If accessibility is queried on a backend that does not support it, `GuiError::UnsupportedCapability("accessibility")` is returned.
2. **Missing Widgets**: Modifying an invalid `WidgetId` returns `GuiError::WidgetNotFound(id)`.
3. **String Encoding**: All strings passed to GTK are verified UTF-8; null bytes within strings are rejected before passing to C FFI.
4. **No-Panic Guarantee**: Accessibility update failures log warnings and return `GuiResult::Err` rather than aborting or unwinding across the GTK main loop.

---

## 8. Conformance Test Suite (CAP-GTKAX-001..015)

1. **CAP-GTKAX-001**: `set_accessible_name` applies `AccessibleProperty::Label` to Button.
2. **CAP-GTKAX-002**: `set_accessible_description` applies `AccessibleProperty::Description`.
3. **CAP-GTKAX-003**: Live mutation of accessible name emits D-Bus property change notification.
4. **CAP-GTKAX-004**: Resetting name with `None` clears the accessible label.
5. **CAP-GTKAX-005**: StaticText maps to GTK `Static` accessible role.
6. **CAP-GTKAX-006**: Canvas surfaces report role `Widget` with accessible label.
7. **CAP-GTKAX-007**: DataGrid maps to GTK `Grid` role with row/column child elements.
8. **CAP-GTKAX-008**: Accessibility metadata round-trips identically on `MockBackend`.
9. **CAP-GTKAX-009**: Creation-time `AccessibilitySpec` initializes properties before show.
10. **CAP-GTKAX-010**: Setting accessibility on invalid `WidgetId` returns `WidgetNotFound`.
11. **CAP-GTKAX-011**: Disabled widgets set `AccessibleState::Disabled` in GTK.
12. **CAP-GTKAX-012**: Hidden widgets set `AccessibleState::Hidden` in GTK.
13. **CAP-GTKAX-013**: Strings containing internal quotes or symbols serialize safely to D-Bus.
14. **CAP-GTKAX-014**: Headless Xvfb execution successfully launches without D-Bus crash.
15. **CAP-GTKAX-015**: Rapid sequential accessibility updates do not cause race conditions or memory leaks.
