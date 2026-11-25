# Framework Comparison (BIZ-003)

Measured comparison evidence for `native-gui` against framework
comparators (backlog **B-194**). Every number was produced by
`scripts/benchmarks/run_comparison.ps1` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.

> **Benchmark program strategy:** see the [Competitive Benchmark War Map](../../../competitive-benchmark-war-map-2026-10.md) for the competitive credibility landscape and the prioritized plan to extend these comparisons to task workloads and additional platforms.

- **Date:** 2026-09-25 01:54 UTC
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
| native-gui | 0.67 MiB | 443.5 ms | 16.34 MiB | 16.35 MiB | gui_widget_window example, windows-backend feature (Win32 controls) |
| egui | 3.67 MiB | 1738.6 ms | 65.08 MiB | 69.20 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 8.88 MiB | 2011.2 ms | 129.00 MiB | 134.23 MiB | iced 0.13 minimal app (wgpu + tiny-skia features) |
| Tauri | 6.70 MiB | 686.9 ms | 29.18 MiB | 29.25 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as WebView2 (Tauri) or GTK4 (the Linux
  native-gui lane), which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (WebView2 startup for Tauri, GL/wgpu surface
  setup for egui/iced). It is a cold-launch median on a host that was running
  concurrent development workloads; medians moved by hundreds of
  milliseconds between runs here, so treat cross-framework differences under
  ~200 ms as unproven until a quiesced runner reproduces them.
- **Webview caveat (Tauri, Electron):** both show their shell window before
  the web content finishes loading (WebView2 / Chromium), so time-to-window is
  not "page ready"; pair it with the working-set columns when judging runtime
  cost.
- **Working set / peak** are post-show samples of the *whole process*. Widget
  graphs are identical (empty windows), so this is the framework floor, not an
  application budget.

## Webview comparator cells (B-357)

Electron and the package-level Tauri cell use the same protocol pieces
(time-to-window = median of 5 cold launches; working set sampled 3 s
after the window appears) but are reported separately: Electron ships an npm
runtime plus an app payload rather than a single release exe, and the Tauri
cell is the produced installer.

| Cell | Value | Notes |
|---|---|---|
| Electron runtime (unpacked, npm) | 366.16 MiB | electron npm runtime + minimal app (apps/electron-min) |
| Electron app payload | 1425 bytes | `main.js` + `index.html` + `package.json` |
| Electron launcher exe | 216.08 MiB | `electron.exe` alone (the process the protocol launches) |
| Electron time-to-window (median of 5) | 245.1 ms | same window-title protocol as the rows above |
| Electron working set (main process) | 105.12 MiB | protocol parity with the cargo rows; peak 105.18 MiB |
| Electron working set (process tree) | 315.36 MiB | main process + 3 Chromium children - the honest runtime floor |
| Tauri NSIS installer | 1.54 MiB | NSIS installer tauri-min_0.1.0_arm64-setup.exe (excludes the WebView2 system prerequisite) |

Caveats:

- Electron's runtime size is the *unpacked* `node_modules/electron/dist`
  payload downloaded by npm (`electron@44.4.5`,
  ARM64); an installer/distributable would add packaging overhead
  and is not measured here.
- The Tauri installer excludes the WebView2 runtime - a system prerequisite on
  current Windows 10/11 (`webviewInstallMode`) - which is why a bundled Tauri
  app is ~1.5 MiB while Electron carries its Chromium runtime in full.
- Electron's main-process working set is the protocol-parity number (same
  sampling as the rows above); its process tree adds the Chromium children and
  is the honest runtime floor for judging the webview tax.

## How to reproduce

```powershell
# Windows (PowerShell 5.1+): builds every comparator and rewrites this file
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1

# quick re-measure without rebuilding
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 5
```

Prerequisites: a Rust toolchain; network access for the first comparator build
(crates.io) and for the Electron cell (npm downloads `electron@44.4.5`
on first run, ~100 MB); Node.js/npm plus `npx` for the Electron and Tauri
package cells; the WebView2 runtime for the Tauri rows (preinstalled on current
Windows 10/11). The comparator apps live under `scripts/benchmarks/apps/` as
standalone crates and are deliberately outside the Native GUI workspace, so
`cargo test` / `cargo check --examples` never build them.

On non-Windows hosts the script still regenerates the binary-size column and
marks window-based cells `not-run (window measurement is Windows-only)`; GTK /
Cocoa numbers for the Native GUI lane belong to those platforms' own lanes,
matching the per-lane evidence rules in `docs/benchmarks/benchmark-results.md`.

## What this does *not* claim

- No cross-framework **latency** comparison: event-dispatch and layout numbers
  are only meaningful inside each framework's own event model. The Native GUI side lives in `docs/benchmarks/benchmark-results.md` (B-326).
- Electron runtime + minimal app are measured in the section above (B-357,
  landed 2026-09-25). Electron packaging beyond npm (electron-builder/forge
  installers, install-time memory) and the Tauri MSI (WiX) bundle stay
  unmeasured; the Tauri package cell covers the NSIS installer.
- One host, one run: these are engineering numbers to keep honest, not a
  published benchmark scoreboard. Re-run before quoting them publicly.