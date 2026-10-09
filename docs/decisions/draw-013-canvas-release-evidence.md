# DRAW-013 Contract: wxWidgets Migration Delivery and Canvas Release Evidence

- **Backlog row:** B-131 (DRAW-013), lane L6 (draw-design-d) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` ("Migration Guide Shape", "Acceptance Criteria For A General Drawing API", "External Evidence").
  - `docs/quality/test-plan.md` ("Canvas drawing conformance", L0–L4 test levels, performance gates).
  - `docs/quality/claim-evidence-ledger.md` (RBE-004 claim evidence policy).
  - `docs/reference/widget-reference.md` (Canvas current entry and legacy notes).
  - `docs/decisions/draw-009-canvas-damage-scheduling.md` (B-127: Damage, scheduling, and performance).
  - `docs/decisions/draw-010-target-independent-rendering.md` (B-128: Target-independent rendering and export).
  - `docs/decisions/draw-011-canvas-accessibility-semantics.md` (B-129: Canvas accessibility semantics).
  - `docs/decisions/draw-012-non-portable-rendering-extensions.md` (B-130: Explicitly non-portable rendering extensions).
  - `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs`, `apps/native-gui-examples/examples/common/wysiwyg_editor/editor_state.rs`.

---

## 1. Problem Statement & Scope

A significant motivation for `native-gui` is providing a modern, memory-safe, Rust-native alternative for desktop applications historically built on C++ frameworks such as wxWidgets, Qt, or MFC.

In wxWidgets, custom graphics are built around an immediate-mode paint callback (`EVT_PAINT`), device contexts (`wxDC`, `wxPaintDC`, `wxMemoryDC`, `wxAutoBufferedPaintDC`), and the newer 2D graphics engine (`wxGraphicsContext`). While familiar, the classic wxWidgets graphics architecture carries major liabilities in modern applications:
1. **Coupling paint context to OS event loops:** Code inside `OnPaint(wxPaintEvent&)` must immediately paint into an ephemeral, platform-specific DC. Missing the paint cycle, performing expensive allocations, or calling back into application business logic creates UI stutter and platform-dependent paint bugs.
2. **Hidden buffering and DPI inconsistencies:** Developers struggle with whether to use `wxPaintDC` or `wxAutoBufferedPaintDC` across platforms (Windows GDI was historically unbuffered, while GTK and macOS are natively double-buffered). Logical coordinate mapping differs between classic `wxDC` and `wxGraphicsContext`.
3. **Pervasive non-portable escapes:** Raw handles (`GetHDC()`, `GetGraphicsContext()`) and attempts to intercept paint events on standard controls (`wxButton`, `wxTextCtrl`) frequently break across OS updates.

`native-gui` adopts an **immutable retained scene architecture**:
- Applications construct drawing commands outside the OS paint loop using `CanvasRecorder`.
- Commands form an immutable, thread-safe `CanvasScene` submitted via `Ui::set_canvas_scene`.
- The native backend retains the scene and replays it automatically whenever the operating system exposes the window.
- Offscreen rendering, vector export, damage scheduling, accessibility, and native extensions are cleanly separated into dedicated, orthogonal subsystems.

This document establishes the comprehensive migration guide from wxWidgets, specifies seven canonical reference scenarios, details the migration of the WYSIWYG editor, and defines the definitive release evidence checklist required to close the parent Canvas program (B-118).

---

## 2. Source Audit — Baseline & Current Code State

| Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Canvas Widget** | `WidgetKind::Canvas`, `WidgetSpec.canvas_scene` | `crates/native-gui-core/src/widgets.rs` | Exists; stores legacy `CanvasScene` |
| **Legacy Canvas Primitives** | `CanvasPrimitive::{Rect, Line, Text, Image}` | `crates/native-gui-core/src/widgets.rs` | Pre-DRAW-002 legacy cut; integers and RGB only |
| **WYSIWYG Editor** | `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs` | `apps/native-gui-examples/examples/` | Uses legacy Canvas; GTK backend bakes in a white background and 8px dot grid |
| **Canvas Examples** | `gui_wysiwyg_editor`, `mock_wysiwyg_editor` | `apps/native-gui-examples/examples/` | **GAP**: No standalone `gui_widget_canvas` / `mock_widget_canvas` reference example pair |
| **Migration Guide** | Architecture spike only | `docs/spikes/` | **GAP**: No published migration guide for wxWidgets developers |
| **Screenshot Coverage** | Partial GTK captures | `docs/screenshots/` | **GAP**: No standardized multi-DPI Canvas screenshot suite across Win32, GTK, and Cocoa |
| **Release Checklist** | `docs/release-checklist.md` | `docs/` | Exists for crate releases; lacks Canvas-specific conformance criteria |

---

## 3. wxWidgets to `native-gui` Concept Mapping

```mermaid
flowchart LR
    subgraph wxWidgets [wxWidgets Paradigm]
        Evt[EVT_PAINT / OnPaint]
        DC[wxPaintDC / wxGraphicsContext]
        Ref[Refresh / RefreshRect]
        Mem[wxMemoryDC]
        Buf[wxAutoBufferedPaintDC]
        Raw[GetHDC / Native Handles]
    end

    subgraph NATIVE_GUI [native-gui Paradigm]
        Rec[CanvasRecorder]
        Scene[Immutable CanvasScene]
        UiSet[Ui::set_canvas_scene]
        Inv[Ui::invalidate_canvas / CanvasDamage]
        Off[render_scene_to_rgba / DRAW-010]
        AutoBuf[Automatic Native Double Buffering]
        Ext[Feature-Gated Extension Traits / DRAW-012]
    end

    Evt -->|Replace callback with scene build| Rec
    Rec -->|Produces| Scene
    Scene -->|Retained by| UiSet
    DC -->|Declarative commands| Rec
    Ref -->|Mark region dirty| Inv
    Mem -->|Offscreen raster target| Off
    Buf -->|Built-in backend invariant| AutoBuf
    Raw -->|Explicitly non-portable traits| Ext
```

### Detailed Concept Translation Table

| wxWidgets Concept | `native-gui` Equivalent | Architectural Difference & Rationale |
|---|---|---|
| `EVT_PAINT` / `OnPaint` | Event handlers update application model $\to$ `Ui::set_canvas_scene` | **No paint callback.** Application never paints directly during OS expose; backends replay retained scenes. |
| `wxPaintDC` | `CanvasRecorder` | Recorder produces an immutable command stream; does not hold live OS device handles. |
| `wxGraphicsContext` | `CanvasRecorder` | Standardizes on `f32` DIP geometry, anti-aliased paths, affine transforms, and RGBA colors. |
| `Refresh()` / `RefreshRect()` | `Ui::invalidate_canvas(id, CanvasDamage::Full)` / `CanvasDamage::Rect` | Requests repaint without modifying the retained scene; damage coalescing prevents paint flooding. |
| `wxAutoBufferedPaintDC` | *None (Implicit)* | All backends (Win32 GDI/D2D, GTK4 Cairo, Cocoa Core Graphics) are double-buffered by contract. |
| `wxMemoryDC` | `render_scene_to_rgba` (DRAW-010 / B-128) | Offscreen rendering uses a headless software rasterizer; does not depend on screen DC handles. |
| `wxFont` / `GetTextExtent` | `FontDescriptor` / `measure_text` (DRAW-008 / B-126) | Consistent text layout across screen and export targets without requiring an active paint context. |
| `wxAffineMatrix2D` | `CanvasRecorder::translate`, `scale`, `rotate` | Built-in state stack via `with_save(|rec| { ... })`. |
| `wxScrolledWindow` | Container scrolling or virtual canvas viewport | Canvas DIP coordinate space handles logical-to-physical mapping; panning uses affine transforms. |
| Overpainting standard controls | **Strictly Forbidden** | Controls must be native widgets; custom drawing belongs strictly on `WidgetKind::Canvas`. |
| `GetHDC()` / `cairo_t` escapes | Scoped extension traits (DRAW-012 / B-130) | Feature-gated (`CanvasDirect2dExt`, `CanvasCairoExt`); scoped borrowing with panic containment. |

### "Cannot Port Directly" Guidance

When migrating legacy wxWidgets C++ applications to Rust with `native-gui`, developers must avoid four common anti-patterns:

1. **Do not simulate immediate-mode drawing loops:** Do not call `set_canvas_scene` inside a high-frequency polling loop without state changes. Update scenes only when the underlying data, viewport, or interaction state actually changes.
2. **Do not paint over standard buttons or text inputs:** In wxWidgets, developers sometimes handled `wxEVT_PAINT` on a `wxButton` to draw custom icons or badges. In `native-gui`, standard controls are owned entirely by the native OS window manager. Use widget properties (tooltips, icons, labels) or create a custom drawn control on a `Canvas` with an explicit `CanvasSemantics` accessibility tree (B-129).
3. **Do not cache native device contexts:** Holding an `HDC` or `cairo_t` in a struct field across ticks is impossible in Rust and causes immediate memory safety violations.
4. **Do not use synchronous pixel queries (`GetPixel`):** Modern GPU-composited window managers pipeline draw commands. Querying pixel values on a live surface stalls rendering pipelines; compute hit-testing against geometric models, not rendered pixels.

---

## 4. The Seven Canonical Migration Scenarios

To prove the drawing API satisfies real-world migration needs, the implementation must deliver and verify seven canonical scenarios across Mock, Win32, GTK, and Cocoa:

### Scenario 1: Static Badge / Metric Panel
- **Use Case:** A dashboard tile displaying a rounded rectangle background, a colored status indicator, bold metric text, and an icon.
- **wxWidgets Equivalent:** A custom `wxPanel` handling `wxEVT_PAINT`, constructing `wxGraphicsContext`, drawing paths and text.
- **`native-gui` Implementation:**
  ```rust
  let mut rec = CanvasRecorder::new(Size::new(200.0, 100.0));
  rec.fill_rounded_rect(Rect::new(0.0, 0.0, 200.0, 100.0), 8.0, Color::from_rgb(245, 247, 250));
  rec.stroke_rounded_rect(Rect::new(0.0, 0.0, 200.0, 100.0), 8.0, 1.0, Color::from_rgb(220, 225, 230));
  rec.fill_circle(Point::new(24.0, 30.0), 6.0, Color::from_rgb(46, 204, 113));
  rec.draw_text("System Online", Point::new(38.0, 25.0), &title_font, Color::from_rgb(40, 40, 40));
  rec.draw_text("99.98% Uptime", Point::new(24.0, 65.0), &metric_font, Color::from_rgb(10, 10, 10));
  ui.set_canvas_scene(canvas_id, rec.finish())?;
  ```
- **Verification:** L2 reference pixel assertion; L3 native screenshot matches visual bounds.

### Scenario 2: Resizable Telemetry Chart / Timeline
- **Use Case:** A line graph that automatically scales to the window dimensions, rendering numeric axes, grid lines, and smooth data curves.
- **wxWidgets Equivalent:** `wxScrolledWindow` or `wxPanel` recalculating scale in `wxEVT_SIZE` and repainting in `wxEVT_PAINT`.
- **`native-gui` Implementation:** Application listens to `UiEvent::WindowResized`; recalculates chart layout using the new Canvas allocation; generates an updated `CanvasScene` matching the new dimensions.
- **Verification:** Continuous resize probe (L3) ensures zero unpainted bands or tearing.

### Scenario 3: Zoom & Pan Vector Diagram
- **Use Case:** An interactive CAD schematic or node graph supporting mouse wheel zoom and drag panning.
- **wxWidgets Equivalent:** Managing an affine transform matrix in `wxGraphicsContext::SetTransform` inside `OnPaint`.
- **`native-gui` Implementation:**
  ```rust
  let mut rec = CanvasRecorder::new(viewport_size);
  rec.with_save(|r| {
      r.translate(pan_offset.x, pan_offset.y);
      r.scale(zoom_factor, zoom_factor);
      draw_schematic_nodes(r, &document);
  });
  ui.set_canvas_scene(canvas_id, rec.finish())?;
  ```
- **Verification:** Pointer hit-testing correctly maps DIPs through the inverse transform matrix; coordinates remain consistent across DPI scales.

### Scenario 4: High-Frequency Animation with Coalesced Damage
- **Use Case:** A real-time audio VU meter or moving oscilloscope waveform updating at 60 Hz.
- **wxWidgets Equivalent:** Timer calling `RefreshRect()` with dirty bounds.
- **`native-gui` Implementation:** Utilizes DRAW-009 damage contract:
  ```rust
  ui.set_canvas_scene_with_damage(canvas_id, new_meter_scene, CanvasDamage::Rect(meter_bar_bounds))?;
  ```
- **Verification:** Meets DRAW-009 performance budget (< 1% CPU utilization on 60 Hz 1% damage updates; zero event starvation).

### Scenario 5: Offscreen Bitmap Generation & PNG Export
- **Use Case:** Exporting a rendered diagram as a high-resolution PNG image or generating clipboard bitmaps.
- **wxWidgets Equivalent:** Allocating `wxBitmap`, binding to `wxMemoryDC`, painting, and saving with `wxImage::SaveFile`.
- **`native-gui` Implementation:** Consumes DRAW-010 (`draw_document` pattern):
  ```rust
  let scene = draw_document(&document, export_size);
  let png_bytes = export_scene_to_png(&scene, 2.0)?; // Export at 2x resolution
  std::fs::write("export.png", png_bytes)?;
  ```
- **Verification:** Headless test asserts byte-for-byte deterministic PNG output in CI without a display server.

### Scenario 6: Paginated Print & PDF Vector Export
- **Use Case:** Sending a multi-page drawing document to a physical printer or saving as a vector PDF.
- **wxWidgets Equivalent:** `wxPrintout` with `wxPrinterDC`.
- **`native-gui` Implementation:** Consumes DRAW-010 / CAP-017 print adapter: document logic emits paginated `CanvasScene`s directly to the OS printing subsystem.
- **Verification:** L0 compile gate passes without printer headers; vector output validated against schema.

### Scenario 7: Fully Accessible Custom Drawn Control
- **Use Case:** A custom interactive circular gauge or color picker widget drawn on a Canvas that blind and keyboard users can navigate.
- **wxWidgets Equivalent:** `wxAccessible` (rarely implemented due to extreme platform complexity).
- **`native-gui` Implementation:** Consumes DRAW-011:
  - Supplies `CanvasSemantics` with a `Slider` role, value range (0.0 to 100.0), and label "Volume".
  - Sighted users drag with mouse; screen-reader users adjust via `CanvasSemanticAction::Increment` / `Decrement`.
- **Verification:** L4 screen-reader smoke on Windows Narrator and macOS VoiceOver.

---

## 5. WYSIWYG Editor Migration Architecture

The initial implementation of `Canvas` in `native-gui` was built specifically to support the WYSIWYG editor prototype (`apps/native-gui-examples/examples/gui_wysiwyg_editor.rs`). This first cut introduced several design flaws:
- The Linux GTK backend (`crates/native-gui-gtk/src/lib.rs`) hard-coded an 8 px dot grid and an opaque white background directly into its C/Cairo drawing routine.
- Integer coordinates and RGB-only colors forced the editor to store separate floating-point metadata.

### Migration Plan for `gui_wysiwyg_editor`:

1. **Purge Backend Presentation Policy:**
   - Remove all hard-coded grid, background, and handle drawing logic from `linux_gtk.rs`, `windows_win32.rs`, and `macos_cocoa.rs`. The backend canvas must be a completely neutral, transparent surface by default.
2. **Lift Grid & Chrome into Application Display List:**
   - `apps/native-gui-examples/examples/common/wysiwyg_editor/` updates its renderer:
     - Clear background with `rec.clear(theme_background_color)`.
     - Draw dot grid via application loops over `rec.fill_circle(..., 1.0, grid_color)`.
     - Draw selection marquees, alignment guidelines, and resize handles as standard `CanvasScene` primitives.
3. **Adopt Modern Geometry & RGBA:**
   - Migrate node bounding boxes to `Rect` (`f32`) and colors to `Rgba8`.
4. **Wire Virtual Accessibility:**
   - Publish `CanvasSemantics` for the canvas nodes so the palette-placed widgets are announced by assistive technology.

---

## 6. Reference Documentation & API Sync Plan

Prior to closing the Canvas program, the following canonical documentation files must be synchronized:

1. **`docs/reference/widget-reference.md`:**
   - Replace the legacy integer `CanvasScene` section with the modern `CanvasRecorder`, `CanvasScene`, `CanvasDamage`, and `CanvasSemantics` APIs.
   - Document supported primitives, line styles, affine transforms, clipping, and font specifications.
   - List explicit capability identifiers (`"canvas_damage"`, `"canvas_semantics"`, `"canvas_vello"`).
2. **`README.md`:**
   - Update the widget feature matrix: mark `Canvas` as fully supported across Mock, Linux GTK4, Windows Win32, and macOS Cocoa.
   - Update example table to include `gui_widget_canvas` / `mock_widget_canvas`.
3. **`docs/quality/claim-evidence-ledger.md`:**
   - Append ledger rows for `Canvas` general drawing, damage scheduling, accessibility, and offscreen export, backed by L1–L4 evidence paths.
4. **`book/` (*The Native Contract*):**
   - Update Chapter 14 ("Drawing and Custom Graphics"): author sections on retained display lists, the wxWidgets migration path, coordinate spaces, and performance best practices.
   - Append entry to `book/meta/polish-log.md` and refresh page counts in `book/meta/OUTLINE.md`.

---

## 7. Reference Example Specification: `gui_widget_canvas` & `mock_widget_canvas`

The drawing API must provide a standalone reference example pair in `apps/native-gui-examples/examples/`:

### 1. Backend-Agnostic Core (`apps/native-gui-examples/examples/common/canvas_demo.rs`)
- Maintains a demo model containing:
  - Vector shapes (rectangles, circles, custom beziers).
  - Dynamic telemetry wave with configurable speed and amplitude.
  - Interactive diagram nodes draggable with the mouse.
  - Static badge panel.
- Exposes pure functions:
  - `build_scene(model: &DemoModel, size: Size) -> CanvasScene`
  - `build_semantics(model: &DemoModel, size: Size) -> CanvasSemantics`
  - `handle_pointer_down`, `handle_pointer_move`, `handle_pointer_up`

### 2. Native Entry Point (`apps/native-gui-examples/examples/gui_widget_canvas.rs`)
- Standalone executable compiling across `windows-backend`, `gtk-backend`, and `cocoa-backend`.
- Displays the canvas demo alongside controls to toggle damage visualization, adjust zoom/pan, and pause animation.
- Compiles with zero backend feature warnings.

### 3. Headless Verification Walkthrough (`apps/native-gui-examples/examples/mock_widget_canvas.rs`)
- Runs headlessly using `MockBackend`.
- Executes 25+ automated scenarios:
  - Scene creation and submission.
  - Viewport resize event handling.
  - Damage invalidation and coalescing.
  - Pointer interaction and drag state transitions.
  - Virtual accessibility tree inspection and action injection.
  - Offscreen PNG rasterization assertion.

---

## 8. Release Evidence & Verification Matrix

In accordance with `docs/quality/testing-matrix.md` and `docs/quality/test-plan.md`, the Canvas release must establish verifiable artifacts across all five testing levels:

```mermaid
flowchart TD
    subgraph Evidence [Canvas Release Evidence Requirements]
        L0[L0: Multi-Target Type Check\nDefault, Win32, GTK4, Cocoa]
        L1[L1: Model & Invariants\nRecorder Lowering, Fuzzing, Bounds]
        L2[L2: Mock & Reference Pixels\nMonotonic Revisions, 1x/1.25x/2x PNGs]
        L3[L3: Real Native Lifecycle\nPaint, Expose, Resize, Damage, DPI]
        L4[L4: Multi-Scale Visual Gallery & AT\nWindows, Linux, macOS Captures]
    end

    L0 --> Gate[Release Gate Approval]
    L1 --> Gate
    L2 --> Gate
    L3 --> Gate
    L4 --> Gate
```

### Required Test Artifacts

| Level | Platform | Required Artifact | Verification Command / Gate |
|---|---|---|---|
| **L0** | All | Clean build of library and examples across all targets | `cargo check --examples`<br>`cargo check --lib --features gtk-backend`<br>`cargo check --lib --features windows-backend`<br>`cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` |
| **L1** | Headless | Unit, property, and fuzz suites passing | `cargo test --lib canvas` |
| **L2** | Headless | Mock revision tracking and software rasterizer pixel suite | `cargo test --test canvas_reference_pixels`<br>`cargo run --example mock_widget_canvas` |
| **L3** | Win32 | Native lifecycle and paint evidence | `cargo test --features windows-backend --test win32_canvas_lifecycle` |
| **L3** | Linux | GTK4 native lifecycle and Xvfb draw evidence | `bash scripts/run_widget_examples_headless.sh` |
| **L3** | macOS | Cocoa native lifecycle and display evidence | macOS lane CI or manual runner |
| **L4** | Visual | Multi-scale screenshots (100%, 125%/150%, 200%) | `docs/screenshots/{windows,linux,macos}/widgets/gui_widget_canvas.png` |
| **L4** | A11y | Virtual tree verification under screen reader | Windows Narrator / Linux Orca / macOS VoiceOver verification checklist |

---

## 9. Canvas Program Release Checklist

Before marking epic **B-118** closed and publishing GA for Canvas, the release owner must verify every item:

- [ ] **Architecture & Design:** All child decision documents (DRAW-001 through DRAW-013) landed and approved in `docs/decisions/`.
- [ ] **Model & Recorder:** `CanvasRecorder` builds immutable `CanvasScene` with `f32` geometry, paths, transforms, clipping, and RGBA colors.
- [ ] **Native Lifecycle Parity:** Win32 (Direct2D/GDI), GTK4 (Cairo), and Cocoa (Core Graphics) pass L3 native lifecycle tests without panics.
- [ ] **No Silent Failures:** Unsupported commands and native failures return structured `GuiError`s; zero silent no-ops.
- [ ] **Damage & Scheduling:** `CanvasDamage` and `invalidate_canvas` coalescing verified; 60 Hz 1% damage budget passes.
- [ ] **Offscreen & Export:** `render_scene_to_rgba` and `export_scene_to_png` verified deterministic in headless CI.
- [ ] **Accessibility:** `CanvasSemantics` virtual child hierarchy passes L4 assistive inspection.
- [ ] **Native Extensions:** Feature-gated extension traits (`CanvasDirect2dExt`, `CanvasCairoExt`, `CanvasCoreGraphicsExt`) isolated behind scoped closures.
- [ ] **WYSIWYG Modernized:** `gui_wysiwyg_editor` migrated to portable primitives; backend dot-grid hacks removed.
- [ ] **Reference Example Pair:** `gui_widget_canvas` and `mock_widget_canvas` landed and added to runner scripts.
- [ ] **Screenshot Baseline:** Captures on Windows, Linux, and macOS published in `docs/screenshot-gallery.md` and blessed.
- [ ] **Documentation Complete:** `docs/reference/widget-reference.md`, `README.md`, `docs/quality/claim-evidence-ledger.md`, and `book/` updated.
- [ ] **Hygiene Checks Green:** `python scripts/check_backlog.py`, `python scripts/check_mojibake.py`, `python scripts/check_book.py`, `python scripts/check_claims.py` all exit 0.
