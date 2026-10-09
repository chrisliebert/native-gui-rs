# INPUT-002 Decision: TextInput and TextArea Password and Read-Only Modes Contract

- **Backlog row:** B-268 (`INPUT-002`), Lane L3 (`design-input-modes`) of Wave 25 concurrent backlog dispatch (2026-10-01).
- **Status:** **Accepted Normative Design Contract** — Ready for implementation across Mock, Win32, GTK4, and Cocoa.
- **Date:** 2026-10-01
- **Author:** Antigravity (cli-dispatch L3 design-input-modes)
- **Sources consulted:**
  - `docs/audits/qt-sample-audit.md` (Line Edits: EchoMode, password masking, read-only vs disabled states).
  - `docs/audits/gtk-sample-audit.md` (GtkEntry visibility, input purpose, GtkEditable editable property).
  - `docs/audits/wxwidgets-sample-audit.md` (wxTextCtrl `TE_PASSWORD`, `TE_READONLY` audit findings).
  - `crates/native-gui-core/src/widgets.rs` (`WidgetKind::TextInput`, `WidgetKind::TextArea`, `WidgetSpec`, `WidgetProperty`).
  - `docs/reference/widget-reference.md` (Text input capabilities and setter patterns).

---

## 1. Executive Summary

This decision contract defines the normative data models, redaction invariants, accessibility contracts, and
cross-backend platform mappings for **Password Input (`EchoMode`) and Read-Only (`read_only`) Modes**
in `TextInput` and `TextArea` widgets (`INPUT-002`).

### Key Decisions

1. **`EchoMode` Enum & `read_only` Flag in `WidgetSpec`:** Adds public `EchoMode { Normal, Password }`
   and boolean `read_only` fields to `WidgetSpec`, accompanied by transactional setters `Ui::set_echo_mode`
   and `Ui::set_read_only`.
2. **Applicability Bounds:**
   - `TextInput` supports both `EchoMode` (`Normal`, `Password`) and `read_only` (`true`, `false`).
   - `TextArea` (multi-line) supports `read_only`. Multi-line password fields are a hazardous antipattern
     and are explicitly rejected with `GuiError::UnsupportedWidget("set_echo_mode")`.
3. **Rigorous Privacy & Log Redaction Invariant:**
   Whenever `echo_mode == EchoMode::Password`, the plaintext value of `text` must **never** appear in
   unfiltered `Debug` dumps, Mock event recording strings, or internal diagnostic logs.
4. **Semantic Distinction: Read-Only vs. Disabled:**
   A disabled widget (`enabled: false`) is excluded from the tab order, rejects focus, greys out text,
   and forbids selection or clipboard interaction. In contrast, a read-only widget (`read_only: true`)
   **remains focusable and in the tab order**, displays clear selectable text, and permits keyboard/pointer
   selection and clipboard copying (`Ctrl+C`), while strictly rejecting typing, cutting, and pasting.
5. **Accessibility Password Protection:**
   Screen readers and assistive technologies are signaled with dedicated OS password roles
   (`UIA_IsPasswordPropertyId`, `GtkAccessibleRole::PasswordEntry`, `NSAccessibilitySecureTextFieldRole`),
   preventing accidental vocalization of typed credentials.

---

## 2. Problem Statement & Design Motivation

Text inputs in desktop applications serve three distinct interaction modes:
- Standard data entry (plain-text).
- Sensitive credential entry (passwords, PINs, secret tokens).
- Content presentation that permits user copying without alteration (license text, system logs, generated keys).

Prior to this contract, developers were forced to either leave passwords in plain view or set `enabled: false`
on text boxes to prevent editing. Disabling a text box causes severe user friction:
- The user cannot select or copy text (e.g. copying a generated API key or reading a multi-page license).
- Screen readers announce the control as unavailable.
- Scrollbars inside multi-line text areas freeze, preventing the user from reading beyond the first screen.

Furthermore, naive password masking that only alters UI glyphs leaks plaintext into memory logs, event traces,
and clipboard buffers. This contract establishes formal, platform-native security boundaries.

---

## 3. Core Domain Model & Public API Contract

### 3.1 Data Structures in `crates/native-gui-core/src/widgets.rs`

```rust
/// Echo mode for single-line text inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum EchoMode {
    /// Text is displayed as normal readable characters.
    #[default]
    Normal,
    /// Text characters are masked with the platform's standard password glyph (e.g. ●).
    Password,
}

impl EchoMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Password => "password",
        }
    }
}
```

### 3.2 Metadata Extensions on `WidgetSpec`

```rust
impl WidgetSpec {
    /// Configures the echo mode for a TextInput widget.
    pub fn with_echo_mode(mut self, mode: EchoMode) -> Self {
        self.echo_mode = mode;
        self
    }

    /// Configures whether text in a TextInput or TextArea can be edited by the user.
    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}
```

### 3.3 Public API on `Ui<B>`

```rust
impl<B: Backend> Ui<B> {
    /// Sets the echo mode for a TextInput widget.
    ///
    /// Returns `Err(GuiError::UnsupportedWidget)` if invoked on any widget kind
    /// other than `WidgetKind::TextInput`.
    pub fn set_echo_mode(&mut self, widget_id: WidgetId, mode: EchoMode) -> GuiResult<()>;

    /// Queries the active echo mode of a widget.
    pub fn echo_mode(&self, widget_id: WidgetId) -> GuiResult<EchoMode>;

    /// Configures the read-only state for a TextInput or TextArea widget.
    ///
    /// When `read_only` is true, the user can select and copy text, but cannot modify it.
    /// Returns `Err(GuiError::UnsupportedWidget)` if invoked on unsupported widget kinds.
    pub fn set_read_only(&mut self, widget_id: WidgetId, read_only: bool) -> GuiResult<()>;

    /// Queries whether a widget is configured as read-only.
    pub fn is_read_only(&self, widget_id: WidgetId) -> GuiResult<bool>;
}
```

---

## 4. Privacy, Redaction, and Accessibility Invariants

### 4.1 Plaintext Redaction Invariant

Any internal formatting or debug rendering of `WidgetSpec` must inspect `self.echo_mode`:

```rust
impl std::fmt::Debug for WidgetSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let display_text = if self.echo_mode == EchoMode::Password {
            "[REDACTED]"
        } else {
            &self.text
        };
        f.debug_struct("WidgetSpec")
            .field("kind", &self.kind)
            .field("text", &display_text)
            .field("echo_mode", &self.echo_mode)
            .field("read_only", &self.read_only)
            .finish()
    }
}
```

### 4.2 Clipboard & Cut Invariant

- In `EchoMode::Password`, the **Cut** action (`Ctrl+X`) is disabled across all platforms.
- The **Copy** action (`Ctrl+C`) is disabled or suppressed by native platform controls in password mode.

### 4.3 Accessibility Mapping Table

| Platform | EchoMode::Password | read_only: true |
|---|---|---|
| **Win32 UIA** | `UIA_IsPasswordPropertyId = TRUE` | `UIA_ValueIsReadOnlyPropertyId = TRUE` |
| **Win32 MSAA**| `ROLE_SYSTEM_TEXT`, `STATE_SYSTEM_PROTECTED` | `ROLE_SYSTEM_TEXT`, `STATE_SYSTEM_READONLY` |
| **GTK4 AT-SPI**| `GtkAccessibleRole::PasswordEntry` | `gtk_accessible_update_property(..., READ_ONLY, true)` |
| **Cocoa** | `NSAccessibilitySecureTextFieldRole` | `NSAccessibilityValueDescription = "read only"` |

---

## 5. Native Substrate Mappings

### 5.1 Windows (Win32)

- **`EchoMode::Password` (`TextInput`):**
  - Sends `EM_SETPASSWORDCHAR` with Unicode bullet character `0x25CF` (`●`) or `0x2022`.
  - Toggles the window style bit `ES_PASSWORD` via `GetWindowLongPtrW` / `SetWindowLongPtrW(GWL_STYLE)`.
  - Sends `InvalidateRect(hwnd, NULL, TRUE)` to refresh displayed glyphs.
- **`read_only` (`TextInput` & `TextArea`):**
  - Sends `EM_SETREADONLY(hwnd, wParam = read_only as WPARAM)`.
  - The control automatically updates its `ES_READONLY` style bit.
  - Background color handling in `WM_CTLCOLOREDIT` routes through `GetSysColorBrush(COLOR_3DFACE)`
    or the theme's read-only surface brush.

### 5.2 Linux (GTK4)

- **`EchoMode::Password` (`TextInput`):**
  - Invokes `entry.set_visibility(false)` (causes GTK to draw bullets).
  - Invokes `entry.set_input_purpose(gtk::InputPurpose::Password)`.
- **`read_only`:**
  - On `gtk::Entry`: invokes `entry.set_editable(!read_only)`.
  - On `gtk::TextView`: invokes `text_view.set_editable(!read_only)`.
  - `set_can_focus(true)` is preserved so keyboard navigation and selection remain active.

### 5.3 macOS (Cocoa)

- **`EchoMode::Password` (`TextInput`):**
  - Maps to `NSSecureTextField`. When configured declaratively at creation, `NSSecureTextField` is
    instantiated. If dynamically toggled on an existing control, the view replaces its internal cell or
    swaps classes with state preservation.
- **`read_only`:**
  - Invokes `[textField setEditable:!read_only]`.
  - Invokes `[textField setSelectable:YES]` to ensure selection and copying remain functional.

### 5.4 Mock Backend

- Records `echo_mode` and `read_only` directly in `MockWidgetRecord`.
- Validates kind guards, returning typed `GuiError::UnsupportedWidget` on mismatches.
- Emulates the redaction invariant in headless test logs.

---

## 6. Interaction with Auto-Layout, Fonts, and IME

1. **Natural Sizing:** Changing `EchoMode` or `read_only` does not change the widget's intrinsic size
   or require Taffy re-layout.
2. **IME Invariant:** Under `EchoMode::Password`, platform IME (Input Method Editor) composition is
   placed into Latin-direct mode or suppressed to prevent IME composition windows from exposing passwords.

---

## 7. Error Taxonomy & Failure Matrix

| Condition | Method Invoked | Returned Result |
|---|---|---|
| Non-`TextInput` widget | `ui.set_echo_mode(id, EchoMode::Password)` | `Err(GuiError::UnsupportedWidget("set_echo_mode"))` |
| `TextArea` widget | `ui.set_echo_mode(id, EchoMode::Password)` | `Err(GuiError::UnsupportedWidget("set_echo_mode"))` |
| Non-text widget (e.g. `Button`) | `ui.set_read_only(id, true)` | `Err(GuiError::UnsupportedWidget("set_read_only"))` |
| Widget not found | `ui.set_read_only(id, true)` | `Err(GuiError::WidgetNotFound(id))` |

---

## 8. Conformance Test Suite (INPUT-001..015)

| ID | Title | Verification Condition |
|---|---|---|
| `INPUT-001` | TextInput Password Echo Default | `TextInput` spec defaults to `EchoMode::Normal`. |
| `INPUT-002` | TextInput ReadOnly Default | `TextInput` and `TextArea` spec default to `read_only: false`. |
| `INPUT-003` | Builder EchoMode Configuration | `TextInput::new().with_echo_mode(EchoMode::Password)` sets spec. |
| `INPUT-004` | Builder ReadOnly Configuration | `TextInput::new().with_read_only(true)` sets spec. |
| `INPUT-005` | Dynamic EchoMode Toggle | `ui.set_echo_mode` switches between `Password` and `Normal`. |
| `INPUT-006` | Dynamic ReadOnly Toggle | `ui.set_read_only` toggles editable state on active controls. |
| `INPUT-007` | TextArea Password Rejection | Calling `set_echo_mode` on a `TextArea` returns `Err(UnsupportedWidget)`. |
| `INPUT-008` | Non-Text Widget Rejection | Calling `set_read_only` on a `Button` returns `Err(UnsupportedWidget)`. |
| `INPUT-009` | TextArea ReadOnly Support | Calling `set_read_only` on a `TextArea` succeeds and updates spec. |
| `INPUT-010` | Redacted Debug Representation | Formatting `WidgetSpec` with password mode outputs `[REDACTED]`. |
| `INPUT-011` | ReadOnly Copying Invariant | In read-only mode, text selection and copying remain permitted. |
| `INPUT-012` | ReadOnly Mutation Rejection | Typing in read-only mode does not change the internal text buffer. |
| `INPUT-013` | Win32 Style Bits Reflection | Win32 backend asserts `ES_PASSWORD` and `ES_READONLY` styles. |
| `INPUT-014` | GTK Editable Synchronization | GTK backend updates `entry.set_editable(!read_only)`. |
| `INPUT-015` | Focus Traversal Invariant | Read-only widgets remain focusable and appear in tab order. |

---

## 9. Security & Memory Hygiene Guidelines

- Applications handling high-security credentials should overwrite in-memory strings (`zeroize`)
  when credentials are no longer required.
- The library ensures no internal string caches duplicate password strings beyond the native control buffer.

---

## 10. Adoption & Examples Roadmap

1. **Controls Lab (`gui_controls_lab`):** Add interactive password input with show/hide eye toggle,
   and a read-only multi-line license agreement text area.
2. **Preferences Window (`gui_preferences`):** Render read-only diagnostic paths and masked API token fields.
3. **Login Dialog Demonstration:** Standardized credential dialog pattern with username and password entry.
