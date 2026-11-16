# Decision Contract: CAP-025 Window State and Geometry Persistence Specification

- **ID:** B-269 / CAP-025
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L4 cap-025-window-state-persistence
- **Scope:** `crates/native-gui-core/src/window_state.rs`, `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-mock,native-gui-win32,native-gui-gtk,native-gui-cocoa}/src/lib.rs`

---

## 1. Context and Problem Statement

A hallmark of high-quality native desktop workstation applications is the seamless persistence of window layout across sessions. When an application launches:
1. It should reappear in the exact monitor, position, and dimensions where the user left it.
2. If it was maximized or minimized, it should restore to that maximized state, but remember its floating/restored bounds when the user clicks the restore button.
3. If monitor configurations have changed (e.g. laptop disconnected from a multi-monitor docking station, projector removed, or resolution changed), the window must **never** restore off-screen or leave its titlebar unreachable under OS decorations.

Existing ad hoc persistence solutions suffer from common failure modes:
- Saving maximized dimensions as floating dimensions, causing windows to restore as giant floating windows.
- Restoring windows to disconnected monitor coordinates `(x: -1920, y: 0)`, making the app completely invisible to the user.
- Race conditions during multi-process file writing leading to corrupted JSON files.

---

## 2. Window State and Geometry Data Model

The data structures reside in `crates/native-gui-core/src/window_state.rs`:

```rust
// In crates/native-gui-core/src/window_state.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum WindowShowState {
    #[default]
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub show_state: WindowShowState,
    pub floating_bounds: RectGeometry,
    pub display_id: Option<u32>,
    pub schema_version: u32,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            show_state: WindowShowState::Normal,
            floating_bounds: RectGeometry {
                x: 100,
                y: 100,
                width: 800,
                height: 600,
            },
            display_id: None,
            schema_version: 1,
        }
    }
}
```

### Invariants
1. **Separation of Floating vs Show State**: Even if `show_state == WindowShowState::Maximized`, `floating_bounds` stores the pre-maximized dimensions.
2. **Minimum Window Size**: `width >= 200` and `height >= 150` logical DIPs. Values smaller than these thresholds are clamped up.

---

## 3. Multi-Monitor Clamping and Visibility Validation

Before restoring window coordinates, coordinates are checked against `Ui::displays()`:

```rust
pub fn clamp_to_displays(
    requested: &RectGeometry,
    displays: &[DisplayInfo],
    titlebar_height: u32,
) -> RectGeometry
```

### Clamping Algorithm
1. Check if the window's titlebar rectangle `[x, y, x + width, y + titlebar_height]` intersects any display work area (`DisplayInfo.work_area`).
2. If at least 50% of the titlebar is visible on an active monitor, the position is valid.
3. If the position sits completely outside all connected monitors (e.g. disconnected monitor):
   - Fall back to the primary display's work area.
   - Position the window centered within the primary display work area with its original `width` and `height` clamped to the work area bounds.
4. If the titlebar is partially off the top edge of a monitor (y < work_area.y), clamp `y` to `work_area.y` so the titlebar and close buttons remain clickable.

---

## 4. Atomic File Persistence under `app_data_dir`

Persistence uses atomic file writes:
1. Target path: `<app_data_dir>/<app_name>/window_state.json`.
2. Directory creation: `std::fs::create_dir_all` for parent folders.
3. Write-and-rename: Serialize JSON to a temporary file `<app_name>/window_state.json.tmp.<pid>`, flush and sync to disk, then perform an atomic `std::fs::rename`.
4. Reading on launch: Read and parse JSON. If parsing fails (corrupt file or foreign schema), fallback to default geometry without crashing.

---

## 5. Win32 Platform Bridge (`WINDOWPLACEMENT`)

On Windows:
- Win32 natively manages floating vs maximized bounds via `WINDOWPLACEMENT`.
- Calling `GetWindowPlacement(hwnd, &mut placement)` retrieves `rcNormalPosition` (the restored floating rect) and `showCmd` (`SW_SHOWMAXIMIZED`, `SW_SHOWNORMAL`).
- `SetWindowPlacement(hwnd, &placement)` safely restores position without window flickering.

---

## 6. Linux GTK4 Platform Bridge

On Linux:
- `gtk::WindowExt::is_maximized()` determines current state.
- `gtk::Window::default_size()` and window allocations retrieve size.
- Restoring calls `window.set_default_size(w, h)` then `window.maximize()` if `show_state == WindowShowState::Maximized`.

---

## 7. macOS Cocoa Platform Bridge

On macOS:
- `[NSWindow isZoomed]` determines maximized status.
- `[NSWindow frame]` provides the geometry rectangle.
- AppKit uses bottom-left origin; coordinates are converted to top-left desktop coordinates during normalization.
- Restoring calls `[window setFrame:rect display:YES]` then `[window zoom:nil]` if maximized.

---

## 8. Headless Mock Reference Oracle

In tests (`MockBackend`):
- `MockBackend` tracks `window_geometries: HashMap<WidgetId, WindowGeometry>`.
- `Ui::save_window_geometry` and `Ui::restore_window_geometry` operate on in-memory buffers and mock file fixtures.
- Tests verify:
  1. Window maximized -> floating bounds retained.
  2. Multi-monitor disconnect simulation clamps window back to primary screen.
  3. Corrupt JSON files fall back cleanly to defaults.

---

## 9. Error Handling and Schema Versioning

1. `WindowGeometry.schema_version`: Default version is 1. If an older or newer version is encountered, safe defaults are applied.
2. File IO errors (e.g. permission denied) return `GuiError::IoError` rather than panicking.
3. In-flight writes are protected by process-isolated temporary filenames.

---

## 10. Conformance Test Suite (CAP-WINST-001..015)

1. **CAP-WINST-001**: `WindowGeometry::default` initializes to 800x600 centered coordinates.
2. **CAP-WINST-002**: Serializing and deserializing `WindowGeometry` round-trips identically.
3. **CAP-WINST-003**: Maximized window retains original floating dimensions in `floating_bounds`.
4. **CAP-WINST-004**: Multi-monitor clamping moves off-screen window back to primary monitor work area.
5. **CAP-WINST-005**: Titlebar clamped so `y >= work_area.y`.
6. **CAP-WINST-006**: Atomic write writes `.tmp` file before renaming to target path.
7. **CAP-WINST-007**: Corrupted JSON file falls back safely to default geometry without panic.
8. **CAP-WINST-008**: Inverted width/height clamped to minimum 200x150 dimensions.
9. **CAP-WINST-009**: Win32 `WINDOWPLACEMENT` bridge captures `rcNormalPosition`.
10. **CAP-WINST-010**: GTK4 maximize status accurately reflected in `WindowShowState`.
11. **CAP-WINST-011**: macOS coordinate system conversion round-trips correctly.
12. **CAP-WINST-012**: Changing display resolution clamps window inside new work area.
13. **CAP-WINST-013**: Secondary monitor restore succeeds when monitor is connected.
14. **CAP-WINST-014**: Disconnecting secondary monitor re-anchors window to primary monitor.
15. **CAP-WINST-015**: Rapid consecutive save operations do not cause file locking contention.
