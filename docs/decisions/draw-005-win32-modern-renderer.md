# DRAW-005 Decision: Win32 Modern Renderer Architecture

- **Backlog row:** B-123 (DRAW-005), Lane L3 (draw-design-a) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Accepted — Production Architecture Selected.** Direct2D 1.1 + DirectWrite + WIC is chosen as the production Win32 Canvas renderer. Double-buffered GDI is bounded and retired from defining the portable specification.
- **Date:** 2026-09-28
- **Sources read:** `docs/design/canvas-api-rfc.md` (B-120), `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Renderer Strategy & Open Decisions), `docs/decisions/draw-004-canvas-recorder-core.md`, `crates/native-gui-win32/src/lib.rs`, `Cargo.toml`.

---

## 1. Executive Summary and Decision

For the Win32 backend (`crates/native-gui-win32/src/lib.rs`), **Direct2D (D2D1) with DirectWrite and Windows Imaging Component (WIC)** is selected as the primary production renderer for `WidgetKind::Canvas`.

The existing double-buffered GDI implementation (introduced in B-201 as a bootstrap) is officially bounded:
1. GDI will continue to replay the deprecated legacy `CanvasPrimitive` four-primitive subset (`Rect`, `Line`, `Text`, `Image` error) during the transition window.
2. GDI **shall not** define or restrict the expanded portable Canvas API (DRAW-004 through DRAW-013).
3. The modern retained display list (`CanvasCommand`) will be rendered natively through Direct2D hardware acceleration (with WARP software fallback on headless CI and virtual machines).

---

## 2. Comparative Matrix: GDI vs. Direct2D / DirectWrite / WIC

| Criterion | Double-Buffered GDI (Bootstrap) | Direct2D + DirectWrite + WIC (Production) | Verdict |
|---|---|---|---|
| **Coordinates & Geometry** | Integer pixels only (`i32`). No native floating-point or sub-pixel positioning. Curves limited to integer arcs/chords. | Native `f32` DIPs. Cubic and quadratic Bezier curves, arbitrary path geometries (`ID2D1PathGeometry`). | **Direct2D** satisfies RFC §2 & DRAW-004. |
| **Alpha & Compositing** | Opaque RGB only. Primitives have no alpha channel. Blending requires manual bitmap extraction and slow `AlphaBlend` blits. | Per-primitive 32-bit straight and pre-multiplied alpha (`D2D1_COLOR_F`). Native Porter-Duff source-over compositing. | **Direct2D** provides true alpha parity with Cairo/Core Graphics. |
| **Antialiasing** | No geometry antialiasing (jagged edges). Text smoothing dependent on system ClearType flags. | Subpixel geometric antialiasing (`D2D1_ANTIALIAS_MODE_PER_PRIMITIVE`). Hardware multisampling. | **Direct2D** produces clean vector graphics. |
| **Stroking & Filling** | Basic pens (`PS_SOLID`, `PS_DASH`). Limited line joins, no arbitrary dash offsets, no subpixel width. Fill rules restricted. | Full `D2D1_STROKE_STYLE_PROPERTIES`: custom dash arrays/offsets, round/square/butt caps, miter limits, even-odd/non-zero fills. | **Direct2D** matches `StrokeStyle` 1:1. |
| **Gradients** | `GradientFill` only supports linear 2-point 16-bit mesh gradients. Radial gradients require software raster loops. | `ID2D1LinearGradientBrush` and `ID2D1RadialGradientBrush` with multi-stop arrays, clamp/wrap/mirror extend modes. | **Direct2D** handles modern gradients in hardware. |
| **Clipping** | 1-bit integer `HRGN` masks. Complex path clips produce severe aliasing and pixelated borders. | Antialiased axis-aligned clips (`PushAxisAlignedClip`) and arbitrary geometry masks (`PushLayer`). | **Direct2D** provides clean, smooth clipping. |
| **Text & Typography** | `HFONT` and `DrawTextW`. Lacks modern OpenType layout, complex script shaping, bidirectional text, and color emoji. | **DirectWrite**: `IDWriteTextLayout`, full OpenType feature tags, Unicode bidirectional shaping, font fallback, color emoji (`COLR`/`CPAL`). | **Direct2D/DWrite** matches Pango and Core Text. |
| **Image Decoding & Textures** | GDI does not decode PNG/JPEG. Requires third-party code or GDI+ conversion. | **WIC** (`IWICImagingFactory`): native OS decode for PNG, JPEG, WebP, TIFF into `ID2D1Bitmap` with GPU texture caching. | **WIC** satisfies DRAW-007. |
| **Per-Monitor High-DPI** | Relies on GDI scaling or manual font recreation on `WM_DPICHANGED`. Bitmaps blur under non-integer DPI (e.g. 125%, 150%). | Native `SetDpi()`. Coordinates remain logical DIPs; D2D automatically scales vectors and resamples bitmaps crisply. | **Direct2D** handles dynamic monitor DPI transitions. |
| **Device Loss Recovery** | Not applicable (CPU GDI), but subject to GDI handle exhaustion (10,000 handles/process, B-511). | GPU context loss (`D2DERR_RECREATE_TARGET`). Requires clean separation of device-independent vs device-dependent resources. | **Direct2D** requires explicit recovery lifecycle (designed in §4). |
| **Footprint & Dependencies** | Built into `user32.dll` / `gdi32.dll`. | System DLLs (`d2d1.dll`, `dwrite.dll`, `windowscodecs.dll`). Standard on Windows 7 SP1 through Windows 11. Zero third-party C dependencies. | **Direct2D** meets native-gui zero-extra-C-runtime policy. |
| **CI & Headless Execution** | Runs headless out of the box. | Native support for WARP (DirectX software rasterizer), executing cleanly on GitHub Actions runners without a physical GPU. | **Direct2D** passes CI requirements. |

---

## 3. Why GDI Cannot Define the Production Specification

While double-buffered GDI provided a fast, dependency-light bootstrap to verify `WidgetKind::Canvas` event plumbing, retaining it as the modern drawing core would force unacceptable compromises on the shared API:
1. **Lack of sub-pixel positioning:** Forcing all coordinates to integer values causes visible jerkiness and layout shifting during smooth pan, zoom, or animations.
2. **Missing alpha channel:** Without native primitive alpha, layered vector drawings, translucent highlights, and soft drop shadows are impossible without manual software pixel manipulation.
3. **Typography limitations:** GDI cannot handle modern internationalized typography (complex Indian, Arabic, or Southeast Asian scripts) or multi-color emoji, creating an immediate parity deficit with GTK4 (Pango) and Cocoa (Core Text).

Therefore, GDI limitations are confined strictly to legacy compatibility and will not constrain the portable specification.

---

## 4. Architecture of the Direct2D Win32 Renderer

### 4.1 Resource Separation Model

To handle OS device-loss events (`D2DERR_RECREATE_TARGET`) gracefully and prevent memory leaks, resources are partitioned into two strictly separated tiers:

```mermaid
flowchart TD
    subgraph DeviceIndependent [Device-Independent Resources (Process Lifetime)]
        Factory[ID2D1Factory1]
        DWriteFactory[IDWriteFactory]
        WICFactory[IWICImagingFactory]
        PathGeom[ID2D1PathGeometry]
        TextFormat[IDWriteTextFormat]
    end

    subgraph DeviceDependent [Device-Dependent Resources (GPU Context Lifetime)]
        HwndTarget[ID2D1HwndRenderTarget]
        SolidBrush[ID2D1SolidColorBrush]
        GradBrush[ID2D1LinearGradientBrush]
        Bitmaps[ID2D1Bitmap]
    end

    Factory -->|Creates| HwndTarget
    Factory -->|Creates| PathGeom
    DWriteFactory -->|Creates| TextFormat
    HwndTarget -->|Creates| SolidBrush
    HwndTarget -->|Creates| GradBrush
    HwndTarget -->|Creates| Bitmaps
```

1. **Device-Independent Resources:**
   - Owned at backend or window scope.
   - Survive GPU resets and device removal.
   - Includes: `ID2D1Factory1`, `IDWriteFactory`, `IWICImagingFactory`, path geometries, stroke styles, and text formats.
2. **Device-Dependent Resources:**
   - Tied to a specific Direct3D/Direct2D render target.
   - Must be released immediately when the device is lost (`D2DERR_RECREATE_TARGET`).
   - Includes: `ID2D1HwndRenderTarget`, `ID2D1SolidColorBrush`, `ID2D1LinearGradientBrush`, and `ID2D1Bitmap`.

### 4.2 Replay Loop and Paint Handling

In `crates/native-gui-win32/src/lib.rs`, when a `WM_PAINT` message arrives for a canvas `HWND`:

```rust
// Conceptual implementation structure for Win32 modern Canvas painter
fn paint_canvas_d2d(
    hwnd: HWND,
    canvas_state: &mut Win32CanvasState,
    scene: &CanvasScene,
) -> Result<(), HRESULT> {
    // 1. Ensure render target exists
    canvas_state.ensure_render_target(hwnd)?;

    let target = canvas_state.render_target.as_ref().unwrap();

    target.BeginDraw();

    // 2. Clear background or set identity transform
    target.SetTransform(&Matrix3x2F::identity());

    // 3. Replay canonical display-list commands
    for command in scene.commands() {
        match command {
            CanvasCommand::Clear(color) => {
                target.Clear(Some(&color.to_d2d_color()));
            }
            CanvasCommand::FillRect { rect, paint } => {
                let brush = canvas_state.resolve_brush(target, paint)?;
                target.FillRectangle(&rect.to_d2d_rect(), brush);
            }
            CanvasCommand::StrokePath { path, paint, stroke } => {
                let geom = canvas_state.create_path_geometry(path)?;
                let stroke_style = canvas_state.resolve_stroke_style(stroke)?;
                let brush = canvas_state.resolve_brush(target, paint)?;
                target.DrawGeometry(&geom, brush, stroke.width, Some(&stroke_style));
            }
            CanvasCommand::PushTransform(affine) => {
                target.SetTransform(&affine.to_d2d_matrix());
            }
            CanvasCommand::PopTransform => {
                target.SetTransform(&Matrix3x2F::identity());
            }
            // ... additional commands ...
            _ => {}
        }
    }

    // 4. End draw and handle device loss
    let hr = target.EndDraw(None, None);
    if hr == D2DERR_RECREATE_TARGET {
        // Discard all device-dependent resources
        canvas_state.discard_device_resources();
        // Force an immediate invalidation so the next paint recreates resources
        unsafe { InvalidateRect(hwnd, None, FALSE) };
    }

    Ok(())
}
```

### 4.3 Handling Device Loss and Resource Recreation

Device loss can occur when:
- The GPU driver crashes or restarts.
- The system switches between integrated and discrete GPUs (e.g., laptop docking).
- Remote Desktop (RDP) sessions connect or disconnect.
- The display monitor changes resolution or HDR mode.

**Recovery Protocol:**
1. Detect `hr == D2DERR_RECREATE_TARGET` on `EndDraw()` or brush creation.
2. Invalidate `render_target`, solid brushes, gradient brushes, and cached image bitmaps.
3. Keep `CanvasScene` display lists, path geometry descriptions, and image raw source buffers intact in CPU memory.
4. Issue `InvalidateRect(hwnd, NULL, FALSE)` to trigger a fresh `WM_PAINT`.
5. On the subsequent paint, `ensure_render_target()` allocates a new `ID2D1HwndRenderTarget`, lazily recreates brushes and textures from the retained display list, and renders without application intervention.

### 4.4 Per-Monitor DPI Scaling Integration

Direct2D has first-class DPI awareness:
- On creation and upon receiving `WM_DPICHANGED`, the backend calls `GetDpiForWindow(hwnd)` (or retrieves DPI from `GetMonitorInfoW`).
- The backend configures the render target via:
  ```rust
  let dpi = GetDpiForWindow(hwnd) as f32;
  render_target.SetDpi(dpi, dpi);
  ```
- Because Direct2D automatically maps DIP coordinates $(x, y)$ to physical device pixels based on this setting, all scene geometry submitted in 96-DPI DIPs is rendered with crisp subpixel fidelity without manual scaling math in the command loop.

---

## 5. Dependency and Cargo Feature Configuration

Direct2D, DirectWrite, and WIC APIs are included in the official `windows` crate already used by `native-gui`.

In `Cargo.toml`, under `[target.'cfg(target_os = "windows")'.dependencies.windows]`, the following features are enabled for the modern canvas renderer:

```toml
[target.'cfg(target_os = "windows")'.dependencies.windows]
version = "0.62"
features = [
    # Existing features...
    "Win32_Graphics_Direct2D",
    "Win32_Graphics_Direct2D_Common",
    "Win32_Graphics_DirectWrite",
    "Win32_Graphics_Imaging",
    "Win32_Graphics_Dxgi_Common",
]
```

These headers compile directly to Windows system DLLs (`d2d1.dll`, `dwrite.dll`, `windowscodecs.dll`), adding **0 KB** of third-party native binaries or C toolchain requirements.

---

## 6. Testing, CI Observability, and Fallback Strategy

1. **Local Windows Development & Production:** Uses Direct2D hardware acceleration via Direct3D 11 feature levels.
2. **Headless CI & Virtual Machines:**
   - In GitHub Actions Windows runners, hardware GPUs are not present.
   - Direct2D automatically initializes using **WARP (Windows Advanced Rasterization Platform)** (`D2D1_RENDER_TARGET_TYPE_DEFAULT` or `D2D1_RENDER_TARGET_USAGE_FORCE_SOFTWARE`).
   - WARP provides high-performance, deterministic software rendering with full feature parity (alpha, paths, antialiasing, text, gradients).
   - This ensures CI screenshot tests (MATRIX-001) run warning-free and output clean PNG visual baselines.
3. **Crash Containment:**
   - All COM calls are checked for `HRESULT`.
   - Panics across Win32 FFI callbacks (`window_proc`) are strictly caught and contained. Any failure during rendering emits `UiEvent::CanvasRenderFailed { widget_id, message }` instead of terminating the process.

---

## 7. Migration Plan from GDI Bootstrap

- **Phase 1 (DRAW-005 / DRAW-006):** Land Direct2D renderer implementation in `crates/native-gui-win32/src/lib.rs` behind an internal canvas renderer abstraction.
- **Phase 2:** Route modern `set_canvas_scene(CanvasScene)` exclusively through Direct2D.
- **Phase 3:** Map legacy `CanvasPrimitive` through a translation shim into Direct2D commands.
- **Phase 4:** Remove legacy GDI `paint_canvas_scene` implementation after all examples and tests adopt `CanvasScene`.
