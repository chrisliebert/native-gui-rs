# CAP-026 Decision: Screen, Window, and Region Capture Contract

- **Backlog row:** B-277 (`CAP-026`), Lane L4 (`design-screen-capture`) of Wave 24 concurrent backlog dispatch (2026-10-01).
- **Status:** **Accepted Normative Design Contract** — Ready for implementation across Mock, Win32, GTK4, and Cocoa.
- **Date:** 2026-10-01
- **Author:** Antigravity (cli-dispatch L4 design-screen-capture)
- **Sources consulted:**
  - `docs/audits/qt-sample-audit.md` (QScreen::grabWindow, region snapshotting).
  - `docs/audits/gtk-sample-audit.md` (GNOME Screenshot, Wayland portal restrictions).
  - `crates/native-gui-core/src/ui.rs` (`Ui::set_canvas_surface`, `CanvasSurface`).
  - `docs/reference/widget-reference.md` (Image resources and surface export).

---

## 1. Executive Summary

This decision contract defines the normative data structures, security/permission posture, platform substrate
mappings, and capability boundaries for **Screen, Window, and Region Capture** (`CAP-026`).

### Key Decisions

1. **`CaptureTarget` & `CapturedImage` Abstractions:**
   Supports targeting a specific `Window`, `Widget`, `DisplayRegion(Rect)`, or the `PrimaryDisplay`.
   Output is returned as an immutable, reference-counted `CapturedImage` container providing direct
   RGBA8 buffer access, PNG encoding, and conversion to `CanvasSurface`.
2. **Platform Capture Boundaries & Wayland Portal Honesty:**
   - **Win32:** In-process window/widget capture uses `PrintWindow` with `PW_RENDERFULLCONTENT`. Full screen
     uses GDI `BitBlt` from `GetDesktopWindow()`.
   - **GTK4:** In-process window/widget capture uses `GtkWidgetPaintable` snapshots into Cairo surfaces.
     Cross-process / whole-desktop capture under Wayland requires `xdg-desktop-portal-gnome` user permission;
     desktop-wide capture under Wayland without a portal returns typed refusal `UnsupportedCapability("wayland_screen_capture")`.
   - **Cocoa:** In-process window capture uses `[window.contentView cacheDisplayInRect:toBitmapImageRep:]`.
     Desktop capture uses `ScreenCaptureKit` (macOS 12.3+) or `CGWindowListCreateImage`, mapping TCC permission prompts.
   - **Mock:** Reference synthetic test pattern oracle (checkerboard/color bars) for headless testing.
3. **Conformance Test Suite:** 15 comprehensive conformance scenarios (`SCR-001` through `SCR-015`).

---

## 2. Core Domain Model & Public API

```rust
/// Target for a screen capture operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureTarget {
    /// Captures the specified top-level window client area.
    Window(WidgetId),
    /// Captures a specific child widget within its parent window.
    Widget(WidgetId),
    /// Captures an arbitrary screen region in logical DIPs.
    DisplayRegion(Rect),
    /// Captures the primary display desktop.
    PrimaryDisplay,
}

/// Options controlling capture fidelity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureOptions {
    /// Whether to include the mouse cursor if within the captured bounds.
    pub include_cursor: bool,
    /// Whether to preserve window decoration shadows.
    pub include_decorations: bool,
}
```

### Public API on `Ui<B>`

```rust
impl<B: Backend> Ui<B> {
    /// Captures the requested target into an in-memory RGBA8 image.
    pub fn capture(&self, target: CaptureTarget, options: CaptureOptions) -> GuiResult<CapturedImage>;
}
```

---

## 3. Conformance Test Suite (SCR-001..015)

| ID | Title | Verification Condition |
|---|---|---|
| `SCR-001` | Window Capture Size | Captured image dimensions match window client rect. |
| `SCR-002` | Widget Capture Bounds | Capturing a child widget yields image matching widget allocation. |
| `SCR-003` | Mock Synthetic Pattern | Mock backend produces deterministic test pattern with non-zero pixels. |
| `SCR-004` | Non-Existent Window Error | Capturing invalid `WidgetId` returns `Err(WidgetNotFound)`. |
| `SCR-005` | CanvasSurface Conversion | `CapturedImage::to_canvas_surface()` yields valid renderable surface. |
| `SCR-006` | PNG Encoding Round-Trip | `CapturedImage::to_png_bytes()` produces valid PNG header. |
| `SCR-007` | Win32 PrintWindow Path | Win32 asserts `PrintWindow` with `PW_RENDERFULLCONTENT`. |
| `SCR-008` | Win32 BitBlt Desktop Path | Desktop capture on Win32 executes GDI `BitBlt`. |
| `SCR-009` | GTK WidgetPaintable Snapshot | GTK widget capture executes `gtk_widget_paintable_new`. |
| `SCR-010` | GTK Wayland Portal Refusal | Wayland whole-screen capture returns `Err(UnsupportedCapability)`. |
| `SCR-011` | Cocoa CacheDisplay Snapshot | Cocoa window capture calls `cacheDisplayInRect:`. |
| `SCR-012` | Zero-Size Region Rejection | Region with width=0 or height=0 returns `Err(InvalidParameter)`. |
| `SCR-013` | RGBA Channel Memory Layout | Raw buffer adheres to tightly packed 4-byte RGBA8 layout. |
| `SCR-014` | Thread Safety & Borrowing | Capturing reads immutable `Ui` state without mutating layout. |
| `SCR-015` | Pre-Dispatch Invariant | In-flight captures do not interleave with event queue draining. |
