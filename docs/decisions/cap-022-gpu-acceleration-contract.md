# CAP-022 contract: embedded GPU surface and native composition

- **Backlog row:** B-175 (CAP-022), lane L14 (cap-contracts-c) of the 2026-09-28 wave-16 concurrent dispatch.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document
  is the acceptance contract an implementation row must satisfy. No API named in section 3 exists
  in `src/` yet unless section 2 explicitly records it as shipped.
- **Sources read:** `crates/native-gui-core/src/widgets.rs` (`WidgetKind::VulkanCanvas`, `WidgetKind::Canvas`, `WidgetSpec`),
  `apps/native-gui-examples/examples/gui_vulkan_paint.rs` (`vulkan_cube` mod, Win32 mouse/frame loop), `crates/native-gui-win32/src/lib.rs`
  (child HWND creation, message loop), `crates/native-gui-gtk/src/lib.rs` (Paned/Box child handling),
  `crates/native-gui-cocoa/src/lib.rs` (`UnsupportedWidget("vulkan_canvas")`), `crates/native-gui-mock/src/lib.rs`,
  `docs/decisions/cap-022-typed-image-codec-coverage-contract.md`, `docs/decisions/cap-012-rich-text-scope.md`,
  `docs/backlog.md` (B-001, B-008, B-175, B-180, B-191).

## 1. Problem statement

High-performance graphical applications—such as 3D computer-aided design (CAD), game editors, scientific
visualization tools, video compositors, and custom shader visualizers—require embedding hardware-accelerated
3D graphics pipelines directly alongside standard native desktop controls (toolbars, sidebars, property
inspectors, and menus).

Today in `native-gui`:
1. **Ad-hoc and fragmented GPU integration.** The repository contains a single `WidgetKind::VulkanCanvas`
   primitive and an example `apps/native-gui-examples/examples/gui_vulkan_paint.rs`. While functional on Windows, on macOS Cocoa it
   is completely rejected with `GuiError::UnsupportedWidget("vulkan_canvas")` (B-191). On Linux GTK4,
   embedding a raw foreign window without Wayland/X11 subsurface negotiation leads to event routing issues
   and compositor tearing.
2. **Missing standard interoperability substrate (`raw-window-handle`).** There is no typed, stable contract
   for extracting OS native handles (`HWND`, `NSView`/`CAMetalLayer`, Wayland `wl_surface`, X11 `Window`)
   to pass into modern Rust graphics ecosystems such as `wgpu`, `ash`, `vulkano`, `metal-rs`, or `d3d12-rs`.
3. **Undefined composition and swapchain synchronization.** Native layout changes (via Taffy flexbox
   computations or user window resizing) must synchronize with GPU swapchain recreation. Without explicit
   resize notifications and native clipping rules (`WS_CLIPCHILDREN`/`WS_CLIPSIBLINGS` on Windows,
   `wantsLayer` on macOS), rendering artifacts, flicker, and black frames occur.
4. **Lack of headless testability.** Existing GPU examples cannot run headless in continuous integration
   without real GPU hardware and graphics drivers.

This contract formalizes an **Embedded GPU Surface and Native Composition** contract (`GpuSurface`),
providing cross-platform native handle extraction, synchronized swapchain lifecycle events, and headless
Mock determinism.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Existing GPU widget | `WidgetKind::VulkanCanvas` | `crates/native-gui-core/src/widgets.rs` |
| Native handle extraction | Manual `hwnd` extraction via unsafe Win32 calls inside `apps/native-gui-examples/examples/gui_vulkan_paint.rs` | `apps/native-gui-examples/examples/gui_vulkan_paint.rs` |
| Win32 Vulkan implementation | Creates child `HWND` with `WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN`; does not manage Vulkan instance or device | `crates/native-gui-win32/src/lib.rs` |
| GTK4 implementation | Creates `GtkBox` container; foreign sub-surface / `GdkPaintable` not formalized | `crates/native-gui-gtk/src/lib.rs` |
| macOS Cocoa implementation | **Refused.** Returns `GuiError::UnsupportedWidget("vulkan_canvas")` | `crates/native-gui-cocoa/src/lib.rs` |
| Headless Mock implementation | Registers widget kind in count and shows in `shown`, but returns no handles | `crates/native-gui-mock/src/lib.rs` |
| Structured errors | `GuiError::UnsupportedWidget(String)`, `GuiError::UnsupportedCapability(String)` | `crates/native-gui-core/src/error.rs` |

## 3. Contract vocabulary (proposed - validated at implementation)

The GPU surface contract introduces generalized GPU surface abstractions in `src/gpu.rs`:

```rust
/// Capabilities report for embedded GPU surface rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuSurfaceCapabilities {
    /// Host can embed a Vulkan surface (VK_KHR_win32_surface, VK_KHR_xlib_surface, VK_EXT_metal_surface).
    pub vulkan: bool,
    /// Host can embed an Apple Metal layer (CAMetalLayer on NSView).
    pub metal: bool,
    /// Host can embed a Direct3D 11/12 swapchain (HWND on DXGI).
    pub directx: bool,
    /// Host provides `raw-window-handle` compatible handle descriptors.
    pub raw_window_handle: bool,
    /// Host supports virtual headless swapchain simulation.
    pub headless_virtual_surface: bool,
}

impl GpuSurfaceCapabilities {
    pub const fn none() -> Self {
        Self {
            vulkan: false,
            metal: false,
            directx: false,
            raw_window_handle: false,
            headless_virtual_surface: false,
        }
    }

    pub const fn all() -> Self {
        Self {
            vulkan: true,
            metal: true,
            directx: true,
            raw_window_handle: true,
            headless_virtual_surface: true,
        }
    }
}

/// Preferred or targeted graphics API for the embedded surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuApi {
    /// Vulkan instance surface.
    Vulkan,
    /// Apple Metal layer.
    Metal,
    /// Microsoft DirectX (Direct3D 11 / 12) via DXGI.
    DirectX,
    /// Multi-backend cross-platform WGPU or generic raw handle consumer.
    Generic,
}

/// Type-safe platform-specific raw handles for GPU surface creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuNativeHandle {
    /// Microsoft Windows Win32 window handle.
    Win32 {
        hwnd: isize,
        hinstance: isize,
    },
    /// macOS AppKit NSView backed by a layer.
    AppKit {
        ns_view: usize,
        ca_layer: Option<usize>,
    },
    /// Linux X11 window handle.
    X11 {
        window: u64,
        display: usize,
    },
    /// Linux Wayland surface handle.
    Wayland {
        surface: usize,
        display: usize,
    },
    /// Headless mock simulated surface identifier.
    Mock {
        surface_id: u64,
    },
}

/// Options for configuring an embedded GPU surface widget.
#[derive(Debug, Clone)]
pub struct GpuSurfaceOptions {
    /// Targeted GPU rendering API.
    pub api: GpuApi,
    /// Initial requested size in logical points.
    pub initial_size: (f32, f32),
    /// Whether the surface receives mouse and keyboard input directly.
    pub pass_input: bool,
}
```

### Events

The event stream (`crates/native-gui-core/src/events.rs`) gains dedicated swapchain synchronization notifications:

```rust
pub enum UiEvent {
    // ... existing variants ...
    /// Emitted when the embedded GPU surface bounds or scale factor changes, requiring swapchain recreation.
    GpuSurfaceResized {
        widget_id: WidgetId,
        width_px: u32,
        height_px: u32,
        scale_factor: f64,
    },
    /// Emitted when the OS requests a repaint of the GPU surface (e.g. after uncover or wake).
    GpuSurfaceDamaged {
        widget_id: WidgetId,
    },
}
```

### Typed Refusal Identifiers

When an unsupported GPU operation is attempted, `GuiError::UnsupportedCapability(id)` is returned:
- `"gpu_surface_vulkan"`: Vulkan surface embedding is unsupported.
- `"gpu_surface_metal"`: Metal surface embedding is unsupported.
- `"gpu_surface_directx"`: DirectX swapchain embedding is unsupported.
- `"gpu_raw_window_handle"`: Raw window handle extraction is unsupported.

## 4. Key architectural & behavioral specifications

### 4.1 Native window composition and clipping hierarchy

1. **Child window isolation:** On platforms utilizing child windowing (Win32 HWND), the child surface
   window must be created with `WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN`. This ensures
   that the parent window's standard GDI/DirectComposition paint passes do not paint over the GPU surface,
   preventing visual flicker and swapchain buffer tearing.
2. **Layer-backed composition on macOS:** On macOS Cocoa, `GpuSurface` creates an `NSView` configured with
   `wantsUpdateLayer = YES` and `layer = [CAMetalLayer layer]`. For Vulkan (via MoltenVK), `CAMetalLayer`
   is the mandated backing layer required by `VK_EXT_metal_surface`.
3. **Wayland / X11 subsurfaces on Linux GTK4:** GTK4 decouples direct window handle access in favor of
   scene graphs. To embed external GPU swapchains, GTK4 provides `GtkGLArea` for OpenGL or Wayland
   subsurface (`wl_subsurface`) protocols for out-of-process/direct presentation. For native Vulkan,
   the backend provides the underlying X11 `Window` or Wayland `wl_surface` pointer through a dedicated
   `GtkDrawingArea` backing.

### 4.2 Swapchain resize synchronization

A frequent flaw in embedded GPU applications is the race condition between native GUI layout reflow and
GPU swapchain presentation. This contract enforces the following order of operations:
1. Native window resizing triggers Taffy layout recomputation on the UI thread.
2. The backend adjusts the native child surface frame bounds.
3. The backend calculates exact physical dimensions:
   $$\text{width\_px} = \text{round}(\text{logical\_width} \times \text{scale\_factor})$$
   $$\text{height\_px} = \text{round}(\text{logical\_height} \times \text{scale\_factor})$$
4. The backend immediately posts `UiEvent::GpuSurfaceResized { widget_id, width_px, height_px, scale_factor }`.
5. The application's render engine receives this event, blocks GPU queue submissions, drains inflight
   command buffers, safely recreates the swapchain at the new physical dimensions, and resumes rendering.

### 4.3 Raw-Window-Handle ecosystem interoperability

To seamlessly support `wgpu`, `vulkano`, and `ash` without tying `native-gui` to a specific rendering engine:
- The library implements `raw_window_handle` (v0.5 and v0.6 interoperability traits) on `GpuNativeHandle`.
- Application code calls `ui.gpu_surface_handle(widget_id) -> GuiResult<GpuNativeHandle>` to obtain the
  necessary display and window handles for device initialization.

### 4.4 Deterministic Mock semantics

To allow continuous integration testing of full applications using GPU viewports:
- `MockBackend` records all created GPU surfaces, their targeted `GpuApi`, and dimensions.
- `MockBackend::gpu_surface_handle(id)` returns `GpuNativeHandle::Mock { surface_id: id.0 }`.
- Test suites can simulate resize events via `ui.set_size(gpu_widget, width, height)` and assert that
  `UiEvent::GpuSurfaceResized` is queued with correct physical pixel math.

## 5. Per-backend support matrix

`T` = implementation target, `G` = typed gate, `-` = structurally unavailable.

| Capability | Mock | Win32 | GTK4 (Linux) | Cocoa (macOS) |
|---|---|---|---|---|
| `vulkan` | T | T (`VK_KHR_win32_surface`) | T (`VK_KHR_xlib_surface` / Wayland) | T (`VK_EXT_metal_surface` via MoltenVK) |
| `metal` | T | - | - | T (`CAMetalLayer`) |
| `directx` | T | T (`DXGI` swapchain on HWND) | - | - |
| `raw_window_handle` | T | T (`Win32WindowHandle`) | T (`XlibWindowHandle` / `WaylandWindowHandle`) | T (`AppKitWindowHandle`) |
| `headless_virtual_surface` | T | - | - | - |

## 6. Honesty rules and error contract

1. **No fake swapchain initialization.** `native-gui` is a GUI toolkit, not a graphics driver. The
   library's responsibility ends at creating the properly-styled native child container and vending
   valid window/layer handles. It does NOT initialize `VkInstance`, `ID3D12Device`, or `MTLDevice`.
2. **Honest handle disclosure.** If running under Wayland and X11 handles are requested, the backend must
   return an error rather than synthesizing a dummy X11 handle.
3. **No blocking presentation loops.** Rendering loops must be driven by the application (via external
   render threads, display link callbacks, or timer ticks). The native GUI event pump must never block
   on GPU `vkQueuePresentKHR` or `Present1` vsync locks.

## 7. Implementation plan (Mock first)

- **Phase 1: Shared vocabulary & Mock implementation.**
  - Add `src/gpu.rs` with `GpuSurfaceCapabilities`, `GpuApi`, `GpuNativeHandle`, `GpuSurfaceOptions`.
  - Add `WidgetKind::GpuSurface` alongside `VulkanCanvas` in `crates/native-gui-core/src/widgets.rs`.
  - Add `UiEvent::GpuSurfaceResized` and `UiEvent::GpuSurfaceDamaged` in `crates/native-gui-core/src/events.rs`.
  - Implement full Mock handle synthesis and resize tracking in `crates/native-gui-mock/src/lib.rs`.
  - Functional tests verifying resize calculations in `crates/native-gui/tests/functional_flow.rs`.
- **Phase 2: Windows Win32 implementation.**
  - Upgrade child HWND styling with proper clipping bits (`WS_CLIPCHILDREN | WS_CLIPSIBLINGS`).
  - Wire `WM_SIZE` on the child control to emit `UiEvent::GpuSurfaceResized`.
  - Implement `GpuNativeHandle::Win32` handle vendoring.
- **Phase 3: macOS Cocoa implementation.**
  - Replace `UnsupportedWidget("vulkan_canvas")` with a custom `NATIVE_GUIMetalView : NSView` (proposed; not yet implemented).
  - Configure layer-backing with `CAMetalLayer`.
  - Wire `setFrameSize:` to emit `UiEvent::GpuSurfaceResized`.
  - Implement `GpuNativeHandle::AppKit` vendoring.
- **Phase 4: Linux GTK4 implementation.**
  - Provide native X11 Window / Wayland surface handle extraction.
  - Implement `UiEvent::GpuSurfaceResized` on resize notifications.

## 8. Acceptance criteria (traceable to B-175)

1. `GpuSurfaceCapabilities` accurately reports available graphics surface mechanisms per platform.
2. Applications can embed a `WidgetKind::GpuSurface` inside declarative layouts and flex containers.
3. `ui.gpu_surface_handle(widget)` returns valid, platform-native surface handles for GPU instance binding.
4. Window resizing dispatches `UiEvent::GpuSurfaceResized` with precise physical pixel dimensions.
5. In headless environments, `MockBackend` simulates GPU surface creation and event generation without
   requiring GPU drivers or displays.
6. Cocoa backend replaces the outright rejection of GPU canvas with native `CAMetalLayer` hosting.

## 9. Boundaries (explicitly out of scope)

- **Graphics API abstraction / rendering engine:** The library does not ship a 3D renderer, shader
  compiler, mesh loader, or scene graph. Adopters use `wgpu`, `ash`, `vulkano`, etc.
- **Software fallback rasterizer:** Emulating 3D graphics on CPU is out of scope (2D canvas software
  rasterization is handled separately by the Canvas family B-121–B-131).
- **GPU device selection and driver negotiation:** Choosing discrete vs integrated GPUs or requesting
  specific Vulkan device features is the sole responsibility of the application's graphics code.

## 10. Open questions and risks

1. **Wayland subsurface positioning and scaling.** On Wayland, fractional display scaling (e.g. 125% or
   150%) requires explicit viewport scaling protocols (`wp_viewport`). The implementation must verify
   compatibility across GNOME and KDE Wayland compositors.
2. **macOS MoltenVK layer requirements.** MoltenVK requires the `CAMetalLayer` to have its `contentsScale`
   matched to the `NSScreen.backingScaleFactor` on every display change to avoid blurred rendering on
   Retina displays.
3. **Multi-threaded rendering and message loops.** On Windows, rendering from a background thread to a
   child HWND created on the main UI thread requires careful handling of resize messages to avoid DXGI
   swapchain deadlocks during window resizing.
