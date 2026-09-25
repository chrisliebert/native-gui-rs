# Chapter 30 — Case Study: A Paint App

A paint program is the classic boundary test for a native-controls library: the
application chrome is ordinary GUI, but the canvas is anything but ordinary. This
case study covers how the paint example divides the world — widgets for tools and
panels, canvas for the document — and how the split maps onto the library's drawing
APIs (`CanvasScene`, `CanvasSurface`), the pixel pipeline, and a policy decision
worth understanding before you adopt: **codecs live in the example, never in the
library.**

**In this chapter:**

- The tool/document split and why it mirrors the architecture.
- The two pixel paths: committed raster vs in-progress scene.
- The codec boundary: `image` as a dev-dependency, and why.
- The headless twin: drawing scenarios without a display.
- Undo/redo and coalescing as core concerns.
- What the case study proves about the canvas contract.

## The shape

![Paint case study on Windows](../../docs/screenshots/windows/apps/gui_paint.png)
*Figure 30.1: The Paint application on Windows Win32, with native tool controls around its Canvas (gui_paint).* 

```text
examples/common/…             the document model and tool state (pure Rust)
examples/gui_paint.rs         native shell: toolbar, canvas, status
examples/mock_paint.rs        headless walkthrough of the model
docs/prds/prd-paint-app.md         user stories, tool/UX specification, engine architecture
```

The PRD frames the deliverables the same way the other case studies do: tools and
UX first, engine architecture second, acceptance criteria last. The GUI shell owns
*chrome* — tool selection (buttons, radio groups, sliders for size), color controls,
status feedback — while the document (strokes, layers-if-any, selection, undo
history) lives in the core.

## Two pixel paths, one canvas

Paint's central design question is "where do pixels live at each moment," and the
library's answer maps onto its two canvas APIs (Chapter 14):

**In-progress input → the retained scene.** While a stroke is being drawn — pointer
down, moving, not yet committed — the live geometry is a `CanvasScene` updated per
pointer event. Reasons: scenes are cheap to replace, they compose with the
selection overlay (the frame and handles drawn as primitives), and they are the one
path that renders identically across lanes.

```rust
// Sketch: stroke in progress (simplified)
UiEvent::PointerMove { x, y, .. } => {
    tool.extend_stroke((x, y));                 // core: pure state update
    ui.set_canvas_scene(canvas, tool.preview_scene())?;   // presentation refresh
}
UiEvent::PointerUp { .. } => {
    tool.commit_stroke();                       // core: pushes undo command
    ui.set_canvas_surface(canvas, tool.render_surface())?;  // committed pixels
    ui.set_canvas_scene(canvas, tool.overlay_scene())?;     // overlay only
}
```

**Committed document → the raster surface.** The document is pixels; the committed
image is a `CanvasSurface` (row-major RGBA8, `Arc`-shared so handing it to the spec
and the backend is a refcount bump). The scene stays on top for overlay UI — the
selection frame, the cursor preview — so one canvas carries both layers cleanly.

This "surface under, scene over" composition is the paint example's most reusable
idea. It is also where the honesty notes from Chapter 14 become practical: a lane
that cannot paint surfaces refuses loudly on the surface call, and you decide
whether that lane gets a degraded experience or no canvas support at all — *before*
shipping, not after.

> **Platform note.** Surface handling goes through each lane's native pixel path —
> GTK composites through its drawing model, Win32 through GDI/DIB. The shared
> promise is the buffer contract (validated dimensions and length, clipped, under
> the scene); the exact compositing quality (resampling, alpha semantics at edges)
> belongs to the lane and the platform, and visual review (Chapter 25) is how you
> check it per platform.

## The codec boundary

Paint needs to load and save PNG/JPEG/… — and the library does not ship a single
codec. That is a deliberate architectural line, visible in the manifest's comment:

```toml
# Paint engine and (planned) photo-gallery thumbnails: example-level codec
# dependency only; the library itself stays codec-free. See docs/prds/prd-paint-app.md.
image = { version = "0.25", default-features = false, features = [...] }
```

The reasoning generalizes to every dependency decision in a GUI library:

- **The library's job is the contract and the composition, not the file formats.**
  A `CanvasSurface` is pixels; turning bytes into pixels is an application concern
  with its own security surface (malformed files!), update cadence, and license
  posture.
- **Examples may take dependencies the library refuses.** The example demonstrates
  the integration; adopters choose their own codec stack without inheriting one.
- **The boundary is stated where it lives** — a comment in `Cargo.toml` and a
  section in the PRD, so nobody re-litigates it from scratch.

If you build an image-heavy app on this library, expect to own your codec layer.
That is not a gap; it is a division of responsibility with a rationale.

## The headless twin

`mock_paint.rs` proves the case study's version of the repository rule: **the
interesting logic is not the pixels.** Its scenarios exercise the document model
through the same operations the shell performs — stroke extend/commit, undo/redo
with history rules, tool parameter changes, save/load round trips through the
example's codec layer — all with default features, no display. Pixel *rendering* is
not proven there (that is L3/L4 evidence, Chapters 24–25), but pixel **behavior** —
what the model believes the document is — is proven everywhere, cheaply.

Two testing patterns from the paint core are worth naming:

- **Undo/redo as commands.** Committed edits push invertible commands; the twin
  asserts invertibility directly (apply → assert changed → invert → assert restored).
  This is the same command discipline the WYSIWYG builder formalizes (Chapter 32);
  paint gets a simpler version because strokes are the only edit kind.
- **Coalescing in the core.** High-frequency pointer moves must not each become an
  undo step; the stroke is one command per commit. The identical gesture-coalescing
  requirement appears in the builder's command history — two applications needing
  the same rule is how the project knows the rule is real.

## What the case study proves

1. **The canvas contract holds for a real editor.** Retained scene + raster surface
   + pointer events cover: tool previews, committed content, overlays, hit-testing,
   and export — the PRD's engine requirements — without touching a lane's internals
   from application code.
2. **The architecture survives a pixel-dominated app.** The UI thread never blocks
   on codecs for small images; large operations belong in the proxy-command pattern
   (Chapter 15), and the example's structure leaves room for that without a rewrite.
3. **Honesty scales to drawing.** Lane limits (GDI scene images, surface support)
   are known, typed, and designed around — not discovered in bug reports.

## Summary

- Paint splits chrome (widgets) from document (core), with the canvas composing a
  raster `CanvasSurface` under a retained `CanvasScene` overlay.
- In-progress strokes are scene updates; commits land in the surface; overlays stay
  in the scene — "surface under, scene over."
- Codecs are example-level by policy (`Cargo.toml` comment + PRD); the library
  stays dependency-light, adopters own their format stack.
- The headless twin tests document behavior — strokes, undo invertibility,
  coalescing — not pixels; visual evidence comes from the lane tiers.
- The app reuses repository patterns (commands, coalescing, typed refusals) rather
  than inventing its own; the builder case study will generalize them.

## Try it

1. Run `cargo run --example mock_paint` and read the scenarios; then run the GUI
   example with your lane feature and draw a stroke. Watch how the preview (scene)
   becomes committed (surface) on release.
2. Read the PRD's engine section and list every requirement; mark each as
   scene/surface/core/other. The mapping is the app's architecture in one table.
3. Add a minimal "line tool" to the core (two points, commit) with twin scenarios
   including undo — without touching the canvas APIs. If your change needs a GUI
   tweak to test, the core boundary has leaked; find the leak.

*Sources:* `docs/prds/prd-paint-app.md`, `examples/gui_paint.rs`,
`examples/mock_paint.rs`, `Cargo.toml` (codec policy comment),
`docs/design/canvas-api-rfc.md`.

**Next:** [Chapter 31 — Case Study: A Photo Gallery](ch-31-photo-gallery.md) →
