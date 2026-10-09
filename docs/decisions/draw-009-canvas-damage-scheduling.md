# DRAW-009 Contract: Canvas Damage, Scheduling, and Performance

- **Backlog row:** B-127 (DRAW-009), lane L5 (draw-design-c) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (viewport/invalidation, Performance gates, Phase 3).
  - `docs/quality/test-plan.md` (Canvas performance and robustness gates, L3/L4 Canvas lifecycle).
  - `docs/design/canvas-api-rfc.md` (Section 3: Scene model and ownership; Section 9: Viewport, metrics, and invalidation; Section 10: Capability tiers; Section 13: Explicit non-goals; Superseding note for PA-101a raster surface).
  - `docs/backlog.md` (B-127, B-120, B-122, B-124, B-128, B-272).
  - `apps/native-gui-examples/examples/canvas_api_prototype.rs` (B-120/DRAW-002 prototype vocabulary: `CanvasScene`, `CanvasRecorder`, `Rect`, `Point`, `Size`, `Rgba8`).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`.

---

## 1. Problem Statement & Scope

In `native-gui`, drawing is retained on dedicated `WidgetKind::Canvas` surfaces. Applications construct immutable display lists (`CanvasScene`) and submit them to the UI thread via `Ui::set_canvas_scene`. The backend retains the scene and replays it whenever the underlying platform windowing system requests a paint.

While full retained replay satisfies static diagrams and simple custom widgets, interactive applications (such as CAD viewports, image editors, oscilloscope charts, real-time audio visualizers, and diagram drag interactions) face three operational challenges:

1. **Unnecessary full rasterization on localized edits:** A blinking cursor, moving selection handle, or updated telemetry value may dirty less than 1% of the canvas area. Re-rasterizing thousands of static background primitives on every tick wastes CPU, GPU, and battery.
2. **Scheduling, coalescing, and synchronization:** High-frequency input streams (such as 1,000 Hz gaming mice or high-rate network telemetry) can flood the UI event loop with update requests. Without a clear scheduling and damage coalescing policy, UI threads suffer frame drops, latency spikes, and input event starvation.
3. **Absence of calibrated performance budgets:** Without measurable performance gates (primitive count, frame rate, damage speedup, memory stability, allocation counts), performance regressions cannot be prevented during backend expansion.

### Core Principles & Architectural Decisions

- **No application callbacks during OS paint:** There is no portable `PaintEvent` or `OnPaint(wxDC&)` callback. Backends replay retained commands without calling into application code during OS expose events.
- **Start with correct full replay:** Every backend must implement correct, full scene replay before enabling partial damage optimizations. Partial damage is an optimization, not a correctness requirement.
- **No stable command IDs or display-list diffing:** Command streams are immutable display lists. Applications replace scenes or invalidate regions. The library does **not** maintain a retained DOM of command nodes, nor does it perform expensive tree diffing between scenes; the overhead of general scene diffing routinely exceeds rasterization time for scenes under 10,000 commands.
- **Zero per-repaint allocations:** Replaying a retained scene must require zero heap allocations and zero display-list clones. Scenes are stored behind an internal `Arc`.

---

## 2. Source Audit — Baseline & Current Code State

| Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Canvas Widget** | `WidgetKind::Canvas`, `WidgetSpec.canvas_scene` | `crates/native-gui-core/src/widgets.rs` | Exists; stores legacy `CanvasScene` |
| **Legacy Scene Model** | `CanvasScene { primitives, logical_width, logical_height }` | `crates/native-gui-core/src/widgets.rs` | Pre-DRAW-002 legacy cut; integers and RGB only |
| **Modern Scene Prototype** | `CanvasScene`, `CanvasRecorder`, `CanvasCommand`, `Point`, `Rect`, `Size`, `Rgba8`, `Affine`, `Path` | `apps/native-gui-examples/examples/canvas_api_prototype.rs` | Frozen DRAW-002 RFC prototype; `f32` owned geometry; **not yet in `src/`** |
| **Raster Surface** | `CanvasSurface`, `Ui::set_canvas_surface` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` | Added in B-272 (PA-101a); full-canvas RGBA buffer replay |
| **Damage Invalidation** | None | - | **GAP**: No `CanvasDamage` enum or `invalidate_canvas` API |
| **Repaint Scheduling** | Ad-hoc `queue_draw` / `InvalidateRect` / `setNeedsDisplay:` on scene replacement | `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa}/src/lib.rs` | Full canvas only; no damage region filtering or tracking |
| **Mock Tracking** | `last_canvas_scene: Option<CanvasScene>` | `crates/native-gui-mock/src/lib.rs` | Global single-slot storage; no per-widget revision, invalidation log, or damage inspection |
| **Performance Gates** | None | `benches/` | Criterion benchmark harness exists (B-326/B-452) but lacks Canvas benchmarks |

---

## 3. Contract Vocabulary

The damage and scheduling model introduces the following public and backend types in `src/canvas.rs` (or within `crates/native-gui-core/src/widgets.rs` and `crates/native-gui-core/src/ui.rs` during implementation):

```rust
/// Describes the damaged region of a Canvas for repaint scheduling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CanvasDamage {
    /// The entire canvas area requires redraw.
    Full,
    /// A localized rectangular region in logical DIP coordinates requires redraw.
    Rect(Rect),
}

impl CanvasDamage {
    /// Returns true if this damage represents a full repaint.
    pub fn is_full(&self) -> bool {
        matches!(self, CanvasDamage::Full)
    }

    /// Computes the conservative union of two damage specifications.
    pub fn union(&self, other: &CanvasDamage) -> CanvasDamage {
        match (self, other) {
            (CanvasDamage::Full, _) | (_, CanvasDamage::Full) => CanvasDamage::Full,
            (CanvasDamage::Rect(r1), CanvasDamage::Rect(r2)) => {
                CanvasDamage::Rect(r1.bounding_union(r2))
            }
        }
    }
}
```

### Public `Ui` Methods

```rust
impl<B: Backend> Ui<B> {
    /// Schedules a repaint of the specified Canvas widget without replacing its retained scene.
    ///
    /// If `damage` is `CanvasDamage::Rect`, backends supporting partial redraw may restrict
    /// rasterization to the specified logical region.
    pub fn invalidate_canvas(&mut self, canvas_id: WidgetId, damage: CanvasDamage) -> GuiResult<()>;

    /// Replaces the retained scene on the Canvas and specifies the modified damage region.
    ///
    /// For example, if an application only updated an overlay indicator, it may submit
    /// the new scene accompanied by `CanvasDamage::Rect` covering the modified area.
    pub fn set_canvas_scene_with_damage(
        &mut self,
        canvas_id: WidgetId,
        scene: CanvasScene,
        damage: CanvasDamage,
    ) -> GuiResult<()>;
}
```

### `Backend` Trait Extensions

```rust
pub trait Backend {
    // ... existing methods ...

    /// Schedules a repaint for the specified canvas damage region.
    ///
    /// Default implementation maps to `UnsupportedCapability("canvas_partial_damage")`
    /// if `damage` is a `Rect`, or falls back to full invalidation if supported.
    fn invalidate_canvas(&mut self, widget_id: WidgetId, damage: CanvasDamage) -> GuiResult<()> {
        let _ = (widget_id, damage);
        Err(GuiError::UnsupportedCapability("canvas_invalidation".into()))
    }

    /// Replaces the retained scene and notes the damaged area.
    ///
    /// Default implementation delegates to `set_canvas_scene(widget_id, scene)`
    /// ignoring `damage` (safe degradation to full repaint).
    fn set_canvas_scene_with_damage(
        &mut self,
        widget_id: WidgetId,
        scene: &CanvasScene,
        damage: CanvasDamage,
    ) -> GuiResult<()> {
        let _ = damage;
        self.set_canvas_scene(widget_id, scene)
    }
}
```

---

## 4. Repaint Scheduling & Native Platform Damage Translation

Repaint requests never paint immediately. They mark the widget as damaged and post an asynchronous repaint request to the host windowing system.

```mermaid
flowchart TD
    App[Application Logic / Timer / Input] -->|invalidate_canvas(Rect)| UI[Ui Manager]
    UI -->|validate & normalize| B[Backend]
    B -->|Coalesce with pending damage| Accum[Pending Damage Accumulator]
    Accum -->|Platform Damage API| OS[Native Windowing Loop]
    OS -->|Low Priority Paint Event| Repaint[Native Paint Pass]
    Repaint -->|Clip to Accumulated Damage| Raster[Rasterizer Cairo / D2D / CG / Mock]
```

### 1. Windows (Win32)
- **Damage submission:** `Ui::invalidate_canvas(id, CanvasDamage::Rect(r))` converts logical DIP coordinates to physical pixels using the current monitor scale factor:
  $$\text{pixel\_left} = \lfloor r.x \cdot \text{scale} \rfloor, \quad \text{pixel\_top} = \lfloor r.y \cdot \text{scale} \rfloor$$
  $$\text{pixel\_right} = \lceil (r.x + r.width) \cdot \text{scale} \rceil, \quad \text{pixel\_bottom} = \lceil (r.y + r.height) \cdot \text{scale} \rceil$$
- **API Call:** `InvalidateRect(hwnd, Some(&rect), FALSE)`. Passing `FALSE` preserves background double buffering and avoids erase flicker.
- **Paint Pass:** `WM_PAINT` calls `BeginPaint(hwnd, &mut ps)`. `ps.rcPaint` contains the exact bounding rectangle of all accumulated damage. Direct2D render targets apply `SetTransform` and call `PushAxisAlignedClip(ps.rcPaint)` to restrict GPU pixel processing.

### 2. Linux (GTK4)
- **Damage submission:** GTK4's `GtkDrawingArea` manages rendering through render nodes. Calling `gtk_widget_queue_draw(widget)` schedules a redraw of the widget allocation.
- **Paint Pass:** In the draw function (`gtk_drawing_area_set_draw_func`), Cairo provides `cairo_clip_extents(cr)` indicating the clip region. If the backend retains the coalesced `CanvasDamage::Rect`, it applies `cairo_rectangle(cr, r.x, r.y, r.width, r.height)` and `cairo_clip(cr)` before issuing commands, preventing unneeded raster work.

### 3. macOS (Cocoa)
- **Damage submission:** `NativeGuiCanvasView` calls `setNeedsDisplayInRect:(NSRect)`. Flipped coordinate conversion maps top-left Canvas DIPs to AppKit view bounds.
- **Paint Pass:** `drawRect:(NSRect)dirtyRect` receives the exact damaged slice. Core Graphics automatically clips the current `CGContext` to `dirtyRect`.

### 4. Headless Mock
- Records monotonic scene revisions and an invalidation log containing timestamps, widget IDs, and coalesced damage regions for deterministic assertions.

---

## 5. Damage Coalescing & Dirty-Region Correctness

When multiple invalidation requests occur within the same frame interval (e.g. rapid mouse moves or background telemetry updates):

1. **Full Damage Subsumption:** Any `CanvasDamage::Full` request immediately clears all pending rectangular damages and forces a full repaint.
2. **Bounding Box Union:** Consecutive `CanvasDamage::Rect(r1)` and `CanvasDamage::Rect(r2)` calls are merged into their minimal enclosing bounding box:
   $$R_{\text{union}} = \left[\min(r1.x_0, r2.x_0), \, \min(r1.y_0, r2.y_0), \, \max(r1.x_1, r2.x_1), \, \max(r1.y_1, r2.y_1)\right]$$
3. **Promotion Threshold:** If the bounding box of accumulated rectangular damage exceeds **60% of the total Canvas viewport area**, or if the union encompasses disconnected corners that would rasterize more than 2x the actual modified pixels, the backend may promote the damage to `CanvasDamage::Full`.
4. **Correctness Invariant (Pixel Guarantee):**
   > **Partial Damage Invariant:** For any scene $S$ and damage rectangle $R$, the pixel output within $R$ after partial damage replay must be bit-for-bit identical to the pixel output within $R$ after a full scene repaint under identical scale factors. Outside $R$, no existing pixels shall be modified.

---

## 6. Optional Primitive Culling

For large scenes (e.g. 5,000–50,000 commands), testing and drawing every command against the GPU/rasterizer pipeline incurs overhead. Backends may implement optional primitive culling before issuing draw calls:

1. **Conservative AABB Testing:**
   - Each primitive computes a fast axis-aligned bounding box (AABB) in logical DIPs.
   - For strokes, bounds are padded by half the stroke width plus miter limits:
     $$\text{pad} = \frac{\text{stroke\_width}}{2} \cdot \max(1.0, \text{miter\_limit})$$
2. **Transform Considerations:**
   - If an affine transform is active, the primitive AABB is mapped through the transform matrix to derive the transformed bounding box.
   - If complex non-invertible transforms or arbitrary path clips are active, culling is bypassed for that primitive group and delegated to the native rasterizer.
3. **Culling Activation Gate:**
   - Primitive culling is **disabled** for scenes with fewer than 500 commands (where AABB calculation overhead exceeds rasterizer pipeline setup).
   - Primitive culling is **enabled** when scene commands $> 1,000$ and the damage area is $\le 25\%$ of the canvas.

---

## 7. Animation Submission Policy & Starvation Prevention

Interactive drawing applications require predictable frame rates without stalling the main UI event loop.

### Submission Guidelines & Pacing

```rust
pub struct AnimationPacer {
    target_frame_duration: std::time::Duration,
    last_frame_time: std::time::Instant,
}
```

1. **Frame Rate Alignment:**
   - Continuous animations (e.g. charts, data visualizers) must pace scene submissions against display refresh intervals (e.g., 60 Hz = 16.6 ms, 120 Hz = 8.33 ms).
   - Applications must not loop synchronously submitting scenes. Submissions must occur via timer ticks (integrating with CAP-010 timers) or frame callbacks.
2. **High-Frequency Input Coalescing:**
   - During pointer drag operations (e.g., dragging a shape or panning a viewport), pointer movement events may arrive at rates exceeding 500 Hz.
   - The application or UI layer must coalesce pointer movement into its internal state and schedule at most **one** `invalidate_canvas` or `set_canvas_scene_with_damage` call per display frame period.
3. **Event Starvation Prevention:**
   - Paint operations in Native GUI have low priority compared to user input.
   - Under continuous animation, backends must interleave event pumping so that keyboard, mouse clicks, window close, and async task messages (`UiProxy`) are processed promptly. Input processing latency must not exceed **16 ms** even during maximum-rate painting.

---

## 8. Calibrated Performance Budgets & Reference Gates

All Canvas implementations must pass the following performance gates, benchmarked on standard desktop hardware (e.g., modern x86_64 or ARM64 4-core CPU, baseline integrated GPU):

| Metric / Scenario | Threshold Budget | Measurement Method |
|---|---|---|
| **10,000 Primitives Repaint** | $\le 16.6\text{ ms}$ (sustained 60 Hz) | Time to process and render a display list of 10,000 alternating filled rects and stroked lines |
| **60 Hz Scene Replacement** | $\le 1.0\%\text{ dropped frames}$ over 10 s | Replace a 1,000-command scene at 60 Hz (600 frames total); verify frame interval variance $< 3\text{ ms}$ |
| **1% Damage Latency** | $\le 2.0\text{ ms}$ (speedup $\ge 4\times$ vs full) | Invalidate a $100 \times 100$ region in a $1000 \times 1000$ canvas with 10,000 background primitives |
| **1,000 Image Draws** | $\le 16.6\text{ ms}$ total frame time | Replay 1,000 draws of a pre-decoded image handle; verify zero re-decodes and zero texture re-allocations |
| **Continuous Resize (10s)** | Peak memory delta $\le 10\text{ MB}$; 0 leaks | Continuous window resizing for 10 seconds; verify no memory growth after resize completes |
| **Zero Per-Repaint Allocations** | **0 heap allocations** | Allocation count tracked during pure `invalidate_canvas` repaint passes |
| **Input Latency Under Load** | $\le 16.6\text{ ms}$ | Time from mouse click injection to `UiEvent::Clicked` dispatch during continuous 60 Hz redraw |

---

## 9. Mock Backend & Verification Plan

### Mock Backend Inspection Surface

The headless `MockBackend` must be upgraded to record damage and invalidation metrics deterministically without requiring a display server:

```rust
#[derive(Clone, Debug, Default)]
pub struct MockCanvasState {
    pub scene_revision: u64,
    pub invalidation_count: u64,
    pub last_damage: Option<CanvasDamage>,
    pub damage_history: Vec<(u64, CanvasDamage)>, // (revision, damage)
    pub total_coalesced_rects: usize,
}
```

### Verification Test Suite

1. **Damage Coalescing Unit Tests (`crates/native-gui-core/src/ui.rs`, `src/canvas.rs`):**
   - Assert `Rect(10, 10, 20, 20)` + `Rect(20, 20, 30, 30)` coalesces into `Rect(10, 10, 40, 40)`.
   - Assert `Rect(...)` + `Full` coalesces into `Full`.
   - Assert consecutive invalidations before event pump coalesce into a single pending damage entry.
2. **Replay Without Replacement Tests (`crates/native-gui/tests/functional_flow.rs`):**
   - Call `invalidate_canvas` multiple times; verify `invalidation_count` increments while `scene_revision` remains unchanged.
   - Assert scene commands are not re-cloned during invalidation.
3. **Native Damage Conformance Probes (L3):**
   - Construct a test canvas with four distinct colored quadrants (Red, Green, Blue, Yellow).
   - Invalidate only quadrant 1 with a new color (Magenta).
   - Capture pixel buffer: verify quadrant 1 contains Magenta pixels, while quadrants 2, 3, and 4 match the previous frame byte-for-byte.
4. **Criterion Performance Benchmarks (`benches/canvas_damage.rs`):**
   - Benchmark full repaint vs 1% damage repaint with 1,000, 5,000, and 10,000 primitives.
   - Assert damage execution time meets the calibrated threshold budget.

---

## 10. Capability Gating & Non-Goals

### Capability Identifiers

Unsupported operations report explicit capability errors rather than failing silently:

- `"canvas_invalidation"` — basic ability to request a canvas repaint without replacing the scene.
- `"canvas_partial_damage"` — ability to clip and rasterize only a sub-rectangle of the canvas.
- `"canvas_primitive_culling"` — backend optimization that skips commands outside the damage bounds.

If a backend lacks partial damage support (e.g. initial bootstrap), `invalidate_canvas(id, CanvasDamage::Rect(r))` safely upgrades to a full repaint without error, while reporting `false` in capability queries.

### Explicit Non-Goals

- **No incremental command patches:** There is no API to "insert command at index 4" or "mutate color of primitive 12". Scenes are replaced whole.
- **No retained scene graph / DOM:** Display lists are linear command buffers. Hierarchical grouping and scene graph traversal belong in application-space models.
- **No synchronous pixel readback (`GetPixel`):** Reading pixels from the GPU/native surface stalls rendering pipelines and is not supported in the portable tier.
- **No tearing down native double buffering:** Windowing systems manage back buffers; native-gui does not expose single-buffered or direct frame-buffer access.
