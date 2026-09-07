# Testing Matrix

Canonical platform/backend test matrix and per-feature screenshot gallery for `native-gui-rs`. This document is the single source of truth for what CI runs and what each feature looks like on the reference backend (GTK4 on Linux). The detailed plan behind it is `plan/infrastructure-testing-matrix-1.md`; the workflow is `.github/workflows/ci.yml`.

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
| MATRIX-001 | ubuntu-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | `target/nextest/ci/junit.xml` | Planned |
| MATRIX-002 | ubuntu-latest | GTK4 (X11) | `gtk-backend` | L0–L4 | `cargo check --examples --features gtk-backend`; `cargo nextest run --profile ci --no-default-features --features gtk-backend`; `bash scripts/run_widget_examples_headless.sh`; `bash scripts/capture_gui_widget_screenshots.sh`; `bash scripts/verify_screenshot_manifest.sh` | junit + `docs/screenshots/widgets/*.png` + `docs/screenshots/widgets/manifest.json` | Planned |
| MATRIX-003 | ubuntu-latest | GTK4 (Wayland) | `gtk-backend` | L0–L3 | `cargo check --examples --features gtk-backend` under `weston`/`wayland` headless | junit | Planned (deferred) |
| MATRIX-004 | windows-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Planned |
| MATRIX-005 | windows-latest | Win32 | `windows-backend` | L0–L3 | `cargo check --examples --features windows-backend`; `cargo nextest run --profile ci --no-default-features --features windows-backend`; `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1` | junit | Planned |
| MATRIX-006 | macos-latest | Mock | (default) | L0–L2 | `cargo nextest run --profile ci`; `cargo check --examples` | junit | Planned |
| MATRIX-007 | macos-latest | Cocoa | `cocoa-backend` | L0 | `cargo check --examples --features cocoa-backend` | junit | Planned |

### Local parity

On this machine (Linux), the runnable cells are MATRIX-001 and MATRIX-002. With nextest absent, the `cargo test` equivalents are:

```bash
cargo test                                            # L1+L2 Mock
cargo check --examples                                # L0 (default)
cargo check --examples --features gtk-backend         # L0 GTK
cargo test --no-default-features --features gtk-backend # L2 under the GTK feature
cargo check --examples --features gtk-backend,vulkan-demo # L0 with the Vulkan demo
```

L3/L4 additionally need `xvfb` and ImageMagick; see the capture script and the headless runner.

## Per-feature screenshot gallery

One row per `gui_widget_*` example. Screenshots are captured automatically by the GTK cell (`MATRIX-002`, L4) and committed here; rows show `pending` until the first capture run.

| Feature | Screenshot | Status |
|---|---|---|
| gui_widget_alert_dialog | ![gui_widget_alert_dialog](screenshots/widgets/gui_widget_alert_dialog.png) | pending |
| gui_widget_background_colors | ![gui_widget_background_colors](screenshots/widgets/gui_widget_background_colors.png) | pending |
| gui_widget_button | ![gui_widget_button](screenshots/widgets/gui_widget_button.png) | pending |
| gui_widget_checkbox | ![gui_widget_checkbox](screenshots/widgets/gui_widget_checkbox.png) | pending |
| gui_widget_combo_box | ![gui_widget_combo_box](screenshots/widgets/gui_widget_combo_box.png) | pending |
| gui_widget_container | ![gui_widget_container](screenshots/widgets/gui_widget_container.png) | pending |
| gui_widget_container_directions | ![gui_widget_container_directions](screenshots/widgets/gui_widget_container_directions.png) | pending |
| gui_widget_container_scroll | ![gui_widget_container_scroll](screenshots/widgets/gui_widget_container_scroll.png) | pending |
| gui_widget_data_grid | ![gui_widget_data_grid](screenshots/widgets/gui_widget_data_grid.png) | pending |
| gui_widget_data_list | ![gui_widget_data_list](screenshots/widgets/gui_widget_data_list.png) | pending |
| gui_widget_date_picker | ![gui_widget_date_picker](screenshots/widgets/gui_widget_date_picker.png) | pending |
| gui_widget_file_chooser_dialog | ![gui_widget_file_chooser_dialog](screenshots/widgets/gui_widget_file_chooser_dialog.png) | pending |
| gui_widget_group_box | ![gui_widget_group_box](screenshots/widgets/gui_widget_group_box.png) | pending |
| gui_widget_image | ![gui_widget_image](screenshots/widgets/gui_widget_image.png) | pending |
| gui_widget_label | ![gui_widget_label](screenshots/widgets/gui_widget_label.png) | pending |
| gui_widget_link_label | ![gui_widget_link_label](screenshots/widgets/gui_widget_link_label.png) | pending |
| gui_widget_list_view | ![gui_widget_list_view](screenshots/widgets/gui_widget_list_view.png) | pending |
| gui_widget_progress_bar | ![gui_widget_progress_bar](screenshots/widgets/gui_widget_progress_bar.png) | pending |
| gui_widget_radio_button | ![gui_widget_radio_button](screenshots/widgets/gui_widget_radio_button.png) | pending |
| gui_widget_separator | ![gui_widget_separator](screenshots/widgets/gui_widget_separator.png) | pending |
| gui_widget_slider | ![gui_widget_slider](screenshots/widgets/gui_widget_slider.png) | pending |
| gui_widget_spin_box | ![gui_widget_spin_box](screenshots/widgets/gui_widget_spin_box.png) | pending |
| gui_widget_split_pane | ![gui_widget_split_pane](screenshots/widgets/gui_widget_split_pane.png) | pending |
| gui_widget_tabs | ![gui_widget_tabs](screenshots/widgets/gui_widget_tabs.png) | pending |
| gui_widget_text_area | ![gui_widget_text_area](screenshots/widgets/gui_widget_text_area.png) | pending |
| gui_widget_text_input | ![gui_widget_text_input](screenshots/widgets/gui_widget_text_input.png) | pending |
| gui_widget_tree_view | ![gui_widget_tree_view](screenshots/widgets/gui_widget_tree_view.png) | pending |
| gui_widget_vulkan_canvas | ![gui_widget_vulkan_canvas](screenshots/widgets/gui_widget_vulkan_canvas.png) | pending |
| gui_widget_window | ![gui_widget_window](screenshots/widgets/gui_widget_window.png) | pending |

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
- `scripts/verify_screenshot_manifest.sh` (planned) enforces all three and exits non-zero on any mismatch.

## How to add a feature screenshot

1. Add the example `examples/gui_widget_<name>.rs` (and its mock counterpart if applicable).
2. Run `bash scripts/capture_gui_widget_screenshots.sh` — requires GTK4 dev libraries, `xvfb`, and ImageMagick. It writes the PNG and updates `manifest.json`.
3. Add a gallery row above with the same `![<name>](screenshots/widgets/<name>.png)` embed and set `Status` to `captured`.
4. Re-run `bash scripts/verify_screenshot_manifest.sh` until it passes.

## How to add a new platform/backend

1. Add a `matrix.include` entry to `.github/workflows/ci.yml` (name, os, backend, features).
2. Add the native-feature compile/test steps for that backend, guarded by the backend's matrix condition.
3. Add a new `MATRIX-xxx` row to the matrix table above with its test levels.
4. If the backend is the reference screenshot backend, add gallery rows for every `gui_widget_*` feature it captures.
5. Link the new job as a required status check in the repository settings.
