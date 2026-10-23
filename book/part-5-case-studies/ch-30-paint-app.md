# Chapter 30 — Case Study: A Paint App

![Chapter 30 Illustration](../media/ch30-1792464270257-68f8159f.jpg)

> **The Stroke of Light**  
> *Beneath a blood-red lunar eclipse framed by a gothic window, a cloaked guardian drags the tip of a broadsword across cracked stone flagstones. From the blade's point bursts a brilliant golden vector of light, parting a swirling river of deep cosmic blue paint. Spectral smoke figures shield their eyes in awe as pure artistic color erupts through the dark stone.*
>
> **The Engineering Reality**  
> Building a paint application tests every aspect of a GUI toolkit's rendering and input capabilities. Chapter 30 walks through implementing a native raster and vector paint tool: capturing pointer motion at high polling rates, drawing smooth antialiased strokes on a hardware-accelerated canvas, managing undo/redo stacks, and exporting finished canvases to PNG.

A paint program is the classic boundary test for a native-controls library: the
application chrome is ordinary GUI, but the canvas is anything but ordinary. An
office tool or settings dialog deals with standard buttons, labels, and text
boxes whose lifecycle and rendering are managed entirely by the operating system's
native control hierarchy. A graphic editor, by contrast, sits on a fault line.
Its toolbars, color palettes, stroke width sliders, menu bars, and status labels
must feel like authentic desktop widgets, adhering to operating system themes,
high-DPI font rendering, and accessible focus hierarchies. At the same time, the
drawing surface must execute custom, low-latency, pixel-level manipulation at 60
to 120 frames per second without stuttering, memory thrashing, or breaking
cross-platform consistency.

This case study dissects the architecture of `gui_drawing_board` and its headless twin
`mock_drawing_board`. We examine how the application divides responsibilities across
three tiers—native UI chrome, a pure-Rust engine core, and a backend-agnostic
drawing bridge—and explore how this division maps onto the library's dual-mode
drawing primitives: `CanvasScene` and `CanvasSurface`. We also scrutinize five
fundamental architectural decisions, dissect real-world failures and war stories
drawn from the project's engineering backlog, reflect on lessons learned, and
demonstrate how a complex interactive graphic application can be tested
deterministically without an active display server.

**In this chapter:**

- **The Shape and Component Topology:** How the application separates native shell
  controls from document state and engine operations.
- **Two Pixel Paths, One Canvas:** The "surface under, scene over" dual-tier
  rendering model that reconciles committed bitmaps with low-latency previews.
- **Five Deep Architectural Decisions:** Concrete engineering tradeoffs across
  rendering architectures, codec isolation, gesture coalescing, coordinate
  reconciliation, and polymorphism in hot loops.
- **What Went Wrong (Historical War Stories):** Real postmortems from the
  engineering log—Vulkan surface blanking (B-457), tool typos and focus
  traps (B-625), ungated platform imports (B-001/B-008), and fractional high-DPI
  clipping artifacts (B-558).
- **What I Would Do Differently:** Retrospective reflections on unified canvas
  abstractions, GPU compute integration, and vector selection layers.
- **Headless Verification and the Twin:** Proving paint operations, undo
  invertibility, and format codecs headlessly with zero display dependencies.

---

## 1. The Shape and Component Topology

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Paint case study on Windows Win32](../../docs/screenshots/windows/apps/gui_drawing_board.png)](../../docs/screenshots/windows/apps/gui_drawing_board.png)<br><sub>Win32 Native</sub> | [![Paint case study on macOS Cocoa](../../docs/screenshots/macos/apps/gui_drawing_board.png)](../../docs/screenshots/macos/apps/gui_drawing_board.png)<br><sub>Cocoa AppKit</sub> | [![Paint case study on Linux GTK4](../../docs/screenshots/linux/apps/gui_drawing_board.png)](../../docs/screenshots/linux/apps/gui_drawing_board.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 30.1: The Paint application running across Windows Win32, macOS Cocoa, and Linux GTK4, demonstrating native toolbar controls, palette swatches, and high-DPI canvas integration (`gui_drawing_board`).*

The paint application is split into four decoupled components across the repository:

```text
examples/common/drawing_board_core.rs        Pure-Rust document model, tools, and raster operations
examples/common/drawing_board_shell_core.rs  Platform-neutral shell commands, shortcuts, and state
examples/gui_drawing_board.rs               Native GUI shell: menu bar, tool palette, canvas bridge
examples/mock_drawing_board.rs              Headless automated test twin exercising 23+ scenarios
docs/prds/prd-paint-app.md          PRD: requirements, engine architecture, and acceptance gates
```

This four-way partitioning mirrors the architectural ethos of `Native GUI`:
platform-specific code is confined strictly to the outer shell, application
behavior lives in pure-Rust data structures, and the boundary between them is
governed by typed command pipelines and event streams.

### Architectural Block Diagram

```text
+-----------------------------------------------------------------------------------+
|                               UI Shell (gui_drawing_board.rs)                     |
|                                                                                   |
|  [Menu Bar: File | Edit | View | Image | Help]                                   |
|  +--------------------------+  +-----------------------------------------------+  |
|  | Tool Palette             |  | Canvas Widget (WidgetKind::Canvas)            |  |
|  |  [✏] [⌫] [╱] [▭] [◯]  |  |                                               |  |
|  |  [▽] [⚗] [⬚] [𝐓]     |  |  +-----------------------------------------+  |  |
|  |                          |  |  | Scene Overlay: CanvasScene (Top Tier)   |  |  |
|  |                          |  |  |  - In-progress stroke previews          |  |  |
|  |                          |  |  |  - Selection marquee and sizing handles |  |  |
|  | Stroke Width: [===|====] |  |  +-----------------------------------------+  |  |
|  | Color Swatches (16 RGBA) |  |  | Raster Surface: CanvasSurface (Bottom) |  |  |
|  | Active: [Primary|Sec]    |  |  |  - Committed document pixel buffer      |  |  |
|  +--------------------------+  |  +-----------------------------------------+  |  |
|  [Status Bar: Cursor: (342, 180) | Canvas: 800x600 | Tool: Pencil | Zoom: 100% ]  |
+-----------------------------------------------------------------------------------+
                               |                     ^
                     UiEvent   |                     | Presentation Update
            (Pointer, Key, UI) |                     | (set_canvas_scene / surface)
                               v                     |
+-----------------------------------------------------------------------------------+
|                        Engine Core (common/drawing_board_core.rs)                 |
|                                                                                   |
|  +--------------------+   +---------------------+   +--------------------------+  |
|  | ToolState Machine  |   | Document Model      |   | Undo / Redo History      |  |
|  | - Active tool kind |   | - Width x Height    |   | - Command patch stack    |  |
|  | - Stroke session   |   | - RGBA8 Pixel Arena |   | - Bounded byte ceiling   |  |
|  | - Color & Width    |   | - Dirty damage rect |   | - Invertible rollbacks   |  |
|  +--------------------+   +---------------------+   +--------------------------+  |
|            |                         |                            |               |
|            +------------+------------+----------------------------+               |
|                         v                                                         |
|  +-----------------------------------------------------------------------------+  |
|  | Raster Ops & Geometry Pipeline                                              |  |
|  | - Bresenham line stepping        - Midpoint ellipse generator               |  |
|  | - 4-way scanline flood fill       - Disc brush kernel stamping               |  |
|  | - Sub-pixel DIP-to-pixel mapping  - Dev-dependency image codecs (PNG/JPEG)   |  |
|  +-----------------------------------------------------------------------------+  |
+-----------------------------------------------------------------------------------+
```

```mermaid
graph TD
    subgraph UIShell ["Native GUI Shell (gui_drawing_board.rs)"]
        Menu["Native MenuBar"]
        Toolbar["Tool & Palette Controls"]
        CanvasWidget["WidgetKind::Canvas"]
        StatusBar["Status Bar"]
    end

    subgraph CoreEngine ["Paint Engine Core (drawing_board_core.rs)"]
        ToolFSM["Tool State Machine"]
        DocModel["Document Model (RGBA8)"]
        RasterOps["Raster Operations Engine"]
        UndoRedo["Undo / Redo Patch Stack"]
        CodecIO["Image Codec Adapter (image crate)"]
    end

    subgraph LibraryBackend ["Native GUI Runtime"]
        UiDispatch["Ui::dispatch_events"]
        CanvasSceneBridge["CanvasScene (Vector Retained)"]
        CanvasSurfaceBridge["CanvasSurface (Shared RGBA8 Arc)"]
    end

    Toolbar -->|UiEvent::Clicked / ValueChanged| ToolFSM
    CanvasWidget -->|UiEvent::PointerDown / Move / Up| ToolFSM
    ToolFSM -->|Stroke In-Progress| CanvasSceneBridge
    CanvasSceneBridge -->|Overlay Preview Update| CanvasWidget
    ToolFSM -->|PointerUp: Commit Stroke| RasterOps
    RasterOps -->|Mutate Buffer & Emit Patch| DocModel
    DocModel -->|Push Invertible Patch| UndoRedo
    DocModel -->|Arc Buffer Update| CanvasSurfaceBridge
    CanvasSurfaceBridge -->|Underlying Surface Refresh| CanvasWidget
    Menu -->|Open / Save As| CodecIO
    CodecIO -->|Ingest / Encode Pixels| DocModel
    DocModel -->|Status Metrics| StatusBar
```

The shell (`gui_drawing_board.rs`) knows how to construct native buttons, wire callbacks,
and forward `UiEvent` variants. It delegates every drawing calculation, stroke
aggregation, and file operation to `drawing_board_core.rs`. The engine core is strictly
free of GUI toolkit dependencies: it can be compiled into a headless test binary,
driven by a command-line script, or connected to an alternative renderer without
altering a single line of paint logic.

The Text tool is a floating insertion state rather than a raster stroke, but the
engine still tracks its pointer gesture as active. Pointer-up can then report the
text bounds for redraw, and Escape reaches the text-cancel path; committing the
buffer remains a separate operation from ending the pointer gesture.

---

## 2. Live Raster Previews vs. Retained Vector Overlays

The fundamental technical question in any digital painting application is:
*Where do pixels live at any given moment during user interaction?*

In an immediate-mode painting program, drawing a line mutates the backbuffer bitmap
on each pointer motion packet. To show an expanding shape (such as a line, rectangle,
or ellipse) while the pointer moves, the engine must manage live preview pixels without
permanently destroying uncommitted canvas content underneath.

`Native GUI` provides two canvas rendering mechanisms:

1. **`CanvasSurface` (Direct Raster Buffer):** A flat buffer of 32-bit RGBA pixels
   (`[u8; width * height * 4]`) wrapped in an `Arc<[u8]>` and passed to the backend via
   `Ui::set_canvas_surface`. Native backends upload this memory directly into a platform
   bitmap representation: a DIB section on Win32, a `cairo_image_surface` on GTK4, or
   an `NSBitmapImageRep` / `CGImage` on Cocoa. Once uploaded, the surface is painted
   during expose events with minimal overhead.

2. **`CanvasScene` (Retained Vector Tree):** Vector draw commands (rectangles, lines,
   bezier curves, text) passed to `Ui::set_canvas_scene` and replayed by the backend's
   vector renderer (Direct2D on Windows, Cairo on Linux, Quartz 2D on macOS). This is
   the model used by vector editors such as the WYSIWYG builder (Chapter 32).

For `gui_drawing_board`, the architecture deliberately chooses the **raster buffer preview path**:
the pure-Rust engine (`drawing_board_core.rs`) keeps shape previews directly in its working
buffer during active gestures (`doc.stroke_to`), and calling `apply_surface` shows the live
preview immediately without needing a separate vector overlay scene.

```rust
// Listing 30.1: Event loop pointer handling in gui_drawing_board.rs
match event {
    UiEvent::PointerDown { widget_id, x, y, button, .. } if widget_id == canvas && button == 1 => {
        let (image_x, image_y) = (x.max(0.0) as i32, y.max(0.0) as i32);
        last_pointer = (image_x, image_y);
        let outcome = doc.begin_stroke(image_x, image_y);
        if paint_shell_core::refresh_after_pointer_down(outcome) {
            apply_surface(&mut ui, canvas, &doc)?;
        }
    }
    UiEvent::PointerMove { widget_id, x, y, .. } if widget_id == canvas => {
        let (image_x, image_y) = (x.max(0.0) as i32, y.max(0.0) as i32);
        if image_x != last_pointer.0 || image_y != last_pointer.1 {
            last_pointer = (image_x, image_y);
            if doc.stroke_active() {
                // The engine keeps shape previews in the buffer, so
                // refreshing the surface shows the live preview.
                doc.stroke_to(image_x, image_y);
                apply_surface(&mut ui, canvas, &doc)?;
            }
            let _ = ui.set_text(status, &paint_shell_core::status_with_pointer(&doc, image_x, image_y));
        }
    }
    UiEvent::PointerUp { widget_id, .. } if widget_id == canvas => {
        if doc.stroke_active() {
            doc.end_stroke();
            apply_surface(&mut ui, canvas, &doc)?;
            sync_chrome(&mut ui, &doc);
        }
    }
    _ => {}
}
```

This ensures that the pure-Rust core handles stroke clipping, tool stamping, and dirty-region
tracking deterministically before publishing pixels across the backend boundary.

---

## 3. Five Deep Architectural Decisions with Tradeoffs

Building a production-ready paint application reveals architectural pressures that
do not appear in simpler database-entry or dashboard programs. Below are five
fundamental design decisions made in `gui_drawing_board`, their underlying rationales, and
their operational tradeoffs.

### Decision 1: "Surface Under, Scene Over" Dual-Tier Rendering

- **Context:** The paint application must support freehand brush strokes (which
  require per-pixel modification), vector previews (which require rapid shape
  manipulation without background distortion), and UI adornments (such as 1-pixel
  selection marquees and corner resize handles).
- **Options Evaluated:**
  1. *Pure Raster Canvas:* Every drag event blits directly to a software bitmap,
     with undo/redo capturing snapshot frames.
  2. *Pure Vector Retained Scene:* Represent every stroke as a continuous `CanvasPrimitive::Path`.
  3. *Dual-Tier Compositing ("Surface Under, Scene Over"):* Static bitmap on the
     bottom, retained vector display-list on top.
- **Decision:** Option 3.
- **Tradeoffs:**
  - *Advantages:* Infinite tool preview fidelity without bitmap damage; fast
    selection marquee updates; zero background re-renders during drags; complete
    decoupling of committed pixels from transient UI state.
  - *Costs:* Native backends must implement both rendering paths on the same native
    window handle (`HWND` / `GtkDrawingArea` / `NSView`). If a platform has bugs in
    its alpha blending between GDI DIB surfaces and Direct2D overlays, visual
    tearing can occur unless backbuffer presentation is synchronized.

### Decision 2: Codec Isolation—Zero Image Codecs in Library Core

- **Context:** An image editor must read and write PNG, JPEG, BMP, and WebP files.
  Many GUI toolkits bundle extensive image decoding libraries directly into the
  core distribution (for example, Qt's QtGui image format plugins or wxWidgets'
  `wxImage` handlers).
- **Options Evaluated:**
  1. *Bundle Image Codecs in `Native GUI` Core:* Provide `Ui::load_image_file`
     and `Ui::save_image_file` in the primary crate.
  2. *Delegate Codecs to Optional Cargo Features:* Add a `codecs` feature flag to `Cargo.toml`.
  3. *Strict Codec Isolation:* Place codecs solely in application/example code as dev-dependencies.
- **Decision:** Option 3. The `image` crate (version 0.25) is imported with
  `default-features = false` strictly within the example workspace.
- **Tradeoffs:**
  - *Advantages:* Prevents supply-chain bloat and CVE exposure in core. The core
    library remains lean, compiling in seconds with minimal transitive dependencies.
    Adopters who only require enterprise form widgets are never burdened with
    heavy image format parsers.
  - *Costs:* Adopters building image-centric applications must write or import their
    own image decoding pipeline, converting raw file streams into raw RGBA8 byte
    slices before passing them to `CanvasSurface`.

```toml
# In Cargo.toml: Deliberate isolation of codec dependencies
[dev-dependencies]
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "bmp"] }
```

### Decision 3: Command-Pattern Undo/Redo with Pointer-Event Coalescing

- **Context:** A user drawing an elaborate sketch may generate 50,000 pointer move
  events over ten minutes. Storing a complete 800×600×4 (1.92 MB) uncompressed
  bitmap copy for every undo step would consume nearly 100 megabytes after just
  50 strokes. Worse, creating an undo entry per pointer motion would make the
  "Undo" command useless, as rolling back one brush stroke would require pressing
  `Ctrl+Z` 300 times.
- **Options Evaluated:**
  1. *Full-Frame Bitmaps per Event:* Push entire canvas state on every commit.
  2. *Display-List Inversion:* Keep an append-only vector log and replay from step zero.
  3. *Bounding-Box Dirty Patches with Gesture Coalescing:* Coalesce all move events
     into a single `StrokeSession`, compute the tight bounding box of modified pixels,
     and store only the "before" and "after" byte delta.
- **Decision:** Option 3.
- **Tradeoffs:**
  - *Advantages:* Memory consumption scales with the actual area painted rather
    than the canvas size. A small 10×10 pixel touch-up costs 400 bytes in the undo
    stack instead of 1.92 megabytes. Gesture coalescing guarantees that one `Ctrl+Z`
    undoes the entire stroke from `PointerDown` to `PointerUp`.
  - *Costs:* The engine must maintain a running bounding box during rasterization,
    expanding dirty extents as pixels are altered, and extract non-contiguous slice
    rectangles from the primary document buffer.

$$\text{Patch Size} = (\Delta x_{\max} - \Delta x_{\min} + 1) \times (\Delta y_{\max} - \Delta y_{\min} + 1) \times 4 \text{ bytes}$$

### Decision 4: Coordinate Space Reconciliation Across High-DPI

- **Context:** Desktop operating systems scale user interfaces at fractional DPI
  multipliers (100%, 125%, 150%, 200%). `Native GUI` UI layout (via the owned layout engine) and
  `UiEvent::Pointer*` positions are delivered in **logical Device-Independent
  Pixels (DIPs)** at a 96-DPI baseline. However, the canvas image document is a
  fixed-resolution **physical pixel array** (e.g., an unscaled 800×600 PNG).
- **Current Approach:** Pointer coordinates in `gui_drawing_board` map 1:1 (`x.max(0.0) as i32`, `y.max(0.0) as i32`),
  providing a direct pixel grid without intermediate scaling layers.
- **Future Design Consideration:** Scaling at the shell boundary: Maintain an explicit document coordinate
  transform ($\text{Document Space} \leftrightarrow \text{Widget DIP Space} \leftrightarrow \text{Physical Device Pixels}$)
  to support continuous zoom and pan (`ZoomFactor`, `PanOffset`) when panning across high-DPI displays.
- **Tradeoffs:**
  - *Advantages of 1:1 Direct Mapping:* Zero floating-point rounding error, predictable pixel placement,
    and straightforward undo/redo patches.
  - *Costs:* Without zooming transforms, large canvases must be navigated via scrollbars rather than smooth canvas panning.

### Decision 5: Static Enum Dispatch in the Inner Raster Loop

- **Context:** Drawing algorithms (Bresenham line stepping, midpoint ellipse
  equations, scanline flood fill, disc brush stamping) execute millions of inner-loop
  iterations per second.
- **Options Evaluated:**
  1. *Object-Oriented Trait Objects (`Box<dyn Tool>`):* Provide a dynamic trait
     with methods like `tool.step_pixel(&mut canvas, x, y)`.
  2. *Static Enum Dispatch (`PaintTool`):* Exhaustive enum matching with inlineable
     monomorphic pixel functions.
- **Decision:** Option 2.
- **Tradeoffs:**
  - *Advantages:* Eliminates dynamic dispatch (vtable pointer dereferencing) from
    inner pixel loops. The Rust compiler aggressively inlines color blending logic,
    vectorizes 32-bit RGBA pixel stores, and optimizes memory bounds checks outside
    the loop body.
  - *Costs:* Adding a new tool requires modifying the central `PaintTool` enum in
    `drawing_board_core.rs` rather than dynamically loading external tool plugins at runtime.

---

## 4. What Went Wrong (Historical War Stories)

A library's architecture is shaped not only by its successes, but by the subtle,
frustrating defects encountered during production development. The `Native GUI`
backlog documents several critical issues encountered while building and hardening
the paint application and its drawing backends.

### War Story 1: Vulkan Canvas Fallback Repaint Invalidation (B-457)

- **The Symptom:** In `gui_widget_vulkan_canvas` and early versions of the GPU paint
  example, opening the application without the optional `vulkan-demo` feature caused the
  canvas to show a blank or white rectangle on window repaint.
- **Root Cause Analysis:** On Win32 and X11, window resizing and expose triggers an asynchronous
  cascade of operating system messages (`WM_PAINT`, `ConfigureNotify`). The non-accelerated
  fallback path drew a demo software cube, but paint message handling did not persist
  the fallback drawing across subsequent invalidations.
- **The Remediation:** Archived row `B-457` repaired the Win32 fallback repaint handler,
  ensuring that fallback canvas geometry survives expose events cleanly until accelerated
  surfaces are initialized.

### War Story 2: String Table Hygiene and Mnemonic Verification

- **The Symptom:** Early development revealed that menu hotkeys and mnemonic shortcuts
  (`Ctrl+O`, `Ctrl+S`, `Ctrl+Shift+S`) risked being swallowed silently during modal dialog
  transitions if accelerator state was not carefully preserved.
- **Root Cause Analysis:** String tables lacked automated mechanical linting, and dialog
  bridges on Windows required explicit delegation of first-responder status to the initial
  editable child control so that accelerator tables were not disabled globally.
- **The Remediation:** String tables were placed behind strict mechanical hygiene tests.
  Furthermore, headless test scenarios in `mock_drawing_board.rs` were added to assert
  that mnemonic shortcuts remain functional across all modes.

### War Story 3: Ungated Platform Imports and Feature Coupling (B-001, B-008)

- **The Symptom:** A developer attempting to run `cargo check --examples --features gtk-backend`
  on Linux encountered a fatal compiler error: `E0433: failed to resolve: use of undeclared crate or module 'windows'`.
  The Linux build had failed on code inside a paint example.
- **Root Cause Analysis:** In the example (historically named `gui_vulkan_paint.rs`, later
  renamed `gui_gpu_paint.rs`), mouse coordinate queries used Win32 API functions
  (`GetAsyncKeyState`, `GetCursorPos`, `ScreenToClient`) inside the drawing loop (`B-008`).
  The import statements lacked target-operating-system cfg attributes (`#[cfg(target_os = "windows")]`),
  and `vulkan-demo` was not properly feature-gated (`B-001`).
- **The Remediation:** Strict compilation gates were established. Direct OS system calls
  were purged from examples and relocated into backend implementations. CI was configured
  to run multi-target cross-checks, guaranteeing that examples compile cleanly on default
  features without any native backend flags enabled.

### War Story 4: High-DPI Fractional Coordinate Verification (B-558)

- **The Symptom:** On Windows displays configured to 125% or 150% scaling, drawing
  with wide brushes risked leaving faint, 1-pixel-wide ghost artifacts along the edges of
  the stroke if subpixel damage bounds were truncated.
- **Root Cause Analysis:** At 125% scaling, 1 logical DIP corresponds to 1.25 physical
  pixels. When converting client coordinate bounding boxes to physical canvas damage
  rectangles, naive floating-point truncation can calculate invalidation bounds narrower
  than the rendered footprint.
- **The Remediation:** Archived row `B-558` (LAYOUT-004c) introduced gated 150%-scaled
  end-to-end verification runs. Damage calculations were verified against conservative
  bounding math:

$$\text{DamageMin} = \lfloor x \cdot s \rfloor, \quad \text{DamageMax} = \lceil (x + w) \cdot s \rceil$$

This guarantees that damage rectangles strictly enclose fractional sub-pixel extents.

---

## 5. What I Would Do Differently

Reviewing the evolution of `gui_drawing_board` reveals several areas where initial design
choices could be improved in a future revision:

1. **A Unified `CanvasLayer` Stack Rather Than Fixed Surface/Scene Tiers.**
   The current model hardcodes exactly two tiers: one `CanvasSurface` on the bottom
   and one `CanvasScene` on top. While sufficient for a simple paint app, modern
   creative software requires arbitrary layering (e.g., Background Image $\rightarrow$
   Vector Grid $\rightarrow$ Paint Layer 1 $\rightarrow$ Paint Layer 2 $\rightarrow$
   Selection Marquee). A more extensible architecture would expose an ordered
   `Vec<CanvasLayer>` stack, allowing developers to interleave raster and vector
   layers freely.
2. **First-Class Text Layout in Canvas Primitives.**
   The initial version of `CanvasScene` lacked sophisticated text layout primitives,
   relying on basic single-line text rendering. Adding rich annotations or watermark
   text required awkward workarounds. Incorporating a dedicated `CanvasPrimitive::FormattedText`
   backed by DirectWrite, Pango, and Core Text (as formalized in DRAW-008) should
   have been prioritized earlier in the drawing API roadmap.
3. **GPU-Accelerated Raster Compute Pipeline.**
   The current paint core performs raster operations (such as flood fill and brush
   stamping) entirely on the CPU using software loops over byte slices. While this
   guarantees 100% headless testability and identical cross-platform rendering, it
   limits performance when applying large blur filters or transforming high-resolution
   24-megapixel images. Integrating an optional, backend-agnostic compute layer
   (such as wgpu) would unlock GPU acceleration while keeping the software rasterizer
   as a reference fallback.

---

## 6. Headless Verification: The Mock Paint Twin

A core architectural principle of `Native GUI` is that **behavioral testing must
not require a display server**. In `examples/mock_drawing_board.rs`, the entire paint document
lifecycle is validated using `MockBackend`.

The headless test runner exercises over 20 distinct end-to-end scenarios, verifying:
- **Stroke Session Mechanics:** Ensures `begin_stroke`, `update_stroke`, and
  `commit_stroke` transition through states correctly without dropping coordinate samples.
- **Undo Invertibility Invariant:** Verifies that applying an edit, calculating its
  damage patch, applying the patch rollback, and asserting buffer equality restores
  the document to its exact byte-for-byte pre-stroke state:

$$\text{Restore}(\text{Apply}(\text{Doc}, \text{Op}), \text{Patch}) \equiv \text{Doc}$$

- **File Codec Round-Trips:** Validates that saving a document to an in-memory PNG
  buffer and re-decoding it yields identical dimensions and pixel data.
- **Boundary Rejection:** Asserts that out-of-bounds clicks, inverted selection boxes,
  and zero-sized canvas allocations return typed `PaintError` variants without panicking.

<!-- sample: standalone crate=native-gui prelude=apps/native-gui-examples/examples/common/drawing_board_core.rs -->
```rust
// Listing 30.2: Extract from drawing_board_core.rs undo verification
fn test_undo_invertibility_round_trip() {
    let mut doc = PaintDocument::new(64, 64).expect("create failed");
    let original_bytes = doc.image().pixels().to_vec();

    // Draw a red diagonal line across the document
    doc.set_tool(PaintTool::Line);
    doc.set_primary([255, 0, 0, 255]);
    doc.begin_stroke(0, 0);
    doc.stroke_to(63, 63);
    doc.end_stroke();

    // Assert pixels changed
    assert_ne!(doc.image().pixels(), &original_bytes[..]);

    // Apply undo patch rollback
    doc.undo().expect("undo failed");

    // Assert byte-for-byte identity restored
    assert_eq!(doc.image().pixels(), &original_bytes[..]);
}

fn main() {
    test_undo_invertibility_round_trip();
}
```

By decoupling raster math from windowing chrome, CI suites run hundreds of drawing
assertions across Linux, Windows, and macOS within milliseconds, catching regressions
long before visual screenshot manifests are reviewed.

---

## Summary

- **Separation of Concerns:** The paint application cleanly isolates GUI chrome
  (widgets) from document representation (pure Rust) and canvas presentation.
- **Direct Raster Previews:** The pure-Rust engine keeps previews in the working buffer,
  refreshing via `apply_surface` without vector overlay overhead.
- **Codec Discipline:** File format decoders belong in application space, protecting
  the core library from unnecessary dependencies and vulnerability surface area.
- **Robust Coalescing:** High-frequency input events are aggregated into continuous
  stroke sessions, bounding undo stack growth and maintaining UI thread responsiveness.
- **Coordinate Discipline:** 1:1 direct coordinate mapping eliminates floating-point
  invalidation fringe artifacts on scaled displays.
- **Headless-First Quality:** Comprehensive headless tests prove document logic,
  stroke math, and undo invertibility across 22 scenarios without requiring a graphical desktop.

---

## Try it

1. **Run the Headless Twin:**
   Execute the headless verification suite from your terminal:
   ```bash
   cargo run --example mock_drawing_board
   ```
   Observe the automated test output as it validates stroke commits, undo stacks,
   and file conversions across 22 distinct scenarios.

2. **Run the Native Application:**
   Launch the interactive paint application on your host platform:
   ```bash
   # On Windows:
   cargo run --features windows-backend --example gui_drawing_board

   # On Linux (requires GTK4):
   cargo run --features gtk-backend --example gui_drawing_board
   ```
   Select different tools, draw overlapping shapes, test the color palette, and
   verify that `Ctrl+Z` reliably undoes entire strokes.

3. **Extend the Engine with a Custom Tool:**
   Open `examples/common/drawing_board_core.rs` and implement a new `PaintTool`
   variant that draws custom brush strokes. Add a corresponding headless
   unit test in `mock_drawing_board.rs` ensuring that drawing produces
   the expected composite RGBA value.

---

*Sources:* `docs/prds/prd-paint-app.md`, `examples/gui_drawing_board.rs`, `examples/mock_drawing_board.rs`,
`examples/common/drawing_board_core.rs`, `examples/common/drawing_board_shell_core.rs`, `docs/design/canvas-api-rfc.md`.

**Next:** [Chapter 31 — Case Study: A Photo Gallery](ch-31-photo-gallery.md) →
