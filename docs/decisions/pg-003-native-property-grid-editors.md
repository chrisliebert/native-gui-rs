# PG-003 Decision Contract: Native PropertyGrid Editors (P3)

- **Backlog row:** B-074 (PG-003), lane L7 (adv-propertygrid) of the 2026-09-28 wave.
- **Status:** **Design contract landed 2026-09-28 — implementation NOT started.** This document is the normative specification and acceptance contract that the P3 native editor implementation rows must satisfy.
- **Scope:** Capability group P3 ("Native editors") of the PropertyGrid advanced control family (`docs/roadmaps/advanced-controls-five-year-plan.md`), building upon the shared model in `crates/native-gui-core/src/properties.rs` (PG-001/PG-002, B-072/B-073) and the advanced control architecture (`docs/spikes/advanced-control-architecture-rfc.md`, ADV-002, B-358/B-359).
- **Sources read:** `docs/roadmaps/advanced-controls-five-year-plan.md` (Section 2, Bet 2, P1–P10 manifest), `crates/native-gui-core/src/properties.rs` (`PropertyValue`, `PropertyEditor`, `PropertyModel`, `PropertyEvent`, `ChangeToken`, `DenialReason`, `PendingChange`), `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/pickers.rs` (`ColorDialogData`, `FontDialogData`, `Rgba`), `docs/quality/advanced-controls-test-plan.md` (Section 7, cases PG-P3-001..012), `docs/spikes/advanced-control-architecture-rfc.md` (`PropertyGridBackend`, `DecisionToken`, `host_advanced_control`), `docs/roadmaps/widget-expansion-roadmap.md` (§11 PropertyGrid).

---

## 1. Problem Statement

A production PropertyGrid control is defined by how users inspect and edit values in place. Capability groups P1 (typed property model) and P2 (hierarchy and categories) shipped in B-072, establishing stable identifiers (`PropertyId`), portable values (`PropertyValue`), and hierarchical projections. Capability groups P4 (mutation/lookup) and P5 (validation/events) shipped in B-073, establishing the two-phase user change protocol (`request_change` → `commit_change` / `deny_change`) with default-deny `ChangeToken` semantics.

However, neither P1/P2 nor P4/P5 specifies or implements **native inline editors**:
- How editors are created, hosted, and activated for each of the nine portable `PropertyEditor` families;
- How keyboard focus transitions between the grid navigation layer (cells/rows) and active editing controls;
- How commits (blur, Enter) and cancellations (Escape) interact with the two-phase `request_change` validation protocol;
- How a rejected change rolls back the native editor state **without losing focus, without emitting false changed events, and without desynchronizing the model**;
- How assistive technologies access editor names, values, states, and validation errors;
- How the editor set achieves parity across Mock, Win32, GTK4, and Cocoa without resorting to a bespoke, custom-drawn widget set.

The core architectural mandate for Native GUI advanced controls is **platform-native composition**: PropertyGrid must compose genuine native platform controls (Win32 `EDIT`/`BUTTON`/`COMBOBOX`, GTK4 `GtkEntry`/`GtkCheckButton`/`GtkDropDown`, Cocoa `NSTextField`/`NSButton`/`NSPopUpButton`) inside its row presentation. It must never draw a faux canvas-based control set.

---

## 2. Source Audit: What Exists Today vs. Gaps Closed

### Existing Foundations in `src/`

| Symbol / Concept | Location | Status & Role in PG-003 |
|---|---|---|
| `PropertyId` | `crates/native-gui-core/src/properties.rs` | Stable 64-bit identifier for nodes; persists across edits, filtering, and reordering. |
| `PropertyValue` | `crates/native-gui-core/src/properties.rs` | Typed value variants: `Text`, `Bool`, `Int`, `Uint`, `Float`, `Enum`, `Flags`, `Color`, `Date`, `Path`, `Aggregate`. Enforces value-level invariants. |
| `PropertyEditor` | `crates/native-gui-core/src/properties.rs` | Enum of 9 editor families: `Text`, `Checkbox`, `Choice`, `Numeric`, `Slider`, `Color`, `Date`, `Path`, `Composite`. |
| `PropertyValue::is_compatible` | `crates/native-gui-core/src/properties.rs` | Pure compatibility matrix rejecting incompatible `(PropertyValue, PropertyEditor)` pairs at add/set time. |
| Two-phase change protocol | `crates/native-gui-core/src/properties.rs` | `request_change(id, proposed)` emits `PropertyEvent::Changing` with a one-shot `ChangeToken`. `commit_change(token)` applies the value and emits `Changed`. `deny_change(token, reason)` emits `ChangeDenied`. |
| Node UX state | `crates/native-gui-core/src/properties.rs` | `enabled`, `hidden`, `read_only`, `modified`, `validation: Option<String>`. |
| Standard native widgets | `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` | Tested native control implementations for `TextInput`, `Checkbox`, `ComboBox`, `Slider`, `SpinBox`, `DatePicker`. |
| Native modal pickers | `crates/native-gui-core/src/pickers.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` | `ColorDialogData` (`Rgba`), `FontDialogData`, and `FileChooserMode::PickFolder` / `OpenFile`. |
| Architecture RFC (ADV-002) | `docs/spikes/advanced-control-architecture-rfc.md` | Feature `property-grid`, `PropertyGridBackend: Backend`, `Ui::property_grid` facade, `host_advanced_control`. |

### Gaps Closed by this PG-003 Contract

1. **Editor Activation & Hosting Model:** Defines the state machine transitioning a property row between *idle display presentation* and *active inline editor control*.
2. **Commit / Cancel Semantics:** Formalizes trigger events (Enter, Tab, Loss of Focus / Blur, Escape) and their exact interaction with `request_change` and `commit_change`/`deny_change`.
3. **Focus-Preserving Rollback:** Specifies how native editors restore their previous visual state when a change is vetoed or timed out, retaining keyboard focus and displaying the field-level `validation` error adornment.
4. **Native Control Mapping:** Maps all 9 `PropertyEditor` families to concrete Win32, GTK4, Cocoa, and Mock controls, including compound picker buttons.
5. **Dialog-Backed Editors:** Defines how modal dialogs (color, font, directory/file) dock their invocation buttons into the property value cell and return results through the two-phase change pipeline.
6. **Accessibility (A11Y):** Specifies Accessible Name, Value, Role, and Error relations (`aria-describedby` / UIA `ItemStatus` / AT-SPI `described-by`) for each active editor.
7. **Test Cases PG-P3-001..012:** Provides exact behavioral oracles for the conformance suite.

---

## 3. Native Editor Catalog: The 9 Portable Families

Each `PropertyEditor` variant specifies an inline editing experience composed from platform-native controls.

```
+------------------------------------------------------------------------------------+
| Property Label (Col 0)       | Property Value & Inline Editor (Col 1)              |
+------------------------------------------------------------------------------------+
| 1. Text                      | [ Native Single-Line Text Entry                   ] |
| 2. Checkbox                  | [X] (Native Checkbox control / toggle indicator)    |
| 3. Choice (Enum / Flags)     | [ Selected Option Label               | v ] (Popup) |
| 4. Numeric (Int/Uint/Float)  | [ 142.50                          | ^ | v ] (Spin)  |
| 5. Slider                    | [===|======]  42                                    |
| 6. Color                     | [ #3A86FF ] [Sw] [ ... ] (Native ColorDialog)       |
| 7. Date                      | [ 2026-09-28                      | Cal ] (Picker)  |
| 8. Path (File / Directory)   | [ /etc/native-gui/config.toml  | ... ] (Browse)  |
| 9. Composite (Aggregate)     | (v) [12, 48, 1024, 768] (Collapsible Sub-Tree / [...])|
+------------------------------------------------------------------------------------+
```

### 3.1 Text Editor (`PropertyEditor::Text`)
- **Compatible Value:** `PropertyValue::Text(String)`.
- **Display presentation:** Formatted single-line text string.
- **Active control:**
  - **Win32:** `EDIT` control (`WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL | WS_TABSTOP`).
  - **GTK4:** `GtkEntry` (`gtk_entry_new()`).
  - **Cocoa:** `NSTextField` (editable, selectable).
  - **Mock:** In-memory string buffer with selection and caret position markers.
- **Interaction:**
  - Typing alters buffer.
  - `Enter` or loss of focus (blur) initiates `request_change(id, PropertyValue::Text(new_text))`.
  - `Escape` cancels editing, discards pending text, restores previous text, and destroys/deactivates the inline control.

### 3.2 Checkbox Editor (`PropertyEditor::Checkbox`)
- **Compatible Value:** `PropertyValue::Bool(bool)`.
- **Display presentation:** Centered or left-aligned native checkbox indicator reflecting checked/unchecked state.
- **Active control:**
  - **Win32:** `BUTTON` with `BS_CHECKBOX | BS_AUTOCHECKBOX`.
  - **GTK4:** `GtkCheckButton`.
  - **Cocoa:** `NSButton` configured with `NSButtonTypeSwitch`.
  - **Mock:** Boolean toggle cell double.
- **Interaction:**
  - Click or `Space` toggles state immediately.
  - Unlike text editing, checkbox toggling does not require an intermediate staged text editing state: clicking immediately triggers `request_change(id, PropertyValue::Bool(!current))`.
  - If vetoed, the checkbox unchecks/re-checks back to `current` without emitting a changed event.

### 3.3 Choice Editor (`PropertyEditor::Choice`)
- **Compatible Values:** `PropertyValue::Enum { selected, options }`, `PropertyValue::Flags { selected, options }`.
- **Display presentation:**
  - For `Enum`: Text label of the selected option (`options[selected]`).
  - For `Flags`: Comma-separated list of selected option labels (e.g. `"Read, Write"`), or `"(None)"` if empty.
- **Active control:**
  - **Enum:**
    - **Win32:** `COMBOBOX` with `CBS_DROPDOWNLIST | WS_CHILD | WS_VISIBLE | WS_TABSTOP`.
    - **GTK4:** `GtkDropDown` with `GtkStringList`.
    - **Cocoa:** `NSPopUpButton` (pulls down menu of items).
    - **Mock:** List of strings with active selected index.
  - **Flags:**
    - A read-only text entry displaying the summary string plus a drop-down button invoking a native checked list popup / popover where each flag is a checkable item.
- **Interaction:**
  - Selecting an item from the dropdown triggers `request_change`.
  - Arrow keys (`Up`/`Down`) navigate options while open or focused.
  - `Escape` dismisses the dropdown without changing selection.

### 3.4 Numeric Editor (`PropertyEditor::Numeric`)
- **Compatible Values:** `PropertyValue::Int(i64)`, `PropertyValue::Uint(u64)`, `PropertyValue::Float(f64)`.
- **Display presentation:** Formatted number (respecting optional precision attributes).
- **Active control:**
  - **Win32:** `EDIT` control buddy to an `UPDOWN_CLASS` (`msctls_updown32`) control with `UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS`.
  - **GTK4:** `GtkSpinButton` with `GtkAdjustment`.
  - **Cocoa:** `NSTextField` paired with an `NSStepper`.
  - **Mock:** Numeric entry double with step/increment simulation.
- **Interaction:**
  - Supports direct textual entry of digits as well as stepper increment/decrement via Up/Down buttons or Up/Down arrow keys.
  - Input parsing validates numbers; invalid non-numeric strings are rejected immediately by the editor with a visual shake/error before even calling `request_change`.
  - Bounded by `min`, `max`, and `step` attributes if specified.

### 3.5 Slider Editor (`PropertyEditor::Slider`)
- **Compatible Values:** `PropertyValue::Int(i64)`, `PropertyValue::Uint(u64)`, `PropertyValue::Float(f64)`.
- **Display presentation:** Compact trackbar paired with a text readout of the current value.
- **Active control:**
  - **Win32:** `TRACKBAR_CLASS` (`msctls_trackbar32`) with `TBS_HORZ | TBS_AUTOTICKS`.
  - **GTK4:** `GtkScale` horizontal.
  - **Cocoa:** `NSSlider` horizontal.
  - **Mock:** Range model with current value and bounds.
- **Interaction:**
  - Dragging thumb scrubs value interactively.
  - Intermediate scrub positions may optionally emit informational preview events, but the formal `request_change` is submitted on thumb release or keyboard commit (`Enter`), preventing event flood.

### 3.6 Color Editor (`PropertyEditor::Color`)
- **Compatible Value:** `PropertyValue::Color(Color)` (where `Color { r, g, b }`).
- **Display presentation:** Color swatch (filled rectangle with 1px border) beside hexadecimal text (e.g. `"#3A86FF"`).
- **Active control:** Compound cell consisting of:
  1. An inline text entry (`EDIT` / `GtkEntry` / `NSTextField`) for typing hex or RGB values.
  2. A small button `[...]` that opens the native `ColorDialog` (consuming B-094/B-095).
- **Interaction:**
  - Typing a valid hex string commits via `request_change` on Enter/blur.
  - Clicking `[...]` launches `ColorDialog` initialized with `ColorDialogData { initial: Rgba::from(current), ... }`.
  - If accepted from dialog, `request_change(id, PropertyValue::Color(selected_color))` is submitted.

### 3.7 Date Editor (`PropertyEditor::Date`)
- **Compatible Value:** `PropertyValue::Date(String)` (ISO-8601 `YYYY-MM-DD`).
- **Display presentation:** Localized or ISO date text.
- **Active control:**
  - **Win32:** `DATETIMEPICK_CLASS` (`SysDateTimePick32`) with `DTS_SHORTDATEFORMAT`.
  - **GTK4:** `GtkEntry` with calendar popover or dedicated date widget.
  - **Cocoa:** `NSDatePicker` with `NSDatePickerStyleTextFieldAndStepper`.
  - **Mock:** Date string parser and calendar day selector double.
- **Interaction:**
  - Selecting date components or picking from the calendar popover.
  - Commits on date selection or focus loss.

### 3.8 Path / File / Directory Editor (`PropertyEditor::Path`)
- **Compatible Value:** `PropertyValue::Path(String)`.
- **Display presentation:** File/directory path text.
- **Active control:** Compound cell:
  1. Single-line text entry displaying path with ellipsis/truncation at start if long.
  2. Browse button `[...]` invoking `FileChooserDialog`.
- **Interaction:**
  - The browse button launches `FileChooserDialog` configured with `FileChooserMode::OpenFile` or `FileChooserMode::PickFolder` based on property attributes.
  - Selecting a path in the dialog stages `request_change(id, PropertyValue::Path(chosen_path))`.

### 3.9 Composite Editor (`PropertyEditor::Composite`)
- **Compatible Value:** `PropertyValue::Aggregate(Vec<PropertyValue>)`.
- **Display presentation:** Summary string, e.g. `"(10, 20, 100, 200)"` for a rect, or `"[2 items]"`.
- **Active control:**
  - In-place hierarchical expansion: the composite property expands children rows in the PropertyGrid, where each sub-property is an independently editable child node (e.g. `X`, `Y`, `Width`, `Height` as Int nodes).
  - Optional compound dialog button `[...]` to edit the composite in a dedicated modal sub-dialog.
- **Interaction:**
  - Mutations to sub-properties commit individual child values; the parent composite updates its aggregate representation.

---

## 4. Editor Lifecycle, Activation, and Focus Traversal

An editor is not permanently alive for every row; creating hundreds of native OS window handles would violate resource budgets. Instead, PropertyGrid utilizes **flyweight native editor hosting**:

```
 [ Idle Row ] 
      |
      | (Click on cell, Enter key, or F2 key)
      v
 [ Active Inline Editor ] <--------------------+ (Validation Veto / Timeout:
      |                                        |  Rollback value, retain focus,
      |-- (User edits text / moves slider)     |  display error icon/tooltip)
      |                                        |
      |-- (Commit Trigger: Enter, Blur, Tab) --+
      |        |
      |        +-> request_change(id, proposed)
      |                 |
      |                 +--[ Vetoed / Denied ]--+
      |                 |
      |                 +--[ Committed ]
      |                          |
      v                          v
 [ Destroy / Deactivate Editor ] -> [ Update Display Value in Idle Row ]
```

### 4.1 Activation Rules
1. A row must be `enabled == true` and `read_only == false` to activate an editor.
2. Clicking the value column of a selected row activates the inline editor.
3. Pressing `Enter` or `F2` on a focused row activates the inline editor and focuses the native child control.
4. For `Checkbox` editors, clicking directly toggles the value without creating a secondary child window.

### 4.2 Commit Triggers
A commit action occurs when:
1. The user presses `Enter` while inside the editor.
2. Focus leaves the editor (blur / `WM_KILLFOCUS` / `focus-out-event` / `resignFirstResponder`), unless the focus moved to the editor's own popup/picker window.
3. The user presses `Tab` or `Shift+Tab` to traverse to the next/previous property row.

### 4.3 Cancel Triggers
A cancel action occurs when:
1. The user presses `Escape` while the editor is active.
2. The grid's selection is programmatically cleared or changed before a commit occurs.
3. The containing window is closed.

Upon cancel, the editor must immediately discard uncommitted changes, restore the stored `PropertyValue`, and destroy the active native control. No `Changing` or `Changed` event is emitted.

### 4.4 Focus-Preserving Rollback Protocol
When a commit triggers `request_change(id, proposed)`:
1. If the model returns `Ok(ChangeToken)`, the staged change waits for application decision.
2. If the application (or a validator) calls `deny_change(token, DenialReason::Vetoed)` or times out (`DenialReason::TimedOut`):
   - The native editor control **MUST NOT lose keyboard focus**.
   - The editor's input buffer **MUST NOT reset to an empty state**; it preserves the user's typed input or reverts to the previous valid value depending on configuration.
   - The row's visual presentation enters the **Validation Error State**:
     - Red highlight border around the editor cell.
     - Warning/Error icon rendered adjacent to the control.
     - Accessible tooltip/description updated to show the error message.
   - The editor remains active, allowing the user to correct the input or press `Escape` to revert.

---

## 5. Keyboard Navigation & Traversal Matrix

| Key / Shortcut | Scope | Behavior |
|---|---|---|
| `Up` / `Down` | Grid Navigation | Move row selection to previous / next visible property row. If an editor is active, commits current editor before moving. |
| `Left` / `Right` | Grid Navigation | On category rows: Collapse / Expand. On value cells with Slider/Numeric: Step value down / up. |
| `Enter` / `F2` | Selected Row | Activate inline editor and place cursor/focus inside native control. |
| `Enter` (inside editor) | Active Editor | Commit change (`request_change`). On success, deactivate editor and return focus to row. |
| `Escape` (inside editor) | Active Editor | Cancel change. Discard input, restore previous value, deactivate editor, return focus to row. |
| `Tab` | Active Editor | Commit change for current property, then move focus and activate editor on next editable property row. |
| `Shift + Tab` | Active Editor | Commit change for current property, then move focus and activate editor on previous editable property row. |
| `Space` | Checkbox Row | Toggle boolean value immediately. |
| `Alt + Down` | Choice / Date / Path | Open dropdown list, calendar popup, or picker dialog. |

---

## 6. Per-Backend Implementation Seams & Support Matrix

PropertyGrid editors map to the underlying OS toolkits as follows:

| PropertyEditor | Mock Backend | Windows (Win32) | Linux (GTK4) | macOS (Cocoa) |
|---|---|---|---|---|
| **Text** | In-memory text buffer | `EDIT` (`ES_AUTOHSCROLL`) | `GtkEntry` | `NSTextField` |
| **Checkbox** | Boolean toggle cell | `BUTTON` (`BS_AUTOCHECKBOX`) | `GtkCheckButton` | `NSButton` (Switch) |
| **Choice (Enum)** | Index list mock | `COMBOBOX` (`CBS_DROPDOWNLIST`) | `GtkDropDown` | `NSPopUpButton` |
| **Choice (Flags)** | Multi-select flag mock | Read-only `EDIT` + Popup list | `GtkEntry` + `GtkPopover` list | `NSPopUpButton` / Menu |
| **Numeric** | Bounded number model | `EDIT` + `msctls_updown32` | `GtkSpinButton` | `NSTextField` + `NSStepper` |
| **Slider** | Range slider double | `msctls_trackbar32` | `GtkScale` | `NSSlider` |
| **Color** | Color hex/RGB double | Swatch + `ChooseColorW` | Swatch + `gtk::ColorDialog` | Swatch + `NSColorPanel` |
| **Date** | ISO date string double | `SysDateTimePick32` | `GtkCalendar` / Date Entry | `NSDatePicker` |
| **Path** | String + file mock | `EDIT` + `SHBrowseForFolderW` / `GetOpenFileNameW` | `GtkEntry` + `gtk::FileDialog` | `NSTextField` + `NSOpenPanel` |
| **Composite** | Child hierarchy mock | Sub-rows in tree | Sub-rows in tree | Sub-rows in tree |

### 6.1 Windows Win32 Specifics
- Active editors are created as children of the PropertyGrid container window (`WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS`).
- Windows subclassing (`SetWindowSubclass`) intercepts `WM_KEYDOWN` (`VK_RETURN`, `VK_ESCAPE`, `VK_TAB`) before default dialog/parent processing.
- When an inline editor loses focus, `WM_COMMAND` with notification codes (`EN_KILLFOCUS`, `CBN_KILLFOCUS`) initiates the commit phase.
- Color and path picker buttons invoke modal dialogs via `ChooseColorW` and `IFileOpenDialog` / `SHBrowseForFolderW` parented to the top-level `HWND`.

### 6.2 Linux GTK4 Specifics
- In GTK4, inline editing controls are placed in a transient overlay cell or within a dedicated `GtkColumnView` / `GtkListBoxRow`.
- Keyboard events are managed via `GtkEventControllerKey` attached to the editor widget.
- Focus transitions use `gtk_widget_grab_focus()`.
- Color picking uses `gtk_color_dialog_new()` and path picking uses `gtk_file_dialog_new()`.

### 6.3 macOS Cocoa Specifics
- Cocoa utilizes `NSTextField`, `NSButton`, `NSPopUpButton` hosted directly in the `NSTableCellView` or floated over the cell area.
- Field editor delegate methods (`controlTextDidEndEditing:`) distinguish between commit by Return, commit by Tab, and cancel by Escape.
- Modal panels use `NSColorPanel` and `NSOpenPanel` attached as sheets or standalone application-modal dialogs.

### 6.4 Mock Backend (Reference Oracle)
- Headless, runs in CI without display server or OS GUI handles.
- Maintains active editor state: `active_editor: Option<(PropertyId, PropertyEditor, PropertyValue)>`.
- Provides programmatic test hooks:
  - `mock_activate_editor(property_id)`
  - `mock_editor_input(property_id, new_value)`
  - `mock_commit_editor(property_id)`
  - `mock_cancel_editor(property_id)`
  - `mock_assert_editor_focus(property_id)`

---

## 7. Accessibility (A11Y) Contract

Every active PropertyGrid editor must expose correct assistive technology properties:

1. **Role Mapping:**
   - Text: `AccessibleRole::TextInput` / Win32 UIA `Edit` / AT-SPI `ROLE_ENTRY` / AppKit `NSAccessibilityTextFieldRole`.
   - Checkbox: `AccessibleRole::CheckBox` / UIA `CheckBox` / AT-SPI `ROLE_CHECK_BOX` / AppKit `NSAccessibilityCheckBoxRole`.
   - Choice: `AccessibleRole::ComboBox` / UIA `ComboBox` / AT-SPI `ROLE_COMBO_BOX` / AppKit `NSAccessibilityPopUpButtonRole`.
   - Numeric: `AccessibleRole::SpinBox` / UIA `Spinner` / AT-SPI `ROLE_SPIN_BUTTON`.
   - Slider: `AccessibleRole::Slider` / UIA `Slider` / AT-SPI `ROLE_SLIDER`.
2. **Accessible Name:** Must combine Category Name + Property Label (e.g. `"Geometry: Width"`).
3. **Accessible Value:** Current value text formatted according to display rules.
4. **Validation Message:** When a validation error exists, it must be exposed via AT-SPI `described-by`, UIA `ItemStatus` or `HelpText`, and MSAA `accDescription`. Screen readers must announce the validation error when focus enters the invalid editor.

---

## 8. Conformance Test Suite (PG-P3-001..012)

The implementation must pass the 12 normative test cases specified in `docs/quality/advanced-controls-test-plan.md` §7:

| Test ID | Name | Scenario & Verification Criteria |
|---|---|---|
| **PG-P3-001** | `test_text_editor_lifecycle` | Open Text editor on `Text` property. Type `"hello"`. Commit via Enter. Verify `Changing` then `Changed`. Value updated. |
| **PG-P3-002** | `test_text_editor_cancel` | Open Text editor. Type `"unwanted"`. Cancel via Escape. Verify editor closes, stored value unchanged, zero events emitted. |
| **PG-P3-003** | `test_checkbox_editor_toggle` | Click Checkbox property. Verify immediate `request_change(id, Bool)`. On commit, state reflects toggle. |
| **PG-P3-004** | `test_choice_enum_selection` | Open Choice dropdown on Enum property. Select option index 2. Verify `request_change` with valid enum value. |
| **PG-P3-005** | `test_choice_flags_multiselect` | Open Flags editor. Toggle option flags. Verify returned `Flags` value has sorted, unique indices. |
| **PG-P3-006** | `test_numeric_editor_stepper` | Open Numeric editor on `Int(10)`. Trigger step-up. Verify staged value is `Int(11)`. Clamping at max/min bounds. |
| **PG-P3-007** | `test_slider_scrub_and_commit` | Scrub Slider from 20 to 80. Release thumb. Verify single commit event with `Int(80)`. |
| **PG-P3-008** | `test_color_editor_dialog_integration`| Open Color editor. Invoke picker. Inject accept with `Color(255, 0, 0)`. Verify `request_change` with RGB color. |
| **PG-P3-009** | `test_path_editor_browse_integration` | Open Path editor. Invoke browse. Inject chosen path. Verify `request_change` with `Path(String)`. |
| **PG-P3-010** | `test_validation_rollback_preserves_focus` | Submit invalid input. Application denies via `deny_change(token, Vetoed)`. Verify editor does not close, retains focus, and sets visual error state. |
| **PG-P3-011** | `test_tab_traversal_between_editors` | Press Tab inside active editor. Verify current editor commits and next property row activates and focuses editor. |
| **PG-P3-012** | `test_readonly_property_disallows_editor` | Attempt to activate editor on node with `read_only == true`. Verify no editor opens and no mutation occurs. |

---

## 9. Architectural Boundaries & Non-Goals

### In Scope for P3
- The 9 built-in native editor controls and their flyweight activation lifecycle.
- Commit, cancellation, focus traversal, and validation rollback.
- Dialog button integration for Color, Date, and Path editors.
- Headless Mock doubles and automated tests PG-P3-001..012.

### Out of Scope (Owned by Subsequent Backlog Rows)
- **Selection, Columns, Splitters, and Filtering (B-075, PG-004):** Resizing the label/value column split, multi-selection across rows, alphabetic sorting, category-free filtering.
- **Custom User-Registered Editors (B-076, PG-005):** Plugin API for registering 3rd-party arbitrary widget editors (`PropertyEditor::Custom(u32)`).
- **Virtualization for 10,000+ Items (B-076, PG-005):** Lazy viewport row rendering.
- **WYSIWYG Inspector Migration (B-076, PG-005):** Replacing `gui_wysiwyg_editor`'s hand-built inspector.
