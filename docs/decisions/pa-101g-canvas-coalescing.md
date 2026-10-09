# PA-101g Decision Record: Canvas Surface Update Efficiency, Coalescing Policy, and Damage Model

- **Backlog row:** B-307 (PA-101g), lane L5 (canvas-coalesce) of concurrent backlog wave 37 (2026-10-08).
- **Status:** **Approved & Foundation Implemented** (`crates/native-gui-core/src/canvas.rs`).
- **Dependencies & Related Contracts:**
  - `docs/decisions/draw-009-canvas-damage-scheduling.md` (DRAW-009: Canvas Damage, Scheduling, and Performance contract; B-127).
  - `docs/prds/prd-paint-app.md` (PA-101a raster surface; PA-101g update efficiency; GH-056).
  - `apps/native-gui-examples/examples/gui_paint.rs` (discovery site B-273).
  - `crates/native-gui-core/src/widgets.rs` (`CanvasSurface`, `CanvasRect`).
  - `crates/native-gui-core/src/ui.rs` (`Ui::set_canvas_surface`, `Ui::wait_event`, `Ui::poll_event`).

---

## 1. Problem Statement & Operational Context

In `native-gui`, drawing surfaces (`WidgetKind::Canvas`) support retained display-list scenes (`CanvasScene`) as well as raw raster surfaces (`CanvasSurface`, PA-101a). Applications such as the MS Paint showcase (`apps/native-gui-examples/examples/gui_paint.rs`), image manipulators, oscilloscope displays, and CAD viewports update canvas pixels interactively in response to pointer events.

During pointer drag interactions (e.g. pencil, brush, eraser, line, or shape preview rendering), high-resolution pointing devices (gaming mice and high-DPI digitizers) submit `UiEvent::PointerMove` events at frequencies between 120 Hz and 1,000 Hz.

In the initial implementation (identified in B-273 discovery on 2026-09-13):
1. **Per-Move Buffer Rebuild & Clone:** Every single `PointerMove` event during an active stroke synchronously extracted `doc.image().pixels().to_vec()`, instantiated a new `CanvasSurface`, and invoked `ui.set_canvas_surface(canvas, &surface)`.
2. **Double-Buffering & IPC Churn:** `Ui::set_canvas_surface` clones the `CanvasSurface` into `WidgetSpec.canvas_surface` and passes it to `Backend::set_canvas_surface`, which in turn copies pixels to native structures (e.g. Cairo image surfaces on GTK4, DIB sections on Win32, or `CGImage` providers on Cocoa) and triggers an immediate OS repaint request (`queue_draw`, `InvalidateRect`, or `setNeedsDisplay:`).
3. **Event Queue Starvation:** High-frequency pointer streams flooded the event loop with synchronous memory copies and OS redraws, causing event latency spikes, frame drops, and severe backlog in event dispatch.
4. **Active Polling When Idle:** The outer application event loop relied on `std::thread::sleep(platform_backend::AUTOCLOSE_POLL_INTERVAL)` inside a `while running` loop rather than blocking OS event waits (`ui.wait_event()`), keeping CPU utilization needlessly elevated even when the application was idle.

---

## 2. Quantitative Copy Cost Measurements & Bandwidth Analysis

### 2.1 Theoretical Cost Formulation

An RGBA8 buffer of width $W$ and height $H$ requires:
$$B = W \times H \times 4 \quad \text{bytes per surface frame}$$

For an uncoalesced stream of pointer movement events arriving at frequency $f$ (events per second), the required memory transfer bandwidth is:
$$\text{Bandwidth}(f) = B \times f \quad \text{bytes/sec}$$

The latency required for a single-threaded CPU `memcpy` of size $B$ on host memory with effective throughput $T_{\text{memcpy}}$ (typically 20–30 GiB/s on modern DDR4/DDR5 systems, nominal baseline $T = 25\text{ GiB/s} \approx 26.84\text{ GB/s}$) is:
$$\text{Latency} = \frac{B}{T_{\text{memcpy}}}$$

### 2.2 Resolution & Frequency Comparison Table

The following table details buffer sizes, bandwidth consumption across input frequencies, and estimated single-threaded copy latencies:

| Resolution | Megapixels | Frame Size | Bandwidth @ 60 Hz | Bandwidth @ 120 Hz | Bandwidth @ 250 Hz | Bandwidth @ 1,000 Hz | Copy Latency ($T=25\text{ GiB/s}$) |
|---|---|---|---|---|---|---|---|
| **800 × 600** (Default Canvas) | 0.48 MP | 1.92 MB | 115.2 MB/s | 230.4 MB/s | 480.0 MB/s | 1.92 GB/s | 0.07 ms |
| **1920 × 1080** (Full HD 1080p) | 2.07 MP | 8.29 MB | 497.7 MB/s | 995.3 MB/s | 2.07 GB/s | 8.29 GB/s | 0.31 ms |
| **3840 × 2160** (4K UHD) | 8.29 MP | 33.18 MB | 1.99 GB/s | 3.98 GB/s | 8.29 GB/s | 33.18 GB/s | 1.24 ms |
| **4000 × 3000** (12 MP Document) | 12.00 MP | **48.00 MB** | **2.88 GB/s** | **5.76 GB/s** | **12.00 GB/s** | **48.00 GB/s** | **1.79 ms** |
| **6000 × 4000** (24 MP Canvas) | 24.00 MP | 96.00 MB | 5.76 GB/s | 11.52 GB/s | 24.00 GB/s | 96.00 GB/s | 3.58 ms |

### 2.3 The 12 MP Document Threshold Analysis (Row B-307 Requirement)

On a **12 megapixel** document ($4000 \times 3000$ pixels = $48,000,000$ bytes = 48.00 MB):

1. **At 1,000 Hz Input Rate (Gaming Mouse):**
   - Event interval: $\Delta t = 1.00\text{ ms}$.
   - Memory bandwidth required: $48.00\text{ GB/s}$ ($45,776\text{ MiB/s}$).
   - Copy duration: $\tau \approx 1.79\text{ ms}$.
   - **Catastrophic Failure Mode:** Since $\tau = 1.79\text{ ms} > 1.00\text{ ms}$, the CPU cannot complete a single buffer copy before the next input event arrives. The event loop experiences 100% core saturation, queuing builds up indefinitely, and the application becomes unresponsive.
2. **At 120 Hz Input Rate:**
   - Event interval: $\Delta t = 8.33\text{ ms}$.
   - Memory bandwidth required: $5.76\text{ GB/s}$.
   - Copy duration: $\tau \approx 1.79\text{ ms}$.
   - **Budget Exhaustion:** Buffer copying alone consumes **21.5%** of the entire 8.33 ms frame budget, leaving insufficient headroom for stroke interpolation, brush blitting, UI event dispatch, and native compositor presentation.
3. **At 60 Hz Coalesced Tick Rate:**
   - Memory bandwidth drops to $2.88\text{ GB/s}$.
   - By coalescing all intermediate events within a single event-loop tick, 1,000 Hz input results in exactly 60 refreshes/s: a **16.7× reduction in memory bandwidth and CPU time**.

### 2.4 Partial Damage Speedup Analysis (`CanvasDamage::Rect`)

Continuous pointer strokes modify only localized sub-regions of the document per frame:

- **Fine Brush Stamp ($20\text{ px}$ brush moving $15\text{ px}$):**
  - Dirty rect: $35 \times 35\text{ px} = 1,225\text{ pixels} = 4,900\text{ bytes}$ ($4.79\text{ KiB}$).
  - Copy volume reduction vs 12 MP full surface:
    $$\frac{48,000,000\text{ bytes}}{4,900\text{ bytes}} \approx \mathbf{9,795\times\text{ reduction}}$$
  - Copy latency @ 25 GiB/s: $< 0.0002\text{ ms}$ ($0.18\text{ }\mu\text{s}$).
- **Medium Stroke ($40 \times 40\text{ px}$ patch):**
  - Dirty rect: $1,600\text{ pixels} = 6,400\text{ bytes}$ ($6.25\text{ KiB}$).
  - Copy volume reduction vs 12 MP full surface: **7,500× reduction**.
- **Broad Brush / Fast Drag ($250 \times 250\text{ px}$ patch):**
  - Dirty rect: $62,500\text{ pixels} = 250,000\text{ bytes}$ ($244.14\text{ KiB}$).
  - Copy volume reduction vs 12 MP full surface: **192× reduction**.
  - Copy latency @ 25 GiB/s: $\approx 0.009\text{ ms}$ ($9\text{ }\mu\text{s}$).

---

## 3. Chosen Coalescing Policy

To address the performance constraints identified above without compromising drawing fidelity, the following four-tier policy is adopted:

### Policy 1: Event-Loop Tick Coalescing (`CanvasDamageAccumulator`)
During interactive strokes, applications must **not** trigger a surface rebuild or publish a backend refresh inside the per-event loop. Instead:
1. As pointer events arrive during `ui.poll_event()`, the application updates internal stroke state and records localized bounding box damage in `CanvasDamageAccumulator`.
2. After the poll loop drains (or when the tick budget yields), the application checks `accumulator.is_dirty()`.
3. At most **one** surface update is performed per event-loop tick.

```rust
let mut dirty = false;
while let Ok(Some(event)) = ui.poll_event() {
    match event {
        UiEvent::PointerMove { x, y, .. } if doc.stroke_active() => {
            let (ix, iy) = (x as i32, y as i32);
            doc.stroke_to(ix, iy);
            accumulator.record_rect_damage(doc.last_stroke_bounds());
            dirty = true;
        }
        // ... other events ...
    }
}

if dirty {
    if let Some(damage) = accumulator.take_damage() {
        apply_surface_with_damage(&mut ui, canvas, &doc, damage);
    }
}
```

### Policy 2: Damage Bounding Union and Promotion Threshold (60% Rule)
Accumulated rectangular damages are merged via axis-aligned bounding union:
$$R_{\text{union}} = [\min(x_1, x_2), \, \min(y_1, y_2), \, \max(x_1 + w_1, x_2 + w_2) - \min(x_1, x_2), \, \max(y_1 + h_1, y_2 + h_2) - \min(y_1, y_2)]$$

- If any event requests `CanvasDamage::Full`, the entire accumulated damage collapses to `CanvasDamage::Full`.
- If the bounding area of accumulated damage exceeds **60% of the total canvas area** ($\text{ratio} \ge 0.60$), the damage is automatically promoted to `CanvasDamage::Full` via `CanvasDamageAccumulator::promote_if_exceeds`. This aligns with DRAW-009 Section 5 Rule 3, acknowledging that clipping overhead exceeds full redraw rasterization beyond 60% viewport coverage.

### Policy 3: Idle Event-Loop Wait vs Paced Animation
Applications must distinguish between interactive/active animation states and quiescent idle states:
- **Idle State:** When no active stroke, timer, animation, or self-demo is running, the event loop must block on `ui.wait_event()` instead of running a polling spin loop with `std::thread::sleep(10ms)`. This allows the OS to suspend the thread in `GetMessageW` (Win32), `g_main_context_iteration` (GTK), or `nextEventMatchingMask` (Cocoa), yielding **0.0% CPU usage** while idle.
- **Active / Animated State:** When self-demo runners, animation timers, or active strokes are pending, the loop operates on timed intervals (`ui.poll_event()` paced to display refresh cadence, e.g. 60 Hz or 120 Hz).

---

## 4. `CanvasDamage` Model & B-127 Dependency Alignment

### 4.1 Implemented Core Vocabulary (`crates/native-gui-core/src/canvas.rs`)

The foundation for partial damage and refresh coalescing is now implemented in `crates/native-gui-core/src/canvas.rs` and exposed through `native_gui_core::*`:

- **`CanvasDamage`**:
  - `CanvasDamage::Full`: Complete invalidation of the canvas surface.
  - `CanvasDamage::Rect(CanvasRect)`: Localized rectangular dirty region.
  - Methods: `is_full()`, `is_empty()`, `rect()`, `union(&other)`, `union_rect(rect)`, `area()`, `should_promote_to_full(width, height, threshold)`.
- **`CanvasRect` Extension**:
  - `bounding_union(&other)`: Computes minimal enclosing bounding box.
  - `area()`, `is_empty()`, `contains_rect(&other)`, `intersects(&other)`.
- **`CanvasDamageAccumulator`**:
  - Manages event absorption, dirty state tracking, and atomic retrieval (`take_damage()`).
  - Metrics tracking: `events_coalesced()`, `refreshes_emitted()`.
- **`CanvasStrokeCoalescingPolicy`**:
  - Encapsulates promotion thresholds (default 0.60) and target frame intervals.
- **`CanvasBufferCost`**:
  - Quantitative measurement and modeling functions (`buffer_bytes`, `bandwidth_bytes_per_sec`, `estimated_copy_duration_ms`, `copy_reduction_factor`).

### 4.2 B-127 Dependency for Native Partial Rasterizer Clipping

Row B-127 (DRAW-009 implementation) owns the native backend integration of `CanvasDamage`:
- **GTK4**: Mapping `CanvasDamage::Rect` to `gtk_widget_queue_draw_area` and Cairo `cairo_clip_extents`.
- **Win32**: Converting DIP rectangles to scaled physical pixel `RECT`s and calling `InvalidateRect(hwnd, &rect, FALSE)`.
- **Cocoa**: Calling `[view setNeedsDisplayInRect:dirtyRect]`.
- **Mock**: Recording monotonic damage histories and invalidation event counts.

Until B-127 lands backend-native partial clipping:
- Applications use `CanvasDamageAccumulator` to achieve tick coalescing, avoiding per-pointer-move full surface copies.
- Any backend without partial damage support safely falls back to full surface redraw (`CanvasDamage::Full`) without error or behavioral change.

---

## 5. Verification & Acceptance Evidence

### Automated Unit Test Suite (`crates/native-gui-core/src/canvas.rs`)

The implementation includes 9 automated unit tests verifying the mathematical and operational properties of the model:

1. `test_canvas_rect_bounding_union`: Verifies bounding box calculation and empty rect absorption.
2. `test_canvas_rect_contains_and_intersects`: Verifies containment and collision geometry.
3. `test_canvas_damage_union`: Confirms full damage subsumption and rect bounding merging.
4. `test_canvas_damage_promotion_threshold`: Confirms 60% threshold promotion trigger.
5. `test_accumulator_lifecycle_and_coalescing`: Simulates 5 high-frequency pointer moves coalescing into a single dirty rect.
6. `test_accumulator_full_damage_subsumption_and_promotion`: Verifies full damage override and promotion on the accumulator.
7. `test_canvas_buffer_cost_measurement_12mp`: Asserts exact 48 MB buffer size, 2.88 GB/s (60 Hz) / 48.0 GB/s (1,000 Hz) bandwidth, 1.79 ms copy latency, and 7,500× partial damage reduction.
8. `test_canvas_buffer_cost_resolutions_scaling`: Validates standard 800×600, 1080p, 4K, and 24 MP buffer byte sizes.

### Verification Run
- `cargo test -p native-gui-core`: 415 unit tests + 10 doc tests passed with 0 failures.
- `python scripts/check_all.py`: 25/25 repository hygiene checks passed cleanly.
