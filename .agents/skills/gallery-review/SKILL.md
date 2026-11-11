---
name: gallery-review
description: 'Review the Native GUI screenshot gallery end to end: verify the generated manifest/gallery output, visually sweep captured platform lanes for layout glitches, compare identical examples across platforms (Win32, GTK4, Cocoa), distinguish true native platform differences from layout glitches/parity bugs, re-capture suspects into scratch storage, and file actionable evidence-backed rows in `docs/backlog.md`.'
argument-hint: '(none — sweeps every captured lane; optionally name an example or lane)'
---

# Screenshot Gallery Review

Reviews the shared screenshot matrix for defects, separates stale assets from current-code bugs, compares rendering across platforms to distinguish intentional OS affordances from layout glitches, and files precise findings in the shared backlog. **This workflow reviews and files — it does not fix backend/layout code unless claimed.** Fixes go through the normal backlog claiming rules.

## Sources of truth

| Artifact | Role |
|---|---|
| `docs/screenshots/manifest.json` | Machine manifest: per-example × per-platform status, path, size. **Generated** |
| `docs/screenshots/widgets/manifest.json` | Legacy GTK widget manifest for `verify_screenshot_manifest.sh`. **Generated** |
| `docs/screenshot-gallery.md` | The single screenshot gallery: canonical 5-platform matrix. **Generated** |
| `docs/examples-index.md` | Text-only examples index; generated twin tables between HTML comment markers. **Generated** |
| `docs/quality/testing-matrix.md` | Canonical live test matrix + capture procedures. Hand-maintained |
| `scripts/update_screenshot_gallery.py` | Generator/verifier (`--verify`, `--stats`) |
| `scripts/capture_windows_screenshots.ps1` | Win32 lane capture (window-scoped, never desktop) |
| `scripts/capture_linux_screenshots.sh`, `scripts/capture_gui_widget_screenshots.sh` | GTK lane (Xvfb) |
| `scripts/capture_macos_screenshots.sh` | macOS lane (host-dependent); the script validates window-scoped PNGs (B-448) |
| `scripts/crop_macos_screenshots.py` | macOS crop/audit utility for legacy full-desktop PNGs (dry-run, then `--write`) |

Never hand-edit a generated file — run the generator.

## Step 1 — Mechanical verification

```powershell
python scripts/update_screenshot_gallery.py --verify; echo "EXIT: $LASTEXITCODE"
python scripts/update_screenshot_gallery.py --stats          # per-lane coverage counts
```

`--verify` regenerates the manifest/gallery from disk, then checks that every referenced capture exists and meets the size rules. A PASS only proves references resolve — **it says nothing about image content**, which is why Step 3 exists.

You can run the same mechanical check through `native-gui-mcp`: `cargo run -p native-gui-mcp -- --tool gallery_verify` (capped output; the same script behind it).

If the run produced a timestamp-only diff (no capture changed), restore the churn so the review stays read-only:

```powershell
git diff --stat -- docs/screenshots/manifest.json docs/screenshot-gallery.md
git restore -- docs/screenshots/manifest.json docs/screenshot-gallery.md docs/screenshots/widgets/manifest.json
```

## Step 2 — Lane coverage inventory

Read the manifest `summary` (or run `--stats`). Lane rules:

- **windows (Win32)** — fully verifiable on a Windows host (build + capture + visual).
- **linux (GTK4)** — needs a Linux host with Xvfb; from Windows, compare content/consistency only and mark runtime findings lane-pending.
- **macos (Cocoa)** — captured (49 assets): 31 frames were re-cropped in place (B-446) and 18 are known defective pending an on-Mac re-capture (B-447/B-448). `scripts/capture_macos_screenshots.sh` is window-scoped and size-validated (a desktop grab now fails loudly); legacy assets are repaired with `scripts/crop_macos_screenshots.py` (needs `pillow`+`numpy`). Compile/test claims belong to the `macos-verify` skill.

## Step 3 — Visual sweep & layout glitch inspection

Open every capture that has a real file. `view_image` renders them; for bulk triage on Linux, build a contact sheet (`magick montage`) and inspect outliers at full resolution.

Defect classes to check:

| Class | What it looks like |
|---|---|
| Blank/uniform | Single-color image, no window chrome |
| Contamination | Editor/terminal/desktop content instead of the example window |
| Dead zone | Window frame (caption buttons) ends well before the image edge — the crop is larger than the app window |
| Layout gutter | Window is full size but content occupies only a strip; the rest is unpainted white |
| Missing native affordance | No check box, radio dot, drop-down arrow, stepper arrows, tab strip, link underline |
| Clipped content | Rows/columns/text cut off by the window edge (e.g. keypad missing its right column, text descenders sliced) |
| Missing children | Panes, rows, or siblings absent from a container that should lay them out |
| Contrast defect | Themed foreground/background mismatch (light text on light strip) |
| Stale asset | Capture no longer matches the example source (old widget set, old UI, pre-fix state) |
| Degenerate geometry | Content collapsed to ~1px columns/rows or 0px widget heights |

Pixel probes (dimensions, corners, suspected dead zones):

```powershell
Add-Type -AssemblyName System.Drawing
$b = New-Object System.Drawing.Bitmap 'docs\screenshots\windows\widgets\gui_widget_tabs.png'
"$($b.Width)x$($b.Height)"
foreach ($p in @(@(700,300), @(410,300), @(399,300), @(390,50), @(5,50))) {
  $c = $b.GetPixel($p[0], $p[1]); "($($p[0]),$($p[1])) = R$($c.R) G$($c.G) B$($c.B)"
}
$b.Dispose()
```

Magnified crop for small affordances (sliders, steppers, arrows):

```powershell
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile((Resolve-Path 'docs\screenshots\windows\widgets\gui_widget_slider.png'))
$crop = New-Object System.Drawing.Bitmap 900, 150        # 3x of a 300x50 region
$g = [System.Drawing.Graphics]::FromImage($crop)
$g.InterpolationMode = 'NearestNeighbor'; $g.PixelOffsetMode = 'Half'
$g.DrawImage($src, (New-Object System.Drawing.Rectangle 0,0,900,150), (New-Object System.Drawing.Rectangle 0,38,300,50), 'Pixel')
$g.Dispose(); $crop.Save("$env:TEMP\zoom.png", [System.Drawing.Imaging.ImageFormat]::Png); $crop.Dispose(); $src.Dispose()
```

Per-capture checklist:

1. Caption matches the example's window title.
2. Expected widgets/panes/rows are visible (compare against the example source).
3. Native affordances render (Step 3 table).
4. Nothing is clipped or collapsed (including font descenders: 'g', 'y', 'p', 'q').
5. No foreign window content.
6. No unexplained dead space (dead zone vs layout gutter — caption-button position tells them apart).
7. Theme colors produce readable foreground/background pairs.
8. Every book caption and count that describes this frame (Appendix G atlas, chapter figures) matches what is pictured. A caption covering several lanes is checked against every lane's PNG.
9. No duplicated decoration: a glyph embedded in a label plus a native `set_icon` shows twice.

## Step 3B — Cross-platform comparative sweep & defect discrimination

Whenever reviewing screenshots, do not examine captures in platform isolation. Compare identical examples across platforms (`docs/screenshots/windows/`, `docs/screenshots/linux/`, and `docs/screenshots/macos/`).

### The Discriminator: True Platform Difference vs. Layout Glitch / Bug

When widgets look noticeably different across platforms, evaluate whether the divergence is an intended platform affordance or an unintended rendering defect using this rubric:

| Dimension | True Platform Difference (Native HIG / OS Convention) | Layout Glitch / Parity Bug (Defect to Log & Fix) |
|---|---|---|
| **Control Shape & Borders** | macOS pill-shaped buttons (`NSRoundedBezelStyle`), Win32 rectangular Fluent/classic buttons, GTK rounded-corner flat buttons. | Button crushed to 0px width/height, button label truncated while window has excess space, missing button border leading to unclickable invisible zone. |
| **Window Chrome & Menus** | macOS window traffic lights (top-left) + global app menu bar; Win32/GTK top-right caption buttons + in-window menu bar (`HMENU` / `GtkPopoverMenuBar`). | Menu bar overlapping window client area, title bar clipped, window failing to resize children on maximize/restore. |
| **Typography & Metrics** | San Francisco (macOS) vs Segoe UI (Windows) vs Cantarell/DejaVu (Linux) native font metrics, anti-aliasing styles, and baseline alignments. | Font descenders cut off ('g', 'p', 'y', 'q' sliced at baseline), label line height truncated, text clipping horizontally when auto-wrap is expected. |
| **Selection & Affordances** | macOS blue/accent pill selection highlight, Win32 solid rectangular highlight, GTK Adwaita selection; native disclosure triangles vs plus/minus glyphs. | Checkbox missing check mark when checked, RadioButton missing selected dot, ComboBox missing dropdown arrow, TreeView rows overlapping or failing to indent. |
| **Containers & Sizing** | Native margins and spacing conventions (e.g. macOS 20pt window padding vs Windows 8-12px padding; GTK 12px box spacing). | Container collapsed to 0px height/width, layout gutters (window has huge white unpainted dead zones because container did not expand), children overlapping each other. |
| **Compound Controls** | Win32 UpDown buddy control vs GTK SpinButton arrows vs AppKit NSStepper attached to NSTextField. | Stepper arrows detached or rendering outside the text box, SpinBox text field 0px wide, slider track missing or thumb rendered outside track boundaries. |
| **Scroll Enclosures** | macOS overlay scrollbars (visible only during scroll) vs Win32 persistent scrollbar track vs GTK auto-hiding scrollbars. | Content clipping without scrollbars enabled, `NSScrollView` / `GtkScrolledWindow` failing to synchronize `documentView` bounds causing blank panes. |

### Decision Rules

1. **If True Platform Difference**:
   - Confirm that the rendering strictly adheres to the native platform's Human Interface Guidelines (HIG) and OS expectations.
   - Preserve native platform fidelity: do **NOT** force foreign styling, faux-native drawn widgets, or artificial homogenizing borders.
   - Ensure the layout remains balanced and legible within the platform's conventions.
2. **If Layout Glitch / Parity Bug**:
   - Treat as an actionable defect.
   - Verify whether the bug is reproduced on current code (Step 4).
   - Log an evidence-backed row in `docs/backlog.md` (Step 5) with:
     - Visible symptom and exact paths of both the offending capture and healthy peer-platform captures.
     - Root cause analysis (e.g., container constraint calculation, coordinate inversion `isFlipped`, DPI scaling truncation, missing intrinsic size calculation).
     - Target files and closing host lane.
   - If dispatchable on the active host (e.g., Win32 bug on a Windows host), claim and implement the fix as part of the current wave/cycle, re-capture, and visually verify the resolution. Re-capture into scratch (Step 4) unless the canonical recapture was requested. Close the row only when the fresh frame, viewed at actual size, shows the fix. A code fix without one is recorded as `code fixed, visual pending` (`docs/guides/agent-verification-contract.md` §8).

## Step 4 — Fresh-capture triage (stale asset vs current-code bug)

Never overwrite repository assets during a review. Build the example, then capture into a scratch directory:

```powershell
cargo build --features win32 --example <ex>
powershell -ExecutionPolicy Bypass -File scripts\capture_windows_screenshots.ps1 -Example <ex> -SkipBuild -OutputDir 'target\screenshot-review'
```

Gotchas:

- `-OutputDir` must be **repo-relative** (`Join-Path $RootDir $OutputDir` breaks on absolute paths); `target\` is gitignored, so scratch captures never pollute the repo.
- The script's trailing gallery regeneration only rewrites generated docs (timestamp churn) — restore as in Step 1.
- `-SkipBuild` requires the example binary to exist; build it first.

Classification:

| Fresh vs stored | Conclusion |
|---|---|
| Identical (or same defect) | **Current-code defect** — file it with the fresh capture as evidence |
| Fresh is healthy | **Stale asset** — file a re-capture row (asset predates a fix) |
| Fresh differs but both imperfect | Note drift; file the current-state defect and list the asset for re-capture |

GTK lane equivalent (needs a Linux host): `bash scripts/capture_linux_screenshots.sh` (Xvfb), then `--verify`. macOS captures are host-gated; do not fake them.

## Step 5 — File findings in the shared backlog

Follow the claiming rules in `docs/backlog.md`:

1. Re-read the active backlog and take the next free `B-xxx` ID; append rows at the end — never edit another agent's row. Use `docs/archive/backlog-archive.md` only to check completed history and avoid duplicate findings; never claim or reuse an archived ID. If the archive is empty or unavailable, report the integrity gap instead of treating historical references as open.
2. Group by root cause, not per file: one row may list many captures when a single layout/theme defect explains them.
3. Reference the owning lane/row (`B-209` Win32 auto-layout, `B-230` theme application, `B-219` capture tooling, `B-227` GTK image raster, `B-252`…`B-254` gallery lanes) and add `Depends on …` so the fix lane absorbs the finding.
4. Row shape: **Item** = visible symptom + exact asset paths + peer-platform comparison paths + the example names; **Source** = `gallery review <date>` + the commands that produced the evidence; **Plan** = re-capture list and `--verify`; **Notes** = classification (current-code vs stale vs lane-pending, plus True Platform Difference vs Glitch discrimination).
5. Platform findings you cannot verify from this host (GTK runtime from Windows, Cocoa) are recorded as lane-pending notes, not confirmed code bugs.
6. Before confirming a `done` row as fixed, check that the pictured capture post-dates the fix commit (`git log -1 --format=%h -- <png>` vs the fix). An older capture proves nothing about the fix. When a `done` row's acceptance is contradicted by the current picture, reopen it with a dated note rather than filing a twin.

## Step 6 — Generated-doc hygiene

After any asset change (or a fix lane's re-capture):

```bash
python scripts/update_screenshot_gallery.py          # regenerate manifest + gallery
python scripts/update_screenshot_gallery.py --verify # must exit 0
bash scripts/verify_screenshot_manifest.sh           # legacy GTK manifest contract (Linux/CI)
```

`docs/screenshot-gallery.md` is the single visual gallery and `docs/examples-index.md` is its text-only examples index; both are consumed by the README and release material — keep them generator-clean.

## Known recurring defect families

| Family | Owner / example rows |
|---|---|
| Win32 child layout, reflow, gutters, missing children | B-209, B-252 |
| Win32 native affordances (combo arrow, tab strip, steppers, checkbox/radio) | B-210…B-218 |
| Win32 theme application (brushes, contrast, overlays) | B-230, B-253 |
| Capture tooling (wrong window, contamination, console selection) | B-219, B-220, B-222 |
| GTK asset gaps/staleness | B-227, B-254 |
| Stale captures after example rewrites | B-254 |
| Cross-platform baseline & descender clipping (Cocoa vs Win32 vs GTK) | B-446, B-447 |

## Report format

- **Lanes reviewed**: platform, captured/total, verification commands
- **Defects confirmed**: asset path → class → evidence (fresh vs stored) + cross-platform comparative observations
- **Assets classified stale**: path + the fix that obsoleted them
- **Backlog rows filed**: IDs
- **Lane-pending observations**: anything needing another host, with the CI lane that covers it
