# Framework Comparison (BIZ-003)

Measured comparison evidence for `native-gui-rs` against framework
comparators (backlog **B-194**). Every number was produced by
`scripts/benchmarks/run_comparison.ps1` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.

- **Date:** 2026-09-14 05:15 UTC
- **Host:** ARMv8 (64-bit) Family 8 Model 1 Revision 201, Qualcomm Technologies Inc, 12 logical processors
- **Protocol:** release builds; time-to-window = median of 5 cold
  launches from process start until the app's own visible window appears;
  working set sampled 3 s after the window is up (same delay as
  `scripts/measure_memory.sh`).
- **Scope:** bare windows only (no widgets beyond a default window) so the
  comparison isolates framework + runtime cost, not application work.

## Results

| Framework | Release exe | Time-to-window (median) | Working set | Peak working set | Comparator app |
|---|---|---|---|---|---|
| native-gui-rs | 0.67 MiB | 415.4 ms | 16.84 MiB | 16.84 MiB | gui_widget_window example, windows-backend feature (Win32 controls) |
| egui | 3.67 MiB | 738.8 ms | 65.58 MiB | 69.77 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 8.88 MiB | 1222 ms | 129.71 MiB | 134.73 MiB | iced 0.13 minimal app (wgpu + tiny-skia features) |
| Tauri | 6.68 MiB | 391.3 ms | 29.64 MiB | 29.72 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as WebView2 (Tauri) or GTK4 (the Linux
  native-gui-rs lane), which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (WebView2 startup for Tauri, GL/wgpu surface
  setup for egui/iced). It is a cold-launch median on a host that was running
  concurrent development workloads; medians moved by hundreds of
  milliseconds between runs here, so treat cross-framework differences under
  ~200 ms as unproven until a quiesced runner reproduces them.
- **Webview caveat (Tauri):** the shell window appears before WebView2
  finishes loading the page, so its time-to-window is not "page ready"; pair
  it with the working-set column when judging runtime cost.
- **Working set / peak** are post-show samples of the *whole process*. Widget
  graphs are identical (empty windows), so this is the framework floor, not an
  application budget.

## How to reproduce

```powershell
# Windows (PowerShell 5.1+): builds every comparator and rewrites this file
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1

# quick re-measure without rebuilding
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 5
```

Prerequisites: a Rust toolchain; network access for the first comparator build
(crates.io); the WebView2 runtime for the Tauri row (preinstalled on current
Windows 10/11). The comparator apps live under `scripts/benchmarks/apps/` as
standalone crates and are deliberately outside the native-gui-rs workspace, so
`cargo test` / `cargo check --examples` never build them.

On non-Windows hosts the script still regenerates the binary-size column and
marks window-based cells `not-run (window measurement is Windows-only)`; GTK /
Cocoa numbers for the native-gui-rs lane belong to those platforms' own lanes,
matching the per-lane evidence rules in `docs/benchmark-results.md`.

## What this does *not* claim

- No cross-framework **latency** comparison: event-dispatch and layout numbers
  are only meaningful inside each framework's own event model. The
  native-gui-rs side lives in `docs/benchmark-results.md` (B-326).
- Electron packaging cells (runtime + installer size, install-time memory) are
  tracked separately in B-357 because they require npm downloads and a
  packaging toolchain.
- One host, one run: these are engineering numbers to keep honest, not a
  published benchmark scoreboard. Re-run before quoting them publicly.