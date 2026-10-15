# Chapter 31 — Case Study: A Photo Gallery

A photo gallery is the scale test: hundreds or thousands of items, thumbnails that
are expensive to produce, layout that must stay fluid while they arrive, and a
selection model users drive at speed. This case study covers how the gallery example
handles scale without ever blocking the UI thread — and what its design teaches about
the library's data and layout layers under pressure.

**In this chapter:**

- The gallery's user stories and the scale they imply (PRD).
- Thumbnail pipelines: decode off-thread, publish on-thread.
- Layout at scale: grids, wrapping, and the deferred-layout posture.
- Selection and navigation at speed.
- The estimated-cost discipline: lazy work, visible-first ordering.
- The headless twin and what scale means without pixels.

## Requirements first

![Photo gallery lighttable on Windows Win32](../../docs/screenshots/windows/apps/gui_photo_gallery.png)
![Photo gallery lighttable on macOS Cocoa](../../docs/screenshots/macos/apps/gui_photo_gallery.png)
![Photo gallery lighttable on Linux GTK4](../../docs/screenshots/linux/apps/gui_photo_gallery.png)
*Figure 31.1: The Photo Gallery example running across Windows Win32 (top), macOS Cocoa (middle), and Linux GTK4 (bottom) (gui_photo_gallery).* 

`docs/prds/prd-photo-gallery.md` defines the app the way the repository's other PRDs do —
user stories, UX design, architecture, delivery plan — and the user stories share one
theme: **browse a large local collection fluidly.** The scale numbers implied by
"large" drive every design decision below: a folder of a few thousand images, folders
that open before their thumbnails exist, filters and sorts applied over the whole
set, and selection that must feel instant regardless.

If you take one thing from this chapter, take the method: the PRD's stories are
translated into a *cost budget* (what may happen per frame, per item, per folder
open) before any code exists. Features that cannot fit the budget are redesigned,
not left to luck.

## Decode off-thread, publish on-thread

The single hard rule for an image app built on this library is also the one the
library makes easy to follow: **image decoding never happens on the UI thread**, and
the results reach widgets only through the queue.

The pipeline:

```text
scan folder (fast, metadata only)
        │
        ▼
queue of candidate images ──► worker pool (decode + downscale)
        │                              │
        │                              ▼  UiProxy posts
        │                     placeholders upgraded to thumbnails
        ▼
grid rows display: name + placeholder bitmap → thumbnail bitmap
```

Mechanics that matter:

- **Workers are plain threads** posting `TaskCommand`s through `UiProxy`
  (Chapter 15): `SetImageSource` for a file-backed image, or a materialized
  thumbnail delivered as pixels for a surface/canvas-backed cell. FIFO ordering
  means thumbnails attach in completion order; the UI thread never waits.
- **The queue is bounded (256).** A folder with 5,000 images will out-run the queue;
  the producer backs off (`TaskSendError::Full` is a signal, not a failure) and the
  app re-posts as the loop drains. This is the bounded-queue design paying for
  itself exactly where you would expect it to.
- **Cancellation is cooperative.** Navigating away from a folder flips a cancel
  flag; in-flight decodes finish and post (harmlessly, to items that may be gone —
  rejected commands are counted, not panicked), queued ones are dropped. The search
  flow in the file manager (Chapter 29) uses the identical shape; the gallery simply
  has more expensive units of work.
- **Visible-first ordering.** The model tracks which rows are on screen (from
  scroll/selection state and, where available, layout rectangles) and the worker
  queue is a priority queue: visible items first, then the rest. This is
  application-level scheduling — the library provides the transport, you provide the
  policy.

> **Honesty.** Thumbnails ride the example-level codec dependency
> (`image`, `default-features = false` with the formats named — the same boundary as
> Chapter 30). The library ships no decoders; the gallery is the demonstration of
> how an application builds a pipeline *around* that boundary.

## Layout at scale

Two layout facts shape the grid:

**The gallery fits a reusable grid to the live viewport.** The native example
measures the grid after `compute_layout`, then `fit_tile_grid` chooses the number
of columns and rows and resizes a fixed pool of tile widgets until the fit
stabilizes. Parent containers also need their own minimum dimensions: the sidebar
reserves its 210-pixel width so its fixed-size lists cannot overlap the gallery,
and the inspector's rating rows reserve 32 pixels of height so stacked button
rows remain distinct. The geometry regression test runs headlessly alongside the
utility showcase tours.

**Layout should lag the model, not block on it.** When a folder opens, the model
knows the item count immediately (names + metadata), while thumbnails arrive later.
The app's posture: lay out *placeholders* at full row count from the start; upgrade
content as thumbnails land. The user sees structure instantly and pixels shortly
after — the opposite of a spinner until decode finishes.

Two performance notes from Chapter 26 apply directly:

- The "idle frames cost nothing" rule keeps upgrades cheap: a thumbnail arriving
  changes one row's content; `Bindings`/dirty flags mean the other rows do no work.
- Batch the model load: building 2,000 rows is one `set_rows` write, not 2,000.

## Selection and navigation at speed

The gallery's selection behaviors are the data-widget contracts from Chapter 13 used
under load:

- **Identity by index in the widget, by key in the core.** Rows are positional;
  the core keeps a parallel `Vec<PhotoId>` (path-derived) so re-sorting and
  filtering never lose the user's place. Selection events map index → key at the
  boundary — the file manager's rule, reused because the failure modes are
  identical.
- **Keyboard flow.** Arrow-key navigation between cells, Enter/Space to open or
  toggle, and a persistent selection across scrolls; the focus model (Chapter 9)
  carries the keyboard path, and `Activated` covers the double-click affordance.
- **Multi-select for batch actions.** `set_selected_indices` plus
  `MultiSelectionChanged` (Chapter 13) drive batch metadata panels and batch
  operations — the twin tests the batch math without a pointer.

## The headless twin

`mock_photo_gallery.rs` runs the model through its scenarios with default features:
folder scans (including a synthetic 2,000-item folder — a size that would be tedious
to create on disk and instant in memory), filtering/sorting over the set, selection
and batch computations, and the placeholder-upgrade bookkeeping (simulating
thumbnail results as plain data posts). What it cannot test — decode time, pixel
quality, scroll smoothness under real compositing — belongs to the lane tiers, and
the example's manual smoke checklist says so rather than pretending.

The scale test's real value is measurable: the twin surfaces *algorithmic* mistakes
(accidentally quadratic filtering, per-item rebuild loops) that native-lane testing
would hide behind fast hardware.

## What the case study proves

1. **Scale is a pattern, not a feature.** Scan fast, decode off-thread, publish via
   the queue, lay out placeholders, upgrade in place, and schedule by visibility —
   all expressible with Part II's tools, none requiring library changes.
2. **The bounded queue is the pressure valve.** Under five thousand items, the
   design's limits are explicit and the failure mode (post refused) is a signal the
   app acts on, not a hang.
3. **Layout and content are separable concerns.** The engine places cells; the
   pipeline fills them; neither waits on the other — the fluidity users notice is
   this separation, doing its job.

## Summary

- The gallery is a scale study: PRD stories define both features and a cost budget
  before code.
- Decoding is off-thread; results arrive via the bounded `UiProxy` queue; visible-
  first scheduling is app policy; cancellation is cooperative flags.
- The native gallery refits a reusable tile pool to the live viewport; minimum
  dimensions on the sidebar and inspector rows keep adjacent controls separate.
- Selection: positional in the widget, keyed in the core; batch actions ride the
  multi-select contract.
- The twin tests scale behavior (2,000-item folders in memory) and surfaces
  algorithmic regressions that compute-fast hardware would hide.

## Try it

1. Run `cargo run --example mock_photo_gallery` and find the synthetic large-folder
   scenario. Time it; then add a second scan scenario with a different size and
   confirm the timing scales linearly (a slope test, Chapter 26's idea, in miniature).
2. Sketch the priority rule you would add for "visible-first" on your own screen,
   and identify where the policy would live (core) versus the transport (proxy).
3. Run `cargo test -p native-gui-examples --test showcase_utility_tours
   photo_gallery_layout_keeps_sidebar_and_rating_rows_separate` and inspect the
   parent-local geometry assertions. Then take the placeholder-upgrade pattern to
   a list you own: does it show structure before content?

*Sources:* `docs/prds/prd-photo-gallery.md`, `examples/gui_photo_gallery.rs`,
`examples/mock_photo_gallery.rs`, `Cargo.toml` (codec policy comment),
`docs/screenshot-gallery.md` (gallery captures).

**Next:** [Chapter 32 — Case Study: The WYSIWYG Builder](ch-32-wysiwyg-builder.md) →
