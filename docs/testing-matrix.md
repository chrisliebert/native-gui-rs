# Testing Matrix

Canonical current platform/backend test matrix and per-feature screenshot gallery for `native-gui-rs`. This document is the single source of truth for what the desktop CI currently runs and what each desktop feature looks like on the reference backend (GTK4 on Linux). For the complete cross-platform visual matrix across Windows, macOS, Linux, Android, and iOS, see the **[Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md)**. The detailed plan behind it is `plan/infrastructure-testing-matrix-1.md`; the workflow is `.github/workflows/ci.yml`. Future mobile cells are defined separately in the [mobile platform five-year plan](mobile-platform-five-year-plan.md) and are not current support claims.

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
| MATRIX-002 | ubuntu-latest | GTK4 (X11) | `gtk-backend` | L0–L4 | `cargo check --examples --features gtk-backend`; `cargo nextest run --profile ci --no-default-features --features gtk-backend`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh`; `bash scripts/verify_screenshot_manifest.sh`; `bash scripts/capture_linux_canvas_scene_evidence.sh` | junit + `docs/screenshots/widgets/*.png` + `docs/screenshots/widgets/manifest.json` | Live |
| MATRIX-003 | ubuntu-latest | GTK4 (Wayland) | `gtk-backend` | L0–L3 | `cargo check --examples --features gtk-backend` under `weston`/`wayland` headless | junit | Deferred |
| MATRIX-004 | windows-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Live |
| MATRIX-005 | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo check --examples --features windows-backend`; `cargo nextest run --profile ci --no-default-features --features windows-backend`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` | junit | Live |
| MATRIX-006 | macos-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Live |
| MATRIX-007 | macos-latest | Cocoa | `cocoa-backend` | L0 | `cargo nextest run --profile ci --no-default-features --features cocoa-backend`; `cargo check --examples --features cocoa-backend` | junit | Live (compile-only) |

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
MATRIX-002 artifacts is tracked as DRAW-001d (B-356). Run `bash scripts/capture_linux_canvas_scene_evidence.sh` to build the WYSIWYG fixture under Xvfb and capture `01-show-red.png`, `02-replace-blue.png`, `03-invalidate-blue.png`, and `04-resize-blue.png`. The script asserts that red scene pixels appear on initial paint and blue scene pixels survive scene replacement, a queued redraw, and a window resize. The GTK CanvasSurface
smoke for the paint application is owned by PA-101c (B-303):

```bash
bash scripts/capture_linux_canvas_surface_evidence.sh
```

That command builds `gui_paint` with `gtk-backend`, launches its deterministic
`NGRS_PAINT_SELF_DEMO` fixture under Xvfb, captures the example's own window,
and rejects missing, undersized, or effectively uniform-white output. The
script is also run by the `gtk-ubuntu` CI cell and writes its artifact under
`target/canvas-evidence/gtk/`.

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
bash scripts/verify_screenshot_manifest.sh              # L4 verify
```

Windows/macOS cells are CI-only on this machine; run their equivalents on the native OS.

## App-style example coverage

App examples ship as `gui_*`/`mock_*` pairs (PRD §7.1). The headless `mock_*` twins run under default features in CI via `scripts/run_mock_widget_examples.sh`; the `gui_*` entries run in L3 via the native run scripts.

| App | Native | Mock walkthrough |
|---|---|---|
| TODO board | `gui_todo_board` | `mock_todo_board` |
| File manager | `gui_file_manager` | `mock_file_manager` |
| Notepad | `gui_notepad` | `mock_notepad` |
| Calculator | `gui_calculator` | `mock_calculator` |
| WYSIWYG designer | `gui_wysiwyg_editor` | `mock_wysiwyg_editor` |
| Controls lab | `gui_controls_lab` | `mock_controls_lab` |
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

## Per-feature screenshot gallery

One row per `gui_widget_*` example. Screenshots are captured automatically by the GTK cell (`MATRIX-002`, L4) and committed here; rows show `pending` until the first capture run.

| Feature | Screenshot | Status |
|---|---|---|
| gui_widget_alert_dialog | Pending native capture | pending |
| gui_widget_background_colors | ![gui_widget_background_colors](screenshots/widgets/gui_widget_background_colors.png) | captured |
| gui_widget_button | ![gui_widget_button](screenshots/widgets/gui_widget_button.png) | captured |
| gui_widget_checkbox | ![gui_widget_checkbox](screenshots/widgets/gui_widget_checkbox.png) | captured |
| gui_widget_combo_box | ![gui_widget_combo_box](screenshots/widgets/gui_widget_combo_box.png) | captured |
| gui_widget_container | ![gui_widget_container](screenshots/widgets/gui_widget_container.png) | captured |
| gui_widget_container_directions | ![gui_widget_container_directions](screenshots/widgets/gui_widget_container_directions.png) | captured |
| gui_widget_container_scroll | ![gui_widget_container_scroll](screenshots/widgets/gui_widget_container_scroll.png) | captured |
| gui_widget_data_grid | ![gui_widget_data_grid](screenshots/widgets/gui_widget_data_grid.png) | captured |
| gui_widget_data_list | ![gui_widget_data_list](screenshots/widgets/gui_widget_data_list.png) | captured |
| gui_widget_date_picker | ![gui_widget_date_picker](screenshots/widgets/gui_widget_date_picker.png) | captured |
| gui_widget_file_chooser_dialog | ![gui_widget_file_chooser_dialog](screenshots/widgets/gui_widget_file_chooser_dialog.png) | captured |
| gui_widget_group_box | ![gui_widget_group_box](screenshots/widgets/gui_widget_group_box.png) | captured |
| gui_widget_image | ![gui_widget_image](screenshots/widgets/gui_widget_image.png) | captured |
| gui_widget_label | ![gui_widget_label](screenshots/widgets/gui_widget_label.png) | captured |
| gui_widget_link_label | ![gui_widget_link_label](screenshots/widgets/gui_widget_link_label.png) | captured |
| gui_widget_list_view | Pending native capture | pending |
| gui_widget_progress_bar | ![gui_widget_progress_bar](screenshots/widgets/gui_widget_progress_bar.png) | captured |
| gui_widget_radio_button | ![gui_widget_radio_button](screenshots/widgets/gui_widget_radio_button.png) | captured |
| gui_widget_separator | ![gui_widget_separator](screenshots/widgets/gui_widget_separator.png) | captured |
| gui_widget_slider | ![gui_widget_slider](screenshots/widgets/gui_widget_slider.png) | captured |
| gui_widget_spin_box | ![gui_widget_spin_box](screenshots/widgets/gui_widget_spin_box.png) | captured |
| gui_widget_split_pane | ![gui_widget_split_pane](screenshots/widgets/gui_widget_split_pane.png) | captured |
| gui_widget_tabs | ![gui_widget_tabs](screenshots/widgets/gui_widget_tabs.png) | captured |
| gui_widget_text_area | ![gui_widget_text_area](screenshots/widgets/gui_widget_text_area.png) | captured |
| gui_widget_text_input | ![gui_widget_text_input](screenshots/widgets/gui_widget_text_input.png) | captured |
| gui_widget_theme | Pending native capture | pending |
| gui_widget_toolbar | Pending native capture | pending |
| gui_widget_tree_view | ![gui_widget_tree_view](screenshots/widgets/gui_widget_tree_view.png) | captured |
| gui_widget_vulkan_canvas | Pending native capture | pending |
| gui_widget_window | ![gui_widget_window](screenshots/widgets/gui_widget_window.png) | captured |

## Screenshot manifest

`docs/screenshots/widgets/manifest.json` records one entry per feature. Schema:

```json
{
  "features": [
    {
      "feature": "gui_widget_button",
      "screenshot": "screenshots/widgets/gui_widget_button.png",
      "status": "captured"
    }
  ]
}
```

Rules:

- Every `gui_widget_*.rs` example has exactly one entry with `status == "captured"` after the L4 step runs.
- Every `screenshot` path must resolve to an existing PNG.
- Every gallery image reference in this document must resolve to a manifest entry.
- `scripts/verify_screenshot_manifest.sh` enforces all three and exits non-zero on any mismatch.

## How to add a feature screenshot

1. Add the example `examples/gui_widget_<name>.rs` (native, backend-feature-gated, fallback `main()`).
2. Run `bash scripts/capture_gui_widget_screenshots.sh` — requires GTK4 dev libraries, `xvfb`, ImageMagick, and `xdotool` (or `wmctrl`). The script refuses to run outside Xvfb and captures only the launched example's own window (located by PID), so editor/desktop windows can never leak into a capture. It writes the PNG and updates `manifest.json`.
3. Add a gallery row above with the feature's `screenshots/widgets/` PNG path and set `Status` to `captured`.
4. Re-run `bash scripts/verify_screenshot_manifest.sh` until it passes.

## How to add a new platform/backend

1. Add a `matrix.include` entry to `.github/workflows/ci.yml` (name, os, backend, features).
2. Add the native-feature compile/test steps for that backend, guarded by the backend's matrix condition.
3. Add a new `MATRIX-xxx` row to the matrix table above with its test levels.
4. If the backend is the reference screenshot backend, add gallery rows for every `gui_widget_*` feature it captures.
5. Link the new job as a required status check in the repository settings.
