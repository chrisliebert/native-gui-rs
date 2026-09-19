# Testing Matrix

Canonical current platform/backend test matrix for `native-gui-rs`. This document is the single source of truth for what the desktop CI currently runs. Screenshots are not embedded here: every capture — across the captured desktop lanes, with planned mobile lanes marked — lives in the single [Screenshot Gallery](screenshot-gallery.md), generated from `docs/screenshots/manifest.json`. The detailed plan behind the matrix is `plan/infrastructure-testing-matrix-1.md`; the workflow is `.github/workflows/ci.yml`. Future mobile cells are defined separately in the [mobile platform five-year plan](mobile-platform-five-year-plan.md) and are not current support claims.

## Test levels

| Level | Name | What it verifies |
|---|---|---|
| L0 | Compile | `cargo check` — the crate and examples compile with the cell's feature set |
| L1 | Unit tests | `#[cfg(test)]` modules in `src/` |
| L2 | Mock functional tests | `tests/functional_flow.rs` against `MockBackend` (headless) |
| L3 | Native backend smoke | Compile with the native feature + headless launch-to-completion of `gui_*` examples |
| L4 | Screenshot capture | One screenshot per `gui_widget_*` feature, validated against the manifest |

## Platform/backend matrix

| Matrix Cell ID | OS Runner | Backend | Feature Flag | Test Level | Commands | Artifact | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MATRIX-001 | ubuntu-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | `target/nextest/ci/junit.xml` | Live |
| MATRIX-002 | ubuntu-latest | GTK4 (X11) | `gtk-backend` | L0–L4 | `cargo check --examples --features gtk-backend`; `cargo nextest run --profile ci --no-default-features --features gtk-backend`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh`; `bash scripts/verify_screenshot_manifest.sh`; `bash scripts/capture_linux_canvas_scene_evidence.sh` | junit + `docs/screenshots/widgets/*.png` + `docs/screenshots/widgets/manifest.json` (generated, not committed) | Live |
| MATRIX-003 | ubuntu-latest | GTK4 (Wayland) | `gtk-backend` | L0–L3 | `cargo check --examples --features gtk-backend` under `weston`/`wayland` headless | junit | Deferred |
| MATRIX-004 | windows-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Live |
| MATRIX-005 | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo check --examples --features windows-backend`; `cargo nextest run --profile ci --no-default-features --features windows-backend`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` | junit | Live |
| MATRIX-006 | macos-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Live |
| MATRIX-007 | macos-latest | Cocoa | `cocoa-backend` | L0–L1 | `cargo nextest run --profile ci --no-default-features --features cocoa-backend`; `cargo test --features cocoa-backend --lib backend::macos_cocoa::tests`; `cargo check --examples --features cocoa-backend` | junit | Live (compile + unit tests) |

### Canvas paint evidence

A stored canvas scene is not render evidence. The Win32 cell captures real
pixels through the runtime harness
`canvas_paint_evidence_captures_show_replace_invalidate_resize`
(`src/backend/windows_win32.rs`, DRAW-001c/B-203): the test drives Canvas
through show, scene replacement, forced invalidation, and resize, writes
`BitBlt` PNG artifacts to `target/canvas-evidence/win32/`
(`01-show.png`, `02-replace.png`, `03-invalidate.png`, `04-resize.png`), and
asserts the painted colors per stage — the scene present after show, the
replaced shape gone, invalidation byte-identical, and the background filling
the enlarged client area. The GTK/Xvfb half that produces the comparable
MATRIX-002 artifacts is DRAW-001d (B-356, runtime-verified on the Ubuntu
24.04 / GTK 4.14.5 lane): `bash scripts/capture_linux_canvas_scene_evidence.sh`
builds the WYSIWYG fixture under Xvfb and captures `01-show-red.png`,
`02-replace-blue.png`, `03-invalidate-blue.png`, and `04-resize-blue.png`
into `target/canvas-evidence/gtk-scene/`, polling each expected color before
asserting it so a stored scene cannot silently pass as render evidence; the
CI `gtk` cell runs the script next to the CanvasSurface evidence step. The GTK CanvasSurface
smoke for the paint application is owned by PA-101c (B-303):

```bash
bash scripts/capture_linux_canvas_surface_evidence.sh
```

That command builds `gui_paint` with `gtk-backend`, launches its deterministic
`NGRS_PAINT_SELF_DEMO` fixture under Xvfb, and asserts real pixels instead of a
non-blank heuristic: the self-demo stroke's exact-colour connected component must
span image (8,8)..(312,192) — which also locates the canvas — a diagonal-free
120x40 canvas region must match `examples/assets/image.png` pixel-for-pixel
(catches an injected editor grid, scaling, or a stale surface), and an X11
`xdotool` click at image (250,60) must paint its dab at exactly that pixel
(pointer-to-pixel mapping). The post-click frame is saved beside the base
capture (`gui_paint_surface_post_click.png`). The script is also run by the
`gtk-ubuntu` CI cell (which installs `xdotool` for it) and writes its artifacts
under `target/canvas-evidence/gtk/`.

### Planned mobile matrix

| Planned Cell | Host | Backend | Required profile | Status |
|---|---|---|---|---|
| MOBILE-001 | Linux/Windows host plus Android emulator/device | Android View host | Mock/Android mobile profile MOB-C01-C10 + Canvas | Planned; B-106/B-107 |
| MOBILE-002 | macOS host plus iOS simulator/device | UIKit scene host | Mock/iOS mobile profile MOB-C01-C10 + Canvas | Planned; B-106/B-112 |

These cells require the mobile host projects, package templates, emulator/simulator jobs, and physical-device evidence described in B-106 through B-117. They must not be reported as desktop backend coverage or substituted for Cocoa desktop parity.

### Local parity

Reproduce the runnable cells on this machine in order:

```bash
cargo nextest run --profile ci                          # L1+L2 Mock
cargo check --examples                                  # L0 (default)
cargo check --examples --features gtk-backend           # L0 GTK
cargo nextest run --profile ci --no-default-features --features gtk-backend  # L2 under the GTK feature
bash scripts/run_widget_examples_headless.sh            # L3 (needs xvfb)
bash scripts/capture_gui_widget_screenshots.sh          # L4 (needs xvfb + ImageMagick + xdotool/wmctrl)
bash scripts/capture_linux_xfce4_screenshots.sh         # L4 host lane (live XFCE4/X11; wmctrl + xwd + Pillow, never Xvfb)
bash scripts/verify_screenshot_manifest.sh              # L4 verify
```

Windows/macOS cells are CI-only on this machine; run their equivalents on the native OS.

Both GTK4 capture lanes are hermetic — each builds into its own
`CARGO_TARGET_DIR` (`target/capture-lane-xfce4`, `target/capture-lane-xvfb`) so
a concurrent build cannot swap the example binary mid-capture — and they seed
the `gui_photo_gallery` fixture from the committed captures via
`scripts/seed_gallery_fixture.py` (generated-sample fallback on a checkout with
no captures yet).

## App-style example coverage

App examples ship as `gui_*`/`mock_*` pairs (PRD §7.1). The headless `mock_*` twins run under default features in CI via `scripts/run_mock_widget_examples.sh`; the `gui_*` entries run in L3 via the native run scripts. The claim-to-check mapping for every pair (what each walkthrough scenario and unit test proves, plus the native-only residues) lives in [`example-contract-audit.md`](example-contract-audit.md).

| App | Native | Mock walkthrough |
|---|---|---|
| TODO board | `gui_todo_board` | `mock_todo_board` |
| File manager | `gui_file_manager` | `mock_file_manager` |
| Notepad | `gui_notepad` | `mock_notepad` |
| Calculator | `gui_calculator` | `mock_calculator` |
| WYSIWYG designer | `gui_wysiwyg_editor` | `mock_wysiwyg_editor` |
| Controls lab | `gui_controls_lab` | `mock_controls_lab` |
| Showcase | `gui_showcase` | `mock_showcase` |
| Preferences | `gui_preferences` | `mock_preferences` |
| Wizard | `gui_wizard` | `mock_wizard` |
| Calendar planner | `gui_calendar_planner` | `mock_calendar_planner` |
| Spreadsheet | `gui_spreadsheet` | `mock_spreadsheet` |
| Folder watcher | `gui_folder_watcher` | `mock_folder_watcher` |
| Paint | `gui_paint` | `mock_paint` |
| Photo gallery | `gui_photo_gallery` | `mock_photo_gallery` |
| Background tasks | `gui_background_tasks` | `mock_background_tasks` |
| Process monitor | `gui_process_monitor` | `mock_process_monitor` |
| Tab order | `gui_taborder` | `mock_taborder` |
| Keyboard / IME | `gui_keyboard` | `mock_keyboard` |
| Accessibility | `gui_access` | `mock_access` |
| Stock art provider | `gui_artprov` | `mock_artprov` |
| Localization | — (native surface: the Showcase A11y & i18n page) | `mock_i18n` |
| `ui!` macro | — (native surfaces: `gui_declarative_demo`, the Showcase Declarative page) | `mock_ui_macro` |

The WYSIWYG pair specifically covers the editor loop: select a palette row,
place the armed widget on the Canvas, select an existing node by hit-test,
render its selection frame and handles, undo/redo the document command, and
round-trip the result through `.ngrs-design.json`. The focused checks are:

```bash
cargo check --example gui_wysiwyg_editor --features gtk-backend
cargo run --example mock_wysiwyg_editor
```

The controls-lab pair covers catalog filtering (search + category), row selection,
preview state changes (text/value/enabled/visible), event-log formatting, and
widget lifecycle on the shared API. The focused checks are:

```bash
cargo check --example gui_controls_lab --features gtk-backend
cargo run --example mock_controls_lab
```

The showcase pair covers the composed shell (menu bar routed through `Routes`,
toolbar navigation / density radios / follow-events checkable / disabled tool,
page switching, the bounded event log, the status bar), thirteen pages (widget,
data, layout, canvas, async, input/focus with focus and IME composition events,
look & feel with theme/background/stock-art, accessibility & i18n with live
locale/plural/RTL switching and display enumeration, a declarative `Signal`
counter, GPU handle + `draw_demo_cube` capability, an evidence page, and the
dialogs including the capability-gated colour/font placeholders), preferences
persistence under `Ui::app_data_dir()`, and the `NGRS_SHOWCASE_*` determinism
contract (`PAGE`, `THEME`, `SELF_DEMO`, `AUTOCLOSE_MS`, `TOUR_MS`). The focused
checks are:

```bash
cargo check --example gui_showcase --features gtk-backend
cargo run --example mock_showcase
```

The preferences pair covers defaults, per-field validation, reset/revert, dirty
tracking, atomic save/load under `Ui::app_data_dir()`, foreign schema versions,
and failed writes. The focused checks are:

```bash
cargo check --example gui_preferences --features gtk-backend
cargo run --example mock_preferences
cargo check --example gui_calendar_planner --features gtk-backend
cargo run --example mock_calendar_planner
```

The spreadsheet pair covers the DataGrid inline editors: per-column cell editors
(text, number, boolean), Enter-commit and Escape-cancel semantics, read-only
header/totals cells, header and totals formatting, and derived row/grand totals.
The focused checks are:

```bash
cargo check --example gui_spreadsheet --features gtk-backend
cargo run --example mock_spreadsheet
```

The folder-watcher pair covers background streaming through `UiProxy`: classified
change events, per-path debouncing (coalesce, replace, cancel), pause as a drop
policy, teardown stale rejection, and the std-only snapshot source. The focused
checks are:

```bash
cargo check --example gui_folder_watcher --features gtk-backend
cargo run --example mock_folder_watcher
```

The wizard pair covers the composition-only multi-step flow: per-page validation
(each reason), blocked forward navigation that keeps the answers, conditional
routing (paid plans visit billing, free plans skip it), Back mirroring the route,
the review gate and commit, cancellation, and the masked summary. The focused
checks are:

```bash
cargo check --example gui_wizard --features gtk-backend
cargo run --example mock_wizard
```

The background-tasks pair covers the `UiProxy` contract: FIFO command
application, bounded-queue overflow and recovery, cancellation before and
mid-run, `Progress`/`Finished` lifecycle events, duplicate completion,
stale-widget rejection, and teardown (posts fail closed, workers exit
quietly). The focused checks are:

```bash
cargo check --example gui_background_tasks --features gtk-backend
cargo run --example mock_background_tasks
```

The tab-order pair covers the CAP-002 focus contract: creation-order
traversal, wrap-around in both directions, disabled-widget and
disabled-subtree skipping, `set_focusable` overrides, focus gain/loss events,
focus removal, and the rendered status/order/log lines. The keyboard pair
covers the CAP-002c event contract: `KeyDown` → `Char` → `KeyUp` ordering,
modifier strokes without commits, the IME preedit lifecycle
(`CompositionChanged(Some)` … commit … `None`), the guard rules (duplicate end
marker, stray `KeyUp`), log capping, and rendered counters. The focused
checks are:

```bash
cargo check --example gui_taborder --features gtk-backend
cargo check --example gui_keyboard --features gtk-backend
cargo run --example mock_taborder
cargo run --example mock_keyboard
```

The accessibility pair covers the CAP-001 metadata contract: portable role
mapping for every control, accessible name/description round trips, the
derived `enabled`/`checked`/`selected` state, the role action vocabulary, the
live inspector readout, and the state flip when the Disable-Delete checkbox
drives `set_enabled`. The focused checks are:

```bash
cargo check --example gui_access --features gtk-backend
cargo run --example mock_access
```

The notepad pair covers the document lifecycle on the shared API: New/Open/
Save/Save As with the dirty guard, bounded undo/redo whose edit groups commit at
command boundaries (a typing burst is one step), content-based dirty tracking
that clears on undoing back to the saved text and restores on redo, find/replace
(wrap-around search, case sensitivity, non-overlapping counts, replace-all
results), and the versioned recent-files MRU (dedupe, cap, persistence, foreign
schema rejection). The focused checks are:

```bash
cargo check --example gui_notepad --features gtk-backend
cargo run --example mock_notepad
cargo test --example mock_notepad -- notepad_core
```

The photo gallery pair covers the PG-113/PG-114 flow on the shipped shell:
folder scan with asynchronous thumbnails, paged grid navigation and tile
selection, filters/search/sorts, ratings and favorites persisted through the
versioned store, the full-area viewer (fit/1:1, wrap navigation), and the
slideshow machine — the Mock walkthrough is the CI oracle. The focused checks
are:

```bash
cargo check --example gui_photo_gallery --features gtk-backend
cargo run --example mock_photo_gallery
```

Screenshot runs must pin the scanned folder with `NGRS_GALLERY_FOLDER=<dir>`;
the shell otherwise falls back to the machine's personal `Pictures` folder.
The Windows capture script does this automatically (GALLERY-013 / B-363): it
seeds a deterministic 12-image sample set under `target/capture-samples/`,
pins `APPDATA` to `target/capture-appdata/` (so persisted ratings/settings
stay out of the real profile), and restores both afterwards. The same script
seeds a `ngrs-capture-fixture` tree under the shared `Public` profile and
points `gui_file_manager` at it with `NGRS_FILE_MANAGER_FOLDER` (GALLERY-016 /
B-366) — no personal user name appears in the breadcrumb or path input — and
deletes it after the capture.

## Screenshots

Per-widget captures are not embedded here. Every `gui_widget_*` capture — with
its per-lane status and the rest of the multi-lane matrix — lives in the
single [Screenshot Gallery](screenshot-gallery.md#core-widget-matrix),
generated from `docs/screenshots/manifest.json`. To add or re-capture one, see
[How to add a feature screenshot](#how-to-add-a-feature-screenshot).

The gallery carries two GTK4 capture lanes. `docs/screenshots/linux/` is the
headless reference lane (`scripts/capture_linux_screenshots.sh` under Xvfb,
reproduced on WSL Ubuntu 24.04 / GTK 4.14.5 and in CI). `docs/screenshots/linux-xfce4/`
is the live-desktop lane (`scripts/capture_linux_xfce4_screenshots.sh`) captured
on a real XFCE4/X11 session: it refuses to run headless or without a window
manager, locates the example's own window by PID with `wmctrl`, grabs that
window's pixels with `xwd -id` (converted by `scripts/xwd_to_png.py`), and crops
at the panel's top edge when an example's minimum size exceeds the screen. It is
a host lane (like the macOS captures), not a CI cell; the fixture hooks the
other lanes need (the synthetic file-manager tree and the photo-gallery sample
set) are seeded by the script itself, with the XDG homes pinned to `target/`.

## Screenshot manifest

`docs/screenshots/widgets/manifest.json` records one entry per feature. It is
generated capture output (not committed). Schema:

```json
{
  "features": [
    {
      "feature": "gui_widget_button",
      "screenshot": "screenshots/linux/widgets/gui_widget_button.png",
      "status": "captured"
    }
  ]
}
```

Rules:

- Every `gui_widget_*.rs` example has exactly one entry with `status == "captured"` after the L4 step runs.
- Every `screenshot` path must resolve to an existing PNG and pass the content probe (`scripts/check_screenshot_content.py`): sparse-but-real windows pass, mostly-uniform frames fail (B-491).
- Every image reference in the [Screenshot Gallery](screenshot-gallery.md) must resolve to a manifest entry.
- `scripts/verify_screenshot_manifest.sh` enforces all of these and exits non-zero on any mismatch.

### Golden-baseline regression checks (IRB-003 / B-429)

A fresh capture is compared against a blessed baseline so layout regressions
(half-size widgets, clipped text, theme drift) surface as diffs instead of
waiting for a human sweep:

```bash
python3 scripts/compare_screenshots.py --check --lane linux
python3 scripts/compare_screenshots.py --bless --lane linux --source docs/screenshots/linux
python3 scripts/compare_screenshots.py --self-test
```

- Baselines live in `docs/screenshots/golden/<lane>/` (PNG copies plus a
  `baselines.json` provenance file: sha256, size, dHash, blessing host/date,
  thresholds). The first blessed lane is `linux`, taken from the 2026-09-19
  tree.
- Two independent signals decide a cell: a 64-bit dHash Hamming distance
  (default <= 10 bits) and the mean absolute difference of 32x32 grayscale
  reductions (default <= 12/255), with exact size equality always required.
  Busier windows can relax a class with `--threshold-class apps=14,20`.
- Failures write `target/screenshot-diff/<lane>/` - the current, baseline, and
  a side-by-side diff PNG per cell plus `report.json` - so a CI job can upload
  the directory as the failure artifact.
- `scripts/verify_screenshot_manifest.sh` runs the check when
  `NGRS_BASELINE_LANE=<lane>` is set, and the tool's `--self-test` runs in CI
  hygiene.
- Blessing is a review step: run it after inspecting the captures and after
  routing re-captures land (B-477/B-489), so a known-stale cell does not become
  the golden reference.

## How to add a feature screenshot

1. Add the example `examples/gui_widget_<name>.rs` (native, backend-feature-gated, fallback `main()`).
2. Run `bash scripts/capture_gui_widget_screenshots.sh` — requires GTK4 dev libraries, `xvfb`, ImageMagick, and `xdotool` (or `wmctrl`). The script refuses to run outside Xvfb and captures only the launched example's own window (located by PID), so editor/desktop windows can never leak into a capture. It writes the PNG and updates `manifest.json`.
3. Regenerate the gallery and manifests with `python scripts/update_screenshot_gallery.py` so the new capture is picked up automatically; never hand-edit gallery rows.
4. Re-run `bash scripts/verify_screenshot_manifest.sh` until it passes.

## How to add a new platform/backend

1. Add a `matrix.include` entry to `.github/workflows/ci.yml` (name, os, backend, features).
2. Add the native-feature compile/test steps for that backend, guarded by the backend's matrix condition.
3. Add a new `MATRIX-xxx` row to the matrix table above with its test levels.
4. If the backend is a capture lane, add its capture script and output directory under `docs/screenshots/<platform>/`; the generator picks captured files up automatically.
5. Link the new job as a required status check in the repository settings.
