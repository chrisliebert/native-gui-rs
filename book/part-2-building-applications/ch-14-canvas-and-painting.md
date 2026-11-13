# Chapter 14 — Canvas, Surfaces, and Custom Painting

![Chapter 14 Illustration](../media/ch14-1792461544879-f0a6ccb2.jpg)

> **The Conspirators' Canvas**  
> *In a stone tower chamber lit by black candles, conspirators spread hand-drawn battle lines across the table under a crescent moon. One unmasks their true face while another inks new coordinates into an open ledger with a feather quill. An hourglass lies on its side and red wax seals bind the terms, drafting a visual realm that defies conventional rules.*
>
> **The Engineering Reality**  
> Native controls cover a window's chrome, but sooner or later you need a blank sheet of your own — a chart, a diagram, a paint area. This chapter covers the library's three answers: a `CanvasScene` you describe as a list of shapes, a `CanvasSurface` of raw pixels underneath it, and GPU surfaces (Vulkan on Windows and Linux, Metal on macOS) for when the content really needs a graphics card. Each lane draws with its own tools — GDI on Windows, Cairo on GTK, Core Graphics on macOS.

Native controls cover application chrome; they do not cover a drawing surface. Every
real product eventually needs one — a chart, a diagram, a paint canvas, a designer.
This chapter covers the library's answer: the **Canvas** widget with its retained
primitive scene, the **CanvasSurface** raster path beneath it, the pointer/keyboard
events that make it interactive, and the **VulkanCanvas** and **MetalCanvas** hosts
for GPU rendering beside ordinary controls.

**In this chapter:**

- `CanvasScene` and its four primitive types.
- `CanvasSurface`: raw RGBA pixels, shared and clipped.
- Pointer and keyboard events on a canvas.
- `VulkanCanvas`, `MetalCanvas`, and their handles: the native GPU boundary.
- Where each lane's canvas lands today.
- Patterns: retained scenes vs immediate repaint, and hit-testing.

## The retained scene: `CanvasScene`

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Drawing Board on Windows Win32](../../docs/screenshots/windows/apps/gui_drawing_board.png)](../../docs/screenshots/windows/apps/gui_drawing_board.png)<br><sub>Win32 Native</sub> | [![Drawing Board on macOS Cocoa](../../docs/screenshots/macos/apps/gui_drawing_board.png)](../../docs/screenshots/macos/apps/gui_drawing_board.png)<br><sub>Cocoa AppKit</sub> | [![Drawing Board on Linux GTK4](../../docs/screenshots/linux/apps/gui_drawing_board.png)](../../docs/screenshots/linux/apps/gui_drawing_board.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 14.1: The Drawing Board example combines native platform controls with a Canvas drawing surface across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_drawing_board), rendering upright seed artwork across all three desktop backends.*

A canvas scene is a **logical drawing surface** described as data:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{CanvasPrimitive, CanvasRect, CanvasScene, Color, Ui, WidgetKind};

fn main() -> native_gui::GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let canvas = ui.create(WidgetKind::Canvas, None)?;

    let mut scene = CanvasScene::new(720.0, 480.0);      // logical size
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect { x: 40, y: 40, width: 200, height: 120 },
        fill: Some(Color::rgb(0x4D, 0x9B, 0xE6)),
        stroke: Some(Color::rgb(0x1F, 0x1F, 0x1F)),
        stroke_width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (0, 0), to: (720, 480), color: Color::rgb(0xB0, 0x2A, 0x2A), width: 1,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (48, 56), text: "Hello, canvas".into(), color: Color::rgb(0x1F, 0x1F, 0x1F), size: 14,
    });

    ui.set_canvas_scene(canvas, &scene)?;
    Ok(())
}
```

Four primitive types exist: **Rect** (fill + optional stroke), **Line**, **Text**,
and **Image** (a rect plus a source path). The scene carries its logical dimensions;
backends paint it into the widget's actual bounds.

Why retained (a scene) rather than immediate (paint callbacks)? The same reason the
whole library is retained: it maps cleanly onto every lane's native drawing model —
GTK DrawingArea, Win32 GDI, AppKit `NSView` — without forcing a reentrant callback
contract into the shared model. You update the scene when the data changes (dirty
flags again), not every frame.

```mermaid
flowchart TD
    subgraph SHARED["Shared Canvas Abstraction (Data, No Paint Callbacks)"]
        SCENE["CanvasScene (Logical Dimensions)"]
        PRIMS["CanvasPrimitive\nRect | Line | Text | Image"]
        SCENE --> PRIMS
    end

    subgraph SEAM["Backend Trait"]
        HOOK["set_canvas_scene(id, scene)"]
    end

    subgraph RENDERERS["Native Platform Graphics Substrates"]
        W32["Win32: GDI\nWM_PAINT & BitBlt Surface"]
        GTK["GTK4: Cairo Context\nGtkDrawingArea Draw Signal"]
        COCOA["macOS: Core Graphics\nNSView drawRect"]
        MOCK["Mock: In-Memory Scene Capture\nDeterministic Coordinate Verification"]
    end

    SHARED --> HOOK
    HOOK --> W32
    HOOK --> GTK
    HOOK --> COCOA
    HOOK --> MOCK
```
*Figure 14.2: The Retained Canvas Architecture: declarative scene primitives mapped down to native 2D platform contexts and hardware-isolated GPU surfaces.*

> **Honesty.** GDI's limitations are *declared, not hidden*: a Win32 scene containing
> `CanvasPrimitive::Image` is rejected with
> `UnsupportedWidget("canvas_image")` rather than silently dropping the image
> (`docs/guides/backend-development.md`). If your design needs images on every lane today,
> check the matrix before committing; the WYSIWYG builder's scene usage
> (Chapter 32) is the living reference for what ships where.

## The raster path: `CanvasSurface`

Scenes are vectors; sometimes you have pixels. `CanvasSurface` wraps a row-major
RGBA8 buffer and paints it **beneath** the scene:

> **One thread repaints.**
> When replacing a raster surface via `ui.set_canvas_surface`, the backend atomically updates its shared surface reference and queues a standard native invalidation request on the main UI thread (`InvalidateRect` on Win32, `queue_draw` on GTK, `setNeedsDisplay:YES` on Cocoa). The library does not emit custom GPU compositor fences or hook into host OS compositor internals; presentation order follows the native event loop's paint dispatch cycle. Worker threads updating surfaces must post updates to the UI thread via `UiProxy`.

```rust
use native_gui::CanvasSurface;

let surface = CanvasSurface::from_rgba(width, height, pixels)?;  // validates size
ui.set_canvas_surface(canvas, &surface)?;
```

Design notes straight from the source:

- **Validated**: zero dimensions or a mismatched buffer length are `GuiError::Backend`
  errors — malformed pixel data cannot reach a lane.
- **Shared cheaply**: the buffer sits behind an `Arc`, so cloning a surface into the
  spec, the backend, and a paint property is a refcount bump.
- **Clip and composite**: backends clip the surface to the widget and draw it under
  the retained scene, so you can combine a bitmap underlay (a photo, a rendered
  chart) with vector overlays (selection frames, handles) in one canvas.

This is the interface the paint program uses for its committed strokes while the
in-progress stroke lives in the scene (Chapter 30), and it is the seam where a full
typed image-resource system (source rectangles, sampling) is planned — tracked in
`docs/design/canvas-api-rfc.md` (`B-125` scope).

> **Platform note: Coordinate normalization across backends.**
> Standard AppKit `NSView` hierarchies place the coordinate origin at the lower-left corner with the vertical axis pointing upward, the opposite of Win32 GDI and GTK4 Cairo, where (0, 0) is the top-left corner. Native GUI normalizes this seam at the native subclass layer: `NativeGuiCanvasView` overrides AppKit's `isFlipped` selector to return `YES`, and passes `respectFlipped: YES` to `drawInRect:` when blitting `CanvasSurface` buffers (`B-1331`). In-memory document-buffer pixel arrays remain upright with top-left origin semantics across backends; this guarantees deterministic document-buffer manipulation in application logic, ensuring that raster buffer blits render upright across desktop backends as pictured in Figure 14.1.

The trait defaults keep lanes consistent here too: `set_canvas_surface` defaults to
`UnsupportedWidget("set_canvas_surface")`, so an app built on surfaces degrades
loudly on a lane that cannot paint them.

## Input: pointer and keyboard

A canvas that cannot be clicked is a picture. The shared model delivers three
pointer events and the keyboard pair, scoped to the widget:

```rust
UiEvent::PointerDown { widget_id, x, y, button }
UiEvent::PointerMove { widget_id, x, y }
UiEvent::PointerUp   { widget_id, x, y, button }
UiEvent::KeyDown / KeyUp { widget_id, key, ctrl, shift, alt }
```

Implementation notes that surface as application-visible behavior:

- `x` and `y` are widget-local logical pixels at the 96-DPI baseline when the
  event reaches your handler. `Ui` divides backend-provided coordinates by
  `max(Backend::widget_scale_factor(widget_id), 1.0)` once before returning each
  pointer event; the backend method defaults to `1.0`, and values below `1.0`
  are identity. Do not project a returned event again with
  `Ui::logical_pointer_projection`—that helper is for raw positions outside the
  event stream. Native-lane conformance remains tracked by B-1020. `button` is
  the backend's native button code (design for the common values; validate
  oddities rather than assuming 1 = left everywhere).
- The lanes take pointer *capture* seriously — Win32 uses `SetCapture`/`ReleaseCapture`
  on the custom canvas class so drags that leave the widget still deliver
  `PointerMove`; GTK uses drawing-area controllers with focus handling. The event
  order is tested headlessly (`functional_canvas_input_events_preserve_order`).
- Keyboard on canvas requires focus: canvases are focusable in the default table
  (Chapter 9), and the lane must apply focus for keys to arrive — behavior tracked
  with the focus workstream (`B-224`).

The interactive pattern — the WYSIWYG editor's canvas — is exactly the loop you
would write:

1. `PointerDown`: hit-test the scene; if a handle is hit, arm a resize drag; else
   select the topmost node or start placing a new one.
2. `PointerMove`: update a *pending* geometry (and snap, if the app wants); repaint
   by replacing the scene.
3. `PointerUp`: commit the change to the core (which may push an undo command).

All the interesting parts — hit-testing, thresholds, snapping — are core logic with
unit tests (the editor's `hit_test` and 3 px drag threshold live in
`apps/native-gui-builder/src/wysiwyg/`); the canvas is presentation.

## The GPU boundary: `VulkanCanvas`

For genuinely GPU-rendered content, `VulkanCanvas` is a native *host surface* beside
ordinary controls on the Win32 and GTK4 lanes — not a custom renderer for the whole
app. Query `ui.gpu_surface_capabilities()` or
`ui.supports_capability("vulkan_surface")` before creating one. Cocoa reports the
surface unavailable and returns `UnsupportedCapability("vulkan_surface")`, rather
than treating the known `WidgetKind` as unsupported. CAP-026 also provides
`GpuDegradationPolicy`; only Mock currently simulates placeholder and 2D fallback
creation, and the native fallback renderers for a refused `VulkanCanvas` remain
unimplemented.
Apple Silicon gets native GPU content through a first-class widget instead:
`WidgetKind::MetalCanvas` renders into a `CAMetalLayer`. Query
`ui.supports_capability("metal_surface")` before creating one — Cocoa implements
it, and `ui.metal_canvas_handle(id)` returns the `NSView`, `CAMetalLayer`, and
`MTLDevice` pointers — while the Win32 and GTK4 lanes report `metal_surface`
unavailable and refuse creation with `UnsupportedCapability("metal_surface")`.
`Ui::draw_demo_cube` works on both canvas kinds, and the repository ships the
Metal cube demos `gui_gpu_paint` and `gui_widget_metal_canvas` (B-1155).
See the [decision record](../../docs/decisions/cap-026-gpu-surface-contract.md)
and [current testing matrix](../../docs/quality/testing-matrix.md#gpu-surface-capability-status).

```rust
let canvas = ui.create(WidgetKind::VulkanCanvas, None)?;
ui.set_size(canvas, 640, 480)?;
ui.attach(window, canvas)?;

match ui.vulkan_canvas_handle(canvas)? {
    native_gui::VulkanCanvasHandle::Win32 { hwnd, hinstance } => { /* vk::Win32Surface */ }
    native_gui::VulkanCanvasHandle::X11 { window, display } => { /* vk::XlibSurface */ }
    native_gui::VulkanCanvasHandle::Wayland { surface, display } => { /* vk::WaylandSurface */ }
    native_gui::VulkanCanvasHandle::Mock { token } => { /* no GPU in CI */ }
}
```

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Vulkan paint surface on Windows Win32](../../docs/screenshots/windows/demos/gui_gpu_paint.png)](../../docs/screenshots/windows/demos/gui_gpu_paint.png)<br><sub>Win32 Vulkan</sub> | [![Vulkan paint surface on macOS Cocoa](../../docs/screenshots/macos/demos/gui_gpu_paint.png)](../../docs/screenshots/macos/demos/gui_gpu_paint.png)<br><sub>Cocoa Metal</sub> | [![Vulkan paint surface on Linux GTK4](../../docs/screenshots/linux/demos/gui_gpu_paint.png)](../../docs/screenshots/linux/demos/gui_gpu_paint.png)<br><sub>GTK4 Vulkan</sub> |

*Figure 14.3: GPU canvas demo comparing Vulkan (Windows, Linux) and Metal (macOS) rendering paths across distinct viewport states (gui_gpu_paint). The committed captures show aligned application titles and controls with per-backend rendering differences: Windows and Linux GTK display light viewports with Spin cube (checked) and Speed 1 controls, while macOS Cocoa renders the cube under Metal on the same light viewport, with a different pose and face colours (red, yellow and purple faces showing); static PNG captures demonstrate backend handle initialization rather than runtime GPU throughput or framerate parity.*

The handle enum is the chapter's other big idea: **platform differences as data.**
Your surface-creation code matches once and owns one branch per native variant;
check `gpu_surface_capabilities` first, since not every backend can vend a handle.
On Mock you get a token and can test everything except pixels. The
repository ships a full animated-cube demo behind the `vulkan-demo` feature
(`gui_widget_vulkan_canvas`), including the ash setup, so the wiring is copyable
rather than approximate.

`Ui::draw_demo_cube(canvas)` exists as a lane-level convenience for demos. Treat it
as what it is — a built-in demo, not an API — and build your real content on the
handle. It is also the fallback the shipped examples themselves rely on: with the
`vulkan-demo` feature off, the Win32 and GTK lanes paint the built-in cube through
their own paint paths (GDI on the control's HDC and a cairo draw func on the drawing
area respectively), and the flag replays on every repaint, so the demo survives
resizes and window redraws.

> **Frozen frames for screenshots.**
> Animated GPU rendering loops introduce frame-to-frame nondeterminism into visual regression suites. The library's GPU demos (`gui_gpu_paint`, `gui_widget_metal_canvas`) honor the `NATIVE_GUI_SCREENSHOT_MODE` environment variable: when set, the rotation timer is disabled, the cube freezes at a fixed angle (0.7 radians), and the initial frame is presented synchronously (`B-1334`). Screenshot captures across Win32, GTK4, and Cocoa thereby produce deterministic, repeatable perceptual hash fingerprints in automated QA pipelines.

## Choosing your drawing tool

| Need | Use | Why |
|---|---|---|
| Charts, diagrams, wireframes, selection UI | `CanvasScene` | Retained data; consistent across lanes; cheap updates |
| Bitmap underlays, rendered buffers, photo content | `CanvasSurface` (+ scene overlays) | Raw pixels with vector on top |
| Animated GPU content, 3D, video-ish pipelines | `VulkanCanvas` (Win32/GTK4) or `MetalCanvas` (Cocoa) | Native surface where provided; each lane refuses the other API with `UnsupportedCapability` |
| Everything else | Native widgets | That is the whole point of the library |

A pragmatic ordering for most apps: start with native widgets; add a scene when you
need custom visuals; add a surface when you need pixels; reach for Vulkan only when
the content is genuinely GPU-shaped. Each step is a real cost, and the library is
designed so you never pay one before you need it.

## Summary

- Canvas scenes are retained data (Rect/Line/Text/Image) set with
  `set_canvas_scene`; update on change, not per frame.
- `CanvasSurface` paints validated, shared RGBA8 pixels beneath the scene; lanes
  without support refuse loudly.
- Pointer (`Down/Move/Up` with capture) and keyboard events make canvases
  interactive; event ordering is contract-tested.
- `VulkanCanvas` exposes Win32/GTK4 native handles and a Mock token; `MetalCanvas`
  is the macOS counterpart. Query `Ui::gpu_surface_capabilities` (or
  `supports_capability`) before creation; a lane without the surface refuses with
  `UnsupportedCapability`, and non-strict fallbacks are currently Mock
  simulations, not native renderers.
- Lane gaps (like Win32 scene images) are typed rejections, not silent drops; check
  the matrix for your feature set.

## Try it

1. Build a small line chart from a `Vec<f32>` into a `CanvasScene` (axes as Lines,
   data as a polyline, labels as Text). Drive it from a `Signal` and update the
   scene only when values change.
2. Make it interactive: on `PointerMove`, hit-test each data point within a radius
   and show a tooltip label near the cursor. Keep the hit-test a pure function of
   (points, x, y) and unit-test it.
3. Reproduce the Vulkan demo's handle match and observe the `Mock` variant: run the
   example with default features and find where the token path is taken.

*Sources:* `crates/native-gui-core/src/widgets.rs` (`CanvasScene`, `CanvasPrimitive`, `CanvasSurface`),
`crates/native-gui-core/src/ui.rs` (`set_canvas_scene`, `set_canvas_surface`, `vulkan_canvas_handle`),
`apps/native-gui-examples/examples/gui_drawing_board.rs`, `apps/native-gui-examples/examples/canvas_api_prototype.rs`,
`docs/design/canvas-api-rfc.md`, `docs/prds/prd-paint-app.md`,
`docs/decisions/cap-026-gpu-surface-contract.md`, `docs/quality/testing-matrix.md`,
`README.md` (ash sketch).

**Next:** [Chapter 15 — Background Work and Async UI](ch-15-background-work.md) →
