# Canvas API RFC (frozen decisions for DRAW-002 / B-120)

Status: **frozen 2026-09-12** (backlog-dev, B-120). Derived from
the internal `architecture-drawing-api-wxwidgets-migration-spike` doc
("Recommended Public Model"). Implementation rows B-121–B-131 consume these
decisions; changing one requires a new backlog record and a superseding note
here.

> **1.0 implementation status note:** `CanvasScene`, `CanvasSurface`,
> `Ui::set_canvas_scene`, and `Ui::set_canvas_surface` (`PA-101a`, see §8 below)
> are implemented in `1.0.0`. The additional RFC-proposed image/invalidation and
> extended failure/metrics APIs (`Ui::load_canvas_image`,
> `Ui::invalidate_canvas`, `UiEvent::CanvasRenderFailed`,
> `UiEvent::CanvasMetricsChanged`) remain frozen design-spec proposals and are
> not part of the `1.0.0` `Ui` / `UiEvent` API.

The compile prototype that fixes the vocabulary in code lives in
`apps/native-gui-examples/examples/canvas_api_prototype.rs` (backend-free, test-only semantics).

## 1. Scope

- Portable drawing is legal only on `WidgetKind::Canvas`.
- A Canvas is an ordinary child widget: it cannot paint over sibling native
  controls, capture their input, or compose transparently above them.
- Overlays (handles, badges, floating shell) are future widgets with explicit
  stacking and hit-testing, not Canvas modes.
- There is no portable `PaintEvent` callback. Backends replay a retained
  display list without calling application code during OS paint.

## 2. Coordinates and units

- Origin: top-left; positive axes: right (x), down (y).
- Unit: one device-independent pixel (DIP) at 96 DPI; stroke width `1.0` is one
  DIP.
- Pointer events use the same origin and unit as drawing commands.
- Physical size is `logical * scale_factor`, rounded by the backend.
- `f32` is the frozen scalar type (see §4) and all geometry must be finite;
  hairline control, if ever needed, is a distinct `StrokeWidth::Hairline`
  capability rather than overloading `0.0`.

## 3. Scene model and ownership

- A scene is an **immutable display list**: `CanvasScene { content_size,
  commands }`.
- `Ui::set_canvas_scene(widget_id, CanvasScene)` replaces the current scene
  atomically on the UI thread and schedules a full-canvas repaint.
- Scenes are immutable once recorded; backends and the Mock store them behind
  an **internal `Arc`** (the public API passes the scene by value, cloning is
  the caller's option via `CanvasScene: Clone`).
- The retained scene is replayed for every OS paint/expose request until it is
  replaced or the widget is removed; replay never calls application code.
- Clipping replay to the OS damage region is allowed when practical and must
  not change output.
- `content_size` is the logical design surface. It is **not** the viewport and
  scenes are **not** auto-fitted: content is clipped to the viewport and
  applications implement zoom/pan with transforms.

## 4. Geometry: owned, `f32` (decision)

Decision: **owned geometry types with `f32` scalars**; no `kurbo` dependency in
the portable tier.

- Rationale: UI-scale scenes do not need `f64`; smaller display lists and
  direct compatibility with the candidate reference rasterizers (`tiny-skia`
  is `f32`-based) matter more than precise large-coordinate math.
- `kurbo` may appear inside the B-121 reference-renderer spike as an internal
  detail, but it must not appear in `CanvasScene`, the recorder, or the
  `Backend` contract.
- Types: `Point`, `Size`, `Rect`, `RoundedRect`, `Ellipse` (rect-based),
  `Affine`, and a segmented `Path` (`MoveTo`/`LineTo`/`QuadTo`/`CubicTo`/
  `Close`). Colors are `Rgba8` (straight alpha) in the portable tier.

## 5. Recorder semantics and error timing (decision)

Decision: **synchronous validation at record time; renderer failures are
events.**

- `CanvasScene::record(content_size, |draw| ...)` returns `GuiResult`-shaped
  errors synchronously for: non-finite geometry, negative extents, out-of-range
  opacity, unbalanced `save`/`restore` detected at `finish`, save-depth and
  command-count limits exceeded, and invalid dash/miter values.
- `with_save(closure)` statically balances state restoration; low-level
  `save()`/`restore()` exist for generated code and must return an error when
  unbalanced (`restore` without `save`, or leftover depth at `finish`).
- Portable commands are never silently skipped: unsupported commands fail
  submission (record time) or capability checks; renderer/runtime failures
  surface as `UiEvent::CanvasRenderFailed { widget_id, message }`.
- Replay errors (`CanvasRenderFailed`) are reserved for runtime failures
  (device loss, resource eviction, native error paths), not for API misuse.

## 6. Command vocabulary (portable tier)

- Clear/background: explicit `clear(color)` or transparent default (§7).
- Shapes: fill/stroke for rect, rounded rect, ellipse, and path; fill rules
  non-zero and even-odd.
- Paint: RGBA solid colors; linear and radial gradients in the portable tier
  once all backends pass the gradient scenario (B-121 gate).
- Stroke: width, cap, join, miter limit, dash pattern.
- State: affine transform, rectangular and path clipping, save/restore.
- Text: `draw_text(TextLayoutId, Point)` — text is layout, not a string
  primitive (see §9).
- Images: `draw_image(ImageId, source_rect, dest_rect, sampling, opacity)`
  (see §8); sampling is `Nearest | Linear`.
- Layer opacity/source-over composition are added only after all reference
  backends pass B-124.
- wxDC conveniences (circles, polygons, flood fill, `GetPixel`) are recorder
  conveniences lowered to paths or explicit non-goals; do not copy the wxDC
  surface.

## 7. Background and clear policy

- Default: **transparent**; the widget's configured background shows through.
- `clear(color)` sets an opaque background as an ordinary first command; grid
  dots, selection frames, handles, snap guides, and placeholder glyphs are
  **application scene content** (the WYSIWYG builder), never backend-injected
  (B-202 removes the GTK legacy behavior).

## 8. Images and text as resources

- Images: stable `ImageId` handles minted by `Ui::load_canvas_image(...)`
  (in-memory RGBA first, encoded PNG/JPEG behind the existing image-loading
  policy). Decode once; cache native resources by ID; source rects are in
  physical image pixels, destination rects in Canvas DIPs; decode failures are
  reported at load, never silently skipped; resources release when the last
  handle and referencing scene are gone.
- Text: `FontDescriptor` (family fallback list, size, weight, style, stretch),
  layout width/wrap/alignment/line spacing, locale/direction inputs,
  top-left layout origin, and `measure_text`/layout metrics from the same
  engine that draws. Start with **native shaping** (Pango/DirectWrite/Core
  Text); parity is semantic, not glyph-identical. Deterministic fixtures use a
  bundled test font.

## 9. Viewport, metrics, and invalidation

- `CanvasMetrics { viewport: Size, scale_factor: f32 }`, reported through
  `UiEvent::CanvasMetricsChanged` after realization, allocation changes, and
  per-monitor DPI changes; consecutive metrics events may be coalesced.
- `CanvasDamage::{Full, Rect}`; `set_canvas_scene` equals `Full` initially;
  `Ui::invalidate_canvas(id, damage)` replays the retained scene without
  replacement; scene submission with damage is added for animation/editor
  workloads in B-127.
- No synchronous `force_update` promise: the contract guarantees queued
  repaint, not immediate pixels.
- During resize the backend paints the old scene immediately; the application
  may submit a viewport-specific replacement.

## 10. Capability tiers

- **Portable**: RGBA clear/fill/stroke; rect/ellipse/path geometry; affine
  transforms and intersecting clips; solid paint (+ gradients after the gate);
  stroke caps/joins/dashes; native-shaped text with specified layout inputs;
  RGBA images with nearest/linear sampling; retained repaint, full
  invalidation, viewport/scale reporting.
- **Capability-gated**: advanced blend modes, path booleans, backdrop
  filters, color management, readback, transparent native child surfaces,
  printer targets, partial-damage optimization. Unsupported operations return
  `GuiError::UnsupportedCapability` and never silently disappear.
- **Native extension tier**: feature-gated backend modules (Cairo,
  Direct2D/HDC, CGContext access) with callback-scoped lifetimes, panic
  containment, and prominent non-portability. They never count as portable
  parity (B-130).

## 11. Compatibility plan for the current `CanvasScene`

The first-cut `CanvasScene { primitives: Vec<CanvasPrimitive>, logical_width,
logical_height }` is a **legacy scene** until the implementation rows land:

1. B-122–B-126 build the new model alongside it; current backends keep
   replaying legacy scenes (GTK Cairo, Win32 GDI since B-201, Cocoa
   `NativeGuiCanvasView` since B-191).
2. Legacy primitives map to the new vocabulary 1:1
   (`Rect`→fill/stroke rect, `Line`→path stroke, `Text`→layout once §8 lands,
   `Image { source: String }`→typed image resource).
3. After B-126/B-125 land, `CanvasPrimitive` and the legacy `set_canvas_scene`
   shape are deprecated with a migration note; B-131 migrates examples and
   removes the legacy path.
4. `logical_width`/`logical_height` map to `content_size`.

## 12. Renderer targets (decision targets, not portable API)

- GTK4: Cairo (geometry) + Pango (text).
- Win32: Direct2D + DirectWrite + WIC as the production path (B-123); GDI
  remains only for the legacy replay path.
- Cocoa: Core Graphics + Core Text/Image I/O in a flipped `NSView`.
- Reference rasterizer: `tiny-skia` behind a dev-only feature, gated by the
  two-week B-121 prototype (kill criteria in the spike).

## 13. Explicit non-goals

- Painting over arbitrary native controls; transparent native child surfaces.
- Portable `PaintEvent`/immediate-mode callbacks.
- `GetPixel`/readback, screen capture, and printer document lifecycle
  (`StartDoc`, page setup) on the recorder — these are separate capability or
  target APIs at most.
- Exposing raw `cairo_t`, HDC/Direct2D, or `CGContext` types in the portable
  tier.
- Auto-fit/zoom/scroll semantics on the Canvas itself; applications compose
  transforms or scroll containers.
- GPU/compute-shader baseline requirements (Vello-class renderers stay
  optional, B-130).
- Runtime JS-like scriptability, HTML, or vector-format export on the
  recorder; export targets live around scenes (B-128).

---

## Superseding note: PA-101a full-canvas raster surface (2026-09-13, B-272)

The paint application (`docs/prds/prd-paint-app.md`) needs one capability before
B-122/B-124/B-125 can generalize it: display an application-owned RGBA buffer
on a Canvas and replace it as the document changes. Per the change policy at
the top of this document, B-272 records the superseding, additive extension
that unblocks it:

- `CanvasSurface` is an immutable, cheap-to-clone RGBA8 buffer
  (`Arc<Vec<u8>>`, row-major, `width * height * 4` bytes) with synchronous
  construction-time validation. It is an *input* to the affected Canvas only;
  it is not a scene primitive and does not mint resource handles.
- `Ui::set_canvas_surface(canvas, &surface)` attaches it to a
  `WidgetKind::Canvas`; the surface paints **beneath** the retained scene and
  is clipped to the canvas widget. Scene primitives remain the overlay
  channel (apps may draw annotations above the raster); the paint shell
  refreshes the surface per pointer move because the engine keeps live
  previews in the buffer, and relies on B-127 for damage-based optimization
  later.
- Backends composite the surface over the canvas background, so transparent
  pixels display as the canvas background (the paint app's white canvas)
  while the stored document keeps true alpha for PNG export. Replacement
  repaints immediately; backends without an override return the typed
  `UnsupportedWidget("set_canvas_surface")` error rather than drawing
  nothing silently.
- Full resources from section 8 (`ImageId` handles minted by
  `Ui::load_canvas_image(...)`, `draw_image` with source rectangles, sampling,
  opacity, DPI variants, and scene-held lifetime) remain B-125's scope. When
  B-125 lands, `CanvasSurface` either folds into the resource model as a
  full-canvas layer or survives as a documented convenience; this note is the
  compatibility record either way.
- Partial invalidation stays with B-127: B-272 repaints the whole surface on
  replacement and claims no damage tracking, culling, or performance
  budgets beyond "replacement is one pass over the buffer".
