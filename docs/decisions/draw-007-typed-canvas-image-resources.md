# DRAW-007 Contract: Typed Canvas Image Resources

- **Backlog row:** B-125 (DRAW-007), lane L4 (draw-design-b) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Treat images as resources and Phase 2).
  - `docs/design/canvas-api-rfc.md` (Section 6: Command vocabulary; Section 8: Images and text as resources; Section 10: Capability tiers).
  - `docs/quality/test-plan.md` (Canvas drawing conformance, resource lifetime, and leak prevention).
  - `docs/backlog.md` (B-125, B-119, B-120, B-122, B-124, B-201, B-202, B-272).
  - `apps/native-gui-examples/examples/canvas_api_prototype.rs` (DRAW-002 prototype vocabulary: `CanvasScene`, `CanvasRecorder`, `Rect`, `Point`, `Size`, `Rgba8`).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`.

---

## 1. Problem Statement & Scope

In native desktop GUI applications (such as CAD viewports, diagram editors, photo previewers, mapping tools, and data visualization dashboards), drawing images alongside vector paths and text is a core requirement. In `wxWidgets`, applications migrate from `wxBitmap`, `wxImage`, and `wxGraphicsBitmap`.

In `native-gui`, the initial legacy cut of `WidgetKind::Canvas` provided an ad-hoc primitive:
```rust
CanvasPrimitive::Image { x: i32, y: i32, width: u32, height: u32, source: String }
```

### Why the Legacy Approach Failed

1. **Unbounded Decode on Paint:** Passing a raw path `source: String` in the display list leaves decoding to the backend render loop. Re-decoding a multi-megabyte JPEG or PNG from disk on every 60 Hz expose event causes catastrophic frame drops, disk I/O churn, and memory ballooning.
2. **Silent Failure & Missing Parity:** GTK4 silently skipped `CanvasPrimitive::Image` because decoding was not wired; Win32 rejected scenes containing images with `UnsupportedWidget("canvas_image")`; Cocoa had only a partial unverified stub.
3. **Ambiguous Coordinate Semantics:** The legacy signature conflated physical raster pixels with logical DIPs. It offered no sub-rectangle cropping (spritesheets, atlas textures), no control over aspect-ratio scaling, no sampling filter selection (pixel art vs smooth photo), and no opacity.
4. **Unmanaged Resource Lifetimes:** There was no handle ownership, no cache eviction strategy, and no way to share a single in-memory decoded texture across multiple scenes or canvases.

### Core Principles & Architectural Decisions

- **Decode-Once, Retain-Native:** Image loading and decoding happen upfront on the UI thread or background task. Backends receive decoded pixel buffers or native surface/texture handles and cache them under a stable `CanvasImageId`.
- **Physical Source Pixels vs Logical Destination DIPs:** Source cropping rectangles (`source_rect`) are expressed in **physical image pixels** $[0, 0, \text{width}_{\text{px}}, \text{height}_{\text{px}}]$. Destination placement (`dest_rect`) is expressed in **logical Canvas DIPs** at 96 DPI.
- **Scene-Held Resource Lifetime:** A `CanvasImage` handle wraps an `Arc<CanvasImageId>`. The underlying backend native texture/surface remains resident as long as the application holds the handle *or* an active `CanvasScene` references it. When all references drop, the backend deterministically releases native GPU/GDI/Cairo allocations.
- **Fail Early & Explicitly:** Malformed formats, corrupt bytes, invalid dimensions, and I/O failures return structured `GuiError`s at load time. Portable replay commands never silently discard image drawing.
- **Deprecate Legacy String Primitives:** The legacy `CanvasPrimitive::Image { source: String, .. }` is deprecated and migrated to typed `CanvasImageId` handles.

---

## 2. Source Audit — Baseline & Current Code State

| Component / Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Canvas Widget** | `WidgetKind::Canvas`, `WidgetSpec.canvas_scene` | `crates/native-gui-core/src/widgets.rs` | Exists; holds legacy `CanvasScene` |
| **Legacy Canvas Image** | `CanvasPrimitive::Image { x, y, width, height, source: String }` | `crates/native-gui-core/src/widgets.rs` | Ad-hoc string path; integer DIPs; no cropping; no sampling; no opacity |
| **Legacy Win32 Handling** | Rejects `Image` with `UnsupportedWidget("canvas_image")` | `crates/native-gui-win32/src/lib.rs` | **GAP**: No GDI/Direct2D bitmap decode or painting |
| **Legacy GTK4 Handling** | Silently skipped during Cairo replay | `crates/native-gui-gtk/src/lib.rs` | **GAP**: No GdkTexture or Cairo image surface replay |
| **Legacy Cocoa Handling** | `NSImage` fallback stub in `NativeGuiCanvasView` | `crates/native-gui-cocoa/src/lib.rs` | Untested; lacks crop rects and linear/nearest sampling |
| **Canvas Surface (Raster)** | `CanvasSurface`, `Ui::set_canvas_surface` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` | Added in B-272 (PA-101a); whole-canvas pixel buffer, not a retained scene primitive |
| **Typed Image Prototype** | RFC §8 specifies `load_canvas_image`, `ImageSource`, `ImageSampling` | `docs/design/canvas-api-rfc.md` | Frozen RFC specification; **not yet in `src/`** |
| **Mock Image Tracking** | Single global `last_canvas_scene` | `crates/native-gui-mock/src/lib.rs` | **GAP**: No image resource table, handle validation, or release tracking |

---

## 3. Contract Vocabulary & Public API

The image resource model introduces the following public types in `src/canvas.rs` (or within `crates/native-gui-core/src/widgets.rs` during initial landing):

```rust
/// Strongly typed, unique identifier for an image resource registered with the UI manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CanvasImageId(pub u64);

/// Logical image format specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    /// 32-bit straight or premultiplied RGBA (8 bits per channel).
    Rgba8,
    /// 32-bit BGRA (common native byte order for Win32/Cairo).
    Bgra8,
}

/// In-memory or byte-encoded image source data for Canvas loading.
#[derive(Clone, Debug, PartialEq)]
pub enum ImageSource {
    /// Raw uncompressed pixel buffer with explicit dimensions and stride.
    Rgba {
        width: u32,
        height: u32,
        stride: usize,
        pixels: Vec<u8>,
    },
    /// Encoded image file bytes (PNG or JPEG).
    Encoded(Vec<u8>),
}

/// Sampling filter applied when scaling an image primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ImageSampling {
    /// Nearest-neighbor filtering; preserves sharp pixel boundaries (pixel art, retro UI).
    Nearest,
    /// Bilinear interpolation; smooth scaling for photographic and vector assets.
    #[default]
    Linear,
}

/// Physical dimensions of a decoded image resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageDimensions {
    pub width: u32,
    pub height: u32,
}

/// A client handle to a loaded Canvas image resource.
///
/// Holding this handle keeps the backing image cached in the backend.
/// When all `CanvasImage` handles and referencing `CanvasScene`s are dropped,
/// the backend releases its cached GPU texture or native bitmap surface.
#[derive(Clone, Debug)]
pub struct CanvasImage {
    id: CanvasImageId,
    dimensions: ImageDimensions,
    owner: Arc<CanvasImageToken>,
}

impl CanvasImage {
    /// Returns the unique resource identifier.
    pub fn id(&self) -> CanvasImageId {
        self.id
    }

    /// Returns the physical pixel dimensions of the image.
    pub fn dimensions(&self) -> ImageDimensions {
        self.dimensions
    }

    /// Returns the full physical bounds of the image `[0, 0, width, height]`.
    pub fn full_rect(&self) -> Rect {
        Rect::new(0.0, 0.0, self.dimensions.width as f32, self.dimensions.height as f32)
    }
}
```

### Public `Ui` Methods

```rust
impl<B: Backend> Ui<B> {
    /// Loads an image resource from encoded bytes (PNG or JPEG) or raw RGBA pixels.
    ///
    /// Validates headers, dimensions, and strides synchronously. On success,
    /// registers the image with the backend and returns a reference-counted `CanvasImage`.
    pub fn load_canvas_image(&mut self, source: ImageSource) -> GuiResult<CanvasImage>;

    /// Convenience helper to load a raw RGBA8 image buffer.
    pub fn load_canvas_image_rgba(
        &mut self,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> GuiResult<CanvasImage> {
        let stride = (width as usize) * 4;
        self.load_canvas_image(ImageSource::Rgba {
            width,
            height,
            stride,
            pixels,
        })
    }

    /// Explicitly queries whether an image handle is still registered in the backend.
    pub fn is_canvas_image_registered(&self, id: CanvasImageId) -> bool;
}
```

### `CanvasRecorder` Command Addition

```rust
impl CanvasRecorder {
    /// Draws a portion of an image resource onto the canvas.
    ///
    /// - `image`: Reference to the loaded image handle.
    /// - `source_rect`: Region of the image to draw, in physical image pixels.
    /// - `dest_rect`: Destination rectangle on the Canvas, in logical DIPs.
    /// - `sampling`: Interpolation filter (`Nearest` or `Linear`).
    /// - `opacity`: Alpha multiplier in range `0.0..=1.0`.
    pub fn draw_image(
        &mut self,
        image: &CanvasImage,
        source_rect: Rect,
        dest_rect: Rect,
        sampling: ImageSampling,
        opacity: f32,
    ) -> GuiResult<()>;

    /// Convenience helper to draw the entire image without cropping.
    pub fn draw_image_simple(
        &mut self,
        image: &CanvasImage,
        dest_rect: Rect,
    ) -> GuiResult<()> {
        let full = image.full_rect();
        self.draw_image(image, full, dest_rect, ImageSampling::Linear, 1.0)
    }
}
```

### `Backend` Trait Extensions

```rust
pub trait Backend {
    // ... existing methods ...

    /// Registers a decoded image buffer in the backend's resource cache.
    ///
    /// Returns the physical dimensions of the registered resource.
    fn register_canvas_image(
        &mut self,
        id: CanvasImageId,
        format: ImageFormat,
        width: u32,
        height: u32,
        stride: usize,
        pixels: &[u8],
    ) -> GuiResult<ImageDimensions> {
        let _ = (id, format, width, height, stride, pixels);
        Err(GuiError::UnsupportedCapability("canvas_image_resources".into()))
    }

    /// Evicts an image resource from the backend's cache, releasing native textures/bitmaps.
    fn release_canvas_image(&mut self, id: CanvasImageId) -> GuiResult<()> {
        let _ = id;
        Ok(())
    }
}
```

---

## 4. Decode Lifecycle & Backend Texture Caching

Repaint events must **never** perform disk reads or CPU image decoding. All image resources undergo a two-phase lifecycle: registration and replay.

```mermaid
sequenceDiagram
    participant App as Application Code
    participant UI as Ui Manager
    participant Dec as Image Decoder / Validator
    participant B as Backend (Win32/GTK/Cocoa/Mock)
    participant CR as CanvasRecorder

    App->>UI: load_canvas_image(ImageSource::Encoded(png_bytes))
    UI->>Dec: Decode header & rasterize to raw RGBA
    Dec-->>UI: width, height, pixels
    UI->>B: register_canvas_image(id, Rgba8, w, h, stride, pixels)
    B->>B: Upload to ID2D1Bitmap / Cairo Surface / CGImage
    B-->>UI: Success(dimensions)
    UI-->>App: CanvasImage (wraps Arc<CanvasImageToken>)

    App->>CR: draw_image(&canvas_image, src_rect, dst_rect, Linear, 1.0)
    CR-->>App: CanvasScene (references id)
    App->>UI: set_canvas_scene(canvas_id, scene)
    UI->>B: set_canvas_scene(canvas_id, scene)
    Note over B: On WM_PAINT / draw_func / drawRect:<br/>Replay references cached native bitmap by CanvasImageId
```

### Native Backend Target Mappings

1. **Windows (Win32 / Direct2D & WIC):**
   - **Decoding:** Decoded via Windows Imaging Component (WIC) or embedded lightweight decoder to 32-bit `DXGI_FORMAT_B8G8R8A8_UNORM` or `R8G8B8A8_UNORM`.
   - **Cache Entry:** Stored in a `HashMap<CanvasImageId, ComPtr<ID2D1Bitmap>>` associated with the Direct2D render target.
   - **Replay:** Calls `ID2D1RenderTarget::DrawBitmap(bitmap, &dst_d2d, opacity, interpolation_mode, &src_d2d)`.
   - **Sampling Translation:** `ImageSampling::Nearest` $\to$ `D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR`; `ImageSampling::Linear` $\to$ `D2D1_BITMAP_INTERPOLATION_MODE_LINEAR`.
2. **Linux (GTK4 / Cairo):**
   - **Decoding:** Converted to pre-multiplied 32-bit ARGB/RGBA format required by Cairo.
   - **Cache Entry:** Stored as `cairo_surface_t` created via `cairo_image_surface_create_for_data` or `GdkTexture`.
   - **Replay:** Sets up surface pattern via `cairo_pattern_create_for_surface`, applies affine matrix mapping `src_rect` to `dest_rect`, applies `cairo_pattern_set_filter` (`CAIRO_FILTER_NEAREST` or `CAIRO_FILTER_BILINEAR`), and calls `cairo_paint_with_alpha(cr, opacity)`.
3. **macOS (Cocoa / Core Graphics):**
   - **Decoding:** Backed by `CGDataProvider` creating a `CGImageRef` with standard sRGB color space.
   - **Cache Entry:** Stored as `CGImageRef` retained in the backend image registry.
   - **Replay:** Calls `CGContextDrawImage(ctx, dest_cg_rect, sub_cg_image)`. Core Graphics context sets interpolation quality to `.none` or `.high`.
4. **Headless Mock Backend:**
   - Maintains `registered_images: HashMap<CanvasImageId, MockImageRecord>` tracking dimensions, format, byte length, and active scene reference counts. Enables deterministic assertions in unit tests.

---

## 5. Coordinate Systems & Geometry Mapping

To eliminate platform divergence, coordinates are strictly defined:

```
Physical Image Pixels (Source)           Logical Canvas DIPs (Destination)
(0, 0) ---------------- (width, 0)       (0, 0) ---------------- (w_dip, 0)
  |                         |              |                         |
  |   +-----------------+   |              |   +-----------------+   |
  |   |   source_rect   |   |   ======>    |   |    dest_rect    |   |
  |   +-----------------+   |              |   +-----------------+   |
  |                         |              |                         |
(0, h) ---------------- (width, h)       (0, h_dip) ------------ (w_dip, h_dip)
```

### Source Rectangle Invariants (Physical Pixels)
- `source_rect` must have finite positive dimensions: `width > 0.0` and `height > 0.0`.
- Bounds checking: $0.0 \le \text{x} < \text{width}_{\text{img}}$ and $0.0 \le \text{y} < \text{height}_{\text{img}}$.
- If `source_rect` extends outside the physical image boundaries, the recorder/backend clamps `source_rect` to the valid image intersection. If the intersection is empty, the command is a no-op.

### Destination Rectangle Invariants (Logical DIPs)
- `dest_rect` specifies the layout position and dimensions on the Canvas in 96-DPI logical coordinates.
- If `dest_rect.width != source_rect.width` or `dest_rect.height != source_rect.height`, the image is scaled to fit `dest_rect`. Non-uniform scaling (aspect distortion) is permitted if the caller explicitly passes differing ratios.
- If negative width/height are passed in `dest_rect`, the recorder normalizes them and flips orientation, or rejects them if negative dimensions are disallowed by the global Canvas geometry rules.

---

## 6. Sampling & Rendering Quality

Scaling images across different monitor DPI scales (e.g. 100%, 125%, 150%, 200%) requires explicit interpolation rules:

| Sampling Enum | Intended Use Case | Win32 Direct2D | GTK4 Cairo | macOS Core Graphics | Mock |
|---|---|---|---|---|---|
| `ImageSampling::Nearest` | Pixel art, crisp icons, sharp data charts, retro games | `D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR` | `CAIRO_FILTER_NEAREST` | `kCGInterpolationNone` | Recorded as `Nearest` |
| `ImageSampling::Linear` | Photographs, gradients, smooth downscaling, vector renders | `D2D1_INTERPOLATION_MODE_LINEAR` | `CAIRO_FILTER_BILINEAR` | `kCGInterpolationHigh` | Recorded as `Linear` |

### Opacity and Alpha Blending
- `opacity` is an `f32` scalar clamped to $[0.0, 1.0]$. Values outside this range return an `InvalidGeometry` error at record time.
- Images with transparent alpha channels (e.g. 32-bit PNGs) blend with existing canvas content using standard premultiplied **Source-Over (`src-over`)** compositing.
- The effective pixel alpha is $\alpha_{\text{final}} = \alpha_{\text{pixel}} \cdot \text{opacity}$.

---

## 7. Multi-DPI & High-DPI Image Variants

High-density displays (e.g. 200% on 4K, 150% on laptops) require higher-resolution assets to prevent blurriness under linear scaling:

```rust
/// Represents a set of resolution variants for an image asset.
#[derive(Clone, Debug)]
pub struct CanvasImageSet {
    variants: Vec<(f32, CanvasImage)>, // (scale_factor, image)
}

impl CanvasImageSet {
    /// Creates a new image set with a baseline 1.0x image.
    pub fn new(base: CanvasImage) -> Self {
        Self { variants: vec![(1.0, base)] }
    }

    /// Adds a high-DPI resolution variant (e.g. 2.0 for @2x, 3.0 for @3x).
    pub fn with_variant(mut self, scale: f32, image: CanvasImage) -> Self {
        self.variants.push((scale, image));
        self.variants.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        self
    }

    /// Selects the best image variant for the target display scale factor.
    ///
    /// Selects the variant with the smallest scale $\ge \text{target\_scale}$,
    /// or the highest available scale variant if all are smaller.
    pub fn best_variant(&self, target_scale: f32) -> &CanvasImage {
        for (scale, img) in &self.variants {
            if *scale >= target_scale {
                return img;
            }
        }
        &self.variants.last().unwrap().1
    }
}
```

Applications drawing resolution-independent UI icons can use `CanvasImageSet` during recorder construction, selecting the active variant based on `CanvasMetrics.scale_factor`.

---

## 8. Resource Lifetime & Deterministic Release

Images are often large memory consumers (a single $2048 \times 2048$ RGBA texture consumes 16 MiB of RAM/VRAM). Leak prevention and timely eviction are strictly required.

```mermaid
flowchart TD
    Handle[CanvasImage Client Handle] -->|holds Arc| Token[CanvasImageToken]
    Scene[Active CanvasScene] -->|holds Arc| Token
    Token -->|on drop| DropAction[Notify Backend to Release CanvasImageId]
    DropAction --> NativeEvict[Backend drops ID2D1Bitmap / cairo_surface / CGImageRef]
```

### Lifecycle Rules

1. **Shared Ownership via Tokens:**
   - Every `CanvasImage` contains an internal `Arc<CanvasImageToken>`.
   - `CanvasImageToken` implements `Drop`. When its strong count reaches 0, it enqueues a `release_canvas_image(id)` command for the backend.
2. **Display List Retention:**
   - When `CanvasRecorder::draw_image` is invoked, the display list command clones the `CanvasImageToken` `Arc` into the immutable `CanvasScene`.
   - Even if the application drops its `CanvasImage` variable, the resource remains alive in the backend as long as an active `CanvasScene` references it.
3. **Deterministic Eviction on Scene Replacement:**
   - When `Ui::set_canvas_scene` replaces an old scene with a new scene that no longer references the image, the old scene drops its tokens.
   - If the application also dropped its handle, the token drops, triggering immediate eviction of the native backend texture.
4. **Canvas Teardown:**
   - When a `WidgetKind::Canvas` widget is removed via `Ui::remove`, all retained scenes are dropped, evicting any unreferenced images.

---

## 9. Mock Backend & Conformance Test Suite

### Mock Backend Inspection Surface

The headless `MockBackend` tracks image resource lifecycle deterministically:

```rust
#[derive(Clone, Debug, Default)]
pub struct MockCanvasImageState {
    pub registered_count: usize,
    pub released_count: usize,
    pub active_images: HashMap<CanvasImageId, ImageDimensions>,
    pub draw_image_calls: Vec<MockDrawImageRecord>,
}

#[derive(Clone, Debug)]
pub struct MockDrawImageRecord {
    pub image_id: CanvasImageId,
    pub source_rect: Rect,
    pub dest_rect: Rect,
    pub sampling: ImageSampling,
    pub opacity: f32,
}
```

### Conformance Scenarios & Test Suite

The implementation must pass the following test scenarios:

| Test ID | Name | Verification Method / Assertion |
|---|---|---|
| **IMG-001** | `load_invalid_dimensions` | `ImageSource::Rgba` with `width = 0` or `height = 0` returns `GuiError::InvalidGeometry`. |
| **IMG-002** | `load_stride_mismatch` | `pixels.len() != stride * height` returns `GuiError::InvalidImagePayload`. |
| **IMG-003** | `load_corrupt_encoded_bytes` | Random or truncated byte array to `ImageSource::Encoded` returns `GuiError::ImageDecodeFailed`. |
| **IMG-004** | `decode_once_invariant` | Multiple `draw_image` calls referencing the same `CanvasImage` issue zero additional backend register calls. |
| **IMG-005** | `crop_sub_rectangle` | Drawing a spritesheet sub-rect $[16, 16, 32, 32]$ records exact pixel source bounds. |
| **IMG-006** | `sampling_mode_selection` | Verifies `ImageSampling::Nearest` and `ImageSampling::Linear` map to distinct platform filter modes. |
| **IMG-007** | `opacity_clamping_and_validation` | `opacity = 0.5` passes; `opacity = -0.1` or `1.1` returns `GuiError::InvalidGeometry` at record time. |
| **IMG-008** | `resource_retention_in_scene` | Dropping the client `CanvasImage` while the scene is active preserves the backend texture. |
| **IMG-009** | `deterministic_release_on_drop` | Dropping both the client handle and replacing the scene triggers `release_canvas_image`. |
| **IMG-010** | `multi_canvas_image_sharing` | One `CanvasImage` drawn on two separate `Canvas` widgets retains a single backend texture. |
| **IMG-011** | `native_screenshot_smoke` | Render an image at 1.0x and 2.0x scale; assert non-empty, visually accurate pixels in test harness. |

---

## 10. Capability Gating, Migration Plan & Non-Goals

### Capability Identifiers

- `"canvas_image_resources"` — Base support for registering and rendering typed Canvas images.
- `"canvas_image_decode_jpeg"` — Backend support for decoding JPEG payloads (PNG is baseline).
- `"canvas_image_high_dpi"` — Backend support for automatic multi-DPI variant selection.

### Migration & Deprecation of Legacy `CanvasPrimitive::Image`

1. **Deprecation Phase:** Mark `CanvasPrimitive::Image { source: String, .. }` as deprecated with a compiler warning pointing to `Ui::load_canvas_image` and `CanvasRecorder::draw_image`.
2. **Compatibility Shim:** For legacy code, `Ui::set_canvas_scene` inspects primitives; if a legacy `Image` is present, it attempts a synchronous fallback load via `ImageSource::Encoded` if `source` is a path or resource identifier.
3. **Removal:** In the next major API revision, remove `CanvasPrimitive::Image` entirely in favor of `CanvasRecorder`.

### Explicit Non-Goals

- **No Animated GIF / WebP Playback Engine:** Canvas renders static image frames. Applications desiring animated GIFs must decode frames externally and submit updated scenes per frame.
- **No Video Stream Surface:** Video rendering requires dedicated HW overlay surfaces (such as future `VideoPlayer` or `VulkanCanvas`), not static display list textures.
- **No Image Editing / In-Place Mutation:** `CanvasImage` is immutable. Manipulating image pixels in-place belongs to application image buffers before submission.
- **No GPU Texture Handle Import in Portable Tier:** Direct import of Direct3D `ID3D11Texture2D` or OpenGL textures belongs in non-portable extension traits (DRAW-012), not the portable `CanvasImage` API.
