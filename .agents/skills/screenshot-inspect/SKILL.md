---
name: screenshot-inspect
description: 'Recollect platform screenshots, discard unchanged frames against git HEAD, and programmatically audit visual regressions and rendering defects (blank containers, unrendered previews, frozen tour steps, layout collapse).'
argument-hint: 'Optional: --lane <windows|linux|macos|web|tui|all> (default host), --example <name>, --recollect, --showcase, --discard-unchanged'
---

# Screenshot Inspection & Regression Audit

Recollects native platform screenshots, automatically differentiates OS window-frame padding shifts from true content changes, discards (reverts) unchanged frames against git `HEAD`, and programmatically inspects modified captures for regressions, unrendered placeholders, and visual defects.

> [!IMPORTANT]
> **Why mechanical pHash and raw file diffs fail:**
> 1. **DWM Frame Shifts:** On Windows, variations in DWM invisible drop-shadows and window border padding cause exact identical GUI applications to capture at `(W+2, H+2)` compared to another capture host (e.g. `CyberRTX`). Raw image diffs flag every file as changed even when the client area is 100% bit-for-bit identical.
> 2. **Silent Content Collapses:** Applications can capture with identical window bounds but completely blank or unrendered content (e.g. `gui_batch_renamer` with an empty file list, `gui_gpu_paint` with an unpainted canvas, `gui_wizard` with an empty setup page, or `gui_markdown_editor` with an unrendered preview block).
> 3. **Frozen Showcase Steps:** Multi-step action tours can fail to drive transitions, capturing identical byte frames repeatedly across different actions (e.g. `gui_log_viewer` navigation steps).
>
> This skill normalizes framing artifacts, reverts genuinely identical captures, and flags real visual defects.

---

## Tooling & Scripts

| Script | Purpose |
|---|---|
| `scripts/inspect_screenshots.py` | Automated inspection engine: recollects platform screenshots by default, normalizes frames, reverts identical files, and flags defects (`--discard-unchanged`, `--lane`, `--example`, `--no-recollect`, `--json`, `--self-test`). |
| `scripts/capture_macos_screenshots.sh` | macOS Cocoa capture harness (`--category all`, `--showcase`, `--skip-build`). |
| `scripts/capture_windows_screenshots.ps1` | Win32 screenshot capture harness (`-Category All`, `-Showcase`, `-SkipBuild`). |
| `scripts/capture_linux_screenshots.sh` | Linux GTK capture harness. |
| `scripts/audit_visual_glitches.py` | Heuristics linter for layout gutters and degenerate geometry (`--lane all`). |
| `scripts/visual_regression.py` | Blessed pHash baseline verifier. |

---

## Step 1 — Recollect Screenshots

> [!IMPORTANT]
> **Always recollect screenshots first before auditing.**
> The screenshot inspection workflow requires fresh platform captures taken from the running host.

Build all example binaries with the native backend once, then recollect:

### On macOS:
```bash
# Pre-build all examples once
cargo build --features cocoa-backend --examples

# Capture standard categories (Widgets, Apps, Demos)
bash scripts/capture_macos_screenshots.sh --category all --skip-build

# Capture showcase tour steps
bash scripts/capture_macos_screenshots.sh --showcase --skip-build
```

### On Windows:
```powershell
# Pre-build all examples once
cargo build --features windows-backend --examples

# Capture standard categories (Widgets, Apps, Demos)
powershell -ExecutionPolicy Bypass -File scripts/capture_windows_screenshots.ps1 -Category All -SkipBuild

# Capture showcase tour steps
powershell -ExecutionPolicy Bypass -File scripts/capture_windows_screenshots.ps1 -Showcase -SkipBuild
```

### On Linux:
```bash
# Pre-build all examples once
cargo build --features gtk-backend --examples

# Capture standard categories
bash scripts/capture_linux_screenshots.sh
```

### Or Run End-to-End via Inspection Engine:
```bash
# Automatically runs native platform capture on the host, discards unchanged frames, and audits defects
python scripts/inspect_screenshots.py --discard-unchanged
```

---

## Step 2 — Discard Unchanged Frames Against Git HEAD

Run `scripts/inspect_screenshots.py` with `--discard-unchanged`. The tool extracts the inner client area (excluding the 32px OS title bar and 8px window borders), normalizes for DWM border offsets, filters out sub-0.15% noise (such as 1px blinking carets and live clock timers), and automatically reverts clean frames via `git checkout`:

```bash
python scripts/inspect_screenshots.py --discard-unchanged
```

Any capture whose GUI content is identical to the committed baseline in git `HEAD` is immediately reverted, leaving only frames with real visual changes in the working directory.

---

## Step 3 — Automated Defect & Regression Audit

The inspection engine automatically scans the remaining modified frames for known regression signatures:

1. **`BLANK_CONTAINER_REGRESSION`**:
   - **Pattern:** The client area collapses to a solid white, gray, or black surface (drastic drop in color palette from $>50$ colors in `HEAD` to $\le 5$ in fresh capture).
   - **Examples:**
     - `gui_batch_renamer`: Empty white panel instead of populated file entries and rename previews.
     - `gui_gpu_paint`: Solid white canvas due to missing `--features vulkan-demo`.
     - `gui_wizard`: Solid dark background on Page 1 with missing welcome headings and controls.
2. **`UNRENDERED_PLACEHOLDER_BLOCK`**:
   - **Pattern:** A major sub-panel or container region ($>20\%$ of client area) is replaced by an unformatted solid placeholder block.
   - **Examples:**
     - `gui_markdown_editor`: Preview pane renders as a flat gray block `(246, 246, 246)` instead of formatted RichText/HTML.
     - `gui_sqlite_explorer` / `gui_csv_editor` (`next-page.png`): Result grid renders as an unpopulated gray area on page transitions.
3. **`FROZEN_SHOWCASE_STEPS`**:
   - **Pattern:** Multiple consecutive action tour steps produce byte-identical images or identical pHashes despite triggering navigation or state actions.
   - **Example:**
     - `gui_log_viewer`: `filter-all`, `nav-newer`, `nav-start`, and `nav-tail` capturing the exact same 44,616-byte frame.
4. **`DEGENERATE_WINDOW_BOUNDS` / `CONTAINER_COLLAPSE`**:
   - **Pattern:** Collapsed container dimensions or dead-zone unpainted layout gutters detected via `scripts/audit_visual_glitches.py`.

---

## Step 4 — Visual Triage & Defect Ledger

For every flagged defect:
1. Generate side-by-side comparisons against `HEAD`:
   ```bash
   # Compares HEAD on left against fresh capture on right
   python scripts/inspect_screenshots.py --json > target/inspection_report.json
   ```
2. Classify root cause:
   - **Missing Build Feature:** e.g. Vulkan or TLS feature omitted during build.
   - **Environment Variable / Fixture Misconfiguration:** e.g. path passed to an app that expected sample data.
   - **Layout / Async Dispatch Bug:** e.g. event loop skipped `Ui::pre_dispatch` or secondary window resize collapsed container.
3. Record findings in `docs/backlog.md` with screenshot paths, affected bounding boxes, and reproduction commands.

---

## Quality Gates

- [ ] Screenshots are freshly recollected on the active host platform.
- [ ] Unchanged frames matching git `HEAD` are discarded (`git checkout`).
- [ ] Framing shifts (+2w, +2h) are properly isolated from client area evaluation.
- [ ] Blank containers, unrendered preview blocks, and frozen showcase steps are flagged.
- [ ] No unreviewed captures or regressions are committed.
