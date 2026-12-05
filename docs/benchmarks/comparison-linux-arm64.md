# Framework Comparison (Linux GTK4 / X11)

Measured comparison evidence for `native-gui` against framework
comparators on Linux. Every number was produced by
`scripts/benchmarks/run_comparison_linux.py` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.
These cells are not comparable with the Windows or macOS lanes.

- **Date:** 2026-12-02 17:57 UTC
- **Host:** Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU (12 cores / 12 threads) · 32 GB RAM · OS drive Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe SSD, 1,024 GB) · Ubuntu 26.04.1 LTS (Resolute Raccoon) (Ubuntu 26.04 base), kernel 7.0.0-38-generic (aarch64) · XFCE on X11 (xfwm4, compositing on) · CPU governor and clocks not recorded, all idle states enabled · 2944x1840 @ 90 Hz, 100% scale · Rust 1.93.0 · built from commit 529e11e6 · run 2026-12-02
- **Launch condition:** SCHED_OTHER, nice 0, I/O class best-effort level 4 (helper normalizes before each spawn; apps inherit it)
- **CPU power:** CPU governor and clocks not recorded, all idle states enabled
- **Measured core clock:** not sampled
- **Other windows on screen at start:** desktop assistant app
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
| native-gui | 1.76 MiB | 94.7 ms | 92.2 / 103.6 ms (n=31) | 140.16 MiB | 140.16 MiB | 52.11 MiB | gui_widget_window example, gtk-backend feature (GTK4 controls) |
| native-gui software | 1.76 MiB | 62.7 ms | 60.3 / 68.0 ms (n=31) | 49.66 MiB | 50.03 MiB | 18.04 MiB | gui_widget_window example with NATIVE_GUI_GTK_RENDERER=software (GTK cairo renderer, GDK OpenGL/Vulkan off) |
| Tauri | 5.82 MiB | 102.4 ms | 88.2 / 110.7 ms (n=31) | 209.01 MiB | 209.01 MiB | 91.05 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |

- **Tauri page loaded:** median 733.3 ms (P10 720.0 / P90 758.4 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WebKitGTK reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (ELF):** native-gui ARM64, native-gui software ARM64, Tauri ARM64.

<sub>Measured on: Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU (12 cores / 12 threads) · 32 GB RAM · OS drive Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe SSD, 1,024 GB) · Ubuntu 26.04.1 LTS (Resolute Raccoon) (Ubuntu 26.04 base), kernel 7.0.0-38-generic (aarch64) · XFCE on X11 (xfwm4, compositing on) · CPU governor and clocks not recorded, all idle states enabled · 2944x1840 @ 90 Hz, 100% scale · Rust 1.93.0 · built from commit 529e11e6 · run 2026-12-02</sub>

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
| Tauri package | not-run (NSIS installer is a Windows package; this lane does not build a .deb or AppImage cell) | package-level Tauri cell is documented on the Windows lane only |

Caveats:

- Electron's runtime size is the *unpacked* `node_modules/electron/dist`
  payload downloaded by npm (`electron@44.4.5`,
  aarch64); an installer/distributable would add packaging overhead
  and is not measured here.
- The Windows reports size a Tauri NSIS installer that excludes WebView2. This
  Linux lane does not build a .deb or AppImage; Tauri here uses the system
  WebKitGTK library, which is also not bundled in the release executable.
- Electron's main-process working set is the protocol-parity number (same
  sampling as the rows above); its process tree adds the Chromium children and
  is the real runtime floor for judging the webview tax.

## How to reproduce

```sh
# Linux: builds every comparator and rewrites the comparison-linux files
python3 scripts/benchmarks/run_comparison_linux.py

# re-measure without rebuilding
python3 scripts/benchmarks/run_comparison_linux.py --skip-build

# startup breakdown for native-gui and the GTK4 floor app
python3 scripts/benchmarks/linux_startup_profile.py --out target/bench-linux/profile
```

Run it from a logged-in X11 desktop session (or XWayland) at normal priority,
with other app windows minimized or closed: a window that keeps repainting
competes for the GPU and the compositor. The report records the CPU governor,
EPP, turbo and idle-state settings and samples every core's clock during the
timed launches; it does not change them.
The helper `scripts/benchmarks/linux_time_launch.c` is compiled on demand
(`apt install build-essential libx11-dev libxres-dev`). Tauri needs
`libwebkit2gtk-4.1-dev`; GPUI needs the xkbcommon, X11-xcb, fontconfig,
and Vulkan headers. Electron runs with `--no-sandbox` when its
`chrome-sandbox` helper is not setuid root and the kernel blocks
unprivileged user namespaces.
