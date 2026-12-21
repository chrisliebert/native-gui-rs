---
name: screenshot-review
description: 'Run Native GUI platform test-matrix cells (L0-L4 across Mock, Win32, GTK4, Cocoa, Web, TUI including macOS cross-target compilation checks), recollect serialized native screenshots, discard unchanged frames against git HEAD, run automated visual glitch and regression audits, sweep the 5-platform gallery side-by-side (distinguishing true OS affordances from layout/parity bugs), re-capture suspects into scratch storage, and file evidence-backed backlog rows.'
argument-hint: 'Optional: --lane <windows|linux|macos|web|tui|all> (default host), --example <name>, --recollect, --showcase, --discard-unchanged, --matrix-only'
---

# Screenshot Review & Platform Verification Matrix

Combines Native GUI's platform verification matrix (`L0`–`L4` across Mock, GTK4, Win32, Cocoa, Web, TUI), automated screenshot recollection and delta-regression filtering, and comparative 5-platform visual gallery inspection into one end-to-end quality workflow.

All status, visual-evidence, and closing claims follow [`docs/guides/agent-verification-contract.md`](../../../docs/guides/agent-verification-contract.md). Never treat `--verify` exit `0`, `visual_regression.py` pass counts, or an unpainted placeholder box as visual proof — open changed frames at actual size across peer lanes.

> [!IMPORTANT]
> **Do not ask the user questions during matrix detection or visual sweeps.** Auto-detect the host platform and installed tooling, run all runnable verification cells and capture checks locally, flag non-host cells as `ci-only` / `compile-only` / `not run (<reason>)`, and file concrete findings in `$NATIVE_GUI_PLANNING_DIR/backlog.md`.

## Setup

The backlog is not in this repository. `scripts/planning_dir.py` resolves it in this order:

1. `NATIVE_GUI_PLANNING_DIR` when that variable is set
2. interactive prompt on a TTY (or ask the user directly in an interactive agent session) when unset
3. `<parent-of-this-repo>/native-gui-docs` fallback for non-interactive/CI runs

`python scripts/check_backlog.py` skips in non-interactive runs when that folder is missing. Before filing rows, confirm `NATIVE_GUI_PLANNING_DIR` is set (ask the user for the path once if unset in an interactive session), and link any matching GitHub issues in `Source` as `GH: #N`. Confirm with `python scripts/check_backlog.py --no-prompt` (a skip line means the folder was not found).

To check whether a code change breaks example screenshots without rewriting the blessed gallery:

```bash
python scripts/inspect_screenshots.py --scratch --lane windows
python scripts/inspect_screenshots.py --scratch --lane windows --example gui_widget_button
```

`--scratch` captures into `target/screenshot-review/<lane>/` and compares those frames to `docs/screenshots/<lane>/` at git `HEAD`. It does not check the gallery back out. `python scripts/inspect_screenshots.py --recollect --discard-unchanged` rewrites `docs/screenshots/` and is only for a requested recapture or `/dev-cycle` Phases 2 and 8.

---

## Sources of Truth & Tooling

| Artifact / Script | Role |
|---|---|
| `docs/quality/testing-matrix.md` | Canonical live test matrix (`MATRIX-001`…`MATRIX-007`, `L0`–`L4`) and capture rules |
| `docs/quality/visual-regression.md` | Blessed pHash baseline update and re-blessing policy |
| `docs/guides/agent-verification-contract.md` | Verification, owning-target, platform-status, and visual-evidence contract |
| `docs/screenshots/manifest.json` | Machine manifest: per-example × per-platform status, path, size (**generated**) |
| `docs/screenshots/widgets/manifest.json` | Legacy GTK widget manifest verified by `verify_screenshot_manifest.sh` (**generated**) |
| `docs/screenshot-gallery.md` | Canonical 5-platform screenshot matrix (`windows`, `linux`, `macos`, `web`, `tui`) (**generated**) |
| `docs/examples-index.md` | Text-only examples index generated alongside the gallery (**generated**) |
| `scripts/inspect_screenshots.py` | Automated inspection engine: recollects host captures, strips frame/DWM offsets, discards unchanged frames vs git `HEAD` (`--discard-unchanged`, `--recollect`, `--lane`, `--example`, `--json`) |
| `scripts/audit_visual_glitches.py` | Automated layout-gutter, bounds, contrast, and widget-crop linter (`--lane all`, `--json`) |
| `scripts/visual_regression.py` | Perceptual hash (pHash) regression check against `docs/screenshots/baselines/` |
| `scripts/update_screenshot_gallery.py` | Regenerates `manifest.json` / `docs/screenshot-gallery.md` and verifies references (`--verify`, `--stats`) |
| `scripts/capture_macos_screenshots.sh` | macOS Cocoa capture harness (window-scoped, size-validated; `--category all`, `--showcase`, `--example`, `--skip-build`) |
| `scripts/capture_windows_screenshots.ps1` | Win32 capture harness (window-scoped, `-Category All`, `-Showcase`, `-Example`, `-OutputDir`) |
| `scripts/capture_linux_screenshots.sh` | Linux GTK4 capture harness (Xvfb app/demo captures) |
| `scripts/capture_gui_widget_screenshots.sh` | Linux GTK4 widget capture harness |
| `scripts/capture_web_screenshots.sh` | Web WASM capture harness (`scripts/prepare_web_stage.py`) |
| `scripts/capture_tui_screenshots.sh` | TUI ANSI/cell-grid capture harness |
| `scripts/run_widget_examples_headless.sh` | Linux GTK4 L3 headless smoke runner under `xvfb-run` |
| `scripts/run_windows_widget_examples.ps1` | Windows Win32 L3 widget smoke runner |
| `scripts/verify_screenshot_manifest.sh` | GTK widget manifest verifier |
| `scripts/check_skill_parity.py` | Ensures `.agents/skills` and `.github/skills` stay byte-identical (`--fix`) |

Never hand-edit a generated manifest or gallery file — run `scripts/update_screenshot_gallery.py`.

---

## Part A — Host Test Matrix & Cross-Target Verification (`L0`–`L4`)

Determine which `MATRIX-001`…`MATRIX-007` cells run on the current host, run every runnable level locally, and record the actual platform state (`runtime-verified`, `compile-only`, `ci-only`, or `not run (<reason>)`). Unless `--matrix-only` was requested, continue into Parts B and C after verifying the host build/test baseline.

### A1. Detect Platform & Tooling

```bash
uname -s                 # Linux | Darwin | MINGW* / MSYS* / CYGWIN*
rustc -vV | grep host    # target triple (e.g. aarch64-apple-darwin)
for c in cargo nextest xvfb-run pkg-config magick convert timeout pwsh; do
  command -v "$c" >/dev/null 2>&1 && echo "$c=yes" || echo "$c=no"
done
pkg-config --exists gtk4 && echo gtk4=yes || echo gtk4=no
```

Map OS: `Linux` → Linux, `Darwin` → macOS, `MINGW*`/`MSYS*`/`CYGWIN*` → Windows.

Pick the test runner (with fallback):
```bash
RUNNER="cargo test"
if command -v nextest >/dev/null 2>&1; then
  RUNNER="cargo nextest run --profile ci"
fi
```
A test that passes only on retry (nextest `ci` profile `retries = 1` marks it `FLAKY`) is a finding to record per `docs/guides/agent-verification-contract.md` §6, not a clean pass.

### A2. Platform Matrix Map & `native-gui-mcp` Shortcut

| OS | Runnable locally | CI-only / other-host |
|---|---|---|
| Linux | `MATRIX-001` Mock (`L0`–`L2`), `MATRIX-002` GTK4 X11 (`L0`–`L4`); `MATRIX-003` Wayland deferred → skip | `MATRIX-004`/`005` Win32, `MATRIX-006`/`007` Cocoa runtime (Cocoa `L0` cross-check available off-Mac) |
| Windows | `MATRIX-004` Mock (`L0`–`L2`), `MATRIX-005` Win32 (`L0`–`L3`, plus Win32 L4 captures) | `MATRIX-001`/`002` GTK4, `MATRIX-006`/`007` Cocoa runtime (Cocoa `L0` cross-check available off-Mac) |
| macOS | `MATRIX-006` Mock (`L0`–`L2`), `MATRIX-007` Cocoa (`L0`–`L3`, `cocoa_contracts`, plus macOS L4 captures) | `MATRIX-001`/`002` GTK4, `MATRIX-004`/`005` Win32 |

`native-gui-mcp` mirrors these lane rules in data: `verification_plan {changed_paths}` selects lanes for a diff and `run_lane`, `example_run`, and `gallery_verify` run them with capped logs (`cargo run -p native-gui-mcp -- --tool verification_plan --args-file plan.json`).

### A3. Run Runnable Levels in Order

Stop at the first failure, fix or record it per `docs/guides/agent-verification-contract.md` §2 and §11, and always run the owning target for example/backend changes (plain `cargo test` compiles `examples/*.rs` without executing their `#[test]` functions; a filter reporting `0 passed` ran nothing).

**Mock cell (all hosts):**
1. `$RUNNER` (or `cargo test -p native-gui-core -p native-gui-mock -p native-gui`) — `L1`–`L2` headless Mock suite.
2. `cargo check -p native-gui-examples --examples` — `L0` default features.
3. `cargo test -p native-gui-examples --examples` (or `--example mock_<app>` for one app) — `L2` walkthrough tests inside examples.

**Linux / GTK4 (`MATRIX-002`):**
1. `cargo check -p native-gui-examples --examples --features gtk-backend` — `L0`.
2. `cargo test --no-default-features --features gtk-backend` (or nextest `--profile ci`) — `L2`.
3. `L3` headless smoke (if `xvfb-run=yes`): `bash scripts/run_widget_examples_headless.sh` and `xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture`. Otherwise skip `L3` and report missing `xvfb` (`sudo apt-get install -y xvfb imagemagick`).
4. `L4` captures/manifest (if `xvfb-run=yes` and `import` available): see Part B, then `bash scripts/verify_screenshot_manifest.sh`.

**Windows / Win32 (`MATRIX-005`):**
1. `cargo check -p native-gui-examples --examples --features windows-backend` — `L0`.
2. `cargo test --no-default-features --features windows-backend` (or `-p native-gui-win32 --lib` / integration targets) — `L1`–`L2`.
3. `L3`: `powershell -ExecutionPolicy Bypass -File scripts/run_windows_widget_examples.ps1`.
4. `L4`: see Part B (`scripts/capture_windows_screenshots.ps1`).

**macOS / Cocoa (`MATRIX-007` — live on Mac + cross-check off-Mac):**
- **Off-Mac (`L0` compile-only from Linux/Windows):**
  ```bash
  rustup target add aarch64-apple-darwin
  cargo check --target aarch64-apple-darwin -p native-gui-cocoa -p native-gui --lib --features native-gui/cocoa-backend
  cargo check --target aarch64-apple-darwin -p native-gui-examples --examples --features cocoa-backend
  cargo check --target aarch64-apple-darwin -p native-gui --tests --features cocoa-backend
  cargo clippy --target aarch64-apple-darwin -p native-gui-cocoa -p native-gui --all-targets --features native-gui/cocoa-backend -- -D warnings
  ```
  Always report off-Mac runs strictly as `compile-only` (`linking, AppKit runtime, VoiceOver not run off-Mac`), never "works on macOS".
- **On macOS host (`L0`–`L3` + `L4`):**
  1. `cargo check -p native-gui-examples --examples --features cocoa-backend` (`L0`).
  2. `cargo test -p native-gui-cocoa --all-features --lib` (`L1`–`L2`).
  3. `cargo test -p native-gui --features cocoa-backend,e2e --test cocoa_contracts -- --nocapture` (`L3` live main-thread AppKit contract suite).
  4. `cargo clippy -p native-gui-cocoa --all-targets -- -D warnings` & `cargo clippy -p native-gui-examples --features cocoa-backend --examples -- -D warnings`.
  5. `L4`: window-scoped captures via `scripts/capture_macos_screenshots.sh` (see Part B).

---

## Part B — Serialized Recollection & Automated Regression Filtering

> [!IMPORTANT]
> **Why raw diffs and naive hashes fail:**
> 1. **OS Frame / DWM Border Offsets:** Windows DWM drop shadows or title-bar border shifts change dimensions by `(W+2, H+2)` while the client GUI is bit-identical.
> 2. **Silent Content Collapses:** A capture can keep identical outer bounds while the client area turns blank white/black (`gui_batch_renamer` empty list, `gui_gpu_paint` unpainted canvas) or leaves an unrendered gray preview block (`gui_markdown_editor`, `gui_sqlite_explorer` / `gui_csv_editor` pagination).
> 3. **Frozen Showcase Steps:** Multi-step tour captures can fail to advance state and write byte-identical frames across distinct step PNGs (`gui_log_viewer`).

### B1. Serialized Screenshot Collection Rules

- **Never run two capture scripts concurrently** (system-wide display/focus ownership causes overlapping windows and contaminated frames). Check `pgrep -fl "capture_|gui_"` on Unix or `scripts/check_stale_target_processes.ps1` on Windows first.
- **Canonical vs. scratch destination:**
  - Write into `target/screenshot-review` (`--output-dir target/screenshot-review` / `-OutputDir target\screenshot-review`) during ad-hoc review or defect reproduction.
  - Write into canonical `docs/screenshots/<platform>/` **only** when the user explicitly asked for a recapture or during `/dev-cycle` Phases 2 and 8 (`skip captures` off).

Pre-build once on the host, then capture serially or via `inspect_screenshots.py`:

```bash
# macOS (Cocoa)
cargo build -p native-gui-examples --features cocoa-backend --examples
bash scripts/capture_macos_screenshots.sh --category all --skip-build
bash scripts/capture_macos_screenshots.sh --showcase --skip-build

# Linux (GTK4 under Xvfb)
cargo build -p native-gui-examples --features gtk-backend --examples
bash scripts/capture_linux_screenshots.sh
bash scripts/capture_gui_widget_screenshots.sh
bash scripts/verify_screenshot_manifest.sh

# Windows (Win32)
cargo build -p native-gui-examples --features windows-backend --examples
powershell -ExecutionPolicy Bypass -File scripts/capture_windows_screenshots.ps1 -Category All -SkipBuild
powershell -ExecutionPolicy Bypass -File scripts/capture_windows_screenshots.ps1 -Showcase -SkipBuild
```

Or recollect into the blessed gallery, normalize, discard unchanged frames, and audit in one pass. This rewrites `docs/screenshots/`. Use it only for a requested recapture:
```bash
python scripts/inspect_screenshots.py --recollect --discard-unchanged
```

To compare a working tree against the gallery without touching it:
```bash
python scripts/inspect_screenshots.py --scratch --lane windows
```

### B2. Discard Unchanged Frames & Scan Automated Defect Classes

`scripts/inspect_screenshots.py --discard-unchanged` crops inner client areas (stripping OS title/border frames), filters sub-0.15% caret/clock noise, reverts bit-identical client-area captures back to `HEAD` (never discarding genuinely changed pixels or unrelated user edits outside captures), and flags four programmatic defect signatures:

1. **`BLANK_CONTAINER_REGRESSION`** — Client area drops to a solid white/gray/black surface (palette drops from $>50$ colors in `HEAD` to $\le 5$).
2. **`UNRENDERED_PLACEHOLDER_BLOCK`** — $>20\%$ of the client area collapses into a flat unrendered placeholder gray/blank region.
3. **`FROZEN_SHOWCASE_STEPS`** — Multiple showcase tour steps write identical frames despite state transitions.
4. **`DEGENERATE_WINDOW_BOUNDS` / `CONTAINER_COLLAPSE`** — Collapsed bounds, unpainted lower gutters, contrast troughs, or uncropped 1280×800 widget captures surfaced by `scripts/audit_visual_glitches.py --lane all`.

Also run:
```bash
python scripts/update_screenshot_gallery.py --verify
python scripts/update_screenshot_gallery.py --stats
python scripts/audit_visual_glitches.py --lane all
python scripts/visual_regression.py --allow-new
python scripts/inspect_screenshots.py --json > target/inspection_report.json
```

If `--verify` created timestamp-only churn on `docs/screenshots/manifest.json` or `docs/screenshot-gallery.md` during a read-only review, restore only those metadata files (`git diff --stat -- docs/screenshots/manifest.json docs/screenshot-gallery.md`).

---

## Part C — 5-Lane Gallery Sweep & Cross-Platform Comparative Triage

### C1. 5-Lane Inventory

Every example is evaluated across **all 5 captured lanes** (coverage metadata counts are derived from `--stats`, never guessed):
1. **`windows` (Win32):** Native Win32 controls (BUTTON, EDIT, STATIC, COMBOBOX, SysListView32, SysTreeView32).
2. **`linux` (GTK4):** Reference GTK4/Adwaita controls captured under Xvfb.
3. **`macos` (Cocoa):** Native AppKit controls (`NSWindow`, `NSButton`, `NSTextField`, `NSTableView`, `NSOutlineView`, `CAMetalLayer`), window-scoped and Retina-validated.
4. **`web` (WASM):** Semantic HTML5 DOM controls (`<button>`, `<input>`, `<select>`, `<canvas>`, flexbox) captured at 1280×800 CSS DPR 1 (`widgets/` tightly cropped to `.ng-window`).
5. **`tui` (Cell Grid):** Terminal cell-grid UI (UTF-8 box drawing, ANSI attributes, half-block/ASCII graphics).

### C2. Visual Defect Taxonomy & Per-Capture Checklist

Open changed or suspect PNGs **at actual size** across peer platforms (`docs/screenshots/{windows,linux,macos,web,tui}/`).

| Class | Visual symptoms | Severity |
|---|---|---|
| **Degraded Placeholder Cop-Out** | Dashed box / "unsupported on lane" text where a native, HTML5, or TUI control can exist | High (Parity) |
| **Missing Control Affordances** | SpinBox without up/down arrows, ComboBox without disclosure chevron, Checkbox/Radio missing check/dot, Tabs missing active tab border | High (Defect) |
| **Unstyled / Broken Icon Art** | Raw unstyled buttons, missing toolbar art / Unicode fallbacks (✂ 📋 💾 🔍 ⚙), tofu boxes | Medium (Polish) |
| **Button Wrapping & Descender Clipping** | "Don't Save" wraps or clips `'g'`, `'p'`, `'y'`, `'q'` against control borders | High (Layout) |
| **Aspect Ratio Distortion** | Stretched text/thumbnails, oval radio dots, forced square clamping | High (Visual) |
| **Deficient / Non-Demonstrative Examples** | Single-item RadioButton/ComboBox/Tabs or empty SplitPane failing to show control purpose | Medium (Quality) |
| **Scale / Crop Discrepancy** | 1280×800 viewport wrapping a tiny widget vs. clipped dialog edge | Medium (Visual) |
| **Coordinate / Alignment Inversion** | Unflipped AppKit bottom-left (`isFlipped = false`) placements diverging from top-left peers | High (Parity) |
| **Blank / Contamination / Dead Zone** | Solid empty window, background desktop/IDE bleeding through, wrong window captured | Critical (Tooling/Render) |
| **Layout Gutter / Missing Children / Degenerate Geometry** | 60%+ dead-zone gutter, missing pane/sibling, 0px/1px collapsed child (check `ThemeOverride::FontSize` min bounds) | Critical/High (Layout) |
| **Contrast Defect** | Dark-on-dark text or unstyled bright `#f4f4f4` trough in dark mode | High (Theme) |
| **Stale Asset** | Image predates a landed code fix | Medium (Stale) |

Per-capture checklist: title matches intent; 5-platform lane completeness; no lazy placeholders; native affordances visible; single-line button fit & intact descenders; no accidental gutters; consistent logical quadrant; tight widget framing; preserved aspect ratio.

### C3. Discriminator: True Platform Difference vs. Layout Glitch / Bug

| Dimension | True Platform Difference (Preserve Native HIG) | Layout Glitch / Parity Bug (File & Fix) |
|---|---|---|
| **Control Shape & Borders** | macOS pill buttons, Win32 rectangular Fluent/classic borders, GTK Adwaita curves, Web CSS radius, TUI `[ Save ]` | 0px collapse, wrapped button text with room to spare, invisible hit zones |
| **Window Chrome & Menus** | macOS traffic lights + global menu bar; Win32/GTK top-right caption buttons + window menu bar; Web header; TUI ASCII banner | Menu overlapping client area, clipped title, broken maximize resize reflow |
| **Typography & Metrics** | San Francisco vs. Segoe UI vs. Cantarell/DejaVu baselines; TUI cell grid | Descenders sliced at baseline, truncated labels without ellipsis/wrap |
| **Affordances & Compound Controls** | Win32 UpDown buddy vs. GTK `SpinButton` vs. AppKit `NSStepper`+`NSTextField` vs. Web `<input type="number">` vs. TUI stepper glyphs | Detached/missing steppers, 0px value field, missing dropdown arrow, missing checkbox/radio indicator |
| **Web & TUI Semantics** | Semantic HTML5 (`<select multiple>`, `<canvas>`) and TUI box drawing / half-blocks | Dashed placeholder text instead of an implementable semantic/ASCII control |
| **Scroll Enclosures & Spacing** | macOS overlay scrollbars, OS-idiomatic margins (e.g. macOS 20pt vs. Win32 8–12px vs. GTK 12px) | Unsynced `clipView`/`documentView` bounds, clipped content with scroll disabled, collapsed containers, overlapping siblings |

Decision rule: preserve native HIG fidelity for True Platform Differences; verify and file every Layout Glitch / Parity Bug.

### C4. Scratch Re-Capture Triage (Stale Asset vs. Current-Code Bug)

Never overwrite committed gallery screenshots while triaging; inspect into scratch storage (`target/screenshot-review`):

- **Windows:** `powershell -ExecutionPolicy Bypass -File scripts/capture_windows_screenshots.ps1 -Example <ex> -SkipBuild -OutputDir 'target\screenshot-review'`
- **macOS:** `bash scripts/capture_macos_screenshots.sh --example <ex> --skip-build --output-dir target/screenshot-review`
- **Linux:** `bash scripts/capture_linux_screenshots.sh --example <ex> --output-dir target/screenshot-review`
- **Web / TUI:** `python scripts/prepare_web_stage.py` or `cargo run -p native-gui-tui --example <ex>`

Compare fresh scratch frame vs. committed asset (`HEAD`):
- Defect reproduces identically → **Current-code defect** (file bug row).
- Fresh capture is clean → **Stale asset** (file recapture row).
- Both differ/imperfect → **Drift / Unresolved bug** (note drift + file current-state bug + recapture).

---

## Part D — Filing Backlog Findings, Gallery Sync & Unified Report

1. **Backlog hygiene (`$NATIVE_GUI_PLANNING_DIR/backlog.md`):**
   - Check `$NATIVE_GUI_PLANNING_DIR/backlog.md` **and** `$NATIVE_GUI_PLANNING_DIR/backlog-archive.md` to avoid duplicates (never claim or reopen archived IDs; claim only `open` rows in `$NATIVE_GUI_PLANNING_DIR/backlog.md` using the next free `B-xxx` ID).
   - Group related defects by root cause (for example, Win32 GTK4 Cocoa Web TUI dialog wrap/clipping single-option examples).
   - Mark host-unverifiable findings as `lane-pending (<closing OS/CI lane>)`, never as confirmed runtime passes.
   - Before closing a `done` visual row, confirm the committed capture post-dates the fix commit and was inspected at actual size (`docs/guides/agent-verification-contract.md` §4 & §8).
2. **Regenerate & verify metadata when captures change:**
   ```bash
   python scripts/update_screenshot_gallery.py
   python scripts/update_screenshot_gallery.py --verify
   python scripts/check_skill_parity.py --fix
   ```
3. **Unified Report Format:**
   - **Host & Matrix Cells (`L0`–`L4`):** table of `MATRIX-xxx` | Backend | Level | Result (`pass` / `fail` / `compile-only` / `ci-only` / `not run (<reason>)` / exact counts).
   - **Lanes & Captures Reviewed:** counts from `--stats`, capture date & commit, automated checks (`inspect_screenshots.py`, `audit_visual_glitches.py`, `visual_regression.py`).
   - **Defects & Placeholder Cop-Outs Confirmed:** asset paths → defect class → current-code vs. stale + cross-platform comparison.
   - **Backlog Rows Filed / Updated:** `B-xxx` IDs with owning lanes and dependencies.
   - **Next Action:** concrete single next step (never ask the user what to test next).
