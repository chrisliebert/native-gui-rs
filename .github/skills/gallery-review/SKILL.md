---
name: gallery-review
description: 'Review the native-gui-rs screenshot gallery end to end: verify the generated manifest/gallery output, visually sweep every captured platform lane for defective captures (blank, contaminated, clipped, missing native affordances, stale), re-capture suspects into a scratch directory to separate stale assets from current-code bugs, and file evidence-backed rows in `docs/backlog.md`. Use for "review the gallery", "analyze the screenshots", screenshot QA/triage, or before release/marketing material embeds captures.'
argument-hint: '(none — sweeps every captured lane; optionally name an example or lane)'
---

# Screenshot Gallery Review

Reviews the shared screenshot matrix for defects, separates stale assets from current-code bugs, and files precise findings in the shared backlog. **This workflow reviews and files — it does not fix backend/layout code.** Fixes go through the normal backlog claiming rules.

## Sources of truth

| Artifact | Role |
|---|---|
| `docs/screenshots/manifest.json` | Machine manifest: per-example × per-platform status, path, size. **Generated** |
| `docs/screenshots/widgets/manifest.json` | Widget manifest for `verify_screenshot_manifest.sh`. **Generated, not committed** |
| `docs/screenshot-gallery.md` | The single screenshot gallery: canonical multi-lane matrix (two GTK4 lanes). **Generated** |
| `docs/example-gallery.md` | Text-only examples index; generated twin tables between HTML comment markers. **Generated** |
| `docs/testing-matrix.md` | Canonical live test matrix + capture procedures. Hand-maintained |
| `scripts/update_screenshot_gallery.py` | Generator/verifier (`--verify`, `--stats`) |
| `scripts/capture_windows_screenshots.ps1` | Win32 lane capture (window-scoped, never desktop) |
| `scripts/capture_linux_screenshots.sh`, `scripts/capture_gui_widget_screenshots.sh` | GTK lane (Xvfb) |
| `scripts/capture_linux_xfce4_screenshots.sh`, `scripts/xwd_to_png.py` | GTK live-desktop lane (XFCE4/X11 host) |
| `scripts/capture_macos_screenshots.sh`, `scripts/capture_mobile_screenshots.sh` | macOS/mobile lanes (host-dependent); the macOS script validates window-scoped PNGs (B-448) |
| `scripts/crop_macos_screenshots.py` | macOS crop/audit utility for legacy full-desktop PNGs (dry-run, then `--write`) |

Never hand-edit a generated file — run the generator.

Executable form: the `gallery_verify` MCP tool wraps `scripts/update_screenshot_gallery.py --verify` and returns status, duration, the failing excerpt, and the log path.

## Step 1 — Mechanical verification

```powershell
python scripts/update_screenshot_gallery.py --verify; echo "EXIT: $LASTEXITCODE"
python scripts/update_screenshot_gallery.py --stats          # per-lane coverage counts
```

`--verify` regenerates the manifest/gallery from disk, then checks that every referenced capture exists and meets the size rules. A PASS only proves references resolve — **it says nothing about image content**, which is why Step 3 exists.

If the run produced a timestamp-only diff (no capture changed), restore the churn so the review stays read-only:

```powershell
git diff --stat -- docs/screenshots/manifest.json docs/screenshot-gallery.md
git restore -- docs/screenshots/manifest.json docs/screenshot-gallery.md docs/screenshots/widgets/manifest.json
```

## Step 2 — Lane coverage inventory

Read the manifest `summary` (or run `--stats`). Counts move with every re-capture —
the numbers below record the 2026-09-20 state of 57 examples, so treat them as the
shape to expect and let `--stats` decide. Lane rules:

- **windows (Win32)** — fully verifiable on a Windows host (build + capture + visual). Currently 53/57: the three never-captured cells of B-495 (`gui_calendar_planner`, `gui_folder_watcher`, `gui_spreadsheet`) plus `gui_showcase` (B-513); re-capture in the B-460 re-baseline batch.
- **linux (GTK4)** — headless reference lane; needs a Linux host with Xvfb; from Windows, compare content/consistency only and mark runtime findings lane-pending. Currently 55/57: `gui_preferences` (B-489) and `gui_showcase` (B-513 — the wrong-folder destination bug is fixed; the cell is captured with the B-489 batch).
- **linux-xfce4 (GTK4)** — live-desktop host lane captured on a real XFCE4/X11 session. Currently 57/57, including the `gui_photo_gallery` cell that B-473 unblocked. Re-capture on that host with `bash scripts/capture_linux_xfce4_screenshots.sh --example <name>` (needs wmctrl + xwd + Pillow); captures are PID-scoped and cropped clear of the panel, so a whole-desktop grab is impossible by construction.
- **macos (Cocoa)** — currently 31/57 committed assets. The 18 defective cells (one leaked frame included) were quarantined/deleted under B-447/B-448/B-480 and must be re-captured on a Mac through the hardened `scripts/capture_macos_screenshots.sh` (window-scoped, size-validated — a desktop grab now fails loudly); legacy assets are repaired with `scripts/crop_macos_screenshots.py` (needs `pillow`+`numpy`). Count defects from the manifest, never from leftover files. Compile/test claims belong to the `macos-verify` skill.
- **android / ios** — `planned`; no captures expected. Do not file defects against empty lanes.

## Step 3 — Visual sweep

Open every capture that has a real file. `view_image` renders them; for bulk triage on Linux, build a contact sheet (`magick montage`) and inspect outliers at full resolution.

Defect classes to check:

| Class | What it looks like |
|---|---|
| Blank/uniform | Single-color image, no window chrome |
| Contamination | Editor/terminal/desktop content instead of the example window |
| Dead zone | Window frame (caption buttons) ends well before the image edge — the crop is larger than the app window |
| Layout gutter | Window is full size but content occupies only a strip; the rest is unpainted white |
| Missing native affordance | No check box, radio dot, drop-down arrow, stepper arrows, tab strip, link underline |
| Clipped content | Rows/columns/text cut off by the window edge (e.g. keypad missing its right column) |
| Missing children | Panes, rows, or siblings absent from a container that should lay them out |
| Contrast defect | Themed foreground/background mismatch (light text on light strip) |
| Stale asset | Capture no longer matches the example source (old widget set, old UI, pre-fix state) |
| Degenerate geometry | Content collapsed to ~1px columns/rows |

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
4. Nothing is clipped or collapsed.
5. No foreign window content.
6. No unexplained dead space (dead zone vs layout gutter — the caption-button position tells them apart).
7. Theme colors produce readable foreground/background pairs.

## Step 4 — Fresh-capture triage (stale asset vs current-code bug)

Never overwrite repository assets during a review. Build the example, then capture into a scratch directory:

```powershell
cargo build --features windows-backend --example <ex>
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

GTK lane equivalent (needs a Linux host): `bash scripts/capture_linux_screenshots.sh` (Xvfb), then `--verify`. Mobile/macOS captures are host-gated; do not fake them.

## Step 5 — File findings in the shared backlog

Follow the claiming rules in `docs/backlog.md`:

1. Re-read the tail of the backlog and take the next free `B-xxx` IDs; append rows at the end — never edit another agent's row.
2. Group by root cause, not per file: one row may list many captures when a single layout/theme defect explains them.
3. Reference the owning lane/row (`B-209` Win32 auto-layout, `B-230` theme application, `B-219` capture tooling, `B-227` GTK image raster, `B-252`…`B-254` gallery lanes) and add `Depends on …` so the fix lane absorbs the finding.
4. Row shape: **Item** = visible symptom + exact asset paths + the example names; **Source** = `gallery review <date>` + the commands that produced the evidence; **Plan** = re-capture list and `--verify`; **Notes** = classification (current-code vs stale vs lane-pending).
5. Platform findings you cannot verify from this host (GTK runtime from Windows, Cocoa) are recorded as lane-pending notes, not confirmed code bugs.

## Step 6 — Generated-doc hygiene

After any asset change (or a fix lane's re-capture):

```bash
python scripts/update_screenshot_gallery.py          # regenerate manifest + gallery
python scripts/update_screenshot_gallery.py --verify # must exit 0
bash scripts/verify_screenshot_manifest.sh           # legacy GTK manifest contract (Linux/CI)
```

`docs/screenshot-gallery.md` is the single visual gallery and `docs/example-gallery.md` is its text-only examples index; both are consumed by the README and release material — keep them generator-clean.

## Known recurring defect families

| Family | Owner / example rows |
|---|---|
| Win32 child layout, reflow, gutters, missing children | B-209, B-252 |
| Win32 native affordances (combo arrow, tab strip, steppers, checkbox/radio) | B-210…B-218 |
| Win32 theme application (brushes, contrast, overlays) | B-230, B-253 |
| Capture tooling (wrong window, contamination, console selection) | B-219, B-220, B-222 |
| GTK asset gaps/staleness | B-227, B-254 |
| Stale captures after example rewrites | B-254 |

## Report format

- **Lanes reviewed**: platform, captured/total, verification commands
- **Defects confirmed**: asset path → class → evidence (fresh vs stored)
- **Assets classified stale**: path + the fix that obsoleted them
- **Backlog rows filed**: IDs
- **Lane-pending observations**: anything needing another host, with the CI lane that covers it
