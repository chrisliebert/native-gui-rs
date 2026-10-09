# NPC-004 Decision: ColorDialog Native Backend Parity and Delivery Contract

- **Backlog row:** B-095 (`NPC-004`), Lane L4 (`design-colordialog-parity`) of Wave 25 concurrent backlog dispatch (2026-10-01).
- **Status:** **Accepted Normative Design Contract** — Ready for implementation across Mock, Win32, GTK4, and Cocoa.
- **Date:** 2026-10-01
- **Author:** Antigravity (cli-dispatch L4 design-colordialog-parity)
- **Sources consulted:**
  - `docs/roadmaps/widget-expansion-roadmap.md` (§12 Native Productivity Controls: ColorDialog C1–C3).
  - `crates/native-gui-core/src/pickers.rs` (`Rgba`, `ColorDialogData`, `MAX_CUSTOM_COLORS`).
  - `docs/reference/widget-reference.md` (`WidgetKind::ColorDialog`, picker events and capabilities).
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§NPC rebaseline).
  - `book/part-2-building-applications/ch-11-dialogs.md` (Pickers and dialog ownership).

---

## 1. Executive Summary

This decision contract defines the normative backend implementation, native platform mappings, capability
reporting boundaries, and modal lifecycle rules for **`ColorDialog`** (`NPC-004`), bridging the shared
data foundation established in B-093 and B-094 into native Win32, GTK4, Cocoa, and Mock substrates.

### Key Decisions

1. **Shared Contract Grounding:** Extends the existing `crates/native-gui-core/src/pickers.rs` (`Rgba`, `ColorDialogData`) and
   `WidgetKind::ColorDialog` model without introducing breaking changes.
2. **Explicit Capability Reporting (No Silent Degenerations):**
   - `color_dialog_alpha`: Supported natively on GTK4 and Cocoa; **unsupported on Win32 classic `ChooseColorW`**.
     When `allow_alpha == true` on Win32, the backend returns typed `GuiError::UnsupportedCapability("color_dialog_alpha")`
     if strict alpha was requested, or clamps alpha to opaque (`255`) with an explicit capability notice.
   - `color_dialog_live_preview`: Supported on GTK4 (`notify::rgba`) and Cocoa (`NSColorPanelColorDidChangeNotification`);
     unsupported on Win32 classic `ChooseColorW`.
   - `color_dialog_custom_palette`: Supported on all platforms (up to 16 persisted user swatches).
3. **Guaranteed Terminal Event Semantics:** Every activation of `ColorDialog` via `Ui::activate` is
   guaranteed to produce exactly one terminal event: `UiEvent::ColorSelected { color: Some(Rgba) }` on accept,
   or `UiEvent::ColorSelected { color: None }` on cancel or window dismissal.
4. **Live Preview Rollback Contract:** An application subscribing to `UiEvent::ColorChanged` (candidate hover)
   is contractually required to cache the original color upon dialog launch and restore it if the final
   `ColorSelected` event delivers `None`.
5. **Rigorous Modal Parent Ownership:** Dialogs are parented to the active top-level window. Win32 disables
   the parent window during the modal loop, GTK4 marks the dialog transient for the parent, and Cocoa runs
   a sheet or window-modal session, preventing focus hijacking and dangling parent references.

---

## 2. Problem Statement & Design Motivation

A native color chooser is essential for productivity applications (image editors, diagram builders,
custom theme designers). Prior to this contract:
- The shared `WidgetKind::ColorDialog` was defined in `crates/native-gui-core/src/widgets.rs`, but backends returned typed
  refusals (`UnsupportedWidget("color_dialog")`).
- Platform color choosers differ drastically in capability:
  - Windows `ChooseColorW` is a legacy 32-bit Win32 dialog that natively understands 24-bit RGB and 16 custom
    palette colors, but has zero support for 32-bit RGBA alpha or live candidate preview events without deep
    C-hook subclassing.
  - GTK4 provides modern asynchronous `GtkColorDialog` with full alpha support and color profile awareness.
  - macOS Cocoa provides a floating, application-wide `NSColorPanel` with continuous live previews and color pickers.

A portable GUI library must neither reduce all platforms to the lowest common denominator (destroying alpha
on GTK/macOS) nor silently drop alpha on Windows. This contract establishes an honest, capability-gated architecture.

---

## 3. Core Domain Model & Event Life Cycle

### 3.1 Data Model Review (`crates/native-gui-core/src/pickers.rs`)

```rust
pub const MAX_CUSTOM_COLORS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorDialogData {
    /// Initial color selected when the dialog opens.
    pub initial: Rgba,
    /// Up to 16 user-defined custom palette colors.
    pub custom_colors: Vec<Rgba>,
    /// Whether the chooser should offer an opacity/alpha slider.
    pub allow_alpha: bool,
    /// Whether to open in expanded custom color mode by default.
    pub full_mode: bool,
}
```

### 3.2 Event Progression Flowchart

```
[ Application calls ui.activate(color_dialog_id) ]
                         │
                         ▼
             [ Dialog Opens Modally ]
                         │
       Candidate Hover (GTK4 / Cocoa only)?
             ┌───────────┴───────────┐
            Yes                      No (Win32 / Mock)
             │                       │
             ▼                       │
    ┌─────────────────────────┐      │
    │ UiEvent::ColorChanged   │      │
    │ (Live Preview Hover)    │      │
    └────────────┬────────────┘      │
                 │                   │
                 └─────────┬─────────┘
                           │
                 User Action Completed
             ┌─────────────┴─────────────┐
          Accept                      Cancel
             │                           │
             ▼                           ▼
┌───────────────────────────┐ ┌───────────────────────────┐
│ UiEvent::ColorSelected    │ │ UiEvent::ColorSelected    │
│ { color: Some(chosen) }   │ │ { color: None }           │
│ - Refreshes spec.initial  │ │ - Preserves initial color │
│ - Saves custom palette    │ │ - App rolls back preview  │
└───────────────────────────┘ └───────────────────────────┘
```

---

## 4. Native Substrate Mappings

### 4.1 Windows (Win32)

- **API:** `ChooseColorW` from `comdlg32.dll`.
- **Structures:**
  ```rust
  let mut custom_colors = [COLORREF(0x00FFFFFF); 16];
  // Seed custom_colors from spec.color_dialog_data.custom_colors
  let mut cc = CHOOSECOLORW {
      lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
      hwndOwner: parent_hwnd,
      rgbResult: RGB(spec.initial.r, spec.initial.g, spec.initial.b),
      lpCustColors: custom_colors.as_mut_ptr(),
      Flags: CC_RGBINIT | if spec.full_mode { CC_FULLOPEN } else { 0 },
      ..Default::default()
  };
  ```
- **Capability Gaps:**
  - `color_dialog_alpha`: **False**. If `spec.allow_alpha` is true and strict alpha was requested, returns
    `GuiError::UnsupportedCapability("color_dialog_alpha")`. In permissive mode, alpha is preserved as 255.
  - `color_dialog_live_preview`: **False**. `ChooseColorW` blocks the thread until closed.
- **Palette Round-Trip:** On accept, `custom_colors` are copied back into `spec.color_dialog_data.custom_colors`.

### 4.2 Linux (GTK4)

- **API:** `gtk::ColorDialog` with `choose_rgba`.
- **Configuration:**
  - `dialog.set_with_alpha(spec.allow_alpha)`.
  - `dialog.set_modal(true)`.
  - `dialog.set_title(Some(&spec.title))`.
- **Async Execution:** Ran via `choose_rgba(Some(&parent_window), Some(&initial_rgba), cancellable, callback)`.
- **Live Preview:** Connecting to the active `GtkColorDialogButton` or dialog popover signals emits
  `UiEvent::ColorChanged { widget_id, color: candidate_rgba }`.

### 4.3 macOS (Cocoa)

- **API:** Shared `NSColorPanel`.
- **Configuration:**
  - `[panel setShowsAlpha:spec.allow_alpha]`.
  - `[panel setColor:initial_ns_color]`.
- **Modal Mode:** Run as a window-attached sheet via `beginSheetModalForWindow:completionHandler:` or
  application-modal session.
- **Live Preview:** Listens for `NSColorPanelColorDidChangeNotification`, extracting `[panel color]`
  and posting `UiEvent::ColorChanged`.
- **Accept/Cancel:** The sheet completion handler maps to `UiEvent::ColorSelected`.

### 4.4 Mock Backend

- **Oracle Storage:** Tracks `mock_color_dialogs: HashMap<WidgetId, (ColorDialogData, Option<Rgba>)>`.
- **Injection Helper:**
  ```rust
  pub fn inject_color_dialog_result(&mut self, widget_id: WidgetId, result: Option<Rgba>);
  ```
- **Execution Simulation:** On `activate`, if a result is injected, emits `ColorChanged` (if result is `Some`)
  followed by `ColorSelected(result)`. If no result was injected, deterministically emits `ColorSelected(None)` (cancel).

---

## 5. Capability Taxonomy and Discovery

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorDialogCapabilities {
    /// Whether the native picker can edit alpha/transparency channels.
    pub alpha: bool,
    /// Whether the picker dispatches live ColorChanged candidate events before acceptance.
    pub live_preview: bool,
    /// Whether the picker can persist and load user custom palette swatches.
    pub custom_palette: bool,
}
```

### Platform Capability Matrix

| Platform | `alpha` | `live_preview` | `custom_palette` | Notes |
|---|:---:|:---:|:---:|---|
| **Win32** | ❌ False | ❌ False | ✅ True | Classic `ChooseColorW` 24-bit RGB + 16 custom colors |
| **GTK4** | ✅ True | ✅ True | ✅ True | Modern `GtkColorDialog` async RGBA chooser |
| **Cocoa** | ✅ True | ✅ True | ✅ True | `NSColorPanel` with alpha slider & live notifications |
| **Mock** | ✅ True | ✅ True | ✅ True | Full reference emulation |

---

## 6. Modal Ownership, Lifetime, and Parent Teardown

1. **Parent Disabling on Win32:** Before invoking `ChooseColorW`, `Win32Backend` calls
   `EnableWindow(hwnd_parent, FALSE)`. Upon return, it calls `EnableWindow(hwnd_parent, TRUE)`
   and `SetActiveWindow(hwnd_parent)`. This prevents click-through bug traps and window order inversions.
2. **Early Parent Destruction:** If the parent window receives `WM_DESTROY` or is closed while a color
   dialog is active, the dialog handle is terminated, allocated temporary memory is freed, and no
   orphaned events are dispatched.

---

## 7. Conformance Test Suite (NPC-CLR-001..015)

| ID | Title | Verification Condition |
|---|---|---|
| `NPC-CLR-001` | Default Spec Data | `ColorDialog` spec initializes with opaque black and empty custom palette. |
| `NPC-CLR-002` | Builder Data Setting | `ColorDialog::new().with_color_dialog_data(...)` sets spec properties. |
| `NPC-CLR-003` | Palette Cap Invariant | Spec rejects custom palette arrays exceeding 16 entries with `PickerError::PaletteCapExceeded`. |
| `NPC-CLR-004` | Transactional Setter | `ui.set_color_dialog_data` validates data before mutating stored spec. |
| `NPC-CLR-005` | Non-Dialog Kind Rejection | Calling `set_color_dialog_data` on a `Button` returns `Err(UnsupportedWidget)`. |
| `NPC-CLR-006` | Mock Injection Accept | `inject_color_dialog_result(Some(color))` produces `ColorSelected(Some(color))`. |
| `NPC-CLR-007` | Mock Injection Cancel | `inject_color_dialog_result(None)` produces `ColorSelected(None)`. |
| `NPC-CLR-008` | Initial Color Update on Accept | Accepting a color updates `spec.color_dialog_data.initial` to the chosen color. |
| `NPC-CLR-009` | Initial Color Preservation on Cancel| Cancelling preserves the original `spec.color_dialog_data.initial`. |
| `NPC-CLR-010` | Live Preview Delivery | On supporting platforms, candidate hover emits `UiEvent::ColorChanged`. |
| `NPC-CLR-011` | Win32 Alpha Capability Query | Win32 reports `color_dialog_alpha == false`. |
| `NPC-CLR-012` | GTK4 Alpha Capability Query | GTK4 reports `color_dialog_alpha == true`. |
| `NPC-CLR-013` | Win32 Custom Palette Round-Trip | Custom colors selected in Win32 populate `spec.color_dialog_data.custom_colors`. |
| `NPC-CLR-014` | Modal Parent Re-entrancy Guard | Native parent window is disabled while modal color dialog is active. |
| `NPC-CLR-015` | Pre-Dispatch State Sync | `Ui::pre_dispatch` synchronizes accepted color into spec before app handler executes. |

---

## 8. Accessibility & Keyboard Navigation

- **Accessible Role:** Maps to `AccessibleRole::Dialog`.
- **Accessible Description:** Reports the dialog title and current hex/RGB values.
- **Keyboard Traversal:** Standard navigation is enforced:
  - Tab / Shift+Tab cycles through color components, palette cells, and OK/Cancel buttons.
  - Arrow keys navigate the custom palette grid.
  - Enter confirms selection; Escape cancels and dismisses dialog.

---

## 9. Adoption & Examples Roadmap

1. **Widget Example Pair:** Create `apps/native-gui-examples/examples/gui_widget_color_dialog.rs` and `apps/native-gui-examples/examples/mock_widget_color_dialog.rs`.
2. **MS Paint Showcase (`gui_paint`):** Replace static color palette buttons with full `ColorDialog`
   activation, allowing users to pick arbitrary 24-bit RGB and 32-bit RGBA colors and persist custom palettes.
3. **WYSIWYG Designer (`gui_wysiwyg_editor`):** Connect background color and foreground color inspector
   properties to `ColorDialog`.
