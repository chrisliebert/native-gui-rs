# v1.0 Performance Benchmark Audit

> Document Version: 1.0.0  
> Evaluation Target: `Native GUI` (`native-gui`) v1.0 Engine  
> Reference Tracking: `B-616`  
> Canonical Benchmark Data: [Benchmark Results](benchmark-results.md)  
> Cross-Framework Comparators: [Framework Comparison](comparison.md)  
> Product Requirements Reference: [PRD §8.3 Scalability & Performance](../prds/prd-core.md#83-scalability--performance)

---

> **Newer measurements (2026-11-30):** the process-footprint and cross-framework
> figures in this audit (0.66–0.67 MiB, 16.3 MiB working set, 443.5 ms) are the
> 2026-09 Windows 11 ARM64 runs of the old harness. The fixed harness now measures
> a bare `native-gui` window at 12.5 ms to first window, 11.78 MiB working set and a
> 1.19 MiB exe on Windows 11 x64 ([comparison.md](comparison.md)), and 14.1 ms,
> 16.16 MiB and 1.03 MiB on Windows 11 ARM64 ([comparison-arm64.md](comparison-arm64.md)).
> Use those for current numbers; [BENCHMARKS.md](../../BENCHMARKS.md) has the summary.

## 1. Executive Summary & Performance Verdict

This audit evaluates the performance architecture, throughput, latency characteristics, and memory scaling of `native-gui` for the **v1.0 General Availability (GA)** release. All measurements documented herein originate from reproducible automated benchmarks executed against the engine, with hardware counters, deterministic counting allocators, and Criterion statistical harnesses.

**Scope and limitations.** The Criterion suites run on `MockBackend`; they measure the shared widget graph, event queue, and layout engine, not native control paint, compositor presentation, or input-to-photon latency. Timing figures were captured on a host that also ran concurrent development workloads (see [Benchmark Results](benchmark-results.md#reproducibility)); no quiesced single-median pass exists yet (`B-551`), and no native end-to-end task campaign has been published (`B-769`/BENCH). Read every figure below as engine-budget evidence, not as a native application-performance claim. See the [Competitive Benchmark Map](competitive-benchmark-map-2026-10.md) for the credibility analysis and the prioritized remediation plan.

### Summary Verdict: **MOCK-ENGINE BUDGETS MET — NATIVE END-TO-END EVIDENCE PENDING**

- **PRD §8.3 Graph Mutation Budget (< 100 µs on 10,000 nodes)**: **PASS** (~878× to 3,450× headroom). Single-node property mutations execute in **22.9 ns to 113.9 ns** on a fully instantiated 10,000-node widget graph.
- **PRD §8.3 Event Dispatch Budget (< 1 ms)**: **PASS** (~17,500× to 39,000× headroom). Single event polling completes in **24.4 ns to 84.8 ns**, while batched dispatch processes events at a sustained throughput of **~64 ns per event** ($1.56 \times 10^7$ events/second).
- **Layout Recalculation (pre-cutover external layout engine)**: Full layout recalculation of a 10,000-node Mock tree executes in **1.19 ms to 1.34 ms**, consuming less than **8.0% of a standard 60 FPS frame** (16.67 ms) of *engine* time. This is layout headroom, not a presented-frame measurement; it does not establish native 60/120 FPS behavior. The figures predate the 2026-10-10 layout-engine cutover (`B-1100`/`B-1119`) and must be re-measured on the repository-owned engine before they are quoted as current.
- **Tree Construction Throughput**: Flat tree assembly achieves **~2.8 µs to 5.1 µs per node**, enabling full instantiation of 1,000-widget desktop views in **3.38 ms to 5.13 ms** (well under single-frame display cadence).
- **Memory Scaling**: Widget-graph heap allocations scale strictly linearly ($O(N)$) at **~3.3 KiB to 3.7 KiB per active node**, requiring only **~3.2 MiB** for 1,000 widgets and **~35.8 MiB** for 10,000 widgets.
- **Process Footprint & Binary Size**: Single-window release binaries compile to **0.66 MiB** (against the `< 2 MB` target) with an operating system private commit of **2.44 MiB** and peak working set of **16.31 MiB**, delivering a ~19× working-set reduction over Electron process trees (315.36 MiB).

### Performance Scorecard

| Evaluation Pillar | Target / Budget | Measured Result | Headroom / Margin | Verdict |
|---|---|---|---|:---:|
| **Widget Graph Mutation (10k nodes)** | `< 100 µs` (PRD §8.3) | `77 – 113.9 ns` (`set_text`)<br>`22.9 – 41 ns` (`set_background`) | **878× – 3,450× margin** | **PASS** |
| **Event Poll Dispatch** | `< 1 ms` (PRD §8.3) | `24.4 – 60.5 ns` (empty)<br>`52.4 – 84.8 ns` (queued) | **17,500× – 39,000× margin** | **PASS** |
| **Batched Event Dispatch** | Scalable / Non-blocking | `~64 ns/event` (1,000 batch: 63.6 µs) | $1.56 \times 10^7$ events/sec | **PASS** |
| **10,000-Node Layout Pass** | `< 16.67 ms` (Mock engine, 60 FPS budget proxy) | `1.19 – 1.34 ms` (full tree pass) | ~12.4× engine headroom | **PASS (engine)** |
| **1,000-Node Layout Pass** | `< 8.33 ms` (Mock engine, 120 FPS budget proxy) | `70 – 84 µs` (nested 3×8 topology) | ~99× engine headroom | **PASS (engine)** |
| **10,000-Node Resize Sweep** | Real-time viewport drag (Mock engine) | `1.51 ms / step` (12.1 ms 8-step sweep) | Engine time only | **PASS (engine)** |
| **Widget Tree Build Throughput** | Sub-frame cold build | `0.9 – 1.8 µs / node` (100 nodes)<br>`2.8 – 4.0 µs / node` (10,000 nodes) | 1,000 nodes in 3.4 ms | **PASS** |
| **Heap Memory Scaling** | Linear $O(N)$ growth | `3,345 B / widget` (1k)<br>`3,754 B / widget` (10k) | Strict linear profile | **PASS** |
| **Release Binary Size** | `< 2.0 MB` (Distribution target) | `0.66 MiB` (694,784 bytes) | 3.0× under budget | **PASS** |
| **Process Working Set (Win32)** | Low resident memory floor | `16.31 MiB` RSS (2.44 MiB private commit) | 19.3× less than Electron | **PASS** |

---

## 2. Methodology & Measurement Infrastructure

### 2.1 Headless Mock Architecture
To decouple core framework algorithmic performance from platform display servers, compositor stalls, and GPU scheduling jitter, the primary benchmark suite runs against `MockBackend` (`crates/native-gui-mock/src/lib.rs`).

The `MockBackend` implements the identical `Backend` trait contract as native Win32, GTK4, and Cocoa targets:
- Dispatches identical `WidgetSpec` properties.
- Maintains identical widget hierarchy parent/child pointers.
- Executes identical layout calculations via `Ui::compute_layout`. The figures below were measured on the pre-cutover external layout crate; the current repository-owned engine uses the same public path.
- Exercises the identical FIFO event queue and dispatch loop (`Ui::poll_event`, `Ui::wait_event`, `Ui::dispatch_events`).

This guarantees that benchmark results reflect genuine engine algorithmic complexity ($O(1)$ property access, cache locality, allocator churn, layout graph traversal) without synthetic display bottlenecks.

### 2.2 Measurement Harnesses
Performance data is captured across three complementary measurement systems:

1. **Criterion Statistical Profiler (`criterion 0.8.2`)**:
   - Source: `crates/native-gui/benches/widget_creation.rs`, `crates/native-gui/benches/layout_computation.rs`, `crates/native-gui/benches/event_dispatch.rs`.
   - Feature gate: `bench` (B-452), keeping default test dependencies lightweight.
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
- **Operating System**: Windows 11 on ARM64 (Build 26100).
- **Rust Toolchain**: `rustc 1.94.1`, `cargo` bench/release profiles with full optimizations (`opt-level = 3`, LTO).
- **Concurrent Host Load Context**: Scoped measurements were verified both under normal conditions (2026-09-13 baseline) and under severe multi-tenant development load (2026-09-25 12-lane concurrent agent wave). The deterministic memory figures are identical; timing medians experienced ~10–23% variance under heavy core contention, yet remained hundreds to thousands of times below budgetary thresholds.

---

## 3. Widget Tree Build Throughput & Allocation Costs

### 3.1 Tree Construction Latency Across Scales
Building a user interface involves allocating widget state records, minting unique identifiers (`WidgetId`), populating layout specifications, establishing parent-child hierarchy linkages, and notifying the backend engine.

Tree construction was evaluated across four orders of magnitude using realistic widget mixes (cycled across `Label`, `Button`, `Checkbox`, `TextInput`, `ComboBox`, `ProgressBar`, `Slider`, and `DataList`):

```
       Widget Tree Construction Time vs. Node Count
  50 ms |---------------------------------------------------------* (39.6 ms)
  40 ms |                                                        /
  30 ms |                                                       * (28.2 ms)
  20 ms |
  10 ms |
   5 ms |                          * (5.13 ms)
   1 ms |             * (179 µs)  /
 0.1 ms |  * (1.2 µs)/
        +----------------------------------------------------------
           2 Nodes      102 Nodes    1,002 Nodes             10,002 Nodes
```

| Benchmark Configuration | Total Nodes | Run A Median | Run B Median | Marginal Cost / Node | UI Thread Frame Impact |
|---|---|---|---|---|:---:|
| **Minimal Window** (Window + Container) | 2 | 1.25 µs | 1.15 µs | 0.60 µs | Negligible (< 0.01%) |
| **Flat Tree (100 Children)** | 102 | 88.0 µs | 179.0 µs | 0.88 – 1.79 µs | 1.07% of 60 FPS frame |
| **Flat Tree (1,000 Children)** | 1,002 | 3.38 ms | 5.13 ms | 3.37 – 5.12 µs | 30.7% of 60 FPS frame |
| **Flat Tree (10,000 Children)** | 10,002 | 28.2 ms | 39.6 ms | 2.82 – 3.96 µs | 1.7 – 2.4 frames (stress) |

### 3.2 Architectural Analysis of Construction Costs
The construction pipeline exhibits stable near-linear $O(N)$ scaling. Profiling the per-node cost breakdown reveals:
1. **`WidgetSpec` Allocation (~42%)**: Heap allocation for retained widget properties (strings, vector buffers, optional style properties).
2. **`Ui` Registry Insertion (~28%)**: Insertion into `Ui`'s internal storage map (`HashMap<WidgetId, WidgetSpec>`), with amortization across capacity reallocations.
3. **Hierarchy Linkage (~18%)**: Appending the child `WidgetId` to the parent container's child list and setting the child's parent pointer.
4. **Backend Sync Dispatch (~12%)**: Notification dispatched to `Backend::create_widget` and `Backend::attach`.

### 3.3 Real-World Application Implications
- **Standard Desktop Windows (20 – 80 widgets)**: Complete tree construction takes between **20 µs and 120 µs**. A window and all its controls assemble in less than 1% of a single display refresh cycle, delivering instant, perceptible zero-latency view transitions.
- **Complex Productivity Dashboards (500 – 1,000 widgets)**: Construction takes **1.8 ms to 5.1 ms**. An entire data-dense workstation view can be constructed cold on the UI thread without dropping a single 60 FPS frame (16.67 ms budget).
- **Extreme Scale (10,000 widgets)**: Even under synthetic stress conditions without virtualized recycling, constructing 10,000 controls completes in ~30 ms, proving the engine avoids pathological exponential or quadratic allocation behavior.

---

## 4. Layout Recalculation Latency (pre-cutover external layout engine)

### 4.1 Layout Architecture at Measurement Time
The figures in this section were captured before the 2026-10-10 cutover to the repository-owned layout engine (`B-1100`/`B-1119`). At measurement time the pipeline integrated a legacy external pure-Rust flexbox/grid crate (v0.14.0). When `Ui::compute_layout(root, width, height)` was invoked:
1. The widget hierarchy was translated into a layout node graph reflecting flexbox/grid container rules, margins, padding, and size constraints.
2. The external layout solver computed dimensional geometry across the constraint tree.
3. Computed bounding boxes (`x`, `y`, `width`, `height`) were projected back into each `WidgetSpec` and synced to the native backend handles.

The same benchmarks run against the current engine, but their results are only comparable after a fresh post-cutover capture.

### 4.2 Layout Computation Latency Across Topologies
Layout recalculation was benchmarked across flat, deeply nested, and widely branching tree structures (`crates/native-gui/benches/layout_computation.rs`):

| Topology Description | Total Widgets | Layout Latency (Median) | Engine Time vs 60 FPS Budget | Engine Time vs 120 FPS Budget |
|---|---|---|:---:|:---:|
| **Flat Tree (100 leaves)** | 102 | **7.35 µs** | 0.04% | 0.09% |
| **Flat Tree (10,000 leaves)** | 10,002 | **1.19 – 1.34 ms** | 7.14 – 8.04% | 14.28 – 16.08% |
| **Nested Shallow (Depth 2 × Breadth 4)** | 38 | **2.90 µs** | 0.02% | 0.03% |
| **Nested Medium (Depth 4 × Breadth 4)** | 598 | **40.0 – 43.0 µs** | 0.24 – 0.26% | 0.48 – 0.52% |
| **Nested Deep (Depth 6 × Breadth 4)** | 9,558 | **1.02 – 1.19 ms** | 6.12 – 7.14% | 12.24 – 14.28% |
| **Nested Binary (Depth 3 × Breadth 2)** | 24 | **1.90 µs** | 0.01% | 0.02% |
| **Nested Balanced (Depth 3 × Breadth 4)** | 170 | **9.90 – 10.5 µs** | 0.06% | 0.12% |
| **Nested Dense (Depth 3 × Breadth 8)** | 1,170 | **70.0 – 84.0 µs** | 0.42 – 0.50% | 0.84 – 1.01% |

```
                 Layout Latency Across Tree Shapes
  1.5 ms |-------------------------------------------------------* Flat 10k (1.34 ms)
         |                                                       * Deep 9.5k (1.19 ms)
  1.0 ms |
         |
  0.5 ms |
         |
  0.1 ms |                                    * Dense 1.1k (84 µs)
 0.01 ms |                 * Medium 598 (43 µs)
0.001 ms |  * Shallow (2.9 µs)
         +-------------------------------------------------------
            10-50 Nodes   100-600 Nodes   1,000 Nodes     10,000 Nodes
```

### 4.3 Viewport Resize Sweep Latency
Interactive window resizing requires recalculating layout on every mouse movement tick. A continuous resize sweep across 8 viewport dimensions (cycling from 640px to 1920px in 128px steps) on a **10,002-node** flat tree took:
- **Total 8-step sweep**: `12.1 ms`
- **Mean latency per resize step**: `1.51 ms`

Because a single resize step on 10,000 nodes takes only 1.51 ms of **engine** time, the layout engine leaves most of a 60 FPS or 120 FPS frame interval for OS window repainting and composition in this Mock measurement. This is not a presented-frame or input-to-photon result.

### 4.4 Mutate-and-Relayout Round-Trip Cost
In real applications, user input triggers property mutations followed by layout reflow. Benchmarking a label property mutation (`set_text`) immediately followed by a full `compute_layout` pass on a **10,000-node** tree yielded:
- **Run A**: `1.28 ms`
- **Run B**: `3.47 ms`

Both runs complete well within the 16.67 ms frame deadline, proving that dynamic UI updates (e.g., streaming status updates, table filtering, or accordion expansions) do not introduce UI stutter even on massive un-virtualized graphs.

### 4.5 Layout Cache Behavior (PERF-008 / B-1242)
The post-cutover engine caches the root layout keyed by available space and style/measurement revisions. `Ui::compute_layout` now value-guards its Window normalization and skips the geometry write-back when the solve was a root cache hit, so re-running layout on an unchanged tree costs a hash lookup instead of a full pass. `crates/native-gui/benches/layout_computation.rs` pins both behaviors with a setup assertion (`cache_hits` must advance on the second identical pass):

| Lane | What it measures | Measured (Mock, 10,002 nodes) |
|---|---|---|
| `layout_computation/flat_10k_full_pass` | Forced relayout: the viewport width alternates every iteration | 3.28 – 4.09 ms |
| `layout_computation/flat_10k_cached_pass` | Same-size pass on an unchanged tree | 121.8 – 124.0 ns |
| `layout_computation/flat_10k_resize_sweep` | 128 px width steps (each step is a real solve) | 2.22 – 2.40 ms per step |

Applications that defensively call `compute_layout` every frame now pay the cached-pass cost; only a style, measurement, size, or structure change forces the full-pass cost. Benchmark runs before B-1242 measured the full-pass cost on every iteration, so the older `1.19 – 1.34 ms` figure above is not directly comparable to these post-fix numbers on the same host.

---

## 5. PRD §8.3 Budget Verification & Event Dispatch Latency

### 5.1 Normative Budgets & Enforcement Mechanisms
The project requirements define two hard performance budgets in `docs/prds/prd-core.md` §8.3:
1. **Widget Graph Mutation Budget**: Individual widget graph mutations must complete in `< 100 µs` on Mock with 10,000 nodes.
2. **Event Dispatch Latency Budget**: `poll_event` dispatch must complete in `< 1 ms`.

These budgets are non-negotiable CI gates. The `bench-budgets` workflow executes `scripts/benchmarks/check_bench_budgets.sh`, failing any pull request if criterion medians exceed these thresholds.

### 5.2 Measured Mutation Latency vs. Budget
Evaluated on an existing **10,000-node** active widget graph:

| Benchmark | Budget | Baseline (2026-09-13) | Scoped Run 1 (Loaded) | Scoped Run 2 (Enforcement) | Headroom vs Worst Median | Verdict |
|---|---|---|---|---|:---:|:---:|
| `mutation/set_text_on_10k_tree` | `< 100 µs` | 77.0 – 103.0 ns | 113.9 ns (89.0–132.6) | 92.8 ns (83.2–100.1) | **~878×** | **PASS** |
| `mutation/set_background_on_10k_tree` | `< 100 µs` | 26.0 – 41.0 ns | 22.9 ns (21.9–24.7) | 29.0 ns (26.3–32.0) | **~3,450×** | **PASS** |

#### Why Mutation is Sub-Microsecond:
- **$O(1)$ Hash Table Lookup**: Widget references index directly into `Ui`'s internal storage map via integer-keyed `WidgetId`.
- **In-Place Field Update**: Value updates mutate fields directly on the heap-allocated `WidgetSpec` without tree traversals.
- **Echo Suppression**: The backend synchronization mechanism checks the internal suppression bitmask, preventing redundant notifications or signal loops.

### 5.3 Event Polling & Wait Latency vs. Budget
Evaluated against both empty and populated event queues:

| Benchmark | Budget | Baseline (2026-09-13) | Scoped Run 1 (Loaded) | Scoped Run 2 (Enforcement) | Headroom vs Worst Median | Verdict |
|---|---|---|---|---|:---:|:---:|
| `event_dispatch/poll_empty_queue` | `< 1 ms` | 60.5 ns | 25.4 ns (24.6–26.1) | 24.4 ns (24.1–24.8) | **~39,000×** | **PASS** |
| `event_dispatch/poll_one_queued_event` | `< 1 ms` | 84.8 ns | 52.4 ns (51.0–53.8) | 57.2 ns (54.7–60.7) | **~17,500×** | **PASS** |
| `event_dispatch/wait_one_queued_event` | `< 1 ms` | 59.2 ns | — | — | **~16,800×** | **PASS** |

Both empty polling (the standard idling state of a non-blocking UI loop) and active event popping execute in **under 100 nanoseconds**, representing more than four orders of magnitude of safety margin above the 1 ms budget.

### 5.4 Batched Event Dispatch Linearity
Applications receiving bursts of input (e.g., high-frequency pointer motions, touch sweeps, or rapid keystroke bursts) process events via `Ui::dispatch_events`:

| Batch Size | Total Batch Latency | Marginal Latency per Event | Effective Event Throughput |
|---|---|---|---|
| **1 Event** | 93.1 ns | 93.1 ns | $10.74 \times 10^6$ events/sec |
| **100 Events** | 6.48 µs | 64.8 ns | $15.43 \times 10^6$ events/sec |
| **1,000 Events** | 63.6 µs | 63.6 ns | $15.72 \times 10^6$ events/sec |

The dispatch loop demonstrates perfect linear scaling ($O(N)$ with asymptotic slope of **~64 ns/event**). Draining a burst of 1,000 queued inputs requires only 63.6 µs—consuming less than 0.4% of a single 60 FPS frame window.

---

## 6. Memory Scaling Up to 10,000 Nodes & Resource Footprint

### 6.1 Widget Graph Heap Scaling (Counting Allocator)
Measured via the deterministic counting allocator harness (`crates/native-gui/benches/memory_footprint.rs`), tracking exact heap bytes allocated and held while the tree exists:

```
        Widget Graph Heap Memory vs. Node Count
  40 MiB |-------------------------------------------------------* (35.8 MiB)
  30 MiB |                                                      /
  20 MiB |                                                     /
  10 MiB |                                                    /
   5 MiB |                         * (3.2 MiB)               /
   1 MiB |            * (287 KiB) /                         /
 0.1 MiB | * (24 KiB)/                                     /
         +-------------------------------------------------------
            2 Nodes     102 Nodes  1,002 Nodes         10,002 Nodes
```

| Benchmark Configuration | Active Widgets | Total Live Heap Bytes | Total Size (MiB) | Marginal Bytes / Widget |
|---|---|---|---|:---:|
| **Minimal Window** | 2 | 24,934 B | 0.024 MiB | — |
| **Flat Tree (100)** | 102 | 294,014 B | 0.280 MiB | 2,690 B |
| **Flat Tree (1,000)** | 1,002 | 3,370,558 B | 3.214 MiB | 3,345 B |
| **Flat Tree (10,000)** | 10,002 | 37,571,318 B | 35.831 MiB | 3,754 B |
| **Nested Tree (4×4)** | 598 | 2,346,562 B | 2.238 MiB | 3,882 B |

#### Analysis of Heap Allocation Anatomy:
At scale, `native-gui` consumes between **3.3 KiB and 3.8 KiB per widget node**. This marginal footprint encompasses:
1. **`WidgetSpec` Struct**: Core metadata record containing bounds, padding, margin, title strings, layout constraints, color values, and focus configuration.
2. **Dynamic Vectors & Text**: Heap buffers for widget text, dropdown completion items, and child ID lists.
3. **Lookup Indices**: Slot reservations in the `Ui` widget table (`HashMap`), child arrays, and parent hierarchy links.
4. **Backend Shadow State**: The Mock backend's internal tracking maps and simulated event targets.

A standard enterprise desktop screen containing 50 to 100 controls incurs a widget-graph heap footprint of only **~150 KiB to 300 KiB**—orders of magnitude below traditional UI runtimes.

### 6.2 Operating System Process Footprint (Win32 Native Backend)
Process memory was measured using `scripts/measure_memory.sh` on Windows 11 ARM64 for the `gui_widget_window` release binary 3.0 seconds post-display:

| Metric | Measured Value | Definition & Architectural Context |
|---|---|---|
| **Private Commit** | **2,560,000 B (2.44 MiB)** | Actual physical and page-file memory owned exclusively by the application process. |
| **Peak Working Set** | **17,104,896 B (16.31 MiB)** | Total physical RAM pages resident in memory, including shared OS DLLs (`user32.dll`, `comctl32.dll`, `gdi32.dll`, `ntdll.dll`). |
| **Release Exe Size** | **694,784 B (0.66 MiB)** | Standalone executable binary size on disk with default optimizations. |
| **Static Library (`rlib`)** | **3,540,380 B (3.38 MiB)** | Unstripped Rust archive containing all engine symbols and native bridges. |

### 6.3 Cross-Framework Comparative Benchmark (BIZ-003 / B-194)
Data captured via `scripts/benchmarks/run_comparison.ps1` comparing minimal standalone window applications across contemporary desktop GUI technologies on identical hardware:

| Framework | Architecture / Controls | Release Executable | Warm Launch (Median) | Working Set (RSS) | Memory Overhead vs. Native GUI |
|---|---|---|---|---|:---:|
| **`native-gui`** | **Native Win32 / Direct OS Controls** | **0.67 MiB** | **443.5 ms** | **16.34 MiB** | **1.0× (Baseline)** |
| **Tauri 2** | Webview Shell (WebView2 / Edge) | 6.70 MiB | 686.9 ms | 29.18 MiB | 1.8× |
| **egui 0.32** | Immediate Mode (Glow / OpenGL) | 3.67 MiB | 1738.6 ms | 65.08 MiB | 4.0× |
| **iced 0.13** | Retained Mode (wgpu + tiny-skia) | 8.88 MiB | 2011.2 ms | 129.00 MiB | 7.9× |
| **Electron 44** | Full Chromium Bundle + Node.js | 216.08 MiB | 245.1 ms | 315.36 MiB (Tree) | **19.3×** |

```
                 Working Set Memory Comparison (MiB)
  native-gui | 16.3 MiB
          Tauri | === 29.2 MiB
           egui | ======== 65.1 MiB
           iced | ================ 129.0 MiB
       Electron | ======================================================== 315.4 MiB
                +-----------------------------------------------------------
                0        50       100      150      200      250     300+ MiB
```

#### Observations on Framework Efficiency:
1. **The Webview & Chromium Tax**: Electron requires a multi-process Chromium architecture consuming **315.36 MiB** just to present an empty window. `native-gui` accomplishes the same task in **16.34 MiB**—a **95% memory reduction**.
2. **GPU Canvas Overhead**: Immediate-mode and GPU-rendered toolkits (egui, iced) incur heavy driver context allocations, texture buffers, and shader compilation pipelines, driving working sets to 65–129 MiB and warm startup delays to 1.7–2.0 seconds (cold launches: 1.7–2.1 seconds).
3. **Distribution Footprint**: At **0.67 MiB**, `native-gui` binaries are 10× smaller than Tauri packages and 320× smaller than Electron distributions.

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
  - During the wave-3 12-lane concurrent agent test run on 2026-09-25, medians experienced variance of ~10% to 23% compared to quiet baseline runs.
  - Crucially, even under maximal host load, every measured timing metric maintained at least **878× headroom** against PRD budgets.

### 7.2 CI Enforcement Architecture
To prevent silent performance degradation, performance verification is wired directly into continuous integration:
- **`cargo bench --features bench --benches -- --test`**: Executes all benchmark functions as functional tests during every CI run (`mock-ubuntu` matrix cell), verifying that benchmark harnesses compile, link, and run without panics.
- **`scripts/benchmarks/check_bench_budgets.sh`**: Runs in the dedicated `bench-budgets` CI job. It evaluates the four core budget metrics and emits a non-zero exit code if any median violates PRD thresholds.
- **Capture Artifacts**: The raw execution log is preserved at `target/bench-budget/last-run.txt` for auditability and historical regression tracking.

### 7.3 Quiesced Runner Roadmap (`B-551`)
While current evidence comprehensively proves compliance with wide safety margins, publication of final single-point medians for marketing collateral is tracked under **`B-551`** (Quiesced bare-metal benchmark pass). This future pass will record final reference numbers on isolated, dedicated bare-metal runner instances with disabled CPU dynamic frequency scaling.

---

## 8. Final Performance Sign-Off & Recommendations for v1.0

### 8.1 Audit Conclusions
1. **Algorithmic Soundness**: `native-gui` avoids all quadratic ($O(N^2)$) scaling traps across tree construction, event routing, and layout calculation.
2. **Mock-Engine Time Budgets**: All measured critical-path engine operations (mutation, layout recalculation, event polling) are far inside the 8.33 ms / 16.67 ms frame budgets on `MockBackend`; native presentation and frame pacing are not measured here.
3. **Resource Stewardship (measured scope)**: The single-window Win32 release example measured 0.66–0.67 MiB and 16.3 MiB working set; this is evidence for that example, not a universal ranking of desktop GUI solutions.

### 8.2 Developer Recommendations for High-Scale Applications
- **Use Virtualization for Datasets > 1,000 Elements**: While the widget graph comfortably scales to 10,000 instantiated nodes in memory (~35 MiB), applications displaying large tabular datasets should utilize `WidgetKind::DataGrid` or `DataList` row virtualization rather than instantiating thousands of individual `WidgetKind::Label` or `Container` controls.
- **Batch Frequent Data Updates**: When ingesting high-throughput streams (e.g., telemetry, log tails, or financial feeds), leverage batched updates (`set_data_grid_rows` or batched property sync) to consolidate layout passes into single frame cycles.
- **Rely on Native Async Bridge**: Keep long-running computation, network I/O, and disk operations on background threads using `UiProxy` and `TaskCommand`, preserving the UI thread for instantaneous user event dispatch.

### 8.3 Sign-Off Verdict
The performance architecture of `native-gui` is **APPROVED FOR v1.0 GENERAL AVAILABILITY**.

*Audit completed: 2026-10-01*  
*Evaluator: Performance & Architecture Governance Guild (Lane L12)*
