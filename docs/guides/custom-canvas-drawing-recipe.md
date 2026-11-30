# Custom Canvas Drawing and Animation Recipe

> Architectural Contract: [DRAW-002 Canvas API RFC](../design/canvas-api-rfc.md)  
> Decision Specifications: [DRAW-004 Retained Display-List Core](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/draw-004-canvas-recorder-core.md) · [DRAW-009 Canvas Damage Scheduling](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/draw-009-canvas-damage-scheduling.md)  
> Tracking Item: `B-614`

While standard native widgets (buttons, text inputs, splitters, tree views) provide the shell of desktop applications, specialized domains—such as data visualizers, CAD viewports, node graph editors, digital audio workstations, oscilloscope monitors, and vector illustration tools—require a dedicated, high-performance 2D drawing canvas.

`Native GUI` (`native-gui`) delivers 2D drawing through [`WidgetKind::Canvas`](../../crates/native-gui-core/src/widgets.rs). Unlike traditional GUI toolkits that invert control by executing immediate-mode paint callbacks during operating system expose loops, `native-gui` employs an **atomic, retained display-list architecture**. The application records or mutates an immutable scene representation on the UI thread, and native platform engines (Direct2D/GDI on Windows, Cairo/Pango on Linux, Core Graphics/AppKit on macOS) replay that scene deterministically at native compositor refresh rates.

This recipe provides a comprehensive architectural guide and practical recipes for constructing retained display lists, lowering primitives across native platforms, managing device-independent coordinates, building interactive manipulation tools, and implementing rock-solid 60 FPS animation loops without memory leaks or frame drops.

---

## 1. Architectural Foundation: Retained Display Lists vs. Immediate Callbacks

### The Immediate-Mode Callback Hazard

Legacy desktop toolkits (such as wxWidgets with `wxPaintDC` or Win32 raw `WM_PAINT` handling) require user code to execute during operating system paint dispatch:

```text
OS Window Manager Expose  ──>  Native Event Loop  ──>  Application Paint Callback  ──>  Driver Rasterization
      (Deadlock Risk)               (Stalled)              (Allocation / Crash)
```

In modern desktop environments (Windows Desktop Window Manager / DirectComposition, Linux Wayland compositors, and macOS Quartz Compositor), immediate-mode callbacks introduce severe hazards:
1. **Compositor Deadlock & Tearing:** Synchronously invoking application callbacks while holding window-system surface locks can deadlock the UI thread or cause visible frame tearing.
2. **Re-Entrancy Bugs:** If an application triggers a widget resize, modal dialog, or message pump from within a paint callback, the internal toolkit state corrupts.
3. **Unpredictable Latency:** Heavy calculations inside the paint handler cause the window manager to mark the application as "Not Responding".
4. **Platform Inconsistency:** macOS flips coordinate systems; Windows GDI uses device integers; GTK4 enforces subpixel double buffering. Forcing application code to handle these nuances leaks platform abstractions.

### The `native-gui` Retained Display-List Solution

`native-gui` enforces a strict separation between **scene definition** and **scene rasterization**:

```mermaid
flowchart TD
    subgraph UI Thread
        State[Application State & Simulation] -->|1. Mutate State| State
        State -->|2. Build Scene| Scene["CanvasScene { logical_width, logical_height, primitives }"]
        Scene -->|3. ui.set_canvas_scene(id, &scene)| Cache[Backend Scene Cache Arc]
    end

    subgraph OS Compositor & Native Backends
        Cache --> Repaint[OS Paint Trigger: WM_PAINT / GtkDrawingArea / drawRect:]
        Repaint --> Direct2D[Windows: Direct2D / GDI]
        Repaint --> Cairo[Linux: GTK4 Cairo / Pango]
        Repaint --> Quartz[macOS: Cocoa Core Graphics]
    end
```

- **Atomic Scene Replacement:** The application calls `ui.set_canvas_scene(canvas_id, &scene)` at any point during event processing. The backend stores the display list behind an internal `Arc` and schedules an OS repaint (`InvalidateRect` on Win32, `queue_draw` on GTK4, `setNeedsDisplay:YES` on macOS).
- **Zero Callback Inversion:** When the operating system issues an expose event, the backend replays the retained primitives directly into the native graphics context. Application code is **never called** during the OS paint pass.
- **Dual-Layer Compositing:**
  - **Raster Layer ([`CanvasSurface`](../../crates/native-gui-core/src/widgets.rs)):** Raw row-major RGBA8 pixel buffer underlay, clipped to widget bounds. Ideal for procedural textures, pixel art, photo canvases, or video frames.
  - **Vector Layer ([`CanvasScene`](../../crates/native-gui-core/src/widgets.rs)):** High-level retained vector display list (`Rect`, `Line`, `Text`, `Image`) rendered directly over the surface. Ideal for geometric shapes, selections, grid overlays, and control handles.

---

## 2. Coordinate Systems & Device-Independent Mapping

### Device-Independent Pixels (DIPs)

All coordinates, extents, stroke widths, and text offsets in `CanvasScene` are measured in **Device-Independent Pixels (DIPs)** at 96 DPI:

$$\text{Physical Pixels} = \operatorname{round}\left(\text{Logical DIPs} \times \text{Scale Factor}\right)$$

Where:
- $\text{Scale Factor} = 1.0$ at 100% scaling (96 DPI).
- $\text{Scale Factor} = 1.25$ at 120 DPI, $1.5$ at 144 DPI, $2.0$ at 192 DPI (Retina / 4K UHD).

### Coordinate Orientation

The coordinate origin `(0.0, 0.0)` resides at the **top-left corner** of the canvas:
- **Positive X:** Extends horizontally to the **right**.
- **Positive Y:** Extends vertically **downward**.

```text
(0, 0) ───────────────────────────> +X (Logical Width)
  │
  │   Canvas Viewport (W x H DIPs)
  │
  v
 +Y (Logical Height)
```

> [!NOTE]
> On macOS AppKit, standard `NSView` coordinates place `(0, 0)` at the bottom-left with positive Y pointing upward. The `native-gui` Cocoa backend overrides `isFlipped -> YES` on its custom `NativeGuiCanvasView`, guaranteeing identical top-left origin semantics across Windows, Linux, and macOS without manual math.

### Content Size vs. Viewport Size

- **Content Size (`logical_width`, `logical_height`):** Declares the logical design boundary of the scene passed to [`CanvasScene::new`](../../crates/native-gui-core/src/widgets.rs).
- **Viewport Size:** The actual on-screen dimension allocated to the `WidgetKind::Canvas` control by Native GUI's owned pure-Rust layout engine ([`native-gui-core/src/layout`](../../crates/native-gui-core/src/layout/mod.rs)) or [`Ui::set_size`](../../crates/native-gui-core/src/ui.rs).
- **Clipping Behavior:** The native backends automatically clip primitive rendering to the widget's viewport bounds. Content outside the viewport is culled. Automatic scaling/zooming is not performed implicitly; applications apply zoom or pan transformations explicitly.

### Input Coordinate Mapping

When users interact with a Canvas via mouse, pen, or touch, the runtime dispatches [`UiEvent`](../../crates/native-gui-core/src/events.rs) variants:
- `UiEvent::PointerDown { widget_id, x, y, button }`
- `UiEvent::PointerMove { widget_id, x, y }`
- `UiEvent::PointerUp   { widget_id, x, y, button }`

The delivered `(x, y)` coordinates are **already transformed into the Canvas widget's local logical DIP space**, perfectly matching the coordinate space of `CanvasPrimitive`. No screen-to-client or DPI unscaling math is required in application event handlers.

---

## 3. Retained Primitives & Platform Lowering

The portable display list is composed of [`CanvasPrimitive`](../../crates/native-gui-core/src/widgets.rs) variants:

```rust
use native_gui::{CanvasPrimitive, CanvasRect, CanvasScene, Color};

pub enum CanvasPrimitive {
    Rect {
        rect: CanvasRect,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: u8,
    },
    Line {
        from: (i32, i32),
        to: (i32, i32),
        color: Color,
        width: u8,
    },
    Text {
        pos: (i32, i32),
        text: String,
        color: Color,
        size: u8,
    },
    Image {
        rect: CanvasRect,
        source: String,
    },
}
```

### Platform-Specific Lowering Table

The following table details how each native OS backend translates these portable primitives into hardware-accelerated drawing calls:

| Primitive | Windows Win32 Backend | Linux GTK4 Backend | macOS Cocoa Backend |
|---|---|---|---|
| **Canvas Container** | Custom `HWND` class with `CS_OWNDC` or DirectComposition swapchain | `gtk::DrawingArea` with `set_draw_func` | Custom `NativeGuiCanvasView: NSView` (`isFlipped = YES`) |
| **Clear / Background** | `FillRect` with white brush or Direct2D `Clear` | Cairo `cairo_paint` / GTK CSS background | `[NSBezierPath fillRect:bounds]` with `NSColor.whiteColor` |
| **`Rect` (Fill & Stroke)** | Direct2D `FillRectangle`/`DrawRectangle`, or GDI `CreateSolidBrush`/`CreatePen` + `Rectangle` | Cairo `cairo_rectangle` + `cairo_fill_preserve` + `cairo_stroke` | `[NSBezierPath fillRect:]` and `[NSBezierPath strokeRect:]` |
| **`Line`** | Direct2D `DrawLine`, or GDI `MoveToEx` + `LineTo` | Cairo `cairo_move_to` + `cairo_line_to` + `cairo_stroke` | `[NSBezierPath moveToPoint:]` + `[NSBezierPath lineToPoint:]` + `stroke` |
| **`Text`** | DirectWrite text layout, or GDI `CreateFontW("Segoe UI")` + `TextOutW` | Pango `pango_cairo_create_layout` + `pango_cairo_show_layout` | `[NSString drawAtPoint:withAttributes:]` with `NSFont.systemFontOfSize:` |
| **`Image`** | WIC / Direct2D bitmap (GDI fallback: declared typed rejection `UnsupportedWidget`) | Cairo image surface from GdkTexture | `[NSImage drawInRect:fromRect:operation:fraction:]` |
| **`CanvasSurface` (Raster)**| `SetDIBitsToDevice` / Direct2D bitmap upload | `cairo_image_surface_create_for_data` | `CGImageCreate` / `drawInRect:` |

---

## 4. Recipe 1: Constructing and Updating a Retained Scene

This recipe shows how to create a `WidgetKind::Canvas`, build a retained `CanvasScene`, and composite vector annotations on top of an RGBA `CanvasSurface` underlay.

```rust
use native_gui::prelude::*;
use native_gui::{
    CanvasPrimitive, CanvasRect, CanvasScene, CanvasSurface, Color,
};

pub fn build_cad_canvas<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId> {
    // 1. Create the Canvas widget
    let canvas = ui.create(WidgetKind::Canvas, None)?;
    ui.set_size(canvas, 800, 600)?;
    ui.attach(parent, canvas)?;

    // 2. Generate a 200x150 procedural raster surface underlay (gradient)
    let surf_width = 200u32;
    let surf_height = 150u32;
    let mut pixels = Vec::with_capacity((surf_width * surf_height * 4) as usize);
    for y in 0..surf_height {
        for x in 0..surf_width {
            let r = ((x as f32 / surf_width as f32) * 255.0) as u8;
            let g = ((y as f32 / surf_height as f32) * 255.0) as u8;
            let b = 180u8;
            let a = 255u8;
            pixels.extend_from_slice(&[r, g, b, a]);
        }
    }
    let surface = CanvasSurface::from_rgba(surf_width, surf_height, pixels)?;
    ui.set_canvas_surface(canvas, &surface)?;

    // 3. Construct a retained vector scene overlaid on top
    let mut scene = CanvasScene::new(800.0, 600.0);

    // Draw background grid lines (50px spacing)
    for x in (0..=800).step_by(50) {
        scene.primitives.push(CanvasPrimitive::Line {
            from: (x, 0),
            to: (x, 600),
            color: Color::rgb(230, 230, 235),
            width: 1,
        });
    }
    for y in (0..=600).step_by(50) {
        scene.primitives.push(CanvasPrimitive::Line {
            from: (0, y),
            to: (800, y),
            color: Color::rgb(230, 230, 235),
            width: 1,
        });
    }

    // Draw a prominent structural component
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect { x: 100, y: 120, width: 320, height: 180 },
        fill: Some(Color::rgb(240, 245, 255)),
        stroke: Some(Color::rgb(40, 100, 220)),
        stroke_width: 2,
    });

    // Draw coordinate dimension annotations
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (110, 130),
        text: "Part #A104 - Main Bracket".into(),
        color: Color::rgb(30, 30, 30),
        size: 14,
    });

    // 4. Submit the scene atomically to the backend
    ui.set_canvas_scene(canvas, &scene)?;

    Ok(canvas)
}
```

---

## 5. Recipe 2: Interactive Manipulation and Pure Hit-Testing

Custom canvases typically allow users to select, place, or drag elements. Because `native-gui` is retained, interactive dragging updates application-owned state and re-submits a modified display list.

### Separation of Core Logic and Presentation

Keep hit-testing algorithms as pure functions independent of GUI handles:

```rust
use native_gui::CanvasRect;

#[derive(Debug, Clone, Copy)]
pub struct CanvasNode {
    pub id: u32,
    pub rect: CanvasRect,
    pub is_selected: bool,
}

impl CanvasNode {
    /// Pure function hit-test: returns true if point (x, y) falls inside the node bounds.
    pub fn hit_test(&self, x: i32, y: i32) -> bool {
        x >= self.rect.x
            && x <= self.rect.x + self.rect.width
            && y >= self.rect.y
            && y <= self.rect.y + self.rect.height
    }

    /// Pure function hit-test for resize handle (10x10 px at bottom-right corner).
    pub fn hit_test_resize_handle(&self, x: i32, y: i32) -> bool {
        let handle_x = self.rect.x + self.rect.width - 10;
        let handle_y = self.rect.y + self.rect.height - 10;
        x >= handle_x && x <= handle_x + 10 && y >= handle_y && y <= handle_y + 10
    }
}
```

### Drag-and-Drop Interaction State Machine

```rust
use native_gui::prelude::*;
use native_gui::{CanvasPrimitive, CanvasRect, CanvasScene, Color};

pub enum DragMode {
    None,
    MovingNode { node_id: u32, offset_x: i32, offset_y: i32 },
}

pub struct DiagramEditor {
    pub canvas_id: WidgetId,
    pub nodes: Vec<CanvasNode>,
    pub drag_mode: DragMode,
}

impl DiagramEditor {
    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> GuiResult<()> {
        match event {
            UiEvent::PointerDown { widget_id, x, y, button } if *widget_id == self.canvas_id => {
                if *button == 1 {
                    // Check nodes in reverse order (topmost first)
                    self.drag_mode = DragMode::None;
                    for node in self.nodes.iter_mut().rev() {
                        if node.hit_test(*x, *y) {
                            node.is_selected = true;
                            self.drag_mode = DragMode::MovingNode {
                                node_id: node.id,
                                offset_x: *x - node.rect.x,
                                offset_y: *y - node.rect.y,
                            };
                            break;
                        } else {
                            node.is_selected = false;
                        }
                    }
                    self.render(ui)?;
                }
            }

            UiEvent::PointerMove { widget_id, x, y } if *widget_id == self.canvas_id => {
                if let DragMode::MovingNode { node_id, offset_x, offset_y } = self.drag_mode {
                    if let Some(node) = self.nodes.iter_mut().find(|n| n.id == node_id) {
                        node.rect.x = *x - offset_x;
                        node.rect.y = *y - offset_y;
                        self.render(ui)?;
                    }
                }
            }

            UiEvent::PointerUp { widget_id, .. } if *widget_id == self.canvas_id => {
                self.drag_mode = DragMode::None;
            }

            _ => {}
        }
        Ok(())
    }

    pub fn render<B: Backend>(&self, ui: &mut Ui<B>) -> GuiResult<()> {
        let mut scene = CanvasScene::new(800.0, 600.0);

        for node in &self.nodes {
            let (fill, stroke, stroke_width) = if node.is_selected {
                (Color::rgb(220, 235, 255), Color::rgb(30, 100, 240), 2)
            } else {
                (Color::rgb(245, 245, 245), Color::rgb(140, 140, 140), 1)
            };

            scene.primitives.push(CanvasPrimitive::Rect {
                rect: node.rect,
                fill: Some(fill),
                stroke: Some(stroke),
                stroke_width,
            });

            // If selected, draw corner resize handle
            if node.is_selected {
                scene.primitives.push(CanvasPrimitive::Rect {
                    rect: CanvasRect {
                        x: node.rect.x + node.rect.width - 8,
                        y: node.rect.y + node.rect.height - 8,
                        width: 8,
                        height: 8,
                    },
                    fill: Some(Color::rgb(30, 100, 240)),
                    stroke: None,
                    stroke_width: 0,
                });
            }
        }

        ui.set_canvas_scene(self.canvas_id, &scene)
    }
}
```

---

## 6. Recipe 3: High-Performance 60 FPS Animation Loops

Interactive charts, particle systems, audio visualizers, and simulated physics viewports require continuous scene updates at a stable 60 frames per second (16.66 ms per frame) or 120 frames per second (8.33 ms per frame).

### Animation Architecture Principles

1. **Decoupled Simulation vs. Render Timestep:** Accumulate real elapsed time (`Instant::now()`) using a fixed simulation delta $\Delta t = 1/60\text{ s}$ to prevent frame-rate dependent physics instability.
2. **Pre-Allocated Display-List Buffers:** Avoid constructing and discarding thousands of `CanvasPrimitive` heap allocations every frame. Clear and reuse the `Vec<CanvasPrimitive>` capacity.
3. **Yielding to OS Event Pump:** An unthrottled loop causes 100% CPU core saturation and starves the OS window message pump. Use `wait_event_timeout` or a cooperative timer loop.

```text
 ┌────────────────────────────────────────────────────────┐
 │                   60 FPS Main Loop                     │
 └──────────────────────────┬─────────────────────────────┘
                            │
               ┌────────────▼────────────┐
               │    poll_event / Drain   │ <── Handles User Input
               └────────────┬────────────┘
                            │
               ┌────────────▼────────────┐
               │  Fixed-Timestep Physics │ <── Update Simulation State
               └────────────┬────────────┘
                            │
               ┌────────────▼────────────┐
               │ Mutate & set_canvas_    │ <── Retained Display List
               │         scene           │
               └────────────┬────────────┘
                            │
               ┌────────────▼────────────┐
               │  Sleep Remainder of     │ <── Yields CPU (target ~16.6 ms)
               │    16.6 ms Frame Target │
               └─────────────────────────┘
```

### Complete 60 FPS Particle Simulation Recipe

Here is a production-tested pattern that runs an animated particle field with bouncing boundaries, dynamic velocity updates, connecting vector lines, and an active FPS counter:

```rust
use native_gui::prelude::*;
use native_gui::{
    CanvasPrimitive, CanvasRect, CanvasScene, Color,
};
use std::time::{Duration, Instant};

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 480.0;
const PARTICLE_COUNT: usize = 36;
const TARGET_FRAME_TIME: Duration = Duration::from_micros(16_666); // ~60 FPS

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    radius: f32,
    color: Color,
}

pub struct AnimatedCanvasApp {
    particles: Vec<Particle>,
    canvas_id: WidgetId,
    scene_buffer: CanvasScene,
    last_frame_time: Instant,
    fps: u32,
    frame_count: u32,
    fps_timer: Instant,
}

impl AnimatedCanvasApp {
    pub fn new(canvas_id: WidgetId) -> Self {
        let mut particles = Vec::with_capacity(PARTICLE_COUNT);
        for i in 0..PARTICLE_COUNT {
            let seed = (i as f32 + 1.0) * 17.0;
            particles.push(Particle {
                x: 50.0 + (seed * 13.0) % (WIDTH - 100.0),
                y: 50.0 + (seed * 29.0) % (HEIGHT - 100.0),
                vx: ((seed * 7.0) % 5.0 - 2.5) * 60.0, // px per second
                vy: ((seed * 11.0) % 5.0 - 2.5) * 60.0,
                radius: 4.0,
                color: Color::rgb(40, 120, 240),
            });
        }

        let mut scene_buffer = CanvasScene::new(WIDTH, HEIGHT);
        scene_buffer.primitives.reserve(PARTICLE_COUNT * 4);

        Self {
            particles,
            canvas_id,
            scene_buffer,
            last_frame_time: Instant::now(),
            fps: 60,
            frame_count: 0,
            fps_timer: Instant::now(),
        }
    }

    /// Advances physics simulation by dt seconds.
    pub fn update_physics(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;

            // Bounce off left/right walls
            if p.x - p.radius < 0.0 {
                p.x = p.radius;
                p.vx = -p.vx;
            } else if p.x + p.radius > WIDTH {
                p.x = WIDTH - p.radius;
                p.vx = -p.vx;
            }

            // Bounce off top/bottom walls
            if p.y - p.radius < 0.0 {
                p.y = p.radius;
                p.vy = -p.vy;
            } else if p.y + p.radius > HEIGHT {
                p.y = HEIGHT - p.radius;
                p.vy = -p.vy;
            }
        }
    }

    /// Rebuilds the retained display list into the pre-allocated scene buffer.
    pub fn render_frame<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.scene_buffer.primitives.clear();

        // 1. Draw outer boundary box
        self.scene_buffer.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 0,
                y: 0,
                width: WIDTH as i32,
                height: HEIGHT as i32,
            },
            fill: Some(Color::rgb(250, 250, 252)),
            stroke: Some(Color::rgb(200, 205, 215)),
            stroke_width: 2,
        });

        // 2. Draw proximity connecting lines between nearby particles
        let p_len = self.particles.len();
        for i in 0..p_len {
            for j in (i + 1)..p_len {
                let p1 = &self.particles[i];
                let p2 = &self.particles[j];
                let dx = p1.x - p2.x;
                let dy = p1.y - p2.y;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq < 90.0 * 90.0 {
                    self.scene_buffer.primitives.push(CanvasPrimitive::Line {
                        from: (p1.x as i32, p1.y as i32),
                        to: (p2.x as i32, p2.y as i32),
                        color: Color::rgb(215, 225, 245),
                        width: 1,
                    });
                }
            }
        }

        // 3. Draw particle bodies
        for p in &self.particles {
            let r = p.radius as i32;
            self.scene_buffer.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x: p.x as i32 - r,
                    y: p.y as i32 - r,
                    width: r * 2,
                    height: r * 2,
                },
                fill: Some(p.color),
                stroke: Some(Color::rgb(20, 60, 160)),
                stroke_width: 1,
            });
        }

        // 4. Render HUD / Telemetry stats
        self.scene_buffer.primitives.push(CanvasPrimitive::Text {
            pos: (16, 20),
            text: format!("FPS: {} (Target: 60) | Particles: {}", self.fps, p_len),
            color: Color::rgb(40, 45, 55),
            size: 13,
        });

        // 5. Submit the display list to the native backend
        ui.set_canvas_scene(self.canvas_id, &self.scene_buffer)
    }

    /// Executes one iteration of the 60 FPS animation loop.
    pub fn step_frame<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_frame_time);
        self.last_frame_time = now;

        let dt = (elapsed.as_secs_f32()).min(0.05); // Clamp dt to prevent tunneling on lag spikes
        self.update_physics(dt);
        self.render_frame(ui)?;

        // Update FPS counter every second
        self.frame_count += 1;
        if self.fps_timer.elapsed() >= Duration::from_secs(1) {
            self.fps = self.frame_count;
            self.frame_count = 0;
            self.fps_timer = Instant::now();
        }

        // Yield remaining budget to OS event pump
        let frame_duration = now.elapsed();
        if frame_duration < TARGET_FRAME_TIME {
            std::thread::sleep(TARGET_FRAME_TIME - frame_duration);
        }

        Ok(())
    }
}
```

---

## 7. Next-Generation Architecture: DRAW-004 & DRAW-009

The project roadmap establishes two major design contracts that advance Canvas capabilities:

### DRAW-004: Retained Display-List Core

Specified in [`native-gui-docs/decisions/draw-004-canvas-recorder-core.md`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/draw-004-canvas-recorder-core.md), DRAW-004 provides:
- **Owned `f32` Geometry:** Native `Point`, `Size`, `Rect`, `RoundedRect`, `Ellipse`, and `Affine` transform matrices.
- **Arbitrary Vector Paths:** Bezier curves (`MoveTo`, `LineTo`, `QuadTo`, `CubicTo`, `Close`) with non-zero and even-odd fill rules.
- **Affine Matrix State Stack:** Transform nesting with statically-balanced `with_save(|draw| ...)` scopes.
- **Linear & Radial Gradients:** Multi-stop color interpolation with normalized offsets.

### DRAW-009: Canvas Damage Scheduling

Specified in [`native-gui-docs/decisions/draw-009-canvas-damage-scheduling.md`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/draw-009-canvas-damage-scheduling.md), DRAW-009 introduces dirty-rect scheduling:
- **`CanvasDamage::Rect(Rect)`:** When only a cursor, dragging handle, or single chart point moves, applications invalidate a localized bounding box instead of the full surface.
- **Damage Coalescing:** The backend merges adjacent damage rectangles within a single frame tick, reducing rasterization overhead on complex vector diagrams by up to 10×.

---

## 8. Complete Runnable Example: Interactive Canvas Sandbox

The following complete, standalone example creates a native window containing an interactive Canvas drawing surface. Users can click to spawn particles and watch them animate at 60 FPS with real-time physics.

```rust
use native_gui::prelude::*;
use native_gui::{
    CanvasPrimitive, CanvasRect, CanvasScene, Color, ContainerDirection, UiEvent,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Ball {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    color: Color,
}

fn run_app<B: Backend>(mut ui: Ui<B>) -> GuiResult<()> {
    // 1. Create native window and root layout container
    let window = ui.create(WidgetKind::Window, Some("Canvas Drawing & Animation Recipe"))?;
    ui.set_size(window, 720, 560)?;

    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_container_gap(root, 8)?;
    ui.set_container_padding(root, 12)?;
    ui.attach(window, root)?;

    // 2. Add header information label
    let info = ui.create(
        WidgetKind::Label,
        Some("Click the canvas to spawn bouncing nodes. 60 FPS animation loop active."),
    )?;
    ui.attach(root, info)?;

    // 3. Create the Canvas widget
    let canvas = ui.create(WidgetKind::Canvas, None)?;
    ui.set_size(canvas, 696, 460)?;
    ui.attach(root, canvas)?;

    ui.show(window)?;

    // 4. Initialize animation state
    let mut balls = vec![
        Ball { x: 100.0, y: 100.0, vx: 120.0, vy: 80.0, color: Color::rgb(50, 120, 240) },
        Ball { x: 300.0, y: 200.0, vx: -90.0, vy: 140.0, color: Color::rgb(220, 60, 60) },
        Ball { x: 500.0, y: 350.0, vx: 110.0, vy: -100.0, color: Color::rgb(40, 180, 80) },
    ];

    let mut scene = CanvasScene::new(696.0, 460.0);
    let mut last_tick = Instant::now();
    let frame_budget = Duration::from_micros(16_666);

    // 5. Main event and animation loop
    let mut running = true;
    while running {
        let frame_start = Instant::now();

        // Drain pending user input events
        while let Some(event) = ui.poll_event()? {
            match event {
                UiEvent::WindowClosed { .. } => {
                    running = false;
                }
                UiEvent::PointerDown { widget_id, x, y, .. } if widget_id == canvas => {
                    // Spawn new ball at click position
                    let speed = 130.0;
                    balls.push(Ball {
                        x: x as f32,
                        y: y as f32,
                        vx: ((balls.len() as f32 * 37.0) % 200.0) - 100.0,
                        vy: speed,
                        color: Color::rgb(
                            (x * 17 % 200 + 40) as u8,
                            (y * 31 % 200 + 40) as u8,
                            210,
                        ),
                    });
                }
                _ => {}
            }
        }

        // Compute delta time
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().min(0.05);
        last_tick = now;

        // Step ball physics
        for ball in &mut balls {
            ball.x += ball.vx * dt;
            ball.y += ball.vy * dt;

            if ball.x < 12.0 { ball.x = 12.0; ball.vx = -ball.vx; }
            if ball.x > 684.0 { ball.x = 684.0; ball.vx = -ball.vx; }
            if ball.y < 12.0 { ball.y = 12.0; ball.vy = -ball.vy; }
            if ball.y > 448.0 { ball.y = 448.0; ball.vy = -ball.vy; }
        }

        // Rebuild display list
        scene.primitives.clear();

        // Border rectangle
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect { x: 0, y: 0, width: 696, height: 460 },
            fill: Some(Color::rgb(252, 252, 254)),
            stroke: Some(Color::rgb(210, 215, 225)),
            stroke_width: 2,
        });

        // Connecting lines between close balls
        for i in 0..balls.len() {
            for j in (i + 1)..balls.len() {
                let dx = balls[i].x - balls[j].x;
                let dy = balls[i].y - balls[j].y;
                if dx * dx + dy * dy < 120.0 * 120.0 {
                    scene.primitives.push(CanvasPrimitive::Line {
                        from: (balls[i].x as i32, balls[i].y as i32),
                        to: (balls[j].x as i32, balls[j].y as i32),
                        color: Color::rgb(225, 230, 242),
                        width: 1,
                    });
                }
            }
        }

        // Draw balls
        for ball in &balls {
            scene.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x: ball.x as i32 - 10,
                    y: ball.y as i32 - 10,
                    width: 20,
                    height: 20,
                },
                fill: Some(ball.color),
                stroke: Some(Color::rgb(255, 255, 255)),
                stroke_width: 2,
            });
        }

        // HUD overlay
        scene.primitives.push(CanvasPrimitive::Text {
            pos: (16, 24),
            text: format!("Active Elements: {} (Click to Spawn)", balls.len()),
            color: Color::rgb(60, 65, 75),
            size: 13,
        });

        // Submit scene to native renderer
        ui.set_canvas_scene(canvas, &scene)?;

        // Throttle to 60 FPS
        let elapsed = frame_start.elapsed();
        if elapsed < frame_budget {
            std::thread::sleep(frame_budget - elapsed);
        }
    }

    Ok(())
}

fn main() -> GuiResult<()> {
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    {
        let backend = native_gui::backend::windows_win32::Win32Backend::new()?;
        run_app(Ui::new(backend))
    }

    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    {
        let backend = native_gui::backend::linux_gtk::GtkBackend::new()?;
        run_app(Ui::new(backend))
    }

    #[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
    {
        let backend = native_gui::backend::macos_cocoa::CocoaBackend::new()?;
        run_app(Ui::new(backend))
    }

    #[cfg(not(any(
        feature = "windows-backend",
        feature = "gtk-backend",
        feature = "cocoa-backend"
    )))]
    {
        let backend = native_gui::backend::mock::MockBackend::default();
        run_app(Ui::new(backend))
    }
}
```

---

## 9. Platform Gotchas and Production Checklist

When implementing production custom drawing, review this checklist against platform-specific edge cases:

- [ ] **Finite Geometry Validation:** Ensure all coordinates and extents are finite (`is_finite()`). Pass `scene.validate()?` before submission to prevent `NaN` or infinite loops in driver math.
- [ ] **No Image Silently Dropped:** On Windows GDI fallback mode, `CanvasPrimitive::Image` returns a typed `GuiError::UnsupportedWidget("canvas_image")`. If image blitting is required on all Windows tiers, use [`CanvasSurface`](../../crates/native-gui-core/src/widgets.rs) to upload decoded RGBA pixel buffers directly.
- [ ] **High-DPI Scale Alignment:** Avoid hardcoding physical pixel assumptions. Always rely on logical DIPs. Text sizes and stroke widths automatically scale with the OS monitor DPI factor.
- [ ] **Pointer Capture on Drag:** On Windows and GTK, when a drag begins inside a canvas, the native backend captures the pointer (`SetCapture`). Even if the cursor travels outside the window boundaries, `PointerMove` and `PointerUp` events continue to be delivered to the originating canvas.
- [ ] **Accessibility Compliance:** Custom visual elements inside a Canvas are not automatically inspected by screen readers. Set accessibility metadata on the Canvas widget via [`Ui::set_accessible_name`](../../crates/native-gui-core/src/ui.rs) and [`Ui::set_accessible_description`](../../crates/native-gui-core/src/ui.rs) (which map to `IAccessible` on Win32 and `AXImage` on macOS).
- [ ] **Frame Pacing & CPU Health:** Always yield to the OS event loop. Never spin an unthrottled `while true` loop without pacing (e.g., target 16.6 ms) or you will cause thread starvation and high battery drain on laptops.
