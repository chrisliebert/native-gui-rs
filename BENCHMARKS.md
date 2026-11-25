# Benchmarks

How native-gui compares with Tauri, Electron, egui, Slint, GPUI and iced on startup, memory, binary size and a populated data grid. [Back to the README](README.md).

## Summary

On x64 (CyberRTX), a native-gui window shows its real controls 16.0 ms after launch. Tauri's window appears at 31.4 ms but stays blank until its page loads at 268.5 ms. Electron takes 94.0 ms, egui 222.9 ms, Slint 268.1 ms, GPUI 348.3 ms and iced 521.4 ms. In a full data grid, native-gui draws 5,000 rows in 65 ms and uses 17 MiB; the next best are Slint at 316 ms and GPUI at 62 MiB. See the [full data-grid report](docs/benchmarks/data-grid-comparison.md) for all per-framework interaction and scroll measurements and setup notes.

<sub>Bare-window comparison: release builds, median of 31 launches after 3 warm-ups, timed from process start to the first visible window. The spreads touch: native-gui's P10–P90 is 14.9–31.1 ms (11 of its 31 launches took 23–63 ms) and Tauri's is 31.0–31.7 ms. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 8:29–8:34 PM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin. Full results: [startup](docs/benchmarks/comparison.md) · [data grid](docs/benchmarks/data-grid-comparison.md).</sub>

## Bare window: startup, memory, and size

Measured on x64 (CyberRTX). Lower is better everywhere.

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-time-to-first-window.svg"><img src="docs/visualizations/comparison-time-to-first-window.svg" alt="Median time to first window on x64 for native-gui, Tauri, Electron, egui, Slint, GPUI and iced" width="100%"></a>
<br><sub>Time to first window: median of 31 launches after 3 warm-ups, process start to first visible window. Bare windows. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 8:29–8:34 PM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin. Data: <a href="docs/benchmarks/comparison.json">comparison.json</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a>, report <a href="docs/benchmarks/comparison.md">comparison.md</a>.</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-working-set.svg"><img src="docs/visualizations/comparison-working-set.svg" alt="Working set of each app's own process on x64" width="100%"></a>
<br><sub>Working set: the app's own process, sampled 3 s after the window shows. Bare windows. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 8:29–8:34 PM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin. Data: <a href="docs/benchmarks/comparison.json">comparison.json</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a>, report <a href="docs/benchmarks/comparison.md">comparison.md</a>.</sub>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-binary-size.svg"><img src="docs/visualizations/comparison-binary-size.svg" alt="Release executable size on x64" width="100%"></a>
<br><sub>Binary size: the single exe in target/release; WebView2 and GTK4 are not included. Bare windows. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 8:29–8:34 PM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin. Data: <a href="docs/benchmarks/comparison.json">comparison.json</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a>, report <a href="docs/benchmarks/comparison.md">comparison.md</a>.</sub>
</td>
<td width="50%" valign="top">
<a href="docs/visualizations/comparison-memory.svg"><img src="docs/visualizations/comparison-memory.svg" alt="Memory of each app plus its child processes on x64" width="100%"></a>
<br><sub>Memory: the app plus its child processes, sampled 3 s after the window shows; Tauri's and Electron's child processes are counted. Bare windows. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 8:29–8:34 PM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin. Data: <a href="docs/benchmarks/comparison.json">comparison.json</a> + <a href="docs/benchmarks/comparison-webview.json">webview</a>, report <a href="docs/benchmarks/comparison.md">comparison.md</a>.</sub>
</td>
</tr>
</table>

## Populated data grid: 500 and 5,000 rows

Five apps show the same table: 8 typed columns (ID, name, city, department, date, score, yes/no, balance) in a 1000×640 window with 24 px rows, 120 px columns and 12 px Segoe UI. The harness watches the screen from outside each app and injects real mouse and keyboard input. Each app is written the normal way for its toolkit:

- **native-gui:** its `DataGrid` widget, an owner-drawn Win32 control that paints only the rows on screen.
- **Tauri 2:** a plain HTML `<table>` with every row in the page and no virtualization. A web app could add a virtual-scrolling library, which would cut its 5,000-row time and memory, but that is extra code the other apps don't need.
- **iced:** the built-in `table` widget in a `scrollable`; it builds a widget for every cell.
- **Slint:** a `ListView` of row components; only visible rows are created.
- **GPUI:** a `uniform_list`; only visible rows are built each frame.

<p align="center">
  <a href="docs/benchmarks/grid-screens/side-by-side-x64.png"><img src="docs/benchmarks/grid-screens/side-by-side-x64.png" alt="The five grid apps side by side on CyberRTX, each showing the same 500-row table" width="100%"></a>
  <br>
  <sub>The populated 500-row grids as captured by the harness on CyberRTX, unedited. Each label gives the data rows visible. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.9974 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 9ece2cbe · run 2026-11-19, 7:59–8:27 PM PT · release builds · 31 launches per app and row count after 3 warm-ups, round-robin; 5 interaction sessions after 1 warm-up, 7 clicks and 7 F2 presses each. Data: <a href="docs/benchmarks/grid-comparison.json">grid-comparison.json</a>, report <a href="docs/benchmarks/data-grid-comparison.md">data-grid-comparison.md</a>.</sub>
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

- **native-gui leads on render time and memory.** It shows the grid in 63.6 ms at 500 rows and 65.3 ms at 5,000. Next are Slint (306.2 / 316.2 ms), Tauri at 500 rows (366.8 ms), GPUI (382.6 / 384.0 ms) and iced (579.8 / 729.5 ms); Tauri needs 675.8 ms at 5,000 rows. The ranges don't overlap. Memory is 15.6 / 17.4 MiB, against GPUI 59.4 / 61.7, Slint 78.4 / 81.9, iced 179.4 / 332.8 and Tauri 378.9 / 667.0 MiB with WebView2. Its exe is also the smallest: 1.06 MiB, against 8.22 to 14.13 MiB.
- **Full measurements and setup caveats:** Click latency, F2-to-editor latency, scroll FPS, and row-density comparisons are recorded in the [data-grid report](docs/benchmarks/data-grid-comparison.md) (where non-webview frameworks stay near display refresh / one-frame interaction bounds and Tauri's unvirtualized HTML table diverges).
