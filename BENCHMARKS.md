# Benchmarks

How `native-gui` compares with Tauri, Electron, egui, Slint, GPUI, and iced on startup, memory, binary size, and a populated data grid. [Back to the README](README.md).

## Summary

Across 31-launch release benchmarks on Windows 11 (**x64** and **ARM64**), a `native-gui` window shows its real controls **16.0 ms** after launch on x64 and **14.7 ms** on ARM64 (`1.08 MiB` / `0.89 MiB` release executable, `13.12 MiB` / `20.43 MiB` working set). On x64, Tauri's window appears at `31.4 ms` (`21.6 ms` on ARM64) but stays blank until its page loads at **268.5 ms** (**283.1 ms** on ARM64); Electron takes **94.0 ms** (`94.7 ms` ARM64), egui **222.9 ms** (`120.8 ms` ARM64), Slint **268.1 ms** (x64), GPUI **348.3 ms** (x64), and iced **521.4 ms** (`360.0 ms` on iced 0.13 ARM64).

In a populated data grid on Windows 11 x64, `native-gui` draws 5,000 rows in **65.3 ms** and uses **17.4 MiB**; the next fastest is Slint at **316.2 ms** (`81.9 MiB`) and the next leanest is GPUI at **61.7 MiB** (`384.0 ms`). It does not win every metric: Slint answers row clicks and `F2` edits just as fast (`17.0 ms` vs `17.1 / 16.9 ms`), and iced scrolls with `0` jank frames (`60.0 fps` vs `59.5 fps` with `25` jank frames over `3,574` frames). See the [full data-grid report](docs/benchmarks/data-grid-comparison.md) for all per-framework interaction and scroll measurements and setup notes.

<sub>Bare-window comparison: release builds, median of 31 launches after 3 warm-ups, round-robin, timed from process start to the first visible window. The spreads touch between `native-gui` and Tauri's blank shell on x64 (`native-gui` P10–P90 is 14.9–31.1 ms, with 11 of 31 launches taking 23–63 ms; Tauri is 31.0–31.7 ms) and sit close on ARM64 (`native-gui` 13.5–19.1 ms vs Tauri 19.8–24.4 ms). In the `2026-11-19` ARM64 run, `Slint` and `GPUI` were not measured, `iced` ran `0.13` (`0.14` on x64), and `Tauri` did not sample WebView2 child-process memory. Data-grid benchmarks were measured on x64 only (ARM64 grid pass pending). x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19. ARM64 (YogaCL): Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance power mode, on AC power · 2944×1840 at 100% scale · Rust 1.97.1 · run 2026-11-19. Full results: [startup (x64)](docs/benchmarks/comparison.md) · [startup (ARM64)](docs/benchmarks/comparison-arm64.md) · [data grid (x64)](docs/benchmarks/data-grid-comparison.md) · [core engine & CI budgets](docs/benchmarks/benchmark-results.md).</sub>

## Bare window: startup, memory, and size

Measured on Windows 11 (**x64** and **ARM64**). Lower is better everywhere.

| Framework | Exe size (x64 / ARM64) | Time to first window (x64 / ARM64) | Working set, main (x64 / ARM64) | Memory, process tree (x64 / ARM64) |
|---|---|---|---|---|
| **native-gui** | **1.08 / 0.89 MiB** | **16.0 / 14.7 ms** | **13.12 / 20.43 MiB** | **13.12 / 20.43 MiB** |
| **Tauri 2** (blank window) | 7.89 / 6.66 MiB *(excl. WebView2)* | 31.4 / 21.6 ms *(blank)* | 24.31 / 30.00 MiB | 303.68 MiB / *not measured* |
| **Tauri 2** (page loaded) | — | 268.5 / 283.1 ms | — | — |
| **Electron** (blank window) | 234.64 / 216.08 MiB *(launcher)* | 94.0 / 94.7 ms *(blank)* | 89.90 / 104.58 MiB | 285.70 / 315.09 MiB |
| **egui** (`glow`, 0.32) | 4.02 / 3.67 MiB | 222.9 / 120.8 ms | 62.82 / 66.25 MiB | 62.82 / 66.25 MiB |
| **Slint** (`FemtoVG`, 1.19) | 11.36 MiB / *not measured* | 268.1 ms / *not measured* | 62.87 MiB / *not measured* | 62.87 MiB / *not measured* |
| **GPUI** (`DirectX`, 0.2.2) | 10.17 MiB / *not measured* | 348.3 ms / *not measured* | 49.85 MiB / *not measured* | 49.85 MiB / *not measured* |
| **iced** (`wgpu`, 0.14 x64 / 0.13 ARM64) | 10.30 / 8.81 MiB | 521.4 / 360.0 ms | 150.80 / 129.48 MiB | 150.80 / 129.48 MiB |

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-time-to-first-window.svg"><img src="docs/visualizations/comparison-time-to-first-window.svg" alt="Median time to first window on Windows 11 x64 and ARM64 for native-gui, Tauri, Electron, egui, Slint, GPUI and iced" width="100%"></a>
<br><sub>Time to first window: median of 31 launches after 3 warm-ups, process start to first visible window. Bare windows. x64 (CyberRTX): Core i9-12900KS · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Windows 11 Pro 26H2 · commit 9ece2cbe · run 2026-11-19. ARM64 (YogaCL): Snapdragon X Elite X1E78100 · 32 GB LPDDR5-8448 · Adreno X1-85 · Windows 11 Home ARM64 26H2 · run 2026-11-19. Data: <a href="docs/benchmarks/comparison.json">x64</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> + <a href="docs/benchmarks/comparison-webview-arm64.json">webview</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-working-set.svg"><img src="docs/visualizations/comparison-working-set.svg" alt="Working set of each app's own process on Windows 11 x64 and ARM64" width="100%"></a>
<br><sub>Working set: the app's own process, sampled 3 s after the window shows (main process only for Tauri and Electron). Bare windows. x64 (CyberRTX) and ARM64 (YogaCL), 31 launches each after 3 warm-ups, run 2026-11-19. Data: <a href="docs/benchmarks/comparison.json">x64</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> + <a href="docs/benchmarks/comparison-webview-arm64.json">webview</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-binary-size.svg"><img src="docs/visualizations/comparison-binary-size.svg" alt="Release executable size on Windows 11 x64 and ARM64" width="100%"></a>
<br><sub>Binary size: the single exe in target/release; WebView2 and GTK4 are not included, and Electron's 234.6 / 216.1 MiB launcher (367.4 / 366.2 MiB unpacked npm runtime) is noted off-scale. Bare windows. x64 (CyberRTX) and ARM64 (YogaCL), run 2026-11-19. Data: <a href="docs/benchmarks/comparison.json">x64</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-memory.svg"><img src="docs/visualizations/comparison-memory.svg" alt="Memory of each app plus its child processes on Windows 11 x64 and ARM64" width="100%"></a>
<br><sub>Memory: the app plus its child processes, sampled 3 s after the window shows; Electron's Chromium children are counted on both x64 and ARM64, and Tauri's 6 WebView2 child processes are counted on x64 (not sampled on ARM64). x64 (CyberRTX) and ARM64 (YogaCL), run 2026-11-19. Data: <a href="docs/benchmarks/comparison.json">x64</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> + <a href="docs/benchmarks/comparison-webview-arm64.json">webview</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
</tr>
</table>

## Populated data grid: 500 and 5,000 rows

Measured on Windows 11 x64 (an ARM64 data-grid pass with idle/busy checks is not yet published). Five apps show the same table: 8 typed columns (ID, name, city, department, date, score, yes/no, balance) in a 1000×640 window with 24 px rows, 120 px columns, and 12 px Segoe UI. The harness watches the screen from outside each app and injects real mouse and keyboard input. Each app is written the normal way for its toolkit:

- **native-gui:** its `DataGrid` widget, an owner-drawn Win32 control that paints only the rows on screen.
- **Tauri 2:** a plain HTML `<table>` with every row in the page and no virtualization. A web app could add a virtual-scrolling library, which would cut its 5,000-row time and memory, but that is extra code the other apps don't need.
- **iced:** the built-in `table` widget in a `scrollable`; it builds a widget for every cell.
- **Slint:** a `ListView` of row components; only visible rows are created.
- **GPUI:** a `uniform_list`; only visible rows are built each frame.

<p align="center">
  <a href="docs/benchmarks/grid-screens/side-by-side-x64.png"><img src="docs/benchmarks/grid-screens/side-by-side-x64.png" alt="The five grid apps side by side on Windows 11 x64, each showing the same 500-row table" width="100%"></a>
  <br>
  <sub>The populated 500-row grids as captured by the harness on x64 (CyberRTX), unedited. Each label gives the data rows visible. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 7:59–8:27 PM PT · release builds · 31 launches per app and row count after 3 warm-ups, round-robin; 5 interaction sessions after 1 warm-up, 7 clicks and 7 F2 presses each. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a>, report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
</p>

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/grid-render-time.svg"><img src="docs/visualizations/grid-render-time.svg" alt="Time from process start until the populated grid is on screen, 500 and 5,000 rows" width="100%"></a>
<br><sub>Render time: process start until rows show in two bands of the grid. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 7:59–8:27 PM PT · release builds · 31 launches per app and row count after 3 warm-ups, round-robin; 5 interaction sessions after 1 warm-up, 7 clicks and 7 F2 presses each. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a>, report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/grid-memory.svg"><img src="docs/visualizations/grid-memory.svg" alt="Working set of each grid app and its child processes" width="100%"></a>
<br><sub>Memory: the app and every child process it started (WebView2 for Tauri), 3 s after the grid shows. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 7:59–8:27 PM PT · release builds · 31 launches per app and row count after 3 warm-ups, round-robin. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a>, report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
</td>
</tr>
</table>

What the grid numbers say (medians; full breakdown in the [report](docs/benchmarks/data-grid-comparison.md)):

- **native-gui leads on render time and memory.** It shows the grid in 63.6 ms at 500 rows and 65.3 ms at 5,000. Next are Slint (306.2 / 316.2 ms), Tauri at 500 rows (366.8 ms), GPUI (382.6 / 384.0 ms), and iced (579.8 / 729.5 ms); Tauri needs 675.8 ms at 5,000 rows. The ranges don't overlap. Memory is 15.6 / 17.4 MiB, against GPUI 59.4 / 61.7, Slint 78.4 / 81.9, iced 179.4 / 332.8, and Tauri 378.9 / 667.0 MiB with WebView2. Its exe is also the smallest: 1.06 MiB, against 8.22 to 14.13 MiB.
- **Click, F2 edit, and scroll smoothness:** At 5,000 rows, `native-gui` (17.1 ms click, 16.9 ms F2) and Slint (17.0 ms / 17.0 ms) both respond within one 59 Hz display refresh, followed by GPUI (33.4 / 33.3 ms), Tauri (33.3 / 50.3 ms), and iced (50.2 / 50.6 ms). On wheel scrolling, `iced` hits 60.0 fps with 0 jank frames over 3,600 frames; `native-gui` runs at 59.5 fps (25 of 3,574 jank), GPUI at 58.8 fps (74 of 3,521), Slint at 57.5 fps (146 of 3,454), and unvirtualized Tauri drops to 21.1 fps (894 of 967).

## Core engine & other platforms

- **Core engine microbenchmarks & CI budgets:** [Benchmark Results](docs/benchmarks/benchmark-results.md) (Criterion `MockBackend` benchmarks on Windows 11 ARM64 and PRD §8.3 budgets enforced by CI: `< 100 µs` widget-graph mutation on 10,000 nodes, `< 1 ms` event dispatch).
- **Per-OS stripped binary footprint:** [v1.0 Startup & Binary Size Audit](docs/benchmarks/v1-startup-and-binary-size-benchmarks.md) (Win32 `0.53 MiB`, macOS Cocoa `0.72 MiB`, Linux GTK4 `0.87 MiB` stripped single-window release binaries).
- **Audited public claim bundles:** [Public Benchmark Claims](docs/benchmarks/public/benchmarks.md) (SHA-256-pinned artifacts and reproduction checks).
