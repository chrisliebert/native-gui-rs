# Benchmark Comparators

Reproducible framework comparisons. Every framework renders the **same bare window** and is measured with
the **same protocol**, so the numbers isolate framework + runtime cost rather
than application work:

1. **Release exe size** — the single executable in `target/release`.
2. **Time-to-window** — 31 measured launches per framework (median, P10, P90
   and every raw sample) after 3 discarded warm-ups, launched round-robin. A
   Stopwatch starts right before .NET `Process.Start` and stops when the app's
   own visible, titled window is up (window discovered by process id). The poll
   runs in C# with a 1 ms timer period, so it avoids PowerShell's
   `Start-Process` overhead (about 85 ms) and the 15.6 ms ticks that
   `Start-Sleep` rounds to. For Tauri the same launch
   also records when WebView2 finished loading the page, because its first
   window is still a blank shell.
   Every app starts at the scheduling an app opened from Explorer gets
   (Normal priority class, memory priority 5, normal I/O priority):
   `LaunchPriority.cs` sets this on the harness before the first launch and
   checks it on a child, because apps inherit the harness's priority and a
   harness started from Task Scheduler runs lowered. The grid harness does the
   same. The condition is recorded as `host.launch_priority` and in the report.
3. **Post-show working set** — current and peak, sampled 3 s after the window
   appears (the same delay as `scripts/measure_memory.sh`).

## Layout

- `run_comparison.ps1` — builds every comparator plus the Native GUI
  `gui_widget_window` example (windows-backend) and rewrites
  `target/bench-results/comparison.md` and `comparison.json`.
- `generate_comparison_charts.py` — draws the comparison SVGs in
  `docs/images/` from the JSON in `scripts/benchmarks/chart-data/`.
- `apps/egui-min/` — eframe/egui minimal app (glow renderer).
- `apps/iced-min/` — iced minimal app (wgpu + tiny-skia features).
- `apps/tauri-min/` — tauri 2 minimal app with static assets embedded
  (`custom-protocol` feature; no tauri CLI and no npm build needed for the
  cargo-only row). Its package cell bundles an NSIS installer through the
  tauri CLI.
- `apps/electron-min/` — Electron minimal app (one bare window):
  `package.json` pins `electron` exactly; `npm install` downloads the runtime
  (`node_modules/` is gitignored), and the same protocol measures it.

Each app is a **standalone crate** (empty `[workspace]` table) deliberately
kept out of the Native GUI workspace, so `cargo test` and
`cargo check --examples` never build the comparator dependency trees.

## Run

```powershell
# Windows (PowerShell 5.1+): builds every comparator and rewrites the report
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1

# re-measure without rebuilding
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 31 -WarmupRuns 3
```

### A Second Machine (Windows on ARM64)

`-Label` adds a suffix to the three output files so a second host does not
overwrite the first. The ARM64 results were measured on a Snapdragon X Elite
laptop with:

```powershell
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -Label arm64
```

which writes `target/bench-results/comparison-arm64.md`, `comparison-arm64.json`
and `comparison-webview-arm64.json`. Every row records the PE machine type of
the exe it launched (`pe_machine`), and the host block records the OS
architecture, AC or battery power and the Windows power mode, so the report
shows that each binary ran natively. Run it from a native ARM64 PowerShell:
an x64 PowerShell on ARM64 is emulated, and so is the harness's window poll.
One way is a scheduled task, which starts `powershell.exe` natively.

### macOS

`run_comparison_macos.py` is the Cocoa / AppKit lane (also started by
`run_comparison.sh` on Darwin). It writes `target/bench-results/comparison-macos.md`,
`comparison-macos.json`, and `comparison-webview-macos.json`, using
`macos_time_launch.swift` to time process start to the first visible titled
window. The protocol matches the Windows lane: release builds, median of 31
launches after 3 warm-ups, round-robin, working set 3 s after the window
appears (kernel physical footprint). macOS cells are not comparable with
Windows or Linux cells.

```sh
python3 scripts/benchmarks/run_comparison_macos.py
python3 scripts/benchmarks/generate_comparison_charts.py --label macos --no-combined --out /tmp/macos-charts
```

The macOS sample-spread chart used on [BENCHMARKS.md](../../BENCHMARKS.md) is `docs/images/startup-samples-macos.svg`
so the Windows `startup-samples.svg` and combined README charts are not
overwritten. GPUI needs a working `xcrun metal` (Xcode Metal Toolchain). The
data-grid harness (`run_grid_comparison.ps1`) is Windows-only.

A minimal Swift `NSWindow` floor app (`macos_floor.swift`) times the Cocoa +
WindowServer launch cost with the same helper. On this host a bundled
`Floor.app` shows in 128.4 ms (median of 31 after 3 warm-ups), just under
native-gui's 137.9 ms. See the Cocoa launch floor section in
`target/bench-results/comparison-macos.md`.

`macos_startup_profile.py` splits that launch into stages (spawn, dynamic
linker, AppKit init, WindowServer connection, window creation, widget setup,
first paint, window detected) for native-gui and the floor app. It injects
`macos_startup_probe.m` with `DYLD_INSERT_LIBRARIES` and launches through
`macos_startup_driver.swift`, so every stamp is on the `mach_absolute_time`
clock and no library code changes. It also records main-thread CPU time and
time blocked in IPC per stage, and names the call stacks behind waits over
1 ms. Output goes to `target/startup-profile/`.

```sh
python3 scripts/benchmarks/macos_startup_profile.py --runs 31 --warmups 3
```

### Linux

`run_comparison_linux.py` is the GTK4 lane. It writes
`target/bench-results/comparison-linux.md`, `comparison-linux.json`, and
`comparison-webview-linux.json`, using `linux_time_launch.c` (compiled on
demand; needs `libx11-dev` and `libxres-dev`) to time process start until the
app's own titled top-level window is mapped. The helper waits on X events and
rechecks at least every 1 ms, and finds the window's owner through
`_NET_WM_PID` or the X-Resource extension. Every app runs on X11
(`GDK_BACKEND=x11`, `WINIT_UNIX_BACKEND=x11`). Before each spawn the helper
resets itself to `SCHED_OTHER`, nice 0, and I/O best-effort level 4, the
default for a desktop app, and every app inherits that; the condition is
recorded as `host.launch_priority`, and the script refuses to run from a
reniced shell. The protocol matches the other lanes: release builds, median
of 31 launches after 3 warm-ups, round-robin, working set (`VmRSS`) 3 s after
the window appears, plus private memory (`RssAnon`). The report also records
the CPU governor, EPP, turbo, frequency limits and idle states
(`host.cpu_power`), every core's `scaling_cur_freq` sampled every 0.25 s
during the timed launches (`host.cpu_freq_during_run`), and which other
windows were on screen when the run started (`host.visible_windows_at_start`;
the script warns if any are), plus any graphics-stack overrides in its
environment (`host.graphics_env`, for example the Mesa variables). It does not change CPU settings itself. Linux
cells are not comparable with Windows or macOS cells.

```sh
python3 scripts/benchmarks/run_comparison_linux.py
python3 scripts/benchmarks/generate_comparison_charts.py --label linux --no-combined --out /tmp/linux-charts
```

This runner has no `--label`. On a second Linux host (for example ARM64), write
to a separate directory so the default x64 files are not overwritten:

```sh
python3 scripts/benchmarks/run_comparison_linux.py --output-dir target/bench-results/linux-arm64
```

The Linux sample-spread chart used on BENCHMARKS.md is `docs/images/startup-samples-linux.svg`. Tauri
needs `libwebkit2gtk-4.1-dev`; GPUI needs the xkbcommon, X11-xcb, fontconfig,
and Vulkan headers. `linux_floor.c` is a one-window GTK4 floor app timed with
the same helper (see the GTK4 launch floor section in
`target/bench-results/comparison-linux.md`).

`linux_startup_profile.py` breaks a launch down for native-gui and the floor
app. It reruns both with an `LD_PRELOAD` shim (`linux_startup_profile_shim.c`)
that stamps `CLOCK_MONOTONIC_RAW` at the shim's constructor, `main()`, the
window show call, the first buffer swap, and around GTK, GIO, fontconfig,
X11, `dlopen` and EGL/GLX/Vulkan calls; the helper's `--env NAME=VALUE`
option and its `start_raw_ns` / `shown_raw_ns` fields put spawn and
detection on the same clock. Variants rerun both apps with GTK renderer,
accessibility, GVfs and EGL-vendor switches, and with the NVIDIA user-space
driver kept out of the process (Mesa llvmpipe/lavapipe via glvnd and Vulkan
loader variables); `--no-trace` times plain launches only. It writes
`linux-startup-profile.json` (checked-in copy:
`target/bench-results/linux-startup-profile.json`); nothing in the library is
changed. `--apps native-gui,floor,tauri` adds Tauri's blank window
(GTK3 + WebKitGTK; the shim also stamps GTK3 realize/map and the WebKit
context and view calls), and the `NATIVE_GUI_GTK_RENDERER=software`,
`NATIVE_GUI_GTK_KEEP_ENV=1` and software + GVfs/accessibility variants
measure the backend's startup options. `run_comparison_linux.py` also times
a `native-gui software` row (the same binary with
`NATIVE_GUI_GTK_RENDERER=software`).

`apps/native-gui-gtk-scroll` measures what each GTK renderer costs per frame
while scrolling: it scrolls a `DataGrid` (`SCENARIO=grid`, `ROWS`, default
20,000) or a page of 400 widget rows (`SCENARIO=widgets`) by 48 px every
frame for 600 frames and prints one JSON line with GTK's renderer, frame
intervals, paint-phase time and process CPU time per frame. Run it once per
renderer (`NATIVE_GUI_GTK_RENDERER=gpu` / `software`) under the same CPU lock:

```sh
cargo build --release --manifest-path scripts/benchmarks/apps/native-gui-gtk-scroll/Cargo.toml
NATIVE_GUI_GTK_RENDERER=software SCENARIO=grid scripts/benchmarks/apps/native-gui-gtk-scroll/target/release/native-gui-gtk-scroll
```

The older `run_comparison.sh` Linux
lane (five launches, four frameworks, `xdotool` polling) is kept for quick
checks; the Linux numbers in this report come from `run_comparison_linux.py`.

### Charts

`generate_comparison_charts.py` redraws the four comparison charts in
`docs/images/` (`release-executable-size.svg`,
`process-memory-breakdown.svg`, `startup-samples.svg`,
`competitive-benchmark-matrix.svg`) from the JSON, fine-print host line
included. It reads the ARM64 files by default; `--label ""` reads the
unlabelled x64 files instead.

Every run also writes the four x64 + ARM64 charts shown in the repo's
`BENCHMARKS.md`: `comparison-time-to-first-window.svg`,
`comparison-working-set.svg`, `comparison-binary-size.svg` and
`comparison-memory.svg`. They read `comparison.json`,
`comparison-webview.json`, `comparison-arm64.json` and
`comparison-webview-arm64.json`, and draw every measured row they find, so a
new comparator added by `run_comparison.ps1` shows up without editing the
script. Rows can carry optional `label`, `chart_color` and `chart_color_alt`
fields to override the display name and bar colors; rows whose `runtime`
names a webview or browser engine are drawn in amber with the blank-window
caveat. Pass `--no-combined` to skip them.

```sh
python3 scripts/benchmarks/generate_comparison_charts.py
```

On non-Windows hosts the script still regenerates the binary-size column and
marks window-based cells `not-run (window measurement is Windows-only)`.

## Webview Comparator Cells

The report's *Webview comparator cells* section is produced by the same script:

- **Electron** (`apps/electron-min/`): first run downloads the pinned npm
  runtime (needs Node.js + network); the cells cover the unpacked runtime size,
  the app payload, time-to-window, and the working set for the main process and
  for its Chromium process tree.
  `run_comparison.ps1` starts every timed or sampled app inside a Windows job
  object that kills on close, and ends it when the sample is done, so Electron's
  renderer, GPU and utility processes do not outlive the launched process or
  keep a redirected stdout pipe open.
- **Tauri package**: the script runs
  `npx --yes @tauri-apps/cli@2 build --bundles nsis` in `apps/tauri-min/` and
  sizes the produced NSIS installer (WebView2 is a system prerequisite, not
  bundled). `bundle.active` is enabled in that app's `tauri.conf.json`.
- Cells that cannot run are `not-run` with the reason; `-SkipBuild` sizes
  existing artifacts only. Raw cells land in `comparison-webview.json`.

## Reporting Rules

- Every cell is **measured or `not-run` with a reason** — never estimated.
- No cross-framework latency comparison: event/layout numbers are only
  meaningful inside each framework's own event model. The Native GUI side is
  [BENCHMARKS.md](../../BENCHMARKS.md).
- Tauri's exe excludes the WebView2 system runtime, and its window appears
  before the page finishes loading — both caveats are printed in the report.
- The report is regenerated by the script, including host specs (CPU, RAM,
  GPU, OS drive, Windows build, power plan, display, Rust version; no serial
  numbers or names), date, and caveats; re-run on a quiet machine before
  quoting numbers publicly. Each row of `comparison.json` carries the same
  `host` object.
- Electron runtime + app payload and the Tauri NSIS installer are measured in
  the report's webview cells section. Electron
  packaging beyond npm (electron-builder/forge installers, install-time memory)
  and the Tauri MSI (WiX) bundle stay unmeasured by design.

## Adding a Comparator

Add a standalone crate under `apps/` that opens a bare window titled
`Benchmark Comparator` (release profile with `strip = true`), then add a target
row in `run_comparison.ps1` (`build_dir`, `build_args`, `exe`, `title`,
`runtime`). CI does not run this suite yet: it needs a desktop session, so it
belongs to a desktop-runner lane; the script exits non-zero when a target
neither measured nor was legitimately skipped, so it is safe to wire in later.
