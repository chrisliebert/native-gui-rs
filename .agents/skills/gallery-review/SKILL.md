---
name: gallery-review
description: 'Review the Native GUI screenshot gallery across all 5 platforms (Win32, GTK4, Cocoa, Web, TUI): run automated visual glitch heuristics, visually sweep captured platform lanes, compare identical examples side-by-side, distinguish true native platform differences from layout glitches and capability cop-outs, verify component affordances and polish, re-capture suspects into scratch storage, and file actionable evidence-backed rows in docs/backlog.md.'
argument-hint: '(none — sweeps all 5 captured lanes; optionally name an example or lane)'
---

# Screenshot Gallery Review

Reviews the shared 5-platform screenshot matrix for visual defects, layout collapses, missing native/web affordances, lazy capability placeholders, and cross-platform regressions. Compares rendering side-by-side across all supported lanes (Win32, GTK4, Cocoa, Web, TUI) to distinguish intentional OS affordances from rendering bugs, and files precise, evidence-backed findings in `docs/backlog.md`. **This workflow reviews and files — it does not fix backend/layout code unless claimed.** Fixes go through the normal backlog claiming rules.

> [!IMPORTANT]
> **Why previous reviews failed**: A mechanical pass (`--verify` exit 0, `visual_regression.py` 0 failures, or a well-formed dashed placeholder) is **NOT visual proof**. A dashed `[degraded capability placeholder]` is a parity bug when a native, HTML5, or terminal affordance can exist; missing spinner arrows or blank toolbars are unacceptable styling regressions; and evaluating only 3 desktop lanes ignores 40% of the cross-platform contract (Web & TUI). Open and inspect the actual rendered frames across **all 5 platforms side-by-side**.

## Sources of truth

| Artifact | Role |
|---|---|
| `docs/screenshots/manifest.json` | Machine manifest: per-example × per-platform status, path, size. **Generated** |
| `docs/screenshots/widgets/manifest.json` | Legacy GTK widget manifest for `verify_screenshot_manifest.sh`. **Generated** |
| `docs/screenshot-gallery.md` | The single screenshot gallery: canonical 5-platform matrix (Win32, Cocoa, GTK4, Web, TUI). **Generated** |
| `docs/examples-index.md` | Text-only examples index; generated twin tables between HTML comment markers. **Generated** |
| `docs/quality/testing-matrix.md` | Canonical live test matrix + capture procedures. Hand-maintained |
| `scripts/update_screenshot_gallery.py` | Generator/verifier (`--verify`, `--stats`) |
| `scripts/audit_visual_glitches.py` | Automated visual glitch & layout gutter linter (`--lane all`, `--json`) |
| `scripts/visual_regression.py` | Perceptual hash (pHash) regression tester against blessed baselines |
| `scripts/capture_windows_screenshots.ps1` | Win32 lane capture (window-scoped, never desktop) |
| `scripts/capture_linux_screenshots.sh` | GTK lane (Xvfb) |
| `scripts/capture_macos_screenshots.sh` | macOS lane (host-dependent, window-scoped, size-validated) |
| `scripts/prepare_web_stage.py` | Web lane WASM shell builder (`target/web-stage`) |
| `docs/screenshots/<platform>/` | Committed capture trees: `windows`, `linux`, `macos`, `web`, `tui` |

Never hand-edit a generated file — run the generator.

## Step 1 — Mechanical verification & automated glitch sweep

Run the mechanical manifest and gallery integrity checks, followed by the automated visual glitch heuristics sweep across all 5 platforms:

```powershell
python scripts/update_screenshot_gallery.py --verify; echo "EXIT: $LASTEXITCODE"
python scripts/update_screenshot_gallery.py --stats          # per-lane coverage counts
python scripts/audit_visual_glitches.py --lane all          # automated visual gutter & bound linter
```

- `--verify` regenerates the manifest/gallery from disk, then checks that every referenced capture exists and meets the size rules. A PASS only proves references resolve — **it says nothing about visual quality or correctness**, which is why Steps 2 and 3 are mandatory.
- `audit_visual_glitches.py --lane all` scans all 5 lanes for container collapse gutters (std < 0.25 on lower 55%), degenerate window bounds (<200x90px), contrast white-trough defects, and uncropped 1280x800 desktop viewports on widget captures.
- You can also run the mechanical check through `native-gui-mcp`: `cargo run -p native-gui-mcp -- --tool gallery_verify`.

If the run produced a timestamp-only diff (no capture changed), restore the churn so the review stays read-only:

```powershell
git diff --stat -- docs/screenshots/manifest.json docs/screenshot-gallery.md
git restore -- docs/screenshots/manifest.json docs/screenshot-gallery.md docs/screenshots/widgets/manifest.json
```

## Step 2 — 5-Lane matrix inventory

Read the manifest `summary` (or run `--stats`). Every example must be evaluated across **all 5 platform lanes**:

1. **windows (Win32)**: Native Win32 standard controls (BUTTON, EDIT, STATIC, COMBOBOX, SysListView32, SysTreeView32). Fully verifiable on Windows host (build + capture + visual).
2. **linux (GTK4)**: Reference GTK4 implementation (`gtk4`, `cairo`, `libadwaita`). Captured via Xvfb; compare consistency from any host, mark runtime findings lane-pending if off Linux.
3. **macos (Cocoa)**: Native AppKit controls (`NSWindow`, `NSButton`, `NSTextField`, `NSTableView`). Window-scoped and size-validated. Compile/test claims belong to `macos-verify`.
4. **web (WASM)**: WebAssembly / HTML5 semantic DOM (`<button>`, `<input>`, `<select>`, `<canvas>`, flexbox). Captured in bare mode at 1280x800 CSS viewport (DPR 1); widget screens are cropped to `.ng-window` bounds.
5. **tui (Cell Grid)**: Headless terminal cell-grid substrate (UTF-8 double-box frames, ANSI color attributes, block elements). Evaluated for character alignment, borders, and ASCII/half-block fallbacks.

## Step 3 — Visual sweep & defect taxonomy

> [!NOTE]
> **Improved Verification Protocol (B-1520)**: Any example utilizing `ThemeOverride::FontSize` or complex custom padding MUST include a layout verification step. Before review, ensure that the minimum size constraints (`set_min_size`) for such widgets are explicitly set in code, and verify that the layout bounds are sufficient to prevent text clipping across all supported backends.

Open captures across the gallery. Do not look only at desktop OS frames: inspect the corresponding Web and TUI captures side-by-side.

### Defect Classes

| Class | What it looks like | Impact / Severity |
|---|---|---|
| **Degraded Placeholder Cop-Out** | Dashed placeholder box or "unsupported on lane" text (e.g. `[degraded capability placeholder]`, "In Development (Web)") where a native, HTML5, or terminal affordance exists (e.g. `<select multiple>` for MultiSelect, `<input type="number">` for SpinBox, `<canvas>` for VulkanCanvas 3D cube, font dropdowns for FontDialog, half-block/ASCII art for Image). | **High / Parity Bug**: An agent cop-out avoiding implementation. Must be flagged as an actionable parity gap. |
| **Missing Control Interactive Affordances** | Control is present but lacks standard interactive visual cues: SpinBox missing up/down stepper arrows; ComboBox missing dropdown disclosure chevron; Checkbox missing check mark; RadioButton missing selected dot; TabControl missing active tab highlight or border. | **High / Defect**: Control appears non-interactive, broken, or ambiguous to the user. |
| **Unstyled / "Trashy" Controls & Broken Fallbacks** | Raw browser controls or unstyled terminal blocks lacking Native GUI styling; toolbar buttons rendering as plain unpadded raw text buttons without icons instead of a sleek tool strip with system art or Unicode symbol fallbacks (✂ 📋 💾 🔍 ℹ ⚙ 📁 🖨️). | **Medium / Polish Defect**: Violates professional presentation and platform polish. |
| **Button / Label Wrapping & Descender Clipping** | Action buttons (e.g. "Don't Save" in `gui_dialog_confirm`) wrapping text into two lines (`Don't\nSave`) with font descenders ('g', 'p', 'y', 'q') sliced off or colliding with button padding/borders. Single-line labels prematurely truncating or wrapping due to crushed widths. | **High / Layout Glitch**: Distorts dialog geometry and impairs readability. |
| **Aspect Ratio Distortion & Image Stretching** | Thumbnails, gallery cards, or screenshot frames forced into unnatural aspect ratios, vertically or horizontally stretched or squashed (e.g. wide 360×140 dialogs/controls forced into 140×180 squares, vertically stretched text glyphs, non-square checkboxes, oval radio dots, or missing `height: auto !important` / `object-fit: contain` in matrix tables or book stylesheets). | **High / Visual Glitch**: Severely distorts native GUI proportions, text rendering, and control geometries. |
| **Deficient / Non-Demonstrative Examples** | An example app that fails to demonstrate the widget's fundamental purpose: a RadioButton example with only 1 radio button (impossible to demonstrate mutual exclusion!); a SplitPane with empty panes; a ComboBox with only 1 option; a Tabs example with only 1 tab. | **Medium / Quality Defect**: Example code does not adequately test or document the control. |
| **Cross-Lane Scale, Crop & Viewport Discrepancies** | Widget screenshots captured as giant 1280x800 blank viewports with tiny widgets lost in the corner vs tight window crops; uncropped desktop decorations; or clipped widgets cut off by viewport edge. | **Medium / Visual Defect**: Broken visual consistency across gallery columns. |
| **Coordinate & Alignment Inversions** | Widgets positioned or aligned inconsistently across platforms due to inverted coordinate systems (e.g. Cocoa coordinate origin `isFlipped = false` placing widgets at bottom-left when Win32, GTK, and Web align top-left or centered). | **High / Parity Bug**: Inverted vertical coordinates distort cross-platform layouts. |
| **Blank / Uniform** | Single-color image, missing window decorations, unpainted client area. | **Critical / Broken**: Capture failed or window never painted. |
| **Contamination** | Editor, terminal, desktop wallpaper, or wrong window captured instead of the example app. | **Critical / Broken**: Capture tooling failure. |
| **Dead Zone** | Window frame (caption buttons) ends well before the image edge — the crop is larger than the app window. | **High / Tooling Defect**: Window-finding or crop bounding failure. |
| **Layout Gutter** | Window is full size but content occupies only a strip or corner; the rest (60%+) is an unpainted monochromatic desert. | **High / Layout Bug**: Container failed to expand, flex-grow missing, or constraints collapsed. |
| **Missing Children** | Panes, rows, or siblings absent from a container that should lay them out (e.g. left tree pane missing from file manager). | **Critical / Layout Bug**: Layout engine failed to mount or position child widgets. |
| **Contrast Defect** | Themed foreground/background mismatch (e.g. dark text on dark background, unstyled bright white trough `#f4f4f4` in dark mode). | **High / Theme Bug**: Broken palette propagation. |
| **Stale Asset** | Capture no longer matches current example code (old widget set, old UI, pre-fix state). | **Medium / Stale**: Asset predates code change. |
| **Degenerate Geometry** | Content collapsed to ~1px columns/rows or 0px widget heights/widths. | **Critical / Layout Bug**: Flexbox or intrinsic size calculation underflow. |

### Per-Capture Checklist

For every example row in the gallery:

1. **Title & Caption**: Caption matches the example's window title and intent.
2. **5-Platform Completeness**: All 5 lanes have captured frames or justified "in development" markers.
3. **No Degraded Cop-Outs**: Confirm no widget displays a dashed `[degraded capability placeholder]` when an HTML5, CSS, terminal, or software fallback is feasible.
4. **Interactive Affordances Present**: Checkboxes show check marks, radio buttons show dots, spinboxes have visible stepper arrows, comboboxes have dropdown arrows.
5. **No Text Wrapping or Descender Slicing**: Button text ("Save", "Don't Save", "Cancel") fits cleanly on one line with proper padding; descenders ('p', 'y', 'g', 'q') have comfortable breathing room.
6. **No Foreign / Unpainted Gutters**: Content fills the window appropriately without accidental 60%+ dead-zone deserts.
7. **Cross-Platform Alignment**: Widget is positioned in the same logical quadrant/alignment across all platforms (watch out for macOS bottom-left `isFlipped` flips).
8. **Consistent Framing**: Widget screenshots are tightly window-cropped; app screenshots are standard desktop/viewport framed.
9. **Aspect Ratio & Proportional Fidelity**: Thumbnails and captures preserve their intrinsic native aspect ratio (1:1, 16:9, 4:1 dialogs) without vertical or horizontal stretching, distorted glyphs, or forced square clamping in markdown tables or book PDF/HTML output.

## Step 3B — 5-Lane comparative sweep & defect discrimination

Compare identical examples across all 5 lanes: `docs/screenshots/windows/`, `docs/screenshots/linux/`, `docs/screenshots/macos/`, `docs/screenshots/web/`, and `docs/screenshots/tui/`.

### The Discriminator: True Platform Difference vs. Layout Glitch / Bug

| Dimension | True Platform Difference (Native HIG / OS Convention) | Layout Glitch / Parity Bug (Defect to Log & Fix) |
|---|---|---|
| **Control Shape & Borders** | macOS pill-shaped buttons (`NSRoundedBezelStyle`), Win32 rectangular Fluent/classic buttons, GTK rounded-corner flat buttons, Web CSS border-radius, TUI bracketed buttons `[ Save ]`. | Button crushed to 0px width/height, button label wrapped/truncated while window has excess space, missing button border leading to unclickable invisible zone. |
| **Window Decorations & Menus** | macOS window traffic lights (top-left) + global app menu bar; Win32/GTK top-right caption buttons + in-window menu bar; Web in-page header; TUI ASCII top border banner. | Menu bar overlapping window client area, title bar clipped, window failing to resize children on maximize/restore. |
| **Typography & Metrics** | San Francisco (macOS) vs Segoe UI (Windows) vs Cantarell/DejaVu (Linux) native font metrics, anti-aliasing styles, and baseline alignments; TUI monospace cell grid. | Font descenders cut off ('g', 'p', 'y', 'q' sliced at baseline), label line height truncated, text clipping horizontally when auto-wrap is expected. |
| **Selection & Affordances** | macOS blue/accent pill selection highlight, Win32 solid rectangular highlight, GTK Adwaita selection; native disclosure triangles vs plus/minus glyphs; Web browser accent color. | Checkbox missing check mark when checked, RadioButton missing selected dot, ComboBox missing dropdown arrow, SpinBox missing stepper buttons, TreeView rows overlapping or failing to indent. |
| **Web & TUI Affordances vs Placeholders** | Web using standard semantic HTML elements (`<select multiple>`, `<input type="number">`, `<canvas>`); TUI using Unicode box drawing (`│`, `─`, `┌`, `┐`, `▼`, `▲`) and half-blocks. | Rendering a dashed `[degraded capability placeholder]` or "unsupported on lane" on Web or TUI when the underlying platform can render an equivalent semantic control or ASCII fallback. |
| **Icon Art & Tool Strips** | Win32 native image lists / GDI icons; GTK Adwaita named icon theme; Cocoa SF Symbols / NSImage; Web/TUI Unicode symbol fallbacks (✂, 📋, 💾, 🔍, ⚙). | Raw unstyled buttons with no icons, broken glyph rectangles (tofu ``), or completely unpadded plain text toolbar buttons. |
| **Containers & Sizing** | Native margins and spacing conventions (e.g. macOS 20pt window padding vs Windows 8-12px padding; GTK 12px box spacing). | Container collapsed to 0px height/width, layout gutters (window has huge white unpainted dead zones because container did not expand), children overlapping each other. |
| **Compound Controls** | Win32 UpDown buddy control vs GTK SpinButton arrows vs AppKit NSStepper attached to NSTextField vs Web `<input type="number">` spinner. | Stepper arrows detached or hidden, SpinBox text field 0px wide, slider track missing or thumb rendered outside track boundaries. |
| **Scroll Enclosures** | macOS overlay scrollbars (visible only during scroll) vs Win32 persistent scrollbar track vs GTK auto-hiding scrollbars. | Content clipping without scrollbars enabled, `NSScrollView` / `GtkScrolledWindow` failing to synchronize `documentView` bounds causing blank panes. |

### Decision Rules

1. **If True Platform Difference**:
   - Confirm that the rendering strictly adheres to the native platform's Human Interface Guidelines (HIG) and OS expectations.
   - Preserve native platform fidelity: do **NOT** force foreign styling, faux-native drawn widgets, or artificial homogenizing borders.
   - Ensure the layout remains balanced and legible within the platform's conventions.
2. **If Layout Glitch / Parity Bug / Placeholder Cop-Out**:
   - Treat as an actionable defect.
   - Verify whether the bug is reproduced on current code (Step 4).
   - Log an evidence-backed row in `docs/backlog.md` (Step 5).

## Step 4 — Fresh-capture triage (stale asset vs current-code bug)

Never overwrite repository assets during a review. Build the example, then capture into a scratch directory:

### Win32 Scratch Capture (Windows Host)
```powershell
cargo build --features windows-backend --example <ex>
powershell -ExecutionPolicy Bypass -File scripts\capture_windows_screenshots.ps1 -Example <ex> -SkipBuild -OutputDir 'target\screenshot-review'
```

### Web Scratch Capture (Any Host with Node.js & Headless Browser)
```powershell
python scripts/prepare_web_stage.py
# Verify or inspect in headless browser via target/web-stage or test script
```

### TUI Scratch Capture (Any Host)
```powershell
cargo run -p native-gui-tui --example <ex>
```

### Linux GTK Scratch Capture (Linux Host with Xvfb)
```bash
bash scripts/capture_linux_screenshots.sh --example <ex>
```

### Classification

| Fresh vs stored | Conclusion | Action |
|---|---|---|
| Identical (or same defect) | **Current-code defect** | File a bug row in `docs/backlog.md` with the capture as evidence. |
| Fresh is healthy | **Stale asset** | File a re-capture row (asset predates a code fix). |
| Fresh differs but both imperfect | **Drift / Unresolved bug** | Note drift; file the current-state defect and list the asset for re-capture. |

## Step 5 — File findings in the shared backlog

Follow the claiming rules in `docs/backlog.md`:

1. Re-read the active backlog and take the next free `B-xxx` ID; append rows at the end — never edit another agent's row. Use `docs/archive/backlog-archive.md` only to check completed history and avoid duplicate findings; never claim or reuse an archived ID.
2. Group by root cause, not per file: one row may list many captures when a single layout, theme, or placeholder defect explains them across multiple screens.
3. Reference the owning lane/row:
   - `B-209` / `B-252` — Win32 child layout, reflow, gutters
   - `B-210`…`B-218` — Win32 native affordances (combo arrow, tab strip, steppers, checkbox/radio)
   - `B-230` / `B-253` — Win32 theme application
   - `B-227` / `B-254` — GTK layout & image raster
   - `B-448` — Cocoa capture & AppKit controls
   - `B-1213` — Web showcase, semantic DOM widgets, and affordance styling
   - `B-1192` — TUI cell-grid widgets & terminal affordances
4. Row shape:
   - **Item** = visible symptom + exact asset paths + peer-platform comparison paths + example names.
   - **Source** = `gallery review <date>` + commands that produced the evidence.
   - **Plan** = specific fix, re-capture list, `--verify`, and visual inspection.
   - **Notes** = classification (current-code vs stale vs lane-pending, plus True Platform Difference vs Glitch discrimination).
5. Platform findings you cannot verify from this host (e.g. GTK runtime from Windows, Cocoa off-Mac) are recorded as lane-pending notes, not confirmed code bugs.
6. Before confirming a `done` row as fixed, check that the pictured capture post-dates the fix commit (`git log -1 --format=%h -- <png>` vs the fix). An older capture proves nothing about the fix. Close the row only when the fresh frame, viewed at actual size, shows the fix (`docs/guides/agent-verification-contract.md` §8).

## Step 6 — Generated-doc hygiene & mirror parity

After any asset change (or a fix lane's re-capture):

```bash
python scripts/update_screenshot_gallery.py          # regenerate manifest + gallery
python scripts/update_screenshot_gallery.py --verify # must exit 0
python scripts/check_skill_parity.py --fix           # synchronize .github/skills mirror
```

`docs/screenshot-gallery.md` is the single visual gallery and `docs/examples-index.md` is its text-only examples index; both are consumed by the README and release material — keep them generator-clean.

## Known recurring defect families

| Family | Owner / example rows | Key symptoms to check |
|---|---|---|
| Win32 child layout, reflow, gutters, missing children | B-209, B-252 | Unpainted dead-zone gutters, containers not filling window, missing child panes. |
| Win32 native affordances | B-210…B-218 | ComboBox dropdown arrow, Tab strip headers, SpinBox UpDown steppers, Checkbox/Radio indicators. |
| Win32 theme application | B-230, B-253 | White trough in dark mode, light text on light backgrounds, non-client caption contrast. |
| GTK asset gaps & staleness | B-227, B-254 | Xvfb scaling, icon theme availability, Adwaita dark-mode inheritance. |
| Cocoa coordinate flips & descender clipping | B-446, B-447, B-448 | Inverted bottom-left layout origin (`isFlipped = false`), sliced font descenders on buttons. |
| Web semantic affordances & CSS polish | B-1213, B-1448 | Hidden SpinBox stepper buttons (`-webkit-inner-spin-button`), raw unstyled buttons, uncropped 1280x800 widget viewports. |
| Web & TUI placeholder cop-outs | B-1213, B-1192 | Dashed `[degraded capability placeholder]` shown for FontDialog, MultiSelect, VulkanCanvas, Image, SpinBox. |
| Dialog button wrapping & descender clipping | B-1448 | "Don't Save" wrapped into "Don't\nSave" with clipped descenders on confirmation dialogs. |
| Single-option / deficient examples | B-1319 | Radio button example with only 1 button, ComboBox with 1 item, SplitPane with empty panes. |

## Report format

- **Lanes reviewed**: platforms (Win32, GTK4, Cocoa, Web, TUI), captured/total, verification commands.
- **Defects confirmed**: asset path → class → evidence (fresh vs stored) + cross-platform comparative observations.
- **Placeholder cop-outs identified**: widgets showing degraded capability placeholders that have viable platform mappings.
- **Visual polish & affordance gaps**: missing spinner arrows, icon fallbacks, clipped button text, deficient examples.
- **Assets classified stale**: path + the fix that obsoleted them.
- **Backlog rows filed**: `B-xxx` IDs with ownership lanes and dependency links.
- **Lane-pending observations**: anything needing another host, with the CI lane that covers it.
