# Chapter 31 — Case Study: A Photo Gallery

![Chapter 31 Illustration](../media/ch31-1792464280802-fbd74611.jpg)

> **The Gallery of Truth**  
> *In the pouring rain outside a classical civic hall, an impassioned confrontation erupts across the wet cobbles. A sister in a dark habit holding a document faces a furious magistrate who clutches a legal tome marked "31". Scattered between them across the stones lie photographic portraits and case files, their stark monochrome images capturing incontrovertible proof that defies denial.*
>
> **The Engineering Reality**  
> Photographs are evidence: you either have the picture or you do not. A gallery app has to show thousands of them without making the user wait. This chapter follows the gallery example as it turns images into thumbnails on background threads, saves them to a disk cache, places tiles before the pictures arrive, and keeps selection instant, all without ever blocking the thread that runs the window.

Open a folder with three thousand vacation photos. Each one is a big file, and
turning it into a small thumbnail (decoding it) takes real time. If the app decoded
them one by one before showing anything, you would stare at a frozen window. If it
decoded them all at once, it could run out of memory.

A photo gallery is the scale test. There are hundreds or thousands of items, the
thumbnails are expensive to make, the layout has to stay smooth while they arrive,
and people click and arrow through the selection fast. All of the window's work
happens on one thread, the **UI thread**; if anything slow runs there, the window
freezes. This case study shows how the gallery example handles scale without ever
blocking that thread, and what its design teaches about the library's data and
layout layers under pressure.

**In this chapter:**

- The gallery's user stories and the scale they imply (PRD).
- Thumbnail pipelines: decode off-thread, publish on-thread.
- Layout at scale: grids, wrapping, and the deferred-layout posture.
- Selection and navigation at speed.
- The estimated-cost discipline: lazy work, visible-first ordering.
- The headless twin and what scale means without pixels.

## Requirements first

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Photo gallery lighttable on Windows Win32](../../docs/screenshots/windows/apps/gui_photo_gallery.png)](../../docs/screenshots/windows/apps/gui_photo_gallery.png)<br><sub>Win32 Native</sub> | [![Photo gallery lighttable on macOS Cocoa](../../docs/screenshots/macos/apps/gui_photo_gallery.png)](../../docs/screenshots/macos/apps/gui_photo_gallery.png)<br><sub>Cocoa AppKit</sub> | [![Photo gallery lighttable on Linux GTK4](../../docs/screenshots/linux/apps/gui_photo_gallery.png)](../../docs/screenshots/linux/apps/gui_photo_gallery.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 31.1: The Photo Gallery example running across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_photo_gallery).* 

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

```mermaid
flowchart TD
    SCAN["Folder Scanner<br/>(Fast filesystem metadata only)"] --> QUEUE["Candidate Image Queue<br/>(FIFO Channel, Bounded 256)"]
    SCAN --> GRID_LAYOUT["Immediate Grid Layout<br/>(Lightweight tile placeholders allocated instantly)"]
    
    subgraph WORKERS ["Background ThumbnailPool (image crate)"]
        W1["Worker Thread 1<br/>Decode & Downscale"]
        W2["Worker Thread 2<br/>Decode & Downscale"]
        DISK_CACHE[("Disk Thumbnail Cache<br/>(Fast cache hits)")]
    end

    QUEUE --> WORKERS
    WORKERS --> DISK_CACHE
    WORKERS -->|Generation Token Valid| PROXY["UiProxy Command Channel<br/>(Thread-safe wake hook)"]
    WORKERS -.->|Folder Generation Stale| DROP["Drop Obsolete Decode"]

    PROXY -->|ui.set_image_source| TILES["Tile Grid Display<br/>(Smoothly upgrade placeholder bitmap to thumbnail)"]
    GRID_LAYOUT -.-> TILES
```
*Figure 31.2: Asynchronous Photo Gallery Pipeline: folder metadata scan, FIFO thumbnail worker pool, generation-token cancellation, and non-blocking UiProxy tile upgrading.*

Mechanics that matter:

- **Workers run in a background pool** (`ThumbnailPool` in `apps/native-gui-examples/examples/common/photo_gallery/thumbs.rs`)
  pulling jobs from a FIFO channel. Decoded thumbnails are cached to disk and results
  signal the UI thread via `proxy.progress`, which updates tile widgets with
  `ui.set_image_source(tile, &thumb_path)`.
- **Command queue and generations.** The `UiProxy` command channel has a bounded capacity
  (256), while thumbnail decode jobs track a generation token to drop stale work when navigating
  folders.
- **Cancellation is cooperative.** Navigating away increments the folder generation token;
  worker threads complete active decodes but discard stale-generation results, preventing
  outdated thumbnails from overwriting current views.
- **Tile management.** The model calculates visible grid layout via `fit_tile_grid`,
  requesting thumbnails for on-screen cells as layout stabilizes.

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

The gallery and inspector sit in a horizontal `SplitPane`, initially giving the
gallery 72% of the content width. Across native desktop backends (Win32, GTK4,
Cocoa), dragging the divider emits `UiEvent::SplitPaneMoved`; the example turns
the new position into a width ratio and refits the grid. Rows keep a minimum height but no fixed width, and tiles grow
to fill each row, so narrowing the gallery changes the column count without
leaving oversized gaps between thumbnail rows. The inspector has a minimum width
of 190 pixels and expands as the divider moves.

> **Honesty.** The fit is not right in every case yet. A November 2026 exercise on
> GTK4 opened a nine-photo folder whose status line read "9 photos · 9 shown" while
> only seven tiles were drawn, the last one stretched and cropped; a corrupt PNG and
> an empty JPEG in the same folder got no tile and no error message. Backlog row
> `B-1473` tracks both problems. Until it closes, treat the status count, not the
> tile grid, as the source of truth, and test your own gallery with broken files.

**Layout should lag the model, not block on it.** When a folder opens, the model
knows the item count immediately (names + metadata), while thumbnails arrive later.
The app's posture: lay out *placeholders* at full row count from the start; upgrade
content as thumbnails land. The user sees structure instantly and pixels shortly
after — the opposite of a spinner until decode finishes.

Two performance notes from Chapter 26 apply directly:

- The "idle frames cost nothing" rule keeps upgrades cheap: a thumbnail arriving
  changes one row's content; `Bindings`/dirty flags mean the other rows do no work.
- Batch the model load: building rows is one `set_rows_keyed` write rather than individual mutations.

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
- **Single selection with clear key identity.** In v1, the model maintains a single
  selected item (`Option<PhotoId>`), keeping selection unambiguous during rapid folder
  filtering. Multi-selection batch actions remain a documented future roadmap extension.

## The headless twin

`mock_photo_gallery.rs` runs the model through 16 distinct scenarios with default features:
folder scans, filtering and sorting across the photo catalog, selection state transitions,
and the placeholder-upgrade bookkeeping (simulating thumbnail results as plain data posts).
What it cannot test — decode time, pixel quality, scroll smoothness under real compositing —
belongs to the lane tiers, and the example's manual smoke checklist says so rather than pretending.

The scale test's real value is measurable: the twin surfaces *algorithmic* mistakes
(accidentally quadratic filtering, per-item rebuild loops) that native-lane testing
would hide behind fast hardware.

## What the case study proves

1. **Scale is a pattern, not a feature.** Scan fast, decode off-thread, publish via
   the queue, lay out placeholders, upgrade in place, and schedule by visibility —
   all expressible with Part II's tools, none requiring library changes.
2. **The bounded queue is the pressure valve.** The `UiProxy` buffer capacity and
   cooperative generation tokens ensure that massive collections do not overwhelm the UI thread.
3. **Layout and content are separable concerns.** The engine places cells; the
   pipeline fills them; neither waits on the other — the fluidity users notice is
   this separation, doing its job.

## Summary

- The gallery is a study in scale. Its PRD stories set both the features and a cost
  budget before any code was written.
- Thumbnails are decoded by a pool of worker threads, never on the UI thread. Results
  come back through the `UiProxy` channel, and each folder visit gets a generation
  number, so a thumbnail from a folder you already left is simply thrown away.
- The native gallery refits a reusable tile pool to the live viewport; minimum
  dimensions on the sidebar and inspector rows keep adjacent controls separate.
  Its draggable split gives the inspector more room on demand, while divider
  events refit the tile grid and preserve compact thumbnail rows.
- Selection is single-selection positional in the widget and keyed in the core;
  rows update via `set_rows_keyed`.
- The twin runs 16 headless scenarios. It catches code that has quietly become
  slower in principle, the kind of regression a fast computer would hide.

## Try it

1. Run `cargo run --example mock_photo_gallery` and inspect the 16 headless scenarios
   exercising folder scanning, filtering, and selection.
2. Trace the generation token in `apps/native-gui-examples/examples/common/photo_gallery/thumbs.rs` and observe how
   cancelled or out-of-date thumbnail decodes are discarded before reaching the UI thread.
3. Run `cargo test -p native-gui-examples --test showcase_utility_tours
   photo_gallery_layout_keeps_sidebar_and_rating_rows_separate` and inspect the
   parent-local geometry assertions. Then take the placeholder-upgrade pattern to
   a list you own: does it show structure before content?

*Sources:* `docs/prds/prd-photo-gallery.md`, `apps/native-gui-examples/examples/gui_photo_gallery.rs`,
`apps/native-gui-examples/examples/mock_photo_gallery.rs`, `Cargo.toml` (codec policy comment),
`docs/screenshot-gallery.md` (gallery captures).

**Next:** [Chapter 32 — Case Study: The WYSIWYG Builder](ch-32-wysiwyg-builder.md) →
