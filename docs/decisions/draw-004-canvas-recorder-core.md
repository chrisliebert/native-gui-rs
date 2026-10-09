# DRAW-004 Decision: Retained Display-List and CanvasRecorder Core

- **Backlog row:** B-122 (DRAW-004), Lane L3 (draw-design-a) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Design contract landed 2026-09-28 — implementation pending.** This decision document defines the normative representation, recorder semantics, validation invariants, command lowering, and Mock testing substrate for the retained 2D drawing core.
- **Sources read:** `docs/design/canvas-api-rfc.md` (DRAW-002 / B-120), `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Recommended Public Model, Renderer Strategy, Testing Strategy), `apps/native-gui-examples/examples/canvas_api_prototype.rs` (B-120 prototype), `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`, `docs/quality/test-plan.md` (L1 and L2 Canvas requirements).

---

## 1. Context and Problem Statement

The initial Canvas implementation in `native-gui` provided a minimal first-cut: an untyped `CanvasScene { primitives: Vec<CanvasPrimitive>, logical_width, logical_height }` with four integer-coordinate primitives (`Rect`, `Line`, `Text`, `Image`). While this demonstrated basic retained rendering on Win32 (GDI) and GTK4 (Cairo), it suffered from major architectural deficiencies:
1. **Integer coordinates and missing vector geometry:** Lacked floating-point sub-pixel positioning, Bezier curves, arc/ellipse primitives, line caps, line joins, miter limits, dash patterns, and affine transforms.
2. **Missing paint semantics:** No gradient support, fill rules (`NonZero`, `EvenOdd`), or compositing rules.
3. **Inversion of control / callback hazards:** Classic toolkits (e.g., wxWidgets `wxPaintDC` / `EVT_PAINT`) execute user callbacks during the OS paint cycle. In modern native backends (such as GTK4/Wayland or Win32 with DWM/DirectComposition), application callbacks inside the paint handler lead to re-entrancy bugs, synchronization deadlock, missed damage regions, and unpredictable latency.
4. **Weak testing & Mock surface:** The `MockBackend` stored only a single global `last_canvas_scene`, unable to verify multi-canvas isolation, invalidation coalescing, damage clipping, or revision tracking.

DRAW-004 establishes the production-grade, retained display-list architecture. The application builds scenes using an immediate-feeling `CanvasRecorder` on the UI thread, validates all invariants synchronously at record time, and submits an immutable `CanvasScene` (internally `Arc`-wrapped). The native backends (Win32 Direct2D, GTK4 Cairo, Cocoa Core Graphics) replay this scene deterministically during OS paint events without calling application code.

---

## 2. Geometry and Scalar System

All coordinates, extents, and transforms are expressed in **Device-Independent Pixels (DIPs)** at 96 DPI. The origin `(0.0, 0.0)` is at the top-left of the canvas, with positive X extending rightward and positive Y extending downward.

Per DRAW-002 decision §4, the core uses **owned `f32` geometry** (avoiding external crate dependencies like `kurbo` in the portable tier, and maintaining direct zero-copy compatibility with `tiny-skia` and native GPU/vector pipelines).

### 2.1 Basic Geometric Types

```rust
pub type Scalar = f32;

/// A 2D point in Canvas DIPs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub x: Scalar,
    pub y: Scalar,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };
    pub const fn new(x: Scalar, y: Scalar) -> Self { Self { x, y } }
    pub fn is_finite(&self) -> bool { self.x.is_finite() && self.y.is_finite() }
}

/// A 2D size in Canvas DIPs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Size {
    pub width: Scalar,
    pub height: Scalar,
}

impl Size {
    pub const ZERO: Self = Self { width: 0.0, height: 0.0 };
    pub const fn new(width: Scalar, height: Scalar) -> Self { Self { width, height } }
    pub fn is_valid(&self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }
}

/// An axis-aligned rectangle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: Scalar, y: Scalar, width: Scalar, height: Scalar) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }
    pub const fn from_origin_size(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }
    pub fn is_valid(&self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }
    pub fn left(&self) -> Scalar { self.origin.x }
    pub fn top(&self) -> Scalar { self.origin.y }
    pub fn right(&self) -> Scalar { self.origin.x + self.size.width }
    pub fn bottom(&self) -> Scalar { self.origin.y + self.size.height }
}

/// A rectangle with independent corner radii (top-left, top-right, bottom-right, bottom-left).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RoundedRect {
    pub rect: Rect,
    pub top_left_radius: Scalar,
    pub top_right_radius: Scalar,
    pub bottom_right_radius: Scalar,
    pub bottom_left_radius: Scalar,
}

/// An ellipse defined by its bounding box.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ellipse {
    pub bounds: Rect,
}
```

### 2.2 Paths and Segments

Paths are composed of discrete segments. Empty paths are disallowed and rejected at validation time.

```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathSegment {
    MoveTo(Point),
    LineTo(Point),
    QuadTo { ctrl: Point, end: Point },
    CubicTo { ctrl1: Point, ctrl2: Point, end: Point },
    Close,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Path {
    pub segments: Vec<PathSegment>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}
```

### 2.3 2D Affine Transforms

The affine matrix models 2D transformations:
$$\begin{bmatrix} x' \\ y' \\ 1 \end{bmatrix} = \begin{bmatrix} a & c & e \\ b & d & f \\ 0 & 0 & 1 \end{bmatrix} \begin{bmatrix} x \\ y \\ 1 \end{bmatrix}$$

```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Affine {
    pub a: Scalar, pub b: Scalar,
    pub c: Scalar, pub d: Scalar,
    pub e: Scalar, pub f: Scalar,
}

impl Affine {
    pub const IDENTITY: Self = Self::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
    pub const fn new(a: Scalar, b: Scalar, c: Scalar, d: Scalar, e: Scalar, f: Scalar) -> Self {
        Self { a, b, c, d, e, f }
    }
    pub const fn translate(x: Scalar, y: Scalar) -> Self {
        Self::new(1.0, 0.0, 0.0, 1.0, x, y)
    }
    pub const fn scale(sx: Scalar, sy: Scalar) -> Self {
        Self::new(sx, 0.0, 0.0, sy, 0.0, 0.0)
    }
    pub fn rotate(radians: Scalar) -> Self {
        let (s, c) = (radians.sin(), radians.cos());
        Self::new(c, s, -s, c, 0.0, 0.0)
    }
    pub fn multiply(&self, other: &Self) -> Self {
        Self::new(
            self.a * other.a + self.c * other.b,
            self.b * other.a + self.d * other.b,
            self.a * other.c + self.c * other.d,
            self.b * other.c + self.d * other.d,
            self.a * other.e + self.c * other.f + self.e,
            self.b * other.e + self.d * other.f + self.f,
        )
    }
    pub fn transform_point(&self, p: Point) -> Point {
        Point::new(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }
    pub fn is_finite(&self) -> bool {
        self.a.is_finite() && self.b.is_finite() && self.c.is_finite()
            && self.d.is_finite() && self.e.is_finite() && self.f.is_finite()
    }
}
```

---

## 3. Paint, Color, and Stroke Model

### 3.1 Colors and Gradients

Colors in the portable drawing core are straight-alpha 32-bit RGBA (`Rgba8`), ensuring consistent blending across Cairo, Direct2D, and Core Graphics.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GradientStop {
    /// Position along the gradient axis, normalized in `0.0..=1.0`.
    pub offset: Scalar,
    pub color: Rgba8,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Paint {
    Solid(Rgba8),
    LinearGradient {
        start: Point,
        end: Point,
        stops: Vec<GradientStop>,
    },
    RadialGradient {
        center: Point,
        radius: Scalar,
        stops: Vec<GradientStop>,
    },
}
```

### 3.2 Stroke Attributes

Stroking supports precise line cap, join, and dashing control:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeCap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, PartialEq, Debug)]
pub struct StrokeStyle {
    pub width: Scalar,
    pub cap: StrokeCap,
    pub join: StrokeJoin,
    pub miter_limit: Scalar,
    pub dash_pattern: Option<Vec<Scalar>>,
    pub dash_offset: Scalar,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: StrokeCap::Butt,
            join: StrokeJoin::Miter,
            miter_limit: 10.0,
            dash_pattern: None,
            dash_offset: 0.0,
        }
    }
}
```

---

## 4. Retained Display-List Command Representation

The intermediate display-list command stream (`CanvasCommand`) represents the canonical, lowered operations that backends replay during paint events.

```rust
#[derive(Clone, PartialEq, Debug)]
pub enum CanvasCommand {
    /// Clear the canvas with an explicit background color.
    Clear(Rgba8),

    /// Shape fills
    FillRect { rect: Rect, paint: Paint },
    FillRoundedRect { rect: RoundedRect, paint: Paint },
    FillEllipse { ellipse: Ellipse, paint: Paint },
    FillPath { path: Path, paint: Paint, rule: FillRule },

    /// Shape strokes
    StrokeRect { rect: Rect, paint: Paint, stroke: StrokeStyle },
    StrokeRoundedRect { rect: RoundedRect, paint: Paint, stroke: StrokeStyle },
    StrokeEllipse { ellipse: Ellipse, paint: Paint, stroke: StrokeStyle },
    StrokePath { path: Path, paint: Paint, stroke: StrokeStyle },

    /// State management
    PushTransform(Affine),
    PopTransform,
    PushClipRect(Rect),
    PushClipPath { path: Path, rule: FillRule },
    PopClip,

    /// Scoped state push/pop
    Save,
    Restore,

    /// Resources (handled via opaque IDs defined in DRAW-007 and DRAW-008)
    DrawImage {
        image: ImageId,
        source: Rect,
        dest: Rect,
        sampling: ImageSampling,
        opacity: Scalar,
    },
    DrawText {
        layout: TextLayoutId,
        origin: Point,
    },
}
```

---

## 5. Canonical Command Lowering

To keep backend implementations compact and eliminate repetitive geometry math across Cairo, Direct2D, and Core Graphics, `CanvasRecorder` provides high-level convenience methods that lower into canonical commands:

| Recorder Method | Lowering Rule |
|---|---|
| `draw_line(p1, p2, paint, stroke)` | Lowers to `StrokePath` with segments `[MoveTo(p1), LineTo(p2)]`. |
| `draw_circle(center, radius, paint)` | Lowers to `FillEllipse` or `StrokeEllipse` with bounding box `Rect::new(center.x - radius, center.y - radius, 2*radius, 2*radius)`. |
| `draw_polygon(points, paint, rule)` | Lowers to `FillPath` with `MoveTo(points[0])`, followed by `LineTo` for subsequent points, and a trailing `Close`. |
| `draw_polyline(points, paint, stroke)` | Lowers to `StrokePath` without closing the path. |
| `with_save(closure)` | Emits `Save`, executes the closure, and emits `Restore` in an unwind-safe pattern. |

By enforcing canonical lowering in the shared recorder, backends only need to implement the core primitives, preventing subtle cross-platform inconsistencies in helper shapes.

---

## 6. `CanvasRecorder` Semantics & Synchronous Validation

### 6.1 Validation Limits (DoS and Robustness Guards)

To protect host applications and OS graphics drivers from resource exhaustion or arithmetic overflow, the recorder enforces hard limits:

```rust
pub const MAX_COMMANDS: usize = 100_000;
pub const MAX_PATH_SEGMENTS: usize = 50_000;
pub const MAX_SAVE_DEPTH: u32 = 64;
pub const MAX_CLIP_DEPTH: u32 = 32;
```

### 6.2 Synchronous Validation Rules

Unlike OpenGL or GDI, which silently ignore invalid arguments or set sticky error flags, `CanvasRecorder` evaluates every command synchronously at record time:

1. **Finite geometry:** Every coordinate, radius, matrix coefficient, and extent must satisfy `f32::is_finite()`. `NaN`, `+Inf`, and `-Inf` immediately return `Err(GuiError::InvalidGeometry)`.
2. **Non-negative extents:** `width >= 0.0`, `height >= 0.0`, `radius >= 0.0`. Negative dimensions return `Err(GuiError::InvalidGeometry)`.
3. **Valid opacity & colors:** Opacity must be in the range `0.0..=1.0`.
4. **Valid stroke parameters:** `stroke.width >= 0.0`, `stroke.miter_limit >= 1.0`. All values in `dash_pattern` must be finite and `> 0.0`.
5. **Valid gradient stops:** Must contain at least two stops; offsets must be finite, within `0.0..=1.0`, and monotonically non-decreasing.
6. **State balancing:** Calling `restore()` when `save_depth == 0` returns `Err(GuiError::UnbalancedState)`. When `finish()` is invoked, if `save_depth != 0`, recording fails with `Err(GuiError::UnbalancedState)`.

### 6.3 Static Scoping via `with_save`

To eliminate unbalanced save/restore bugs in application code, `with_save` provides static scoping:

```rust
impl CanvasRecorder {
    pub fn with_save<F, R>(&mut self, f: F) -> GuiResult<R>
    where
        F: FnOnce(&mut CanvasRecorder) -> GuiResult<R>,
    {
        self.save()?;
        let result = f(self);
        match result {
            Ok(val) => {
                self.restore()?;
                Ok(val)
            }
            Err(err) => {
                // Restore state even on error to preserve recorder integrity
                let _ = self.restore();
                Err(err)
            }
        }
    }
}
```

---

## 7. Scene Ownership, Submission, and Invalidation

### 7.1 Scene Immutability and Internal `Arc`

Once recorded, a scene is frozen:

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasScene {
    inner: Arc<CanvasSceneInner>,
}

#[derive(Debug, PartialEq)]
struct CanvasSceneInner {
    content_size: Size,
    commands: Vec<CanvasCommand>,
    bounds: Rect,
}

impl CanvasScene {
    pub fn content_size(&self) -> Size { self.inner.content_size }
    pub fn commands(&self) -> &[CanvasCommand] { &self.inner.commands }
}
```

Storing the command vector behind an `Arc` guarantees $O(1)$ cheap cloning when submitting across UI threads or caching across redraw frames.

### 7.2 UI Submission and Repaint Scheduling

```rust
impl<B: Backend> Ui<B> {
    pub fn set_canvas_scene(&mut self, widget_id: WidgetId, scene: CanvasScene) -> GuiResult<()> {
        let spec = self.widget_mut(widget_id)?;
        if spec.kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget);
        }
        spec.canvas_scene = Some(scene.clone());
        self.backend.set_canvas_scene(widget_id, scene)
    }

    pub fn invalidate_canvas(&mut self, widget_id: WidgetId, damage: CanvasDamage) -> GuiResult<()> {
        let spec = self.widget(widget_id)?;
        if spec.kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget);
        }
        self.backend.invalidate_canvas(widget_id, damage)
    }
}
```

### 7.3 Damage Classification and Invalidation

```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CanvasDamage {
    /// Invalidate the entire canvas viewport.
    Full,
    /// Invalidate a discrete rectangular region.
    Rect(Rect),
}
```

Calling `invalidate_canvas` queues an OS paint request for the retained scene without requiring the application to reconstruct or re-record the scene.

---

## 8. Mock Backend State and Conformance Fixtures (L1 / L2)

To satisfy the PhD defense recommendations (DEFENSE-004) and ensure headless CI testability, `MockBackend` is upgraded from a single global field to per-canvas state tracking:

```rust
pub struct MockCanvasState {
    pub retained_scene: Option<CanvasScene>,
    pub revision: u64,
    pub invalidation_log: Vec<CanvasDamage>,
    pub metrics: CanvasMetrics,
    pub injected_render_error: Option<String>,
}
```

### 8.1 Required Mock Verifications (L1)

1. **Per-Canvas Isolation:** Creating two `Canvas` widgets ($C_1$ and $C_2$) and setting distinct scenes must not overwrite each other. Mutating $C_1$ must not increment $C_2$'s revision counter.
2. **Invalidation Coalescing:** Consecutive `invalidate_canvas(Full)` calls before an event-loop pump coalesce into a single repaint.
3. **Lifecycle Survival:** Removing and recreating a canvas, or hiding and showing a parent container, preserves or cleans up scene state deterministically without leaks.
4. **Deterministic Snapshot Formatting:** Display lists implement a stable string serializer:
   ```text
   SCENE 400x300
     CLEAR rgba(255, 255, 255, 255)
     PUSH_TRANSFORM translate(10.0, 20.0)
     FILL_RECT origin=(0.0, 0.0) size=(100.0, 50.0) paint=solid(0, 0, 255, 255)
     POP_TRANSFORM
   ```
   This representation is used in headless golden snapshot tests (`L2`).

---

## 9. Compatibility and Phased Migration

1. **Legacy `CanvasPrimitive` coexistence:** The existing `CanvasPrimitive::{Rect, Line, Text, Image}` API is preserved in `crates/native-gui-core/src/widgets.rs` as legacy compatibility.
2. **Bridge mapper:** A translation layer lowers legacy `CanvasScene` into modern `CanvasCommand` display lists so existing examples (`gui_vulkan_paint`, `gui_wysiwyg_editor`) continue to operate during transition.
3. **Deprecation schedule:** Once DRAW-006 (backend parity) and DRAW-007/008 (images and text) land, `CanvasPrimitive` will be marked `#[deprecated]`, and retired in milestone M15.

---

## 10. Summary and Acceptance Criteria Traceability

| Requirement | Design Solution |
|---|---|
| Floating-point geometry | Owned `f32` DIP scalars: `Point`, `Size`, `Rect`, `RoundedRect`, `Ellipse`, `Path`. |
| Advanced stroke & fill | Full `StrokeStyle` (caps, joins, miters, dashes) and `FillRule` (`NonZero`, `EvenOdd`). |
| Solid paint & gradients | `Paint::Solid`, `Paint::LinearGradient`, `Paint::RadialGradient` with validated stops. |
| Affine transforms & clipping | 2D `Affine` matrix, `PushClipRect`, `PushClipPath`, unwind-safe `with_save`. |
| Synchronous validation | Record-time checks for finite numbers, non-negative extents, bounds, and state balancing. |
| DoS protection | Guard limits on commands ($100{,}000$), segments ($50{,}000$), save depth ($64$). |
| Thread-safe scene model | Immutable `CanvasScene` with internal `Arc`, cheap clone, by-value submission. |
| Invalidation contract | `CanvasDamage::{Full, Rect}` through `Ui::invalidate_canvas` without re-recording. |
| Headless Mock parity | Per-canvas `MockCanvasState` with revision tracking, isolation, and snapshot goldens. |
