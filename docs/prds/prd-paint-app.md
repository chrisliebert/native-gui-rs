# PRD: native-gui Paint Application

## 1. Product Overview

### 1.1 Document Title and Version

- PRD: native-gui paint application
- Version: 1.0
- Date: 2026-09-12
- Epic design for the paint app work.

User story IDs continue the canonical scheme in [prd-core.md](prd-core.md) (`GH-001`–`GH-019`), the file manager PRD (`GH-020`–`GH-034`), the WYSIWYG editor (`GH-035`), and the photo gallery PRD (`GH-036`–`GH-049`); this epic starts at `GH-050`.

### 1.2 Product Summary

This epic delivers a **Paint application** in the spirit of Microsoft Paint: open an existing image, edit it with familiar tools, and save the result — on genuine GTK4 controls on Linux and genuine Win32 controls on Windows, with no webview and no custom-drawn widget controls.

The product is deliberately **raster-first**: the document is an RGBA8 pixel buffer, exactly like MS Paint's canvas, and every tool mutates pixels through a backend-agnostic engine in `apps/native-gui-examples/examples/common/` (`paint_core.rs`). Rendering and input ride on the library's Canvas program (`docs/design/canvas-api-rfc.md`): the document is displayed as a Canvas image resource and edited through Canvas pointer events, with the image never re-uploaded wholesale during a stroke — only committed changes and damage rectangles are.

The application ships as a paired native and headless example (`gui_paint` + `mock_paint` in this PRD; shipped in `apps/native-gui-examples/examples/` as `gui_drawing_board` + `mock_drawing_board` over `common/drawing_board_core.rs` and `Canvas` + `CanvasSurface`). The engine, tools, history, file I/O, and the complete open-edit-save loop are unit-testable and CI-testable through the Mock backend with no display, because all pixel semantics live in the shared core and not in backend code.

The paint app is also the natural consumer and stress case for the drawing API program: it exercises viewport metrics, DPI mapping, image resources, damage rectangles, and retained replay — requirements that vector demos use less aggressively than a stroke-based editor.

### 1.3 Why This Epic Now

- **It is the missing "editing" proof for images.** The photo gallery browses photos; the WYSIWYG editor authors widget layouts; no example yet edits pixels. Paint closes the loop: open, mutate, save.
- **It validates the drawing API against a real workload.** Post-commit raster updates, partial damage, image resources, and pointer coordinate mapping are exactly the parts of the drawing API (recorder, image resources, damage scheduling) that are easy to get subtly wrong; a paint app finds those gaps early.
- **It is a classic, self-explanatory demo.** "Open a PNG and draw on it" needs no explanation in a README, blog post, or conference hallway track.
- **It has a fully implementable first slice today.** The engine has no backend dependency: raster operations, tools, history, and PNG/JPEG round-trips can land and be proven headlessly before the Canvas image-resource rows complete.

## 2. Goals

### 2.1 Business Goals

- Ship a credible everyday drawing utility, not a demo widget: open, edit, undo, save, repeat.
- Make the paint example the canonical consumer of the drawing API and a driver of its parity evidence.
- Strengthen the "build real desktop apps in Rust" story with a third category of application (media viewing, productivity, and now creation/editing).
- Produce immediately legible screenshots: a real image being edited with a visible toolbar and palette.

### 2.2 User Goals

- Open an existing PNG/JPEG/GIF/BMP/WebP image and see it on a canvas.
- Draw and erase with predictable pixel-accurate behavior and a visible cursor/status feedback.
- Draw lines, rectangles, and ellipses with outline or filled styles.
- Fill an enclosed region with a single click.
- Pick colors from the image or a palette and keep painting with them.
- Undo/redo confidently, including many steps, without the app growing unboundedly.
- Save over the opened file or Save As, and never lose changes silently.

### 2.3 Non-Goals

- No layers, blending modes, filters, adjustments, or non-destructive editing; a single raster layer is the v1 contract.
- No selection tools, move/crop, text tool, or clipboard in v1 (stretch: GH-061).
- No gradient tool, airbrush, or pressure sensitivity (touch/pen input is a separate program).
- No RAW/HEIC decoding; supported formats follow the `image` crate's baseline codecs.
- No printing/export-to-PDF (a separate program).
- No custom-drawn widget controls: tool buttons, palette, and dialogs are native controls; only the canvas surface renders pixels.
- No macOS-specific work beyond the standard Cocoa parity lanes for the consumed drawing-API rows.

## 3. User Personas

### 3.1 Key User Types

- Casual user — screenshot annotation, quick touch-ups, resizing a picture.
- Teacher/creator — simple diagrams and marked-up images shared as files.
- Rust developer evaluating the library — studies raster engines, damage-based rendering, and Canvas integration.
- Library maintainer — uses the app to harden the drawing API with real-world requirements.

### 3.2 Basic Persona Details

- **Casual user**: Opens a photo or screenshot, draws an arrow or erases an artifact, saves. Expects MS Paint muscle memory: pencil, eraser, fill, shapes, color, undo, save.
- **Teacher/creator**: Draws simple diagrams (rectangles, ellipses, lines) over a base image and exports a PNG. Cares about crisp shapes and a readable toolbar.
- **Rust developer**: Reads `paint_core.rs` and the shell to learn the stroke/history model and how a Canvas is fed from an application-owned raster buffer.
- **Maintainer**: Watches which drawing-API contracts break under paint-like workloads and files doc-first follow-ups.

### 3.3 Role-Based Access

- **End user**: Full local file access with OS-user permissions; overwriting the opened file requires an explicit save action.
- **Developer**: Uses the public backend-agnostic API; the engine is dependency-free apart from the example-level image codec.
- **Maintainer**: Owns the drawing-API rows the app consumes and any new `Ui`/`Backend` capability discovered; files doc-first gaps rather than patching them in the example (AGENTS.md).

## 4. Functional Requirements

- **Open and display an image** (Priority: P0)
  - Open PNG/JPEG/GIF/BMP/WebP via the native file chooser (open-file mode exists today) or by path; decode failures produce a typed error and leave the current document untouched.
  - The document is an RGBA8 buffer; the first frame of animated sources is used; images larger than the safety limit (16,384 px per side or 100 MP total) are rejected with a clear message.
  - The canvas shows the image fit-to-window initially, with a checkerboard neutral backdrop for transparent areas.
- **Pencil and eraser** (Priority: P0)
  - Freehand strokes follow the pointer at pixel accuracy; the eraser writes transparency (not white) so saved PNGs keep alpha.
  - Brush size 1–32 px with round stamps; size changes apply to new strokes only.
- **Shapes** (Priority: P0)
  - Line, rectangle, and ellipse tools with drag-to-draw; a live preview follows the pointer and commits on release.
  - Outline/filled style toggle; outline width follows the brush size; shapes clip cleanly at canvas edges.
- **Flood fill** (Priority: P0)
  - Scanline fill of the connected region matching the clicked pixel's color, 4-connected, with a tolerance of 0 by default (exact RGBA match).
  - Fill is bounded by image edges and mismatching pixels; large fills complete without recursion depth limits.
- **Palette and eyedropper** (Priority: P0)
  - A fixed palette (16 standard colors + black/white), a current primary color, and an eyedropper that samples any pixel from the canvas into the primary color.
- **Undo and redo** (Priority: P0)
  - Per-stroke/per-operation granularity (`Ctrl+Z` / `Ctrl+Y`), including fill and shape commits; a new edit clears the redo stack.
  - History is bounded by bytes (default 64 MB) with oldest-first eviction; undo of an evicted step is simply unavailable (no corruption).
- **Save and export** (Priority: P0)
  - `Ctrl+S` saves over the opened path (or opens Save As when the document came from New); `Ctrl+Shift+S` always asks.
  - PNG preserves alpha; JPEG export composites onto white because the format has no alpha channel; save failures surface as an in-window error and leave the document marked dirty.
  - The window title carries a `*` while there are unsaved changes; closing with unsaved changes asks for confirmation.
- **New / clear / canvas size** (Priority: P1)
  - New document with a user-chosen size (default 800×600, white opaque); "Clear" resets to white as one undoable operation; canvas resize is a stretch goal.
- **Status and feedback** (Priority: P1)
  - Status line shows cursor position (`x, y`), image dimensions, zoom percentage, and the active tool; the pointer changes shape per tool where the platform allows.
- **Keyboard-first operation** (Priority: P1)
  - Tool shortcuts (`P` pencil, `E` eraser, `L` line, `R` rectangle, `O` ellipse, `F` fill, `I` eyedropper), size shortcuts (`[`/`]`), `Ctrl+Z/Y/S/Shift+S/O`, `Esc` cancels an in-progress shape drag.
- **Headless proof** (Priority: P0)
  - The full open-edit-save loop is exercised by `mock_paint` with real files in a temp directory and by unit tests in `paint_core.rs`; no display required.
- **Canvas integration** (Priority: P0 for the shell)
  - Painting is expressed through Canvas pointer events and the document is displayed as a Canvas image resource; committed strokes update only their damage rectangle.

## 5. User Experience

### 5.1 Layout

```
┌ menu bar ──────────────────────────────────────────────────────────────┐
│ File  Edit  View  Help                                                 │
├ toolbar ───────────────────────────────────────────────────────────────┤
│ [Pencil][Eraser][Line][Rect][Ellipse][Fill][Picker]  Size: [3 ▾]       │
│ Color: [■]   [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ] [ ]   │
├ canvas area ───────────────────────────────────────────────────────────┤
│                                                                        │
│              ┌─────────────────────────────────────────┐               │
│              │                                         │               │
│              │            image canvas                 │               │
│              │       (fit to window by default)        │               │
│              │                                         │               │
│              └─────────────────────────────────────────┘               │
│                                                                        │
├ status bar ────────────────────────────────────────────────────────────┤
│ 640×480 · 100% · pos 213, 118 · Pencil · saved *                      │
└────────────────────────────────────────────────────────────────────────┘
```

The canvas area is a scrollable container holding the Canvas surface; the toolbar and status bar are native controls. Multi-window is out of scope.

### 5.2 Core Flows

```mermaid
flowchart LR
    A[Launch] --> B[New 800x600 canvas]
    B --> C{Open image?}
    C -- yes --> D[File chooser -> decode -> fit to window]
    C -- no --> E[Paint on white canvas]
    D --> F[Select tool + color + size]
    E --> F
    F --> G[Drag on canvas: live preview]
    G --> H[Release: commit raster + history patch]
    H --> I{More edits?}
    I -- yes --> F
    I -- no --> J[Save / Save As PNG or JPEG]
```

### 5.3 Canvas Interaction Specification

- **Coordinate mapping**: pointer positions arrive in Canvas DIPs; the shell converts them through the viewport transform (offset + zoom) into image pixel coordinates, clamps to bounds, and sends integers to the engine. Out-of-bounds moves are clamped, never dropped, so strokes crossing the edge continue correctly.
- **Stroke lifecycle**: `PointerDown` begins a stroke (`begin_stroke`), `PointerMove` extends it (`stroke_to`), `PointerUp` commits it (`end_stroke`). Cancelling (`Esc` mid-drag) restores the pre-stroke pixels.
- **Live preview**: freehand tools mutate pixels directly; shape tools draw a preview outline that is restored and redrawn on every move. The preview never enters history until commit.
- **Display updates**: commit serializes only the dirty rectangle into the canvas image resource (or re-mints a resource when the row's API requires it) and invalidates that rectangle; during a freehand stroke the shell may coalesce updates per event-loop tick to avoid backpressure.
- **Cursor affordance**: crosshair cursor on the canvas; status line reflects position and tool; in-progress shape shows start/end coordinates in the status line.

### 5.4 Tool Specification

| Tool | Begin | Move | End | Notes |
|------|-------|------|-----|-------|
| Pencil | stamp at point | Bresenham segment + round stamp per pixel | commit | size 1–32 px |
| Eraser | same as pencil | same | commit | writes transparent (`0,0,0,0`) |
| Line | record start | restore preview, draw start→current | commit | brush-size width |
| Rectangle | record start | restore preview, draw outline from start to current | commit | filled option |
| Ellipse | record start | restore preview, midpoint ellipse in the drag bounding box | commit | filled option |
| Flood fill | single operation at point | — | immediate commit | scanline, 4-connected, exact match |
| Eyedropper | sample point | — | sets primary color | no history entry |

### 5.5 Keyboard Map

| Key | Action |
|-----|--------|
| `P` / `E` / `L` / `R` / `O` / `F` / `I` | pencil / eraser / line / rectangle / ellipse / fill / eyedropper |
| `[` / `]` | decrease / increase brush size |
| `X` | swap primary and secondary color (stretch) |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo |
| `Ctrl+O` | open image |
| `Ctrl+S` / `Ctrl+Shift+S` | save / save as |
| `Ctrl+N` | new document |
| `Esc` | cancel in-progress shape drag / close dialogs |
| `Ctrl+Q` | quit (with unsaved-changes guard) |

### 5.6 States

| State | Presentation |
|-------|--------------|
| No document (launch) | New 800×600 white canvas; status "New image" |
| Image opening/decoding | Status "Opening…"; UI stays responsive (decode off the UI thread once the native shell lands) |
| Dirty document | `*` in the title; status shows "modified" |
| Save succeeded | `*` clears; status "Saved <name>" |
| Save failed | In-window error (alert/status); document stays dirty; no data loss |
| Decode failed / unsupported file | Error alert with the reason; current document untouched |
| Oversized image | Clear rejection message with the size limit |
| Undo with empty history | No-op; commands greyed out |

### 5.7 Accessibility and Visual Polish

- Every tool button and palette swatch has an accessible name (`Pencil tool`, `Red color`) and appears in the focus order; the canvas has a description that updates with image dimensions and tool.
- Palette swatches are native buttons with `set_background_color`; selection is indicated by a border plus an addressable name, not color alone.
- No custom-drawn controls; the canvas is the only pixel surface.
- Undo depth, save state, and tool state are readable from the status line for both sighted and assistive-technology users.

## 6. User Stories

### 6.1 GH-050 — Open an Image and Start Editing It (P0)

**As a** user, **I want to** open an existing image and paint on it, **so that** I can retouch screenshots and photos with a familiar tool.

Acceptance criteria:

- `Ctrl+O` opens the native file chooser; a supported file decodes into an RGBA8 document and replaces the canvas, scaled to fit initially.
- The first frame of animated GIF/WebP sources is used; alpha is preserved for PNG and flattened to white only when exporting JPEG.
- Decode failures and unsupported formats leave the current document untouched and show the reason.
- Images beyond the safety limit (16,384 px per side or 100 MP total) are rejected with a clear message; the engine never panics on malformed input.
- The whole loop is proven headlessly: `mock_paint` opens a generated fixture, edits it, saves it, and reopens the file to verify the pixels.

### 6.2 GH-051 — Pencil and Eraser with Adjustable Size (P0)

**As a** user, **I want** freehand drawing and erasing with a size control, **so that** I can sketch and clean up precisely.

Acceptance criteria:

- A pencil stroke paints the primary color along the pointer path at pixel accuracy, with no gaps between move events (segment interpolation; unit-tested).
- The eraser writes transparent pixels, so erasing on a PNG then saving preserves a transparent hole.
- Brush size 1–32 px applies round stamps; changing the size affects new strokes only (unit test).
- Strokes are clipped at canvas edges without panics (unit test).

### 6.3 GH-052 — Line, Rectangle, and Ellipse Tools (P0)

**As a** user, **I want** shape tools with outline and filled styles, **so that** I can draw diagrams and annotations.

Acceptance criteria:

- Dragging previews the shape from the anchor point and commits exactly the previewed pixels on release (unit test: preview state equals committed state).
- Rectangle outline leaves the interior untouched; filled mode covers the interior; both include the border pixels.
- Ellipse uses the drag bounding box, touches all four extremes, and leaves the center untouched in outline mode.
- `Esc` during a drag restores the pre-stroke pixels and leaves no history entry.

### 6.4 GH-053 — Flood Fill (P0)

**As a** user, **I want** to fill an enclosed area with one click, **so that** I can color regions quickly.

Acceptance criteria:

- Fill spreads 4-connected from the clicked pixel and stops at any pixel whose RGBA differs (exact match, tolerance 0).
- Filling an already-matching region is a no-op (no history entry, no dirty flag change).
- Large regions fill without recursion-depth limits (scanline implementation), proven on a 2000×2000 fixture in tests.
- Fill respects image edges and enclosed boundaries (unit test with two regions separated by a barrier).

### 6.5 GH-054 — Palette and Eyedropper (P0)

**As a** user, **I want** a color palette and a way to pick colors from the image, **so that** my edits match existing content.

Acceptance criteria:

- The palette offers at least 16 fixed colors plus black and white; selecting a swatch updates the primary color shown in the toolbar.
- The eyedropper samples the exact RGBA under the pointer, including transparent pixels, and makes it the primary color (`0` alpha is shown but painted as fully transparent only for the eraser; the picker reports the sampled value).
- Picking does not modify the document and creates no history entry (unit test).

### 6.6 GH-055 — Undo and Redo with Bounded Memory (P0)

**As a** user, **I want** reliable undo/redo, **so that** I can experiment without fear.

Acceptance criteria:

- Every committed operation (stroke, shape, fill, clear) is one undo step; undo restores the exact prior pixels and redo reapplies the exact new pixels (unit tests inspect pixels).
- A new edit after undo clears the redo stack.
- History bytes are capped (default 64 MB) with oldest-first eviction; the app reports how many steps remain available; eviction never corrupts the document (unit test with a small cap).
- Undo/redo while a stroke is in progress is ignored safely.

### 6.7 GH-056 — Save, Save As, and Dirty Tracking (P0)

**As a** user, **I want** to save my edits back to disk safely, **so that** my work persists.

Acceptance criteria:

- `Ctrl+S` saves to the opened path in its original format where supported (PNG/JPEG), otherwise PNG; Save As always asks for a path.
- Saving clears the dirty flag; any subsequent edit sets it again; the title shows `*` while dirty.
- Closing the window with unsaved changes asks for confirmation (native confirm dialog) and can cancel the close.
- Save failures (read-only path, missing directory) are reported in-window and leave the document dirty; the pixel buffer is never lost.
- PNG save preserves alpha; JPEG export composites transparent pixels onto white (unit test reads the saved file back).

### 6.8 GH-057 — New, Clear, and Canvas Size (P1)

**As a** user, **I want** to start a fresh canvas or clear the current one, **so that** I can begin a new drawing without restarting the app.

Acceptance criteria:

- `Ctrl+N` creates a white opaque document at the chosen size (default 800×600, bounded by the safety limit).
- "Clear" resets the canvas to white as a single undoable operation.
- Opening a new document with unsaved changes goes through the same unsaved-changes guard as closing.

### 6.9 GH-058 — Status and Pointer Feedback (P1)

**As a** user, **I want** to see where I am and what will happen, **so that** editing feels precise.

Acceptance criteria:

- The status line shows cursor position in image pixels, image dimensions, zoom percentage, and the active tool.
- During a shape drag the status line shows the drag dimensions (`w × h`).
- The canvas pointer is a crosshair; toolbar tooltips carry the tool name and shortcut (`Pencil (P)`).

### 6.10 GH-059 — Keyboard-First Editing (P1)

**As a** power user, **I want** tool and command shortcuts, **so that** I can edit without menus.

Acceptance criteria:

- The section 5.5 keyboard map is implemented and documented; every map entry is exercised by a Mock-level test or a shell-level event test.
- Tool shortcuts switch tools without touching menus; `[`/`]` change the brush size and the toolbar reflects it.
- Shortcuts do not fire while a modal dialog is open (shortcut precedence per the keyboard contract).

### 6.11 GH-060 — Headless Proof (P0)

**As a** maintainer, **I want** the editor proven without a display, **so that** CI covers every commit.

Acceptance criteria:

- `mock_paint` runs with default features and prints PASS/FAIL per scenario; at least 12 scenarios cover new/open/save, PNG round-trip, JPEG flattening, pencil/eraser, shapes, fill, picker, undo/redo, eviction, dirty tracking, and error handling.
- `paint_core.rs` has at least 20 unit tests; `cargo test` and `cargo check --examples` pass with default features.
- The walkthrough is wired into `scripts/run_mock_widget_examples.sh`.

### 6.12 GH-061 — Stretch: Selection, Text, and View Navigation (P2)

**As a** user, **I want** crop/selection, a text tool, and zoom/pan, **so that** the editor covers more of MS Paint's daily surface.

Acceptance criteria:

- Selection rectangle with move and crop; insertion of pasted/image content is out of scope.
- Text tool rasterizes a short label with a font size picker (consumes the drawing program's text layout, when available).
- Zoom 25–800 % with fit/100 % actions and pan via scrollbars; pointer mapping remains exact at every zoom (pixel-probe tests).

## 7. Architecture

### 7.1 Module Layout

```
apps/native-gui-examples/examples/common/paint_core.rs   — RGBA document, tools, stroke sessions, history, raster ops, file I/O
apps/native-gui-examples/examples/gui_paint.rs           — native shell (toolbar, palette, canvas surface, shortcuts)
apps/native-gui-examples/examples/mock_paint.rs          — headless open-edit-save walkthrough (default features)
```

The shell owns no pixel logic: it translates events into engine calls and renders the engine's result.

### 7.2 Data Model (Sketch)

```rust
pub struct Rgba8Image { width: u32, height: u32, pixels: Vec<u8> } // row-major RGBA8

pub enum PaintTool { Pencil, Eraser, Line, Rectangle, Ellipse, FloodFill, Eyedropper }

pub struct PaintDocument {
    image: Rgba8Image,
    tool: PaintTool,
    primary: [u8; 4],
    brush_size: u32,          // 1..=32
    shape_filled: bool,
    stroke: Option<StrokeSession>,
    history: History,         // byte-capped undo/redo patches
    dirty: bool,
    path: Option<PathBuf>,
}

struct StrokeSession {
    tool: PaintTool,
    start: (i32, i32),
    last: (i32, i32),
    before: HashMap<usize, [u8; 4]>,   // original pixel values, captured on first touch
    preview: Vec<usize>,               // pixels currently painted by a shape preview
    bounds: Option<PixelBounds>,
}
```

Public operations: `begin_stroke`, `stroke_to`, `end_stroke`, `cancel_stroke`, `undo`, `redo`, `clear`, `open`, `save_png`, `save_jpeg`, plus tool/color/size setters and read-only access to the buffer for display and tests.

### 7.3 Stroke and History Model

- **Before-pixel capture**: the session records each pixel's original RGBA the first time a stroke touches it. Freehand tools append pixels; shape tools restore the previous preview (writing originals back) and repaint the new preview, so dragging a shape is O(perimeter) per move and never needs a full-canvas snapshot.
- **Commit**: on release, the session's bounds define one history `Patch { x, y, w, h, before, after }`; `after` is copied from the live buffer, `before` is densified from the capture map (untouched rect pixels are identical in both).
- **Eviction**: the history is capped by total patch bytes (default 64 MB, configurable for tests); oldest entries are dropped first. Undo/redo touches only the patch rect.
- **Undo/redo**: applying a patch copies the appropriate side of the rect into the buffer and moves the patch between the undo and redo stacks; the display update invalidates exactly that rect.

### 7.4 Raster Operations

- Bresenham line segments; round brush stamps via an offset table (no per-pixel square roots in the inner loop).
- Midpoint ellipse over the drag bounding box; rectangle outlines; both clip via the shared pixel-access path.
- Scanline (stack-based) flood fill over 4-connected exact RGBA matches, bounded by a visited bitmap to avoid revisits.
- All writes flow through `set_pixel_if_changed` so no-op writes never mark pixels or the document dirty by accident.

### 7.5 Canvas Integration

```mermaid
sequenceDiagram
    participant U as User
    participant S as Shell (gui_paint)
    participant E as Engine (paint_core)
    participant C as Canvas (library)
    U->>C: pointer down/move/up (DIP coords)
    C->>S: PointerDown/Move/Up events
    S->>E: begin_stroke / stroke_to / end_stroke (image coords)
    E-->>S: dirty rect (commit or preview damage)
    S->>C: update image resource pixels + invalidate damage rect
    C-->>U: retained replay of the updated scene
```

- The document's RGBA buffer is published as a Canvas image resource (`Ui::load_canvas_image` per the canvas-api-rfc). If the landed API cannot update a resource's pixels in place, the shell re-mints a resource per commit and submits a new scene with `CanvasDamage::Rect`; the PRD requires one of these two paths to exist before the native shell closes.
- Pointer mapping consumes Canvas metrics: viewport size, scale factor, and orientation; image coordinates are computed at 1:1 zoom or through the fit transform and clamped to bounds.
- Preview damage may coalesce per event-loop tick; commit damage is always exact.

### 7.6 Dependencies

| Dependency | Status | Needed for | Notes |
|------------|--------|-----------|-------|
| `image` dev-dependency (PNG/JPEG/GIF/BMP/WebP decode, PNG/JPEG encode) | land with the engine | open/save | Example-level only; never library code |
| CanvasRecorder core | open | shell display | Recorder + retained scene; ellipses/paths useful for previews |
| Native renderer parity | open | shell display | Replay across expose/resize; damage correctness |
| Typed Canvas image resources | open | shell display | In-memory RGBA resource; update or re-mint per commit |
| Damage/scheduling | open | shell updates | Rect damage + coalescing policy |
| GTK image replay | open | Linux lane | GTK currently skips `Image` primitives |
| Pointer events | done | shell input | `PointerDown/Move/Up` already exist on Canvas |
| Lifecycle/API RFC | done | shell mapping | DIP coordinates, metrics, invalidation semantics |

The engine deliberately has **no** library dependency: the engine is pure Rust and fully headless.

### 7.7 Performance Budgets

| Scenario | Target | Verification |
|----------|--------|--------------|
| 12 MP JPEG open + decode | ≤ 2 s | walkthrough timing note |
| Stroke segment handling | O(segment length), ≤ 16 ms for a 1000 px segment at size 32 | core unit timing (informal) |
| Shape drag move | O(perimeter) for outlines; filled drags bound by the drag area; never a full-buffer copy or scan | structural review + test |
| Flood fill 2000×2000 half-region | ≤ 250 ms | unit test bound (generous, CI-safe) |
| PNG save 12 MP | ≤ 1.5 s | walkthrough timing note |
| History memory | ≤ 64 MB default cap; one patch per operation | unit test with small cap |

### 7.8 Platform Notes

- **GTK4**: Canvas is the drawing surface; pointer events arrive through the existing canvas gesture/controller path; brush cursor is a CSS cursor on the canvas widget.
- **Win32**: Canvas pointer events are bridged from the custom window class; damage uses the existing invalidate path.
- **Cocoa**: consumes the same rows; verification follows the standard compile-only lane until a macOS runtime lane exists.
- **No paint-over-controls**: all drawing happens inside the Canvas surface; the app never draws controls (canvas-api-rfc scope).

## 8. Library Deltas Required

1. **Canvas image resource updates** (part of image resources and damage scheduling): either `update_canvas_image(id, rect, rgba)` or documented resource re-minting plus rect damage. The native shell must not invent a temp-file workaround; if the landed API lacks an update path, file a follow-up row under the drawing program and gate the native shell on it.
2. **Canvas rect damage on retained scenes**: required for stroke-rate updates without full-scene replacement.
3. **GTK image primitive replay**: required for the Linux lane to show the document at all.
4. **No new widget kinds**: the toolbar, palette, and status bar compose existing widgets only.

## 9. Delivery Plan

| Phase | Work | Content | Gate |
|-------|-----------|---------|------|
| A — Engine (headless) | headless engine | `paint_core.rs` (document, tools, history, raster ops, PNG/JPEG I/O), `mock_paint.rs` walkthrough, runner wiring | `cargo test`, `cargo check --examples`, `mock_paint` PASS |
| B — Shell | native shell | `gui_paint.rs`: toolbar, palette, canvas surface, pointer mapping, damage-based display updates, shortcuts, unsaved-changes guard | native smoke on Windows/Linux + screenshots; consumes the recorder, renderer parity, image resources, damage scheduling and GTK image replay |
| C — Docs | docs and gallery | README example matrix, testing matrix, runner scripts, gallery capture, tutorial section, CHANGELOG | gallery verify + link checks |
| D — Stretch | stretch features | selection/crop, text tool, zoom/pan, canvas resize | per-feature gates; text consumes the drawing API's text layout |

The epic closes when Phases A–C land and GH-050–GH-060 pass; Phase D is optional.

## 10. Success Metrics

### 10.1 User-Centric Metrics

- Open → first stroke under 3 s for a 12 MP photo (cold), under 1 s for a typical 1080p screenshot.
- 60 Hz pointer feedback during freehand strokes and shape drags on the reference machine.
- Save preserves exactly what the user saw (pixel-verified round trip).
- Zero data-loss paths: every destructive action is undoable or confirmed.

### 10.2 Business Metrics

- The paint example appears in the README example matrix with Linux and Windows screenshots.
- At least one external demo/article/social post shows an image being edited.
- The drawing API program gains one real consumer, with gaps filed as doc-first rows.

### 10.3 Technical Metrics

- `cargo test` and `cargo check --examples` pass with default features; the walkthrough runs headlessly in CI.
- ≥ 20 engine unit tests and ≥ 12 walkthrough scenarios.
- No `unwrap`/`expect` on user-controlled data in the engine; malformed inputs return typed errors.
- No new runtime dependencies; the only new dependency is the example-level `image` codec crate.

## 11. Risks and Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Drawing-API rows slip | GUI shell remains blocked after the engine lands | The engine is complete and headless; the native shell is explicitly gated and no temp-file workaround is allowed |
| Canvas image updates at stroke rate are too slow | Painting feels laggy | Rect damage, commit-only resource updates, preview coalescing per tick; budgets in section 7.7 |
| Memory growth from history on large images | App bloats or OOMs | Byte-capped patches, default 64 MB, oldest-first eviction, unit-tested |
| Decode bombs / malformed files | Crashes or huge allocations | Dimension/pixel caps before decode acceptance, typed errors, tests with malformed bytes |
| GTK image replay hidden-skip returns | Linux shows a blank canvas | The native shell is blocked on GTK image replay; typed capability error remains the fallback rather than a silent blank |
| Scope creep (layers, filters, selections) | Epic never closes | Non-goals explicit; stretch items only in Phase D |
| Preview/commit divergence for shapes | User commits something other than the preview | Preview pixels and commit use the same drawing routine; unit test asserts equality |

## 12. Open Decisions

- **Resource update strategy**: in-place `update_canvas_image` vs re-mint per commit — decide when image resources land; the PRD requires one documented path.
- **Zoom/pan in v1 or stretch**: currently stretch (GH-061); fit-to-window ships first.
- **Secondary color**: MS Paint's right-click-draws-secondary is deferred; the palette has one primary color in v1 (`X` swap is stretch).
- **History cap policy**: byte cap vs step cap — byte cap chosen; the UI may also offer a user-visible step count later.
- **Animated source handling**: first frame only in v1; animation playback belongs to the motion program.
