# Decision Contract: PG-117 Photo Gallery Viewer Zoom and Pan on Canvas

- **ID:** B-245 / PG-117
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L2 photo-gallery-zoom-pan
- **Scope:** `apps/native-gui-examples/examples/common/photo_gallery/`, `apps/native-gui-examples/examples/gui_photo_gallery.rs`, `apps/native-gui-examples/examples/mock_photo_gallery.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`

---

## 1. Context and Requirements

The native photo gallery application (`gui_photo_gallery` / `mock_photo_gallery`, per `docs/prds/prd-photo-gallery.md` GH-036…GH-049) includes a dedicated full-area photo viewer. In v1.0, the viewer toggles between `ImageFit::Contain` (fit-to-window) and `ImageFit::None` (1:1 100% natural pixel scaling).

However, high-resolution photography (24MP to 100MP+) requires interactive pan and zoom capabilities:
1. Inspecting fine detail (100% to 800% magnification).
2. Overview navigation (25% to 75% minification).
3. Fluid, sub-pixel responsive pointer drag panning.
4. Capability-gated execution: when native 2D canvas transforms (`B-118`, `B-122`, `B-125`) are supported, zoom and pan execute directly via hardware-accelerated canvas affine transformations; on restricted backends or headless runtimes without hardware canvas transforms, the viewer gracefully falls back to fit-only mode.

This contract specifies the architecture, coordinate transformation pipeline, discrete zoom scale table, boundary clamping equations, damage invalidation, and fallback negotiation for PG-117.

---

## 2. Canvas Affine Transform Pipeline

```
┌─────────────────────────────────┐
│ Image Document Space (u, v)     │  Dimensions: (W_img, H_img)
└────────────────┬────────────────┘
                 │
                 │ 1. Scale S(z, z)
                 ▼
┌─────────────────────────────────┐
│ Scaled World Space (x_w, y_w)   │  Scaled dimensions: (W_img * z, H_img * z)
└────────────────┬────────────────┘
                 │
                 │ 2. Translation T(pan_x, pan_y)
                 ▼
┌─────────────────────────────────┐
│ Viewport Screen Space (x_s, y_s)│  Canvas Viewport: (W_view, H_view)
└─────────────────────────────────┘
```

### 2.1 Coordinate Spaces

1. **Document Space $(u, v)$:** The intrinsic coordinate space of the source raster image, where $0 \le u \le W_{\text{img}}$ and $0 \le v \le H_{\text{img}}$.
2. **Scaled World Space $(x_w, y_w)$:** The intermediate space where magnification factor $z$ has been applied:
   $$\begin{pmatrix} x_w \\ y_w \end{pmatrix} = z \cdot \begin{pmatrix} u \\ v \end{pmatrix}$$
3. **Viewport Screen Space $(x_s, y_s)$:** The client pixel coordinates within the viewing `Canvas` widget, where $0 \le x_s \le W_{\text{view}}$ and $0 \le y_s \le H_{\text{view}}$.

### 2.2 Forward Transformation Matrix

The forward transformation from Document Space to Viewport Screen Space is defined by the affine matrix $M$:

$$M = \begin{pmatrix} z & 0 & \text{pan}_x \\ 0 & z & \text{pan}_y \\ 0 & 0 & 1 \end{pmatrix}$$

$$\begin{pmatrix} x_s \\ y_s \\ 1 \end{pmatrix} = M \begin{pmatrix} u \\ v \\ 1 \end{pmatrix} = \begin{pmatrix} z \cdot u + \text{pan}_x \\ z \cdot v + \text{pan}_y \\ 1 \end{pmatrix}$$

### 2.3 Inverse Transformation Matrix

Converting screen pointer interactions $(x_s, y_s)$ back to image coordinates $(u, v)$:

$$\begin{pmatrix} u \\ v \\ 1 \end{pmatrix} = M^{-1} \begin{pmatrix} x_s \\ y_s \\ 1 \end{pmatrix} = \begin{pmatrix} \frac{x_s - \text{pan}_x}{z} \\ \frac{y_s - \text{pan}_y}{z} \\ 1 \end{pmatrix}$$

---

## 3. Discrete Zoom Scale Architecture

### 3.1 Discrete Zoom Table

To prevent blurred bilinear resampling artifacts at irrational zoom levels, the viewer provides a discrete ladder of fixed zoom steps:

| Step Index | Zoom Percentage | Scale Factor $z$ | Recommended Filter Mode |
|---|---|---|---|
| 0 | 25% | 0.25 | Area / Box Averaging |
| 1 | 33.3% | 0.3333 | Bilinear |
| 2 | 50% | 0.50 | Bilinear / Box Averaging |
| 3 | 66.7% | 0.6667 | Bilinear |
| 4 | **100% (1:1)** | **1.00** | **Nearest / Direct Blit** |
| 5 | 150% | 1.50 | Bilinear |
| 6 | 200% | 2.00 | Nearest or Bilinear |
| 7 | 300% | 3.00 | Nearest or Bilinear |
| 8 | 400% | 4.00 | Nearest (Pixel Grid) |
| 9 | 600% | 6.00 | Nearest (Pixel Grid) |
| 10 | 800% | 8.00 | Nearest (Pixel Grid) |

### 3.2 Zoom Around Focal Point

When zooming via the mouse scroll wheel or pinch gesture centered at viewport location $(p_x, p_y)$:
1. The pre-zoom image coordinates under the cursor are calculated via $M_{\text{old}}^{-1}$:
   $$u_0 = \frac{p_x - \text{pan}_{x,\text{old}}}{z_{\text{old}}}, \quad v_0 = \frac{p_y - \text{pan}_{y,\text{old}}}{z_{\text{old}}}$$
2. The new scale factor $z_{\text{new}}$ is selected from the discrete table or clamped between $[0.25, 8.00]$.
3. The pan offsets are updated to maintain the invariant that $(u_0, v_0)$ remains fixed at $(p_x, p_y)$:
   $$\text{pan}_{x,\text{new}} = p_x - z_{\text{new}} \cdot u_0$$
   $$\text{pan}_{y,\text{new}} = p_y - z_{\text{new}} \cdot v_0$$

### 3.3 Zoom Actions

- **Zoom In (`Ctrl + +` / Scroll Up):** Steps up to the next scale factor in the discrete ladder.
- **Zoom Out (`Ctrl + -` / Scroll Down):** Steps down to the previous scale factor.
- **Actual Size (`Ctrl + 0` / Double Click):** Resets $z = 1.00$; centers image in viewport if smaller than viewport.
- **Zoom to Fit (`F` / `Ctrl + Shift + 0`):** Computes $z_{\text{fit}} = \min\left(\frac{W_{\text{view}}}{W_{\text{img}}}, \frac{H_{\text{view}}}{H_{\text{img}}}\right)$ and centers the image.

---

## 4. Drag-Pan Physics and Viewport Clamping

### 4.1 Pointer Drag Mechanics

When the primary pointer button is pressed down on the canvas at $(x_{\text{start}}, y_{\text{start}})$ and dragged to $(x_{\text{curr}}, y_{\text{curr}})$:
$$\Delta x = x_{\text{curr}} - x_{\text{start}}, \quad \Delta y = y_{\text{curr}} - y_{\text{start}}$$
$$\text{pan}_x = \text{pan}_{x,\text{base}} + \Delta x, \quad \text{pan}_y = \text{pan}_{y,\text{base}} + \Delta y$$

### 4.2 Boundary Clamping Equations

To prevent panning the image entirely off-screen into an empty canvas:

1. **When Scaled Dimension Exceeds Viewport ($W_{\text{scaled}} \ge W_{\text{view}}$):**
   - The user can pan across the image, but the edges of the image cannot leave the viewport edges:
     $$W_{\text{view}} - W_{\text{scaled}} \le \text{pan}_x \le 0$$
     $$H_{\text{view}} - H_{\text{scaled}} \le \text{pan}_y \le 0$$
2. **When Scaled Dimension is Smaller Than Viewport ($W_{\text{scaled}} < W_{\text{view}}$):**
   - The image is locked and centered along that axis; free panning along that axis is disabled:
     $$\text{pan}_x = \frac{W_{\text{view}} - W_{\text{scaled}}}{2}$$
     $$\text{pan}_y = \frac{H_{\text{view}} - H_{\text{scaled}}}{2}$$

```
Case 1: Large Image (Pan Clamped)          Case 2: Small Image (Centered)
┌─────────────────────────────────┐       ┌─────────────────────────────────┐
│ Viewport                        │       │ Viewport                        │
│   ┌─────────────────────────┐   │       │                                 │
│   │ Image (W_scaled > W_view)│  │       │       ┌───────────────┐         │
│   │                         │   │       │       │ Centered Image│         │
│   │                         │   │       │       │               │         │
│   │                         │   │       │       └───────────────┘         │
│   └─────────────────────────┘   │       │                                 │
└─────────────────────────────────┘       └─────────────────────────────────┘
```

---

## 5. Typed Image Resource Integration

Instead of transferring raw byte vectors on every paint pass:
1. **Retained Resource Registration:** Images are registered with the backend canvas as typed image resources via `Canvas::register_image_resource(resource_id, width, height, format, pixel_data)`.
2. **GPU Texture Upload:** Native backends upload the pixel data to a persistent GPU texture (`ID2D1Bitmap` on Win32 Direct2D, `GskTexture` on GTK4, `MTLTexture` / `CGImage` on macOS).
3. **Canvas Draw Image Call:** Painting the transformed image uses a single backend call:
   `Canvas::draw_image_transformed(resource_id, &M, filter_mode)`
4. **Dimension Caps:** If an image exceeds maximum GPU texture dimensions (typically 16384x16384), the resource loader generates a mipmapped downscaled representation before texture registration.

---

## 6. Damage Rect Invalidation and Dirty Region Tracking

### 6.1 Viewport Invalidation

During active pan dragging:
- Panning shifts the entire visible surface; therefore, the canvas invalidates its client bounding box.
- To maintain 60/120 FPS fluid interaction, presentation avoids full-window repaints by scoping damage strictly to the `Canvas` widget ID: `Ui::invalidate_widget(canvas_id)`.

### 6.2 Partial Damage on Sub-Image Updates

If a photo is partially edited or modified:
- The damage rectangle in Document Space $[u_1, v_1, u_2, v_2]$ is projected through forward matrix $M$ to compute the Screen Space damage bounding box:
  $$x_{\text{min}} = z \cdot u_1 + \text{pan}_x, \quad y_{\text{min}} = z \cdot v_1 + \text{pan}_y$$
  $$x_{\text{max}} = z \cdot u_2 + \text{pan}_x, \quad y_{\text{max}} = z \cdot v_2 + \text{pan}_y$$
- Clamped to viewport bounds $[0, 0, W_{\text{view}}, H_{\text{view}}]$.

---

## 7. Fit-Only Fallback Negotiation

Backends negotiate zoom/pan support through the `CanvasCapabilities` bitfield:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasCapabilities {
    pub affine_transforms: bool,
    pub image_resources: bool,
    pub subpixel_blit: bool,
}
```

### 7.1 Negotiation Protocol

1. When the photo viewer initializes on a `Canvas`, it queries:
   `ui.backend().canvas_capabilities(canvas_id)`
2. **Supported Path:** If `affine_transforms` and `image_resources` are `true`:
   - Zoom controls (25%–800%), pan gestures, and scroll wheel zooming are enabled.
   - Status bar displays `Zoom: 100% (Pan enabled)`.
3. **Fallback Path:** If capabilities are absent (e.g. headless Mock or minimal platform backends):
   - The viewer logs an informational capability trace.
   - Zoom buttons are disabled or hidden.
   - The display gracefully degrades to standard `ImageFit::Contain`.
   - Any programmatic call to `Ui::set_canvas_transform` returns:
     `Err(GuiError::UnsupportedCapability("canvas_affine_transforms"))`.

---

## 8. Cross-Backend Blit and Render Parity

| Feature | Win32 (`windows_win32.rs`) | GTK4 (`linux_gtk.rs`) | Cocoa (`macos_cocoa.rs`) | Mock (`mock.rs`) |
|---|---|---|---|---|
| **Transform Mechanism** | `ID2D1RenderTarget::SetTransform` / GDI `SetWorldTransform` | `cairo_transform` / `GskTransform` | `CGContextConcatCTM` in `drawRect:` | Retained transform state struct |
| **Texture Format** | `DXGI_FORMAT_B8G8R8A8_UNORM` | `GdkMemoryFormat::B8G8R8A8` | `kCGBitmapByteOrder32Little` | In-memory `Vec<u8>` RGBA8 buffer |
| **Filter Selection** | `D2D1_INTERPOLATION_MODE_LINEAR` or `NEAREST_NEIGHBOR` | `cairo_filter_t::CAIRO_FILTER_BILINEAR` | `CGInterpolationQuality::kCGInterpolationHigh` | Symbolic check |
| **Damage Invalidation** | `InvalidateRect(hwnd, &rect, FALSE)` | `gtk_widget_queue_draw` | `[view setNeedsDisplayInRect:]` | `dirty_rects.push(rect)` |

---

## 9. Memory Management and Resource Lifecycle

1. **Resource Eviction on Photo Swap:** When navigating to the next/previous photo, the existing image resource MUST be released via `Canvas::release_image_resource(resource_id)` before uploading the new image to prevent VRAM accumulation.
2. **Memory Ceiling:** A single cached viewer texture must not exceed 256 MB in uncompressed RGBA representation. Images exceeding this threshold are downsampled during loading (coordinated with PG-116).
3. **Zero Leaks on Close:** Closing the viewer pane automatically unregisters all active canvas image resources and resets transform state to identity.

---

## 10. Conformance Test Suite

The following 15 normative test scenarios define compliance with PG-117:

- **`PG117-001` (Identity Transform at 100%):** At 100% zoom with zero pan, image coordinate $(100, 100)$ maps exactly to screen coordinate $(100, 100)$.
- **`PG117-002` (Scaling Math 200%):** At 200% zoom ($z = 2.0$) with zero pan, image coordinate $(50, 40)$ maps to screen coordinate $(100, 80)$.
- **`PG117-003` (Translation Math):** At $z = 1.0$ with $\text{pan} = (20, -10)$, image coordinate $(0, 0)$ maps to $(20, -10)$.
- **`PG117-004` (Inverse Coordinate Transform):** For any valid scale $z \in [0.25, 8.00]$ and pan $(\text{pan}_x, \text{pan}_y)$, $M^{-1}(M(u, v)) == (u, v)$ within floating-point epsilon $\epsilon < 10^{-6}$.
- **`PG117-005` (Discrete Zoom Ladder Forward):** Triggering zoom in from 100% selects exactly 150%, then 200%, up to 800% max.
- **`PG117-006` (Discrete Zoom Ladder Backward):** Triggering zoom out from 100% selects exactly 66.7%, 50%, 33.3%, down to 25% min.
- **`PG117-007` (Zoom Clamping Limits):** Repeated zoom in requests at 800% remain clamped at 800%; repeated zoom out requests at 25% remain clamped at 25%.
- **`PG117-008` (Focal Point Invariance):** Zooming from 100% to 200% around cursor $(300, 200)$ preserves the underlying image pixel directly beneath $(300, 200)$.
- **`PG117-009` (Pointer Drag Pan Delta):** Dragging pointer by $(+45, -30)$ pixels updates $\text{pan}_x$ and $\text{pan}_y$ by exactly $+45$ and $-30$ before clamping.
- **`PG117-010` (Boundary Clamping Large Image):** For an image scaled larger than the viewport, $\text{pan}_x$ cannot exceed $0$ (left boundary) and cannot decrease below $W_{\text{view}} - W_{\text{scaled}}$ (right boundary).
- **`PG117-011` (Centering Small Image):** For an image scaled smaller than the viewport, pan offsets are locked to $(W_{\text{view}} - W_{\text{scaled}})/2$ and $(H_{\text{view}} - H_{\text{scaled}})/2$.
- **`PG117-012` (Reset to Actual Size):** Triggering Actual Size (`Ctrl + 0`) sets $z = 1.00$ and re-evaluates boundary clamping.
- **`PG117-013` (Reset to Fit):** Triggering Zoom to Fit computes $z_{\text{fit}} = \min(W_{\text{view}}/W_{\text{img}}, H_{\text{view}}/H_{\text{img}})$ and centers the image.
- **`PG117-014` (Capability Fallback Refusal):** Calling `set_canvas_transform` on a backend reporting `affine_transforms == false` returns `GuiError::UnsupportedCapability`.
- **`PG117-015` (Resource Lifecycle Cleanup):** Swapping the viewed photo calls `release_image_resource` on the previous resource ID and zeroes out the previous transform.
