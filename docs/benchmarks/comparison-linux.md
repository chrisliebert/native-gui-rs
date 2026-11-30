# Framework Comparison (Linux GTK4 / X11)

Measured comparison evidence for `native-gui` against framework
comparators on Linux. Every number was produced by
`scripts/benchmarks/run_comparison_linux.py` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.
These cells are not comparable with the Windows or macOS lanes.

- **Date:** 2026-11-30 16:24 UTC
- **Host:** 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB RAM · NVIDIA GeForce RTX 3090 Ti (driver 615.71.09) · OS drive Samsung SSD 970 EVO Plus 500GB (NVMe SSD, 500 GB) · Linux Mint 22.3 (Zena) (Ubuntu 24.04 base), kernel 7.0.0-44-generic (x86_64) · XFCE on X11 (xfwm4, compositing on) · CPU governor powersave (EPP balance_performance) · 2560x1440 @ 60 Hz, 100% scale · Rust 1.97.1 · built from commit 4f31923f · run 2026-11-30
- **Launch condition:** SCHED_OTHER, nice 0, I/O class best-effort level 4 (helper normalizes before each spawn; apps inherit it)
- **Protocol:** release builds; time-to-window = 31 measured launches
  per framework after 3 discarded warm-up launches, run round-robin
  across frameworks. A clock starts immediately before the process is
  spawned and stops when the app's own titled top-level window is
  viewable (mapped by the window manager). The helper
  (`scripts/benchmarks/linux_time_launch.c`) waits on X events for new
  top-level windows and rechecks at least every 1 ms; the owner comes from
  `_NET_WM_PID` or the X-Resource extension. Every app runs on X11
  (`GDK_BACKEND=x11`, `WINIT_UNIX_BACKEND=x11`).
  Working set (resident set) is sampled 3 s after the window
  is up (same delay as `scripts/measure_memory.sh`).
- **Scope:** bare windows only (no widgets beyond a default window) so the
  comparison isolates framework + runtime cost, not application work.

## Results

| Framework | Release exe | Time-to-window (median) | P10 / P90 | Working set | Peak working set | Private (anonymous) | Comparator app |
|---|---|---|---|---|---|---|---|
| native-gui | 1.93 MiB | 91.0 ms | 85.5 / 108.9 ms (n=31) | 144.06 MiB | 144.06 MiB | 27.18 MiB | gui_widget_window example, gtk-backend feature (GTK4 controls) |
| egui | 6.88 MiB | 156.5 ms | 125.0 / 174.8 ms (n=31) | 75.64 MiB | 75.64 MiB | 17.87 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 12.81 MiB | 220.4 ms | 214.3 / 232.9 ms (n=31) | 205.16 MiB | 205.16 MiB | 37.28 MiB | iced 0.14 minimal app (wgpu + tiny-skia features, plus the default x11/wayland window features) |
| Tauri | 6.43 MiB | 67.7 ms | 51.3 / 92.4 ms (n=31) | 189.25 MiB | 189.25 MiB | 35.96 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |
| Slint | 20.27 MiB | 117.8 ms | 100.8 / 159.4 ms (n=31) | 76.89 MiB | 76.89 MiB | 15.58 MiB | Slint 1.19 minimal app (default features: winit + FemtoVG renderer) |
| GPUI | 17.30 MiB | 183.7 ms | 179.2 / 197.9 ms (n=31) | 244.57 MiB | 244.57 MiB | 63.70 MiB | GPUI 0.2.2 (Zed, crates.io) minimal app (Blade / Vulkan renderer) |

- **Tauri page loaded:** median 866.7 ms (P10 778.2 / P90 897.6 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WebKitGTK reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (ELF):** native-gui x86_64, egui x86_64, iced x86_64, Tauri x86_64, Slint x86_64, GPUI x86_64, Electron x86_64.

<sub>Measured on: 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB RAM · NVIDIA GeForce RTX 3090 Ti (driver 615.71.09) · OS drive Samsung SSD 970 EVO Plus 500GB (NVMe SSD, 500 GB) · Linux Mint 22.3 (Zena) (Ubuntu 24.04 base), kernel 7.0.0-44-generic (x86_64) · XFCE on X11 (xfwm4, compositing on) · CPU governor powersave (EPP balance_performance) · 2560x1440 @ 60 Hz, 100% scale · Rust 1.97.1 · built from commit 4f31923f · run 2026-11-30</sub>

Interpreting the columns:

- **Release exe** is the single executable in `target/release`. It excludes
  runtime prerequisites such as system WebKit (Tauri) or the Electron
  runtime, which are called out per row.
- **Time-to-window** measures process start to first visible window and
  includes runtime initialization (GL/Vulkan surface setup for
  egui/iced/Slint/GPUI). The binaries are warm in the OS file cache after
  the warm-up launches, so this is launch cost, not disk cost. Compare
  medians together with the P10/P90 spread: a gap smaller than the spread
  is a tie on this host.
- **Webview caveat (Tauri, Electron):** both show their window before the web
  content has loaded, so for them time-to-window counts a blank shell. The
  native-gui window already has its real controls laid out and painted at that
  moment. The Tauri page-loaded line above shows how much later its content
  arrives.
- **Working set / peak / private** are post-show samples of the *whole process*. On this Linux lane, working set is the process resident set (`VmRSS` in `/proc/<pid>/status`, the closest match to a Windows working set: it counts shared library pages the process has mapped), sampled 3 s after the window appears. Peak is `VmHWM`, the high-water resident set up to that sample. Private (anonymous) is `RssAnon`: heap and other memory no other process can share. The gap between the two is mostly mapped shared libraries, including the GPU driver's GL or Vulkan libraries for every app that opens a GPU surface.
  Widget graphs are identical (empty windows), so this is the framework floor,
  not an application budget.

## Webview comparator cells

Electron and a package-level Tauri cell use the same protocol pieces
(time-to-window = median of 31 launches after 3 warm-ups; working set sampled 3 s
after the window appears) but are reported separately: Electron ships an npm
runtime plus an app payload rather than a single release exe, and the Tauri
package cell on Windows is an NSIS installer, which this Linux lane does not produce.

| Cell | Value | Notes |
|---|---|---|
| Electron runtime (unpacked, npm) | 282.58 MiB | electron npm runtime + minimal app (apps/electron-min) |
| Electron app payload | 1376 bytes | `main.js` + `index.html` + `package.json` |
| Electron launcher exe | 218.01 MiB | `electron` binary alone (the process the protocol launches) |
| Electron time-to-window (median of 31) | 135.8 ms | P10 113.1 / P90 151.3 ms; same window-title protocol as the rows above |
| Electron working set (main process) | 166.34 MiB | protocol parity with the cargo rows; peak 166.34 MiB |
| Electron working set (process tree) | 758.76 MiB | main process + 7 Chromium children - the real runtime floor |
| Tauri package | not-run (NSIS installer is a Windows package; this lane does not build a .deb or AppImage cell) | package-level Tauri cell is documented on the Windows lane only |

Caveats:

- Electron's runtime size is the *unpacked* `node_modules/electron/dist`
  payload downloaded by npm (`electron@44.4.5`,
  x86_64); an installer/distributable would add packaging overhead
  and is not measured here.
- The Windows reports size a Tauri NSIS installer that excludes WebView2. This
  Linux lane does not build a .deb or AppImage; Tauri here uses the system
  WebKitGTK library, which is also not bundled in the release executable.
- Electron's main-process working set is the protocol-parity number (same
  sampling as the rows above); its process tree adds the Chromium children and
  is the real runtime floor for judging the webview tax.

## GTK4 launch floor

A short C program (`scripts/benchmarks/linux_floor.c`) that opens one
titled `GtkApplicationWindow` and enters the GTK main loop was timed with
the same `linux_time_launch` helper and the same 31-after-3 protocol, on
this host right after the suite (2026-11-30, 8:24 AM PT).

| Floor app | Time-to-window (median) | P10 / P90 | Working set | Private (anonymous) |
|---|---|---|---|---|
| `linux_floor` (GTK 4.14, plain C, no widgets) | 93.7 ms | 89.9 / 101.0 ms (n=31; min 84.5, max 112.1) | 126.5–144.1 MiB | 26.1–38.2 MiB |

The floor app's working set and private memory are two samples taken 3 s
after the window appeared, like the rows above.

native-gui's 91.0 ms (P10 85.5 / P90 108.9 ms) and 144.06 MiB working set
sit on this floor: the GTK4 backend adds no measurable launch or memory
cost over a bare GTK window. Most of the GTK4 working set is the GPU
driver's GL libraries that GTK's default `ngl` renderer maps (27.18 MiB of
native-gui's 144.06 MiB is private). Every app that opens a GL or Vulkan
surface maps the same kind of driver libraries, which is why the
working-set column is much higher on this lane than on Windows.

## Build notes

- All Rust apps were built with Rust 1.97.1, the toolchain of the Windows
  x64 lane. The default stable on this host (1.98.1) rejects
  `softbuffer` 0.4.8, which iced pulls in.
- `iced-min` turns iced's default features off. On Linux the window
  backends are default features, so this lane builds it with
  `--features iced/x11,iced/wayland`; the Windows and macOS lanes need no
  extra features.
- GPUI 0.2.2 pulls in `xattr` 0.2.3, which needs `libc::ENOATTR`. The
  committed `gpui-min/Cargo.lock` has `libc` 0.2.191, which no longer has it
  on Linux, so this run used a local lock with `libc` 0.2.189 and `mio`
  1.2.4. The committed lock was left unchanged.
- Electron ran with its sandbox on: this kernel allows unprivileged user
  namespaces, so no `--no-sandbox` flag was needed.
- The data-grid harness (`run_grid_comparison.ps1`, `GridBench.cs`) reads the
  screen through GDI and drives the apps through Win32 input, so it is
  Windows-only; there is no Linux data-grid run.

## How to reproduce

```sh
# Linux: builds every comparator and rewrites the comparison-linux files
python3 scripts/benchmarks/run_comparison_linux.py

# re-measure without rebuilding
python3 scripts/benchmarks/run_comparison_linux.py --skip-build
```

Run it from a logged-in X11 desktop session (or XWayland) at normal priority.
The helper `scripts/benchmarks/linux_time_launch.c` is compiled on demand
(`apt install build-essential libx11-dev libxres-dev`). Tauri needs
`libwebkit2gtk-4.1-dev`; GPUI needs the xkbcommon, X11-xcb, fontconfig,
and Vulkan headers. Electron runs with `--no-sandbox` when its
`chrome-sandbox` helper is not setuid root and the kernel blocks
unprivileged user namespaces.
