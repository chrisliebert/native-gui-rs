# Framework Comparison (BIZ-003)

Measured comparison evidence for `native-gui` against framework
comparators (backlog **B-194**). Every number was produced by
`scripts/benchmarks/run_comparison.ps1` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.

- **Date:** 2026-11-30 08:59 UTC
- **Host:** Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU (12 cores / 12 threads) · 32 GB LPDDR5-8448 (1 modules) · DisplayLink USB Device, DisplayLink USB Device, Qualcomm(R) Adreno(TM) X1-85 GPU · OS drive Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe SSD, 1,024 GB) · Microsoft Windows 11 Home ARM64 26H2 (build 26300.9974) · Balanced power plan, Best performance power mode, on AC power · 2944x1840 @ 59 Hz, 100% scale, Windows text size 175% · Rust 1.97.1 · built from commit f90391d4 · run 2026-11-30
- **Protocol:** release builds; time-to-window = 31 measured launches
  per framework after 3 discarded warm-up launches, run round-robin
  across frameworks. A Stopwatch starts immediately before .NET
  `Process.Start` and stops when the app's own visible, titled window
  appears; the window poll sleeps 1 ms with a 1 ms timer period. Working set
  sampled 3 s after the window is up (same delay as
  `scripts/measure_memory.sh`).
- **Launch condition:** every app starts as a child of the harness at
  Normal priority class, memory priority 5, I/O priority Normal, the same as an app opened from Explorer; the harness
  sets this on itself before the first launch and checks it on a child.
- **Scope:** bare windows only (no widgets beyond a default window) so the
  comparison isolates framework + runtime cost, not application work.

## Results

| Framework | Release exe | Time-to-window (median) | P10 / P90 | Working set | Peak working set | Comparator app |
|---|---|---|---|---|---|---|
| native-gui | 1.03 MiB | 14.1 ms | 12.2 / 17.0 ms (n=31) | 16.16 MiB | 16.18 MiB | gui_widget_window example, windows-backend feature (Win32 controls) |
| egui | 3.67 MiB | 115.0 ms | 107.5 / 124.9 ms (n=31) | 66.05 MiB | 70.36 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 8.91 MiB | 348.1 ms | 344.7 / 363.0 ms (n=31) | 119.87 MiB | 124.99 MiB | iced 0.14 minimal app (wgpu + tiny-skia features) |
| Tauri | 6.66 MiB | 22.6 ms | 18.4 / 26.4 ms (n=31) | 27.55 MiB | 27.68 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |
| Slint | 10.17 MiB | 286.6 ms | 283.2 / 299.5 ms (n=31) | 83.74 MiB | 90.55 MiB | Slint 1.19 minimal app (default features: winit + FemtoVG renderer) |
| GPUI | 8.60 MiB | 136.6 ms | 134.2 / 142.2 ms (n=31) | 39.27 MiB | 42.46 MiB | GPUI 0.2.2 (Zed, crates.io) minimal app (DirectX 11 renderer) |

- **Tauri page loaded:** median 253.5 ms (P10 249.9 / P90 267.6 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WebView2 reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (PE header):** native-gui ARM64, egui ARM64, iced ARM64, Tauri ARM64, Slint ARM64, GPUI ARM64, Electron ARM64.

<sub>Measured on: Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU (12 cores / 12 threads) · 32 GB LPDDR5-8448 (1 modules) · DisplayLink USB Device, DisplayLink USB Device, Qualcomm(R) Adreno(TM) X1-85 GPU · OS drive Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe SSD, 1,024 GB) · Microsoft Windows 11 Home ARM64 26H2 (build 26300.9974) · Balanced power plan, Best performance power mode, on AC power · 2944x1840 @ 59 Hz, 100% scale, Windows text size 175% · Rust 1.97.1 · built from commit f90391d4 · run 2026-11-30</sub>

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as WebView2 (Tauri) or GTK4 (the Linux
  native-gui lane), which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (GL/wgpu surface setup for egui/iced). The
  binaries are warm in the OS file cache after the warm-up launches, so this
  is launch cost, not disk cost. Compare medians together with the P10/P90
  spread: a gap smaller than the spread is a tie on this host.
- **Webview caveat (Tauri, Electron):** both show their window before the web
  content has loaded, so for them time-to-window counts a blank shell. The
  native-gui window already has its real controls laid out and painted at that
  moment. The Tauri page-loaded line above shows how much later its content
  arrives.
- **Working set / peak** are post-show samples of the *whole process*. Widget
  graphs are identical (empty windows), so this is the framework floor, not an
  application budget.

## Webview comparator cells (B-357)

Electron and the package-level Tauri cell use the same protocol pieces
(time-to-window = median of 31 launches after 3 warm-ups; working set sampled 3 s
after the window appears) but are reported separately: Electron ships an npm
runtime plus an app payload rather than a single release exe, and the Tauri
cell is the produced installer.

| Cell | Value | Notes |
|---|---|---|
| Electron runtime (unpacked, npm) | 366.16 MiB | electron npm runtime + minimal app (apps/electron-min) |
| Electron app payload | 1425 bytes | `main.js` + `index.html` + `package.json` |
| Electron launcher exe | 216.08 MiB | `electron.exe` alone (the process the protocol launches) |
| Electron time-to-window (median of 31) | 93.7 ms | P10 90.2 / P90 99.7 ms; same window-title protocol as the rows above |
| Electron working set (main process) | 99.21 MiB | protocol parity with the cargo rows; peak 99.25 MiB |
| Electron working set (process tree) | 292.77 MiB | main process + 3 Chromium children - the real runtime floor |
| Tauri NSIS installer | 1.51 MiB | NSIS installer tauri-min_0.1.0_arm64-setup.exe (excludes the WebView2 system prerequisite) |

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
  is the real runtime floor for judging the webview tax.

## How to reproduce

```powershell
# Windows (PowerShell 5.1+): builds every comparator and rewrites this file
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1

# quick re-measure without rebuilding
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 31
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
- One host, one run: these are engineering numbers for this machine, not a
  published benchmark scoreboard. Re-run before quoting them publicly.