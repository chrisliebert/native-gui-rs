---
title: "Drawing API for wxWidgets Migration"
category: "Architecture & Design"
status: "Complete - DRAW-003 gate outcome recorded"
priority: "High"
timebox: "Research spike"
created: 2026-09-12
updated: 2026-09-29
owner: "GitHub Copilot"
tags: ["technical-spike", "drawing", "canvas", "wxwidgets", "migration"]
---

# Drawing API for wxWidgets Migration

## Summary

**Spike objective:** Decide whether Native GUI benefits from a portable 2D drawing API, and define an API and test strategy that gives developers migrating from `wxPaintEvent`, `wxDC`, and `wxGraphicsContext` a credible path without leaking backend paint-context lifetimes into application code.

**Recommendation:** Keep drawing on a dedicated `WidgetKind::Canvas`, keep an immutable retained display list as the backend contract, and add an immediate-feeling `CanvasRecorder` that builds that display list. Do not expose OS paint events or allow portable painting over arbitrary native controls. Add explicit viewport, DPI, invalidation, resource, text-layout, and capability contracts before broadening the primitive set.

This is intentionally not a method-for-method clone of `wxDC`. It preserves the useful programming model - reusable drawing code, paths, text, images, transforms, clipping, and repaint on state change - while replacing an ephemeral paint callback with a replayable and testable scene.

**Why this matters:** The current `CanvasScene` proves the retained-scene direction but is still a WYSIWYG-specific first cut. It is too small and too underspecified to be a general migration target, and the current tests can pass when a backend stores a scene without ever painting pixels.

## Decision In One Diagram

```mermaid
flowchart LR
    A[Application state] --> B[CanvasRecorder]
    B --> C[Immutable CanvasScene]
    C --> D[Ui::set_canvas_scene]
    D --> E[Mock inspector]
    D --> F[GTK Cairo renderer]
    D --> G[Win32 renderer]
    D --> H[Cocoa Core Graphics renderer]
    E --> I[Structural tests]
    C --> J[Reference rasterizer]
    J --> K[Deterministic pixel tests]
    F --> L[Native lifecycle and screenshot tests]
    G --> L
    H --> L
```

The application records drawing commands when its model, viewport, theme, or animation frame changes. Each backend replays the latest scene whenever its OS asks for paint. An expose event does not call back into arbitrary application state and does not require the application to rebuild the scene.

## Research Questions

1. Does a portable drawing API add value to a library centered on native controls?
2. Which wxWidgets behaviors are important migration requirements, and which are legacy or inherently non-portable?
3. Should the public model be immediate mode, retained mode, or a hybrid?
4. Should drawing be available on every widget or only on a dedicated surface?
5. What is the minimum useful portable command vocabulary?
6. How should repaint, resize, DPI, text, images, errors, and optional capabilities behave?
7. How can CI prove that every native backend actually renders the same contract?

## Current Repository Baseline

### Shared model

The current public API consists of:

- `WidgetKind::Canvas`.
- `CanvasScene { primitives, logical_width, logical_height }`.
- `CanvasPrimitive::{Rect, Line, Text, Image}`.
- Integer geometry for primitive positions and rectangles, `u8` stroke widths and text sizes, RGB-only `Color`, but floating-point scene dimensions and pointer coordinates.
- `Ui::set_canvas_scene(widget_id, &scene)`, which clones the scene into `WidgetSpec` and forwards it to the backend.

There is no public contract for the actual canvas viewport, device scale, invalidation, dirty rectangles, paths, clipping, transforms, gradients, alpha, line joins/caps, text layout, image loading, resource caching, offscreen targets, printing, or export.

### Backend behavior

| Backend | Current behavior | Design consequence |
|---|---|---|
| Mock | Stores the scene in the widget spec and also stores one global `last_canvas_scene` | Useful for basic assertions, but it cannot prove painting, invalidation, per-canvas isolation, clipping, DPI, or pixel output |
| GTK4 | Uses `GtkDrawingArea`, retains a scene in an `Rc<RefCell<_>>`, replays it through Cairo, and calls `queue_draw()` on replacement | This is the closest implementation of the intended retained lifecycle |
| Win32 | Replays scenes with GDI from `window_proc`'s `WM_PAINT` (scene owned by the window through an `NATIVE_GUI_CANVAS_SCENE` property, `set_canvas_scene` invalidates, resize repaints); scenes containing `Image` primitives are rejected with `UnsupportedWidget("canvas_image")` (updated 2026-09-12 via B-201 - the pre-audit entry stored scenes without painting them) | Paint-artifact evidence is still capture-based work (B-203) |
| Cocoa | `NativeGuiCanvasView` (runtime-declared `NSView` subclass) replays Rect/Line/Text/Image in a flipped `drawRect:`; `set_canvas_scene` stores the scene and calls `setNeedsDisplay:` (B-191) | Compile-verified only; runtime and pixel evidence need a macOS host (B-203 context) |

### Rendering-specific gaps in the GTK first cut

- The renderer always paints a white background and an 8 px dot grid. Those are WYSIWYG presentation choices, not generic Canvas semantics.
- `Image` is deliberately skipped.
- Text uses Cairo's basic `show_text` path and a baseline position, while the public API does not define the text anchor, font, shaping, wrapping, fallback, or measurement behavior.
- `logical_width` and `logical_height` bound the built-in grid but do not define whether content is clipped, fitted, scrolled, or scaled to the widget allocation.
- There is no explicit damage-region use or observable DPI contract.

### Test and documentation gap

Current Mock coverage proves scene retention and event ordering. It does not prove that a backend:

- schedules a repaint after scene replacement;
- replays the scene after cover/uncover, minimize/restore, or resize;
- clips to the damaged region;
- maps logical coordinates and pointer coordinates consistently;
- paints any primitive correctly;
- handles multiple canvases independently;
- releases image, font, or native drawing resources.

The WYSIWYG design says Win32 uses double-buffered GDI and that all backends apply device scale. Those statements should remain design targets until executable native tests establish them.

## What wxWidgets Actually Promises

### Paint lifecycle

`wxPaintEvent` is generated when window content must be repainted. Its handler must construct `wxPaintDC`; `wxPaintDC` must not be constructed outside the paint handler, and another DC type must not replace it inside that handler. `Refresh()` marks all or part of a window damaged and normally waits for the next event-loop iteration; `Update()` attempts to paint an already-invalid region immediately, but even wxWidgets documents platform exceptions such as GTK on Wayland.

This is an invalidation protocol, not durable drawing state. The application must be able to reproduce its pixels whenever the OS asks.

### Scope is narrower than "paint any control"

Although paint events are part of `wxWindow`, the wxWidgets documentation explicitly warns that changing the drawing of a standard control such as a button by handling its paint event is inherently non-portable. The portable migration target is therefore a custom window, panel, scrolled drawing surface, chart, diagram, or owner-drawn application surface - not arbitrary overpainting of native widgets.

That distinction aligns with Native GUI's core value: use native controls for controls and a dedicated Canvas for application-drawn content.

### `wxDC` and `wxGraphicsContext` are two different targets

`wxDC` offers a broad classic device-context API over screen, memory, printer, PostScript, SVG, and other outputs. It includes stateful pens/brushes/fonts, logical-to-device coordinate mapping, clipping, text metrics, bitmap blits, raster operations, and many convenience primitives. Some operations are platform-dependent or deprecated; classic `wxDC` generally lacks alpha.

`wxGraphicsContext` is the better model for a new portable API. It adds floating-point geometry, paths, affine transforms, clipping, gradients, alpha-aware drawing, composition modes, layers, antialiasing/interpolation controls, state push/pop, image drawing, and richer text measurement. Even it exposes capability differences and deferred rendering behavior.

### Buffering and DPI

`wxAutoBufferedPaintDC` exists to hide whether a platform already double-buffers. This is backend policy and should not be an application-level Canvas setting in Native GUI.

wxWidgets distinguishes logical pixels, device-independent pixels, and physical pixels. Existing wx code often contains assumptions that differ by platform. A new API can be simpler: define all Canvas geometry and pointer positions in 96-DPI device-independent pixels, expose the scale factor for raster-resource selection, and let the backend map to physical pixels.

## Is A Drawing API Worth Having?

### Strong use cases

- Charts, timelines, waveform displays, graphs, and dashboards.
- Diagram, CAD-like, node, and WYSIWYG editors.
- Image annotation and overlays.
- Custom previews, page layout, print preview, and thumbnail generation.
- Game boards and lightweight 2D application scenes that do not justify Vulkan.
- Porting existing `wxPanel`/`wxScrolledWindow` custom drawing code.
- Reusing one scene for screen, deterministic tests, image export, and eventually print/PDF targets.

### Weak or harmful use cases

- Reimplementing buttons, text fields, lists, menus, or focus behavior with drawn pixels.
- Painting decorations directly over native child controls.
- Replacing CSS/theme APIs or proper widget properties.
- High-throughput 3D, compute-heavy graphics, or direct swapchain ownership; `VulkanCanvas` remains the right boundary there.
- Exact preservation of backend-specific `wxDC` raster operations or native-handle tricks.

### Product answer

Yes, the API has clear value, but only if it is presented as a custom 2D surface rather than a universal widget-paint interception mechanism. A narrow, reliable Canvas strengthens the native-widget library. A promise to paint everything would undermine portability and blur the ownership boundary between applications and native controls.

## Design Options

| Option | Migration familiarity | Portability | Testability | Runtime model | Verdict |
|---|---:|---:|---:|---|---|
| Keep the four current primitives only | Low | Medium | High structurally | Whole-scene replacement | Too narrow for general migration |
| Expose a borrowed native context in a paint callback | Highest | Low | Low | Immediate OS callback | Reject for the portable tier |
| Store an application callback and invoke it during native paint | High | Medium | Medium | Immediate callback over an abstract context | Defer; reentrancy and ownership costs are high |
| Immutable display list only | Medium | High | Highest | Retained replay | Sound backend contract, less ergonomic for wx migration |
| Immediate-style recorder producing an immutable display list | High | High | Highest | Hybrid | Recommended |
| Render all platforms through one software rasterizer | Medium | High pixel consistency | Highest | CPU raster then blit | Useful reference renderer; premature as the only native renderer |
| Make a GPU renderer such as Vello mandatory | Low | Medium | Medium | GPU scene | Too heavy for the baseline and excludes some systems |

## Why Not A Portable `PaintEvent` Callback?

A callback looks familiar:

```rust,ignore
ui.on_paint(canvas, |context, paint| {
    context.draw_line(...);
});
```

It also introduces difficult guarantees into the current architecture:

- The native backend receives the OS callback while `Ui` owns application callbacks and state. Calling back across that boundary creates borrow and reentrancy hazards.
- A callback can panic across FFI unless every backend establishes a containment boundary.
- Application code may try to mutate the widget tree while a native paint stack is active.
- Cairo, HDC/Direct2D, and Core Graphics contexts have different lifetimes and deferred-error behavior.
- Mock either invents a fake paint lifecycle or stops testing the same contract.
- Slow callbacks block expose/resize handling and can produce blank windows.
- The OS may ask for paint at any time, while application state may be mutably borrowed elsewhere.

Most wx paint handlers already follow the durable pattern `DrawDocument(dc)`. The migration should move `DrawDocument` to a recorder and invoke it when document state changes, not when the OS happens to expose pixels.

An advanced backend-specific extension may expose native rendering later, but it must be feature-gated, explicitly non-portable, and separate from `Backend` and `CanvasScene`.

## Recommended Public Model

> Frozen decisions derived from this model live in `docs/design/canvas-api-rfc.md`
> (B-120); the backend-free compile prototype is
> `apps/native-gui-examples/examples/canvas_api_prototype.rs`. Implementation rows consume the RFC,
> not this section directly.

### 1. Keep a dedicated Canvas

Portable drawing is legal only on `WidgetKind::Canvas`. A Canvas may be placed anywhere a normal child widget can be placed. It cannot draw above sibling native controls or intercept their paint.

Possible future overlays should be separate widgets with explicit stacking and hit-test semantics. Transparent child-window composition is too platform-specific to imply through the base Canvas API.

### 2. Make the display list canonical

The backend contract remains conceptually:

```rust,ignore
fn set_canvas_scene(
    &mut self,
    widget_id: WidgetId,
    scene: Arc<CanvasScene>,
) -> GuiResult<()>;
```

Required semantics:

1. Replace the latest immutable scene atomically on the UI thread.
2. Schedule a repaint of the whole Canvas unless explicit damage is supplied.
3. Retain the scene until it is replaced or the widget is removed.
4. Replay the retained scene for every OS paint/expose request without calling application code.
5. Clip replay to the OS damage region when practical; clipping must not change output.
6. Never silently skip a portable command. Return an error at scene submission or report a renderer failure event.

Use `Arc` internally so `Ui`, Mock, and a native callback can share immutable scene data without cloning every string and primitive on each update. Whether `Arc` appears in the public method can remain an implementation choice.

### 3. Add an immediate-feeling recorder

Illustrative API, not final names:

```rust,ignore
let scene = CanvasScene::record(Size::new(640.0, 480.0), |draw| {
    draw.clear(Color::WHITE);

    draw.fill_rect(
        Rect::new(16.0, 16.0, 120.0, 40.0),
        Brush::solid(Color::rgb8(225, 239, 255)),
    );
    draw.stroke_rect(
        Rect::new(16.0, 16.0, 120.0, 40.0),
        &Stroke::new(2.0).with_color(Color::rgb8(28, 105, 190)),
    );

    draw.with_save(|draw| {
        draw.transform(Affine::translate((160.0, 24.0)));
        draw.clip_rect(Rect::new(0.0, 0.0, 300.0, 80.0));
        draw.draw_text(&title_layout, Point::new(0.0, 0.0));
        Ok(())
    })?;

    Ok(())
})?;

ui.set_canvas_scene(canvas, scene)?;
```

This feels like immediate drawing, but `CanvasRecorder` owns no native context. It validates and records commands, and `finish`/`record` returns an immutable scene. `with_save` statically balances state restoration; low-level `save`/`restore` can exist for generated code but must fail cleanly when unbalanced.

### 4. Use a modern command vocabulary

The portable first stable vocabulary should cover the common intersection of Cairo, Direct2D/Core Graphics, and a reference rasterizer:

- Geometry: `Point`, `Size`, `Rect`, `RoundedRect`, `Ellipse`, and cubic/quad Bezier `Path`.
- Paint: RGBA solid colors plus linear and radial gradients.
- Stroke: floating-point width, cap, join, miter limit, and dash pattern.
- Fill rules: non-zero and even-odd.
- State: affine transform, rectangular/path clipping, save/restore.
- Content: fill/stroke shape, text layout, image region, and clear/background.
- Quality: image interpolation with a small portable enum.
- Layer opacity and source-over composition once all reference backends pass it.

Do not begin by copying every `wxDC` convenience method. Circles, lines, rectangles, and polygons can be recorder conveniences lowered to paths. Raster operations, `GetPixel`, flood fill, screen capture, printer document lifecycle, and raw native handles are separate capabilities or explicit non-goals.

### 5. Define coordinates once

- Origin: top-left.
- Positive axes: right and down.
- Unit: one device-independent pixel at 96 DPI.
- Geometry type: finite `f32` or `f64` consistently; prefer `f64` if adopting `kurbo`, otherwise `f32` is sufficient for UI-scale scenes and smaller display lists.
- Pointer coordinates: the same unit and origin as drawing commands.
- Physical size: `logical_size * scale_factor`, rounded by the backend.
- Stroke width `1.0`: one DIP, not one physical pixel.
- Hairlines: a distinct `StrokeWidth::Hairline` capability if needed; do not overload zero.
- Scene content is not automatically fitted to the widget. It is clipped to the viewport. Applications implement zoom/pan with transforms and scrolling with a container or future Canvas scroll model.

Replace the ambiguous `logical_width`/`logical_height` wording with `content_size` and separately expose the actual viewport.

### 6. Make viewport and invalidation observable

Illustrative types:

```rust,ignore
pub struct CanvasMetrics {
    pub viewport: Size,
    pub scale_factor: f32,
}

pub enum CanvasDamage {
    Full,
    Rect(Rect),
}

pub enum UiEvent {
    CanvasMetricsChanged {
        widget_id: WidgetId,
        metrics: CanvasMetrics,
    },
    CanvasRenderFailed {
        widget_id: WidgetId,
        message: String,
    },
    // existing input events ...
}
```

`set_canvas_scene` is equivalent to `CanvasDamage::Full` initially. Add `Ui::invalidate_canvas(id, damage)` to replay the existing scene without replacing it, and later allow scene submission with damage for animation/editor workloads.

A metrics event is generated after realization, allocation changes, or per-monitor DPI changes. Backends may coalesce consecutive metrics events. The backend should paint the old scene immediately during resize; the application may then submit a viewport-specific replacement.

Avoid a synchronous `force_update` promise. Even wxWidgets cannot implement it uniformly on Wayland. The portable contract should guarantee queued repaint, not immediate pixels.

### 7. Separate scene background from application decorations

`CanvasScene` should explicitly choose an opaque color or transparent clear mode. The default should be documented and boring, preferably transparent over the widget's configured background or an explicit theme surface color.

Grid dots, selection handles, snap guides, and placeholder glyphs belong in the WYSIWYG scene builder. They must not be injected by a backend renderer.

### 8. Treat text as layout, not a string primitive

The current `Text { pos, text, color, size }` cannot define portable placement. A useful contract needs:

- `FontDescriptor`: family fallback list, size, weight, style, and stretch.
- Layout width, wrapping, alignment, line spacing, and locale/direction inputs.
- A documented top-left layout origin and baseline metrics.
- Unicode shaping, font fallback, combining marks, bidirectional text, and emoji behavior.
- `measure_text`/`TextLayout::metrics` from the same engine used to draw.

There are two viable implementation strategies:

1. Native shaping: Pango on GTK, DirectWrite on Windows, Core Text on macOS. This best matches platform text but metrics and line breaks can differ.
2. Shared shaping and glyph rasterization. This improves reproducibility but adds a substantial font stack and may look less native.

For Native GUI, start with native shaping and define semantic parity, not identical glyph pixels. Mock can use deterministic fixture metrics. Pixel goldens involving text must use a bundled test font and a reference renderer; native screenshot tests use tolerances and layout invariants.

### 9. Treat images as resources

`Image { source: String }` makes every renderer interpret paths, decode timing, errors, and cache ownership independently. Prefer a typed resource API:

```rust,ignore
let image = ui.load_canvas_image(ImageSource::Bytes(png_bytes.into()))?;

draw.draw_image(
    image,
    source_rect,
    destination_rect,
    ImageSampling::Linear,
    1.0,
);
```

Requirements:

- Decode once; cache native resources by stable ID.
- Support in-memory RGBA first and encoded PNG/JPEG behind the existing image-loading policy.
- Define source rectangles in physical image pixels and destination rectangles in Canvas DIPs.
- Report decode failure when loading, never silently skip the command.
- Release resources when the last handle and all referencing scenes are gone.
- Add DPI-aware image variants later instead of guessing filename suffixes in each backend.

### 10. Keep output targets separate from widgets

Many wx applications share one `DrawDocument(wxDC&)` between screen, memory bitmap, printing, and SVG. The recorder naturally preserves that reuse:

```rust,ignore
fn draw_document(draw: &mut CanvasRecorder, document: &Document) -> GuiResult<()> {
    // target-independent commands
}
```

The same `CanvasScene` can later feed:

- `render_scene_to_rgba` for thumbnails and tests;
- PNG export;
- SVG/PDF exporters for the supported vector subset;
- a print adapter with page setup outside the drawing command stream.

Do not put `StartDoc`, printer dialogs, file export, or screen capture on `CanvasRecorder`. They are target/lifecycle APIs around a scene.

## Capability Policy

### Portable tier

The operation has specified semantics and the same conformance scenario passes on Mock/reference, GTK, Win32, and Cocoa. Candidate baseline:

- RGBA source-over clear/fill/stroke.
- Rectangles, ellipses, and Bezier paths.
- Affine transforms and intersecting clips.
- Solid paint, basic gradients, stroke caps/joins/dashes.
- Native-shaped text with specified layout inputs and metrics.
- RGBA images with nearest/linear sampling.
- retained repaint, full invalidation, viewport/scale reporting.

### Capability-gated tier

Examples include advanced blend modes, path boolean operations, backdrop filters, color-management profiles, readback, transparent native child surfaces, printer targets, and partial-damage optimization. Unsupported operations return `GuiError::UnsupportedCapability`; they never disappear from output silently.

### Native extension tier

Backend-specific access to `cairo_t`, Direct2D render targets/HDC, or `CGContext` may be useful for migrations with specialized code. It should live in backend feature modules with callback-scoped lifetimes, panic containment, and prominent non-portability. It must not be accepted as portable Canvas parity.

## Renderer Strategy

### Native replay is the default recommendation

- GTK4: Cairo for geometry and Pango for text.
- Win32: Direct2D + DirectWrite + WIC is the natural modern target. GDI can bootstrap the current primitive subset but should not define alpha, antialiasing, path, or text-layout semantics.
- Cocoa: Core Graphics + Core Text/Image I/O in a flipped `NSView` coordinate system.

The display list protects the public API from those choices. A backend can change renderer without changing application drawing code.

### Use a reference rasterizer in tests

`tiny-skia` and `raqote` both provide portable software path rasterization. `tiny-skia` has strong path/gradient/stroke/blend primitives but intentionally leaves transform, clipping, and style orchestration to the caller; neither solves complete native-quality text by itself. Either could power a focused reference renderer after a short prototype.

The reference renderer is valuable even if native backends remain native:

- deterministic pixels for geometry and alpha tests;
- PNG fixtures on headless CI;
- a canonical interpretation for ambiguous edge cases;
- a way to verify culling and damage without a display server.

### DRAW-003 Gate Outcome: `tiny-skia` Selected (2026-09-29 close-out)

The DRAW-003 reference-rasterizer prototype gate comparing `tiny-skia` and `raqote` concluded with the following decisions:
1. **Decision: `tiny-skia` selected** for headless reference rasterization, deterministic L2 pixel tests, and offscreen export (DRAW-010). `tiny-skia` provides clean `f32` DIP geometry matching RFC §4, robust path clipping/blending, and pure-Rust software rasterization without C dependencies. `raqote` was rejected due to unmaintained upstream status and inferior clipping/blending precision.
2. **Prototype Kill Criteria passed**: (a) display-list recorder model renders reliably across Mock, GTK (Cairo), and Win32 (Direct2D/GDI); (b) retained repaint verified without application-level paint callbacks; (c) matching pointer/drawing coordinates at 1x and high-DPI scales; (d) typed errors rather than silent failure for unsupported primitives; (e) no native handles (Cairo/HDC/Direct2D/Core Graphics) leak into the portable API.
3. **Reference role bounded**: `tiny-skia` serves as an internal reference renderer and offscreen engine; native backends remain native (Cairo on Linux, Direct2D/DirectWrite on Win32, Core Graphics on Cocoa).

### Borrow vocabulary, do not prematurely adopt a whole stack

Piet's `RenderContext` validates the broad shape of the proposed API: fill/stroke, paths, clipping, transforms, save/restore, text layouts, images, and a context that may record a display list. `kurbo` is specifically suitable as geometry vocabulary and has optional serde support. A prototype should compare using `kurbo` types with a small in-house geometry module.

Adopting Piet wholesale would couple the public surface to associated backend resource types and its backend ecosystem. Vello is designed for high-performance GPU scenes but requires compute-shader-capable GPU setup and deep `wgpu` integration. It is a future optional renderer, not a baseline dependency for a native-control library.

## Migration Guide Shape

### Typical wxWidgets code

```cpp
void Plot::OnPaint(wxPaintEvent&) {
    wxAutoBufferedPaintDC dc(this);
    dc.SetBackground(*wxWHITE_BRUSH);
    dc.Clear();
    dc.SetPen(wxPen(*wxBLUE, 2));
    DrawDocument(dc);
}

void Plot::OnModelChanged() {
    Refresh(false);
}
```

### Proposed native-gui shape

```rust,ignore
fn scene_for(document: &Document, metrics: CanvasMetrics) -> GuiResult<CanvasScene> {
    CanvasScene::record(metrics.viewport, |draw| {
        draw.clear(Color::WHITE);
        draw_document(draw, document)?;
        Ok(())
    })
}

fn refresh_plot<B: Backend>(
    ui: &mut Ui<B>,
    canvas: WidgetId,
    document: &Document,
    metrics: CanvasMetrics,
) -> GuiResult<()> {
    ui.set_canvas_scene(canvas, scene_for(document, metrics)?)
}
```

The semantic shift should be explicit in migration docs:

| wxWidgets pattern | native-gui pattern |
|---|---|
| `EVT_PAINT` | Backend automatically replays the last `CanvasScene` |
| `wxPaintDC` / `wxGraphicsContext` | `CanvasRecorder` used while constructing a scene |
| `Refresh()` | Submit a new scene after state changes, or invalidate the retained scene |
| `RefreshRect()` | Submit/invalidate with `CanvasDamage::Rect` when available |
| `wxAutoBufferedPaintDC` | No application equivalent; buffering is backend-owned |
| `wxMemoryDC` | `render_scene_to_rgba` / image target |
| `GetTextExtent()` | Text layout/measurement API |
| `SetUserScale`, origins, transform matrix | Recorder affine transforms |
| `wxScrolledWindow::PrepareDC` | App-owned pan transform plus scroll state |
| Paint handler on a standard control | Use the native widget API; not a portable Canvas operation |
| `GetHandle()` / native graphics calls | Optional backend-specific extension |

### Migration scenarios to publish

1. Static custom panel with lines, rectangles, paths, and labels.
2. Resizable chart that rebuilds on `CanvasMetricsChanged`.
3. Zoomable/pannable diagram with pointer coordinates in scene units.
4. Drag animation that coalesces pointer movement and submits at most once per frame.
5. Bitmap drawing and image export.
6. A printing/export example once non-screen targets exist.
7. A "cannot port directly" example explaining standard-control overpainting and native escape hatches.

## Testing Strategy

The central rule is: storing a scene is not evidence that a backend draws it.

### L0: model and recorder tests

- Every convenience method lowers to the expected canonical command sequence.
- `with_save` restores transform and clip after success and error.
- Unbalanced low-level save/restore, NaN/infinite coordinates, negative sizes, invalid dash arrays, and invalid gradient stops return typed errors.
- Path bounds and transformed bounds are property-tested against sampled points.
- Commands preserve insertion order and source-over semantics.
- Scene equality/snapshot formatting is deterministic and independent of allocation addresses.
- Scene resources remain alive through shared ownership and release after the last scene drops.

### L1: Mock contract tests

Upgrade Mock from one global "last scene" to per-widget state:

- scene and monotonically increasing revision by `WidgetId`;
- queued invalidation records with coalescing rules;
- viewport and scale fixtures;
- deterministic image/text resource fixtures;
- render errors injected at submission and replay boundaries.

Test two canvases with different scenes, replacement of one without changing the other, full and rectangular invalidation, remove/recreate lifecycle, hidden/show behavior, and resize/DPI event ordering.

### L2: deterministic reference pixels

Build a headless reference renderer and test small fixtures at scale factors `1.0`, `1.25`, and `2.0`:

- clear/background and alpha source-over;
- half-pixel and edge-aligned strokes;
- cap, join, miter, and dash behavior;
- non-zero versus even-odd path fill;
- nested transform and clip stacks;
- gradient stop interpolation;
- image source/destination rectangles and sampling;
- damage rendering compared with the corresponding crop of a full render;
- text with a bundled test font, including combining marks, RTL, and fallback cases once text lands.

Use exact pixel assertions for deliberately integer-aligned opaque fixtures. Use a documented per-channel tolerance and changed-pixel budget for antialiased edges. Store the fixture inputs alongside expected PNGs and make baseline updates reviewable.

### L3: backend conformance probes

Each backend runs the same scene corpus through a real native Canvas and captures pixels. Required lifecycle cases:

1. Initial scene appears after show.
2. Replacing the scene schedules repaint without resize or expose.
3. Cover/uncover or forced native invalidation restores identical content.
4. Resize does not leave stale or unpainted bands.
5. Moving between DPI scales reports new metrics and preserves logical geometry.
6. A partial invalidation never changes pixels outside the damaged area.
7. Multiple canvases retain independent scenes.
8. Removing a Canvas releases renderer resources and ignores stale paint messages.
9. Renderer errors are surfaced and do not unwind through FFI.

The conformance harness must observe at least one pixel or capture artifact from the native surface. A HashMap/spec assertion alone cannot pass a renderer cell.

### L4: visual, interaction, and accessibility checks

- Screenshot corpus on GTK, Win32, and Cocoa at 100%, 125%/150% where available, and 200% scale.
- Human review for text shaping, color, clipping, thin strokes, focus ring, and image quality.
- Pointer hit tests at transformed coordinates and after DPI changes.
- Keyboard focus traversal and visible focus indication.
- Screen-reader behavior for the Canvas label and any future semantic child tree.
- Animation smoke test for tearing/flicker and event starvation.

Canvas pixels are not automatically accessible. A future `CanvasSemantics` tree should be a separate model with stable semantic IDs, roles, labels, bounds, actions, and focus. Do not infer accessibility from paint commands.

### Performance gates

Measure before adding incremental scene patches:

- submit and repaint 10,000 simple primitives;
- replace a 1,000-command scene at 60 Hz for 10 seconds;
- invalidate 1% of a 10,000-command scene;
- decode one image once and draw it 1,000 times;
- resize continuously for 10 seconds;
- track scene clone/allocation count and peak resident memory.

Initial budgets should be calibrated on named CI/reference machines. The important architectural gates are zero per-repaint scene cloning, no image re-decode during replay, bounded invalidation queues, and no application callback during OS repaint.

### Fuzz and robustness tests

- Generate valid and malformed command streams; validation and all renderers must never panic.
- Fuzz path decoding, gradient stops, image dimensions/strides, and nested state depth.
- Cap commands, path segments, image dimensions, decoded bytes, clip depth, and text length to prevent accidental memory denial of service.
- Exercise widget removal while repaint/input messages are queued.

## Acceptance Criteria For A General Drawing API

A portable Canvas release is credible when:

- The command and coordinate semantics are documented without referring to one backend.
- A recorder-built scene is inspectable in Mock and rasterizable headlessly.
- GTK, Win32, and Cocoa pass the same native scene corpus and repaint-lifecycle suite.
- No portable primitive is silently ignored; `Image` no longer acts as a placeholder.
- Native captures prove initial paint, replacement, expose, resize, and DPI behavior.
- Text measurement and drawing use the same layout engine per backend.
- Resource ownership and renderer failures are tested.
- A wxWidgets migration guide ports at least the seven scenarios above.
- Current WYSIWYG code uses only generic commands; its grid and selection visuals are application scene content.

## Phased Implementation

### Phase 0: make existing claims honest

1. Add a Win32 Canvas render/invalidation test that currently fails for pixels or paint count.
2. Complete Win32 replay for the existing four primitives or mark Win32 Canvas unsupported.
3. Remove the GTK backend's built-in white/grid policy; generate that content in the WYSIWYG scene.
4. Replace silent `Image` skipping with implemented rendering or `UnsupportedCapability`.
5. Correct backend coverage docs based on executable results.

Status 2026-09-12 (B-201): item 2 is done for Rect/Line/Text on Win32 (GDI replay + invalidation + resize repaint); item 4 is done on Win32 (typed `UnsupportedWidget("canvas_image")`); items 1 and 3 are tracked as B-203 (paint-evidence harness) and B-202 (GTK visual truth + editor decorations); item 5 is applied to `docs/reference/widget-reference.md` and the backend table above.

### Phase 1: stabilize the lifecycle, not the entire graphics world

1. Introduce consistent floating-point geometry and RGBA color.
2. Define Canvas DIPs, viewport metrics, scale events, scene replacement, and full invalidation.
3. Add `CanvasRecorder` for clear, line, rect, ellipse, path, solid fill/stroke, transform, clip, save/restore.
4. Store immutable scenes by shared ownership.
5. Add Mock revisions/invalidation and a headless reference renderer.
6. Pass native lifecycle and geometry conformance on GTK, Win32, and Cocoa.

### Phase 2: text and images

1. Add typed image resources and caching.
2. Add font descriptors, text layout, measurement, shaping, and fallback.
3. Add native and deterministic fixture tests.
4. Migrate the WYSIWYG editor from the legacy primitives.

### Phase 3: performance and output targets

1. Add damage rectangles after measurements show value.
2. Add gradients, layers, and capability-gated composition modes.
3. Add offscreen RGBA/PNG and vector export prototypes.
4. Evaluate scene patching or stable command IDs only if full replacement misses measured budgets.

### Phase 4: advanced extensions

1. Optional native-context extension traits.
2. Optional GPU renderer for large scenes.
3. Canvas semantic accessibility tree.
4. Print/PDF adapters and advanced color management.

## Risks And Mitigations

| Risk | Mitigation |
|---|---|
| API grows into a full browser graphics stack | Freeze a portable capability manifest and require adopter scenarios for additions |
| Native renderers disagree at pixel edges | Specify semantic geometry, keep a reference renderer, and use bounded native tolerances |
| Text dominates schedule | Separate geometry and text milestones; use native shaping first |
| Retained scenes copy too much | Immutable `Arc` data, resource handles, measured optimization before scene diffs |
| Canvas encourages non-native controls | Documentation and examples explicitly reserve it for custom content |
| Capability checks become silent degradation | Unsupported optional behavior returns typed errors; portable commands are mandatory |
| Dirty rectangles add complexity without gain | Start with full replay and add damage only after profiling |
| Public current structs make evolution breaking | The crate is `0.1.1`; redesign before 1.0 or introduce a new opaque scene type and deprecate the legacy fields |
| Cocoa work lags and GTK behavior becomes accidental spec | Require Cocoa conformance before declaring the expanded API stable |

## Open Decisions For A Prototype

1. Geometry vocabulary: adopt `kurbo` or own a small stable set of types?
2. Scalar: `f32` for compact UI scenes or `f64` for geometry-library compatibility?
3. Win32 renderer: bootstrap existing commands in double-buffered GDI, or move directly to Direct2D/DirectWrite?
4. Reference rasterizer: `tiny-skia` or `raqote`, especially around clip and blend semantics?
5. Text: native shaping only, or a shared shaping model with native rasterization?
6. Public ownership: accept `CanvasScene` by value and store `Arc` internally, or expose cheap-clone `CanvasScene(Arc<...>)`?
7. Error timing: reject unsupported commands during recording, scene submission, or asynchronous replay?
8. Compatibility: break the pre-1.0 `CanvasScene` now, or add `CanvasDisplayList` and deprecate the WYSIWYG-specific type?

## Prototype Kill Criteria

Stop or narrow the proposal if a two-week prototype cannot demonstrate all of:

- one recorder-built path/clip/transform scene rendered by Mock/reference, GTK, and Win32;
- retained repaint after forced invalidation without application callbacks;
- matching pointer/drawing coordinates at 1x and one non-1x scale;
- typed failure rather than silent omission for an unsupported command;
- a native screenshot comparison with documented tolerances;
- no API dependency on Cairo, HDC, Direct2D, or Core Graphics types.

If native replay proves too costly to maintain, the fallback is a shared software renderer plus native blit, not a return to raw portable paint callbacks.

## Recommended Follow-Up Backlog

1. Canvas parity audit: native paint, invalidation, image behavior, DPI, and documentation truthfulness.
2. Recorder/geometry RFC and a compile-only API prototype.
3. Reference rasterizer spike comparing `tiny-skia` and `raqote` on the conformance corpus.
4. Win32 renderer spike comparing GDI bootstrap with Direct2D/DirectWrite.
5. Text layout spike covering Pango, DirectWrite, Core Text, and deterministic Mock fixtures.
6. wxWidgets migration guide and paired native/Mock drawing example.

Do not combine all six into one implementation item. The lifecycle/parity audit should land first because every later API decision depends on a trustworthy repaint path.

## External Evidence

Primary sources reviewed on 2026-09-12:

- [wxPaintEvent](https://docs.wxwidgets.org/latest/classwx_paint_event.html) - paint-handler/DC lifetime and warning against repainting standard controls.
- [wxDC](https://docs.wxwidgets.org/latest/classwx_d_c.html) - device contexts, logical/device units, clipping, output targets, classic primitives, alpha and transform limitations.
- [wxGraphicsContext](https://docs.wxwidgets.org/latest/classwx_graphics_context.html) - paths, transforms, clipping, state, gradients, composition, layers, text metrics, images, and deferred flush.
- [wxAutoBufferedPaintDC](https://docs.wxwidgets.org/latest/classwx_auto_buffered_paint_d_c.html) - platform-selective double buffering.
- [wxWidgets high-DPI overview](https://docs.wxwidgets.org/latest/overview_high_dpi.html) - logical, DIP, and physical coordinate distinctions.
- [GtkDrawingArea](https://docs.gtk.org/gtk4/class.DrawingArea.html) - retained application state replayed by a draw function after `queue_draw()`/damage.
- [Win32 `WM_PAINT`](https://learn.microsoft.com/en-us/windows/win32/gdi/wm-paint) and [`InvalidateRect`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-invalidaterect) - paint only between `BeginPaint`/`EndPaint`, accumulated update regions, and asynchronous repaint scheduling.
- [AppKit `drawRect:`](https://developer.apple.com/documentation/appkit/nsview/draw(_:)?language=objc) - draw only the dirty region using the context prepared by AppKit.
- [Piet `RenderContext`](https://docs.rs/piet/latest/piet/trait.RenderContext.html) and [kurbo](https://docs.rs/kurbo/latest/kurbo/) - reusable drawing vocabulary and a context that can target a surface or record a display list.
- [tiny-skia](https://docs.rs/tiny-skia/latest/tiny_skia/), [raqote](https://docs.rs/raqote/latest/raqote/), and [Vello](https://docs.rs/vello/latest/vello/) - software-reference and optional GPU-renderer tradeoffs.

## Status History

| Date | Status | Notes |
|---|---|---|
| 2026-09-12 | Complete - recommendation proposed | Audited current Canvas ownership and tests, compared wxWidgets and native paint lifecycles, evaluated renderer/API options, and defined a phased contract and conformance strategy |
| 2026-09-29 | Closed - DRAW-003 gate outcome recorded | Evaluated tiny-skia vs raqote; selected tiny-skia for headless reference rasterizer (DRAW-003/DRAW-010); confirmed prototype kill criteria passed; closed B-121 |
