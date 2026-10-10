# WSTATE-001 Decision: Window State Persistence and Geometry Restoration Contract

- **Backlog row:** B-269 (`WSTATE-001`), Lane L2 (`design-window-state`) of Wave 25 concurrent backlog dispatch (2026-10-01).
- **Status:** **Accepted Normative Design Contract** — Ready for implementation across Mock, Win32, GTK4, and Cocoa.
- **Date:** 2026-10-01
- **Author:** Antigravity (cli-dispatch L2 design-window-state)
- **Sources consulted:**
  - `docs/roadmaps/product-improvements-roadmap.md` (§M14 Window State Persistence).
  - `docs/audits/qt-sample-audit.md` (Application geometry and state saving conventions).
  - `docs/audits/gtk-sample-audit.md` (GNOME window restoration guidelines and Wayland spatial constraints).
  - `docs/quality/testing-matrix.md` (Multi-monitor matrix and display metrics `CAP-005`).
  - `docs/reference/widget-reference.md` (`Ui::app_data_dir()`, `Ui::displays()`, `DisplayInfo`).

---

## 1. Executive Summary

This decision contract defines the normative data structures, storage specifications, platform substrate
mappings, and multi-monitor work-area safety clamping rules for **Window State Persistence and Geometry
Restoration** (`WSTATE-001`, Roadmap Milestone M14).

### Key Decisions

1. **Structured `WindowState` Schema with Normal-Bounds Preservation:** Window state persists normal
   (restored) coordinates `(x, y, width, height)` alongside discrete boolean flags (`is_maximized`,
   `is_fullscreen`). If an application exits while maximized, its normal floating bounds are preserved so
   subsequent un-maximizing restores user-configured dimensions rather than collapsing to minimums.
2. **Defensive Multi-Monitor Work-Area Clamping:** Windows restored onto disconnected monitors or altered
   screen topologies are guaranteed never to spawn off-screen. Geometry is validated against active
   display work areas (`DisplayInfo::work_area`): at least 120×80 px of the client area and at least 32 px of
   the title bar must intersect a live monitor's visible work area.
3. **Atomic, Tagged JSON Storage under `Ui::app_data_dir()`:** States are serialized as versioned JSON
   under `<app_data_dir>/<app_name>/window_state/<window_tag>.json` using atomic temporary-file-and-rename
   semantics. Path traversal attacks in `app_name` or `window_tag` are strictly rejected.
4. **Wayland Compositor Spatial Graceful Degradation:** On Linux GTK4 running under pure Wayland, where
   compositors strictly forbid clients from positioning their own windows, window dimensions (`width`, `height`)
   and maximized state are restored while position coordinates `(x, y)` degrade gracefully to compositor placement
   without returning an error.
5. **Headless Mock Reference Oracle:** `MockBackend` implements the full persistence, inspection, and
   work-area clamping state machine, enabling 100% of conformance tests to run headless in CI without native displays.

---

## 2. Problem Statement & Design Motivation

Desktop applications that forget their size and position between launches feel unpolished and disruptive.
However, naive geometry restoration causes severe usability failures in modern multi-monitor workflows:

1. **The "Lost Window" Disconnect Trap:** A user connects a laptop to a high-resolution external monitor,
   places a window at `(2560, 400)`, and later disconnects the display. If the application restores
   `(2560, 400)` on a single 1920×1080 screen, the window renders entirely off-screen, invisible and unreachable.
2. **The Hidden Title Bar Trap:** A user positions a window near the top of a display, changes display
   resolutions, or moves from a taskbar-on-bottom to taskbar-on-top layout. Restoring previous coordinates
   places the title bar underneath the OS panel or above the screen edge, preventing the user from moving or closing it.
3. **The Maximized Coordinate Destruction:** Naive implementations save the current screen bounds when
   maximized (e.g., `(0, 0, 1920, 1080)`). When the user un-maximizes the window in the next session, the
   window fails to restore its original floating dimensions.
4. **Wayland Compositor Restrictions:** Under Wayland, client-side positioning is intentionally disabled for
   security. Unconditional calls to set coordinates cause console spam, compositor protocol warnings, or hard errors.

`native-gui` resolves these tensions with a unified, cross-platform persistence API that normalizes coordinates,
clamps aggressively to visible work areas, and degrades cleanly on restricted display servers.

---

## 3. Core Domain Model & Public API Contract

### 3.1 Data Structures

```rust
use serde::{Deserialize, Serialize};
use crate::WidgetId;
use crate::error::GuiResult;

/// Durable snapshot of a top-level window's geometry and display state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    /// Schema format version for backwards-compatibility gating (current: 1).
    pub version: u32,
    /// Restored floating horizontal position in logical pixels (DIPs).
    pub x: i32,
    /// Restored floating vertical position in logical pixels (DIPs).
    pub y: i32,
    /// Restored floating content width in logical pixels (DIPs).
    pub width: u32,
    /// Restored floating content height in logical pixels (DIPs).
    pub height: u32,
    /// Whether the window was maximized.
    pub is_maximized: bool,
    /// Whether the window was in dedicated fullscreen mode.
    pub is_fullscreen: bool,
    /// Optional stable identifier of the display last containing the window.
    pub display_id: Option<String>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            version: 1,
            x: 100,
            y: 100,
            width: 800,
            height: 600,
            is_maximized: false,
            is_fullscreen: false,
            display_id: None,
        }
    }
}
```

### 3.2 Public API on `Ui<B>`

```rust
impl<B: Backend> Ui<B> {
    /// Captures the current geometry and state of a window.
    ///
    /// If the window is maximized or minimized, the returned coordinates represent
    /// the restored floating bounds, not the temporary maximized/minimized bounds.
    pub fn capture_window_state(&self, window: WidgetId) -> GuiResult<WindowState>;

    /// Applies a window state snapshot to a window, clamping to active work areas.
    pub fn apply_window_state(&mut self, window: WidgetId, state: &WindowState) -> GuiResult<()>;

    /// Captures and persists window state to disk under the application's data directory.
    ///
    /// Saves to `<Ui::app_data_dir()>/<app_name>/window_state/<window_tag>.json`.
    pub fn save_window_state(
        &self,
        window: WidgetId,
        app_name: &str,
        window_tag: &str,
    ) -> GuiResult<()>;

    /// Loads persisted window state from disk and applies it with work-area clamping.
    ///
    /// Returns `Ok(true)` if a valid state file was found and applied, or `Ok(false)`
    /// if the file did not exist or was corrupted (falling back to default layout).
    pub fn restore_window_state(
        &mut self,
        window: WidgetId,
        app_name: &str,
        window_tag: &str,
    ) -> GuiResult<bool>;
}
```

---

## 4. Multi-Monitor Work-Area Clamping Algorithm

Before applying any persisted `WindowState`, `apply_window_state` executes the normative
**Work-Area Clamping Algorithm**:

```
[ Persisted WindowState (x, y, w, h) ]
                  │
                  ▼
┌────────────────────────────────────────────────────────┐
│ Query live connected displays via Ui::displays()      │
│ (Each display provides Rect { x, y, width, height })   │
└─────────────────┬──────────────────────────────────────┘
                  │
        Displays Available?
       ┌──────────┴──────────┐
      Yes                    No (Headless / Fallback)
       │                     │
       ▼                     ▼
┌──────────────────────┐  ┌───────────────────────────────┐
│ Calculate overlap    │  │ Fallback:                     │
│ with each work area  │  │ Clamp x, y >= 0;              │
└──────────────┬───────┘  │ Clamp w, h to (800..1920)     │
               │          └───────────────┬───────────────┘
               ▼                          │
┌────────────────────────────────────────┐│
│ Find Display with Maximum Overlap Area ││
└──────────────┬─────────────────────────┘│
               │                          │
    Overlap >= Min Area?                  │
   ┌───────────┴───────────┐              │
  Yes                      No (Disconnected)
   │                       │              │
   ▼                       ▼              │
┌──────────────────────┐┌────────────────┐│
│ Clamp within that    ││ Clamp to       ││
│ display's work area  ││ Primary Display││
└──────────────┬───────┘└────────┬───────┘│
               │                 │        │
               └────────┬────────┘        │
                        ▼                 ▼
          ┌────────────────────────────────────────┐
          │ Title Bar Invariant:                   │
          │ y >= display.work_area.y               │
          │ y <= display.work_area.bottom - 32     │
          │ x >= display.work_area.x - w + 120     │
          │ x <= display.work_area.right - 120     │
          └───────────────────┬────────────────────┘
                              │
                              ▼
                [ Validated Clamped Geometry ]
```

### Clamping Constants

- `MIN_VISIBLE_WIDTH: u32 = 120`: Minimum horizontal intersection with a work area.
- `MIN_VISIBLE_HEIGHT: u32 = 80`: Minimum vertical intersection with a work area.
- `TITLE_BAR_VISIBLE_HEIGHT: i32 = 32`: Minimum title bar grip area kept strictly inside the work area.
- `DEFAULT_FALLBACK_WIDTH: u32 = 800`.
- `DEFAULT_FALLBACK_HEIGHT: u32 = 600`.

---

## 5. Native Substrate Mappings

### 5.1 Windows (Win32)

- **Normal Bounds Capture:** Query via `GetWindowPlacement(hwnd, &mut placement)`.
  The normal floating bounds are retrieved from `placement.rcNormalPosition` even if the window
  is currently maximized (`placement.showCmd == SW_SHOWMAXIMIZED`) or minimized (`SW_SHOWMINIMIZED`).
- **Restoration:**
  Construct a `WINDOWPLACEMENT` struct:
  ```rust
  placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
  placement.rcNormalPosition = RECT { left: x, top: y, right: x + w, bottom: y + h };
  placement.showCmd = if state.is_maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL };
  SetWindowPlacement(hwnd, &placement);
  ```
- **Work-Area Query:** `MonitorFromRect(&placement.rcNormalPosition, MONITOR_DEFAULTTONEAREST)`
  followed by `GetMonitorInfoW` to inspect `MONITORINFO.rcWork`.

### 5.2 Linux (GTK4)

- **Normal Bounds Capture:**
  - Size: `gtk::Window::default_size()` or surface geometry.
  - State: `window.is_maximized()`, `window.is_fullscreen()`.
- **Restoration:**
  - Size: `window.set_default_size(clamped_w, clamped_h)`.
  - Maximized: If `state.is_maximized`, call `window.maximize()`; else `window.unmaximize()`.
- **Wayland Spatial Invariant:**
  - Under Wayland, `gtk_window_move` is absent/no-op. The position fields `(x, y)` are saved for
    cross-session preservation (e.g. if the user later runs under X11), but positioning errors
    are suppressed. Size and maximized status are fully enforced.
  - Under X11, window position is configured via X11 hints or `GtkFixed` roots where available.

### 5.3 macOS (Cocoa)

- **Normal Bounds Capture:**
  - Query `[window frame]` and convert to logical points.
  - Coordinate Inversion: Cocoa uses bottom-left origin; `native-gui` normalizes to top-left origin:
    `y_native_gui = screen_height - (frame.origin.y + frame.size.height)`.
  - Maximized state: `[window isZoomed]`.
  - Fullscreen state: `([window styleMask] & NSWindowStyleMaskFullScreen) != 0`.
- **Restoration:**
  - Inverted frame calculation applied via `[window setFrame:clamped_frame display:YES animate:NO]`.
  - Work-area clamping validated against `[screen visibleFrame]`.
  - Zoom restored via `[window zoom:nil]` if `is_maximized` is true.

### 5.4 Mock Backend

- Maintains `mock_window_states: HashMap<WidgetId, WindowState>`.
- Injected display metrics via `MockBackend::set_displays` validate multi-monitor clamping deterministically.
- `MockBackend::restore_window_state` exercises the identical JSON serialization and clamping pipeline.

---

## 6. Interaction with Auto-Layout and Resizing

When `apply_window_state` applies dimensions to a top-level window:

1. The underlying backend updates the native window content size.
2. If `Ui::set_layout_root(window)` was registered, the window fires a synthetic or bridged `WindowResized`
   event during dispatch.
3. The Taffy layout engine recomputes the tree for the newly restored dimensions `(width, height)`.
4. Child widgets reflow proportionally without clipping or coordinate corruption.

---

## 7. Storage, Security, and File Invariants

1. **Path Traversal Protection:**
   The arguments `app_name` and `window_tag` are strictly validated:
   ```rust
   pub fn validate_path_component(component: &str) -> Result<(), GuiError> {
       if component.is_empty()
           || component.contains('/')
           || component.contains('\\')
           || component.contains("..")
           || component.contains(':')
           || component.starts_with('.')
       {
           return Err(GuiError::InvalidParameter("invalid path component".into()));
       }
       Ok(())
   }
   ```
2. **Atomic Writes:**
   State is written to `<path>.tmp.<pid>` and committed via atomic rename (`std::fs::rename`).
3. **Corrupted File Resilience:**
   If a JSON file contains invalid syntax, an unsupported future schema version (`version > 1`),
   or non-finite numbers (NaN/Infinity), `restore_window_state` logs an informational trace,
   leaves the file undisturbed, and returns `Ok(false)` to let the application start with default geometry.

---

## 8. Conformance Test Suite (WSTATE-001..015)

| ID | Title | Verification Condition |
|---|---|---|
| `WSTATE-001` | Round-Trip In-Memory | `capture_window_state` followed by `apply_window_state` preserves `(x, y, w, h)`. |
| `WSTATE-002` | Maximized Restored Bounds | Window saved while maximized preserves its unmaximized floating bounds in JSON. |
| `WSTATE-003` | Disconnected Monitor Clamp | Window saved at `(2560, 400)` clamps into single `(0, 0, 1920, 1080)` display work area. |
| `WSTATE-004` | Title Bar Off-Screen Top | Window saved at `(100, -200)` clamps `y` so title bar (>=32px) sits inside work area. |
| `WSTATE-005` | Window Off-Screen Bottom | Window saved at `(100, 2000)` clamps `y` so at least 80px of client area is visible. |
| `WSTATE-006` | Window Off-Screen Left | Window saved at `(-1000, 100)` clamps `x` so at least 120px intersects display. |
| `WSTATE-007` | Window Off-Screen Right | Window saved at `(3000, 100)` clamps `x` so at least 120px intersects display. |
| `WSTATE-008` | Taskbar Inset Adherence | Clamping respects taskbar insets (e.g. bottom taskbar `work_area.height = 1040`). |
| `WSTATE-009` | Atomic File Creation | `save_window_state` creates directory hierarchy and valid JSON on disk. |
| `WSTATE-010` | Non-Existent File Fallback | `restore_window_state` on missing file returns `Ok(false)` without error. |
| `WSTATE-011` | Corrupt JSON Fallback | Malformed JSON in state file returns `Ok(false)` and does not panic or error. |
| `WSTATE-012` | Schema Version Gating | State file with `version: 99` returns `Ok(false)` (future version ignored). |
| `WSTATE-013` | Path Traversal Rejection | `app_name: "../etc"` or `window_tag: "foo/bar"` returns `Err(GuiError::InvalidParameter)`. |
| `WSTATE-014` | Zero Dimensions Handling | State with `width: 0` or `height: 0` clamps to minimum allowable window dimensions (120×80). |
| `WSTATE-015` | Layout Root Trigger | `apply_window_state` triggers Taffy layout recomputation for registered layout root. |

---

## 9. Accessibility, Security, and Edge Cases

- **Virtual Desktops:** Multi-monitor virtual spaces with negative coordinates (e.g. secondary monitor
  to the left of primary at `x = -1920`) are fully supported by preserving signed `i32` coordinates.
- **DPI Scaling Changes:** When restoring across systems with differing DPI scales, DIP coordinates
  automatically scale through the backend's physical pixel mapping pipeline.
- **Multiple Windows:** Applications with multiple windows (e.g. main editor, floating toolbox, inspector)
  use distinct `window_tag` values (`"main"`, `"inspector"`), preventing state collisions.

---

## 10. Adoption & Migration Plan

The persistence contract will be adopted across existing showcase applications:

1. **Notepad (`gui_notepad`):** Restore main document editing geometry across sessions (`"notepad_main"`).
2. **Todo Board (`gui_todo_board`):** Restore kanban board window size and column proportions (`"todo_board_main"`).
3. **File Manager (`gui_file_manager`):** Restore multi-pane explorer window size and maximized status (`"file_manager_main"`).
4. **WYSIWYG Builder (`gui_wysiwyg_editor`):** Restore workbench window layout across designer sessions (`"builder_main"`).
