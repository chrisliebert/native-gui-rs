# Chapter 14 — Canvas, Surfaces, and Custom Painting

You need a drawing surface for charts, diagrams, or free-form painting. This chapter shows you the retained `CanvasScene` approach, the immediate `CanvasSurface` pixel buffer, pointer events, and the `VulkanCanvas` for GPU work beside native controls.

**In this chapter:**
- Recording commands into a `CanvasScene`.
- Using `CanvasSurface` for raw RGBA painting.
- Handling input on canvas widgets.
- Integrating `VulkanCanvas` and its limitations.
- Patterns that survive across backends.

You begin by adding a canvas exactly as shown in the tutorial (`docs/guides/tutorial.md#canvas`):

```rust
let canvas_id = ui.add(WidgetSpec::new(WidgetKind::Canvas))?;
```

Then you record a scene or paint pixels. The tutorial gives the complete interactive paint example.

## Retained scene vs immediate mode

The library prefers retained scenes for most cases because they integrate cleanly with the widget graph. You build a `CanvasScene`, push primitives (rects, paths, text, images), and hand it to the canvas. The backend handles efficient updates.

For full control you use `CanvasSurface` and its `paint` callback. Both approaches are demonstrated in the tutorial and the `gui_paint` / `mock_paint` examples.

## VulkanCanvas boundary

You add a `VulkanCanvas` the same way. On Win32 and GTK you receive a valid surface handle for your Vulkan swapchain. On Cocoa it returns `UnsupportedWidget` today (see B-632 and the platform matrix in Appendix C). The tutorial shows the defensive `if let Ok(handle) = ...` pattern you should use in production code.

## Input events

Pointer events (`PointerMoved`, `PointerPressed`, etc.) and keyboard events arrive through the normal `UiEvent` stream exactly as with any other widget. The tutorial's canvas section wires a complete drag-to-paint handler.

**Summary:** You choose `Canvas` for retained scenes or `CanvasSurface` for immediate pixel work. Combine either with ordinary native widgets. Always consult the tutorial for the current backend support matrix and ready-to-run code.

**Try it:** `cargo run --example gui_paint` and `cargo run --example mock_paint`; also `gui_widget_vulkan_canvas` (Windows/Linux only).

*Sources:* `apps/nrg-examples/examples/gui_paint.rs`, `apps/nrg-examples/examples/mock_paint.rs`, `docs/guides/tutorial.md#canvas`, `docs/screenshot-gallery.md`, `docs/quality/claim-evidence-ledger.md` (T-003), backlog B-120/B-632.
