# CAP-016 contract: multi-monitor and per-monitor DPI

- **Backlog row:** B-169 (CAP-016), lane L13 (cap-contracts-b) of the 2026-09-28 wave-16 dispatch.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  specifies the architectural and runtime contract for multi-monitor topologies and per-monitor
  DPI awareness. Filed under `docs/decisions/` per the wave-16 L13 lane scope. No API named here
  exists in `src/` yet unless section 2 explicitly records it as existing.
- **Sources read:** `crates/native-gui-core/src/displays.rs` (CAP-005 / B-158 display metrics baseline), `crates/native-gui-core/src/ui.rs`,
  `crates/native-gui-core/src/events.rs` (`UiEvent::DisplayChanged`), `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-win32/src/lib.rs`,
  `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui-mock/src/lib.rs`,
  `docs/audits/wxwidgets-sample-audit.md` (`display`), `docs/reference/architecture.md` (coordinate-space
  invariants), `docs/decisions/cap-016-diagnostics-crash-reporting-contract.md` (sibling contract format).

---

## 1. Problem statement

Modern desktop workstations routinely connect multiple displays with heterogeneous pixel densities
and scaling factors (e.g., a 14-inch 4K laptop panel at 200% scale paired with a 27-inch 1440p
desktop monitor at 100% or 125% scale). 

In `native-gui`, CAP-005 (B-158) laid the foundation by providing basic display enumeration,
bounding boxes, work areas, and a global `UiEvent::DisplayChanged` event. However, three critical
operational problems remain unaddressed:

1. **Per-window display affinity and scale factor.** A desktop application may have multiple
   top-level windows open simultaneously, or dialogs spawned from main windows. Each window resides
   on a specific display (or intersects several) and must render with the scale factor of that
   display. Today, there is no way to query which display a specific window occupies or what scale
   factor applies to a particular window.
2. **Per-monitor DPI transitions (`WM_DPICHANGED` / scale transitions).** When a user drags a window
   from a 100% display to a 200% display, or when OS display settings change dynamically, the window
   crosses a DPI boundary. On Windows (`PerMonitorV2`), the OS passes a suggested window rectangle
   (`LPRECT lParam`) ensuring seamless visual continuity; on GTK4 and Cocoa, backing scale factor
   notifications trigger surface resize. Without a defined contract, windows either render blurry
   (bitmap stretched), jitter uncontrollably during drag, or fail to recompute Taffy layout.
3. **Logical DIPs vs. physical pixel coordinate space.** Layout algorithms (Taffy) operate in
   device-independent pixels (logical DIPs at 96 DPI), whereas native window creation, monitor bounds,
   and mouse pointer events often interface with physical pixels. A clear, explicit coordinate
   transformation contract is required to eliminate off-by-one gaps and multi-monitor placement bugs.

This contract formalizes:
- The coordinate-space transformation boundary between logical DIPs and physical pixels.
- The `MultiMonitorCapabilities` query and typed refusal gates.
- Window-to-display query and placement APIs (`Ui::window_display`, `Ui::move_window_to_display`).
- The `UiEvent::WindowDpiChanged` lifecycle event and suggested-rect application rules.
- Deterministic multi-monitor and mixed-DPI topology fixtures in `MockBackend`.

---

## 2. Source audit — what exists today (verified symbols)

| Subsystem / Symbol | Exists Today | File / Location | Notes |
|---|---|---|---|
| `DisplayRect` | Yes | `crates/native-gui-core/src/displays.rs:24` | Physical-pixel rect (`x`, `y`, `width`, `height`, `contains`, `contains_rect`) |
| `DisplayInfo` | Yes | `crates/native-gui-core/src/displays.rs:78` | Metrics (`id`, `name`, `bounds`, `work_area`, `scale_factor`, `primary`, `dpi()`) |
| `DisplayCapabilities` | Yes | `crates/native-gui-core/src/displays.rs:122` | Basic flags: `enumeration: bool`, `dpi_change_events: bool` |
| `Backend::displays` | Yes | `crates/native-gui-core/src/ui.rs:528` | Enumerates connected displays |
| `Backend::primary_display` | Yes | `crates/native-gui-core/src/ui.rs:534` | Reports the primary display |
| `UiEvent::DisplayChanged` | Yes | `crates/native-gui-core/src/events.rs:62` | Carries fresh `DisplayInfo`, but is global (not window-scoped) |
| Win32 Display Implementation | Yes | `crates/native-gui-win32/src/lib.rs:1363` | `EnumDisplayMonitors`, `GetMonitorInfoW`, `GetDpiForMonitor`, `WM_DPICHANGED` |
| GTK Display Implementation | Yes | `crates/native-gui-gtk/src/lib.rs:721` | `gdk::Display::monitors()`, scale factor retrieval |
| Cocoa Display Implementation | Stub/Basic | `crates/native-gui-cocoa/src/lib.rs` | `NSScreen.screens` querying |
| Mock Display Fixture | Yes | `crates/native-gui-mock/src/lib.rs:810` | `set_displays`, `set_display_capabilities`, `inject_display_change` |

### Existing gaps

1. **No per-window display lookup:** `Backend` has no `window_display(window_id: WidgetId) -> GuiResult<DisplayInfo>`. Callers cannot determine which monitor a window is currently on.
2. **No window repositioning across displays:** There is no portable primitive to position a window on a non-primary display (e.g. `center_on(display_id)` or `fit_work_area(display_id)`).
3. **No window DPI transition event:** `UiEvent::DisplayChanged` is dispatched globally without indicating *which* window crossed a monitor boundary or what suggested bounds the OS supplied.
4. **Pointer-coordinate normalization (shared contract landed in B-526):** Before `Ui` returns a `PointerDown`, `PointerMove`, or `PointerUp` from `wait_event`/`poll_event`, the shared core divides the backend-provided `x` and `y` by `max(Backend::widget_scale_factor(widget_id), 1.0)`. Applications therefore receive widget-local logical pixels at the 96-DPI baseline; factors below `1.0` are identity, not an up-scaling path. `Backend::widget_scale_factor` defaults to `1.0`, so a lane that does not report physical-pixel input remains unchanged. `Ui::logical_pointer_projection` is still available for raw positions that did not come through a `UiEvent`; do not apply it to event coordinates, which would divide them twice. Native-lane conformance and host-gated evidence remain under B-1020; the shared conversion alone does not establish native parity.

---

## 3. Contract vocabulary (proposed)

Shared vocabulary in `crates/native-gui-core/src/displays.rs` (or re-exported from `crates/native-gui-core/src/lib.rs`):

```rust
/// Detailed capabilities for multi-monitor and per-monitor DPI handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MultiMonitorCapabilities {
    /// Backend supports Per-Monitor DPI v2 awareness (per-window dynamic scaling).
    pub per_monitor_dpi: bool,
    /// Backend emits `WindowDpiChanged` with valid suggested bounds.
    pub dynamic_dpi_transitions: bool,
    /// Backend can report which display a specific window is on.
    pub per_window_display_query: bool,
    /// Backend can move and scale a window to a target display.
    pub cross_display_positioning: bool,
    /// Backend supports fractional scaling (e.g. 1.25, 1.5, 1.75).
    pub fractional_scaling: bool,
}

/// Target placement when moving a window to a specific display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPlacement {
    /// Centers the window within the display's usable work area.
    Center,
    /// Places the window at the top-left of the display's usable work area.
    TopLeft,
    /// Preserves relative proportional offset within the old display's work area.
    PreserveRelativeOffset,
    /// Clamps the window's current dimensions to fit entirely within the target work area.
    FitWorkArea,
}

/// Coordinate units for explicit conversions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateSpace {
    /// Logical Device-Independent Pixels (96 DPI baseline).
    LogicalDips,
    /// Device physical pixels.
    PhysicalPixels,
}

/// Payload for per-window DPI transition notifications.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowDpiChangedPayload {
    /// The window that crossed a display/DPI boundary.
    pub window_id: WidgetId,
    /// Previous scale factor (e.g. 1.0).
    pub old_scale_factor: f64,
    /// New scale factor (e.g. 2.0).
    pub new_scale_factor: f64,
    /// New effective DPI (e.g. 192).
    pub new_dpi: u32,
    /// Suggested physical window bounds supplied by the platform (e.g. Win32 WM_DPICHANGED rect).
    pub suggested_bounds: DisplayRect,
    /// Display ID of the target display.
    pub target_display_id: u32,
}
```

### Event addition

Extend `UiEvent` in `crates/native-gui-core/src/events.rs`:

```rust
pub enum UiEvent {
    // ... existing variants ...
    /// Emitted when a specific top-level window moves across displays with different DPIs,
    /// or when the display's scale factor changes dynamically.
    WindowDpiChanged(WindowDpiChangedPayload),
}
```

### Backend & Ui API extensions

```rust
// In Backend trait (crates/native-gui-core/src/ui.rs):
fn multi_monitor_capabilities(&self) -> MultiMonitorCapabilities {
    MultiMonitorCapabilities::default()
}

fn window_display(&self, window_id: WidgetId) -> GuiResult<DisplayInfo> {
    let _ = window_id;
    Err(GuiError::UnsupportedCapability("per_window_display_query".into()))
}

fn move_window_to_display(
    &mut self,
    window_id: WidgetId,
    display_id: u32,
    placement: DisplayPlacement,
) -> GuiResult<()> {
    let _ = (window_id, display_id, placement);
    Err(GuiError::UnsupportedCapability("cross_display_positioning".into()))
}

fn window_scale_factor(&self, window_id: WidgetId) -> GuiResult<f64> {
    let _ = window_id;
    Err(GuiError::UnsupportedCapability("per_monitor_dpi".into()))
}
```

### Typed refusal identifiers

| Identifier | Operation Refused |
|---|---|
| `"per_monitor_dpi"` | Querying per-window scale factor on a fixed-DPI system |
| `"dynamic_dpi_transitions"` | Subscribing to or expecting dynamic per-window DPI rect updates |
| `"per_window_display_query"` | Calling `window_display` on a backend that cannot locate windows |
| `"cross_display_positioning"`| Calling `move_window_to_display` on a backend without multi-head control |
| `"display_not_found"` | Targeting a display ID that does not exist in enumeration |

---

## 4. Capability specifications

### 4.1 Coordinate space invariant: logical DIPs vs. physical pixels

1. **Storage and layout in Logical DIPs.** All user-facing geometry in `WidgetSpec` (`size`,
   `position`), Taffy layout computation, and high-level drawing commands operate in
   **Logical Device-Independent Pixels (DIPs)** where `1 DIP = 1/96 inch`.
2. **Platform surface in Physical Pixels.** Native window coordinates (`CreateWindowExW`,
   `XMoveResizeWindow`, `NSWindow setFrame:`) and `DisplayRect` operate in **Physical Pixels**.
3. **Scaling transformation:**
   $$\text{Physical Pixels} = \text{round}(\text{Logical DIPs} \times \text{Scale Factor})$$
   $$\text{Logical DIPs} = \frac{\text{Physical Pixels}}{\text{Scale Factor}}$$
4. **Rounding rule.** Transformations must round half-up (`(v * scale + 0.5) as i32`). Gaps between
   adjacent container tiles must not occur due to inconsistent floor/ceiling operations.

### 4.2 Per-window display affinity (`window_display`)

- A top-level window belongs to the display that contains the largest portion of its client area.
- If a window is minimized or off-screen, `window_display` returns the display nearest to its last
  recorded coordinates.
- If called on a child widget (e.g. `Button`), the library walks up the parent hierarchy to locate
  the root `Window` before querying the backend.

### 4.3 Window DPI transition lifecycle (`WindowDpiChanged`)

When a window crosses between displays with differing scale factors:

1. **Platform signal received:**
   - **Win32:** Receives `WM_DPICHANGED`. `wParam` contains `HIWORD(wParam) = dpi_y`,
     `LOWORD(wParam) = dpi_x`. `lParam` contains `RECT*` with the OS-recommended new window rect.
   - **GTK4:** Surface scale notification (`notify::scale-factor`) or monitor leave/enter signal.
   - **Cocoa:** `NSWindowDidChangeBackingPropertiesNotification`.
2. **Backend event emission:** The backend constructs a `WindowDpiChangedPayload` and pushes
   `UiEvent::WindowDpiChanged`.
3. **Suggested bounds application:**
   - By default, the backend applies the suggested physical bounds (resizing and moving the native
     window) to avoid visual popping or clipping.
   - The application receives the event and may inspect `new_scale_factor` to adjust custom fonts
     or raster resources.
4. **Layout recomputation:** `Ui::dispatch_events` automatically triggers Taffy layout recomputation
   for the window's layout root upon processing `WindowDpiChanged`.

### 4.4 Cross-display window placement (`move_window_to_display`)

When moving window $W$ to display $D$ with placement $P$:

- **Verification:** The backend verifies that $D$ is in `Backend::displays()`. If missing, returns
  `Err(GuiError::UnsupportedCapability("display_not_found"))`.
- **Scaling:** If display $D$ has scale factor $S_D$ differing from current scale $S_{\text{curr}}$,
  the window's physical dimensions are scaled by $S_D / S_{\text{curr}}$.
- **Positioning:**
  - `Center`: Sets physical position to:
    $$x = D.\text{work\_area}.x + \frac{D.\text{work\_area}.\text{width} - W.\text{width}}{2}$$
    $$y = D.\text{work\_area}.y + \frac{D.\text{work\_area}.\text{height} - W.\text{height}}{2}$$
  - `FitWorkArea`: If $W.\text{width} > D.\text{work\_area}.\text{width}$, clamps width to
    $D.\text{work\_area}.\text{width}$; clamps position to ensure the window is fully within the work area.

### 4.5 Integration with stock art and Canvas

- **Stock art (CAP-004 / B-232):** Icon resolution checks the window's current display scale factor
  to pick `@1x`, `@1.5x`, or `@2x` asset variants.
- **Canvas (B-118 / B-120):** Retained canvas rendering passes the window's current DPI scale to the
  drawing rasterizer so vector lines and text remain crisp without blurriness.

---

## 5. Per-backend support matrix

| Capability | Mock | Windows (Win32) | Linux (GTK4) | macOS (Cocoa) |
|---|---|---|---|---|
| `per_monitor_dpi` | Supported (synthetic) | Supported (`PerMonitorV2`) | Supported (GDK Surface) | Supported (Retina backing) |
| `dynamic_dpi_transitions` | Supported (injected) | Supported (`WM_DPICHANGED`) | Supported (surface notify) | Supported (backing notify) |
| `per_window_display_query`| Supported (map-backed) | Supported (`MonitorFromWindow`) | Supported (`GdkMonitor`) | Supported (`NSWindow.screen`) |
| `cross_display_positioning`| Supported (simulated) | Supported (`SetWindowPos`) | Supported (`gdk_toplevel_present`) | Supported (`setFrame:display:`) |
| `fractional_scaling` | Supported (any `f64`) | Supported (1.25, 1.5, 1.75) | Gated (Wayland fractional / X11 int) | Gated (Points scaled by integer/subpixel) |

---

## 6. Honesty rules and error contract

1. **No silent scaling fallback.** If a platform runs in system-DPI fallback mode (bitmap scaling
   enforced by the OS), `per_monitor_dpi` MUST report `false`.
2. **Work area clamping.** A window moved via `move_window_to_display` must never be placed
   off-screen or beneath the Windows taskbar / macOS menu bar. Coordinates must be clamped against
   `work_area`, not total `bounds`.
3. **No negative or zero scale factors.** Scale factors must be strictly positive finite numbers
   ($\ge 0.5$). Any injection or setting below $0.5$ must be rejected with `GuiError::InvalidValue`.
4. **Mock determinism.** `MockBackend` must support arbitrary display topologies (e.g. dual monitor,
   stacked monitor, disjoint coordinates) and allow scripted injection of DPI change events with
   deterministic verification.

---

## 7. Implementation plan (Mock first)

- **Phase 1: Vocabulary & Mock Fixture (pure Rust):**
  - Add `MultiMonitorCapabilities`, `DisplayPlacement`, `CoordinateSpace`, and
    `WindowDpiChangedPayload` to `crates/native-gui-core/src/displays.rs`.
  - Add `UiEvent::WindowDpiChanged` to `crates/native-gui-core/src/events.rs`.
  - Add `multi_monitor_capabilities`, `window_display`, `move_window_to_display`, and
    `window_scale_factor` to `Backend` in `crates/native-gui-core/src/ui.rs`.
  - Implement full simulation in `MockBackend` (`set_window_display`, `inject_window_dpi_change`).
  - Unit tests verifying coordinate transformations, work area clamping, and event routing.
- **Phase 2: Win32 Native Backend:**
  - Verify manifest declares `<dpiAwareness>PerMonitorV2, PerMonitor</dpiAwareness>`.
  - Wire `MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)` in `window_display`.
  - Handle `WM_DPICHANGED`: extract `wParam` DPI and `lParam` suggested rect, update window position
    via `SetWindowPos`, and dispatch `WindowDpiChanged`.
  - Implement `move_window_to_display` with `SetWindowPos` relative to target `MONITORINFO`.
- **Phase 3: Linux GTK4 Backend:**
  - Connect to `notify::scale-factor` on `GtkWindow`'s underlying `GdkSurface`.
  - Map `gdk::Display::monitor_at_surface` to `DisplayInfo`.
- **Phase 4: macOS Cocoa Backend:**
  - Observe `NSWindowDidChangeBackingPropertiesNotification`.
  - Query `[window screen]` and `[window backingScaleFactor]`.
- **Phase 5: Examples & Verification:**
  - Add multi-monitor sample (`gui_widget_multi_monitor` or update `gui_widget_display`).
  - Update `docs/reference/widget-reference.md`.

---

## 8. Acceptance criteria (traceable to B-169)

1. **Mock multi-display fixture:** `MockBackend` allows configuring $\ge 2$ displays with different
   scale factors (e.g. 1.0 and 2.0). Tests verify that moving a mock window to display 2 scales its
   logical size correctly and emits `WindowDpiChanged`.
2. **Window-to-display query:** `Ui::window_display(win_id)` returns the exact display housing the
   window on Windows (`MonitorFromWindow`), Linux, and macOS.
3. **DPI transition suggested bounds:** Handling `WindowDpiChanged` applies the OS-suggested rect
   without window creep or visual tearing.
4. **Coordinate conversions:** Pure unit tests demonstrate reversible DIP-to-physical conversions
   for scale factors `1.0`, `1.25`, `1.5`, and `2.0`.
5. **Work area containment:** Placing a window with `DisplayPlacement::Center` or `TopLeft` keeps
   all four corners within the target display's `work_area`.

---

## 9. Boundaries (explicitly out of scope)

- **OS display mode switching:** Setting display resolution, color depth, or refresh rates is out
  of scope for a GUI application library.
- **Virtual desktop / workspace management:** macOS Spaces, Windows Virtual Desktops, and Linux
  workspace switching are window-manager concerns not managed by this contract.
- **Direct color calibration / ICC profiles:** Color management is deferred to advanced Canvas /
  drawing pipeline specifications.

---

## 10. Open questions and risks

1. **Fractional scaling on Linux Wayland:** Wayland protocol `wp_fractional_scale_v1` is evolving
   across compositors (GNOME vs. KDE). GTK4 abstracts some differences, but fractional scaling
   may report integer scale factors with buffer scaling on older compositors. The contract gates
   `fractional_scaling` honestly to reflect this.
2. **Win32 non-client area scaling:** Under `PerMonitorV2`, Windows automatically scales title bars
   and scroll bars. If an application custom-draws non-client areas, it must listen to
   `WM_GETDPISCALEDSIZE`. native-gui uses standard native title bars, mitigating this risk.
3. **Cross-monitor drag latency:** During an interactive user drag between monitors, Windows sends
   `WM_DPICHANGED` only *after* the window's midpoint crosses the boundary. The contract relies on
   the OS's timing rather than attempting intermediate custom scaling during drag.
