# DRAW-006 Decision: Native Baseline Renderer Parity

- **Backlog row:** B-124 (DRAW-006), Lane L3 (draw-design-a) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Design contract landed 2026-09-28 — implementation pending.** This decision document defines the cross-backend parity specifications, native surface bindings, damage clipping, coordinate alignment, FFI panic safety, lifecycle teardown, and the L3 test suite across GTK4 Cairo, Win32 Direct2D, and Cocoa Core Graphics.
- **Sources read:** `docs/design/canvas-api-rfc.md` (B-120), `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Backend behavior, Phase 1, Testing Strategy), `docs/decisions/draw-004-canvas-recorder-core.md`, `docs/decisions/draw-005-win32-modern-renderer.md`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `docs/quality/test-plan.md` (L3 Canvas lifecycle).

---

## 1. Objective and Architectural Intent

DRAW-006 establishes the **native baseline renderer parity** contract for `WidgetKind::Canvas`.

The core principle of `native-gui` is that applications write UI logic once, using native OS controls everywhere. For custom 2D graphics, this requires that a single immutable `CanvasScene` (composed of canonical `CanvasCommand` display lists from DRAW-004) renders identically on:
- **Linux (GTK4):** Cairo 2D vector context (`cairo_t`) + Pango.
- **Windows (Win32):** Direct2D 1.1 hardware render target (`ID2D1HwndRenderTarget`) + DirectWrite + WIC (selected in DRAW-005).
- **macOS (Cocoa):** Flipped AppKit view (`NativeGuiCanvasView`) + Core Graphics (`CGContextRef`) + Core Text.
- **Headless / CI:** `MockBackend` per-canvas state tracking + software reference rasterizer (`tiny-skia`).

The native renderers act as pure replayers: they consume the display list during OS-driven paint passes, preserve retained scenes across system expose/minimize/resize events, respect damage regions, and contain all platform errors at FFI boundaries.

---

## 2. Native Surface Mappings and Coordinate Alignment

All coordinates in `CanvasCommand` are defined in **Device-Independent Pixels (DIPs)** at 96 DPI, with origin `(0.0, 0.0)` at the top-left corner.

```mermaid
flowchart LR
    A[CanvasScene Display List] --> B[GTK4 Cairo: top-left DIPs]
    A --> C[Win32 Direct2D: SetDpi 96/monitor DIPs]
    A --> D[Cocoa Core Graphics: isFlipped YES]
    B --> E[Consistent On-Screen Pixels]
    C --> E
    D --> E
```

### 2.1 Linux (GTK4 / Cairo)

- **Widget:** `gtk::DrawingArea`.
- **Paint Hook:** `gtk::DrawingArea::set_draw_func`. The callback receives `(&DrawingArea, &cairo::Context, width, height)`.
- **State Storage:** Retained in the widget state via `Rc<RefCell<GtkCanvasState>>`.
- **Coordinate System:** Cairo native coordinate system is top-left, matching the portable contract directly. Scale factor is applied via `cairo::Context::scale(scale, scale)`.
- **Background Policy:** GTK DrawingArea has a transparent default background (B-202 removed the legacy hardcoded white grid). If `CanvasCommand::Clear(color)` is present, Cairo executes `set_source_rgba` and `paint()`.
- **Invalidation:** Triggered via `gtk::prelude::WidgetExt::queue_draw(drawing_area)`.

### 2.2 Windows (Win32 / Direct2D)

- **Widget:** Backend-owned child window painted by the shared `window_proc` (`WM_PAINT`); no dedicated canvas window class is registered.
- **Paint Hook:** `WM_PAINT` message in `window_proc`.
  - Calls `BeginPaint(hwnd, &mut ps)`.
  - Binds or validates the `ID2D1HwndRenderTarget`.
  - Sets logical DPI: `target.SetDpi(dpi, dpi)`.
  - Replays `CanvasCommand` stream bounded by `ps.rcPaint`.
  - Calls `EndPaint(hwnd, &ps)`.
- **Flicker Elimination:** `WM_ERASEBKGND` returns `1` (bypasses default GDI erase). Direct2D draws all background pixels, preventing resize flicker.
- **State Storage:** Associated with the canvas `HWND` via `SetPropW(hwnd, "NATIVE_GUI_CANVAS_SCENE", ...)` and retained backend map.
- **Invalidation:** Triggered via `InvalidateRect(hwnd, &rect, FALSE)`.

### 2.3 macOS (Cocoa / Core Graphics)

- **Widget:** Runtime-declared `NSView` subclass: `NativeGuiCanvasView`.
- **Paint Hook:** `drawRect:(NSRect)dirtyRect` method override.
  - Extracts the active `CGContextRef` from `NSGraphicsContext.currentContext`.
  - **Flipped Coordinate Invariant:** `NativeGuiCanvasView` overrides `isFlipped -> BOOL` to return `YES`. This transforms AppKit's native bottom-left coordinate system into a top-left origin, aligning directly with Win32 and GTK without manual per-primitive Y-inversion math.
- **State Storage:** Thread-local canvas registry keyed by view pointer or `WidgetId`.
- **Invalidation:** Triggered via `[view setNeedsDisplayInRect:dirtyRect]`.

---

## 3. Native Damage Clipping and Replay Scheduling

### 3.1 Retained Scene Replay Invariant

The application submits a `CanvasScene` **only when scene content changes**. The native backend is responsible for retaining the scene and replaying it automatically for all subsequent OS expose events:
- Uncovering a previously occluded window.
- Restoring a minimized window.
- Moving a window between workspaces or virtual desktops.
- OS composition passes (DWM, Wayland compositor, macOS WindowServer).

Replay **never** invokes application code and **never** requires the application to rebuild or re-record the scene.

### 3.2 Clipping to Native Damage Regions

When a window is partially damaged (e.g., another window dragged across it), the OS provides a dirty rectangle or region. The native backend clips drawing to this region to avoid unnecessary rasterization:

| Backend | Native Damage API | Clipping Implementation |
|---|---|---|
| **GTK4 / Cairo** | `cairo_clip_extents(cr)` | `cr.rectangle(damage.x, damage.y, damage.w, damage.h); cr.clip();` |
| **Win32 / D2D** | `PAINTSTRUCT.rcPaint` | `target.PushAxisAlignedClip(&d2d_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);` followed by `target.PopAxisAlignedClip();` |
| **Cocoa / CG** | `dirtyRect` in `drawRect:` | `CGContextClipToRect(context, dirty_rect);` |

**Correctness Invariant:** Replaying an immutable scene with damage clipping applied **must produce byte-for-byte identical pixels** within the damage rect as an unclipped full render of that same region.

---

## 4. Resize and DPI Migration Invariants

### 4.1 Stale-Band-Free Resize

When a canvas is resized:
1. The widget layout allocation expands or shrinks.
2. The backend immediately paints the existing retained scene clipped to the new allocation.
3. The backend **must not** fill newly exposed areas with arbitrary solid colors or leave uninitialized memory bands.
4. If the scene content size is smaller than the new allocation, areas outside `content_size` render according to the canvas background policy (transparent or clear color).

### 4.2 DPI Migration and Pointer Coordinate Parity

1. When a window moves between displays with different scale factors (e.g., 100% $\to$ 200%):
   - The backend catches the platform DPI change (`WM_DPICHANGED` on Win32, monitor change on GTK4, `windowDidChangeBackingProperties:` on Cocoa).
   - Updates internal render target scale factor.
   - Emits `UiEvent::CanvasMetricsChanged { widget_id, metrics: CanvasMetrics { viewport, scale_factor } }`.
2. **Pointer Coordinate Parity:** Pointer events (`PointerDown`, `PointerMove`, `PointerUp`) must deliver coordinates $(x, y)$ in the exact same DIP unit and origin as drawing commands:
   $$\text{PointerEvent}(x, y) \equiv \text{CanvasPoint}(x, y)$$
   At 125%, 150%, and 200% scale, clicking at logical position $(100.0, 50.0)$ must hit geometry drawn at $(100.0, 50.0)$ on all backends.

---

## 5. FFI Boundary Safety and Panic Containment

Because paint operations are invoked directly by the host OS windowing loop across FFI C/ObjC callbacks, unhandled Rust panics unwinding across FFI cause process termination or undefined behavior.

### 5.1 Mandatory Panic Guards

Every native paint entry point must wrap rendering in `std::panic::catch_unwind`:

```rust
// Pattern required for all native canvas draw callbacks:
let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    renderer.paint_scene(scene, &damage);
}));

if let Err(panic_payload) = result {
    // 1. Log error with panic location
    eprintln!("[native-gui] Canvas render panicked: {:?}", panic_payload);

    // 2. Perform mandatory platform cleanup so OS doesn't hang in paint loop
    platform_cleanup_after_panic();

    // 3. Queue an asynchronous render failure event
    event_queue.push(UiEvent::CanvasRenderFailed {
        widget_id,
        message: "Canvas renderer caught an unhandled panic during paint".to_string(),
    });
}
```

### 5.2 Renderer Error Translation

If the native graphics subsystem encounters an error (e.g., Direct2D device loss `D2DERR_RECREATE_TARGET`, Cairo status `CAIRO_STATUS_NO_MEMORY`, or invalid shader compilation):
1. The error must be caught and handled internally if recoverable (e.g., device recreation).
2. If unrecoverable, it surfaces cleanly as `UiEvent::CanvasRenderFailed { widget_id, message }`.
3. The backend must never crash or panic the user's application loop.

---

## 6. Lifecycle and Teardown Rules

When a `WidgetKind::Canvas` is removed via `Ui::remove(canvas_id)`:
1. **Immediate Resource Release:**
   - GTK: Disconnect draw function, drop `Rc<RefCell<GtkCanvasState>>`.
   - Win32: Destroy window `HWND`, release `ID2D1HwndRenderTarget`, brushes, geometries, and reclaim the scene stored in the `NATIVE_GUI_CANVAS_SCENE` window property.
   - Cocoa: Remove `NativeGuiCanvasView` from superview, deregister from thread-local canvas map, release retained Core Graphics layer caches.
2. **Stale Message Safety:**
   - Any paint or mouse messages still in the OS message queue after `remove()` must be safely ignored (e.g., by verifying the widget still exists in the registry before attempting replay).

---

## 7. The L3 Native Baseline Test Suite

To prove native baseline parity before marking DRAW-006 implementation complete, all three native backends (GTK4, Win32, Cocoa) must pass the canonical L3 Canvas test suite (`MATRIX-001`, `MATRIX-002`, `MATRIX-003` in `docs/quality/testing-matrix.md`).

| Test Case | Acceptance Scenario | Verification Method |
|---|---|---|
| **L3-CANVAS-01: Initial Paint** | Create canvas with shapes, transforms, and gradients; show window. | Native surface captures expected geometry without missing primitives. |
| **L3-CANVAS-02: Replacement Repaint** | Call `Ui::set_canvas_scene` with a different scene. | Redraw occurs automatically without requiring window resize or user input. |
| **L3-CANVAS-03: Forced Invalidation** | Minimize then restore window, or obscure with another window. | Retained scene repaints automatically and identically. |
| **L3-CANVAS-04: Resize Invariant** | Resize canvas smoothly over 5 seconds. | No visual tearing, no unpainted background bands, correct viewport clipping. |
| **L3-CANVAS-05: DPI Migration** | Move window across 1.0x and 2.0x monitors. | Vectors scale crisply; `CanvasMetricsChanged` emits; hit-test coordinates match. |
| **L3-CANVAS-06: Damage Isolation** | Call `Ui::invalidate_canvas(id, CanvasDamage::Rect(r))`. | Pixels outside rect `r` remain undisturbed; dirty region matches full render. |
| **L3-CANVAS-07: Multi-Canvas Isolation** | Two distinct canvases in one window with different scenes. | Each canvas retains its own scene; updating one does not alter the other. |
| **L3-CANVAS-08: Stale-Message Safety** | Submit rapid updates, then immediately call `Ui::remove(canvas)`. | Queued paint messages discard cleanly without memory access violations. |
| **L3-CANVAS-09: Panic Containment** | Inject a panic or simulated driver loss during paint. | Process does not crash; `UiEvent::CanvasRenderFailed` is received by app. |

---

## 8. Summary of Backend Parity Matrix

| Feature | GTK4 Cairo | Win32 Direct2D | Cocoa Core Graphics | Mock Backend |
|---|---|---|---|---|
| Retained scene replay | `GtkDrawingArea` draw func | `WM_PAINT` on custom HWND | `NativeGuiCanvasView` `drawRect:` | Monotonic revision log |
| Coordinate origin | Top-left DIPs | Top-left DIPs (`SetDpi`) | Top-left (`isFlipped: YES`) | Top-left DIPs |
| Alpha blending | Cairo `set_source_rgba` | Direct2D Porter-Duff | Core Graphics alpha | Software blend |
| Curve primitives | Cairo quad/cubic Bezier | Direct2D Bezier sink | CGContextAddCurveToPoint | Segment list verification |
| Native clipping | Cairo clip rect/path | Direct2D AxisAligned/Layer | CGContextClipToRect/Path | Rect/path intersection |
| Gradient rendering | Cairo pattern linear/radial | D2D linear/radial brushes | CGGradient linear/radial | Parameter validation |
| Panic containment | `catch_unwind` in callback | `catch_unwind` in wndproc | `catch_unwind` in drawRect | Safe execution |
| Teardown safety | Clean drop | Window prop & COM release | View dealloc & map cleanup | Registry cleanup |
