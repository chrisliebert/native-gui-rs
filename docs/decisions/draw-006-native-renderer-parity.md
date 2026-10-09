# DRAW-006 Decision: Native Baseline Renderer Parity

- **Backlog row:** B-124 (DRAW-006), Lane L3 (draw-renderer-parity) of the 2026-09-30 concurrent backlog wave.
- **Status:** **Accepted — Normative Decision Contract.** Defines the cross-backend rendering pipeline, retained scene lifecycle, damage clipping, coordinate systems, fault containment, and conformance test suite for native `WidgetKind::Canvas` surfaces.
- **Date:** 2026-09-30
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Backend behavior, Phase 1, Renderer Strategy).
  - `docs/quality/test-plan.md` (L3 Canvas lifecycle and robustness gates).
  - `docs/design/canvas-api-rfc.md` (DRAW-002: Scene model, 96-DPI DIPs, coordinate system, capability tiers).
  - `docs/decisions/draw-004-canvas-recorder-core.md` (DRAW-004: Display list, geometry, Paint, StrokeStyle, Affine, canonical lowering).
  - `docs/decisions/draw-005-win32-modern-renderer.md` (DRAW-005: Win32 Direct2D 1.1 + DirectWrite + WIC, device loss recovery).
  - `docs/decisions/draw-007-typed-canvas-image-resources.md` (DRAW-007: CanvasImageId, source/dest rects, texture caching).
  - `docs/decisions/draw-008-portable-canvas-text-layout.md` (DRAW-008: FontDescriptor, TextLayoutSpec, Pango/DirectWrite/Core Text).
  - `docs/decisions/draw-009-canvas-damage-scheduling.md` (DRAW-009: CanvasDamage, invalidation coalescing, performance budgets).
  - `docs/decisions/draw-010-target-independent-rendering.md` (DRAW-010: Exporter architecture, offscreen rendering).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`.

---

## 1. Executive Summary & Problem Statement

The Native GUI drawing model is strictly **retained** and **backend-agnostic**. Applications do not paint imperatively inside OS expose callbacks. Instead, the application records vector commands into an immutable `CanvasScene` via `CanvasRecorder` on the UI thread (DRAW-004). The scene is submitted to the library via `Ui::set_canvas_scene`.

This document establishes the **normative execution contract** that every native backend must honor when rendering a retained `CanvasScene`:

1. **Native Parity Across Desktop Targets:**
   The portable display-list command stream must render with visual and topological equivalence across:
   - **Win32:** Hardware-accelerated Direct2D 1.1 + DirectWrite + WIC (per DRAW-005).
   - **Linux:** GTK4 `GtkDrawingArea` + Cairo 2D vector context + Pango text layout.
   - **macOS:** AppKit `NSView` (`NativeGuiCanvasView`) + Quartz 2D Core Graphics (`CGContextRef`) + Core Text (`CTFramesetterRef` / `CTLineRef`).
   - **Headless / Test:** `MockBackend` reference command verification and `tiny-skia` deterministic reference rasterization.

2. **Inversion-of-Control Elimination (Zero Paint Callbacks):**
   Classic desktop GUI toolkits (wxWidgets `EVT_PAINT`, Win32 raw `WM_PAINT`, Qt `paintEvent`) invert control by invoking user callbacks during the OS paint pass. In modern composited window managers (Windows DWM, Wayland compositors, macOS WindowServer), executing application code inside paint handlers triggers re-entrancy bugs, synchronization deadlocks, missed damage regions, layout recalculation thrashing, and dropped frames. native-gui eliminates paint callbacks entirely: the OS paint pass consumes only pre-validated, immutable retained scene data.

3. **Pixel-Perfect Alignment and Coordinate Guarantees:**
   All public drawing extents, path coordinates, and pointer input events operate in **96-DPI Device-Independent Pixels (DIPs)**. Vector geometry, clipping boundaries, and pointer hit-testing must maintain sub-pixel mathematical alignment across fractional display scaling (100%, 125%, 150%, 175%, 200%, 250%, 300%).

4. **Fault Containment & Robust Teardown:**
   Native drawing operates under strict FFI boundaries. GPU context loss (`D2DERR_RECREATE_TARGET`), out-of-memory states, and Rust panics must be contained without crashing the host process or corrupting the windowing event loop. Removing a Canvas widget via `Ui::remove` must release 100% of allocated GPU textures, device contexts, window handles, and cached fonts deterministically.

---

## 2. Cross-Backend Renderer Mapping

Each backend implements the canonical `CanvasCommand` stream defined in DRAW-004. The table below specifies the normative mapping from portable display-list primitives to the corresponding native platform API calls:

| Display-List Operation | Win32 (Direct2D 1.1 + DirectWrite) | Linux GTK4 (Cairo + Pango) | macOS (Quartz 2D + Core Text) | MockBackend / Reference |
|---|---|---|---|---|
| **Render Target Creation** | `ID2D1Factory1::CreateHwndRenderTarget` (D2D HWND target) | `gtk::DrawingArea::set_draw_func` (`cairo::Context`) | `NSView::drawRect:` (`NSGraphicsContext::currentContext().cg_context()`) | `MockCanvasState` command recorder & `tiny-skia::Pixmap` |
| **DIP to Physical Scaling** | `target.SetDpi(dpi, dpi)` or scale transform matrix | `cairo_scale(cr, scale, scale)` from GDK surface scale | Native Quartz points (1 pt = 1 DIP at 96 DPI normalized); `CGContextScaleCTM` | Invariant 1:1 DIP math; pixel pixmap scaled by monitor factor |
| **Clear Surface** | `target.Clear(Some(&D2D1_COLOR_F))` | `cairo_set_operator(CLEAR)`, `cairo_paint`, reset operator | `CGContextClearRect(ctx, bounds)` | Sets mock background color; clears pixel buffer |
| **Solid Fill** | `ID2D1SolidColorBrush` + `target.Fill*` | `cairo_set_source_rgba` + `cairo_fill` | `CGContextSetRGBFillColor` + `CGContextFill*` | Records fill command & evaluates bounding box |
| **Linear Gradient** | `ID2D1LinearGradientBrush` (multi-stop) | `cairo_pattern_create_linear` + `cairo_pattern_add_color_stop_rgba` | `CGGradientCreateWithColorComponents` + `CGContextDrawLinearGradient` | Evaluates gradient math across bounding box |
| **Radial Gradient** | `ID2D1RadialGradientBrush` | `cairo_pattern_create_radial` | `CGContextDrawRadialGradient` | Evaluates radial math across bounding box |
| **Fill Rule** | `D2D1_FILL_MODE_WINDING` / `D2D1_FILL_MODE_ALTERNATE` | `cairo_set_fill_rule(WINDING / EVEN_ODD)` | `CGContextEOFillPath` vs `CGContextFillPath` | Sets fill rule in mock state |
| **Stroke Properties** | `ID2D1StrokeStyle1` (caps, joins, miter limit, dashes) | `cairo_set_line_cap`, `cairo_set_line_join`, `cairo_set_dash` | `CGContextSetLineCap`, `CGContextSetLineJoin`, `CGContextSetLineDash` | Records stroke attributes; calculates expanded stroke bounds |
| **Rect / RoundedRect** | `target.FillRectangle` / `target.FillRoundedRectangle` | `cairo_rectangle` / custom 4-arc rounded rect path | `CGContextFillRect` / `CGPathAddRoundedRect` | Records primitive bounds |
| **Path (Lines/Curves)** | `ID2D1PathGeometry` (`ID2D1GeometrySink`: line, quad, cubic) | `cairo_move_to`, `cairo_line_to`, `cairo_curve_to`, `cairo_close_path` | `CGPathMoveToPoint`, `CGPathAddLineToPoint`, `CGPathAddCurveToPoint` | Records path segments and path length |
| **Transform Hierarchy** | `target.SetTransform(&d2d_matrix)` | `cairo_transform(cr, &matrix)` | `CGContextConcatCTM(ctx, ctm)` | Tracks 3x2 affine transformation stack |
| **Save / Restore State** | `target.SaveDrawingState` / `target.RestoreDrawingState` | `cairo_save(cr)` / `cairo_restore(cr)` | `CGContextSaveGState(ctx)` / `CGContextRestoreGState(ctx)` | Push/pop state stack; enforces balance depth <= 64 |
| **Clip (Axis-Aligned)** | `target.PushAxisAlignedClip(&rect, ANTIALIASED)` / `PopAxisAlignedClip` | `cairo_rectangle` + `cairo_clip` | `CGContextClipToRect(ctx, rect)` | Intersects clipping rectangle with current clip |
| **Clip (Arbitrary Path)** | `target.PushLayer(&layer_params, ...)` / `PopLayer` | `cairo_append_path` + `cairo_clip` | `CGContextClip(ctx)` | Intersects path with current clip mask |
| **Text Layout** | DirectWrite `IDWriteTextLayout` + `target.DrawTextLayout` | Pango `pango_cairo_create_layout` + `pango_cairo_show_layout` | Core Text `CTFramesetterCreateWithAttributedString` + `CTFrameDraw` | Deterministic mock layout matching metrics oracle |
| **Image Resource** | WIC decode to `ID2D1Bitmap` + `target.DrawBitmap` (DRAW-007) | `gdk::Texture` / `cairo_image_surface_t` + `cairo_paint` | `CGImageRef` + `CGContextDrawImage` | Verifies image ID, dimensions, and source/dest rects |

---

## 3. Retained Scene Lifecycle & OS Expose Integration

### 3.1 Architectural Flow of a Paint Cycle

The diagram below illustrates the strict separation between the asynchronous application mutation thread and the synchronous OS paint cycle:

```mermaid
sequenceDiagram
    autonumber
    participant App as Application Code
    participant Ui as Ui Engine (Thread 0)
    participant Spec as WidgetSpec (Canvas)
    participant Backend as Native Backend
    participant OS as OS Compositor (DWM / Wayland / Quartz)

    Note over App,Ui: Phase 1: Recording & Submission
    App->>Ui: CanvasRecorder::record(|rec| { ... })
    Ui->>Spec: Stores Arc<CanvasScene>
    Ui->>Backend: set_canvas_scene(widget_id, scene)
    Backend->>Backend: Stores Arc<CanvasScene> in Canvas Native State
    Backend->>OS: Invalidate Rect (queue_draw / InvalidateRect / setNeedsDisplay)

    Note over OS,Backend: Phase 2: OS Asynchronous Paint Dispatch
    OS->>Backend: Expose Event (WM_PAINT / draw_func / drawRect:)
    critical Paint Execution (Zero Application Callbacks)
        Backend->>Backend: Query Damage Clip Rect
        Backend->>Backend: Setup Render Target & Set High-DPI Transform
        Backend->>Backend: Intersect Canvas Clip with Window Bounds
        Backend->>Backend: Replay Display-List Commands
        Backend->>Backend: EndDraw / Flush / Commit Backing Store
    end
    Backend-->>OS: Frame Complete
```

### 3.2 Paint Lifecycle Invariants

1. **Zero User Callbacks During Expose:**
   Under no circumstances shall the native backend trigger an event handler, closure, or state mutation while inside an OS paint callback (`WM_PAINT`, `GtkDrawingArea` draw function, or `NSView::drawRect:`). All application logic executes outside the paint loop.
2. **Deterministic Replay Guarantee:**
   If a Canvas scene is repainted multiple times without scene replacement (e.g. Due to window dragging, occlusion uncover, or system menu popups), the backend must replay the exact same display-list commands resulting in identical pixel output.
3. **Occlusion and Minimization Survival:**
   When a window is minimized, hidden behind another window, or moved to another virtual desktop, the underlying `Arc<CanvasScene>` and associated device-independent resources must remain resident in memory. Upon un-minimizing or uncovering the window, the Canvas must redraw immediately without requiring the application to re-submit the scene.
4. **Stale-Band-Free Live Resize:**
   During interactive window resizing (e.g. User dragging window corner or edge):
   - The Canvas viewport allocation updates synchronously.
   - The native render target must be resized immediately prior to rendering (`ID2D1HwndRenderTarget::Resize`, `cairo_matrix` adjustment, or `NSView` layout pass).
   - Incomplete, stretched, or black unpainted bands ("stale bands") are strictly forbidden. The Canvas background must clear and the retained scene must clip cleanly to the newly allocated viewport rectangle.

---

## 4. Damage Clipping & Invalidation Scheduling

### 4.1 Invalidation Translation

Applications request repaints either by submitting a new scene via `Ui::set_canvas_scene` or by calling `Ui::invalidate_canvas(widget_id, damage)` (DRAW-009). The backend maps logical damage requests to platform-native dirty regions:

```rust
pub enum CanvasDamage {
    Full,
    Rect(Rect),
}
```

- **Win32:**
  - `CanvasDamage::Full` calls `InvalidateRect(hwnd, None, FALSE)`.
  - `CanvasDamage::Rect(r)` transforms the DIP rectangle to physical pixel `RECT` using the monitor scale factor:
    $$\text{left} = \lfloor r.x \times \text{scale} \rfloor, \quad \text{top} = \lfloor r.y \times \text{scale} \rfloor$$
    $$\text{right} = \lceil (r.x + r.width) \times \text{scale} \rceil, \quad \text{bottom} = \lceil (r.y + r.height) \times \text{scale} \rceil$$
    and calls `InvalidateRect(hwnd, Some(&rect), FALSE)`. `bErase = FALSE` ensures background erase is handled exclusively by Direct2D, eliminating Win32 GDI flicker.
- **GTK4:**
  - `CanvasDamage::Full` calls `widget.queue_draw()`.
  - `CanvasDamage::Rect(r)` calls `widget.queue_draw_area(r.x as i32, r.y as i32, r.width as i32, r.height as i32)`.
- **macOS (Cocoa):**
  - `CanvasDamage::Full` calls `[view setNeedsDisplay:YES]`.
  - `CanvasDamage::Rect(r)` translates DIP rect to Cocoa `NSRect` (handling flipped coordinate bounds) and calls `[view setNeedsDisplayInRect:ns_rect]`.
- **MockBackend:**
  - Records dirty rect history and verifies damage coalescing across test steps.

### 4.2 Damage Coalescing & Viewport Clipping

1. **Event-Loop Invalidation Coalescing:**
   Multiple calls to `invalidate_canvas` or `set_canvas_scene` within a single UI event turn must coalesce into a single OS expose pass. The resulting dirty region is the bounding union of all individual damage rectangles:
   $$\text{Damage}_{\text{combined}} = \text{Damage}_A \cup \text{Damage}_B$$
   If any request specifies `CanvasDamage::Full`, the combined damage collapses to `CanvasDamage::Full`.
2. **Dirty Rect Intersection:**
   During the OS paint pass, the backend retrieves the OS damage region (`PAINTSTRUCT.rcPaint` on Win32, `cairo_clip_extents` on GTK4, `dirtyRect` in `drawRect:` on Cocoa) and intersects it with the Canvas bounds. Primitives completely outside this intersection may be skipped by early bounding-box culling.
3. **Viewport Boundary Enclosure:**
   The native backend must automatically apply an outer scissor clip matching the Canvas widget's layout allocation. Primitives or paths drawn with negative coordinates or extents exceeding the Canvas logical width and height must never bleed into sibling widgets or parent containers.

---

## 5. Coordinate Systems, High-DPI Scaling & Pointer Alignment

### 5.1 The 96-DPI DIP Standard

All coordinates, sizes, thicknesses, radii, and font sizes in Native GUI are expressed in **Device-Independent Pixels (DIPs)** where:
$$1 \text{ DIP} = \frac{1}{96} \text{ inch}$$

At 100% display scaling (standard density), 1 DIP corresponds to exactly 1.0 physical device pixel.

### 5.2 Native Platform High-DPI Mapping

| Platform | System Scale Metric | DPI Mapping Formula | Coordinate Flip / Origin |
|---|---|---|---|
| **Win32** | `GetDpiForWindow(hwnd)` | $\text{scale} = \frac{\text{dpi}}{96.0}$. Handled natively by Direct2D via `target.SetDpi(dpi, dpi)` or explicit transform scaling. | Origin `(0.0, 0.0)` at top-left. $Y$ increases downward. Direct2D standard. |
| **GTK4** | `widget.scale_factor()` or `gdk_surface_get_scale_factor()` | Cairo context defaults to 1.0; backend applies `cairo_scale(cr, scale, scale)` or respects GTK4 compositor scaling. | Origin `(0.0, 0.0)` at top-left. $Y$ increases downward. Cairo standard. |
| **Cocoa** | `window.backingScaleFactor` | Quartz 2D operates in points. AppKit points equal DIPs (1 pt = 1 DIP). Backing store scales automatically. | Origin is natively bottom-left. `NativeGuiCanvasView` overrides `isFlipped -> YES` so `(0.0, 0.0)` is top-left and $Y$ increases downward. |

### 5.3 Anti-Aliased Sub-Pixel Positioning

All vector coordinates are floating-point values (`f32`). Native renderers must configure anti-aliasing to ensure smooth vector strokes at non-integer boundaries:
- **Win32:** `target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)`. Text uses `D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE` or `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`.
- **GTK4:** Cairo default `CAIRO_ANTIALIAS_DEFAULT` or `CAIRO_ANTIALIAS_SUBPIXEL`.
- **Cocoa:** `CGContextSetAllowsAntialiasing(ctx, true)` and `CGContextSetShouldAntialias(ctx, true)`.

### 5.4 Pointer Input and Vector Geometry Alignment Invariant

To guarantee precise interactivity (e.g. Clicking a vector button, dragging a Bezier control handle, or selecting a CAD shape), **pointer input coordinates and drawn geometry must share the exact same DIP coordinate space**:

$$\text{Distance}(\text{PointerEvent}(x, y), \text{GeometryAnchor}(x, y)) \equiv 0.0 \text{ DIP}$$

```mermaid
flowchart LR
    subgraph PointerInput [OS Pointer Input]
        WinMsg[WM_MOUSEMOVE / LBUTTONDOWN]
        GtkMotion[GtkGestureClick / Motion]
        CocoaEvent[NSEvent mouseMoved / mouseDown]
    end

    subgraph Normalization [Native Backend Translation]
        ScaleDiv[Divide by Monitor DPI Scale Factor]
        OriginShift[Subtract Canvas Top-Left Window Offset]
    end

    subgraph SharedEvent [UiEvent Dispatch]
        UiEvt["UiEvent::PointerDown { widget_id, x: f32, y: f32 } (DIPs)"]
    end

    subgraph CanvasGeometry [Retained Canvas Scene]
        DrawnNode["CanvasCommand::FillRect { rect: (x, y, w, h) } (DIPs)"]
    end

    PointerInput --> Normalization
    Normalization --> SharedEvent
    SharedEvent -.->|Exact Coordinate Match| CanvasGeometry
```

**Normative Rule:** If an application draws a 10x10 DIP rectangle at `(100.0, 100.0)`, and the user clicks the cursor in the center of that visual rectangle, the resulting `UiEvent::PointerDown` must deliver `x` in $[100.0, 110.0]$ and `y` in $[100.0, 110.0]$, across all platforms, multi-monitor topologies, and fractional scaling values (125%, 150%, 200%).

---

## 6. Robustness, Fault Containment & Teardown

### 6.1 FFI Panic Containment

All OS callback entry points (`window_proc` on Win32, GTK drawing-area callbacks, and Cocoa Objective-C method dispatches) represent strict C ABI boundaries. In Rust, an unwinding panic that crosses a `pub extern "C"` or `pub extern "system"` boundary results in an immediate, uncatchable process abort (`fatal runtime error: Rust panics must be configured to abort or cannot unwind across foreign exceptions`).

To prevent process termination due to transient rendering faults:
1. Every native paint callback must wrap the display-list replay loop in `std::panic::catch_unwind`:
   ```rust
   let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
       replay_canvas_scene(target, &scene);
   }));
   if let Err(payload) = result {
       // Log error and emit diagnostic event; do not re-panic across FFI
       emit_canvas_render_failed(widget_id, "Panic inside native paint replay");
   }
   ```
2. Any unhandled rendering error (e.g. Direct2D HRESULT failure, Cairo status error, out-of-memory bitmap allocation) must fail gracefully, log a diagnostic, and emit a typed `UiEvent::CanvasRenderFailed { widget_id, message }` rather than crashing the UI event loop.

### 6.2 Win32 Device-Loss Recovery Protocol

On Windows, GPU driver updates, monitor power state transitions, or hardware resets cause Direct3D/Direct2D devices to become invalid. The render target returns error `D2DERR_RECREATE_TARGET` (`0x8899000C`) during `EndDraw()`.

When `D2DERR_RECREATE_TARGET` is received:
1. **Discard Device-Dependent Resources:**
   The backend immediately destroys its `ID2D1HwndRenderTarget`, solid-color brushes, gradient brushes, and GPU bitmap textures for all affected Canvas widgets.
2. **Preserve Device-Independent State:**
   The `ID2D1Factory1`, `IDWriteFactory`, DirectWrite text layouts, path geometries, and retained `Arc<CanvasScene>` remain intact in memory.
3. **Re-instantiate Render Target on Next Expose:**
   On the subsequent `WM_PAINT` message, the backend detects the absent render target, recreates it from the shared `ID2D1Factory1`, and re-renders the retained scene without requiring application intervention or dropping state.

### 6.3 GDI Fallback Boundary Policy

In accordance with DRAW-005:
1. Direct2D 1.1 + DirectWrite is the normative production renderer for Win32.
2. Double-buffered GDI is bounded strictly to legacy compatibility and headless fallback environments lacking Direct2D.
3. If GDI fallback is active, modern vector features (cubic Beziers, arbitrary dash patterns, path clipping, translucent alpha layers) must be approximated cleanly or logged; GDI limitations shall never dictate the portable specification or degrade non-GDI backends.

### 6.4 Deterministic Teardown on Canvas Removal

When a Canvas widget is removed from the UI hierarchy via `Ui::remove(canvas_id)`:
1. **Window / Control Destruction:**
   - Win32: `DestroyWindow(hwnd)` is called; window subclassing hooks and window properties (`NATIVE_GUI_CANVAS_SCENE`, `NATIVE_GUI_BG_BRUSH`) are removed.
   - GTK4: The `GtkDrawingArea` is unparented from its container; draw functions and gesture event controllers are detached and freed.
   - Cocoa: `[canvasView removeFromSuperview]` is invoked; delegate references are released.
2. **Resource Deallocation:**
   - All backend-held references to `Arc<CanvasScene>` and `Arc<CanvasSurface>` are dropped.
   - Cached native images (`ID2D1Bitmap`, `cairo_surface_t`, `CGImageRef`) tied to the canvas drop their reference counts.
   - All render targets, context handles, and OS brush/pen caches are freed immediately.
   - Zero resource leaks (GDI handles, HWNDs, Core Graphics contexts, GPU VRAM) shall occur upon widget removal.

---

## 7. MockBackend Reference Substrate

The `MockBackend` serves as the deterministic reference implementation and verification oracle for the native backends. It must track the following per-canvas state:

```rust
#[derive(Clone, Debug, Default)]
pub struct MockCanvasState {
    pub widget_id: WidgetId,
    pub current_scene: Option<CanvasScene>,
    pub revision: u64,
    pub invalidation_count: usize,
    pub last_damage: Option<CanvasDamage>,
    pub reported_viewport: Option<Size>,
    pub error_log: Vec<String>,
}
```

The Mock backend verifies:
1. **Display-List Command Lowering:** Inspects the parsed `CanvasCommand` stream for exact primitive ordering, coordinate validity, and attribute values.
2. **Damage Coalescing:** Confirms that multiple invalidations within an event turn correctly combine into a unified damage region.
3. **Resource Lifecycle Tracking:** Asserts that removing a canvas removes its entry from the canvas registry and drops all associated scene `Arc` references.
4. **L2 Reference Rasterization:** Integrates with `tiny-skia` offscreen rasterization to render display lists to software RGBA buffers for deterministic pixel assertions in CI.

---

## 8. Normative Conformance Matrix (DRW-001 .. DRW-015)

To guarantee native baseline parity, every backend (Win32, GTK4, Cocoa, and Mock) must satisfy all 15 normative conformance scenarios defined below:

| Test ID | Title | Description & Actions | Normative Assertion / Pass Criteria |
|---|---|---|---|
| **DRW-001** | Initial Expose & Render | Create Canvas with a retained scene containing rect, path, and text. Attach to window and call `ui.show()`. | Backend paints complete scene on initial expose. Zero application paint callbacks executed. Pixels match reference layout within visual tolerance. |
| **DRW-002** | Scene Replacement & Invalidation | Submit Scene A, trigger expose. Submit Scene B via `set_canvas_scene`. Pump event loop. | Backend queues redraw immediately. Previous scene replaced without leak. Only Scene B rendered on subsequent expose. |
| **DRW-003** | Damage Region Clipping | Call `ui.invalidate_canvas(id, CanvasDamage::Rect(r))`. Inspect native damage. | OS invalidation requested strictly for region `r`. Paint pass clips rendering to `r` without repainting the entire canvas. |
| **DRW-004** | Occlusion & Minimization Survival | Display Canvas. Minimize window or occlude with another window. Restore / uncover window. | Retained scene remains resident in memory. Canvas repaints instantly without requiring application to re-submit scene. |
| **DRW-005** | Live Resize Without Stale Bands | Interactively resize Canvas container from $400 \times 300$ to $600 \times 450$ in continuous steps. | Render target resizes synchronously. No unpainted black bars, stretched textures, or flicker observed during resize. |
| **DRW-006** | High-DPI Scaling & Sub-pixel Geometry | Render line strokes and vector paths with non-integer coordinates at 1.25x, 1.5x, and 2.0x DPI scale. | Vector geometry is scaled crisply using sub-pixel antialiasing. No blurry pixelation or jagged stair-stepping. |
| **DRW-007** | Pointer Input & Vector Hit-Test Alignment | Draw a $20 \times 20$ DIP box at $(150.0, 150.0)$. Simulate pointer click at $(160.0, 160.0)$ across 1x, 1.5x, and 2x DPI. | Delivered `UiEvent::PointerDown` reports coordinates $(160.0, 160.0) \pm 0.5$ DIPs. Perfect hit-test alignment with vector graphics. |
| **DRW-008** | Dynamic Monitor DPI Migration | Move window containing Canvas from a 96-DPI monitor (1.0x) to a high-DPI monitor (2.0x). | Backend processes `WM_DPICHANGED` / GDK scale change. Re-scales render target and vectors crisp at new DPI without application reload. |
| **DRW-009** | Win32 Device-Loss Recovery | Inject Direct2D device loss `D2DERR_RECREATE_TARGET` during active render on Win32. | Backend catches error, releases GPU brushes/targets, reconstructs target from `ID2D1Factory1`, and restores scene without crash. |
| **DRW-010** | FFI Panic Containment | Inject synthetic panic inside custom primitive or drawing filter inside native paint pass. | `catch_unwind` contains panic. Process does not abort across C ABI. `UiEvent::CanvasRenderFailed` emitted to event queue. |
| **DRW-011** | Multi-Canvas Isolation | Create two separate Canvas widgets in the same window with different retained scenes and transforms. | Both canvases render independently. Transform, clip, and brush states of Canvas 1 do not bleed into Canvas 2. |
| **DRW-012** | Teardown & Deterministic Resource Release | Create 50 canvases with complex scenes and image resources, then remove them all via `Ui::remove`. | All HWNDs, GtkDrawingAreas, NSViews, GPU brushes, textures, and memory allocations are released. Process handle count returns to baseline. |
| **DRW-013** | Transparent Background & Container Stacking | Create Canvas with no explicit background clear atop a colored parent container. | Canvas clear retains alpha transparency. Container background color shows through unpainted canvas regions without artifact. |
| **DRW-014** | Viewport Clipping Boundary | Submit scene containing shapes extending from $(-50.0, -50.0)$ to $(1000.0, 1000.0)$ on a $300 \times 200$ Canvas. | Output is strictly clipped to $[0.0, 300.0] \times [0.0, 200.0]$. No primitives bleed outside the Canvas widget bounds. |
| **DRW-015** | Zero Per-Repaint Heap Allocation | Expose and repaint a retained 1,000-command scene 100 times without scene replacement. | Memory profiling confirms zero heap allocations occurred during the paint loop. Display list is traversed by reference. |

---

## 9. Capability Reporting and Backward Compatibility

### 9.1 Capability Introspection

Canvas capabilities are queried through `Ui::canvas_capabilities(widget_id)`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanvasCapabilities {
    /// True if the backend supports modern floating-point display-list vector graphics.
    pub vector_display_list: bool,
    /// True if the backend supports partial damage invalidation (CanvasDamage::Rect).
    pub partial_damage: bool,
    /// True if hardware acceleration is active (e.g. Direct2D GPU vs WARP/software).
    pub hardware_accelerated: bool,
    /// True if native text layout supports advanced typography (OpenType/DirectWrite/Pango).
    pub advanced_typography: bool,
}
```

- Modern Win32 (Direct2D 1.1), GTK4 (Cairo/Pango), and Cocoa (Core Graphics/Core Text) report all capability flags as `true`.
- Legacy GDI fallback reports `vector_display_list: false`, `partial_damage: false`, `hardware_accelerated: false`, `advanced_typography: false`.

### 9.2 Deprecation Plan for Legacy Canvas Primitives

1. **Step 1 (DRAW-004):** The legacy `CanvasPrimitive` enum (`Rect`, `Line`, `Text`, `Image`) is marked `#[deprecated]`.
2. **Step 2 (DRAW-006):** Native backends lower modern `CanvasCommand` streams natively. A translation bridge converts legacy `CanvasPrimitive` lists into equivalent `CanvasCommand` vectors for backwards compatibility.
3. **Step 3 (DRAW-013):** All examples (`gui_widget_canvas`, `gui_wysiwyg_editor`) and tests migrate to `CanvasRecorder`. The legacy `CanvasPrimitive` enum is scheduled for complete removal prior to v1.0 release.

---

## 10. Implementation Sequence & Acceptance Gates

The implementation of DRAW-006 follows a phased verification schedule:

```mermaid
flowchart TD
    Phase1[Phase 1: Shared Mock & Headless Reference] --> Phase2[Phase 2: Linux GTK4 Cairo Engine]
    Phase2 --> Phase3[Phase 3: Win32 Direct2D 1.1 Engine]
    Phase3 --> Phase4[Phase 4: macOS Core Graphics Engine]
    Phase4 --> Phase5[Phase 5: L3 Conformance Suite DRW-001..DRW-015]

    subgraph Gates [Acceptance Gates]
        Gate1[Gate 1: Zero User Callbacks in OS Expose]
        Gate2[Gate 2: Perfect Pointer-Vector Alignment at 1x/1.5x/2x]
        Gate3[Gate 3: Win32 Device-Loss Recovery Green]
        Gate4[Gate 4: 15/15 Conformance Tests Pass]
    end

    Phase5 --> Gates
```

1. **Gate 1: Inversion-of-Control Elimination:** Verified by automated tests asserting no user closures or event handlers are called during simulated OS paint sweeps.
2. **Gate 2: Pointer-Vector Alignment:** Verified by automated hit-test suites across simulated 1.0x, 1.25x, 1.5x, and 2.0x scale factors.
3. **Gate 3: Device Loss & Robustness:** Win32 integration test injecting `D2DERR_RECREATE_TARGET` passes with zero dropped frames or crashes.
4. **Gate 4: Full Conformance Suite:** All 15 scenarios `DRW-001` through `DRW-015` pass cleanly on Mock, GTK4 (WSL/CI), Win32 (native), and Cocoa (macOS runner).
