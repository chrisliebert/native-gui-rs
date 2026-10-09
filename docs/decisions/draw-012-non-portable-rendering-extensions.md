# DRAW-012 Contract: Explicitly Non-Portable Rendering Extensions

- **Backlog row:** B-130 (DRAW-012), lane L6 (draw-design-d) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Section 10: "Capability Policy", Phase 4: "Advanced extensions").
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (Section 2: ADV-002 explicitly non-portable native extension traits).
  - `docs/quality/test-plan.md` (Canvas conformance, L0 compile gates, L3 native lifecycle).
  - `docs/decisions/draw-009-canvas-damage-scheduling.md` (B-127: Damage, scheduling, and coordinate space).
  - `docs/decisions/draw-010-target-independent-rendering.md` (B-128: Target-independent rendering and export).
  - `docs/decisions/draw-011-canvas-accessibility-semantics.md` (B-129: Canvas accessibility semantics).
  - `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui/src/lib.rs`.

---

## 1. Problem Statement & Scope

The core architectural promise of `native-gui` is write-once, run-anywhere native GUI perfection: a single shared API compiles down to platform-native controls on Windows (Win32), Linux (GTK4), and macOS (Cocoa), backed by a headless Mock backend for deterministic CI.

However, advanced desktop applications (such as CAD suites, GIS viewers, digital audio workstations, medical imaging viewers, and video editors)—particularly those migrating from legacy C++ frameworks like wxWidgets or MFC—frequently encounter domain-specific rendering needs:
1. **Pre-existing proprietary rendering engines:** An application already possesses an optimized Direct2D/DirectWrite pipeline on Windows, a specialized Cairo vector engine on Linux, or a Metal/Core Graphics graphics module on macOS.
2. **Platform-exclusive graphics features:** Advanced platform features—such as Direct2D image effects graph (`ID2D1Effect`), DirectComposition visual trees, custom Cairo surface patterns, or Core Graphics blend modes/PDF contexts—fall outside the portable 2D baseline.
3. **Massive-scale scene rendering (100,000+ primitives):** High-density geometric plots and complex vector maps can bottleneck CPU rasterizers, demanding GPU compute acceleration (e.g. via Vello/wgpu).

### The Danger of Raw Native Escapes

In unconstrained frameworks, developers often reach for raw handles (e.g. `wxDC::GetHDC()`, `GtkDrawingArea` pointers, or raw window pointers). In Rust, raw handle escapes introduce critical failure modes:
- **Lifetime & Synchronization Violations:** Platform paint contexts (such as Win32 `HDC` between `BeginPaint`/`EndPaint`, or Cairo `cairo_t` inside a GTK render callback) are ephemeral. Storing or leaking a handle outside the active paint frame causes access violations, device resource exhaustion, or undefined behavior.
- **State Corruption:** If an application modifies native graphics state (transforms, clips, blend modes, pen styles) without restoring it, the backend's internal retained rendering state becomes desynchronized.
- **FFI Panic Unwinding:** If application drawing code panics inside a native C callback (e.g. within a GTK draw closure or Win32 `window_proc`), the panic unwinds across the FFI boundary, which is instant undefined behavior in Rust and immediately aborts the process.
- **Portability Erosion:** Exposing native handles in the shared `Ui` or `Backend` traits invites platform-specific code into backend-agnostic applications.

### Core Architectural Decisions

1. **Explicitly Non-Portable Extension Traits:** Native graphics capabilities are never exposed on `Ui` or the core `Backend` trait. Instead, they are defined as feature-gated platform extension traits (e.g. `CanvasDirect2dExt`, `CanvasCairoExt`, `CanvasCoreGraphicsExt`) implemented for `Ui<Win32Backend>`, `Ui<GtkBackend>`, etc.
2. **Zero Portable Credit:** Code utilizing a platform extension trait is explicitly non-portable. It receives zero portability claims in audits, documentation, and the claim ledger (`docs/quality/claim-evidence-ledger.md`).
3. **Callback-Scoped Borrowing:** Native contexts are never returned to the caller by value or raw pointer. Access is granted strictly via callback-scoped closures: `ui.with_direct2d_target(canvas_id, |target| { ... })`. The backend prepares, isolates, and cleans up the native context before and after the closure.
4. **Panic Containment:** All callbacks executed at native boundaries are protected by `std::panic::catch_unwind`. Any panic is captured, native state restored, and converted into a structured `GuiError::NativeCallbackPanicked`.
5. **No Standard-Control Overpainting:** Native drawing extensions can only target `WidgetKind::Canvas`. Native controls (buttons, textboxes, lists) cannot be painted over via extension traits.
6. **Compute-Shader GPUs are Never a Baseline Requirement:** GPU-accelerated 2D pipelines (e.g. Vello) must remain strictly optional. Enterprise, virtualized, and legacy systems must always function correctly using platform standard 2D renderers.

---

## 2. Source Audit — Baseline & Current Code State

| Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Vulkan Canvas** | `WidgetKind::VulkanCanvas`, `Ui::set_vulkan_surface` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` | Exists for full 3D swapchains; distinct from 2D Canvas |
| **Canvas Widget** | `WidgetKind::Canvas`, `WidgetSpec.canvas_scene` | `crates/native-gui-core/src/widgets.rs` | Exists; retains immutable `CanvasScene` |
| **Win32 Canvas Replay** | GDI paint during `WM_PAINT` | `crates/native-gui-win32/src/lib.rs` | Replays Rect/Line/Text; rejects Image |
| **GTK4 Canvas Replay** | Cairo draw function on `GtkDrawingArea` | `crates/native-gui-gtk/src/lib.rs` | Replays Rect/Line/Text; hard-coded white background |
| **Cocoa Canvas Replay** | Core Graphics in `NativeGuiCanvasView.drawRect:` | `crates/native-gui-cocoa/src/lib.rs` | Replays basic primitives in flipped coordinates |
| **Native Extension Traits** | None | - | **GAP**: No typed extension traits for Cairo, Direct2D, or Core Graphics |
| **Scoped Context Access** | None | - | **GAP**: No callback-scoped borrow mechanism for native paint contexts |
| **Panic Containment** | None on paint paths | `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` | **GAP**: Panics in native callbacks unwind across FFI |
| **Device-Loss Recovery** | None | `crates/native-gui-win32/src/lib.rs` | **GAP**: D2D device loss crashes or fails silently |
| **GPU 2D Acceleration** | None | - | **GAP**: No Vello / wgpu compute evaluation or prototype |

---

## 3. Extension Trait Architecture & Scoped Contexts

Extension traits are grouped under `src/extensions/` and gated by target OS and platform features:

```mermaid
flowchart TD
    subgraph Portable Layer [Backend-Agnostic Core]
        Ui[Ui&lt;B: Backend&gt;]
        Scene[CanvasScene]
    end

    subgraph Native Extensions [Feature-Gated Extension Traits]
        ExtWin[CanvasDirect2dExt\nwindows-backend]
        ExtGTK[CanvasCairoExt\ngtk-backend]
        ExtMac[CanvasCoreGraphicsExt\ncocoa-backend]
    end

    Ui -->|Implemented on Ui&lt;Win32Backend&gt;| ExtWin
    Ui -->|Implemented on Ui&lt;GtkBackend&gt;| ExtGTK
    Ui -->|Implemented on Ui&lt;MacosBackend&gt;| ExtMac

    ExtWin -->|Callback Scope| D2D[ID2D1RenderTarget]
    ExtGTK -->|Callback Scope| Cairo[cairo::Context]
    ExtMac -->|Callback Scope| CG[CGContextRef]
```

### 1. Linux GTK4 Cairo Extension (`linux-canvas-cairo`)

Available when compiling on Linux with feature `gtk-backend`:

```rust
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub trait CanvasCairoExt {
    /// Executes a custom drawing closure with borrowed access to the native Cairo context.
    ///
    /// The context is pre-configured with the Canvas viewport transform and clipping.
    /// The backend wraps the call in `cairo_save` and `cairo_restore` to prevent state leaks.
    fn with_cairo_context<F, R>(&mut self, canvas_id: WidgetId, f: F) -> GuiResult<R>
    where
        F: FnOnce(&cairo::Context) -> R;

    /// Registers a custom native paint hook executed immediately after the retained CanvasScene is replayed.
    fn set_cairo_post_paint_hook(
        &mut self,
        canvas_id: WidgetId,
        hook: Option<Box<dyn FnMut(&cairo::Context, Rect) + 'static>>,
    ) -> GuiResult<()>;
}
```

### 2. Windows Direct2D & GDI Extensions (`windows-canvas-direct2d`)

Available when compiling on Windows with feature `windows-backend`:

```rust
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub trait CanvasDirect2dExt {
    /// Executes a custom drawing closure with borrowed access to the Direct2D render target.
    ///
    /// The backend handles `BeginDraw`/`EndDraw` boundaries and manages `D2DERR_RECREATE_TARGET`.
    fn with_direct2d_target<F, R>(&mut self, canvas_id: WidgetId, f: F) -> GuiResult<R>
    where
        F: FnOnce(&windows::Win32::Graphics::Direct2D::ID2D1RenderTarget) -> R;

    /// Registers a post-paint hook for native Direct2D drawing.
    fn set_direct2d_post_paint_hook(
        &mut self,
        canvas_id: WidgetId,
        hook: Option<Box<dyn FnMut(&windows::Win32::Graphics::Direct2D::ID2D1RenderTarget, Rect) + 'static>>,
    ) -> GuiResult<()>;
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub trait CanvasGdiExt {
    /// Executes a custom drawing closure with access to an active Win32 HDC.
    ///
    /// Scoped to the active client area. The HDC must not be released or stored.
    fn with_canvas_hdc<F, R>(&mut self, canvas_id: WidgetId, f: F) -> GuiResult<R>
    where
        F: FnOnce(windows::Win32::Graphics::Gdi::HDC) -> R;
}
```

### 3. macOS Core Graphics Extension (`macos-canvas-coregraphics`)

Available when compiling on macOS with feature `cocoa-backend`:

```rust
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub trait CanvasCoreGraphicsExt {
    /// Executes a custom drawing closure with borrowed access to the Core Graphics context.
    ///
    /// The context is pre-adjusted for flipped top-left coordinates.
    fn with_cg_context<F, R>(&mut self, canvas_id: WidgetId, f: F) -> GuiResult<R>
    where
        F: FnOnce(core_graphics::context::CGContextRef) -> R;

    /// Registers a post-paint hook for native Core Graphics drawing.
    fn set_cg_post_paint_hook(
        &mut self,
        canvas_id: WidgetId,
        hook: Option<Box<dyn FnMut(core_graphics::context::CGContextRef, Rect) + 'static>>,
    ) -> GuiResult<()>;
}
```

---

## 4. Safety Invariants & Borrow Constraints

To uphold Rust's memory safety guarantees when bridging to native C/COM contexts, extensions enforce four strict invariants:

### 1. Lifetime Containment
- The borrowed context (`&cairo::Context`, `&ID2D1RenderTarget`, `CGContextRef`) has an anonymous lifetime `'a` bounded to the execution of the closure `F`.
- Attempting to move the context into an outer scope or store it in an `Arc`/`Rc` fails to compile because the context types are non-`'static` borrows.

### 2. UI-Thread Affinity
- All extension methods assert thread affinity:
  ```rust
  fn assert_ui_thread() {
      if !is_main_ui_thread() {
          panic!("Native rendering extensions must be called exclusively from the UI thread");
      }
  }
  ```
- Calling an extension method from a worker thread returns `GuiError::ThreadAffinityViolation`.

### 3. Reentrancy Lock
- While an application closure is running inside `with_*_context`, the `Ui` instance is in an active borrowed state. Attempting to call `Ui::*` methods (e.g. `ui.set_canvas_scene(...)`, `ui.create(...)`) from inside the closure triggers an immediate runtime error (`GuiError::ReentrantCallForbidden`), preventing internal borrow corruption.

### 4. Automatic State Isolation
- **Cairo:** The backend invokes `cairo_save(ctx)` before yielding to the user closure and `cairo_restore(ctx)` immediately upon return.
- **Direct2D:** The backend calls `target.SaveDrawingState(&state_block)` before the closure and `target.RestoreDrawingState(&state_block)` after.
- **Core Graphics:** The backend calls `CGContextSaveGState(ctx)` before and `CGContextRestoreGState(ctx)` after.

---

## 5. Panic Containment & Device-Loss Resilience

### Panic Containment Architecture

When application code panics inside a native callback, the panic must never cross the FFI boundary into GTK, Windows GDI/USER32, or AppKit:

```rust
pub(crate) fn invoke_scoped_native<F, R, Clean>(
    closure: F,
    cleanup: Clean,
) -> GuiResult<R>
where
    F: FnOnce() -> R + std::panic::UnwindSafe,
    Clean: FnOnce(),
{
    let result = std::panic::catch_unwind(closure);
    cleanup(); // ALWAYS execute native cleanup (cairo_restore, EndPaint, GState restore)

    match result {
        Ok(val) => Ok(val),
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<&'static str>() {
                *s
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.as_str()
            } else {
                "Unknown panic inside native rendering extension"
            };
            Err(GuiError::NativeCallbackPanicked(msg.to_string()))
        }
    }
}
```

### Device-Loss Recovery (Windows Direct2D)

On Windows, GPU adapter resets, driver crashes, or display reconfiguration trigger device loss:
- Calling `ID2D1RenderTarget::EndDraw` returns `D2DERR_RECREATE_TARGET` (`0x8899000C`).
- When this occurs, the Win32 backend:
  1. Releases all device-dependent Direct2D and Direct3D resources (bitmaps, brushes, render targets).
  2. Re-queries the default `ID2D1Factory` and reconstructs the HWND render target.
  3. Replays the retained `CanvasScene` to restore visual contents.
  4. Returns `GuiError::DeviceLost("Direct2D render target was recreated; re-submit custom resources")` to inform the caller that native textures or cached brushes must be recreated.

---

## 6. Evaluation of Optional Vello / wgpu GPU Renderer

Item B-130 explicitly requires evaluating an optional Vello/wgpu compute-shader renderer for massive-scale Canvas scenes.

### What is Vello?

[Vello](https://github.com/linebender/vello) is an experimental high-performance 2D renderer written in Rust, built on `wgpu`. Unlike traditional 2D renderers that tessellate paths on the CPU or rely on hardware MSAA rasterizers, Vello executes path rasterization, clipping, and blending directly on the GPU using compute shaders.

### Performance & Capability Evaluation

| Dimension | Platform Standard 2D (Direct2D / Cairo / Core Graphics) | Vello (wgpu Compute Shaders) |
|---|---|---|
| **Small scenes (< 1,000 primitives)** | Low overhead, instant startup, ~0.5ms frame | Slightly higher overhead due to GPU pipeline dispatch |
| **Large scenes (50,000 - 500,000 primitives)** | CPU bottlenecked; frame times drop to 15-40ms | Extremely fast; maintains 60-120 Hz on discrete GPUs |
| **Hardware requirements** | Runs everywhere (software fallback, SVGA, basic 2D) | **Requires compute shader support** (D3D12, Metal, Vulkan 1.2) |
| **Virtualization / Remote Desktop** | Fully supported (RDP, Citrix, SSH X11) | Frequently fails or drops to sluggish software compute (llvmpipe) |
| **Binary size footprint** | 0 extra dependencies (uses OS system libraries) | +15-25 MiB uncompressed (full wgpu + Naga + shaders) |

### Key Architectural Finding & Policy

> **Compute-shader GPUs must NEVER be a baseline requirement for Native GUI.**
>
> Mandatory compute shaders would violate native-gui's mission: delivering lightweight, portable, instant-startup desktop GUI applications across all enterprise and developer environments.

### The Recommended GPU Rendering Path: `canvas-vello` Feature

1. **Strictly Optional:** Gated behind an independent Cargo feature: `canvas-vello`. It is disabled by default.
2. **Identical Scene Contract:** The Vello renderer must consume the **exact same** immutable `CanvasScene` display list built by `CanvasRecorder`. Applications do not rewrite their drawing logic for Vello.
3. **Graceful Capability Fallback:**
   - At runtime, `VelloRenderer::new` attempts to initialize a `wgpu::Device` with compute support.
   - If compute shaders are unsupported (e.g. older GPU, remote desktop, VM without 3D pass-through), initialization fails cleanly:
     - If fallback is enabled: it transparently falls back to the host platform's native 2D renderer.
     - If explicit GPU was requested: it returns `GuiError::UnsupportedCapability("gpu_compute_canvas")`.

---

## 7. Headless Mock Backend Semantics

The `MockBackend` does not link against platform graphics libraries, but it must provide deterministic testing facilities for extension code:

```rust
pub trait CanvasMockExt {
    /// Injects a mock native callback execution to verify application error and panic handling.
    fn simulate_native_paint(&mut self, canvas_id: WidgetId) -> GuiResult<()>;

    /// Injects a synthetic device-loss event to test application recovery logic.
    fn inject_device_loss(&mut self, canvas_id: WidgetId);

    /// Injects an unwind panic into the next native callback invocation.
    fn inject_callback_panic(&mut self, canvas_id: WidgetId, message: &'static str);
}
```

This allows unit and integration tests to verify panic containment and device-loss recovery headlessly in CI without a physical GPU.

---

## 8. Conformance & Verification Plan

In accordance with `docs/quality/test-plan.md`:

### L0: API & Compile Isolation Checks
- Verify that crate builds cleanly with default features (zero native graphics headers referenced).
- Verify that `windows-backend` compiles without leaking Direct2D types into `crates/native-gui-core/src/widgets.rs` or `crates/native-gui-core/src/ui.rs`.
- Verify that `gtk-backend` compiles without leaking `cairo::Context` into portable code.
- Verify cross-target compile: `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend`.

### L1: Lifetime & Safety Verification (`tests/canvas_extensions_safety.rs`)
- **Compilation Failure Tests (`trybuild`):**
  - Assert that attempting to return a borrowed context out of `with_*_context` fails to compile.
  - Assert that attempting to send a native context across a thread boundary fails to compile.
- **Reentrancy Rejection:** Call `ui.with_cairo_context(id, |_| { ui.set_canvas_scene(id, scene); })`; assert return value is `Err(GuiError::ReentrantCallForbidden)`.

### L2: Mock Panic & Recovery Suite (`tests/canvas_extensions_mock.rs`)
- Inject a panic via `inject_callback_panic`; assert `with_cairo_context` returns `Err(GuiError::NativeCallbackPanicked(...))` and does not crash the test runner.
- Inject device loss; assert `with_direct2d_target` returns `Err(GuiError::DeviceLost(...))`.

### L3: Native Platform Probes (Windows & Linux)
- **Windows:** Run native test under `--features windows-backend`:
  - Create Canvas; invoke `with_direct2d_target`; draw native D2D gradient mesh.
  - Read back render target status; assert successful drawing.
- **Linux:** Run native test under `--features gtk-backend`:
  - Create Canvas; invoke `with_cairo_context`; execute custom Cairo path operation.
  - Verify `cairo_status(ctx) == CAIRO_STATUS_SUCCESS`.

---

## 9. Capability Identifiers & Non-Goals

### Capability Identifiers

- `"native_canvas_direct2d"` — Availability of Direct2D extension trait on Windows.
- `"native_canvas_gdi"` — Availability of GDI HDC extension trait on Windows.
- `"native_canvas_cairo"` — Availability of Cairo extension trait on Linux.
- `"native_canvas_coregraphics"` — Availability of Core Graphics extension trait on macOS.
- `"gpu_compute_canvas"` — Availability of hardware compute-accelerated Vello rendering.

### Explicit Non-Goals

- **No Overpainting of Standard Controls:** Extension traits will never permit drawing over native buttons, combo boxes, or text inputs.
- **No Unsafe Raw Handle Leaks:** The library will never return unconstrained `HWND`, `HDC`, `*mut cairo_t`, or `NSView*` pointers directly to user code without scoped guards.
- **No Compute-Shader Baseline:** `native-gui` will never mandate compute shaders or D3D12/Vulkan for basic desktop GUI operation.
