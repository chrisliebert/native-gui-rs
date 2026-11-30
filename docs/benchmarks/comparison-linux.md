# Framework Comparison (Linux GTK4 / X11)

Measured comparison evidence for `native-gui` against framework
comparators on Linux. Every number was produced by
`scripts/benchmarks/run_comparison_linux.py` on the host below; nothing here is
estimated. Cells that could not be exercised say `not-run` and why.
These cells are not comparable with the Windows or macOS lanes.

- **Date:** 2026-11-30 17:10 UTC
- **Host:** 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB RAM · NVIDIA GeForce RTX 3090 Ti (driver 615.71.09) · OS drive Samsung SSD 970 EVO Plus 500GB (NVMe SSD, 500 GB) · Linux Mint 22.3 (Zena) (Ubuntu 24.04 base), kernel 7.0.0-44-generic (x86_64) · XFCE on X11 (xfwm4, compositing on) · CPU governor performance, EPP performance, turbo on, locked at 5.5 / 5.2 / 4.0 GHz (4 / 12 / 8 threads), idle states C1E/C6/C8/C10 off · 2560x1440 @ 60 Hz, 100% scale · Rust 1.97.1 · built from commit 33d0d0b9 · run 2026-11-30
- **Launch condition:** SCHED_OTHER, nice 0, I/O class best-effort level 4 (helper normalizes before each spawn; apps inherit it)
- **CPU power:** CPU governor performance, EPP performance, turbo on, locked at 5.5 / 5.2 / 4.0 GHz (4 / 12 / 8 threads), idle states C1E/C6/C8/C10 off
- **Measured core clock:** cores with a 5.5 GHz top clock read 4.9 GHz–5.2 GHz (median 5.2 GHz); cores with a 5.2 GHz top clock read 4.9 GHz–5.2 GHz (median 5.2 GHz); cores with a 4.0 GHz top clock read 4.0 GHz–4.0 GHz (median 4.0 GHz) across 8616 `scaling_cur_freq` reads, every 0.25 s on every core during the timed launches
- **Other windows on screen at start:** none (everything else minimized or closed)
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
| native-gui | 1.93 MiB | 102.4 ms | 89.3 / 103.8 ms (n=31) | 151.46 MiB | 151.70 MiB | 27.21 MiB | gui_widget_window example, gtk-backend feature (GTK4 controls) |
| egui | 6.88 MiB | 156.6 ms | 152.0 / 158.1 ms (n=31) | 77.06 MiB | 77.06 MiB | 17.89 MiB | eframe/egui 0.32 minimal app (glow renderer) |
| iced | 12.81 MiB | 217.8 ms | 214.4 / 223.7 ms (n=31) | 212.40 MiB | 212.40 MiB | 37.27 MiB | iced 0.14 minimal app (wgpu + tiny-skia features, plus the default x11/wayland window features) |
| Tauri | 6.43 MiB | 68.1 ms | 59.9 / 70.8 ms (n=31) | 196.62 MiB | 196.62 MiB | 35.98 MiB | tauri 2 minimal app, static assets embedded (custom-protocol) |
| Slint | 20.27 MiB | 120.4 ms | 108.2 / 161.3 ms (n=31) | 77.85 MiB | 77.85 MiB | 15.58 MiB | Slint 1.19 minimal app (default features: winit + FemtoVG renderer) |
| GPUI | 17.30 MiB | 197.1 ms | 196.2 / 199.8 ms (n=31) | 251.84 MiB | 251.84 MiB | 63.71 MiB | GPUI 0.2.2 (Zed, crates.io) minimal app (Blade / Vulkan renderer) |

- **Tauri page loaded:** median 857.7 ms (P10 841.0 / P90 874.5 ms, n=31), timed in the same launches as the row above. The comparator renames its window when WebKitGTK reports the page finished loading, so this is the earliest point its content can be on screen.
- **Executable architecture (ELF):** native-gui x86_64, egui x86_64, iced x86_64, Tauri x86_64, Slint x86_64, GPUI x86_64, Electron x86_64.

<sub>Measured on: 12th Gen Intel(R) Core(TM) i9-12900KS (16 cores / 24 threads) · 32 GB RAM · NVIDIA GeForce RTX 3090 Ti (driver 615.71.09) · OS drive Samsung SSD 970 EVO Plus 500GB (NVMe SSD, 500 GB) · Linux Mint 22.3 (Zena) (Ubuntu 24.04 base), kernel 7.0.0-44-generic (x86_64) · XFCE on X11 (xfwm4, compositing on) · CPU governor performance, EPP performance, turbo on, locked at 5.5 / 5.2 / 4.0 GHz (4 / 12 / 8 threads), idle states C1E/C6/C8/C10 off · 2560x1440 @ 60 Hz, 100% scale · Rust 1.97.1 · built from commit 33d0d0b9 · run 2026-11-30</sub>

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
| Electron time-to-window (median of 31) | 132.4 ms | P10 123.9 / P90 140.5 ms; same window-title protocol as the rows above |
| Electron working set (main process) | 166.61 MiB | protocol parity with the cargo rows; peak 166.61 MiB |
| Electron working set (process tree) | 752.83 MiB | main process + 7 Chromium children - the real runtime floor |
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

The headline run above pins every core at its top turbo clock, so clock
ramps cannot move the numbers. The original settings were saved first and
restored after the run (`intel_pstate` driver in active mode; no
`platform_profile` on this host):

| Setting | Headline run (turbo locked) | Base-clock run (9:01 AM PT) | Stock (restored afterwards, checked core by core) |
|---|---|---|---|
| Governor (all 24 threads) | `performance` | `performance` | `powersave` |
| EPP (all 24 threads) | `performance` | `performance` | `balance_performance` |
| Turbo (`intel_pstate/no_turbo`) | on (`0`) | off (`1`) | on (`0`) |
| `scaling_min_freq` / `scaling_max_freq` | both at `cpuinfo_max_freq`: 5.5 GHz (4 threads), 5.2 GHz (12 threads), 4.0 GHz (8 E-core threads) | both at the base clock: 3.4 GHz (16 P-core threads), 2.6 GHz (8 E-core threads) | min 800 MHz; max 5.5 / 5.2 / 4.0 GHz |
| `intel_pstate` min / max perf | 100% / 100% | 100% / 100% | 16% / 100% (`hwp_dynamic_boost` 0 throughout) |
| Idle states (`intel_idle`) | C1E, C6, C8, C10 disabled; only POLL left | C1E, C6, C8, C10 disabled | all enabled |

**Verified clocks (headline run).** `cpupower -c 0 frequency-info`
reported policy "within 5.20 GHz and 5.20 GHz", governor `performance`,
boost "Active: yes"; `cpupower -c 16` reported 4.00 GHz the same way, and
every thread read `scaling_min_freq` = `scaling_max_freq` =
`cpuinfo_max_freq`. During the timed launches the harness read
`scaling_cur_freq` on every core every 0.25 s (8,616 reads): the 5.5 GHz
and 5.2 GHz threads both read 4.9–5.2 GHz (median 5.2 GHz), the E-cores
4.0 GHz. So the four 5.5 GHz threads did not hold 5.5 GHz with every core
pinned; the P-cores ran at 5.2 GHz. A load check of the same lock with C1E
left on (9:27 AM PT) read 5.1–5.2 GHz on every P-core thread and 4.0 GHz on
the E-cores with all 24 threads busy, then 3.8–3.9 / 3.1–3.2 GHz after
about 4 s as the package power limit kicked in; single launches do not run
long enough to hit that limit.

| Framework | Turbo locked (headline, 9:08 AM PT) | Base clock locked (9:01 AM PT) | Stock settings (8:22 AM PT: `powersave`, turbo on, not locked) |
|---|---|---|---|
| native-gui | 102.4 ms (89.3 / 103.8) | 113.7 ms (108.1 / 123.2) | 91.0 ms (85.5 / 108.9) |
| GTK4 floor (`linux_floor`) | 93.0 ms (90.9 / 96.1) | 109.1 ms (105.9 / 114.6) | 93.7 ms (89.9 / 101.0) |
| Tauri (blank window) | 68.1 ms (59.9 / 70.8) | 85.9 ms (77.1 / 93.6) | 67.7 ms (51.3 / 92.4) |
| Tauri (page loaded) | 857.7 ms (841.0 / 874.5) | 923.0 ms (912.0 / 930.0) | 866.7 ms (778.2 / 897.6) |
| Slint | 120.4 ms (108.2 / 161.3) | 124.0 ms (118.8 / 129.4) | 117.8 ms (100.8 / 159.4) |
| Electron | 132.4 ms (123.9 / 140.5) | 181.7 ms (174.6 / 188.3) | 135.8 ms (113.1 / 151.3) |
| egui | 156.6 ms (152.0 / 158.1) | 166.9 ms (121.6 / 171.5) | 156.5 ms (125.0 / 174.8) |
| GPUI | 197.1 ms (196.2 / 199.8) | 235.3 ms (234.3 / 239.0) | 183.7 ms (179.2 / 197.9) |
| iced | 217.8 ms (214.5 / 223.7) | 251.8 ms (247.7 / 259.9) | 220.4 ms (214.3 / 232.9) |

Medians with P10 / P90, 31 launches after 3 warm-ups each, every other
window minimized. The turbo lock takes native-gui from 113.7 ms at the base
clock to 102.4 ms; it is 9.4 ms (10%) above the floor. Its samples split
into two groups, 85.6–93.6 ms (7 launches) and 101.0–106.0 ms (24
launches). The stock-settings run was slightly faster than the turbo lock
for native-gui (91.0 ms), with a wider spread.

**Runs that were thrown away.**

- 8:40 AM PT, base clock: the Grok Bot desktop window (an Electron app) was
  on screen and repainting. Every cell came out roughly 1.8× slower
  (native-gui 166.8 ms, floor 176.1 ms), and the same slowdown showed with
  the CPU settings restored. Twelve floor launches read 136–247 ms with that
  window visible and 85–136 ms with it minimized. `run_comparison_linux.py`
  now records which windows are on screen when a run starts and warns if
  any are.
- 9:27 AM PT, turbo locked with C1E left on: from about 9:27 every launch
  that used the NVIDIA GL or Vulkan driver stalled in 100 ms steps (floor
  launches at about 75, 180 and 280 ms; `eglMakeCurrent` up to 171 ms in the
  shim trace). The stalls were the same with the stock CPU settings, the
  base-clock lock and both turbo locks; with NVIDIA's PowerMizer at
  maximum performance; with compositing toggled; and after waking the
  display, which X reported as DPMS off at the time (an hour after the last
  input). Launches that did not touch the NVIDIA user-space driver (GTK's
  cairo renderer, Mesa) stayed steady. That run (native-gui 244.9 ms, floor
  174.2 ms, iced 1,093.7 ms) is not published. The 9:08 run above was taken
  before the stalls began.

## GTK4 launch floor

A short C program (`scripts/benchmarks/linux_floor.c`) that opens one
titled `GtkApplicationWindow` and enters the GTK main loop was timed with
the same `linux_time_launch` helper and the same 31-after-3 protocol, on
this host right after the headline suite, with the same turbo lock
(2026-11-30, 9:10 AM PT).

| Floor app | Time-to-window (median) | P10 / P90 | Working set | Private (anonymous) |
|---|---|---|---|---|
| `linux_floor` (GTK 4.14, plain C, no widgets) | 93.0 ms | 90.9 / 96.1 ms (n=31; min 85.2, max 101.9) | 126.5–144.1 MiB | 26.1–38.2 MiB |

The floor app's working set and private memory are two samples taken 3 s
after the window appeared, in the 8:24 AM PT run; the CPU lock does not
change what a process maps.

native-gui's 102.4 ms (P10 89.3 / P90 103.8 ms) and 151.46 MiB working set
sit close to this floor: the startup breakdown below puts native-gui's own
work at about 4 ms. Most of the GTK4 working set is the GPU driver's GL
libraries that GTK's default `ngl` renderer maps (27.21 MiB of native-gui's
151.46 MiB is private). Every app that opens a GL or Vulkan surface maps
the same kind of driver libraries, which is why the working-set column is
much higher on this lane than on Windows.

## NVIDIA driver off (Mesa)

These runs keep the NVIDIA user-space GL, EGL and Vulkan drivers out of the
app process without uninstalling anything or rebooting: glvnd loads Mesa
(`__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json`,
`__GLX_VENDOR_LIBRARY_NAME=mesa`) and the Vulkan loader sees only lavapipe
(`VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json`). The NVIDIA kernel
module, the X server and the compositor still run on the NVIDIA card. Mesa
25.2.8 has no hardware driver for this GPU under the NVIDIA kernel module,
so its GL falls back to llvmpipe and its Vulkan to lavapipe: all rendering
runs on the CPU. `eglinfo` and GTK's Vulkan debug output both reported
`llvmpipe (LLVM 20.1.2, 256 bits)` as the device. These runs were made from 9:39–9:43
AM PT with turbo locked and C1E left on (C6, C8 and C10 disabled), during
the NVIDIA stalls described above. None of them load the NVIDIA user-space
driver, and all stayed steady.

GTK variants, `scripts/benchmarks/linux_startup_profile.py --no-trace`,
31 launches after 3 warm-ups, native-gui and the floor round-robin:

| Variant (GSK renderer, GL/Vulkan driver) | native-gui | GTK4 floor | Trade-off |
|---|---|---|---|
| Default: `ngl` on NVIDIA (headline run, 9:08 AM PT) | 102.4 ms (89.3 / 103.8) | 93.0 ms (90.9 / 96.1) | GPU rendering; pays NVIDIA's EGL setup and first `eglMakeCurrent` |
| `ngl` on Mesa llvmpipe | 129.5 ms (123.9 / 135.6) | 126.6 ms (122.0 / 132.2) | CPU GL; Mesa first tries a hardware screen for the NVIDIA card, fails, then falls back |
| `ngl` on Mesa llvmpipe, `LIBGL_ALWAYS_SOFTWARE=1` | 102.3 ms (98.8 / 109.8) | 102.2 ms (97.7 / 107.0) | Same CPU GL without the failed hardware probe (about 27 ms less) |
| `gl` (older GL renderer) on Mesa llvmpipe | 128.6 ms (124.4 / 137.0) | 128.2 ms (123.2 / 132.8) | Same as `ngl` on llvmpipe; no gain |
| `vulkan` on Mesa lavapipe | 83.8 ms (79.2 / 92.0) | 83.1 ms (76.2 / 87.5) | CPU Vulkan; no GL setup at all |
| `cairo` with Mesa | 76.6 ms (75.1 / 92.1) | 76.3 ms (73.5 / 88.3) | **Fastest.** No GPU rendering: GTK draws in software with cairo. Fine for static forms, costly for large, animated or GL-heavy windows |
| `cairo` with NVIDIA (`GSK_RENDERER=cairo` only) | 76.7 ms (68.0 / 81.4) | 73.5 ms (65.5 / 81.0) | Same software drawing; GDK still sets up NVIDIA EGL at init |

The fastest variant is the cairo renderer, with or without NVIDIA:
76.6 ms for native-gui, 25.8 ms (25%) under the headline default. Lavapipe
Vulkan comes next at 83.8 ms. Every Mesa variant moves all drawing onto the
CPU. Mesa GL through zink on NVIDIA's Vulkan driver was also tried, but it
uses the NVIDIA user-space driver and stalled like the default path, so it
is not reported.

Full suite with the NVIDIA user-space driver off (`run_comparison_linux.py`
with the three variables above; every app on llvmpipe or lavapipe;
`host.graphics_env` records them), 31 launches after 3 warm-ups,
round-robin, same lock:

| Framework | NVIDIA off (Mesa, 9:41 AM PT) | Headline (NVIDIA, 9:08 AM PT) |
|---|---|---|
| GPUI (lavapipe) | 63.8 ms (61.0 / 65.8) | 197.1 ms (196.2 / 199.8) |
| Tauri (blank window) | 79.6 ms (72.8 / 84.4) | 68.1 ms (59.9 / 70.8) |
| iced (lavapipe) | 84.9 ms (79.9 / 92.1) | 217.8 ms (214.5 / 223.7) |
| Electron | 119.6 ms (109.5 / 138.3) | 132.4 ms (123.9 / 140.5) |
| Slint | 123.6 ms (113.4 / 153.6) | 120.4 ms (108.2 / 161.3) |
| GTK4 floor (llvmpipe, sequential like the headline floor) | 130.9 ms (122.7 / 135.8) | 93.0 ms (90.9 / 96.1) |
| native-gui (llvmpipe) | 134.4 ms (130.5 / 143.9) | 102.4 ms (89.3 / 103.8) |
| egui (llvmpipe) | 155.0 ms (149.1 / 166.9) | 156.6 ms (152.0 / 158.1) |
| Tauri (page loaded) | 690.0 ms (677.7 / 701.3) | 857.7 ms (841.0 / 874.5) |

The Vulkan apps gain the most: iced and GPUI skip NVIDIA's Vulkan device
setup (and run every frame on the CPU afterwards). GTK4 on llvmpipe loses
32–38 ms, mostly to the failed hardware probe and software GL setup. These cells
use software rendering and are not the headline comparison. Data:
[comparison-linux-mesa.json](comparison-linux-mesa.json).

## Beating Tauri's time to window

Tauri's blank window was the one Linux row ahead of native-gui. Tauri's GTK3 window maps before anything touches the GPU driver. GTK4, by contrast, sets up EGL while it opens the display and again when the first window is realized. The GTK backend now has an opt-in **software renderer**: GTK's cairo renderer, with GDK's OpenGL and Vulkan support switched off for the process. With it, the native-gui window shows in **21.2 ms**, against **50.3 ms** for Tauri's blank window in the same round-robin.

| Run 2026-11-30, 10:52–10:54 AM PT (31 launches after 3 warm-ups, round-robin) | Median | P10 / P90 | Working set (main) |
|---|---|---|---|
| **native-gui, `NATIVE_GUI_GTK_RENDERER=software`** | **21.24 ms** | 19.41 / 26.92 | 34.27 MiB (6.66 MiB private) |
| Tauri 2 blank window | 50.28 ms | 48.33 / 56.67 | 196.47 MiB |

The CPU was locked with turbo on: governor and EPP `performance`, min = max = 5.5 / 5.2 / 4.0 GHz, `min_perf_pct` 100, C6/C8/C10 off, POLL and C1E on. The harness read 5.5 / 5.2 / 4.0 GHz medians during the launches, and the settings were restored at 11:05 AM PT. Both rows use the same binaries, helper and detection as the headline; the software row is the same `gui_widget_window` binary started with one environment variable. Data is in [comparison-linux-startup-options.json](comparison-linux-startup-options.json).

**Not a full-suite result.** Since about 9:27 AM PT, every NVIDIA OpenGL/Vulkan context setup on this host has stalled in ~100 ms steps. The stall began when the monitor went into DPMS sleep, and waking the monitor, compositor, PowerMizer and display-mode changes did not clear it; it needs a reboot. In this run, native-gui with the default GPU renderer, egui, iced, Slint, GPUI and Tauri's page-loaded time were inflated by the stall, so they are not reported here. The two rows above never touch the GPU driver before their window maps. The headline table above (9:08 AM PT) predates both the stall and this change. It still needs a rerun with the new build after a reboot.

### Why Tauri's window is early

Traced with the startup-profile shim, same lock, 21 launches per app (medians; the shim adds 3–4 ms):

| Stage | Tauri 2 (GTK3 + WebKitGTK) | native-gui, default GPU renderer | native-gui, software renderer |
|---|---|---|---|
| exec + dynamic loader | 17.2 ms (WebKitGTK and its dependencies) | 7.0 ms | 7.0 ms |
| GTK init (display open) | 4.7 ms, no GL | 23.7 ms: NVIDIA EGL load 4.1, `eglInitialize` 4.0, `eglCreateContext` 7.5 | 4.1 ms, no GL |
| application registration | 0.2 ms | 7.6 ms (GTK4 loads the theme CSS here) | 9.4 ms (theme CSS) |
| `main()` to the show call, total | 20.1 ms | 33.8 ms | 15.6 ms |
| show call (realize, then map) | 1.0 ms (map request queued) | 138.4 ms with the stall, nearly all of it the first `eglMakeCurrent`; 40.2 ms (34.7 in `eglMakeCurrent`) in the 9:03 AM PT profile at locked base clocks, before the stall | 3.4 ms |
| show call returned until the harness sees the window | 16.6 ms: wry builds the WebKit view before the queued map reaches the X server | 0 | 0 |
| total (traced) | 53.8 ms | 180.1 ms (stalled) | 26.0 ms |

Tauri skips every EGL stage before its window maps: the shim records no EGL or GLX call in Tauri's process before the harness sees the window. WebKitGTK sets up GL later, in its own processes and after the window is already up. Both also pay fontconfig (`FcInit`, ~5 ms), but Pango runs it on its own thread, overlapped with GTK init, so it is off the critical path. GTK4 pays its theme CSS (~9 ms) during application registration; GTK3 pays it while building the window.

### Each candidate on its own

| Candidate | Measured (same lock) | Shipped |
|---|---|---|
| Load only NVIDIA's EGL vendor library (glvnd otherwise also loads and probes Mesa's) | GTK init 34.2 → 23.7 ms (−10.5 ms; same profile, with the new defaults turned off by `NATIVE_GUI_GTK_KEEP_ENV=1`, and the stall falls after GTK init); resident set of `gui_widget_window` 3 s after launch 151.2 → 100.0 MiB, with Mesa's EGL libraries no longer mapped (checked directly, 11:35 AM PT) | **Default** on X11 when every GPU is NVIDIA's and the X server runs NVIDIA's driver (`NV-GLX`) |
| `GSK_RENDERER=cairo` alone (GL is still set up during display open) | native-gui 52.4 ms, floor 52.7 ms (plain medians; Mesa's EGL is still loaded during GTK init) | No: the software renderer covers it |
| Software renderer: cairo, with GDK OpenGL and Vulkan off | 22.2 ms (profile), 21.2 ms (suite) | **Opt-in** |
| Software + `GIO_USE_VFS=local` | 21.4 ms (−0.8 ms, within noise) | No: it would hide gvfs locations (network shares, trash) from file dialogs |
| Software + `GTK_A11Y=none` | 20.9 ms (−1.3 ms): GTK connects to the accessibility bus after the map | No: screen readers keep working |
| native-gui's own startup work | With the cairo renderer, native-gui 52.37 ms vs the C floor 52.69 ms | Nothing measurable left to defer |
| Map the window before renderer setup | GTK4 creates the renderer inside realize, before the map, with no public hook | Not possible from the backend; the software renderer avoids the cost instead |

### What the software renderer costs

Scrolling a 1600×1000 window by 48 px every frame for 600 frames, three runs each under the same lock (`scripts/benchmarks/apps/native-gui-gtk-scroll`, medians):

| Scenario | GPU renderer (`GskNglRenderer`): paint / CPU per frame | Software (`GskCairoRenderer`): paint / CPU per frame | Frame rate (both) |
|---|---|---|---|
| `DataGrid`, 20,000 rows × 8 columns | 3.40 / 3.50 ms | **1.80 / 1.87 ms** | 60 fps, no frame over 20 ms |
| 400 rows of label, button, check box and text input | **0.32 / 0.31 ms** | 3.60 / 3.73 ms | 60 fps, no frame over 20 ms |

The data grid paints with cairo either way, so the software renderer saves the GPU upload and costs half as much. Ordinary GTK widgets cost about 12× more CPU per frame without the GPU, but they still hold 60 fps at this size. Larger windows, 4K screens, heavy CSS effects (shadows, blur) and video would push it further. The GPU renderer also offloads drawing that the cairo renderer does on the main thread. Screenshots of `gui_controls_lab`, `gui_widget_data_grid`, `gui_widget_button` and `gui_widget_window` are pixel-identical between the two renderers apart from a caret. A `DataGrid` with 100,000 rows did not finish its first frames on either renderer; that is a separate grid issue and is not caused by the renderer.

**Default.** The GPU renderer stays the default and the software renderer is opt-in, because the trade-off is a product decision: about 2.5× faster first window versus CPU drawing for every frame. Select it with `native_gui::backend::linux_gtk::set_renderer(GtkRenderer::Software)` before the backend is created, or with `NATIVE_GUI_GTK_RENDERER=software` (`=gpu` forces the default). A user-set `GSK_RENDERER` wins over both, and `NATIVE_GUI_GTK_KEEP_ENV=1` turns every startup tweak off. The switches are applied only while GTK initializes and the environment is restored afterwards, so processes the app starts do not inherit them.

## Startup breakdown

Measured at the base-clock lock (9:03–9:07 AM PT), before the turbo
headline run; the stage shares are what matter here.

`scripts/benchmarks/linux_startup_profile.py` timed 15 launches of each
app after 3 warm-ups, round-robin, with the CPU locked at the base clock, through an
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
the same base-clock lock:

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
- The 9:01, 9:08 and 9:39–9:43 AM PT runs reused the release binaries
  built for the 8:22 AM PT run (`--skip-build`). The commits between them changed only docs and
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
