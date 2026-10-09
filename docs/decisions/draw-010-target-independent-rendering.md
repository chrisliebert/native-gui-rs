# DRAW-010 Contract: Target-Independent Rendering and Export

- **Backlog row:** B-128 (DRAW-010), lane L5 (draw-design-c) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Section 10: "Keep output targets separate from widgets", Phase 3).
  - `docs/quality/test-plan.md` (Canvas conformance, L1–L4 testing levels).
  - `docs/design/canvas-api-rfc.md` (Section 13: "Explicit non-goals: GetPixel/readback, screen capture, and printer document lifecycle (StartDoc, page setup) on the recorder; export targets live around scenes (B-128)").
  - `docs/decisions/cap-017-document-printing-preview-contract.md` (B-170 / CAP-017: print setup, preview, paginated jobs, and the strict boundary with B-128).
  - `docs/decisions/draw-009-canvas-damage-scheduling.md` (B-127: damage, invalidation, scheduling).
  - `apps/native-gui-examples/examples/canvas_api_prototype.rs` (B-120 prototype: `CanvasScene`, `CanvasRecorder`, `CanvasCommand`, geometry, colors).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/error.rs`.

---

## 1. Problem Statement & Scope

In desktop GUI applications (especially those migrating from wxWidgets, Qt, or MFC), drawing logic is rarely confined to an on-screen widget. Applications need to render the exact same graphical document to multiple output targets:

1. **On-screen presentation:** Displaying within a `WidgetKind::Canvas` inside the window hierarchy.
2. **Offscreen raster targets:** Generating in-memory RGBA pixel buffers for image processing, thumbnails, test assertions, and clipboard bitmaps (`wxMemoryDC` replacement).
3. **Image file export:** Saving high-resolution, deterministic PNG or JPEG files for sharing or storage.
4. **Vector document export:** Emitting resolution-independent SVG files and paginated PDF documents for publication.
5. **Native printing & print preview:** Feeding paginated pages into the host OS print subsystem (consuming CAP-017 / B-170).

### The wxWidgets Paradigm vs. `native-gui` Architecture

In classic wxWidgets code, an application writes a polymorphic drawing function:
```cpp
void DrawDocument(wxDC& dc, const Document& doc) {
    dc.SetPen(wxPen(*wxBLACK, 1));
    dc.DrawRectangle(10, 10, 100, 100);
}
```
This function is passed a `wxPaintDC` for on-screen painting, a `wxMemoryDC` for bitmap rendering, a `wxPrinterDC` for printing, or a `wxSVGFileDC` for vector export. While conceptually simple, this pattern couples drawing commands directly to live, stateful, platform-specific device contexts, resulting in non-portable coordinate behaviors, leaks of `StartDoc`/`StartPage` lifecycle, and impossible headless testing.

`native-gui` enforces a strict architectural boundary:

```mermaid
flowchart TD
    Doc[Application Document / State] -->|draw_document| Rec[CanvasRecorder]
    Rec -->|builds| Scene[Immutable CanvasScene]
    Scene --> T1[On-screen Canvas Widget Ui::set_canvas_scene]
    Scene --> T2[Offscreen RGBA Buffer render_scene_to_rgba]
    Scene --> T3[Deterministic PNG Exporter export_scene_to_png]
    Scene --> T4[Vector Exporters SVG / PDF]
    Scene --> T5[Print Page Adapter B-170 CAP-017]
```

### Core Architectural Decisions & Invariants

1. **`CanvasRecorder` is target-agnostic:** `CanvasRecorder` only records drawing commands into an immutable `CanvasScene`. It owns NO device contexts, NO OS printing primitives, NO file handles, and NO window handles.
2. **Lifecycle separation:** Printer setup dialogs, `StartDoc`/`StartPage`/`EndPage`/`EndDoc` lifecycle, file I/O, and cancel dialogs exist **around** scenes in dedicated adapters, never inside the recorder.
3. **Determinism:** Given the same `CanvasScene` and scaling options, offscreen rasterization and PNG export must produce identical pixel output across all supported desktop platforms.
4. **Graceful vector degradation:** Vector exporters (SVG/PDF) must cleanly translate supported primitives and provide an explicit, configurable **raster fallback** for commands unsupported by vector backends (e.g. platform-specific shaders or blend modes), avoiding silent omission.

---

## 2. Source Audit — Baseline & Current Code State

| Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Drawing Primitives** | Legacy `CanvasPrimitive::{Rect, Line, Text, Image}` | `crates/native-gui-core/src/widgets.rs` | Integer-based, pre-DRAW-002 legacy cut |
| **Modern Scene Prototype** | `CanvasScene`, `CanvasRecorder`, `CanvasCommand`, `Point`, `Rect`, `Size`, `Rgba8`, `Affine`, `Path` | `apps/native-gui-examples/examples/canvas_api_prototype.rs` | Frozen DRAW-002 prototype; owned `f32` geometry; **not yet in `src/`** |
| **In-Memory Surface** | `CanvasSurface` (`Arc<Vec<u8>>`) | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` | Added in B-272 (PA-101a); input to Canvas only, not an export target |
| **Offscreen Rasterizer** | None | - | **GAP**: No `render_scene_to_rgba` function |
| **Image File Export** | None | - | **GAP**: No `export_scene_to_png` function |
| **Vector Export** | None | - | **GAP**: No SVG or PDF exporters |
| **Print Adapter Boundary** | Contract defined in CAP-017 (B-170) | `docs/decisions/cap-017-document-printing-preview-contract.md` | B-170 specifies print service consuming B-128 page adapters |
| **Error Handling** | `GuiError::{UnsupportedCapability, ResourceExhausted, Backend}` | `crates/native-gui-core/src/error.rs` | Reused for export error reporting |

---

## 3. Reusable Document Flow (`draw_document` Pattern)

The recommended pattern for applications is a free function or method taking a mutable reference to `CanvasRecorder` along with logical viewport bounds:

```rust
/// Target-independent document rendering function.
///
/// Can be invoked to render to an on-screen widget, an offscreen image,
/// an SVG file, or a printed page without modifying drawing logic.
pub fn draw_document<D: DocumentModel>(
    draw: &mut CanvasRecorder,
    doc: &D,
    page_index: usize,
    viewport: Size,
) -> GuiResult<()> {
    draw.clear(Rgba8::WHITE);
    // Draw document content using standard CanvasRecorder commands...
    Ok(())
}
```

### Target Execution Examples

```rust
// 1. Target: On-screen Canvas Widget
let scene = CanvasScene::record(viewport, |draw| {
    draw_document(draw, &doc, 0, viewport)
})?;
ui.set_canvas_scene(canvas_id, scene)?;

// 2. Target: Offscreen RGBA Buffer (e.g. for thumbnail or pixel assertion)
let rgba = render_scene_to_rgba(&scene, 1.0, Some(Rgba8::WHITE))?;

// 3. Target: Deterministic PNG File
export_scene_to_png_file(&scene, "output.png", &PngExportOptions::default())?;

// 4. Target: Vector SVG String
let svg_string = export_scene_to_svg(&scene, &SvgExportOptions::default())?;

// 5. Target: Paginated PDF File
let mut pdf = PdfDocument::new(PaperSize::A4, Margin::uniform(36.0));
for page in 0..doc.page_count() {
    let page_scene = CanvasScene::record(pdf.page_size_dips(), |draw| {
        draw_document(draw, &doc, page, pdf.page_size_dips())
    })?;
    pdf.add_page(&page_scene)?;
}
pdf.save_to_file("document.pdf")?;
```

---

## 4. Offscreen RGBA Target

The offscreen rendering engine rasterizes an immutable `CanvasScene` into an owned, uncompressed RGBA pixel buffer without requiring an open window or display server connection.

### API Specification

```rust
/// An owned 32-bit RGBA pixel buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct RgbaBuffer {
    pub width: u32,
    pub height: u32,
    pub stride: usize, // bytes per row (width * 4 or aligned)
    pub pixels: Arc<Vec<u8>>, // row-major, 4 bytes per pixel: [R, G, B, A]
}

impl RgbaBuffer {
    /// Returns the pixel color at (x, y) if within bounds.
    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Rgba8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = (y as usize * self.stride) + (x as usize * 4);
        Some(Rgba8 {
            r: self.pixels[offset],
            g: self.pixels[offset + 1],
            b: self.pixels[offset + 2],
            a: self.pixels[offset + 3],
        })
    }
}

/// Rasterizes an immutable CanvasScene into an in-memory RGBA buffer.
pub fn render_scene_to_rgba(
    scene: &CanvasScene,
    scale: f32,
    background: Option<Rgba8>,
) -> GuiResult<RgbaBuffer>;
```

### Backend Implementation Strategy

1. **Headless & Reference Engine (All platforms / CI):**
   - Implemented via a headless software rasterizer (e.g. `tiny-skia` evaluated in B-121) behind an internal workspace dependency.
   - Provides deterministic cross-platform goldens for unit tests without GPU or X11/Wayland requirements.
2. **Native Platform Backends:**
   - **Win32:** Can utilize Direct2D `ID2D1BitmapRenderTarget` / WIC (Windows Imaging Component) bitmap target.
   - **Linux:** Utilizes Cairo Image Surface (`cairo_image_surface_create(CAIRO_FORMAT_ARGB32, ...)`).
   - **macOS:** Utilizes Core Graphics `CGBitmapContextCreate`.

---

## 5. Deterministic PNG Export

Exporting a `CanvasScene` to PNG must produce clean, standards-compliant PNG images with predictable encoding suitable for visual regression testing and user downloads.

```rust
#[derive(Clone, Debug)]
pub struct PngExportOptions {
    /// Scale factor relative to 96-DPI logical DIPs (default: 1.0 = 96 DPI, 2.0 = 192 DPI).
    pub scale: f32,
    /// Dots per inch for physical dimension metadata in the PNG pHYs chunk (default: 96.0 * scale).
    pub dpi: f32,
    /// Background clear color. If None, produces a transparent PNG.
    pub background: Option<Rgba8>,
}

impl Default for PngExportOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            dpi: 96.0,
            background: None,
        }
    }
}

/// Exports a CanvasScene to an encoded PNG byte stream.
pub fn export_scene_to_png(
    scene: &CanvasScene,
    options: &PngExportOptions,
) -> GuiResult<Vec<u8>>;

/// Convenience wrapper that writes the exported PNG directly to disk.
pub fn export_scene_to_png_file<P: AsRef<std::path::Path>>(
    scene: &CanvasScene,
    path: P,
    options: &PngExportOptions,
) -> GuiResult<()>;
```

### Determinism Invariants

- **Metadata inclusion:** Emits the standard `pHYs` chunk reflecting the requested DPI, ensuring that image viewers and Word/PDF import engines preserve physical scale.
- **Color profile:** Straight alpha RGBA8, conforming to standard sRGB color space.
- **Deterministic compression:** Compression level is fixed (e.g. Deflate level 6 with standard filtering) so that automated test suites produce reproducible SHA-256 hashes for identical inputs on the reference rasterizer.

---

## 6. Capability-Gated Vector Export (SVG & PDF)

Vector export preserves geometric fidelity, crisp typography at all zoom levels, and compact file sizes.

### Capability Declarations

```rust
pub struct ExportCapabilities {
    pub offscreen_rgba: bool,   // always true
    pub png_export: bool,       // always true
    pub svg_export: bool,       // true when SVG serializer is compiled
    pub pdf_export: bool,       // true when PDF serializer is compiled
    pub raster_fallback: bool,  // true if hybrid rasterization fallback is enabled
}
```

### 1. SVG Export

```rust
#[derive(Clone, Debug, Default)]
pub struct SvgExportOptions {
    /// Optional CSS class prefix to avoid namespace collisions.
    pub class_prefix: Option<String>,
    /// How to handle unsupported primitives (e.g. complex composite modes).
    pub fallback_mode: RasterFallbackMode,
}

/// Serializes a CanvasScene to an XML SVG 1.1 / SVG 2.0 string.
pub fn export_scene_to_svg(
    scene: &CanvasScene,
    options: &SvgExportOptions,
) -> GuiResult<String>;
```

**Primitive Translation Table:**
- `Rect` $\to$ `<rect x="..." y="..." width="..." height="..." ... />`
- `RoundedRect` $\to$ `<rect rx="..." ry="..." ... />`
- `Ellipse` $\to$ `<ellipse cx="..." cy="..." rx="..." ry="..." ... />`
- `Path` $\to$ `<path d="M... L... C... Z" ... />`
- `Affine` $\to$ `transform="matrix(a, b, c, d, e, f)"`
- `ClipRect` $\to$ `<clipPath id="..."> <rect ... /> </clipPath>`
- `Rgba8` $\to$ `fill="rgb(r,g,b)" fill-opacity="a"`
- `draw_image` $\to$ `<image href="data:image/png;base64,..." />`
- `draw_text` $\to$ `<text ...>string</text>` (with layout positioning)

### 2. PDF Document Export

```rust
pub struct PdfDocument {
    paper_size: PaperSize,
    margins: Margin,
    pages: Vec<CanvasScene>,
}

impl PdfDocument {
    pub fn new(paper_size: PaperSize, margins: Margin) -> Self;
    pub fn add_page(&mut self, scene: &CanvasScene) -> GuiResult<()>;
    pub fn page_count(&self) -> usize;
    pub fn save<W: std::io::Write>(&self, writer: &mut W) -> GuiResult<()>;
    pub fn save_to_file<P: AsRef<std::path::Path>>(&self, path: P) -> GuiResult<()>;
}
```

---

## 7. Raster Fallback for Unsupported Vector Commands

Certain complex drawing commands cannot be natively represented in standard vector formats without loss of visual appearance (e.g., custom blur filters, non-standard blend modes, hardware shader extensions, or complex platform glyph shaping).

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RasterFallbackMode {
    /// Return an explicit GuiError::UnsupportedCapability error if any command
    /// cannot be expressed in pure vector format.
    Never,
    /// Rasterize only the bounding box of the unsupported command group into
    /// an embedded PNG/bitmap element, keeping the rest of the document as vectors.
    Subtree,
    /// Fall back to rasterizing the entire page as a high-resolution bitmap.
    FullPage,
}
```

- When `RasterFallbackMode::Subtree` is active, the exporter computes the transformed bounding box of the unsupported primitive, invokes `render_scene_to_rgba` for that sub-scene, and embeds the resulting raster snippet.
- This gives adopters predictable control: technical document pipelines can demand strict vector purity (`Never`), while visual reporting tools can choose seamless visual fidelity (`Subtree`).

---

## 8. Multi-Page Document Model & Print Adapter Boundary

A critical requirement of B-128 is maintaining a clean architectural separation from B-170 (CAP-017 Document Printing):

```
+-------------------------------------------------------------+
|              B-128 (This Contract): Export Engine           |
|  - Owns CanvasScene multi-page collection / generation      |
|  - Owns draw_document(&mut CanvasRecorder, ...) flow        |
|  - Owns target-independent CanvasPageAdapter trait          |
+-------------------------------------------------------------+
                              |
                              v implements adapter
+-------------------------------------------------------------+
|            B-170 (CAP-017): OS Print Service Subsystem      |
|  - Owns Native Print Dialogs (Win32, GTK, Cocoa)            |
|  - Owns Printer Device Enumeration & Capabilities           |
|  - Owns OS Printing Lifecycle: StartDoc / StartPage / EndDoc|
|  - Calls CanvasPageAdapter::render_page(page_num, recorder) |
+-------------------------------------------------------------+
```

### The `CanvasPageAdapter` Trait

```rust
/// Trait implemented by multi-page document providers.
///
/// Consumed by the B-170 print service to render individual pages on demand.
pub trait CanvasPageAdapter {
    /// Returns the total number of pages in the document.
    fn page_count(&self) -> usize;

    /// Renders the specified page into the provided CanvasRecorder.
    fn render_page(
        &self,
        page_index: usize,
        recorder: &mut CanvasRecorder,
        printable_area: Size,
    ) -> GuiResult<()>;
}
```

**Boundary Rules:**
- `CanvasRecorder` has **no knowledge** of physical paper sizes, trays, duplexing, printer drivers, or spoolers.
- `CanvasScene` contains **no page breaks**. A multi-page document is represented as a sequence of `CanvasScene` instances or a `CanvasPageAdapter` generator.

---

## 9. Error Handling, Streaming & Cancellation

Large export jobs (e.g. a 500-page PDF report or batch high-resolution PNG rendering) require bounded resource consumption and cooperative cancellation.

### 1. Cooperative Cancellation

```rust
pub trait CancellationToken {
    fn is_cancelled(&self) -> bool;
}

pub fn export_document_to_pdf_with_cancel<D: CanvasPageAdapter, C: CancellationToken>(
    document: &D,
    path: &std::path::Path,
    cancel: &C,
) -> GuiResult<()>;
```

If `cancel.is_cancelled()` returns `true` during page processing, export terminates promptly and returns `GuiError::Cancelled` without leaving corrupted partial files on disk.

### 2. Memory & Streaming Bounds

- Multi-page PDF export streams serialized page streams and object tables directly to the output `io::Write` target, rather than buffering thousands of uncompressed raster buffers in RAM.
- Peak resident memory during a 100-page vector export must remain under **50 MB**.

---

## 10. Mock Backend & Verification Plan

### Mock Exporter Surface

The test suite must verify target-independent rendering and export headlessly in CI without external graphics drivers or display servers:

```rust
#[derive(Default)]
pub struct MockExportRecorder {
    pub rendered_scenes: Vec<CanvasScene>,
    pub emitted_formats: Vec<String>,
}
```

### Automated Verification Test Suite

1. **Target-Independence Test (`tests/canvas_export.rs`):**
   - Write a single `draw_sample_chart(draw, size)` function.
   - Render it to: (a) a Mock `CanvasScene`, (b) an offscreen `RgbaBuffer`, (c) an encoded PNG, (d) an SVG string.
   - Assert that all four output channels succeed without error and preserve identical geometric counts.
2. **Deterministic Golden Pixels (L2 Test):**
   - Export an integer-aligned test scene with solid rects, circles, and lines to PNG.
   - Verify that the resulting PNG matches a committed golden file byte-for-byte.
3. **SVG Parser Invariant Check:**
   - Export complex scenes containing nested transforms, clips, and paths to SVG.
   - Validate that the output string parses cleanly with an XML validator and contains conforming SVG tags.
4. **Raster Fallback Verification:**
   - Insert an unsupported primitive mock into a scene.
   - Test `RasterFallbackMode::Never` $\to$ asserts `Err(GuiError::UnsupportedCapability)`.
   - Test `RasterFallbackMode::Subtree` $\to$ asserts the SVG contains an `<image>` element embedding PNG data.
5. **Streaming Memory Ceiling Test:**
   - Export a 100-page document through `CanvasPageAdapter`.
   - Monitor heap allocations: assert memory does not scale linearly with page count.
