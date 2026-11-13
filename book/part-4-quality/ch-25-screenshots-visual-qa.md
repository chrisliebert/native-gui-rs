# Chapter 25 — Screenshots and Visual QA

![Chapter 25 Illustration](../media/ch25-1792464196550-8c92993c.jpg)

> **The Frozen Vow**  
> *At the crest of a frost-bound ridge, an ancient stone arch carved with glowing golden runes frames a wintry valley. A red-haired traveler rests her hand upon the icy pillar as three hooded figures with lanterns approach through the mist. Beside her on a fallen runestone, an ominous warning glows in violet: "What was sworn shall be unmade."*
>
> **The Engineering Reality**  
> Unit tests cannot notice that a button is cut off by two pixels or drawn in the wrong color. Only a picture can. This chapter is about those pictures: capturing every example on Windows, macOS, Linux, the browser, and the terminal; checking each new capture against that platform's saved baseline; and lining the same example up across platforms before code is merged.

Automated tests cannot tell you that a button is the wrong shade, that a layout
clipped a label, or that a theme looks broken. For a library whose whole point is
real native controls, what ends up on screen matters as much as what the code
returns. So the project treats pictures as test output. Every widget example can be
captured on each platform. Every capture is listed in a **manifest**, a JSON file
(`docs/screenshots/manifest.json`) that says which image belongs to which example on
which platform. The gallery is generated from that list, and scripts check that the
list, the images, and the gallery agree. This
chapter covers the capture system, the manifest contract, the five-lane gallery,
the complete screenshot atlas in Appendix G, and the human review process that
closes the loop.

**In this chapter:**

- The capture pipeline: script → PNGs → manifest.
- The manifest contract and the verifying script.
- The gallery document, examples index, and complete book atlas, and how they are generated.
- Cross-platform capture: Windows (75/76), Linux (75/76), macOS (73/76), WebAssembly (74/76),
  and terminal (TUI, 76/76) lanes.
- The human review loop (the `gallery-review` workflow).
- Accuracy in visual claims: pending states, captures vs ideals.

## The capture pipeline (Linux/GTK reference lane)

```bash
# Prerequisites: libgtk-4-dev, xvfb, imagemagick
bash scripts/capture_gui_widget_screenshots.sh
python scripts/update_screenshot_gallery.py
bash scripts/verify_screenshot_manifest.sh
```

The capture script's job, in order:

1. Build each selected `gui_widget_*` example. The full gallery also includes
   applications and demos, captured by the broader per-platform scripts.
2. Run it on a virtual display (Xvfb), let it render, capture the window with the
   screenshot tool, and move the process on.
3. Write canonical widget PNGs into `docs/screenshots/linux/widgets/`
   (application frames use `docs/screenshots/linux/apps/`), and generated logs
   into their own folder — the docs
   reorganization (`B-065`) separated *evidence logs* from *canonical assets*
   deliberately.
4. Emit capture metadata. After the widget-only script, run
   `scripts/update_screenshot_gallery.py` to
   refresh the shared manifest, the legacy GTK widget manifest, the gallery,
   and the generated examples-index tables. Verification must follow generation;
   a successful capture command alone is not the final gate.

End to end, the pipeline is four stages, each with a single owner:

```mermaid
flowchart LR
  CAP[capture script per lane] --> PNG[PNG assets per lane]
  PNG --> GEN[update_screenshot_gallery.py]
  GEN --> MAN[shared + legacy manifests]
  GEN --> DOC[gallery + examples-index tables]
  MAN --> VER[reference and uniform-image checks]
  DOC --> VER
```

*Figure 25.1: The capture pipeline — per-lane scripts produce PNGs; the generator inventories those assets and writes the manifests and documentation; verification checks the generated references. Visual review is a separate gate.*

### Isolated application profiles and scratch captures

The broader Linux runner, `scripts/capture_linux_screenshots.sh`, gives each
launched example a fresh temporary HOME and separate XDG config, data, cache,
state, and runtime directories. GSettings uses its memory backend so the
application does not retrieve operator preferences through a shared settings
service. The runner stops the example before removing its profile, including
on launch failure or interruption.

File Manager browses synthetic Documents, Projects, and Readme entries with
fixed timestamps. Todo Board sees no saved board and uses its four built-in
sample tasks: two To Do, one In Progress, and one Done. Photo Gallery generates
sample images inside the private profile rather than reusing persisted ratings.
These are capture fixtures, not changes to normal application persistence.

Batch Renamer uses three synthetic regular files from the private profile and
an explicit `NATIVE_GUI_BATCH_RENAMER_FOLDER` override. The fixture produces only a
preview; Apply remains blocked by B-739. The designer preview driver uses
window-relative coordinates and the current Templates menu row. A requested
preview that fails to open or capture now fails the batch, rather than
presenting an empty/stale preview as successful evidence.

Use a noncanonical output directory for a scoped review:

```bash
bash scripts/capture_linux_screenshots.sh \
  --example gui_file_manager gui_todo_board --output-dir /tmp/native-gui-capture-review
bash scripts/capture_linux_screenshots_test.sh
```

Scratch runs place logs under the selected output directory and skip canonical
gallery and manifest generation. The regression test checks fresh profiles,
synthetic files, and cleanup on success, failed launch, and SIGTERM without GTK.
Inspect the native images separately: deterministic state does not prove that
every column fits the virtual display. In the B-731 scratch review, a larger
2560-by-1600 Xvfb display was needed to show all three Todo Board columns; its
two captures had zero differing pixels. After the B-730 gate, the canonical
Todo Board and File Manager frames were refreshed and the gallery checks passed;
the larger display is still necessary for complete visual inspection.

The historical B-727 canonical Linux `gui_text_editor` recapture followed GTK
allocation and layout fixes. Visual inspection confirmed that the editor fills
the client area below the toolbar, eliminating the former top-left collapse and
surrounding gutters. Earlier documentation drafts cited provisional crop dimensions
(600 × 988 px, 750 × 663 px, and 1200 × 1024 px) from intermediate test captures;
current verified canonical captures record actual native window frames and documents:
Linux GTK at 600 × 480 px (clean client fill below toolbar), Windows Win32 at
602 × 568 px (loading the repository README with 834 lines / 53,478 bytes),
macOS Cocoa at 1200 × 1092 px (2× Retina for 600 × 546 pt titled TextPad),
and Web at 1280 × 800 px (displaying a 16-line 885-byte starter document);
those platform-specific frames and documents are visual references, not a claim
of identical document fixtures or pixel parity.

The B-733 canonical Linux GTK `gui_widget_data_grid` recapture follows B-670's
per-cell clipping and ellipsizing fix. At full resolution, long Task values end
inside their cells and adjacent Owner values remain readable; GTK still uses
uniform grid metrics, so this capture does not claim custom column-width support.
The full-resolution evidence is
[the Linux GTK DataGrid capture](../../docs/screenshots/linux/widgets/gui_widget_data_grid.png).

The Wave 13 B-667 re-triage built and scratch-captured all 14 requested GTK
examples before comparing them with the stored images. Only
`gui_folder_watcher` and `gui_process_monitor` were stale and recaptured. The
other frames were not overwritten to disguise current-code issues: seven
examples showed top-level sizing/vertical allocation overflow (B-734), and the
File Manager's TreeView/ListView rows had near-white text on white backgrounds
(B-735). Wave 14 fixed both backend causes and recaptured the seven affected
examples at their requested sizes. File Manager was captured once after both
fixes, confirming its 960x600 frame and readable dark list surfaces.

B-732 added `gui_socket_chat` to the Linux demo allowlist and captured a clean
native frame: the connected echo server, welcome transcript, and controls are
visible without contamination or clipping. During that historical Wave 13 pass,
B-696's Linux calendar cell was also captured, bringing that milestone's Linux
lane to 59 of 61 examples with two GTK dialogs then pending (the modern catalog
tracks 75 of 76 Linux examples). The six outstanding Windows captures of that
cycle similarly remained outside that Linux pass. The Socket Chat frame is
[the Linux GTK Socket Chat capture](../../docs/screenshots/linux/widgets/gui_socket_chat.png).

The verifying script then enforces the manifest's invariants in both directions:

- exactly one manifest entry per `gui_widget_*` example (no gaps, no orphans);
- every `captured` entry's PNG exists, is not truncated, and does not decode
  to one uniform color; file size alone cannot distinguish a sparse control
  from a blank frame;
- every gallery reference in the docs resolves to a manifest entry, and every
  manifest entry is referenced by the gallery.

The legacy GTK manifest previously recorded two narrow exceptions: `gui_widget_color_dialog`
and `gui_widget_font_dialog` were pending because GTK lacked those dialogs. Following B-1316,
GTK native ColorDialog and FontDialog mappings are implemented, and the catalog now includes
their launcher button trigger captures (distinguishing launcher trigger captures from open-modal
dialog proof). `gui_widget_window` may use a bare, uniform capture smaller than 200 bytes only
when its PNG dimensions are exactly 640x480. Every other cell keeps the normal
captured-image and gallery-reference checks.

```bash
bash scripts/verify_screenshot_manifest.sh   # exits non-zero with precise messages
```

The failure messages are worth reading once: they distinguish *missing capture*
(run the capture script) from *blank capture* (the widget rendered empty — a real
bug) from *gallery drift* (docs reference something the manifest does not know). Each
class has a different fix, and the script says so.

```bash
python scripts/update_screenshot_gallery.py --verify
bash scripts/verify_screenshot_manifest.sh
```

The first command checks shared desktop references; the second checks the
legacy GTK widget contract, including uniform-color detection. Neither
recognizes a wrong application, clipped label, or missing child from image
content. A frame with only a footer can pass both checks.

### Pixel-truth evidence beyond the gallery

A gallery capture proves a window existed; it does not prove a *canvas* rendered
the pixels an application uploaded. The paint app's CanvasSurface lane (`PA-101c`,
`B-303`) therefore asserts content directly, machine-checked rather than reviewed:

```bash
bash scripts/capture_linux_canvas_surface_evidence.sh
```

Under Xvfb the script runs the deterministic `NATIVE_GUI_PAINT_SELF_DEMO` fixture, locates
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
- **platforms** mapping each captured lane to its capture status;
- **path** relative to `docs/` and **size_bytes** for captured cells;
- consistency with the example set is *enforced*, so the manifest cannot quietly lie
  by omission.

The shared `docs/screenshots/manifest.json` inventories applications, demos, and
widgets; `docs/screenshots/widgets/manifest.json` is the legacy GTK widget view.
The generator reads the files on disk and produces these manifests. Consumers
then use the recorded paths and statuses across the captured lanes
(Windows, macOS, Linux, Web, and TUI).

## The gallery

One generated gallery plus focused companions, each for a different reader:

| Document | Audience | Content |
|---|---|---|
| `docs/screenshot-gallery.md` | Evaluators | The generated visual gallery: one comparison matrix for every app, demo, and widget across Windows (75/76), macOS (73/76), Linux (75/76), Web (74/76), and TUI (76/76) |
| [Appendix G](../appendices/ap-g-screenshot-atlas.md) | Book readers | Every captured screenshot embedded in five-platform comparison rows; unavailable cells retain their pending or unsupported status |
| `docs/screenshots/showcase.json` | Maintainers | Catalog of action states with available Windows, macOS, and Linux screenshots, plus pending cells for lanes without a capture |
| `docs/examples-index.md` | Browsers | Text-only index of runnable examples and their headless twins |
| `gui_example_browser` | Newcomers | In-app launcher that reads `docs/screenshots/manifest.json` and each example's `//!` header, shows the host-preferred capture (falling back to another platform's), and launches the selection with `cargo run` |
| `docs/reference/widget-reference.md` | API users | Hand-maintained visual reference with captioned previews reusing canonical screenshot assets |
| `docs/quality/testing-matrix.md` | Maintainers | Canonical status per widget/lane, with the capture workflow this chapter's pipeline feeds |

`scripts/update_screenshot_gallery.py` regenerates the gallery and the examples
index tables along with the manifests. The gallery is generated in full;
the examples index also contains hand-maintained guidance outside its
`BEGIN GENERATED` / `END GENERATED` markers. Edit that guidance directly,
but regenerate the tables rather than changing their rows. The widget reference
embeds selected canonical assets alongside API details without duplicating files
or maintaining a second capture inventory. The gallery marks any
missing capture (`Pending Capture`) explicitly. Use `docs/quality/testing-matrix.md` for support claims, and
use the gallery only to choose an example or inspect committed visual evidence.
The Example Browser's summary, About, and widget-detail labels use the shared
`LabelWrap::WordChar` API, letting each native backend wrap against its actual
allocated width instead of an application-estimated character count.
Run `python scripts/update_book_screenshot_atlas.py` after either screenshot
catalog changes to refresh Appendix G from those capture paths. Run
`python scripts/update_book_screenshot_atlas.py --check` to verify that the
appendix still matches the manifest. The atlas embeds every captured PNG as a
linked thumbnail and prints the manifest state in cells with no image.
The blog-specific assets (`docs/screenshots/blog/`) and brand assets
(`screenshots/brand/`) are *authored*, not generated; they are explicitly excluded
from the widget capture system (the launch-material work `B-062`/`B-064` established
that boundary).

Beyond the widget grid, the gallery carries application captures — among them the
Controls Lab, the interactive widget preview with a live event readout:

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Controls Lab on Windows Win32](../../docs/screenshots/windows/apps/gui_controls_lab.png)](../../docs/screenshots/windows/apps/gui_controls_lab.png)<br><sub>Win32 Native</sub> | [![Controls Lab on macOS Cocoa](../../docs/screenshots/macos/apps/gui_controls_lab.png)](../../docs/screenshots/macos/apps/gui_controls_lab.png)<br><sub>Cocoa AppKit</sub> | [![Controls Lab on Linux GTK4](../../docs/screenshots/linux/apps/gui_controls_lab.png)](../../docs/screenshots/linux/apps/gui_controls_lab.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 25.2: The Controls Lab application across the desktop triad (gui_controls_lab); the Win32 capture demonstrates clean partition between category list, widget catalog, preview area, and inspector controls, with inspector label alignment tracked for visual fidelity.*

## Comparing the five lanes

Compare the same example and state across the full matrix in [Appendix G](../appendices/ap-g-screenshot-atlas.md).
The shared model supplies the widget and event contract; each lane renders that
contract through a different substrate, so pixel equality is not the goal.

| Lane | What the capture shows | Read this as |
|---|---|---|
| Windows · Win32 | Windows window chrome and native controls, with system font metrics and rectangular control borders. | Compare control presence, text, selection, and layout bounds; allow native border, spacing, and font differences. |
| macOS · Cocoa | AppKit controls and traffic lights, commonly at Retina pixel dimensions. | Compare the same semantic state; native control proportions, typography, and window chrome follow AppKit conventions. |
| Linux · GTK4 | GTK controls styled by the active theme, with GTK spacing and selection treatment. | Compare widget structure and bounds; color, corner, and baseline details can follow the GTK theme. |
| Web · WASM | HTML controls in a browser viewport, without desktop window chrome. | Compare the DOM-backed state and page layout; browser control styling and viewport whitespace are not native window evidence. |
| TUI · Cell Grid | Text, borders, selection, and placeholders rasterized on an 80 × 24 cell grid. | Compare labels and state transitions in the grid; it has no pixel-level or desktop-control parity claim. |

Control shape, font, window chrome, and theme color are expected platform
differences when the same content remains readable and occupies its intended
bounds. Missing controls, overlapping siblings, clipped text, or a large blank
area beside a collapsed layout are glitches. In earlier review cycles, the stored Linux GTK4
`gui_widget_tabs` image was a known stale-frame example: its 640 × 480 capture showed the tab
content compressed into a narrow strip until B-1291 recaptured the healthy 520 × 300 layout
with readable "Tab one content". Similarly, the historic Windows `gui_spin_control` image showed
the ComboBox and Preview TextArea overlapping, while its Linux and Cocoa peers displayed the full
content; that glitch was repaired in B-1304. Storing dated before/after notes preserves triage
history without mistaking past transient captures for current platform behavior.

When you compare captures, first confirm that each cell represents the same
example state and is marked `captured` in the manifest. Then inspect the native
window edges and control bounds before comparing colors or typography. Do not
overclaim cross-platform document identity where platform-specific fixtures or
lane-level degradations apply:
- **Text Editor (`gui_text_editor`)**: Document text and metrics reflect platform fixtures—Windows Win32 opens the 834-line README (53,478 bytes), macOS Cocoa presents TextPad with sample text, Linux GTK4 fills its client area, and Web WASM loads a 16-line 885-byte starter document.
- **Photo Gallery (`gui_photo_gallery`)**: Tile counts and pagination vary across substrates—macOS Cocoa displays twelve colorful cover-cropped tiles on Page 1/1 with upright sample lettering, Linux GTK4 renders twelve separated wider tiles, Windows Win32 displays six muted blue/gray tiles on Page 1/2, Web WASM renders geometric scenic images, and TUI renders cell grid placeholders.
- **Drawing Board (`gui_drawing_board`)**: Desktop lanes (Win32, Cocoa, GTK4) render the full upright seed art (yellow circle, blue rectangle, green line) over an upright raster buffer; Web WASM provides basic starter shapes, and TUI displays an explicit `(NO SCENE)` placeholder.
- **Calendar (`gui_widget_calendar`)**: Calendar month fixtures differ across lanes—Windows Win32 captures September 2026, while macOS Cocoa and Linux GTK4 capture October 2026.
- **ProgressBar (`gui_widget_progress_bar`)**: Captured progress values reflect different fixture stages—Windows Win32 and macOS Cocoa show empty (0%) progress bars in default launch state, Linux GTK4 and Web WASM capture an ~80% active progress fill, and TUI displays 0% grid progress.
- **Markdown Editor (`gui_markdown_editor`)**: Document text, split-pane proportions, and preview styling vary between desktop split-views and responsive web/terminal views.

The manifest and Appendix G describe stored evidence; neither claims that every
image is fresh, visually correct, or derived from an identical document fixture.

### Automated visual glitch heuristics

Human inspection across five platform lanes and over 400 screenshots is inherently fallible. In Wave 150 (`B-1388`), the test harness introduced programmatic visual defect heuristics via `scripts/audit_visual_glitches.py`, integrated directly into `scripts/check_all.py` as workspace hygiene check 27.

The linter scans screenshot directories with Pillow and NumPy, applying three non-semantic perceptual rules:
1. **Dark-theme contrast inversion (`DARK_THEME_WHITE_TROUGH`)**: In dark-themed windows (median luminance $\le 45$), scans for bright vertical or horizontal strips (luminance $> 240$, width $\ge 12\,\text{px}$) indicating unstyled Win32 `COLOR_SCROLLBAR` troughs, transparent GTK scrollbar allocations falling back to white window backing, or unstyled separator gutters.
2. **Degenerate window bounds (`DEGENERATE_WINDOW_BOUNDS`)**: Catches windows smaller than $200 \times 90\,\text{px}$ or abnormal aspect ratios (such as $1280 \times 82\,\text{px}$) caused by missing container dimension contracts or failure to register a layout root.
3. **Dead-zone layout gutters (`DEAD_ZONE_LAYOUT_GUTTER`)**: Detects flexbox container collapse where non-empty content occupies the top 40% of the viewport (standard deviation $> 20$), but the bottom 55%+ is completely unpainted background (standard deviation $= 0$).

A 5/5 synthetic fixture suite (`python3 scripts/audit_visual_glitches.py --self-test`) verifies the heuristic thresholds before running against platform capture directories, ensuring CI and developer runs reliably separate native platform styling from layout failures.

## Action showcases: one capture per action

A launch screenshot answers "what does this app look like when it opens?" and
nothing more. A reader deciding whether SQLite Explorer can draw an entity
relationship diagram needs a picture of *that* result, taken on a database with
enough tables and relationships for the diagram to mean something. The action
showcase (`B-1037`, piloted by `B-1038`) makes that the documentation contract:
every user-facing action of a showcased app gets its own screenshot, on sample
data rich enough to read.

The design rests on one rule from earlier chapters: no test-only code path.
Each app declares a *tour* in `apps/native-gui-examples/examples/common/showcase_<app>.rs`, an ordered
list of steps. A step has a stable id (it names the PNG), a title, the
user-facing trigger (`View › ER Diagram`), a one-line description, an input
script, and optionally the text the result must contain. The runner in
`apps/native-gui-examples/examples/common/showcase.rs` turns each input (menu pick, click, typed text,
file-chooser choice, grid-cell click) into the `UiEvent` a native backend would
report, and dispatches it through the app's own handler. The tour drives the
same code a user does.

The same tour is used in three places:

| Consumer | What it does |
|---|---|
| `tests/showcase_tours.rs` (Mock, L2) | Replays every step, checks its expected text, fails when a menu item, button, or file chooser has no step, and checks that toolbar buttons duplicating a menu command (*twins*) leave identical visible state |
| Native binaries (L3) | `NATIVE_GUI_SHOWCASE_LIST=1` prints the step ids; `NATIVE_GUI_SHOWCASE_STEP=<id>` starts the app already in that step's result state |
| `capture_macos_screenshots.sh --showcase` | Launches each step and captures it into `docs/screenshots/macos/showcase/<app>/<step>.png` |

The coverage check is what keeps the documentation complete. Adding a menu item
without a showcase step fails the suite, so the action list cannot quietly fall
behind the app. The committed catalog `docs/screenshots/showcase.json` is
serialized from the tours by the same test, which fails when the catalog is
stale. `update_screenshot_gallery.py` renders it into `docs/showcase/`: one page
per app, each action with its per-platform capture or an explicit *pending*
marker. `--verify` rejects stale pages, captures for steps that do not exist,
and corrupt PNGs. Appendix G includes every captured action-state PNG from this
catalog alongside the primary 76-example matrix.

Writing the tours also found real defects. CSV Workbench refused a paste made
right after import ("paste cannot add rows or columns"), because paste was the
one command that did not finish indexing before checking bounds. The first
macOS run also exposed a capture bug: when the example window was covered, the
region-grab fallback saved the other app's pixels at exactly the right size, so
the size validation passed. The fallback now refuses to run unless the example
is confirmed frontmost. Both are the kind of defect a single launch screenshot
can never surface.

The pilots are SQLite Explorer (21 actions on the six-table *Northwind
Outfitters* sample: customers, categories, products, orders, line items, and a
table of awkward identifiers) and CSV Workbench (15 actions on a bundled
120-deal sales pipeline with quoted commas and deliberately invalid amounts for
the validator). The remaining apps and the GTK and Win32 showcase lanes are
tracked as `B-1039` through `B-1043`.

## Cross-platform capture

Each lane has its own capture script because each OS has its own automation reality:

- **Windows**: `scripts/capture_windows_screenshots.ps1` — PowerShell; resolves
  native window geometry, waits for settle markers, captures window-scoped
  frames into `docs/screenshots/windows/`, and evaluates captures against
  DCT-based perceptual hash baselines (`docs/screenshots/baselines/windows.json`).
  Animated demos honor `NATIVE_GUI_SCREENSHOT_MODE` to freeze GPU swap chains at a
  deterministic reference phase (`B-1334`). Captured assets are verified across all
  five platforms with `scripts/visual_regression.py`.
- **Linux**: the shell script above (Xvfb + imagemagick).
- **macOS**: `scripts/capture_macos_screenshots.sh` — belongs to the Cocoa lane's
  evidence (`MATRIX-007`, Chapter 21). It resolves the example's window through
  the CoreGraphics window list (System Events returns AX ids, which
  `screencapture -l` cannot use and which once made it silently save the whole
  display), grabs that window, and validates every saved PNG against the
  window's size before keeping it — a mismatch is deleted and reported. Its
  `--showcase` mode captures one PNG per tour step (see the previous section).
- **Web**: `scripts/capture_web_screenshots.sh` builds `native-gui-web` for
  `wasm32-unknown-unknown`, runs `wasm-bindgen`, serves `crates/native-gui-web/web`,
  and captures headless Firefox frames into `docs/screenshots/web/{widgets,demos,apps}`.
  In the current 76-example catalog, 74 examples are captured at 1280 x 800
  (`docs/screenshots/manifest.json`), with two multi-select widgets in development,
  verified against a 6-bit perceptual hash baseline and enforced in CI (`B-1200`).
- **Terminal (TUI)**: `crates/native-gui-tui` provides the headless cell-grid runner
  (`tui_capture.rs`) and `scripts/capture_tui_screenshots.sh`. The contract fixes an
  80 x 24 cell viewport rasterized at 8 x 16 px per cell to a 640 x 384 px PNG, with
  the real example mounted in bare mode and settle markers tracking completion.
  All 76 catalog entries are captured in `docs/screenshots/tui/` and verified with a zero-bit threshold baseline under
  `scripts/update_screenshot_gallery.py --verify`.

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
   evidence without a row. Group assets by root cause and check completed
   history in `docs/archive/backlog-archive.md` before creating a duplicate.
   Only `docs/backlog.md` is an active claim queue.

On macOS, compare a suspect with a scratch capture without overwriting the
stored asset:

```bash
bash scripts/capture_macos_screenshots.sh \
  --example gui_widget_text_input \
  --output-dir target/screenshot-review/macos
```

Reserve the display before running this command: scratch output still opens
native windows and can contaminate another session's capture. If the fresh
frame is healthy, classify the stored asset as stale. If it reproduces the
defect, record the fresh evidence as a current-code finding. Without access
to the native host, record a lane-pending observation instead of guessing.

The capture script also invokes the gallery generator. Preserve any concurrent
asset or metadata changes; remove only verified timestamp-only churn that your
review introduced, not another session's work.

## Accuracy in visual claims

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

- Every lane has a capture script. Linux/GTK is the reference pipeline (a virtual
  Xvfb display, ImageMagick, and the manifest). Windows and macOS have their own
  scripts that write the same manifest format, and the Web lane uses headless Firefox
  to write into `docs/screenshots/web/`.
- Of the 76 catalog entries, the current manifest has Windows 75, Linux 75, macOS
  73, Web 74, and TUI 76 captured. The CI `screenshot-capture` job checks that the
  manifest is consistent and that captures stay within their baseline thresholds.
- Appendix G embeds all 412 captured images: the 373 primary example-matrix captures and
  39 action-state captures. The live canvas-drawn ER view was captured on Windows and Linux (`er-diagram.png`),
  while macOS remains pending following the withdrawal of the stale text-mode capture (B-1393).
  The atlas preserves pending and unsupported cells; its generator
  checks each referenced PNG and can run in `--check` mode for catalog drift.
- The manifest is the claim list; `verify_screenshot_manifest.sh` enforces example ⇄
  capture ⇄ gallery consistency and distinguishes missing, blank, and drifted
  assets.
- The gallery and examples-index tables are generated alongside the manifests; blog/brand
  assets are authored and excluded; `docs/quality/testing-matrix.md` remains the canonical
  status source.
- People still look. The `gallery-review` workflow sweeps each lane for known kinds
  of defects and re-captures anything suspicious, so an old image is not mistaken
  for a new bug.
- A missing capture is shown as pending, not hidden. A capture proves something was
  drawn, not that it was drawn correctly, and the conditions it was taken under are
  part of the evidence.

## Try it

1. Run `python scripts/update_screenshot_gallery.py --verify`,
   `python scripts/update_book_screenshot_atlas.py --check`, and
   `bash scripts/verify_screenshot_manifest.sh` from the repository root.
   Explain which failures each command can detect and which need visual review.
2. Open [Appendix G](../appendices/ap-g-screenshot-atlas.md) and compare one
   example across all five lanes. Use `docs/screenshots/manifest.json` to
   distinguish capture status from backend maturity; explain why a captured
   cell does not prove interaction correctness or visual freshness.
3. Pick a screen from your own application and implement the five-step loop above —
   one script, one manifest entry, one scheduled review. The habit costs an hour;
   the first stale-capture bug it prevents pays for it.

*Sources:* `scripts/capture_gui_widget_screenshots.sh`,
`scripts/verify_screenshot_manifest.sh`, `scripts/update_screenshot_gallery.py`,
`scripts/capture_*.{ps1,sh}`, `docs/screenshot-gallery.md`,
`docs/examples-index.md`, `docs/quality/testing-matrix.md`,
`docs/screenshots/linux/apps/gui_text_editor.png`, `docs/screenshots/manifest.json`,
`scripts/update_book_screenshot_atlas.py`, `book/appendices/ap-g-screenshot-atlas.md`,
`docs/screenshots/showcase.json`,
`docs/screenshots/windows/widgets/gui_spin_control.png`,
`docs/screenshots/linux/widgets/gui_spin_control.png`,
`docs/screenshots/macos/widgets/gui_spin_control.png`,
`docs/screenshots/linux/widgets/gui_widget_tabs.png`,
`docs/backlog.md` (B-1291, B-1304),
`.github/skills/gallery-review/SKILL.md`.

**Next:** [Chapter 26 — Performance and Benchmarks](ch-26-performance.md) →
