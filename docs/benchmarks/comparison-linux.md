# Framework Comparison (Linux GTK4 / X11)

Measured comparison evidence for `native-gui` against framework
comparators on Linux. Every number was produced by
`scripts/benchmarks/run_comparison_linux.py` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.
These cells are not comparable with the Windows or macOS lanes.

- **Date:** 2026-11-30 17:03 UTC
- **Host:** 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB RAM · NVIDIA GeForce RTX 3090 Ti (driver 615.71.09) · OS drive Samsung SSD 970 EVO Plus 500GB (NVMe SSD, 500 GB) · Linux Mint 22.3 (Zena) (Ubuntu 24.04 base), kernel 7.0.0-44-generic (x86_64) · XFCE on X11 (xfwm4, compositing on) · CPU governor performance, EPP performance, turbo off, frequency locked at 3.4 GHz (16 threads) / 2.6 GHz (8 threads), idle states C1E, C6, C8, C10 disabled · 2560x1440 @ 60 Hz, 100% scale · Rust 1.97.1 · built from commit 33d0d0b9 · run 2026-11-30
- **Launch condition:** SCHED_OTHER, nice 0, I/O class best-effort level 4 (helper normalizes before each spawn; apps inherit it)
- **CPU power:** CPU governor performance, EPP performance, turbo off, frequency locked at 3.4 GHz (16 threads) / 2.6 GHz (8 threads), idle states C1E, C6, C8, C10 disabled
- **Other windows on screen at start:** none (every other app window minimized or closed)
- **Measured core clock:** cores with a 3.4 GHz top clock read 3.2 GHz–3.4 GHz (median 3.4 GHz); cores with a 2.6 GHz top clock read 2.6 GHz–2.6 GHz (median 2.6 GHz) across 10752 `scaling_cur_freq` reads, every 0.25 s on every core during the timed launches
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
| native-gui | 1.93 MiB | 113.7 ms | 108.1 / 123.2 ms (n=31) | 151.38 MiB | 151.64 MiB | 27.20 MiB | gui_widget_window example, gtk-backend feature (GTK4 controls) |
| egui | 6.88 MiB | 166.9 ms | 121.6 / 171.5 ms (n=31) | 77.00 MiB | 77.00 MiB | 17.89 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 12.81 MiB | 251.8 ms | 247.7 / 259.9 ms (n=31) | 212.30 MiB | 212.30 MiB | 37.27 MiB | iced 0.14 minimal app (wgpu + tiny-skia features, plus the default x11/wayland window features) |
| Tauri | 6.43 MiB | 85.9 ms | 77.1 / 93.6 ms (n=31) | 196.13 MiB | 196.13 MiB | 35.98 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |
| Slint | 20.27 MiB | 124.0 ms | 118.8 / 129.4 ms (n=31) | 78.22 MiB | 78.22 MiB | 15.58 MiB | Slint 1.19 minimal app (default features: winit + FemtoVG renderer) |
| GPUI | 17.30 MiB | 235.3 ms | 234.3 / 239.0 ms (n=31) | 251.80 MiB | 251.80 MiB | 63.68 MiB | GPUI 0.2.2 (Zed, crates.io) minimal app (Blade / Vulkan renderer) |

- **Tauri page loaded:** median 923.0 ms (P10 912.0 / P90 930.0 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WebKitGTK reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (ELF):** native-gui x86_64, egui x86_64, iced x86_64, Tauri x86_64, Slint x86_64, GPUI x86_64, Electron x86_64.

<sub>Measured on: 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB RAM · NVIDIA GeForce RTX 3090 Ti (driver 615.71.09) · OS drive Samsung SSD 970 EVO Plus 500GB (NVMe SSD, 500 GB) · Linux Mint 22.3 (Zena) (Ubuntu 24.04 base), kernel 7.0.0-44-generic (x86_64) · XFCE on X11 (xfwm4, compositing on) · CPU governor performance, EPP performance, turbo off, frequency locked at 3.4 GHz (16 threads) / 2.6 GHz (8 threads), idle states C1E, C6, C8, C10 disabled · 2560x1440 @ 60 Hz, 100% scale · Rust 1.97.1 · built from commit 33d0d0b9 · run 2026-11-30</sub>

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
| Electron time-to-window (median of 31) | 181.7 ms | P10 174.6 / P90 188.3 ms; same window-title protocol as the rows above |
| Electron working set (main process) | 166.56 MiB | protocol parity with the cargo rows; peak 166.56 MiB |
| Electron working set (process tree) | 760.98 MiB | main process + 7 Chromium children - the real runtime floor |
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

## CPU lock

This run pins the CPU so that clock changes cannot move the numbers. The
original settings were saved first and restored after the run
(`intel_pstate` driver in active mode; no `platform_profile` on this host):

| Setting | During the run | Before and after (restored, checked core by core) |
|---|---|---|
| Governor (all 24 threads) | `performance` | `powersave` |
| EPP (all 24 threads) | `performance` | `balance_performance` |
| `scaling_min_freq` = `scaling_max_freq` | P-cores 3.4 GHz (16 threads), E-cores 2.6 GHz (8 threads) | min 800 MHz; max 5.2 GHz (12 threads), 5.5 GHz (4 threads), 4.0 GHz (8 E-core threads) |
| Turbo (`intel_pstate/no_turbo`) | off (`1`) | on (`0`) |
| `intel_pstate` min / max perf | 100% / 100% | 16% / 100% (`hwp_dynamic_boost` 0 throughout) |
| Idle states (`intel_idle`) | C1E, C6, C8 and C10 disabled on every thread; only POLL left | all enabled |

With turbo off, the locked maximum is the base clock: **3.4 GHz on the
P-cores and 2.6 GHz on the E-cores**. Verification: `cpupower -c 0
frequency-info` reported limits 800 MHz–3.40 GHz, policy "within 3.40 GHz
and 3.40 GHz", governor `performance`, boost "Active: no"; `cpupower -c 16`
reported the same with 2.60 GHz; `cpupower idle-info` listed C1E, C6, C8 and
C10 as DISABLED. Under load on all 24 threads, five `scaling_cur_freq`
samples read 3.399–3.400 GHz on every P-core thread and 2.600 GHz on every
E-core thread. During the timed launches the harness read
`scaling_cur_freq` on every core every 0.25 s (10,752 reads): P-cores
3.2–3.4 GHz (median 3.4 GHz), E-cores 2.6 GHz.

**Turbo-locked check.** Right after the profiling runs, the same suite ran
again with turbo on and each core pinned to its maximum turbo clock
(`scaling_min_freq` = `scaling_max_freq` = 5.2 GHz on 12 P-core threads,
5.5 GHz on 4, 4.0 GHz on the E-cores; idle states still disabled). These
numbers are for context only; the table above is the base-clock run.

| Framework | Base clock locked (this report) | Turbo locked | Earlier run (8:22 AM PT, `powersave`, turbo on, not locked) |
|---|---|---|---|
| native-gui | 113.7 ms (108.1 / 123.2) | 102.4 ms (89.3 / 103.8) | 91.0 ms (85.5 / 108.9) |
| GTK4 floor (`linux_floor`) | 109.1 ms (105.9 / 114.6) | 93.0 ms (90.9 / 96.1) | 93.7 ms (89.9 / 101.0) |
| Tauri (blank window) | 85.9 ms (77.1 / 93.6) | 68.1 ms (59.9 / 70.8) | 67.7 ms (51.3 / 92.4) |
| Tauri (page loaded) | 923.0 ms (912.0 / 930.0) | 857.7 ms (841.0 / 874.5) | 866.7 ms (778.2 / 897.6) |
| Slint | 124.0 ms (118.8 / 129.4) | 120.4 ms (108.2 / 161.3) | 117.8 ms (100.8 / 159.4) |
| egui | 166.9 ms (121.6 / 171.5) | 156.6 ms (152.0 / 158.1) | 156.5 ms (125.0 / 174.8) |
| Electron | 181.7 ms (174.6 / 188.3) | 132.4 ms (123.9 / 140.5) | 135.8 ms (113.1 / 151.3) |
| GPUI | 235.3 ms (234.3 / 239.0) | 197.1 ms (196.2 / 199.8) | 183.7 ms (179.2 / 197.9) |
| iced | 251.8 ms (247.7 / 259.9) | 217.8 ms (214.5 / 223.7) | 220.4 ms (214.3 / 232.9) |

Medians with P10 / P90, 31 launches after 3 warm-ups each. Locking at the
base clock costs native-gui 22.7 ms (+25%) against the earlier run, and the
floor 15.4 ms (+16%). At the base clock native-gui is 4.6 ms (4%) above the
floor, inside the floor's own P10–P90 spread.

**A first locked attempt was thrown away.** It ran at 8:40 AM PT while the
Grok Bot desktop window (an Electron app) was on screen and repainting.
Every cell came out roughly 1.8× slower (native-gui 166.8 ms, floor
176.1 ms), and the same slowdown showed with the CPU settings restored, so
it was not the lock. Twelve floor launches read 136–247 ms with that window
visible and 85–136 ms with it minimized. The run in this report had every
other window minimized, and `run_comparison_linux.py` now records which
windows are on screen when a run starts and warns if any are.

## GTK4 launch floor

A short C program (`scripts/benchmarks/linux_floor.c`) that opens one
titled `GtkApplicationWindow` and enters the GTK main loop was timed with
the same `linux_time_launch` helper and the same 31-after-3 protocol, on
this host right after the suite, with the same CPU lock (2026-11-30,
9:03 AM PT).

| Floor app | Time-to-window (median) | P10 / P90 | Working set | Private (anonymous) |
|---|---|---|---|---|
| `linux_floor` (GTK 4.14, plain C, no widgets) | 109.1 ms | 105.9 / 114.6 ms (n=31; min 101.9, max 121.3) | 126.5–144.1 MiB | 26.1–38.2 MiB |

The floor app's working set and private memory are two samples taken 3 s
after the window appeared, in the 8:24 AM PT run; the CPU lock does not
change what a process maps.

native-gui's 113.7 ms (P10 108.1 / P90 123.2 ms) and 151.38 MiB working set
sit on this floor: the startup breakdown below puts native-gui's own work at
about 4 ms. Most of the GTK4 working set is the GPU driver's GL libraries
that GTK's default `ngl` renderer maps (27.20 MiB of native-gui's
151.38 MiB is private). Every app that opens a GL or Vulkan surface maps
the same kind of driver libraries, which is why the working-set column is
much higher on this lane than on Windows.

## Startup breakdown

`scripts/benchmarks/linux_startup_profile.py` timed 15 launches of each
app after 3 warm-ups, round-robin, with the CPU locked as above, through an
`LD_PRELOAD` shim (`linux_startup_profile_shim.c`) that stamps
`CLOCK_MONOTONIC_RAW` at the shim's constructor, at `main()`, around the
GTK, GIO, fontconfig, X11, `dlopen` and EGL calls that cross a library
boundary, and at the first buffer swap. The timing helper stamps spawn and
detection on the same clock. With the shim loaded the launches took
112.1 ms (native-gui) and 110.5 ms (floor) against 114.1 / 109.4 ms
without it, so the shim does not distort the timeline. Medians, ms from
spawn; share is of the time to detection:

| Stage | native-gui | Share | GTK4 floor | Share | Where it comes from |
|---|---|---|---|---|---|
| Spawn → first library constructor (exec, map and relocate 67 shared objects) | 7.3 | 6.5% | 7.4 | 6.7% | Inherent: the GTK4 + EGL dependency set. `LD_DEBUG=statistics` counts 13,462 relocations (floor 12,931), 0.66 ms of relocation work at startup |
| `main()` → window show call | 63.8 | 57.0% | 59.6 | 53.9% | GTK/GDK init and app setup, split below |
| ↳ `gtk_init` (native-gui) | 46.9 | 41.8% | (inside `g_application_run`) | | GDK opens the X display (0.2 ms) and sets up EGL |
| ↳ ↳ glvnd loads the Mesa EGL vendor (`dlopen libEGL_mesa.so.0`) | 17.4 | 15.5% | 17.6 | 15.9% | Host configuration: glvnd probes Mesa before NVIDIA. Both apps pay it |
| ↳ ↳ `eglCreateContext` | 9.5 | 8.5% | 9.6 | 8.7% | Inherent to GTK's GL renderer on the NVIDIA driver |
| ↳ ↳ `FcInit` (fontconfig) | 6.7 | 6.0% | 6.7 | 6.0% | Inherent: GTK loads the font configuration at init |
| ↳ ↳ `eglInitialize` | 4.7 | 4.2% | 4.7 | 4.3% | Inherent (NVIDIA EGL) |
| ↳ ↳ `dlopen libnvidia-eglcore` | 4.6 | 4.1% | 4.6 | 4.2% | Inherent (NVIDIA EGL) |
| ↳ GIO setup (D-Bus, loads the GVfs module) | 13.1 (`g_application_register`) | 11.7% | 13.4 (first `gtk_application_window_new`) | 12.1% | GtkApplication / GIO; both apps pay about the same, at different call sites |
| ↳ native-gui's own work (window construction and the rest of `main()` before the show call) | about 4 | 3–4% | | | The only cost the floor does not have |
| Window show call (`gtk_window_present`: realize, map) | 40.2 | 35.9% | 42.9 | 38.8% | |
| ↳ first `eglMakeCurrent` on the window surface | 34.7 | 31.0% | 37.0 | 33.5% | Inherent to GTK's GL renderer on NVIDIA/X11 |
| Harness sees the mapped window | 112.1 total | | 110.5 total | | Detected 0.8 ms before the show call returns |
| First frame swapped (after detection, not timed) | +36.9 | | +28.0 | | See below |

`perf record` (10 kHz, 7 launches each) puts 71 ms of CPU time on each
app's main thread. Of native-gui's, the NVIDIA kernel module takes 37.5%
(26.7 ms per launch, in the driver's GPU-firmware RPC path during context
and surface setup), the rest of the kernel 21.4%, the dynamic loader 12.5%
(including the NVIDIA libraries loaded later with `dlopen`), libc 6.3%,
GTK 4.2%, GLib 4.1% and the NVIDIA EGL core 3.7%. The floor's split is
within a point or two of this. The native-gui executable itself does not
appear among the top entries. The other ~40 ms of wall time is the main
thread waiting on the driver and the X server.

**What can move.** Neither app was changed. Each switch was timed with the
same helper (`--env`), 21 launches after 3 warm-ups, round-robin, under
the same CPU lock:

| Switch | native-gui | GTK4 floor |
|---|---|---|
| none (default) | 116.1 ms | 107.2 ms |
| `GIO_USE_VFS=local` (skip the GVfs D-Bus module) | 109.7 ms | 107.7 ms |
| `__EGL_VENDOR_LIBRARY_FILENAMES` = NVIDIA vendor only (no Mesa probe) | 98.8 ms | 93.8 ms |
| both of the above | 97.3 ms | 93.5 ms |
| both + `GSK_RENDERER=cairo` (no GL context on the window) | 64.3 ms | 63.5 ms |

- **Inherent to GTK4 on NVIDIA/X11:** the GL renderer's EGL work, about
  54 ms per launch (`eglMakeCurrent` 34.7, `eglCreateContext` 9.5,
  `eglInitialize` 4.7, loading the NVIDIA EGL core 4.6), plus fontconfig
  (6.7 ms), GIO setup (13 ms) and exec and loading (7.3 ms). The
  floor pays all of it.
- **Host configuration, not native-gui:** the Mesa EGL vendor probe
  (17 ms). Limiting glvnd to the NVIDIA vendor removes it for every
  GTK4 app on the machine.
- **Fixable in native-gui:** the renderer choice. Selecting GTK's cairo
  renderer for the window would save about 33 ms more, with software
  rendering as the trade-off. `GIO_USE_VFS=local` saves about 6 ms for
  native-gui only, which points at its `g_application_register`. Both are
  library changes and were not made in this run.
- **Fixable in the example, not timed:** native-gui's first frame lands
  9 ms later after detection than the floor's (36.9 vs 28.0 ms). The
  `gui_widget_window` loop sleeps 16 ms between `dispatch_events` calls,
  which fits; this was not isolated.

There is no 14 ms Linux target in these numbers: 14.1 ms is the Windows
ARM64 figure, and the macOS window is 137.9 ms. On this host, exec,
loading and fontconfig alone take about 14 ms before GTK touches the GPU,
and the fastest configuration measured (all three switches) is 64.3 ms.
Full per-span data: [linux-startup-profile.json](linux-startup-profile.json).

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
- The 9:01 AM PT run reused the release binaries built for the 8:22 AM PT
  run (`--skip-build`). The commits between them changed only docs and
  benchmark scripts, so the binaries match commit 33d0d0b9.
- The data-grid harness (`run_grid_comparison.ps1`, `GridBench.cs`) reads the
  screen through GDI and drives the apps through Win32 input, so it is
  Windows-only; there is no Linux data-grid run.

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
