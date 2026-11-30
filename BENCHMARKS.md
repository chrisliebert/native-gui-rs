# Benchmarks

How `native-gui` compares with Tauri, Electron, egui, Slint, GPUI, and iced on startup, memory, binary size, and a populated data grid. [Back to the README](README.md).

## Summary

Across 31-launch release benchmarks on Windows 11 (**x64** and **ARM64**), a `native-gui` window shows its real controls **12.5 ms** after launch on x64 and **17.8 ms** on ARM64 (`1.19 MiB` / `1.02 MiB` release executable, `11.78 MiB` / `18.04 MiB` working set). On x64, Tauri's window appears at `18.2 ms` (`32.9 ms` on ARM64) but stays blank until its page loads at **204.7 ms** (**389.0 ms** on ARM64); Electron takes **90.4 ms** (`115.1 ms` ARM64), egui **137.1 ms** (`134.6 ms` ARM64), Slint **148.3 ms** (`330.2 ms` ARM64), GPUI **335.2 ms** (`149.8 ms` ARM64), and iced **473.6 ms** (`364.8 ms` ARM64).

In a populated data grid on Windows 11 x64, `native-gui` draws 5,000 rows in **88.7 ms** and uses **16.1 MiB**; the next fastest is Slint at **205.4 ms** (`81.9 MiB`) and the next leanest is GPUI at **61.5 MiB** (`374.5 ms`). It does not win every metric: GPUI and Slint show a row click a little sooner (`16.8` and `16.9 ms` vs `18.0 ms`, and at 500 rows `native-gui` takes one display refresh longer, `33.2 ms`; `F2` edits are level at `16.5–16.8 ms`), and iced scrolls with `0` jank frames (`60.0 fps`, vs `59.7 fps` with `12` jank frames over `3,588` frames). On ARM64, `native-gui` draws 5,000 rows in **115.7 ms** using **22.3 MiB**; the next fastest is GPUI at **247.7 ms** (`200.5 MiB`) and the next leanest is Slint at **154.8 MiB** (`501.8 ms`). See the [full data-grid report](docs/benchmarks/data-grid-comparison.md) for all per-framework interaction and scroll measurements and setup notes.

<sub>Bare-window comparison: release builds, median of 31 launches after 3 warm-ups, round-robin, timed from process start to the first visible window. On x64 every app was launched at Normal priority (Normal priority class, memory priority 5, normal I/O priority), the same as an app opened from Explorer: the harness sets this on itself before the first launch and checks that a child gets it. Earlier x64 runs were started from a scheduled task, whose lowered priority every launched app inherited; the ARM64 column was measured before the harness set it. On x64 the spreads of `native-gui` and Tauri's blank shell no longer overlap (`native-gui` P10–P90 is 9.9–14.2 ms, with 1 of 31 launches taking 47.9 ms; Tauri is 16.2–21.5 ms); they touch on ARM64 (`native-gui` P10–P90 is 15.5–31.2 ms, with 6 of 31 launches taking 23–33 ms; Tauri is 30.9–35.4 ms). The x64 column was rerun on `2026-11-30` and the ARM64 column on `2026-11-29`, each machine in one session covering every framework and the data grid (on x64 with background user apps closed); both machines ran the same versions (`iced` 0.14), and Tauri's process-tree memory counts its 6 WebView2 child processes on both. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.10075 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30, 12:06–12:10 AM PT (grid run: 12:10–12:38 AM PT, same machine and build) · every app launched at Normal priority, as from Explorer. ARM64 (YogaCL): Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance power mode, on AC power · 2944×1840 at 100% scale, Windows text size 175% · Rust 1.97.1 · built from commit 2b79e3a3 · run 2026-11-29, 5:41–5:53 PM PT (grid run: 5:53–6:28 PM PT, same machine and build). Full results: [startup (x64)](docs/benchmarks/comparison.md) · [startup (ARM64)](docs/benchmarks/comparison-arm64.md) · [data grid (x64 + ARM64)](docs/benchmarks/data-grid-comparison.md) · [core engine & CI budgets](docs/benchmarks/benchmark-results.md).</sub>

## Bare window: startup, memory, and size

Measured on Windows 11 (**x64** and **ARM64**). Lower is better everywhere.

| Framework | Exe size (x64 / ARM64) | Time to first window (x64 / ARM64) | Working set, main (x64 / ARM64) | Memory, process tree (x64 / ARM64) |
|---|---|---|---|---|
| **native-gui** | **1.19 / 1.02 MiB** | **12.5 / 17.8 ms** | **11.78 / 18.04 MiB** | **11.78 / 18.04 MiB** |
| **Tauri 2** (blank window) | 7.88 / 6.66 MiB *(excl. WebView2)* | 18.2 / 32.9 ms *(blank)* | 24.52 / 27.44 MiB | 330.43 / 352.02 MiB |
| **Tauri 2** (page loaded) | — | 204.7 / 389.0 ms | — | — |
| **Electron** (blank window) | 234.64 / 216.08 MiB *(launcher)* | 90.4 / 115.1 ms *(blank)* | 89.83 / 99.45 MiB | 278.30 / 290.15 MiB |
| **egui** (`glow`, 0.32) | 4.02 / 3.67 MiB | 137.1 / 134.6 ms | 62.91 / 71.14 MiB | 62.91 / 71.14 MiB |
| **Slint** (`FemtoVG`, 1.19) | 11.35 / 10.17 MiB | 148.3 / 330.2 ms | 62.89 / 89.38 MiB | 62.89 / 89.38 MiB |
| **GPUI** (`DirectX`, 0.2.2) | 10.16 / 8.60 MiB | 335.2 / 149.8 ms | 49.32 / 46.14 MiB | 49.32 / 46.14 MiB |
| **iced** (`wgpu`, 0.14) | 10.30 / 8.91 MiB | 473.6 / 364.8 ms | 150.93 / 121.06 MiB | 150.93 / 121.06 MiB |

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-time-to-first-window.svg"><img src="docs/visualizations/comparison-time-to-first-window.svg" alt="Median time to first window on Windows 11 x64 and ARM64 for native-gui, Tauri, Electron, egui, Slint, GPUI and iced" width="100%"></a>
<br><sub>Time to first window: median of 31 launches after 3 warm-ups, process start to first visible window. Bare windows. x64 (CyberRTX): Core i9-12900KS · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Windows 11 Pro 26H2 · commit 2a181d8e · run 2026-11-30 · every app launched at Normal priority, as from Explorer. ARM64 (YogaCL): Snapdragon X Elite X1E78100 · 32 GB LPDDR5-8448 · Adreno X1-85 · Windows 11 Home ARM64 26H2 · commit 2b79e3a3 · run 2026-11-29. Data: <a href="docs/benchmarks/comparison.json">x64</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> + <a href="docs/benchmarks/comparison-webview-arm64.json">webview</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-working-set.svg"><img src="docs/visualizations/comparison-working-set.svg" alt="Working set of each app's own process on Windows 11 x64 and ARM64" width="100%"></a>
<br><sub>Working set: the app's own process, sampled 3 s after the window shows (main process only for Tauri and Electron). Bare windows. x64 (CyberRTX) and ARM64 (YogaCL), 31 launches each after 3 warm-ups, run 2026-11-30 (x64) and 2026-11-29 (ARM64). Data: <a href="docs/benchmarks/comparison.json">x64</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> + <a href="docs/benchmarks/comparison-webview-arm64.json">webview</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-binary-size.svg"><img src="docs/visualizations/comparison-binary-size.svg" alt="Release executable size on Windows 11 x64 and ARM64" width="100%"></a>
<br><sub>Binary size: the single exe in target/release; WebView2 and GTK4 are not included, and Electron's 234.6 / 216.1 MiB launcher (367.4 / 366.2 MiB unpacked npm runtime) is noted off-scale. Bare windows. x64 (CyberRTX) and ARM64 (YogaCL), run 2026-11-30 (x64) and 2026-11-29 (ARM64). Data: <a href="docs/benchmarks/comparison.json">x64</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-memory.svg"><img src="docs/visualizations/comparison-memory.svg" alt="Memory of each app plus its child processes on Windows 11 x64 and ARM64" width="100%"></a>
<br><sub>Memory: the app plus its child processes, sampled 3 s after the window shows; Electron's Chromium children are counted on both x64 and ARM64, and Tauri's 6 WebView2 child processes are counted on both. x64 (CyberRTX) and ARM64 (YogaCL), run 2026-11-30 (x64) and 2026-11-29 (ARM64). Data: <a href="docs/benchmarks/comparison.json">x64</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a> (<a href="docs/benchmarks/comparison.md">report</a>), <a href="docs/benchmarks/comparison-arm64.json">ARM64</a> + <a href="docs/benchmarks/comparison-webview-arm64.json">webview</a> (<a href="docs/benchmarks/comparison-arm64.md">report</a>).</sub>
</td>
</tr>
</table>

## Populated data grid: 500 and 5,000 rows

Measured on Windows 11 x64 and ARM64. Five apps show the same table: 8 typed columns (ID, name, city, department, date, score, yes/no, balance) in a 1000×640 window with 24 px rows, 120 px columns, and 12 px Segoe UI. The harness watches the screen from outside each app and injects real mouse and keyboard input. Each app is written the normal way for its toolkit:

- **native-gui:** its `DataGrid` widget, an owner-drawn Win32 control that paints only the rows on screen.
- **Tauri 2:** a plain HTML `<table>` with every row in the page and no virtualization. A web app could add a virtual-scrolling library, which would cut its 5,000-row time and memory, but that is extra code the other apps don't need.
- **iced:** the built-in `table` widget in a `scrollable`; it builds a widget for every cell.
- **Slint:** a `ListView` of row components; only visible rows are created.
- **GPUI:** a `uniform_list`; only visible rows are built each frame.

<p align="center">
  <a href="docs/benchmarks/grid-screens/side-by-side-x64.png"><img src="docs/benchmarks/grid-screens/side-by-side-x64.png" alt="The five grid apps side by side on Windows 11 x64, each showing the same 500-row table" width="100%"></a>
  <a href="docs/benchmarks/grid-screens/side-by-side-arm64.png"><img src="docs/benchmarks/grid-screens/side-by-side-arm64.png" alt="The five grid apps side by side on Windows 11 ARM64, each showing the same 500-row table" width="100%"></a>
  <br>
  <sub>The populated 500-row grids as captured by the harness on x64 (CyberRTX, top) and ARM64 (YogaCL, bottom), unedited. Each label gives the data rows visible. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.10075 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30, 12:10–12:38 AM PT · every app launched at Normal priority, as from Explorer · release builds · 31 launches per app and row count after 3 warm-ups, round-robin; 5 interaction sessions after 1 warm-up, 7 clicks and 7 F2 presses each. ARM64 (YogaCL): Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance power mode, on AC power · 2944×1840 at 100% scale, Windows text size 175% · Rust 1.97.1 · built from commit 2b79e3a3 · run 2026-11-29, 5:53–6:28 PM PT · same protocol. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a> (x64), <a href="docs/benchmarks/grid-comparison-arm64.json">grid-comparison-arm64.json</a> (ARM64), report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
</p>

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/grid-render-time.svg"><img src="docs/visualizations/grid-render-time.svg" alt="Time from process start until the populated grid is on screen, 500 and 5,000 rows" width="100%"></a>
<br><sub>Render time: process start until rows show in two bands of the grid. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.10075 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30, 12:10–12:38 AM PT · every app launched at Normal priority, as from Explorer · release builds · 31 launches per app and row count after 3 warm-ups, round-robin; 5 interaction sessions after 1 warm-up, 7 clicks and 7 F2 presses each. ARM64 (YogaCL): Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance power mode, on AC power · 2944×1840 at 100% scale, Windows text size 175% · Rust 1.97.1 · built from commit 2b79e3a3 · run 2026-11-29, 5:53–6:28 PM PT · same protocol. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a> (x64), <a href="docs/benchmarks/grid-comparison-arm64.json">grid-comparison-arm64.json</a> (ARM64), report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/grid-memory.svg"><img src="docs/visualizations/grid-memory.svg" alt="Working set of each grid app and its child processes" width="100%"></a>
<br><sub>Memory: the app and every child process it started (WebView2 for Tauri), 3 s after the grid shows. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.10075 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30, 12:10–12:38 AM PT · every app launched at Normal priority, as from Explorer · release builds · 31 launches per app and row count after 3 warm-ups, round-robin. ARM64 (YogaCL): Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance power mode, on AC power · 2944×1840 at 100% scale, Windows text size 175% · Rust 1.97.1 · built from commit 2b79e3a3 · run 2026-11-29, 5:53–6:28 PM PT · same protocol. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a> (x64), <a href="docs/benchmarks/grid-comparison-arm64.json">grid-comparison-arm64.json</a> (ARM64), report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
</td>
</tr>
</table>

What the grid numbers say (medians; full breakdown in the [report](docs/benchmarks/data-grid-comparison.md)):

- **native-gui leads on render time and memory.** On x64 it shows the grid in 88.2 ms at 500 rows and 88.7 ms at 5,000. Next are Slint (194.9 / 205.4 ms), Tauri at 500 rows (358.0 ms), GPUI (373.8 / 374.5 ms), and iced (528.3 / 675.2 ms); Tauri needs 626.8 ms at 5,000 rows. The ranges don't overlap. Memory is 14.4 / 16.1 MiB, against GPUI 59.3 / 61.5, Slint 78.4 / 81.9, iced 179.0 / 333.4, and Tauri 397.4 / 684.4 MiB with WebView2. Its exe is also the smallest: 1.17 MiB, against 8.22 to 14.12 MiB.
- **Click, F2 edit, and scroll smoothness:** At 5,000 rows on x64, GPUI (16.8 ms click, 16.7 ms F2) and Slint (16.9 / 16.8 ms) respond within one 59 Hz display refresh, and `native-gui` is close behind (18.0 ms click, 16.5 ms F2); at 500 rows its row click takes one refresh longer (33.2 ms). Tauri (32.5 / 49.9 ms) and iced (33.9 / 50.3 ms) take two to three refreshes. On wheel scrolling, `native-gui` runs at 59.7 fps (12 jank frames of 3,588), iced 60.0 fps (0 of 3,600), GPUI 60.0 fps (1 of 3,594), Slint 59.7 fps (14 of 3,586), and unvirtualized Tauri drops to 21.1 fps (892 of 966).
- **On ARM64 (YogaCL):** `native-gui` shows the grid in 119.1 ms at 500 rows and 115.7 ms at 5,000, ahead of GPUI (221.0 / 247.7 ms), Slint (504.0 / 501.8 ms), Tauri at 500 rows (596.0 ms), and iced (599.3 / 719.6 ms); Tauri needs 1,013.9 ms at 5,000 rows. Memory is 20.8 / 22.3 MiB, against iced 143.6 / 292.9, Slint 151.7 / 154.8, GPUI 197.6 / 200.5, and Tauri 446.5 / 753.9 MiB with WebView2; the grid exe is 1.00 MiB against 6.93 to 12.50 MiB. At 5,000 rows a click shows in 16.2 ms and an F2 edit in 16.4 ms, then Slint (17.6 / 33.7 ms), GPUI (33.2 / 33.0 ms), Tauri (50.1 / 67.9 ms), and iced (50.5 / 51.8 ms). Every app except Tauri scrolls at 60.0 fps with 0 jank frames; Tauri runs at 27.3 fps (167 of 1,307 jank). This laptop's Windows text size is 175%, which enlarges WebView2 text, so Tauri's rows are 40 px tall and 15 fit on screen against 24–25 for the others.

## macOS (MacBook Air M4)

First published bare-window comparison on macOS, run **2026-11-30** from 12:27–12:33 AM PT with the same protocol as the Windows columns: release builds, median of 31 launches after 3 warm-ups, round-robin, timed from process start to the first visible titled window. These cells are **not comparable** with the Windows figures: the display path, scheduler, and memory metric differ (macOS working set is the kernel physical footprint, the number Activity Monitor labels Memory). There was no earlier published time-to-window or data-grid run on this Mac to compare against. The data-grid harness is Windows-only and was not ported for this pass.

On this Mac, a `native-gui` window (Cocoa / AppKit controls) shows up **137.9 ms** after launch (`1.35 MiB` release executable, `16.11 MiB` working set). iced is close behind at **143.2 ms** (`7.90 MiB` / `64.70 MiB`); the P10–P90 bands almost touch (`native-gui` 132.0–140.5 ms, iced 139.1–147.4 ms). egui takes **166.7 ms** (`4.05 MiB` / `103.88 MiB`), Tauri's window appears at **187.6 ms** and stays blank until its page loads at **223.1 ms** (`6.00 MiB` / `25.03 MiB`, system WebKit), Electron at **243.6 ms** (`38.45 MiB` main process, `101.88 MiB` with 3 Chromium children), and Slint at **277.7 ms** (`10.52 MiB` / `67.83 MiB`). GPUI did not build: `xcrun metal` is not in Command Line Tools, and the Xcode.app Metal Toolchain component is not installed.

Those times sit at a measured Cocoa / AppKit launch floor, not a 130 ms harness artifact. A minimal Swift `NSWindow` `Floor.app`, timed with the same helper (31 launches after 3 warm-ups), has a median of **128.4 ms** (P10 121.0 / P90 130.6 ms). Warm launches reach `main` in about 3–5 ms; `NSApplication.shared` plus `setActivationPolicy` takes about 60–80 ms; `finishLaunching` about 10–12 ms; and the window server lists the titled window about 8–30 ms after `orderFront`. The first launch of a newly copied ad-hoc binary can take 70–123 ms to reach `main`; that cost is already discarded by the three warm-ups. The `gui_widget_window` example spends about 30 ms after `finishLaunching` building its widget tree before `show`. Details and the floor app are in [comparison-macos.md](docs/benchmarks/comparison-macos.md#cocoa-launch-floor). Cocoa startup code was not changed.

| Framework | Exe size | Time to first window | Working set (main / tree) |
|---|---|---|---|
| **native-gui** | **1.35 MiB** | **137.9 ms** | **16.11 / 16.11 MiB** |
| iced 0.14 | 7.90 MiB | 143.2 ms | 64.70 / 64.70 MiB |
| egui 0.32 | 4.05 MiB | 166.7 ms | 103.88 / 103.88 MiB |
| **Tauri 2** (blank window) | 6.00 MiB *(excl. system WebKit)* | 187.6 ms *(blank)* | 25.03 / 25.03 MiB |
| **Tauri 2** (page loaded) | 6.00 MiB *(excl. system WebKit)* | 223.1 ms | 25.03 / 25.03 MiB |
| **Electron** | runtime 500.61 MiB unpacked | 243.6 ms | 38.45 / 101.88 MiB |
| Slint 1.19 | 10.52 MiB | 277.7 ms | 67.83 / 67.83 MiB |
| GPUI 0.2.2 | not-run | not-run (Metal toolchain missing) | not-run |

<p align="center">
  <a href="docs/visualizations/startup-samples-macos.svg"><img src="docs/visualizations/startup-samples-macos.svg" alt="Time-to-first-window sample spreads on macOS for native-gui, iced, egui, Tauri, Electron, and Slint" width="100%"></a>
  <br>
  <sub>Time to first window on macOS: 31 launches after 3 warm-ups, round-robin. MacBook Air (M4, 10 cores / 10 threads) · 16 GB LPDDR5 · Apple M4 GPU · APPLE SSD AP0512Z (Apple Fabric SSD, 500 GB) · macOS 27.2.1 (build 26B131) · Low Power Mode off, on AC power · 2940×1912 (Looks like 1470×956 at 2×), 200% scale · Rust 1.100.1 · built from commit 2a181d8e · run 2026-11-30, 12:27–12:33 AM PT. Data: <a href="docs/benchmarks/comparison-macos.json">comparison-macos.json</a> + <a href="docs/benchmarks/comparison-webview-macos.json">webview</a>, report <a href="docs/benchmarks/comparison-macos.md">comparison-macos.md</a>.</sub>
</p>

<sub>Bare-window comparison on macOS, same launch protocol as the Windows columns. Full results: [startup (macOS)](docs/benchmarks/comparison-macos.md).</sub>

## Core engine & other platforms

- **Core engine microbenchmarks & CI budgets:** [Benchmark Results](docs/benchmarks/benchmark-results.md) (Criterion `MockBackend` benchmarks on Windows 11 ARM64 and PRD §8.3 budgets enforced by CI: `< 100 µs` widget-graph mutation on 10,000 nodes, `< 1 ms` event dispatch).
- **macOS bare-window comparison:** [comparison-macos.md](docs/benchmarks/comparison-macos.md) (MacBook Air M4, 2026-11-30; not comparable with the Windows columns).
- **Per-OS stripped binary footprint:** [v1.0 Startup & Binary Size Audit](docs/benchmarks/v1-startup-and-binary-size-benchmarks.md) (Win32 `0.53 MiB`, macOS Cocoa `0.72 MiB`, Linux GTK4 `0.87 MiB` stripped single-window release binaries).
- **Audited public claim bundles:** [Public Benchmark Claims](docs/benchmarks/public/benchmarks.md) (SHA-256-pinned artifacts and reproduction checks).
