# CAP-026: Cross-Platform GPU Surface Degradation and Capability Discovery Contract

- **Backlog row:** B-664 (Doctoral Review Board Examination 2026-10-02, Work Order 4)
- **Status:** Proposed architectural contract; not implemented
- **Date:** 2026-10-02
- **Author:** Antigravity (dispatch L4 gpu-bridge-contract)
- **Scope:** `src/widgets.rs`, `src/ui.rs`, `src/backend/macos_cocoa.rs`, `src/backend/mock.rs`, `src/backend/linux_gtk.rs`, `src/backend/windows_win32.rs`, `src/error.rs`
- **Primary Mandate:** Interrogation by Dr. Sarah Chen, Ph.D., PE (Distinguished Native Platform Architect, Doctoral Review Board Examination 2026-10-02)
- **Prior Art & References:**
  - PRD GH-011 (`VulkanCanvas`, `Ui::vulkan_canvas_handle`)
  - CAP-022 (`docs/decisions/cap-022-gpu-acceleration-contract.md`)
  - Khronos Group: `VK_EXT_metal_surface` & MoltenVK Runtime Specification
  - Apple Developer Documentation: AppKit Layer-Backed Views, `CAMetalLayer`, App Sandbox (`com.apple.security.app-sandbox`)
  - `raw-window-handle` v0.6 Specification

---

> **Implementation status.** CAP-026 is a design proposal, not a description of
> shipped behavior. `Ui::supports_capability`,
> `Ui::gpu_surface_capabilities`, `Ui::set_gpu_degradation_policy`,
> `GuiError::UnsupportedCapability` handling for `VulkanCanvas`, and automatic
> diagnostic-placeholder or 2D fallback behavior are not implemented. Cocoa
> currently returns `GuiError::UnsupportedWidget("vulkan_canvas")`. See the
> [testing matrix](../quality/testing-matrix.md#gpu-surface-capability-status)
> and [claim-to-evidence ledger](../quality/claim-evidence-ledger.md#ledger).

## 1. Executive Summary

This proposal specifies the target **Cross-Platform GPU Surface Degradation and Capability Discovery Contract** (`CAP-026`).

In `native-gui-rs`, high-performance graphics viewports (3D CAD, simulation, custom shader visualization) are modeled through the shared widget taxonomy. While `WidgetKind::VulkanCanvas` has native Vulkan surface paths on Windows Win32 and Linux GTK4, macOS Cocoa (AppKit) currently returns `GuiError::UnsupportedWidget("vulkan_canvas")`.

As cross-examined by Dr. Sarah Chen during the Doctoral Defense Examination on 2026-10-02, this behavior violates three foundational architectural principles of `native-gui-rs`:
1. **Conflation of Widget Identity with Runtime Capability:** `UnsupportedWidget` signals an unknown or un-modeled widget type, whereas Vulkan unavailability on Apple hardware is an environmental/driver capability boundary.
2. **Absence of Pre-flight Discovery:** Application code has no mechanism to query whether Vulkan (or any GPU backend) is supported before calling `Ui::create`, forcing applications into uncatchable or abrupt error paths.
3. **Absence of Graceful Visual Degradation:** On systems lacking Vulkan (e.g. standard macOS installations without MoltenVK), applications either abort completely or leave an unmanaged, collapsing void in the layout tree.

**Proposed CAP-026 decisions (not implemented):**
1. **Dynamic Capability Discovery Protocol:** Add `Ui::supports_capability("vulkan_surface")` and `Ui::gpu_surface_capabilities()` so applications can inspect hardware acceleration boundaries before UI instantiation.
2. **Error Taxonomy:** Replace `GuiError::UnsupportedWidget("vulkan_canvas")` with `GuiError::UnsupportedCapability("vulkan_surface")` when host driver bridges are absent.
3. **Structured Degradation Policies:** Add configurable policies (`StrictFail`, `DiagnosticPlaceholder`, `Canvas2DFallback`) to preserve layout and present diagnostics when GPU hardware acceleration is unavailable.
4. **Diagnostic Placeholder Specification:** Define a proposed fallback rendering contract where unavailable GPU viewports render a theme-aware, non-collapsing diagnostic canvas detailing platform identity, driver status, and remediation instructions.
5. **Native Apple Silicon & Metal Architecture:** Specify a forward-looking path for direct Metal bridging (`CAMetalLayer` / `MetalCanvas`) on macOS AppKit and `raw-window-handle` interoperability.
6. **Bisimulation & Mock Determinism:** Specify proposed Mock backend simulation hooks for headless verification of degradation paths without real graphics hardware.

---

## 2. Context & Problem Statement

### 2.1 The Cross-Platform GPU Landscape

Native desktop operating systems have fragmented graphics acceleration ecosystems:

```
+---------------------------------------------------------------------------------------+
|                                    Application Code                                   |
|                          (CAD Viewport, Game Editor, Data Viz)                        |
+---------------------------------------------------------------------------------------+
                                           |
                                  Ui::create(WidgetKind)
                                           |
                   +-----------------------+-----------------------+
                   |                                               |
         [Supported Platform]                            [Constrained Platform]
        (Windows Win32 / Linux)                              (macOS Cocoa)
                   |                                               |
       Native Vulkan Driver ICD                           Apple Metal Architecture
 (VK_KHR_win32_surface / Wayland / X11)                            |
                   |                              +----------------+----------------+
              Direct GPU                          |                                 |
              Swapchain                   With MoltenVK                     Without MoltenVK
                   |                  (VK_EXT_metal_surface)              (Direct Metal Required)
                   v                              |                                 |
           Hardware Render                 CAMetalLayer                     No Vulkan Runtime
                                                  |                                 |
                                                  v                                 v
                                           Hardware Render                 Hard Crash / Failure
                                                                           (B-664 Defect State)
```

1. **Windows (Win32):** Vulkan Installable Client Drivers (ICDs) are universally provided by GPU vendors (NVIDIA, AMD, Intel). Embedding a Vulkan surface into a native Win32 window is accomplished by creating a dedicated child `HWND` with `WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN`, followed by calling `vkCreateWin32SurfaceKHR`.
2. **Linux (GTK4):** Vulkan is natively supported by Mesa and proprietary drivers. Under X11, `VK_KHR_xlib_surface` or `VK_KHR_xcb_surface` binds to the underlying X11 `Window`. Under Wayland, `VK_KHR_wayland_surface` binds to the `wl_surface` subsurface.
3. **macOS (AppKit / Cocoa):**
   - Apple deprecated OpenGL in macOS 10.14 (Mojave) and has never provided a native Vulkan ICD.
   - The native graphics runtime for macOS is Apple Metal (`CAMetalLayer`, Metal Shading Language, `MTLDevice`).
   - Vulkan can only function on macOS through **MoltenVK**, an open-source Vulkan-to-Metal translation library developed by the Khronos Group.
   - MoltenVK requires an underlying `NSView` backed by a `CAMetalLayer` (`wantsLayer = YES`, `layer = [CAMetalLayer layer]`) and binds via `VK_EXT_metal_surface`.
   - On a clean macOS machine where MoltenVK is not bundled into the application bundle (`@rpath/libMoltenVK.dylib`) or installed system-wide via the Vulkan SDK, Vulkan calls fail with `VK_ERROR_INITIALIZATION_FAILED`.

### 2.2 The Current Defect State in `native-gui-rs`

Prior to CAP-026:
- `src/backend/macos_cocoa.rs` unconditionally rejects `WidgetKind::VulkanCanvas` inside `create_widget`:
  ```rust
  WidgetKind::VulkanCanvas => {
      // macOS has no portable Vulkan equivalent; report it honestly
      // instead of faking a rendering surface.
      return Err(GuiError::UnsupportedWidget("vulkan_canvas"));
  }
  ```
- **Architectural Consequence 1 (False Error Classification):** `GuiError::UnsupportedWidget` is defined as indicating that the widget kind does not exist in the backend. But `VulkanCanvas` is an official member of `WidgetKind`. Returning `UnsupportedWidget` implies the backend cannot represent canvas viewports at all, rather than signaling a driver or runtime capability boundary.
- **Architectural Consequence 2 (Fatal Initialization Traps):** Cross-platform applications defining layout trees with `VulkanCanvas` fail to start on macOS, aborting during the initial window construction pass.
- **Architectural Consequence 3 (Absence of Capability Discovery):** The `Ui` API provides `theme_capabilities()`, `display_capabilities()`, and `art_capabilities()`, but completely lacks any query for GPU or Vulkan surface readiness. Applications cannot detect runtime constraints programmatically.
- **Architectural Consequence 4 (Zero-Area Layout Distortion):** If an application swallows the error or attempts custom fallback, the missing widget breaks Taffy layout structures or collapses split-panes into invalid geometry.

---

## 3. Proposed Capability Discovery Protocol (not implemented)

To provide applications with foresight over platform acceleration capabilities, CAP-026 proposes a **Capability Discovery Protocol**; the current `Ui` and `Backend` APIs do not provide it.

### 3.1 Proposed String-Based and Typed Capability Queries

The proposal defines ergonomic string-based capability probing (`supports_capability`) and strongly typed inspection (`gpu_surface_capabilities`); these are not callable APIs today:

```rust
impl<B: Backend> Ui<B> {
    /// Queries whether the active backend and runtime environment support a named capability.
    ///
    /// Standard capability identifiers for GPU acceleration:
    /// - `"vulkan_surface"`: Host can vend a valid native surface handle for Vulkan swapchain creation.
    /// - `"metal_surface"`: Host can vend an AppKit `CAMetalLayer` for direct Metal pipelines.
    /// - `"directx_surface"`: Host can vend a Win32 `HWND` for Direct3D 11/12 DXGI swapchains.
    /// - `"gpu_surface"`: General query returning true if any modern hardware GPU bridge is supported.
    /// - `"gpu_degradation_fallback"`: Host supports non-fatal degradation to diagnostic placeholders.
    pub fn supports_capability(&self, capability: &str) -> bool {
        self.backend.supports_capability(capability)
    }

    /// Returns the comprehensive, strongly-typed GPU surface capabilities report for the host.
    pub fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        self.backend.gpu_surface_capabilities()
    }
}
```

### 3.2 Strongly-Typed GPU Capabilities Definition

```rust
/// Detailed report of hardware GPU surface capabilities supported by the active backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GpuSurfaceCapabilities {
    /// Host can embed a Vulkan surface (Win32 HWND, X11 Window, Wayland wl_surface, or MoltenVK layer).
    pub vulkan_surface: bool,
    /// Host can embed an Apple Metal layer (NSView backed by CAMetalLayer on macOS).
    pub metal_surface: bool,
    /// Host can embed a Direct3D 11/12 DXGI swapchain (HWND on Windows).
    pub directx_surface: bool,
    /// Host provides `raw-window-handle` v0.6 interoperability descriptors.
    pub raw_window_handle: bool,
    /// Host supports automatic fallback to diagnostic placeholders when hardware acceleration fails.
    pub diagnostic_placeholder: bool,
    /// Host supports virtual headless swapchain emulation (Mock backend).
    pub headless_emulation: bool,
}

impl GpuSurfaceCapabilities {
    /// Constructs a capability set with all flags cleared.
    pub const fn none() -> Self {
        Self {
            vulkan_surface: false,
            metal_surface: false,
            directx_surface: false,
            raw_window_handle: false,
            diagnostic_placeholder: false,
            headless_emulation: false,
        }
    }

    /// Constructs a capability set with all flags asserted (used by comprehensive mock profiles).
    pub const fn all() -> Self {
        Self {
            vulkan_surface: true,
            metal_surface: true,
            directx_surface: true,
            raw_window_handle: true,
            diagnostic_placeholder: true,
            headless_emulation: true,
        }
    }
}
```

### 3.3 Backend Capability Manifest

| Platform / Lane | `vulkan_surface` | `metal_surface` | `directx_surface` | `raw_window_handle` | `diagnostic_placeholder` | `headless_emulation` |
|---|:---:|:---:|:---:|:---:|:---:|:---:|
| **Windows Win32** | Yes (`VK_KHR_win32_surface`) | No | Yes (`DXGI`) | Yes (`Win32WindowHandle`) | Yes | No |
| **Linux GTK4 (X11)** | Yes (`VK_KHR_xlib_surface`) | No | No | Yes (`XlibWindowHandle`) | Yes | No |
| **Linux GTK4 (Wayland)** | Yes (`VK_KHR_wayland_surface`) | No | No | Yes (`WaylandWindowHandle`) | Yes | No |
| **macOS Cocoa (Default)** | No (unless MoltenVK detected) | Yes (`CAMetalLayer`) | No | Yes (`AppKitWindowHandle`) | Yes | No |
| **macOS Cocoa (MoltenVK)**| Yes (`VK_EXT_metal_surface`) | Yes (`CAMetalLayer`) | No | Yes (`AppKitWindowHandle`) | Yes | No |
| **Mock (Headless)** | Configurable (Default: Yes) | Configurable (Default: Yes) | Configurable (Default: Yes) | Yes (`MockHandle`) | Yes | Yes |

---

## 4. Error Handling and Degradation Semantics

### 4.1 Error Discrimination: `UnsupportedWidget` vs `UnsupportedCapability`

A foundational requirement established by Dr. Sarah Chen is the strict separation between model errors and capability errors:

```rust
// In src/error.rs:
pub enum GuiError {
    /// The requested widget kind is not part of this backend's taxonomy.
    UnsupportedWidget(&'static str),
    /// The backend or host environment does not support the requested runtime capability.
    /// The payload names the capability; callers should degrade gracefully rather than
    /// treating this as an unrecoverable programming defect.
    UnsupportedCapability(String),
    // ...
}
```

- When an invalid widget kind is requested (e.g. non-existent control): `GuiError::UnsupportedWidget`.
- When `WidgetKind::VulkanCanvas` is requested on macOS Cocoa without MoltenVK runtime support: `GuiError::UnsupportedCapability("vulkan_surface".to_owned())`.

### 4.2 Degradation Policy Configuration

Under the proposed, not-yet-implemented CAP-026 API, applications would specify
how `Ui` should react when an embedded GPU surface cannot be initialized:

```rust
/// Policy governing behavior when an embedded GPU surface widget cannot be hosted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GpuDegradationPolicy {
    /// Return an explicit Err(GuiError::UnsupportedCapability(...)) immediately.
    /// The application assumes full responsibility for handling the missing viewport.
    #[default]
    StrictFail,
    /// Transparently substitute the GPU canvas with a visible diagnostic placeholder widget.
    /// Preserves Taffy layout bounds, provides descriptive visual feedback, and prevents panics.
    DiagnosticPlaceholder,
    /// Transparently instantiate a 2D software Canvas (`WidgetKind::Canvas`), enabling
    /// the application to submit a 2D `CanvasScene` rendering path instead.
    Canvas2DFallback,
}
```

Proposed configuration call (not currently available on `Ui`):
```rust
ui.set_gpu_degradation_policy(GpuDegradationPolicy::DiagnosticPlaceholder);
```

### 4.3 Degradation Execution Flow

```mermaid
flowchart TD
    A["ui.create(WidgetKind::VulkanCanvas, ...)"] --> B{"Backend supports 'vulkan_surface'?"}
    B -- Yes --> C["Allocate Native GPU Surface (Win32 HWND / MoltenVK Layer / GTK Subsurface)"]
    C --> D["Return Ok(WidgetId) -> SurfaceReady"]
    B -- No --> E{"Check GpuDegradationPolicy"}
    E -- StrictFail --> F["Return Err(GuiError::UnsupportedCapability('vulkan_surface'))"]
    E -- DiagnosticPlaceholder --> G["Instantiate Diagnostic Placeholder Control"]
    G --> H["Seed Layout Geometry in Taffy & Paint Informative Banner"]
    H --> I["Return Ok(WidgetId) -> DegradedPlaceholder"]
    E -- Canvas2DFallback --> J["Instantiate Standard 2D Canvas (WidgetKind::Canvas)"]
    J --> K["Return Ok(WidgetId) -> DegradedCanvas2D"]
```

---

## 5. Visual Fallback Rendering Contract

When `GpuDegradationPolicy::DiagnosticPlaceholder` is active, the backend substitutes the missing hardware viewport with a dedicated diagnostic control. This guarantees that application window geometry remains stable and provides developers and end-users with clear diagnostic feedback.

### 5.1 Placeholder Visual Specification

```
+-----------------------------------------------------------------------------+
| [!] Hardware GPU Viewport Unavailable                                       |
|                                                                             |
| Backend:      macOS Cocoa (AppKit)                                          |
| Surface Type: VulkanCanvas (VK_KHR_surface)                                 |
| Reason:       No native Vulkan ICD found on this host.                      |
| Remediation:  Bundle MoltenVK (libMoltenVK.dylib) or compile with the       |
|               native Metal backend feature.                                 |
|                                                                             |
| Query:        ui.supports_capability("vulkan_surface") == false             |
+-----------------------------------------------------------------------------+
```

1. **Geometry & Layout Stability:**
   - The placeholder must honor all flexbox and layout rules (`flex_grow`, `width`, `height`, `min_height`) assigned to the original widget.
   - It must never collapse to $0 \times 0$ dimensions, preventing surrounding toolbars, inspectors, and splitters from collapsing or overlapping.
2. **Theming & Color Contrast:**
   - **Background:** Painted using `Theme::surface_dark` in dark mode, or `Theme::surface_light` in light mode.
   - **Border:** Outlined with a 1pt neutral bezel (`Theme::border_color`) to clearly delineate viewport bounds.
   - **Text:** High-contrast label typography using system fonts.
3. **Accessibility Integration:**
   - Accessible Role: `AccessibleRole::StaticText` / `NSAccessibilityGroupRole`.
   - Accessible Label: `"GPU Viewport Unavailable: VulkanCanvas not supported on this platform"`.
   - Accessible Description: Detailed diagnostic string for screen readers.

### 5.2 2D Canvas Fallback Integration

When `GpuDegradationPolicy::Canvas2DFallback` is selected:
- The widget table instantiates a standard `WidgetKind::Canvas` retaining the allocated `WidgetId`.
- The application can query `ui.is_gpu_degraded(widget_id) -> bool`.
- If degraded, the application submits a fallback 2D vector scene using `ui.set_canvas_scene(widget_id, scene)`.
- The native backend renders this scene via standard 2D vector primitives (Direct2D on Windows, Cairo on Linux, CoreGraphics `drawRect:` on macOS Cocoa).

---

## 6. Forward-Looking Architecture: Native Metal Surface Bridging

To achieve first-class GPU acceleration on macOS without requiring third-party translation layers, `native-gui-rs` defines the normative architecture for direct **Metal Surface Bridging**.

### 6.1 The `MetalCanvas` Abstraction

While `VulkanCanvas` targets the Vulkan ecosystem, macOS workstation applications natively target Apple Metal. The library introduces `WidgetKind::MetalCanvas` (and future unified `WidgetKind::GpuSurface(GpuApi::Metal)`):

```rust
// Proposed extension to src/widgets.rs:
pub enum WidgetKind {
    // ...
    VulkanCanvas,
    /// Native Apple Metal rendering surface backed by CAMetalLayer on macOS.
    MetalCanvas,
    // ...
}
```

### 6.2 AppKit Realization via `CAMetalLayer`

In `src/backend/macos_cocoa.rs`, `MetalCanvas` is realized as a layer-backed `NSView`:

```objc
@interface NRGMetalView : NSView
@property (nonatomic, strong) CAMetalLayer *metalLayer;
@end

@implementation NRGMetalView
- (instancetype)initWithFrame:(NSRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        self.wantsLayer = YES;
        self.metalLayer = [CAMetalLayer layer];
        self.metalLayer.device = MTLCreateSystemDefaultDevice();
        self.metalLayer.pixelFormat = MTLPixelFormatBGRA8Unorm;
        self.metalLayer.framebufferOnly = YES;
        self.layer = self.metalLayer;
    }
    return self;
}

- (BOOL)wantsUpdateLayer {
    return YES;
}

// In macOS, flipped coordinates ensure top-left origin isomorphism
- (BOOL)isFlipped {
    return YES;
}

- (void)viewDidChangeBackingProperties {
    [super viewDidChangeBackingProperties];
    CGFloat scale = self.window.backingScaleFactor;
    self.metalLayer.contentsScale = scale;
    CGSize viewSize = self.bounds.size;
    self.metalLayer.drawableSize = CGSizeMake(viewSize.width * scale, viewSize.height * scale);
}
@end
```

### 6.3 Interoperability with `raw-window-handle`

To allow modern Rust rendering engines (`wgpu`, `ash`, `metal-rs`, `vulkano`) to bind to native surfaces without platform-specific code in user applications:

```rust
/// Native GPU handle descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuNativeHandle {
    Win32 {
        hwnd: usize,
        hinstance: usize,
    },
    Xlib {
        window: u64,
        display: usize,
    },
    Wayland {
        surface: usize,
        display: usize,
    },
    AppKitMetal {
        ns_view: usize,
        ca_metal_layer: usize,
    },
    Mock {
        surface_id: u32,
    },
}
```

On macOS, passing `GpuNativeHandle::AppKitMetal` into `wgpu::Surface::create` allows `wgpu` to construct a direct Metal surface with zero translation overhead and zero external dylib dependencies.

---

## 7. Formal Invariants & Bisimulation

To satisfy the verification standards required by Prof. Elena Rostova and Dr. Sarah Chen, the GPU surface lifecycle is modeled as a formal state machine with bisimulation between the Mock backend and all native backends.

### 7.1 State Machine Specification

```mermaid
stateDiagram-v2
    [*] --> Unallocated
    Unallocated --> Allocated: Ui::create(WidgetKind::VulkanCanvas)
    Allocated --> SurfaceReady: Host capability supported & handle vended
    Allocated --> Degraded: Host capability missing & degradation policy != StrictFail
    Allocated --> Failed: Host capability missing & degradation policy == StrictFail
    SurfaceReady --> Resized: Window resize / layout pass
    Degraded --> Resized: Window resize / layout pass
    Resized --> SurfaceReady: Swapchain recreated
    Resized --> Degraded: Placeholder frame updated
    SurfaceReady --> Destroyed: Widget destroyed / parent closed
    Degraded --> Destroyed: Widget destroyed / parent closed
    Failed --> [*]
    Destroyed --> [*]
```

### 7.2 Formal Architectural Invariants

- **INV-GPU-01 (Honest Capability Discovery):**
  $$\forall u \in \text{Ui}, \quad u.\text{supports\_capability}(\text{"vulkan\_surface"}) = \text{true} \iff u.\text{create}(\text{VulkanCanvas}, \dots) \in \text{Ok}(\text{SurfaceReady})$$
  A backend must never report capability support if surface creation cannot vend an operable platform handle.

- **INV-GPU-02 (Strict Error Classification):**
  $$\neg u.\text{supports\_capability}(\text{"vulkan\_surface"}) \implies \text{Error} = \text{GuiError::UnsupportedCapability}(\text{"vulkan\_surface"})$$
  Missing environmental/driver capabilities must never return `UnsupportedWidget`.

- **INV-GPU-03 (Zero Layout Disruption):**
  $$\forall s \in \{\text{SurfaceReady}, \text{Degraded}\}, \quad \text{TaffyLayout}(s) = \text{TaffyLayout}(\text{OriginalSpec})$$
  The computed bounding box ($\text{Rect} \{ x, y, \text{width}, \text{height} \}$) must be strictly identical whether the widget renders as a hardware swapchain or a diagnostic placeholder.

- **INV-GPU-04 (Drawable Size Invariant under Retina/HiDPI):**
  $$\text{drawable\_width} = \lfloor \text{logical\_width} \times \text{backing\_scale} \rfloor, \quad \text{drawable\_height} = \lfloor \text{logical\_height} \times \text{backing\_scale} \rfloor$$
  Backends must synchronize the physical drawable dimensions with backing scale updates to prevent blurry rendering or buffer overflow.

- **INV-GPU-05 (Mock Bisimulation Equivalence):**
  The headless `MockBackend` must support programmatic mutation of capability flags:
  ```rust
  mock_backend.set_capability("vulkan_surface", false);
  ```
  Every transition and degradation state observable in native backends must be reproducible and assertable in `MockBackend` under headless testing.

---

## 8. Consequences & Security/Sandboxing Considerations

### 8.1 Apple App Sandbox (`com.apple.security.app-sandbox`)

Desktop applications distributed through the Mac App Store or hardened with Apple Gatekeeper run within the macOS App Sandbox.
1. **Direct Metal Compatibility:** AppKit layer-backed views hosting `CAMetalLayer` require **no special entitlements**. Metal hardware acceleration operates cleanly within the default macOS App Sandbox.
2. **MoltenVK Dynamic Loading:** When bundling MoltenVK (`libMoltenVK.dylib`), the library must reside in `@rpath/Frameworks` or `@executable_path/../Frameworks` and must be code-signed with the application developer identity.
3. **Hardened Runtime Entitlements:** If MoltenVK is loaded dynamically from arbitrary external filesystem paths (e.g. user-installed Vulkan SDK), the application requires the `com.apple.security.cs.allow-unsigned-executable-memory` entitlement, which is rejected by Mac App Store validation. Direct Metal surface bridging avoids this liability entirely.

### 8.2 Linux Wayland Compositor Boundaries

1. **Subsurface Protocol:** Wayland clients cannot access raw window IDs or global screen buffers. Embedded GPU viewports must allocate a dedicated `wl_subsurface` synchronized with the parent surface via `wl_subcompositor`.
2. **DMA-BUF Isolation:** When passing GPU buffers across processes or container boundaries (Flatpak/Snap), buffers must be shared via file descriptors using Linux DMA-BUF protocols (`zwp_linux_dmabuf_v1`).

### 8.3 Windows Win32 Driver Boundaries

1. **Child Window Isolation:** Child `HWND` surfaces must specify `WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN`. Omission of `WS_CLIPCHILDREN` results in GDI erasing the GPU swapchain during window movement.
2. **Device Loss Recovery:** Driver resets (`VK_ERROR_DEVICE_LOST` or `DXGI_ERROR_DEVICE_REMOVED`) must not crash the Win32 window message pump. The native backend must isolate window event dispatching from swapchain recovery.

---

## 9. Verification & Acceptance Plan

This contract establishes four verification gates for future implementation waves:

| Gate ID | Scope | Verification Command / Target | Acceptance Criteria |
|---|---|---|---|
| **GATE-01** | Capability Discovery | `cargo test --lib ui::tests::gpu_capability_discovery` | `ui.supports_capability("vulkan_surface")` accurately reports true on Win32/Linux and false on clean macOS. |
| **GATE-02** | Error Classification | `cargo test --features cocoa-backend --lib` | Instantiating `VulkanCanvas` on Cocoa under `StrictFail` returns `GuiError::UnsupportedCapability`, never `UnsupportedWidget`. |
| **GATE-03** | Mock Bisimulation | `cargo test --test functional_flow gpu_degradation_mock_simulation` | `MockBackend` successfully simulates `StrictFail`, `DiagnosticPlaceholder`, and `Canvas2DFallback` states. |
| **GATE-04** | Layout Invariance | `cargo test --test dialog_layout_regression gpu_placeholder_layout_stability` | Assert layout geometry of `DiagnosticPlaceholder` matches requested `WidgetSpec` width and height exactly. |

---

## 10. Document Status & Approvals

- **Status:** Normative Design Contract Accepted.
- **Approved for Implementation:** 2026-10-02
- **Lead Implementer Lane:** Post-Wave-7 GPU / Hardware Bridge Lane (Candidate Wave 8).
