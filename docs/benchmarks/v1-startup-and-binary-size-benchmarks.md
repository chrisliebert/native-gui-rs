# v1.0 Startup Latency and Binary Size Benchmark Audit

> Document Version: 1.0.0  
> Evaluation Target: `Native GUI` (`native-gui`) v1.0 Architecture & Distribution Profile  
> Canonical Benchmark Evidence: [Framework Comparison](comparison.md)  
> Raw Benchmark Datasets: [comparison.json](comparison.json) & [comparison-webview.json](comparison-webview.json)  
> Core Engine Benchmarks: [Benchmark Results](benchmark-results.md)  
> Performance Audit Reference: [v1.0 Performance Benchmarks](v1-performance-benchmarks.md)  
> Target Budgets: [PRD §8.3 Scalability & Performance](../prds/prd-core.md#83-scalability--performance)

Windows 11 ARM64 figures below are from the 2026-12-05 run on the Snapdragon X Elite
X1E78100 host (Windows 11 Home 26H2, build 26300.10075, AC power, Balanced power
plan, Rust 1.94.1, commit `fff695e7`): 31 launches per framework after 3 warm-ups,
round-robin. Raw data is in the
[2026-12-05 bundle](public/bundles/biz-003-bare-window-2026-12-05/comparison.md).
`native-gui` launch times on this host are bimodal (10 of 31 launches between 11.3
and 14.5 ms, 21 between 20.9 and 26.8 ms), so the median is shown with the P10–P90
range.

---

## 1. Executive Summary & Audit Scorecard

This page answers two questions for the v1.0 release: how fast does a `native-gui` window appear, and how big is the program on disk? It compares the answers with Tauri, Electron, egui, GPUI, iced and Slint on the same Windows 11 ARM64 laptop.

The measured numbers come from the scripts listed in section 7.2 and the raw data linked above. The timeline sketches in section 3.2 explain where launch time goes; they are not measurements.

### Audit Verdict

1. **Binary size**:
   - **Win32 (`windows-backend`)**: the single-window release executable is **1.16 MiB** (1,221,120 bytes), inside the PRD's `< 2.0 MB` ceiling with **42% headroom**.
   - **Win32 stripped (`release-small` profile, `strip = true`)**: **0.73 MiB** (769,024 bytes), **63% headroom**. The `release-fast` profile gives **0.89 MiB** (928,256 bytes). Measured 2026-12-05 at commit `6686a7cb` ([raw output](runs/2026-12-05-win11-arm64-release-small/README.md)).
   - Linux and macOS sizes are not part of this run. For those, `tools/size-probe` checks committed size budgets for a stripped hello-button program (see its README).

2. **Startup Latency**:
   - **Time to window**: median **24.3 ms** (P10–P90 **11.8–26.6 ms**, n=31) after the warm-up launches have primed the OS file cache.
   - The GPU-rendered comparators in the same run (egui, GPUI, Slint, iced) ranged from **127.0 ms to 297.8 ms**.

3. **Cross-Framework Distribution Scorecard**:
   - **Binary Size vs. Comparators**: `native-gui` (1.16 MiB) is **3.2× smaller** than `egui` (3.67 MiB), **7.8× smaller** than `iced` (9.01 MiB), **5.8× smaller** than `Tauri` (6.68 MiB), and **186× smaller** than `Electron`'s launcher executable alone (216.08 MiB).
   - **Memory Working Set vs. Comparators**: `native-gui` (18.95 MiB working set, 2.62 MiB private bytes) uses **3.5× less memory** than `egui` (66.09 MiB), **6.3× less memory** than `iced` (118.88 MiB), and **15.3× less memory** than `Electron`'s full process tree (289.98 MiB).

### v1.0 Startup & Sizing Scorecard

| Evaluation Vector | Target / PRD Budget | Measured Result | Headroom / Advantage | Verdict |
|---|---|---|---|:---:|
| **Release Exe (Win32)** | `< 2.0 MB` (PRD §8.3) | **1.16 MiB** (1,221,120 bytes) | **1.7× under budget** (42% headroom) | **PASS** |
| **Stripped Exe (Win32, `release-small`)** | `< 2.0 MB` (PRD §8.3) | **0.73 MiB** (769,024 bytes) | **2.7× under budget** (63% headroom) | **PASS** |
| **Static Library (`.rlib`)** | Lean archive | **0.08 MiB** (86,080 bytes) | Facade over `native-gui-core` and the backend crates | **PASS** |
| **Time to Window** | Responsive launch | **24.3 ms** (P10–P90 11.8–26.6 ms, n=31) | Under the 100 ms instantaneous band | **PASS** |
| **Startup vs. GPU Renderers** | Faster than custom canvas | **24.3 ms** vs 127–298 ms | **5× – 12×** the median of egui, GPUI, iced and Slint | **PASS** |
| **Memory Floor** | Minimal resident floor | **18.95 MiB** (2.62 MiB private) | 15.3× lighter than the Electron tree | **PASS** |

---

## 2. Methodology & Instrumentation Infrastructure

### Reading the recorded measurements visually

The two charts below are drawn by `scripts/benchmarks/generate_comparison_charts.py`
from [comparison-arm64.json](comparison-arm64.json), the **2026-11-30 Windows 11 ARM64
run** (31 timed launches per framework after 3 warm-ups, round-robin). Read them with the
[ARM64 comparison's scope and exclusions](comparison-arm64.md#results).
The executable chart excludes runtime prerequisites; the launch chart stops at the
first visible window, which for Tauri is still a blank shell.

![Release executables on Windows 11 ARM64, 2026-11-30: native-gui 1.03 MiB, egui 3.67 MiB, Tauri 6.66 MiB, GPUI 8.60 MiB, iced 8.91 MiB, and Slint 10.17 MiB.](../visualizations/release-executable-size.svg)
*Figure 1: Single-executable size, zero-based linear MiB scale. These are not installer sizes or total deployment footprints; Tauri's WebView2 prerequisite is excluded.*

![All 31 timed launches per framework on Windows 11 ARM64, 2026-11-30, with medians: native-gui 14.1 ms, Tauri window 22.6 ms, Tauri page loaded 253.5 ms, egui 115.0 ms, GPUI 136.6 ms, Slint 286.6 ms, iced 348.1 ms, and Electron 93.7 ms.](../visualizations/startup-samples.svg)
*Figure 2: Every timed launch per row on a log scale, with the median tick and the P10 to P90 band. The vertical jitter only separates dots.*

<sub>Measured on: Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · OS drive Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe, 1,024 GB) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance mode, on AC power · 2944×1840 at 100% scale · Rust 1.97.1 · built from commit f90391d4 · run 2026-11-30. Every benchmarked exe is native ARM64 (PE header), launched from native ARM64 PowerShell at Normal priority, as from Explorer.</sub>

### 2.1 Benchmark Protocol & Uniformity Guarantees
A comparison is only fair if every app does the same job and the clock stops at the same moment. So every app here follows the same rules:

1. **Standardized UI Surface (Bare Window Baseline)**:
   Every comparator application renders a bare, top-level window with a standard window title (`Window widget example` or `Benchmark Comparator`) without custom application-level child widgets. This isolates the fixed costs of OS subsystem attachment, runtime bootstrapping, dynamic linker resolution, and initial event loop registration from application layout work.

2. **Automated Window Discovery Protocol (`Measure-TimeToWindow`)**:
   Timing is executed via `scripts/benchmarks/run_comparison.ps1` utilizing native Win32 platform APIs (`NgrsBenchWin32`):
   - A high-resolution monotonic timer (`System.Diagnostics.Stopwatch`) starts immediately before `Process.Start` launches the app.
   - The harness queries the OS window manager via `EnumWindows`, interrogating thread process IDs via `GetWindowThreadProcessId` and checking window visibility via `IsWindowVisible`.
   - The measurement concludes the exact millisecond `GetWindowTextW` returns the expected non-empty window title owned by the target process ID.
   - The harness then kills the process and moves on to the next launch.

3. **Launch Series**:
   - Three discarded warm-up launches per framework, then 31 measured launches, run round-robin across frameworks.
   - The binaries are warm in the OS file cache after the warm-ups, so the times are launch cost, not disk cost.
   - The reported metric is the median of the 31 measured launches, shown with the P10–P90 range of those samples.

4. **Post-Show Working Set Sampling Protocol (`Measure-WorkingSet`)**:
   Working set memory is measured exactly 3.0 seconds following visible window confirmation (matching `scripts/measure_memory.sh`). This delay guarantees that initial message queue draining, GDI/ComCtl32 brush caching, and initial heap allocations have stabilized into steady-state idle memory. For multi-process architectures (Electron), child processes are enumerated via `Win32_Process` parent-child queries to capture the full process tree resident memory.

### 2.2 Test Environment & Reference Hardware

| System Dimension | Reference Environment Specification |
|---|---|
| **CPU Architecture** | ARMv8 (64-bit) Family 8 Model 1 Revision 201 (Qualcomm Snapdragon X Elite) |
| **Logical Processors** | 12 Cores @ nominal frequency scaling |
| **Physical Memory (RAM)** | 32.0 GB LPDDR5x |
| **Host Operating System** | Windows 11 Home ARM64 26H2 (build 26300.10075) |
| **Rust Compiler Toolchain** | `rustc 1.94.1` (stable), `cargo` release profile |
| **Optimization Flags** | `native-gui` uses Cargo's default `release` profile (`opt-level = 3`, no LTO) |
| **Operating Context** | AC power, Balanced power plan, Best performance power mode. Background processes were not logged, so the host is not recorded as quiesced. |

---

## 3. Startup Latency

### 3.1 Empirical Sample Series Across Frameworks
Data captured via `scripts/benchmarks/run_comparison.ps1` on identical hardware: 31 measured launches after 3 warm-ups, round-robin.

| Framework | Median | P10 | P90 | n |
|---|---:|---:|---:|---:|
| **`native-gui` (Win32)** | **24.3 ms** | **11.8 ms** | **26.6 ms** | 31 |
| **`Tauri 2` (WebView2, window)** | 29.8 ms | 28.9 ms | 31.1 ms | 31 |
| **`Tauri 2` (page loaded)** | 263.1 ms | 260.2 ms | 265.3 ms | 31 |
| **`Electron 44` (Chromium, window)** | 96.2 ms | 93.4 ms | 109.1 ms | 31 |
| **`egui 0.32` (Glow/OpenGL)** | 127.0 ms | 112.0 ms | 130.4 ms | 31 |
| **`GPUI 0.2.2` (DirectX 11)** | 145.8 ms | 143.5 ms | 147.9 ms | 31 |
| **`iced 0.14` (wgpu/Skia)** | 265.2 ms | 262.1 ms | 282.2 ms | 31 |
| **`Slint 1.19` (winit + FemtoVG)** | 297.8 ms | 285.2 ms | 300.3 ms | 31 |

```
                     Time-to-Window (median, ms)
  native-gui | == 24.3 ms
       Tauri | == 29.8 ms
    Electron | ======== 96.2 ms  [*Shell window only; page unready]
        egui | ========== 127.0 ms
        GPUI | ============ 145.8 ms
        iced | ===================== 265.2 ms
       Slint | ======================== 297.8 ms
             +--------------------------------------------------
             0         50        100       200       300 ms
```

### 3.2 Phase-by-Phase Startup Lifecycle Decomposition

The window is visible at a median of **24.3 ms** (P10–P90 11.8–26.6 ms) in this run. The steps below describe what happens during a launch. Only the total is measured; the individual steps are not timed.

```
[native-gui Timeline]
0 ms                                                         24.3 ms median
|-------------------------------------------------------------------->
OS Loader & Linker, Rust CRT, CreateWindowExW, first visible window

[GPU-rendered toolkits (egui / iced), steps only, not to scale]
OS loader -> Rust runtime -> GPU adapter and device -> swapchain and shaders -> font atlas -> first frame
```

1. **Loading the program**:
   - The `native-gui` executable is 1.16 MiB, so Windows has little to map into memory.
   - In contrast, Electron (216 MiB exe, 366 MiB runtime) and iced (9.01 MiB exe) require more page mapping, symbol relocation, and dependency loading.

2. **Starting the runtime**:
   - `native-gui` only needs the standard Rust runtime (allocator, thread-local storage).
   - Webview frameworks (Tauri / Electron) must spawn IPC broker threads, initialize COM apartments (`RoInitialize`), and negotiate inter-process communication channels.

3. **Creating the window**:
   - For `native-gui`, this is a direct system call: `CreateWindowExW` on Windows, `gtk_window_new` on Linux, or `[NSWindow alloc]` on macOS.
   - GPU-rendered toolkits (`egui`, `iced`) have more setup to do first:
     - Enumerating GPU adapters and selecting physical devices.
     - Creating DXGI swap chains, Vulkan swapchains, or OpenGL contexts.
     - Compiling vertex and fragment shaders into hardware machine code.
     - Allocating texture memory and rasterizing glyph atlases for system fonts.

4. **Layout and first paint**:
   - `native-gui` lays out the widget tree, sets the native window bounds and calls `ShowWindow`.
   - Windows then delivers the usual messages (`WM_CREATE`, `WM_SHOWWINDOW`, `WM_PAINT`) and the window appears.

### 3.3 The Webview "Window Ready" Illusion

Electron's time-to-window is **96.2 ms** (P10–P90 93.4–109.1 ms) and Tauri's is **29.8 ms** (P10–P90 28.9–31.1 ms). Both figures count the shell window, not page-ready content:
- Both Electron and Tauri display their native outer container window (HWND) before the embedded Chromium or WebView2 browser engine has completed HTML parsing, CSS stylesheet application, JavaScript compilation, and DOM painting.
- In the same launches, the Tauri page finished loading at a median of **263.1 ms** (P10–P90 260.2–265.3 ms).
- When `native-gui` displays its window at a median of **24.3 ms**, its controls are already laid out and painted, accessible to assistive technologies, and ready for input.

### 3.4 Perception Thresholds & Ergonomics
Cognitive human-computer interaction research (Nielsen Norman Group, Card et al.) identifies critical responsiveness thresholds:
- **< 100 ms**: Perceived as instantaneous.
- **< 1,000 ms (1.0 s)**: The user feels the system is reacting directly; uninterrupted thought flow is maintained.
- **> 1,000 ms**: The user notices the delay and mental task-switching begins.
- **> 2,000 ms (2.0 s)**: Significant user friction; feels unresponsive or sluggish.

`native-gui`'s median **24.3 ms** (P10–P90 11.8–26.6 ms) sits inside the **< 100 ms** band. GPU-based toolkits in the same run (`egui` at 127.0 ms, `GPUI` at 145.8 ms, `iced` at 265.2 ms, `Slint` at 297.8 ms) are above that band and still well under 1 second.

---

## 4. Stripped Binary Size Across Backends & Artifact Anatomy

### 4.1 Binary Size
`native-gui` uses the controls the operating system already has instead of shipping its own rendering engine, which keeps the program small. This run measured the Windows build:

| Platform Backend | Implementation Architecture | Unstripped Binary | Stripped Binary (`strip = true`) | Static Library (`.rlib`) | PRD §8.3 Budget | Budget Margin |
|---|---|:---:|:---:|:---:|:---:|:---:|
| **Windows Win32** (`windows-backend`) | Win32 / Common Controls v6 (`user32`, `comctl32`) | 1,221,120 B (1.16 MiB) | 769,024 B (0.73 MiB) with `release-small`; 928,256 B (0.89 MiB) with `release-fast` | 86,080 B (0.08 MiB) | `< 2.0 MB` | **42% Headroom** unstripped, **63%** stripped |

The stripped figures are `gui_widget_window` built with `cargo build --profile release-small --example gui_widget_window --features windows-backend` (and `--profile release-fast`) on 2026-12-05 at commit `6686a7cb`, Rust 1.94.1, on the same Windows 11 ARM64 machine ([raw output](runs/2026-12-05-win11-arm64-release-small/profile_sizes.txt)). The same run of `tools/size-probe` measured its stripped hello-button program on Win32 at **478,208 B** (467.0 KB) with `release-small`, **549,376 B** with `release-fast` and **710,656 B** with `release`, all inside the committed budgets ([raw output](runs/2026-12-05-win11-arm64-release-small/size_probe.txt)).

GTK4, Cocoa and Mock builds are not part of this Windows run. `tools/size-probe` keeps committed size budgets for a stripped hello-button program on those backends; its script fails if a build grows more than 5% past them.

### 4.3 Why the Release Binary Stays Under the 2 MB Budget

Desktop apps built on a bundled browser or GPU renderer often weigh tens or hundreds of megabytes. `native-gui` stays under the `< 2.0 MB` budget because of three choices:

1. **No bundled rendering engine**:
   - Electron ships a full copy of Chromium with every app. Tauri uses the system webview instead, but still loads a browser engine at startup.
   - GPU-rendered toolkits ship their own drawing code (for example tiny-skia or FemtoVG) and a graphics layer such as wgpu.
   - `native-gui` does not ship a rendering engine. The operating system already draws text and controls (GDI / ComCtl32 on Windows, Pango / GTK4 on Linux, CoreText / AppKit on macOS); `native-gui` calls those APIs directly.

2. **Its own small layout engine**:
   Instead of a browser's layout engine, `native-gui` uses a dependency-free Flexbox and Grid engine in `crates/native-gui-core/src/layout/`.

3. **Few dependencies**:
   `native-gui-core` has zero default runtime dependencies (`serde` / `serde_json` and `raw-window-handle` are opt-in), and platform backends link only OS API bindings (`windows` / `windows-core` on Win32, `gtk4` / `gdk4-*` on GTK4, `objc2` / `objc2-foundation` / `objc2-app-kit` on Cocoa).

### 4.4 Recommended Compiler Profile for Production Distribution

If you want the smallest possible release build, this profile is a good starting point. It matches the workspace's own `release-small` profile, except that profile uses `opt-level = "s"` (optimize for size):

```toml
[profile.release]
opt-level = 3          # Maximum optimization level
lto = "fat"            # Whole-program Link Time Optimization
codegen-units = 1      # Maximize cross-module inlining and dead-code stripping
panic = "abort"        # Omit stack-unwinding code
strip = true           # Strip all debug symbols and symbol tables
```

Compiling `gui_widget_window` under this profile (the workspace's `release-fast` profile) gives **928,256 bytes (0.89 MiB)**; the workspace's `release-small` profile gives **769,024 bytes (0.73 MiB)**. Measured 2026-12-05 on Windows 11 ARM64 at commit `6686a7cb` ([raw output](runs/2026-12-05-win11-arm64-release-small/profile_sizes.txt)).


---

## 5. Cross-Framework Benchmark

### 5.1 Full Comparative Results Scorecard
All comparators were compiled in release mode and evaluated under identical conditions on the ARM64 reference testbed:

| Framework | Architecture Paradigm | Release Binary Size | Package / Installer Size | Time-to-Window (median) | P10–P90 | Working Set (Main Process) | Working Set (Process Tree) | Private Bytes |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **`native-gui`** | **Native Win32 OS Controls** | **1.16 MiB** | — | **24.3 ms** | **11.8–26.6 ms** | **18.95 MiB** | **18.95 MiB** | **2.62 MiB** |
| **`Tauri 2`** | Webview Shell (WebView2) | 6.68 MiB | 1.51 MiB (NSIS)* | 29.8 ms | 28.9–31.1 ms | 30.07 MiB | 30.07 MiB | 5.27 MiB |
| **`egui 0.32`** | Immediate GPU (Glow/GL) | 3.67 MiB | — | 127.0 ms | 112.0–130.4 ms | 66.09 MiB | 66.09 MiB | 79.82 MiB |
| **`GPUI 0.2.2`** | GPU UI (DirectX 11) | 8.60 MiB | — | 145.8 ms | 143.5–147.9 ms | 49.18 MiB | 49.18 MiB | 31.41 MiB |
| **`Slint 1.19`** | Retained (winit + FemtoVG) | 10.17 MiB | — | 297.8 ms | 285.2–300.3 ms | 84.09 MiB | 84.09 MiB | 95.90 MiB |
| **`iced 0.14`** | Retained GPU (wgpu/Skia) | 9.01 MiB | — | 265.2 ms | 262.1–282.2 ms | 118.88 MiB | 118.88 MiB | 152.60 MiB |
| **`Electron 44`** | Bundled Chromium + Node | 216.08 MiB (launcher) | 366.16 MiB (runtime)** | 96.2 ms | 93.4–109.1 ms | 99.25 MiB | **289.98 MiB** | 38.14 MiB |

* Tauri installer excludes the WebView2 runtime, which Tauri needs on Windows.  
** Electron runtime is the unpacked `node_modules/electron/dist` payload; the time-to-window cell counts the shell window, not page-ready content. The private-bytes cell is the main process only.

### 5.2 Release Executable Size Comparison
Visualizing standalone executable sizes on disk:

```
                    Release Executable Size (MiB)
  native-gui | 1.16 MiB
           egui | ===== 3.67 MiB
          Tauri | ======== 6.68 MiB
           GPUI | ========== 8.60 MiB
           iced | ========== 9.01 MiB
          Slint | =========== 10.17 MiB
       Electron | ======================================================== 216.08 MiB
                +-----------------------------------------------------------
                0       20       40       60       80      100     200+ MiB
```

### 5.3 Resident Working Set Memory Comparison
Visualizing steady-state idle memory consumption 3.0 seconds post-display:

```
                    Process Working Set Memory (MiB)
  native-gui | == 18.95 MiB  (Private bytes: 2.62 MiB)
          Tauri | === 30.07 MiB
           GPUI | ===== 49.18 MiB
           egui | ======= 66.09 MiB
          Slint | ========= 84.09 MiB
           iced | ============ 118.88 MiB
  Electron Tree | ============================== 289.98 MiB
                +-----------------------------------------------------------
                0        50       100      150      200      250     300+ MiB
```

### 5.4 Webview and Chromium Cost
The same-run figures show where the webview and Chromium architecture spends size and memory:

1. **Packaging cost**:
   - Electron's unpacked runtime on disk is **366.16 MiB**.
   - The `native-gui` single-window release executable is **1.16 MiB**, 186× smaller than Electron's launcher exe (216.08 MiB). The Tauri NSIS installer, which excludes the WebView2 runtime, is 1.51 MiB.

2. **Process tree and memory**:
   - Electron runs a main process plus three Chromium children. The main process working set is **99.25 MiB**; the process tree is **289.98 MiB**.
   - `native-gui` runs as a single process with an **18.95 MiB** working set (2.62 MiB private bytes), about 93% less than the Electron process tree.

3. **IPC marshalling**:
   - In webview architectures, UI events and data updates must be serialized into JSON strings, passed across named pipes or message loops, and parsed in JavaScript.
   - In `native-gui`, widget mutation (`set_text`, `set_background_color`) is a direct FFI call (the mutation budget is checked in CI; see `v1-performance-benchmarks.md`), avoiding the serialization step.

### 5.5 GPU Renderer Cost
The GPU-rendered comparators do not ship a webview runtime; they set up a graphics device, shaders and a swapchain before the first frame:

1. **Initialization time**:
   - In this run, time to window was **127.0 ms** for egui, **145.8 ms** for GPUI, **265.2 ms** for iced and **297.8 ms** for Slint.
   - `native-gui` reached a visible window at a median of **24.3 ms** (P10–P90 11.8–26.6 ms).

2. **Driver context footprint**:
   - Idle working sets in the same run were **66.09 MiB** (egui), **49.18 MiB** (GPUI), **118.88 MiB** (iced) and **84.09 MiB** (Slint).
   - `native-gui` uses OS window composition, with an **18.95 MiB** working set.

---

## 6. Distribution & Packaging Realities

### 6.1 Downstream Packaging Formats & Overhead
To ship an app, you wrap the release binary in an installer or package. `native-gui` does not include its own packaging tool, and no installer sizes were measured for it. These are the usual formats and what goes in them:

| OS Platform | Distribution Format | Bundled Assets & Manifests |
|---|---|---|
| **Windows** | Inno Setup / WiX MSI | Manifest (ComCtl32 v6, Per-Monitor DPI v2), App Icon, Uninstaller |
| **Linux** | Debian `.deb` / RPM | Desktop entry (`.desktop`), icon PNGs, system GTK4 dependency |
| **Linux** | AppImage / Flatpak | Base runtime metadata, bundled desktop integration |
| **macOS** | Signed `.app` in `.dmg` | `Info.plist`, Assets.car, CodeSignature, Icon set (`.icns`) |

### 6.2 Prerequisite Dependencies Across Platforms
What else has to be installed on the user's machine before the app runs:
- **`native-gui`**:
  - Windows: **Nothing extra**. It uses libraries that ship with Windows (`user32.dll`, `gdi32.dll`, `comctl32.dll`).
  - Linux: Links to the system `libgtk-4.so`. GNOME desktops usually have it already; otherwise the package manager installs it (for example `apt install libgtk-4-1`).
  - macOS: **Nothing extra**. It uses `AppKit.framework`, which is part of macOS.
- **`Tauri`**:
  - On Windows, needs the Microsoft Edge WebView2 runtime. Windows 11 includes it; older machines may need the installer to download it. On Linux, Tauri uses WebKitGTK instead.
- **`Electron`**:
  - Self-contained, because every Electron app carries its own copy of Chromium.

---

## 7. Statistical Reproducibility & Governance

### 7.1 Measurement Invariants vs. System Noise
Some numbers here repeat exactly on every run; others wobble from run to run:

1. **Deterministic Invariants**:
   - **Binary Sizes**: Standalone executable bytes (`1,221,120 B` unstripped, `769,024 B` with `release-small` on Windows) are deterministic for a given compiler toolchain, commit hash, and profile configuration.
   - **Static Library Archives**: `libnative_gui.rlib` size (`86,080 B`) is deterministic across builds.
   - **Memory Allocation Baselines**: The counting allocator graph measurements documented in `benchmark-results.md` are invariant.

2. **Environmental & Stochastic Variables**:
   - **Time-to-Window Timings**: Background processes were not logged for the 2026-12-05 run, so the host is not recorded as quiesced. Medians should be read with the P10–P90 range.
   - **Quiesced runner:** a pass on an isolated, idle bare-metal runner has not been run and is not scheduled.

### 7.2 Reproduction Runbook

You can rerun these measurements with the repo's scripts:

```powershell
# 1. Reproduce full cross-framework comparison suite (Windows):
# Builds all comparator apps and regenerates comparison.md / comparison.json
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -Runs 31

# 2. Quick re-measurement without rebuilding:
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 31

# 3. Verify native release binary size against the < 2 MB budget:
# Works on Windows, Linux, and macOS (auto-detects backend via uname)
bash scripts/measure_binary_size.sh

# 4. Verify process memory footprint (working set and private commit):
bash scripts/measure_memory.sh
```

---

## 8. Final Audit Sign-Off & Recommendations

### 8.1 Architectural Findings
1. **Sizing**: The Win32 release example is **1.16 MiB** (**0.73 MiB** stripped with `release-small`), inside the `< 2.0 MB` budget.
2. **Startup**: Time to window on this Windows 11 ARM64 host was a median of **24.3 ms** (P10–P90 11.8–26.6 ms, n=31), against 127.0–297.8 ms for egui, GPUI, iced and Slint in the same run.
3. **Memory**: The `native-gui` window used **18.95 MiB**, about 93% less than the Electron process tree (289.98 MiB) in the same run.

### 8.2 Practical Recommendations for Application Authors
- **Always Enable Binary Stripping for Releases**: Add `strip = true` to your release profile in `Cargo.toml`. Stripping removes debug symbols, which makes the file smaller without changing how the program runs.
- **Embed Platform Manifests on Windows**: Ensure the ComCtl32 v6 activation manifest is embedded in your release executable (standard in Native GUI examples via `build.rs`). This turns on modern visual styles and Per-Monitor V2 DPI awareness.
- **Avoid Heavy Transitive Dependencies**: When selecting utility crates (such as networking, logging, or image decoding), prefer crates that avoid bundling C runtimes or OpenSSL. Follow Native GUI's architectural pattern of keeping optional features isolated.

### 8.3 Verdict

The release binary sizes and time to window in this run met the v1.0 budgets in PRD §8.3 (see the scorecard in section 1).
