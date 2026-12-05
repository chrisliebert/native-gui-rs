# Benchmarks

> Measured in December 2026.

How `native-gui` compares with Tauri, Electron, egui, Slint, GPUI, and iced on startup, memory, binary size, and a populated data grid. Figures from different operating systems are not comparable. [Back to the README](README.md).

## Windows 11: Bare Window

| Framework | Exe size (x64 / ARM64) | Time to first window (x64 / ARM64) | Working set, main (x64 / ARM64) | Memory, process tree (x64 / ARM64) |
|---|---|---|---|---|
| **native-gui** | **1.19 / 1.03 MiB** | **12.5 / 14.1 ms** | **11.78 / 16.16 MiB** | **11.78 / 16.16 MiB** |
| **Tauri 2** (blank window) | 7.88 / 6.66 MiB *(excl. WebView2)* | 18.2 / 22.6 ms *(blank)* | 24.52 / 27.55 MiB | 330.43 / 341.88 MiB |
| **Tauri 2** (page loaded) | — | 204.7 / 253.5 ms | — | — |
| **Electron** (blank window) | 234.64 / 216.08 MiB *(launcher)* | 90.4 / 93.7 ms *(blank)* | 89.83 / 99.21 MiB | 278.30 / 292.77 MiB |
| **egui** (`glow`, 0.32) | 4.02 / 3.67 MiB | 137.1 / 115.0 ms | 62.91 / 66.05 MiB | 62.91 / 66.05 MiB |
| **Slint** (`FemtoVG`, 1.19) | 11.35 / 10.17 MiB | 148.3 / 286.6 ms | 62.89 / 83.74 MiB | 62.89 / 83.74 MiB |
| **GPUI** (`DirectX`, 0.2.2) | 10.16 / 8.60 MiB | 335.2 / 136.6 ms | 49.32 / 39.27 MiB | 49.32 / 39.27 MiB |
| **iced** (`wgpu`, 0.14) | 10.30 / 8.91 MiB | 473.6 / 348.1 ms | 150.93 / 119.87 MiB | 150.93 / 119.87 MiB |

CyberRTX (x64, Core i9-12900KS) and YogaCL (ARM64, Snapdragon X Elite), Windows 11, release builds, median of 31 launches after 3 warm-ups. native-gui P10–P90 is 9.9–14.2 ms on x64 (one of 31 launches took 47.9 ms) and 12.2–17.0 ms on ARM64; Tauri's blank window is 16.2–21.5 ms and 18.4–26.4 ms. Electron's unpacked npm runtime is 367.4 / 366.2 MiB.

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/comparison-time-to-first-window.svg"><img src="docs/images/comparison-time-to-first-window.svg" alt="Median time to first window on Windows 11 x64 and ARM64 for native-gui, Tauri, Electron, egui, Slint, GPUI and iced" width="100%"></a>
</td>
<td width="50%" valign="top">
<a href="docs/images/comparison-working-set.svg"><img src="docs/images/comparison-working-set.svg" alt="Working set of each app's own process on Windows 11 x64 and ARM64" width="100%"></a>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/comparison-binary-size.svg"><img src="docs/images/comparison-binary-size.svg" alt="Release executable size on Windows 11 x64 and ARM64" width="100%"></a>
</td>
<td width="50%" valign="top">
<a href="docs/images/comparison-memory.svg"><img src="docs/images/comparison-memory.svg" alt="Memory of each app plus its child processes on Windows 11 x64 and ARM64" width="100%"></a>
</td>
</tr>
</table>

## Windows 11: Populated Data Grid

Five apps show the same 8-column table in a 1000×640 window. The harness watches the screen and injects real mouse and keyboard input.

### Render Time and Memory

| Framework | 500 rows, x64 (ms / MiB) | 5,000 rows, x64 (ms / MiB) | 500 rows, ARM64 (ms / MiB) | 5,000 rows, ARM64 (ms / MiB) |
|---|---|---|---|---|
| **native-gui** | **88.2 / 14.4** | **88.7 / 16.1** | **78.3 / 19.2** | **78.4 / 20.7** |
| Slint | 194.9 / 78.4 | 205.4 / 81.9 | 364.1 / 151.4 | 370.8 / 154.8 |
| GPUI | 373.8 / 59.3 | 374.5 / 61.5 | 227.9 / 197.7 | 212.9 / 199.6 |
| **Tauri 2** | 358.0 / 397.4 | 626.8 / 684.4 | 410.4 / 445.3 | 843.5 / 751.6 |
| iced | 528.3 / 179.0 | 675.2 / 333.4 | 460.7 / 143.4 | 597.7 / 292.6 |

The grid exe is 1.17 MiB on x64 (1.02 MiB on ARM64) for native-gui, against 8.22 to 14.12 MiB on x64 and 6.93 to 12.50 MiB on ARM64. Tauri memory includes WebView2.

### Click, F2 Edit, and Scroll at 5,000 Rows

| Framework | Click, x64 | F2, x64 | Scroll, x64 | Click, ARM64 | F2, ARM64 | Scroll, ARM64 |
|---|---|---|---|---|---|---|
| **native-gui** | 18.0 ms | 16.5 ms | 59.7 fps (12 / 3,588 jank) | 16.3 ms | 15.8 ms | 60.0 fps (0 jank) |
| GPUI | 16.8 ms | 16.7 ms | 60.0 fps (1 / 3,594) | 32.2 ms | 16.7 ms | 59.5 fps (35 / 3,564) |
| Slint | 16.9 ms | 16.8 ms | 59.7 fps (14 / 3,586) | 17.4 ms | 17.7 ms | 60.0 fps (0 jank) |
| iced | 33.9 ms | 50.3 ms | 60.0 fps (0 / 3,600) | 49.8 ms | 49.6 ms | 59.9 fps (3 / 3,596) |
| **Tauri 2** | 32.5 ms | 49.9 ms | 21.1 fps (892 / 966) | 49.9 ms | 75.0 ms | 29.3 fps (157 / 1,311) |

At 500 rows on x64, a native-gui row click takes 33.2 ms (one display refresh longer). YogaCL's Windows text size is 175%, so Tauri's WebView2 rows are 40 px tall and 15 fit on screen, against 24–25 for the others.

Same machines as the bare-window table; 31 launches per app and row count after 3 warm-ups, plus 5 interaction sessions after 1 warm-up.

<p align="center">
  <a href="docs/images/grid-side-by-side-x64.png"><img src="docs/images/grid-side-by-side-x64.png" alt="The five grid apps side by side on Windows 11 x64, each showing the same 500-row table" width="100%"></a>
  <a href="docs/images/grid-side-by-side-arm64.png"><img src="docs/images/grid-side-by-side-arm64.png" alt="The five grid apps side by side on Windows 11 ARM64, each showing the same 500-row table" width="100%"></a>
</p>

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/grid-render-time.svg"><img src="docs/images/grid-render-time.svg" alt="Time from process start until the populated grid is on screen, 500 and 5,000 rows" width="100%"></a>
</td>
<td width="50%" valign="top">
<a href="docs/images/grid-memory.svg"><img src="docs/images/grid-memory.svg" alt="Working set of each grid app and its child processes" width="100%"></a>
</td>
</tr>
</table>

## macOS (MacBook Air M4)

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

MacBook Air M4, macOS 27.2.1, same 31-launch protocol. Not comparable with the Windows figures (different display path, scheduler, and memory metric). native-gui P10–P90 is 132.0–140.5 ms; iced is 139.1–147.4 ms. A minimal Swift `NSWindow` app (`Floor.app`), timed the same way, took 128.4 ms (P10 121.0 / P90 130.6 ms).

<p align="center">
  <a href="docs/images/startup-samples-macos.svg"><img src="docs/images/startup-samples-macos.svg" alt="Time-to-first-window sample spreads on macOS for native-gui, iced, egui, Tauri, Electron, and Slint" width="100%"></a>
</p>

## Linux (chris-rtx, GTK4 on X11)

| Framework | Exe size | Time to first window | Working set (main / tree) |
|---|---|---|---|
| **Tauri 2** (blank window) | 6.43 MiB *(excl. system WebKitGTK)* | 68.1 ms *(blank)* | 196.62 / 472.44 MiB |
| **native-gui** | **1.93 MiB** | **102.4 ms** | **151.46 / 151.46 MiB** |
| Slint 1.19 | 20.27 MiB | 120.4 ms | 77.85 / 77.85 MiB |
| **Electron** | runtime 282.58 MiB unpacked | 132.4 ms | 166.61 / 752.83 MiB |
| egui 0.32 | 6.88 MiB | 156.6 ms | 77.06 / 77.06 MiB |
| GPUI 0.2.2 | 17.30 MiB | 197.1 ms | 251.84 / 251.84 MiB |
| iced 0.14 | 12.81 MiB | 217.8 ms | 212.40 / 212.40 MiB |
| **Tauri 2** (page loaded) | 6.43 MiB *(excl. system WebKitGTK)* | 857.7 ms | 196.62 / 472.44 MiB |

Same Core i9-12900KS machine as the Windows x64 column, Linux Mint 22.3 on X11, same 31-launch protocol, CPU locked with turbo on. Not comparable with Windows or macOS. native-gui P10–P90 is 89.3–103.8 ms; a plain C GTK4 window took 93.0 ms (P10 90.9 / P90 96.1 ms). Of native-gui's 151.46 MiB working set, 27.21 MiB is private. With the opt-in software renderer, the native-gui window showed in 21.2 ms (P10 19.41 / P90 26.92 ms, 34.27 MiB working set). With the CPU at its 3.4 GHz base clock, native-gui took 113.7 ms (floor 109.1 ms); with stock `powersave` settings, 91.0 ms (floor 93.7 ms). With the NVIDIA user-space driver kept out (Mesa), GTK's cairo renderer was 76.6 ms and Mesa software GL 129.5 ms.

<p align="center">
  <a href="docs/images/startup-samples-linux.svg"><img src="docs/images/startup-samples-linux.svg" alt="Time-to-first-window sample spreads on Linux for native-gui, egui, iced, Tauri, Slint, GPUI, and Electron, plus native-gui with the opt-in software renderer" width="100%"></a>
</p>

## Linux (YogaCL, ARM64, GTK4 on X11)

| Framework | Exe size | Time to first window (median, P10 / P90) | Working set (main / tree) | Peak / Private |
|---|---|---|---|---|
| **native-gui** (`NATIVE_GUI_GTK_RENDERER=software`) | **1.76 MiB** | **62.7 ms** (`60.3 / 68.0 ms`, `n=31`) | **49.66 / 49.66 MiB** (`0` children) | 50.03 / 18.04 MiB |
| **native-gui** (default GTK4 GPU) | **1.76 MiB** | **94.7 ms** (`92.2 / 103.6 ms`, `n=31`) | 140.16 / 140.16 MiB (`0` children) | 140.16 / 52.11 MiB |
| **Tauri 2** (blank window) | 5.82 MiB *(excl. system WebKitGTK 2.52.6)* | 102.4 ms *(blank; `88.2 / 110.7 ms`, `n=31`)* | 209.01 / 498.80 MiB (`2` children) | 209.01 / 91.05 MiB |
| **Tauri 2** (page loaded) | 5.82 MiB *(excl. system WebKitGTK 2.52.6)* | 733.3 ms (`720.0 / 758.4 ms`, `n=31`) | 209.01 / 498.80 MiB (`2` children) | 209.01 / 91.05 MiB |
| **Tauri package** | not-run | not-run *(NSIS is Windows-only; no `.deb`/AppImage cell)* | not-run | not-run |
| Electron, egui, Slint, GPUI, iced, GTK4 floor | not-run | not-run | not-run | not-run |

YogaCL, Ubuntu 26.04.1 LTS on X11, on battery, same 31-launch protocol. Not comparable with the Windows, macOS, or Linux x64 columns.

## Startup Profiling (macOS and Linux)

Where time to first window goes, stage by stage, for `native-gui`'s bare window and each platform's floor app (a Swift `NSWindow` `Floor.app` on macOS, a plain C `GtkApplicationWindow` on Linux). Cells are the median in ms, then the share of that app's median time to detection. The stages are not identical on the two systems; read each column against its own floor.

| Phase | Linux native-gui | Linux floor | macOS native-gui | macOS floor |
|---|---|---|---|---|
| Spawn, exec and dynamic loading, up to `main` | 7.3 (6.5%) | 7.4 (6.7%) | 10.24 (7.6%) | 8.46 (6.6%) |
| App code before the toolkit starts | part of native-gui's own ~4 ms below | — | 4.38 (3.2%) | 4.56 (3.6%) |
| Toolkit init and display/GPU connection | 46.9 (41.8%), `gtk_init` | inside `g_application_run` | 68.33 (50.2%) | 69.84 (54.6%) |
| ↳ largest single item | Mesa EGL vendor probe, 17.4 (15.5%) | 17.6 (15.9%) | WindowServer connection (`CGSMainConnectionID`), 42.27 (31.1%) | 41.72 (32.6%) |
| Platform services (GIO, D-Bus) | 13.1 (11.7%) | 13.4 (12.1%) | — | — |
| Window creation and widgets | about 4 (3–4%) | — | 30.00 (22.1%) | 21.97 (17.1%) |
| Show and first paint | 40.2 (35.9%), show call; first `eglMakeCurrent` is 34.7 (31.0%) of it | 42.9 (38.8%); 37.0 (33.5%) | 18.80 (13.9%), order front, then first paint and Core Animation commit | 13.10 (10.3%) |
| Window detected by the harness | 0.8 before the show call returns | — | 3.80 (2.8%) | 9.99 (7.8%) |
| **Median time to detection, profiled** | **112.1** | **110.5** | **136.0** | **127.8** |
| Median time to detection, not profiled | 114.1 | 109.4 | 131.7 | 126.9 |

On Linux, `main()` to the show call took 63.8 ms (57.0%) for native-gui and 59.6 ms (53.9%) for the floor.

| Stage | macOS native-gui | Floor.app |
|---|---|---|
| Process spawn (`posix_spawn` in the parent) | 1.02 (0.8%) | 0.91 (0.7%) |
| Exec and dynamic linker, to the first initializer | 7.87 (5.8%) | 6.28 (4.9%) |
| Remaining initializers and runtime init, to `main` | 1.35 (1.0%) | 1.27 (1.0%) |
| App code before the toolkit | 4.38 (3.2%) | 4.56 (3.6%) |
| `NSApplication.sharedApplication`, excluding the connection | 15.01 (11.0%) | 16.80 (13.1%) |
| WindowServer connection (`CGSMainConnectionID`) | 42.27 (31.1%) | 41.72 (32.6%) |
| `setActivationPolicy` and `finishLaunching` | 10.99 (8.1%) | 11.19 (8.8%) |
| Backend setup after `finishLaunching` | 0.06 (0.0%) | 0.13 (0.1%) |
| Window creation (`NSWindow` init) | 21.58 (15.9%) | 21.27 (16.6%) |
| Widget construction and layout | 8.42 (6.2%) | 0.70 (0.5%) |
| Order front and activate | 1.18 (0.9%) | 1.10 (0.9%) |
| First paint and Core Animation commit | 17.62 (13.0%) | 12.00 (9.4%) |
| Compositing and `CGWindowList` detection | 3.80 (2.8%) | 9.99 (7.8%) |

Inside the WindowServer connection, the main thread mostly waits on IPC: 40.74 ms of 42.27 ms for native-gui, and 40.16 of 41.72 ms for the floor. The longest waits are about 14 ms in `CGSGetEventShmem` and about 9–10 ms in a TCC (privacy) check.

The Linux profile used a base-clock lock (turbo off, 3.4 / 2.6 GHz), so it is not the turbo-on headline run above.

Linux switch timings, same helper, 21 launches after 3 warm-ups, round-robin, under that base-clock lock:

| Switch | native-gui | GTK4 floor |
|---|---|---|
| None (default) | 116.1 ms | 107.2 ms |
| `GIO_USE_VFS=local` (skips the GVfs D-Bus module) | 109.7 ms | 107.7 ms |
| `__EGL_VENDOR_LIBRARY_FILENAMES` set to the NVIDIA vendor only (no Mesa probe) | 98.8 ms | 93.8 ms |
| Both of the above | 97.3 ms | 93.5 ms |
| Both, plus `GSK_RENDERER=cairo` (no GL context on the window) | 64.3 ms | 63.5 ms |

NVIDIA-only EGL saves 17.3 ms for native-gui and 13.4 ms for the floor (a system setting). `GIO_USE_VFS=local` saves 6.4 ms for native-gui and nothing for the floor. The cairo renderer saves another 33.0 ms for native-gui and 30.0 ms for the floor, at the cost of software rendering.

## Machines and How to Reproduce

Figures above were measured on:

- **CyberRTX** — Windows 11 and Linux (chris-rtx), Core i9-12900KS
- **YogaCL** — Windows 11 ARM64 and Linux ARM64, Snapdragon X Elite
- **MacBook Air M4** — macOS 27.2.1

**Prerequisites.** Rust (`cargo`) on every host, and Python 3 for the Unix runners and the chart scripts. Node.js and npm for the Electron and Tauri rows. Windows PowerShell 5.1+ for the `.ps1` runners (they compile `LaunchPriority.cs` and `GridBench.cs` with `Add-Type`; no separate .NET SDK). On macOS, Xcode or the developer tools for the Swift helpers, plus the Xcode Metal toolchain (`xcrun metal`) to build GPUI. On Linux, an X11 desktop session, `gcc`, and the GTK4, libx11, and libxres dev packages (`build-essential libgtk-4-dev libx11-dev libxres-dev` on Debian/Ubuntu); Tauri also needs `libwebkit2gtk-4.1-dev`, and GPUI needs the xkbcommon, X11-xcb, fontconfig, and Vulkan headers. Pillow is used only when regenerating grid side-by-side PNGs. Windows ARM64 runs must use a native ARM64 PowerShell.

**Method.** The comparison lanes build release binaries, discard 3 warm-up launches, then report the median, P10, and P90 of 31 measured launches, round-robin across frameworks. Time to first window is process start until that process's own visible, titled window is up (1 ms polling on Windows; `macos_time_launch.swift` or `linux_time_launch.c` elsewhere). Working set is sampled 3 s after the window appears. The runners record host power and CPU state but do not change them: quiet the machine yourself, and apply any CPU governor or turbo lock before the run. `scripts/benchmarks/quiesced-runner-profile.example.json` is an advisory checklist (`run_comparison.sh --profile-file` records it); it does not change the protocol.

Run these from the repository root.

Windows bare window, x64:

```powershell
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1
```

Windows bare window, ARM64:

```powershell
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -Label arm64
```

Windows data grid (add `-Label arm64` on ARM64):

```powershell
powershell -NoProfile -File scripts/benchmarks/run_grid_comparison.ps1
```

macOS:

```sh
python3 scripts/benchmarks/run_comparison_macos.py
```

Linux x64:

```sh
python3 scripts/benchmarks/run_comparison_linux.py
```

Linux ARM64 (this runner has no `--label`; use a separate output directory so an x64 run is not overwritten):

```sh
python3 scripts/benchmarks/run_comparison_linux.py --output-dir target/bench-results/linux-arm64
```

Startup profiling:

```sh
python3 scripts/benchmarks/macos_startup_profile.py --runs 31 --warmups 3
python3 scripts/benchmarks/linux_startup_profile.py --out target/bench-linux/profile
```

After a run, copy the JSON into `scripts/benchmarks/chart-data/` and refresh the charts on this page:

```sh
python3 scripts/benchmarks/generate_comparison_charts.py
python3 scripts/benchmarks/generate_grid_report.py
```

The comparison runners write under `target/bench-results/` (gitignored). The macOS startup profile writes `target/startup-profile/`; the Linux startup profile writes `target/bench-linux/profile/` by default. Flags, comparators, and host notes are in [scripts/benchmarks/README.md](scripts/benchmarks/README.md).
