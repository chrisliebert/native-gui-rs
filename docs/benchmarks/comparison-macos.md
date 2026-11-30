# Framework Comparison (macOS Cocoa / AppKit)

Measured comparison evidence for `native-gui` against framework
comparators on macOS. Every number was produced by
`scripts/benchmarks/run_comparison_macos.py` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.
These cells are not comparable with the Windows or Linux lanes.

- **Date:** 2026-11-30 08:33 UTC
- **Host:** Apple M4 (10 cores (4 performance and 6 efficiency) / 10 threads) · 16 GB LPDDR5 · Apple M4 · OS drive APPLE SSD AP0512Z (Apple Fabric SSD, 500 GB) · macOS 27.2.1 (ARM64, build 26B131) · Low Power Mode off, on AC power (100%) · 2940x1912 (Looks like 1470x956 at 2x), 200% scale · rustc 1.100.1 · built from commit 2a181d8e · run 2026-11-30
- **Launch condition:** helper QoS USER_INTERACTIVE (normalized to USER_INTERACTIVE; child processes inherit this class)
- **Protocol:** release builds; time-to-window = 31 measured launches
  per framework after 3 discarded warm-up launches, run round-robin
  across frameworks. A clock starts immediately before the process is
  spawned and stops when the app's own visible, titled window
  appears; the window poll uses `CGWindowListCopyWindowInfo` in a tight loop. Working set (physical footprint) is sampled 3 s after the window
  is up (same delay as `scripts/measure_memory.sh`).
- **Scope:** bare windows only (no widgets beyond a default window) so the
  comparison isolates framework + runtime cost, not application work.

## Results

| Framework | Release exe | Time-to-window (median) | P10 / P90 | Working set | Peak working set | Comparator app |
|---|---|---|---|---|---|---|
| native-gui | 1.35 MiB | 137.9 ms | 132.0 / 140.5 ms (n=31) | 16.11 MiB | 16.11 MiB | gui_widget_window example, cocoa-backend feature (AppKit controls) |
| egui | 4.05 MiB | 166.7 ms | 162.0 / 169.3 ms (n=31) | 103.88 MiB | 103.88 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 7.90 MiB | 143.2 ms | 139.1 / 147.4 ms (n=31) | 64.70 MiB | 64.70 MiB | iced 0.14 minimal app (wgpu + tiny-skia features) |
| Tauri | 6.00 MiB | 187.6 ms | 182.6 / 190.1 ms (n=31) | 25.03 MiB | 25.03 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |
| Slint | 10.52 MiB | 277.7 ms | 273.9 / 281.7 ms (n=31) | 67.83 MiB | 67.83 MiB | Slint 1.19 minimal app (default features: winit + FemtoVG renderer) |
| GPUI | not-run | not-run (build failed: `xcrun metal` is not in Command Line Tools, and the Xcode.app Metal Toolchain component is not installed) | — | — | — | GPUI 0.2.2 (Zed, crates.io) minimal app (Metal renderer) |

- **Tauri page loaded:** median 223.1 ms (P10 217.2 / P90 225.3 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WKWebView reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (Mach-O):** native-gui ARM64, egui ARM64, iced ARM64, Tauri ARM64, Slint ARM64, Electron ARM64.

<sub>Measured on: Apple M4 (10 cores (4 performance and 6 efficiency) / 10 threads) · 16 GB LPDDR5 · Apple M4 · OS drive APPLE SSD AP0512Z (Apple Fabric SSD, 500 GB) · macOS 27.2.1 (ARM64, build 26B131) · Low Power Mode off, on AC power (100%) · 2940x1912 (Looks like 1470x956 at 2x), 200% scale · rustc 1.100.1 · built from commit 2a181d8e · run 2026-11-30</sub>

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as system WebKit (Tauri) or the Electron
  runtime, which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (GL/wgpu/Metal surface setup for
  egui/iced/Slint/GPUI). The binaries are warm in the OS file cache after
  the warm-up launches, so this is launch cost, not disk cost. Compare
  medians together with the P10/P90 spread: a gap smaller than the spread
  is a tie on this host.
- **Webview caveat (Tauri, Electron):** both show their window before the web
  content has loaded, so for them time-to-window counts a blank shell. The
  native-gui window already has its real controls laid out and painted at that
  moment. The Tauri page-loaded line above shows how much later its content
  arrives.
- **Working set / peak** are post-show samples of the *whole process*. On this macOS lane, working set is the kernel physical footprint (the figure Activity Monitor labels Memory), sampled 3 s after the window appears. `ps` RSS is larger because it includes the shared dyld cache. Peak is the same sample: macOS does not publish a peak footprint comparable to Windows PeakWorkingSet64.
  Widget graphs are identical (empty windows), so this is the framework floor,
  not an application budget.

## Webview comparator cells

Electron and a package-level Tauri cell use the same protocol pieces
(time-to-window = median of 31 launches after 3 warm-ups; working set sampled 3 s
after the window appears) but are reported separately: Electron ships an npm
runtime plus an app payload rather than a single release exe, and the Tauri
package cell on Windows is an NSIS installer, which this macOS lane does not produce.

| Cell | Value | Notes |
|---|---|---|
| Electron runtime (unpacked, npm) | 500.61 MiB | electron npm runtime + minimal app (apps/electron-min) |
| Electron app payload | 1376 bytes | `main.js` + `index.html` + `package.json` |
| Electron launcher exe | 0.03 MiB | thin `Electron` stub inside `Electron.app` (the process the protocol launches); Chromium lives in the unpacked runtime above |
| Electron time-to-window (median of 31) | 243.6 ms | P10 234.9 / P90 248.8 ms; same window-title protocol as the rows above |
| Electron working set (main process) | 38.45 MiB | protocol parity with the cargo rows; peak 38.45 MiB |
| Electron working set (process tree) | 101.88 MiB | main process + 3 Chromium children - the real runtime floor |
| Tauri package | not-run (NSIS installer is a Windows package; this lane does not build a macOS .app/.dmg cell) | package-level Tauri cell is documented on the Windows lane only |

Caveats:

- Electron's runtime size is the *unpacked* `node_modules/electron/dist`
  payload downloaded by npm (`electron@44.4.5`,
  ARM64); an installer/distributable would add packaging overhead
  and is not measured here.
- The Windows reports size a Tauri NSIS installer that excludes WebView2. This
  macOS lane does not build that installer; Tauri here uses the system WebKit
  runtime, which is also not bundled in the release executable.
- Electron's main-process working set is the protocol-parity number (same
  sampling as the rows above); its process tree adds the Chromium children and
  is the real runtime floor for judging the webview tax.

## How to reproduce

```sh
# macOS: builds every comparator and rewrites the comparison-macos files
python3 scripts/benchmarks/run_comparison_macos.py

# re-measure without rebuilding
python3 scripts/benchmarks/run_comparison_macos.py --skip-build
```

Run it from a logged-in Aqua session so the apps can show a real window.
The helper `scripts/benchmarks/macos_time_launch.swift` is compiled on demand.
