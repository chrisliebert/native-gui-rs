# Integrating Vulkan with VulkanCanvas

`native-gui` allows embedding hardware-accelerated Vulkan viewports beside native platform widgets via `WidgetKind::VulkanCanvas`. This guide explains how to extract native platform display and window handles, initialize Vulkan surfaces with the `ash` crate, handle cross-platform windowing systems (Win32, Wayland, X11), and implement graceful degradation for platforms that lack Vulkan support.

---

## 1. Overview

A `VulkanCanvas` widget acts as a native child surface embedded seamlessly inside the standard `native-gui` widget hierarchy. While standard controls (buttons, inputs, menus) are rendered by genuine OS toolkits (`user32.dll` on Windows, GTK4 on Linux), the `VulkanCanvas` area delegates rendering directly to your custom Vulkan swapchain and render pipeline.

### Cross-Platform Support

| Platform | Host Substrate | Handle Types | Vulkan Status |
|---|---|---|---|
| **Windows** | Win32 child window | `HWND`, `HINSTANCE` | Supported natively |
| **Linux (GTK4)** | Wayland or X11 surface | `wl_surface*`, `wl_display*` or `Window`, `Display*` | Supported natively |
| **macOS (Cocoa)** | AppKit NSView | N/A | Unsupported; use `MetalCanvas` (`CAMetalLayer`) |
| **Mock** | In-memory mock | Identifiers | Headless / simulation only |

---

## 2. Widget Lifecycle and Layout

Creating and embedding a Vulkan canvas follows the standard `Ui` widget lifecycle:

```rust
use native_gui::{ContainerDirection, GuiResult, Ui, WidgetKind};

fn setup_vulkan_viewport<B: native_gui::Backend>(ui: &mut Ui<B>) -> GuiResult<native_gui::WidgetId> {
    // 1. Create the container and canvas
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;

    let canvas = ui.create(WidgetKind::VulkanCanvas, None)?;
    ui.set_size(canvas, 800, 600)?;

    // 2. Attach the canvas into the layout tree
    ui.attach(container, canvas)?;

    Ok(canvas)
}
```

When parent windows or containers resize, listen for `UiEvent::WindowResized` and read the canvas's current bounds with `ui.layout_rect(canvas)` to recreate or resize the Vulkan swapchain.

---

## 3. Extracting Platform Handles (`VulkanCanvasHandle`)

Once the widget is created, invoke `Ui::vulkan_canvas_handle` to retrieve the underlying platform-specific handles needed for Vulkan surface creation:

```rust
let handle = ui.vulkan_canvas_handle(canvas_id)?;
```

The returned `VulkanCanvasHandle` is an enum capturing the active windowing system:

```rust
pub enum VulkanCanvasHandle {
    Win32 { hwnd: usize, hinstance: usize },
    Wayland { surface: usize, display: usize },
    X11 { window: usize, display: usize },
    Mock { id: usize },
}
```

---

## 4. Ash Surface Wiring Sketch

The raw handles provided by `VulkanCanvasHandle` can be plugged directly into the `ash` Vulkan bindings to create a `vk::SurfaceKHR`.

```rust
use ash::vk;
use native_gui::VulkanCanvasHandle;

let handle = ui.vulkan_canvas_handle(canvas_id)?;

// Match on the platform handle and construct the corresponding surface create info:
match handle {
    VulkanCanvasHandle::Win32 { hwnd, hinstance } => {
        let create_info = vk::Win32SurfaceCreateInfoKHR::default()
            .hwnd(hwnd as vk::HWND)
            .hinstance(hinstance as vk::HINSTANCE);
        // let surface = win32_surface_fn.create_win32_surface(&create_info, None)?;
        let _ = create_info;
    }
    VulkanCanvasHandle::Wayland { surface, display } => {
        let create_info = vk::WaylandSurfaceCreateInfoKHR::default()
            .surface(surface as *mut vk::wl_surface)
            .display(display as *mut vk::wl_display);
        // let surface = wayland_surface_fn.create_wayland_surface(&create_info, None)?;
        let _ = create_info;
    }
    VulkanCanvasHandle::X11 { window, display } => {
        let create_info = vk::XlibSurfaceCreateInfoKHR::default()
            .window(window as vk::Window)
            .dpy(display as *mut vk::Display);
        // let surface = xlib_surface_fn.create_xlib_surface(&create_info, None)?;
        let _ = create_info;
    }
    VulkanCanvasHandle::Mock { .. } => {
        // Headless mock backend: no physical GPU surface is present.
        // Return dummy handle or skip swapchain initialization during headless tests.
    }
}
```

---

## 5. Capability Discovery and Graceful Degradation

Because hardware graphics capabilities vary across operating systems and driver environments, `native-gui` provides capability discovery APIs:

1. **Pre-flight Check:**
   ```rust
   if !ui.supports_capability("vulkan_surface") {
       println!("Vulkan surface is not supported on this platform.");
   }
   ```
2. **Detailed Capabilities:**
   `Ui::gpu_surface_capabilities()` returns a `GpuSurfaceCapabilities` with one flag per surface kind (`vulkan_surface`, `metal_surface`, `directx_surface`, `raw_window_handle`, `diagnostic_placeholder`, `headless_emulation`).
3. **macOS Apple Silicon / Intel:**
   Cocoa does not provide a native Vulkan surface. Attempting to create a `VulkanCanvas` on macOS returns `GuiError::UnsupportedCapability("vulkan_surface")`. For macOS, use `MetalCanvas` (`CAMetalLayer`) via `Ui::metal_canvas_handle(widget_id)`.
4. **Degradation Policies:**
   Applications can configure fallback behavior using `Ui::set_gpu_degradation_policy`:
   - `GpuDegradationPolicy::StrictFail`: Fail immediately with `GuiError::UnsupportedCapability`.
   - `GpuDegradationPolicy::DiagnosticPlaceholder`: Substitute a diagnostic placeholder where the backend implements one.
   - `GpuDegradationPolicy::Canvas2DFallback`: Substitute a 2D canvas where the backend implements one.

For architectural details, refer to the [GPU surface contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-gpu-surface-contract.md).

---

## 6. Runnable Example

A complete, production-tested Vulkan example rendering an animated 3D cube inside a native window is available in the repository:

- Source: [`apps/native-gui-examples/examples/gui_widget_vulkan_canvas.rs`](../../apps/native-gui-examples/examples/gui_widget_vulkan_canvas.rs)
- Headless twin: [`apps/native-gui-examples/examples/mock_widget_vulkan_canvas.rs`](../../apps/native-gui-examples/examples/mock_widget_vulkan_canvas.rs)

### Running on Windows
```bash
cargo run --features windows-backend,vulkan-demo --example gui_widget_vulkan_canvas
```

### Running on Linux (GTK4)
```bash
cargo run --features gtk-backend,vulkan-demo --example gui_widget_vulkan_canvas
```
