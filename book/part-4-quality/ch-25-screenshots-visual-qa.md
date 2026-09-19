# Chapter 25 — Screenshots and Visual QA

Automated tests cannot tell you that a button is the wrong shade, that a layout
clipped a label, or that a theme looks broken. For a native-controls library, pixels
are a first-class output, and the project treats them that way: every widget example
can be captured per platform, every capture is tracked in a manifest, the gallery is
generated from the manifest, and the whole pipeline is verified by script. This
chapter covers the capture system, the manifest contract, the gallery, and the
human review process that closes the loop.

**In this chapter:**

- The capture pipeline: script → PNGs → manifest.
- The manifest contract and the verifying script.
- The gallery document and the examples index, and how they are generated.
- Cross-platform capture: Windows, Linux, macOS, and the planned mobile lanes.
- The human review loop (the `gallery-review` workflow).
- Honesty in visual claims: pending states, captures vs ideals.

## The capture pipeline (Linux/GTK reference lane)

```bash
# Prerequisites: libgtk-4-dev, xvfb, imagemagick
bash scripts/capture_gui_widget_screenshots.sh
bash scripts/verify_screenshot_manifest.sh
```

The capture script's job, in order:

1. Build each `gui_widget_*` example (the suite the gallery covers).
2. Run it on a virtual display (Xvfb), let it render, capture the window with the
   screenshot tool, and move the process on.
3. Write the PNGs into `docs/screenshots/widgets/` — the widget-manifest lane's
   generated, git-ignored output — and the canonical lane assets into
   `docs/screenshots/linux/`; generated logs go into their own folder — the docs
   reorganization (`B-065`) separated *evidence logs* from *canonical assets*
   deliberately.
4. Emit **`docs/screenshots/widgets/manifest.json`**: for each example, its feature,
   screenshot filename, and capture status (`captured` / `missing`). The script
   **fails** if an expected PNG is missing — a silent gap is not allowed.

End to end, the pipeline is four stages, each with a single owner:

```mermaid
flowchart LR
  CAP[capture script per lane] --> PNG[PNG assets per lane]
  CAP --> MAN[manifest.json: example, feature, status]
  MAN --> VER[verify_screenshot_manifest.sh]
  VER --> GAL[update_screenshot_gallery.py]
  GAL --> DOC[gallery + examples index]
```

*Figure 25.1: The capture pipeline — a per-lane script writes both the PNGs and the manifest; the verifier enforces the manifest invariants in both directions; the gallery and examples index are regenerated from the manifest, never hand-edited.*

The verifying script then enforces the manifest's invariants in both directions:

- exactly one manifest entry per `gui_widget_*` example (no gaps, no orphans);
- every `captured` entry's PNG exists and passes the content probe
  (`scripts/check_screenshot_content.py`): a size floor backstops hosts
  without Pillow, and a mostly-uniform frame fails while a sparse-but-real
  window passes (the by-design empty Window cell is exempt);
- every gallery reference in the docs resolves to a manifest entry, and every
  manifest entry is referenced by the gallery.

```bash
bash scripts/verify_screenshot_manifest.sh   # exits non-zero with precise messages
```

The failure messages are worth reading once: they distinguish *missing capture*
(run the capture script) from *blank capture* (the widget rendered empty — a real
bug) from *gallery drift* (docs reference something the manifest does not know). Each
class has a different fix, and the script says so.

### Pixel-truth evidence beyond the gallery

A gallery capture proves a window existed; it does not prove a *canvas* rendered
the pixels an application uploaded. The paint app's CanvasSurface lane (`PA-101c`,
`B-303`) therefore asserts content directly, machine-checked rather than reviewed:

```bash
bash scripts/capture_linux_canvas_surface_evidence.sh
```

Under Xvfb the script runs the deterministic `NGRS_PAINT_SELF_DEMO` fixture, locates
the canvas from the self-demo stroke's exact-colour component, compares a
diagonal-free region against the source asset **pixel for pixel** (a stray editor
grid, a scaled blit, or a stale surface fails the match), clicks a known image pixel
through X11, and probes that the dab landed at exactly that pixel — the
pointer-to-pixel mapping an editor's correctness rests on. The post-click frame is
saved beside the base capture. This lane is also how the GTK input-starvation bug
documented in Chapter 20 was caught: the click simply never arrived.

## The manifest contract

The manifest is deliberately small and boring — a machine-readable claim list:

- **one entry per example**, keyed by example name;
- **feature** used to run it (`gtk-backend`, `vulkan-demo`, …);
- **screenshot** path (relative) and **status**;
- consistency with the example set is *enforced*, so the manifest cannot quietly lie
  by omission.

Everything downstream (galleries, review tooling, release assets) reads the manifest,
not the filesystem. That indirection is why the system scales across lanes — four
captured desktop lanes today (Windows, two Linux GTK4 variants — headless Xvfb and
live XFCE4 — and macOS), two planned mobile lanes tomorrow — each lane producing the
same artifact shape.

## The gallery

One gallery plus two text companions, each for a different reader:

| Document | Audience | Content |
|---|---|---|
| `docs/screenshot-gallery.md` | Evaluators | The single visual gallery: one comparison matrix for every app, demo, and widget across Windows, both Linux GTK4 lanes (headless Xvfb and live XFCE4), macOS, and the planned mobile columns |
| `docs/example-gallery.md` | Browsers | Text-only index of runnable examples and their headless twins |
| `docs/testing-matrix.md` | Maintainers | Canonical status per widget/lane, with the capture workflow this chapter's pipeline feeds |

`scripts/update_screenshot_gallery.py` regenerates the gallery and the examples
index from the manifest, so both are derived artifacts — editing them by hand is
how drift starts. Screenshots live in exactly one document; the gallery marks a
missing capture (`Pending Capture`) separately from backend maturity
(`In Development (Cocoa)`). Use `docs/testing-matrix.md` for support claims, and
use the gallery only to choose an example or inspect committed visual evidence.
The blog-specific assets (`docs/screenshots/blog/`) and brand assets
(`screenshots/brand/`) are *authored*, not generated; they are explicitly excluded
from the widget capture system (the launch-material work `B-062`/`B-064` established
that boundary).

Beyond the widget grid, the gallery carries application captures — among them the
Controls Lab, the interactive widget preview with a live event readout:

![Controls Lab with widget list and live preview on Windows](../../docs/screenshots/windows/apps/gui_controls_lab.png)
*Figure 25.2: The Controls Lab application on Windows Win32 — the interactive widget preview with a live event readout whose captures enter the same gallery and manifest system (gui_controls_lab).*

## Cross-platform capture

Each lane has its own capture script because each OS has its own automation reality:

- **Windows**: `scripts/capture_windows_screenshots.ps1` — PowerShell; finds app
  windows (the stable `NativeGuiRsApp` class name from Chapter 19 exists partly for
  this), captures, writes into the shared manifest schema.
- **Linux (headless reference lane)**: the shell script above (Xvfb + imagemagick).
- **Linux (live-desktop lane)**: `scripts/capture_linux_xfce4_screenshots.sh` —
  the second GTK4 lane, captured on a real XFCE4/X11 session. It finds the
  example's own window by PID with `wmctrl`, grabs that window with `xwd`
  (converted by `scripts/xwd_to_png.py`, so the host needs no ImageMagick), and
  crops at the panel's top edge when an example's minimum size exceeds the
  screen. The lane exists because Xvfb renders GTK without a window manager: a
  live session is where real themes, panel overlap, and window sizing actually
  show up. Both GTK4 lanes build into their own `CARGO_TARGET_DIR`
  (`target/capture-lane-*`), so a concurrent `cargo build` can never swap the
  example binary between build and capture, and the `gui_photo_gallery` fixture
  is seeded from the committed captures themselves
  (`scripts/seed_gallery_fixture.py`), falling back to generated samples when a
  checkout has no captures yet.
- **macOS**: `scripts/capture_macos_screenshots.sh` — belongs to the Cocoa lane's
  evidence (`MATRIX-007`, Chapter 21). It resolves the example's window through
  the CoreGraphics window list (System Events returns AX ids, which
  `screencapture -l` cannot use and which once made it silently save the whole
  display), grabs that window, and validates every saved PNG against the
  window's size before keeping it — a mismatch is deleted and reported.
- **Mobile**: `scripts/capture_mobile_screenshots.sh` and the
  `docs/screenshots/{android,ios}/` directories are **planned lanes** — the scripts
  exist as placeholders and the directories say "planned" until the mobile program
  delivers real hosts (Chapter 35). The honesty rule applies to directories too.

## The human review loop

Pixels need eyes, and the project has a workflow for human review of capture sets —
the `gallery-review` skill. Its discipline, which you should copy for your own
products:

1. **Verify the pipeline first.** Manifest/gallery conformance before looking at
   images, so you review assets, not artifacts of a broken script.
2. **Sweep each lane's captures for defect classes**: blank windows,
   contaminated frames (another app visible), clipped content, missing native
   affordances (a Win32 button that doesn't look like a Win32 button), stale assets
   (code changed, capture didn't).
3. **Re-capture suspects into a scratch directory** to separate *stale assets* from
   *current-code bugs*. This is the single most valuable trick in the workflow: a
   fresh capture either reproduces the defect (fix the code) or clears it (refresh
   the asset).
4. **File evidence-backed rows** in `docs/backlog.md` for each finding — with the
   screenshot path, the lane, and the suspicion. No finding without evidence; no
   evidence without a row.
5. **Automate what the eye keeps re-checking.** A golden-baseline check
   (`scripts/compare_screenshots.py`, B-429) remembers each blessed cell's
   dHash and a 32×32 mean-difference grid under
   `docs/screenshots/golden/<lane>/`, so a fresh capture that shifts a widget,
   clips text, or drifts a theme colour fails with a side-by-side diff artifact
   instead of waiting for the next human sweep. Thresholds are explicit — the
   hash distance and mean difference, with per-class overrides for busier
   windows — and blessing a baseline is itself a review step.

## Honesty in visual claims

The screenshot system is where marketing temptation is strongest, so the project's
rules are strictest:

- **Pending is a state, not an embarrassment.** Missing captures are marked
  explicitly (`pending` in the gallery and matrix, or absent with a note) rather than
  represented by a stale image. `B-065` did exactly this cleanup across the docs.
- **A capture proves rendering, not correctness.** The review loop exists because
  "a PNG exists" and "the widget looks right" are different claims.
- **Capture conditions are stated.** DPI, theme, and platform are part of the
  evidence context; a capture at 100% scale light theme is not a claim about 4K dark
  mode.

## Running the loop on your own application

You do not need this repository's scripts to adopt the process:

1. Pick one representative state per screen (empty, loaded, error).
2. Script the capture per lane you support (even a manual key-chord beats nothing).
3. Keep a manifest with statuses; fail your CI if a *captured* claim has no file.
4. Review captures on a schedule, re-capturing suspects before filing bugs.
5. Store captures next to the code with a stable naming scheme; regenerated, never
   hand-edited.

That is the entire system — a script, a JSON file, a review habit, and the refusal to
let a stale image speak for current code.

## Summary

- Capture is scripted per lane; Linux/GTK is the reference pipeline (Xvfb +
  imagemagick + manifest), Windows and macOS have their own scripts into the same
  schema, mobile is planned and labeled as such.
- The manifest is the claim list; `verify_screenshot_manifest.sh` enforces example ⇄
  capture ⇄ gallery consistency and distinguishes missing, blank, and drifted
  assets.
- The gallery and the examples index are generated from the manifest; blog/brand
  assets are authored and excluded; `docs/testing-matrix.md` remains the canonical
  status source.
- Human review (the `gallery-review` workflow) sweeps lanes for defect classes and
  re-captures suspects to separate stale assets from real bugs.
- Honesty: pending is a visible state, captures prove rendering not correctness, and
  capture conditions are part of the evidence.

## Try it

1. Run the verify script against the current tree and read each failure message
   class. Then run the capture script (if your host has the prerequisites) and verify
   again.
2. Open `docs/screenshot-gallery.md` and find one widget whose mobile columns
   are pending. Explain, in the manifest's vocabulary, what would have to exist
   before that cell could say `captured`.
3. Pick a screen from your own application and implement the five-step loop above —
   one script, one manifest entry, one scheduled review. The habit costs an hour;
   the first stale-capture bug it prevents pays for it.

*Sources:* `scripts/capture_gui_widget_screenshots.sh`,
`scripts/verify_screenshot_manifest.sh`, `scripts/update_screenshot_gallery.py`,
`scripts/capture_*.{ps1,sh}`, `docs/screenshot-gallery.md`,
`docs/example-gallery.md`, `docs/testing-matrix.md`,
`.github/skills/gallery-review/SKILL.md`.

**Next:** [Chapter 26 — Performance and Benchmarks](ch-26-performance.md) →
