# Decision Contract: PA-103 Paint Application Stretch Capabilities Specification

- **ID:** B-251 / PA-103
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L4 design-stretch-paint
- **Scope:** `apps/native-gui-examples/examples/common/paint_core.rs`, `apps/native-gui-examples/examples/common/paint_shell_core.rs`, `apps/native-gui-examples/examples/gui_paint.rs`, `apps/native-gui-examples/examples/mock_paint.rs`

---

## 1. Context and Problem Statement

The Native GUI Paint application (`apps/native-gui-examples/examples/gui_paint.rs`, `apps/native-gui-examples/examples/common/paint_core.rs`, `apps/native-gui-examples/examples/common/paint_shell_core.rs`, per `docs/prds/prd-paint-app.md` GH-050…GH-060) delivers a faithful, pure-native recreation of classic desktop raster editors (such as Microsoft Paint). The v1.0 baseline provides freehand pencil, disc-brush eraser, straight line, unfilled/filled rectangle, midpoint ellipse, scanline flood fill, color picker eyedropper, and byte-capped undo/redo patches.

However, workstation image authoring requires stretch capabilities (GH-061 / PA-103):
1. **Marquee Selection & Canvas Crop**: Rectangular selection allowing region translation, deletion, and canvas cropping with full undo/redo.
2. **Floating Text Insertion Layer**: Typography-driven in-place text entry box with live editing, caret navigation, and rasterized alpha-blended commitment to the canvas buffer.
3. **Interactive Pan and Zoom Engine**: Discrete zoom levels (25% to 800%), focal-point zoom, pan gestures, and pixel-grid overlay at high magnification (>= 400%).
4. **Canvas Dimension Resizing**: Arbitrary canvas resizing with 9-quadrant anchor points and optional aspect-ratio lock.

This contract specifies the normative data structures, state machines, math routines, and verification test scenarios for these stretch capabilities.

---

## 2. Architectural Overview

All stretch functionality adheres to the core `native-gui` architectural invariant (**AGENTS.md**):
- **Core Raster Logic in `paint_core.rs`**: Completely headless and platform-agnostic. All geometry math, pixel blending, rasterization, and history storage operate directly on `Rgba8Image` buffers.
- **Command & Input Translation in `paint_shell_core.rs`**: Keyboard shortcuts, action mapping, zoom step arithmetic, and canvas anchor point translations are decoupled from OS events.
- **Thin Native Presentation in `gui_paint.rs`**: Native Win32/GTK4/Cocoa window, toolbar buttons, canvas surface display, and status bar text.
- **Headless Verification in `mock_paint.rs`**: Full walkthrough validation runnable under `cargo test` and headless CI.

```mermaid
flowchart TD
    subgraph Native Shell ["gui_paint.rs (Native / Mock Shell)"]
        UI[Canvas & Toolbar Controls]
        Events[Pointer & Keyboard Events]
    end

    subgraph Command Layer ["paint_shell_core.rs"]
        KeyMap[Key & Shortcut Mapping]
        ZoomMath[Zoom & Pan Transform Engine]
        ResizeCalc[9-Quadrant Anchor Calculations]
    end

    subgraph Raster Core ["paint_core.rs"]
        Doc[PaintDocument]
        SelMachine[SelectionState: Marquee & Floating]
        TextMachine[TextInsertionState & Bitmap Rasterizer]
        HistoryStack[History: PixelPatch & DimensionPatch]
    end

    Events --> KeyMap
    Events --> ZoomMath
    KeyMap --> Doc
    ZoomMath --> Doc
    ResizeCalc --> Doc
    Doc --> SelMachine
    Doc --> TextMachine
    Doc --> HistoryStack
    Doc --> UI
```

---

## 3. Marquee Selection and Floating Selection Layer

### 3.1 Selection Geometry: `SelectionRect`

A normalized rectangular region on the canvas coordinate space:
- `x: i32, y: i32`: Signed top-left coordinate (can temporarily extend outside canvas bounds during dragging or translation).
- `width: u32, height: u32`: Non-negative dimensions in canvas pixels.

Methods:
- `from_points(p1: (i32, i32), p2: (i32, i32)) -> SelectionRect`: Normalizes arbitrary drag points such that `width = |x2 - x1| + 1` and `height = |y2 - y1| + 1`.
- `clamp_to(&self, canvas_w: u32, canvas_h: u32) -> Option<SelectionRect>`: Clamps rectangle to canvas boundaries; returns `None` if completely disjoint.
- `translate(&self, dx: i32, dy: i32) -> SelectionRect`: Translates origin by `(dx, dy)`.
- `union(&self, other: &SelectionRect) -> SelectionRect`: Minimal bounding box enclosing both.

### 3.2 Selection State Machine: `SelectionState`

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Defining: begin_selection(x, y) [Mouse Down]
    Defining --> Defining: update_selection(x, y) [Mouse Drag]
    Defining --> Selected: end_selection() [Mouse Up]
    Defining --> None: cancel_selection() [Esc]
    Selected --> None: deselect() / cancel_selection()
    Selected --> Floating: lift_selection()
    Floating --> Floating: move_floating_selection(dx, dy)
    Floating --> Selected: commit_floating_selection() [Bake Pixels]
    Floating --> None: cancel_selection() [Restore Original Pixels]
```

1. **`None`**: No selection active.
2. **`Defining { origin: (i32, i32), current: (i32, i32), rect: SelectionRect }`**: Dragging marquee box.
3. **`Selected { rect: SelectionRect }`**: Bounding box established over static canvas pixels.
4. **`Floating { original_rect: SelectionRect, current_rect: SelectionRect, pixels: Vec<u8> }`**: Pixels lifted from canvas (canvas area cleared to white/transparent); floating pixels translate freely until committed or cancelled.

---

## 4. Canvas Crop Mathematics and Dimension Patches

### 4.1 Crop Execution
When `crop()` or `crop_to_rect(rect)` is invoked:
1. If floating selection is active, it is committed to canvas first.
2. The selection rectangle is clamped to current canvas dimensions. If clamped area is zero, `PaintError::InvalidDimensions` is returned.
3. `DimensionPatch` is constructed storing:
   - `before_width, before_height, before_pixels`
   - `after_width, after_height, after_pixels`
4. The canvas image buffer is replaced with the cropped pixel sub-matrix.
5. `DimensionPatch` is pushed to undo history.
6. Selection resets to `SelectionState::None`.

### 4.2 Undo/Redo of Dimension Changes
`HistoryPatch::Dimension(DimensionPatch)` swaps the entire canvas pixel buffer and updates `width` and `height`, generating full-canvas dirty rectangle damage.

---

## 5. Floating Text Insertion Layer

### 5.1 Typography Configuration: `TextTypography`

```rust
pub struct TextTypography {
    pub font_size: u32,
    pub font_family: String,
    pub bold: bool,
    pub italic: bool,
    pub color: Color,
}
```

- `line_height()`: `(font_size * 1.25).ceil().max(6.0) as u32`.
- `char_advance(c: char)`: Proportional advance width scaled from base 8x8 font grid with bold overhang adjustments.

### 5.2 Text State Machine: `TextInsertionState`

1. **`Inactive`**: Text tool idle.
2. **`Active { origin: (i32, i32), buffer: String, cursor: usize, typography: TextTypography, bounding_box: SelectionRect }`**:
   - Keyboard character entry (`insert_text_char`, `insert_text_str`).
   - Backspace / Delete editing (`delete_text_backspace`, `delete_text_delete`).
   - Caret navigation (`move_text_cursor`, `set_text_cursor`).
   - Automatic bounding box re-measurement on every buffer modification.
3. **`Committed { rect: SelectionRect, text: String, typography: TextTypography }`**: Text rasterized and alpha-blended into canvas.

### 5.3 Rasterization and Alpha Blending
- Compact 8x8 ASCII font bitmap covering codepoints 32 (`' '`) to 126 (`'~'`) scaled to `font_size`.
- Italic slant applies horizontal offset `slant = (line_height - y) * 0.25`.
- Glyphs rendered with `typography.color`; non-ink pixels remain transparent (`[0, 0, 0, 0]`).
- Commit blends raster buffer into canvas via standard Porter-Duff source-over alpha blending:
  $$\text{out}_c = \frac{\text{src}_c \cdot \alpha_{\text{src}} + \text{dst}_c \cdot (255 - \alpha_{\text{src}})}{255}$$
- Generates an undoable `PixelPatch` covering the affected bounding rectangle.

---

## 6. Zoom & Pan Coordinate Transform Pipeline

### 6.1 Zoom Levels
Discrete zoom levels supported:
`25%, 50%, 75%, 100%, 150%, 200%, 300%, 400%, 600%, 800%`.

### 6.2 Coordinate Mapping
- **Screen DIP to Canvas Pixel**:
  $$\text{canvas}_x = \left\lfloor \frac{\text{screen}_x - \text{offset}_x}{\text{scale}} \right\rfloor$$
- **Focal-Point Zoom**: Zooming preserves the canvas pixel coordinate under the mouse cursor across zoom factor transitions.
- **Pixel Grid Overlay**: When zoom scale $\ge 400\%$, a subtle 1-pixel grid lines overlay is rendered along pixel boundaries for precision editing.

---

## 7. Canvas Resize Dialog & Anchor Calculations

### 7.1 Anchor Points
Resizing the canvas supports 9 anchor quadrants:
`TopLeft, TopCenter, TopRight, CenterLeft, Center, CenterRight, BottomLeft, BottomCenter, BottomRight`.

### 7.2 Offsets and Fill
- New canvas area outside the old image is initialized to `WHITE` `[255, 255, 255, 255]`.
- Existing image blitted to the offset determined by anchor alignment.
- Undoable `DimensionPatch` pushed to history.

---

## 8. History Buffer & Undo/Redo Integration

- Default history memory cap: `DEFAULT_HISTORY_BYTES = 64 * 1024 * 1024` (64 MB).
- Stores both `PixelPatch` (localized bounding box updates) and `DimensionPatch` (canvas resize/crop).
- Oldest patches evicted FIFO when memory consumption exceeds cap.

---

## 9. Keyboard Shortcuts & User Interactions

| Action | Shortcut | Condition |
| :--- | :--- | :--- |
| Select All | `Ctrl+A` | Establishes marquee over `(0, 0, width, height)` |
| Crop | `Ctrl+Shift+X` | Active selection required |
| Delete Selection | `Delete` | Clears selected area to white |
| Escape | `Esc` | Cancels defining selection or active text session |
| Zoom In | `Ctrl++` / `Ctrl+=` | Steps zoom level up |
| Zoom Out | `Ctrl+-` | Steps zoom level down |
| Actual Size | `Ctrl+0` | Resets zoom to 100% |

---

## 10. Normative Conformance Test Scenarios

- **PA103-001**: Marquee selection drag normalizes inverted start/end coordinates.
- **PA103-002**: Marquee selection clamps to canvas bounds and rejects disjoint regions.
- **PA103-003**: Selection lift clears source area to white and transitions to `Floating`.
- **PA103-004**: Floating selection moves by signed offset `(dx, dy)` and preserves pixel integrity.
- **PA103-005**: Floating selection commit bakes pixels into new canvas location and registers undo `PixelPatch`.
- **PA103-006**: Floating selection cancel restores original canvas pixels and removes lift patch.
- **PA103-007**: Delete selection clears region to white with undo support.
- **PA103-008**: Canvas crop resizes canvas to selection rectangle and pushes `DimensionPatch`.
- **PA103-009**: Canvas crop undo restores original dimensions and pixel buffer.
- **PA103-010**: Text insertion session initializes at origin with typography defaults.
- **PA103-011**: Text insertion character entry, backspace, and cursor navigation maintain UTF-8 boundaries.
- **PA103-012**: Text bounding box automatically expands as characters and newlines are entered.
- **PA103-013**: Text commit rasterizes glyphs with alpha blending and pushes undo `PixelPatch`.
- **PA103-014**: Empty or whitespace-only text commit cancels without pushing empty undo patch.
- **PA103-015**: History eviction properly accounts for combined `PixelPatch` and `DimensionPatch` sizes under 64 MB budget.
