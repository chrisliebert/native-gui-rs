# Framework Comparison (BIZ-003)

Measured comparison evidence for `native-gui` against framework
comparators (backlog **B-194**). Every number was produced by
`scripts/benchmarks/run_comparison.ps1` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.

- **Date:** 2026-11-30 08:10 UTC
- **Host:** 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 (2 modules) · NVIDIA GeForce RTX 3090 Ti · OS drive Samsung SSD 980 PRO 2TB (NVMe SSD, 2,000 GB) · Microsoft Windows 11 Pro 26H2 (build 26300.10075) · Ultimate Performance power plan, Best performance power mode · 2560x1440 @ 59 Hz, 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30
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
| native-gui | 1.19 MiB | 12.5 ms | 9.9 / 14.2 ms (n=31) | 11.78 MiB | 11.78 MiB | gui_widget_window example, windows-backend feature (Win32 controls) |
| egui | 4.02 MiB | 137.1 ms | 134.3 / 141.2 ms (n=31) | 62.91 MiB | 63.86 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 10.30 MiB | 473.6 ms | 468.9 / 481.3 ms (n=31) | 150.93 MiB | 150.93 MiB | iced 0.14 minimal app (wgpu + tiny-skia features) |
| Tauri | 7.88 MiB | 18.2 ms | 16.2 / 21.5 ms (n=31) | 24.52 MiB | 24.52 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |
| Slint | 11.35 MiB | 148.3 ms | 146.5 / 156.4 ms (n=31) | 62.89 MiB | 62.89 MiB | Slint 1.19 minimal app (default features: winit + FemtoVG renderer) |
| GPUI | 10.16 MiB | 335.2 ms | 331.5 / 337.0 ms (n=31) | 49.32 MiB | 49.32 MiB | GPUI 0.2.2 (Zed, crates.io) minimal app (DirectX 11 renderer) |

- **Tauri page loaded:** median 204.7 ms (P10 201.8 / P90 208.2 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WebView2 reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (PE header):** native-gui x64, egui x64, iced x64, Tauri x64, Slint x64, GPUI x64, Electron x64.

<sub>Measured on: 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 (2 modules) · NVIDIA GeForce RTX 3090 Ti · OS drive Samsung SSD 980 PRO 2TB (NVMe SSD, 2,000 GB) · Microsoft Windows 11 Pro 26H2 (build 26300.10075) · Ultimate Performance power plan, Best performance power mode · 2560x1440 @ 59 Hz, 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30</sub>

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
| Electron runtime (unpacked, npm) | 367.40 MiB | electron npm runtime + minimal app (apps/electron-min) |
| Electron app payload | 1425 bytes | `main.js` + `index.html` + `package.json` |
| Electron launcher exe | 234.64 MiB | `electron.exe` alone (the process the protocol launches) |
| Electron time-to-window (median of 31) | 90.4 ms | P10 85.7 / P90 93.7 ms; same window-title protocol as the rows above |
| Electron working set (main process) | 89.83 MiB | protocol parity with the cargo rows; peak 89.97 MiB |
| Electron working set (process tree) | 278.30 MiB | main process + 3 Chromium children - the real runtime floor |
| Tauri NSIS installer | 1.70 MiB | NSIS installer tauri-min_0.1.0_x64-setup.exe (excludes the WebView2 system prerequisite) |

Caveats:

- Electron's runtime size is the *unpacked* `node_modules/electron/dist`
  payload downloaded by npm (`electron@44.4.5`,
  AMD64); an installer/distributable would add packaging overhead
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