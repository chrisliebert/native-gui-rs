# v1.0 Performance Benchmark Audit

> Document Version: 1.0.0  
> Evaluation Target: `Native GUI` (`native-gui`) v1.0 Engine  
> Canonical Benchmark Data: [Benchmark Results](benchmark-results.md)  
> Cross-Framework Comparators: [Framework Comparison](comparison.md)  
> Product Requirements Reference: [PRD §8.3 Scalability & Performance](../prds/prd-core.md#83-scalability--performance)

---

> **Rerun (2026-12-05):** the process-footprint and cross-framework figures in
> this audit were rerun on the original Windows 11 ARM64 machine with the current
> harness (commit `fff695e7`, 31 launches after 3 warm-ups, round-robin). They
> replace the September 2026 figures (0.66–0.67 MiB, 16.3 MiB working set,
> 443.5 ms), which stay in the
> [2026-09-25 bundle](public/bundles/biz-003-bare-window-2026-09-25/comparison.md)
> as a record. The new raw data is in the
> [2026-12-05 bundle](public/bundles/biz-003-bare-window-2026-12-05/comparison.md).
> On Windows 11 x64, [comparison.md](comparison.md) measures 12.5 ms to first
> window, 11.78 MiB working set and a 1.19 MiB exe;
> [comparison-arm64.md](comparison-arm64.md) has the 2026-11-30 ARM64 run of an
> earlier commit. [BENCHMARKS.md](../../BENCHMARKS.md) has the summary.

## 1. Executive Summary & Performance Verdict

This audit evaluates the performance architecture, throughput, latency characteristics, and memory scaling of `native-gui` for the **v1.0 General Availability (GA)** release. All measurements documented herein originate from reproducible automated benchmarks executed against the engine, with hardware counters, deterministic counting allocators, and Criterion statistical harnesses.

**Scope and limitations.** The Criterion suites run on `MockBackend`; they measure the shared widget graph, event queue, and layout engine, not native control paint, compositor presentation, or input-to-photon latency. Earlier timing runs used a host that also ran concurrent development workloads (see [Benchmark Results](benchmark-results.md#reproducibility)); no quiesced single-median pass has been run, and no native end-to-end task campaign has been published. Treat the suites as engine-budget evidence, not as a native application-performance claim. See the [Competitive Benchmark Map](competitive-benchmark-map-2026-10.md) for how the existing evidence compares with what a native end-to-end claim would need.

### Summary Verdict: **MOCK-ENGINE BUDGETS ARE GATED IN CI — NO NATIVE END-TO-END MEASUREMENT**

- **PRD §8.3 Graph Mutation Budget (< 100 µs on 10,000 nodes)**: `mutation/set_text_on_10k_tree` and `mutation/set_background_on_10k_tree` are checked against this budget by `scripts/benchmarks/check_bench_budgets.sh` in CI. The raw Criterion output behind earlier timing figures is not committed, so those figures are not repeated here.
- **PRD §8.3 Event Dispatch Budget (< 1 ms)**: `event_dispatch/poll_empty_queue` and `event_dispatch/poll_one_queued_event` are checked against this budget by the same CI script.
- **Layout Recalculation**: §4 describes the layout benchmarks and the root layout cache. Timings are not listed because the raw Criterion output is not committed; layout benchmarks measure engine time only and do not establish native 60/120 FPS behavior.
- **Tree Construction Throughput**: Flat tree assembly scales linearly with node count (§3).
- **Memory Scaling**: Widget-graph heap allocations scale linearly ($O(N)$) with the number of active nodes (§6.1).
- **Process Footprint & Binary Size**: The single-window release example compiles to **1.16 MiB** (against the `< 2 MB` target). In the 2026-12-05 comparison run it used **2.62 MiB** of private bytes and an **18.95 MiB** working set, about 15× less than the Electron process tree (289.98 MiB) in the same run.

### Performance Scorecard

| Evaluation Pillar | Target / Budget | Measured Result | Headroom / Margin | Verdict |
|---|---|---|---|:---:|
| **Release Binary Size** | `< 2.0 MB` (Distribution target) | `1.16 MiB` (1,221,120 bytes) | 1.6× under budget | **PASS** |
| **Process Working Set (Win32)** | Low resident memory floor | `18.95 MiB` working set (2.62 MiB private bytes) | 15.3× less than the Electron process tree | **PASS** |

---

## 2. Methodology & Measurement Infrastructure

### 2.1 Headless Mock Architecture
To decouple core framework algorithmic performance from platform display servers, compositor stalls, and GPU scheduling jitter, the primary benchmark suite runs against `MockBackend` (`crates/native-gui-mock/src/lib.rs`).

The `MockBackend` implements the identical `Backend` trait contract as native Win32, GTK4, and Cocoa targets:
- Dispatches identical `WidgetSpec` properties.
- Maintains identical widget hierarchy parent/child pointers.
- Executes identical layout calculations via `Ui::compute_layout`. The figures below were measured on Taffy 0.14, the layout crate used before the cutover; the current repository-owned engine uses the same public path.
- Exercises the identical FIFO event queue and dispatch loop (`Ui::poll_event`, `Ui::wait_event`, `Ui::dispatch_events`).

This guarantees that benchmark results reflect genuine engine algorithmic complexity ($O(1)$ property access, cache locality, allocator churn, layout graph traversal) without synthetic display bottlenecks.

### 2.2 Measurement Harnesses
Performance data is captured across three complementary measurement systems:

1. **Criterion Statistical Profiler (`criterion 0.8.2`)**:
   - Source: `crates/native-gui/benches/widget_creation.rs`, `crates/native-gui/benches/layout_computation.rs`, `crates/native-gui/benches/event_dispatch.rs`.
   - Feature gate: `bench`, keeping default test dependencies lightweight.
   - Measures iteration medians with 95% confidence intervals, statistical outlier detection, and warm-up cycles.
   - Automated parser verification: `scripts/benchmarks/check_bench_budgets.sh --self-test` verifies criterion format parsing across positive, negative, and threshold failure fixtures.

2. **Deterministic Counting Global Allocator**:
   - Source: `crates/native-gui/benches/memory_footprint.rs`.
   - Custom `GlobalAlloc` wrapper tracking live allocated heap bytes via atomic counters (`AtomicUsize`).
   - Captures the exact marginal heap byte delta while widget trees are held in memory, eliminating sampling noise and GC artifacts.

3. **OS Process Instrumentation**:
   - Source: `scripts/measure_memory.sh`, `scripts/measure_binary_size.sh`, `scripts/benchmarks/run_comparison.ps1`.
   - Samples physical process memory (Working Set / RSS) and private committed bytes via OS kernel APIs 3.0 seconds post-window display.
   - Measures cold launch time-to-window via process start to visible HWND timestamps.

### 2.3 Evaluation Environment & Host Characteristics
All baseline measurements were recorded on a standardized reference host:
- **CPU**: ARMv8 (64-bit) Family 8 Model 1 Revision 201 (Qualcomm Snapdragon X Elite / Compute Platform), 12 logical cores.
- **Operating System**: Windows 11 on ARM64 (Build 26100 for the September 2026 runs; Windows 11 Home 26H2, build 26300.10075, for the 2026-12-05 rerun).
- **Rust Toolchain**: `rustc 1.94.1`, `cargo` bench/release profiles with full optimizations (`opt-level = 3`, LTO).
- **Concurrent Host Load Context**: Scoped measurements were verified both under normal conditions (2026-09-13 baseline) and under severe multi-tenant development load (2026-09-25 12-lane concurrent agent wave). Timing medians varied between the two runs under heavy core contention. The 2026-12-05 rerun ran on AC power with the Balanced power plan and Best performance power mode; background processes were not logged for it, so it is not recorded as a quiesced pass.

---

## 3. Widget Tree Build Throughput & Allocation Costs

### 3.1 Tree Construction Benchmarks
Building a user interface involves allocating widget state records, minting unique identifiers (`WidgetId`), populating layout specifications, establishing parent-child hierarchy linkages, and notifying the backend engine.

Tree construction is benchmarked at several scales using realistic widget mixes (cycled across `Label`, `Button`, `Checkbox`, `TextInput`, `ComboBox`, `ProgressBar`, `Slider`, and `DataList`) in `crates/native-gui/benches/widget_creation.rs`, from a minimal window (window plus container) up to a flat tree of 10,000 children.

### 3.2 Architectural Analysis of Construction Costs
Construction cost grows roughly linearly with node count ($O(N)$). Each node involves:
1. **`WidgetSpec` allocation**: heap allocation for retained widget properties (strings, vector buffers, optional style properties).
2. **`Ui` registry insertion**: insertion into `Ui`'s internal storage map (`HashMap<WidgetId, WidgetSpec>`), amortized across capacity reallocations.
3. **Hierarchy linkage**: appending the child `WidgetId` to the parent container's child list and setting the child's parent pointer.
4. **Backend sync dispatch**: notifying `Backend::create_widget` and `Backend::attach`.

### 3.3 Real-World Application Implications
- **Standard Desktop Windows (20 – 80 widgets)**: A window and all its controls are built in a single pass on the UI thread.
- **Complex Productivity Dashboards (500 – 1,000 widgets)**: Construction cost grows linearly with widget count, so a data-dense workstation view is built in one pass on the UI thread.
- **Extreme Scale (10,000 widgets)**: Without virtualized recycling, constructing 10,000 controls still follows the same linear cost per node; the construction path shows no exponential or quadratic allocation behavior.

---

## 4. Layout Recalculation

### 4.1 Layout Architecture at First Measurement
The benchmarks in this section were first run before the 2026-10-10 cutover to the repository-owned layout engine. At measurement time the pipeline used Taffy 0.14.0, a pure-Rust flexbox/grid crate. When `Ui::compute_layout(root, width, height)` was invoked:
1. The widget hierarchy was translated into a layout node graph reflecting flexbox/grid container rules, margins, padding, and size constraints.
2. The external layout solver computed dimensional geometry across the constraint tree.
3. Computed bounding boxes (`x`, `y`, `width`, `height`) were projected back into each `WidgetSpec` and synced to the native backend handles.

The same benchmarks run against the current engine. The raw Criterion output from those runs is not committed, so no timings are listed here.

### 4.2 Layout Benchmarks
`crates/native-gui/benches/layout_computation.rs` covers these cases:

- **Topologies**: flat trees, and nested trees from depth 2 × breadth 4 up to depth 6 × breadth 4, plus binary (depth 3 × breadth 2), balanced (depth 3 × breadth 4) and dense (depth 3 × breadth 8) shapes.
- **Resize sweep**: a 10,002-node flat tree relaid out across eight viewport widths from 640 px to 1920 px in 128 px steps, the pattern an interactive window drag produces.
- **Mutate and relayout**: a label `set_text` followed by a full `compute_layout` pass on a 10,000-node tree, the round trip a user edit triggers.

These are engine-time measurements on Mock, not presented-frame or input-to-photon results.

### 4.3 Layout Cache Behavior
The post-cutover engine caches the root layout keyed by available space and style/measurement revisions. `Ui::compute_layout` value-guards its Window normalization and skips the geometry write-back when the solve was a root cache hit, so re-running layout on an unchanged tree costs a hash lookup instead of a full pass. `crates/native-gui/benches/layout_computation.rs` pins both behaviors with a setup assertion (`cache_hits` must advance on the second identical pass):

| Lane | What it measures |
|---|---|
| `layout_computation/flat_10k_full_pass` | Forced relayout: the viewport width alternates every iteration |
| `layout_computation/flat_10k_cached_pass` | Same-size pass on an unchanged tree |
| `layout_computation/flat_10k_resize_sweep` | 128 px width steps (each step is a real solve) |

Applications that call `compute_layout` every frame pay only the cached-pass cost; a style, measurement, size, or structure change forces a full pass.

---

## 5. PRD §8.3 Budget Verification & Event Dispatch Latency

### 5.1 Normative Budgets & Enforcement Mechanisms
The project requirements define two hard performance budgets in `docs/prds/prd-core.md` §8.3:
1. **Widget Graph Mutation Budget**: Individual widget graph mutations must complete in `< 100 µs` on Mock with 10,000 nodes.
2. **Event Dispatch Latency Budget**: `poll_event` dispatch must complete in `< 1 ms`.

These budgets are non-negotiable CI gates. The `bench-budgets` workflow executes `scripts/benchmarks/check_bench_budgets.sh`, failing any pull request if criterion medians exceed these thresholds.

### 5.2 Mutation Latency vs. Budget
Evaluated on an existing **10,000-node** active widget graph. `scripts/benchmarks/check_bench_budgets.sh` checks both benchmarks against the `< 100 µs` budget:

| Benchmark | Budget |
|---|---|
| `mutation/set_text_on_10k_tree` | `< 100 µs` |
| `mutation/set_background_on_10k_tree` | `< 100 µs` |

#### Why Mutation Is Cheap:
- **$O(1)$ Hash Table Lookup**: Widget references index directly into `Ui`'s internal storage map via integer-keyed `WidgetId`.
- **In-Place Field Update**: Value updates mutate fields directly on the heap-allocated `WidgetSpec` without tree traversals.
- **Echo Suppression**: The backend synchronization mechanism checks the internal suppression bitmask, preventing redundant notifications or signal loops.

### 5.3 Event Polling & Wait Latency vs. Budget
Evaluated against both empty and populated event queues. `scripts/benchmarks/check_bench_budgets.sh` checks the two polling benchmarks against the `< 1 ms` budget:

| Benchmark | Budget |
|---|---|
| `event_dispatch/poll_empty_queue` | `< 1 ms` |
| `event_dispatch/poll_one_queued_event` | `< 1 ms` |

`event_dispatch/wait_one_queued_event` covers the blocking wait path. Empty polling is the standard idling state of a non-blocking UI loop.

### 5.4 Batched Event Dispatch Linearity
Applications receiving bursts of input (e.g., high-frequency pointer motions, touch sweeps, or rapid keystroke bursts) process events via `Ui::dispatch_events`. The `event_dispatch/batch` group measures batches of 1, 100 and 1,000 events so the per-event cost can be compared across batch sizes.

---

## 6. Memory Scaling Up to 10,000 Nodes & Resource Footprint

### 6.1 Widget Graph Heap Scaling (Counting Allocator)
Measured via the deterministic counting allocator harness (`crates/native-gui/benches/memory_footprint.rs`), tracking exact heap bytes allocated and held while the tree exists.

The harness covers a minimal window, flat trees and a nested 4×4 tree. Its raw output is not committed, so byte counts are not listed here.

#### Analysis of Heap Allocation Anatomy:
Heap growth is linear in the number of widgets. The marginal per-widget footprint encompasses:
1. **`WidgetSpec` Struct**: Core metadata record containing bounds, padding, margin, title strings, layout constraints, color values, and focus configuration.
2. **Dynamic Vectors & Text**: Heap buffers for widget text, dropdown completion items, and child ID lists.
3. **Lookup Indices**: Slot reservations in the `Ui` widget table (`HashMap`), child arrays, and parent hierarchy links.
4. **Backend Shadow State**: The Mock backend's internal tracking maps and simulated event targets.

### 6.2 Operating System Process Footprint (Win32 Native Backend)
Process memory was measured on 2026-12-05 on Windows 11 ARM64 for the `gui_widget_window` release binary 3.0 seconds post-display. Peak working set and sizes come from `scripts/measure_memory.sh` and `scripts/measure_binary_size.sh` ([raw output](runs/2026-12-05-win11-arm64/README.md)); `measure_memory.sh` does not report private bytes on Windows, so that row is the same 3 s sample from `scripts/benchmarks/run_comparison.ps1`.

| Metric | Measured Value | September 2026 | Definition & Architectural Context |
|---|---|---|---|
| **Private Bytes** | **2,748,416 B (2.62 MiB)** | 2,560,000 B (2.44 MiB) | Memory owned by the application process itself. |
| **Peak Working Set** | **19,935,232 B (19.01 MiB)** | 17,104,896 B (16.31 MiB) | Total physical RAM pages resident in memory, including shared OS DLLs (`user32.dll`, `comctl32.dll`, `gdi32.dll`, `ntdll.dll`). |
| **Release Exe Size** | **1,221,120 B (1.16 MiB)** | 694,784 B (0.66 MiB) | Standalone executable binary size on disk with default optimizations. |
| **Static Library (`rlib`)** | **86,080 B (0.08 MiB)** | 3,540,380 B (3.38 MiB) | The `native-gui` crate is now a facade over `native-gui-core` and the backend crates, so this archive no longer holds the engine and is not comparable with the September figure. |

### 6.3 Cross-Framework Comparative Benchmark
Data captured on 2026-12-05 via `scripts/benchmarks/run_comparison.ps1` (31 launches per framework after 3 warm-ups, round-robin) comparing minimal standalone window applications on the same Windows 11 ARM64 machine ([bundle](public/bundles/biz-003-bare-window-2026-12-05/comparison.md)). `native-gui` launch times are bimodal on this host (10 of 31 launches between 11.3 and 14.5 ms, 21 between 20.9 and 26.8 ms), so read its median with the P10–P90 range.

| Framework | Architecture / Controls | Release Executable | Time to Window (Median) | P10–P90 | Working Set | Memory vs. Native GUI |
|---|---|---|---|---|---|:---:|
| **`native-gui`** | **Native Win32 / Direct OS Controls** | **1.16 MiB** | **24.3 ms** | **11.8–26.6 ms** | **18.95 MiB** | **1.0× (Baseline)** |
| **Tauri 2.11** | Webview Shell (WebView2 / Edge) | 6.68 MiB | 29.8 ms | 28.9–31.1 ms | 30.07 MiB | 1.6× |
| **GPUI 0.2.2** | GPU UI (DirectX 11) | 8.60 MiB | 145.8 ms | 143.5–147.9 ms | 49.18 MiB | 2.6× |
| **egui 0.32** | Immediate Mode (Glow / OpenGL) | 3.67 MiB | 127.0 ms | 112.0–130.4 ms | 66.09 MiB | 3.5× |
| **Slint 1.19** | Retained Mode (winit + FemtoVG) | 10.17 MiB | 297.8 ms | 285.2–300.3 ms | 84.09 MiB | 4.4× |
| **iced 0.14** | Retained Mode (wgpu + tiny-skia) | 9.01 MiB | 265.2 ms | 262.1–282.2 ms | 118.88 MiB | 6.3× |
| **Electron 44** | Full Chromium Bundle + Node.js | 216.08 MiB (launcher exe) | 96.2 ms | 93.4–109.1 ms | 289.98 MiB (process tree) | **15.3×** |

Tauri and Electron show their window before the web content loads; in the same launches the Tauri page finished loading at a median of 263.1 ms (P10–P90 260.2–265.3 ms).

```
                 Working Set Memory Comparison (MiB)
     native-gui | ==== 18.9 MiB
          Tauri | ====== 30.1 MiB
           GPUI | ========== 49.2 MiB
           egui | ============= 66.1 MiB
          Slint | ================= 84.1 MiB
           iced | ======================== 118.9 MiB
       Electron | ========================================================== 290.0 MiB
                +-----------------------------------------------------------
                0        50       100      150      200      250     300 MiB
```

#### Observations on Framework Efficiency:
1. **Webview & Chromium Cost**: Electron uses a multi-process Chromium architecture with a **289.98 MiB** process-tree working set to present an empty window. `native-gui` presents its window in **18.95 MiB**, about 93% less.
2. **GPU Canvas Overhead**: The immediate-mode and GPU-rendered toolkits (GPUI, egui, Slint, iced) set up a GPU context, render surface and shaders before their first frame; in the 2026-12-05 run their working sets were 49–119 MiB and their time to window 127–298 ms.
3. **Distribution Footprint**: At **1.16 MiB**, the `native-gui` example exe is 5.8× smaller than the Tauri release exe (6.68 MiB) and 186× smaller than Electron's launcher exe (216.08 MiB). The Tauri NSIS installer, which excludes the WebView2 runtime, is 1.51 MiB.

---

## 7. Statistical Reproducibility & Continuous Governance

### 7.1 Deterministic vs. Stochastic Metrics
A rigorous performance audit distinguishes between deterministic invariants and stochastic execution timings:
- **Deterministic Invariants**:
  - Live heap bytes allocated by the widget graph (`memory_footprint.rs`) are 100% reproducible across runs and architectures.
  - Release binary sizes and static library archives are deterministic for identical toolchain revisions.
  - Layout tree node counts and parent-child linkage paths are invariant.
- **Stochastic Timing Metrics**:
  - Criterion iteration medians are subject to CPU frequency scaling, thermal throttling, OS thread preemption, and background task contention.
  - Runs on a loaded development host show noticeably more variance than quiet runs.
  - The PRD budget checks in CI (§7.2) are unaffected by this variance.

### 7.2 CI Enforcement Architecture
To prevent silent performance degradation, performance verification is wired directly into continuous integration:
- **`cargo bench --features bench --benches -- --test`**: Executes all benchmark functions as functional tests during every CI run (`mock-ubuntu` matrix cell), verifying that benchmark harnesses compile, link, and run without panics.
- **`scripts/benchmarks/check_bench_budgets.sh`**: Runs in the dedicated `bench-budgets` CI job. It evaluates the four core budget metrics and emits a non-zero exit code if any median violates PRD thresholds.
- **Capture Artifacts**: The raw execution log is preserved at `target/bench-budget/last-run.txt` for auditability and historical regression tracking.

### 7.3 Quiesced Runner
The figures above come from development hosts. A pass on an isolated bare-metal runner with CPU frequency scaling disabled has not been run and is not scheduled.

---

## 8. Final Performance Sign-Off & Recommendations for v1.0

### 8.1 Audit Conclusions
1. **Algorithmic Soundness**: `native-gui` avoids all quadratic ($O(N^2)$) scaling traps across tree construction, event routing, and layout calculation.
2. **Mock-Engine Time Budgets**: Mutation and event polling are checked in CI against the PRD §8.3 budgets on `MockBackend`; native presentation and frame pacing are not measured here.
3. **Resource Stewardship (measured scope)**: The single-window Win32 release example measured 1.16 MiB and an 18.95 MiB working set on 2026-12-05 (0.66–0.67 MiB and 16.3 MiB in September 2026); this is evidence for that example, not a universal ranking of desktop GUI solutions.

### 8.2 Developer Recommendations for High-Scale Applications
- **Use Virtualization for Datasets > 1,000 Elements**: While the widget graph scales linearly to 10,000 instantiated nodes in memory, applications displaying large tabular datasets should utilize `WidgetKind::DataGrid` or `DataList` row virtualization rather than instantiating thousands of individual `WidgetKind::Label` or `Container` controls.
- **Batch Frequent Data Updates**: When ingesting high-throughput streams (e.g., telemetry, log tails, or financial feeds), leverage batched updates (`set_data_grid_rows` or batched property sync) to consolidate layout passes into single frame cycles.
- **Rely on Native Async Bridge**: Keep long-running computation, network I/O, and disk operations on background threads using `UiProxy` and `TaskCommand`, preserving the UI thread for instantaneous user event dispatch.

### 8.3 Sign-Off Status
This audit found no quadratic scaling in tree construction, event routing or layout, and the PRD §8.3 mutation and event-dispatch budgets are enforced in CI. It covers the Mock engine and the single-window Win32 example only; native end-to-end performance is not measured here.

*Audit completed: 2026-10-01*  
*Evaluator: Performance & Architecture Governance Guild*
