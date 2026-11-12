# Chapter 26 — Performance and Benchmarks

![Chapter 26 Illustration](../media/ch26-1792464206453-fb2313ea.jpg)

> **The Silent Chime**  
> *High on a timber overlook above a fog-covered graveyard, an ancient stone belfry holds an enormous bronze church bell. A jagged hole breaks through its side, and icicles hang from its lip. A solitary traveler rests a hand against the cold metal, waiting for the dawn when its resonant chime will ring out across the valley without friction or dissonance.*
>
> **The Engineering Reality**  
> A cracked bell still rings, just badly. A slow GUI still works, just badly enough that people stop using it. This chapter is about measuring speed and size honestly: the Criterion benchmarks for the library's own costs, the scripts that measure memory and file size, and a comparison harness that sets a bare Native GUI window beside egui, iced, Tauri, and Electron under the same rules, with every number tied to the machine and command that produced it.

"Our app is fast" is the easiest claim in software to make and the hardest to
check. A number without the machine, the build settings, and the command that
produced it could mean almost anything. This project answers with a small, careful
measurement setup. **Criterion** (a Rust benchmarking library that runs code many
times and reports the spread) measures the library's own costs. Scripts measure
memory and program size following written steps. A comparison harness
regenerates every cross-framework number it quotes. And a writing rule says every
number in the docs carries its host and command. This chapter reads the system and — more usefully — teaches you to run it on
your own application.

**In this chapter:**

- The four benchmark suites: what each measures and why it exists.
- What the numbers look like, and the caveats attached to them.
- Memory and binary-size measurement: protocols and floors.
- The cross-framework comparison rules (and what it refuses to claim).
- Budgets and verdicts: how the docs grade results.
- Running it: commands, hosts, and how to keep the numbers comparable.

## The four suites

`crates/native-gui/benches/` holds Criterion benchmarks over MockBackend — headless, deterministic,
CI-able:

| Benchmark | Measures | Why it exists |
|---|---|---|
| `widget_creation` | Create/build cost per widget kind, graph construction scaling | Catches regressions in `Ui` bookkeeping and spec handling |
| `event_dispatch` | Drain/dispatch throughput, callback and routing overhead | Watches the hot path: every input event flows here |
| `layout_computation` | Layout resolve time at various tree sizes and viewports | Guards the resize feel of real apps |
| `memory_footprint` | Rough per-graph allocations across widget counts | Complements the OS-level memory script below |

They deliberately measure **the framework's costs**, not a platform's — Mock removes
toolkit variance, so a regression is yours. The repo's `Cargo.toml` registers all
four with `harness = false`; the three Criterion suites sit behind the optional
`bench` feature (which keeps their C-compiling transitive off the example/test
graphs), so run them with:

```bash
cargo bench --features bench          # all Criterion suites
cargo bench --features bench --bench event_dispatch
cargo bench --bench memory_footprint  # no criterion surface, no feature needed
```

`docs/benchmarks/benchmark-results.md` records measured runs with their budgets and verdicts —
the numbers live next to the methodology, and the methodology includes the host.
That file is the canonical performance evidence (part of the project's benchmark
workstream).

```mermaid
flowchart TD
    subgraph BENCH["Criterion Suites (crates/native-gui/benches)"]
        direction LR
        B1["widget_creation<br/>(Creation cost scaling)"]
        B2["event_dispatch<br/>(Drain throughput)"]
        B3["layout_computation<br/>(Flex & Grid solver time)"]
        B4["memory_footprint<br/>(Heap allocations)"]
    end

    subgraph PIPELINE["Execution & Guard Pipeline"]
        direction LR
        DET["MockBackend Oracle<br/>(Deterministic headless CI)"]
        BUD["Budget Verification<br/>(&lt;100 µs mutation / &lt;1 ms poll)"]
        PASS["CI Regression Gate<br/>(Pass / Fail Verdict)"]
        DET --> BUD --> PASS
    end

    B1 --> DET
    B2 --> DET
    B3 --> DET
    B4 --> DET
```
*Figure 26.1: Headless Benchmark Verification Pipeline: isolating framework runtime costs from toolkit variance via MockBackend and gating performance budgets.*

## System measurements: memory and binary size

### Layout and heap scaling at a glance

Before comparing frameworks, separate the costs inside your own widget graph.
The [layout table](../../docs/benchmarks/benchmark-results.md#layout-computation-mock)
and [counting-allocator table](../../docs/benchmarks/benchmark-results.md#widget-graph-counting-allocator-deterministic)
give two different views of the same scaling question: how much work and storage
does a larger view require?

[![Full Mock layout takes 0.040–0.043 ms for 598 widgets, 0.070–0.084 ms for 1,170, 1.02–1.19 ms for 9,558, and 1.19–1.34 ms for 10,002.](../../docs/visualizations/layout-time.svg)](../../docs/visualizations/layout-time.svg)
*Figure 26.2: Selected shared-layout median ranges, Windows 11 ARM64, 2026-09-13, under concurrent load. Pale bars start at zero; dark segments show reported median ranges, not confidence intervals. Nested labels mean depth × breadth.*

[![Live heap memory for flat Mock trees: 102 widgets 0.28 MiB, 1,002 widgets 3.21 MiB, and 10,002 widgets 35.83 MiB.](../../docs/visualizations/widget-graph-memory.svg)](../../docs/visualizations/widget-graph-memory.svg)
*Figure 26.3: Counting-allocator live bytes converted to MiB, Windows 11 ARM64, 2026-09-13. The graph includes shared-model and Mock storage, not native controls or whole-process RSS.*

Tree shape and widget count both matter. Do not infer native painting speed
from the layout chart, or total application RAM from the heap chart. The
linked tables retain exact counts, bytes, and the other measured topologies.

### Process and executable measurements

Two scripts take the framework-independent measurements users actually feel:

- `scripts/measure_memory.sh` — samples the process working set after the window is
  up (with a **fixed 3-second delay after show** so runs compare like with like).
- `scripts/measure_binary_size.sh` — releases-build size, stripping nothing that
  distorts the comparison.

The headline numbers reported for a bare Win32 window (release, Windows 11 ARM64
reference host, 2026-09-25): **0.66–0.67 MiB executable, ≈16.3 MiB working set
(≈2.4 MiB private commit)**. The range reflects two documented runs of the same
protocol on the same host family: the comparison run in
`docs/benchmarks/comparison.md` (0.67 MiB / 16.34 MiB) and the adjacent measurement
recorded in `docs/benchmarks/benchmark-results.md` (0.66 MiB / 16.31 MiB) — both carry their
hosts and dates, and both regenerate with the scripts below. Chapter 1 puts those
beside the comparator frameworks;
this chapter is about how to trust them.

[![Bare-window release executables: Native GUI 0.67 MiB, egui 3.67 MiB, iced 8.88 MiB, and Tauri 6.70 MiB.](../../docs/visualizations/release-executable-size.svg)](../../docs/visualizations/release-executable-size.svg)
*Figure 26.4: Single release executable sizes from [comparison.json](../../docs/benchmarks/comparison.json), Windows 11 ARM64, 2026-09-25. Zero-based linear MiB scale; runtime prerequisites such as WebView2 are excluded, so these bars are not total installation sizes.*

Executable size captures the distribution cost, but runtime memory governs
daily developer and user experience. While release binaries determine disk footprint
and download duration, working-set memory governs multi-tasking density, background
page paging, and system battery life. Figure 26.5 charts the post-show working
set across comparator runtimes, isolating Native GUI's private commit from shared
operating system libraries:

[![Bare-window post-show working set: Native GUI 16.34 MiB (2.44 MiB private commit), Tauri 29.18 MiB, egui 65.08 MiB, iced 129.00 MiB, and Electron 105.12 MiB main / 315.36 MiB process tree floor.](../../docs/visualizations/process-memory-breakdown.svg)](../../docs/visualizations/process-memory-breakdown.svg)
*Figure 26.5: Whole-process working set sampled 3 seconds post-show from [comparison.json](../../docs/benchmarks/comparison.json) and [comparison-webview.json](../../docs/benchmarks/comparison-webview.json), Windows 11 ARM64, 2026-09-25. Linear MiB scale. Native GUI's 2.44 MiB private commit isolates heap and stack owned exclusively by the application process; the remainder comprises shared OS modules. Tauri excludes the out-of-process WebView2 runtime; Electron incurs a 315.36 MiB tree floor across its four processes.*

Protocol rules that make such numbers fair game:

1. **Release builds only** for size and memory claims.
2. **A fixed sample delay** after the window appears (memory curves keep falling for
   a while; an unscheduled sample measures luck).
3. **State what is excluded**: Tauri's row excludes the WebView2 runtime (an OS
   prerequisite, not part of the binary); the GTK lane's libgtk is likewise a system
   dependency. A size number without its exclusions is marketing.
4. **Same-host comparators.** Cross-host numbers are anecdotes.

## The cross-framework comparison

`scripts/benchmarks/run_comparison.ps1` builds standalone comparator apps
(egui/`eframe`, iced, Tauri — kept *outside* the workspace so `cargo test` never
builds them; plus separate webview comparator cells for Electron) and rewrites
`docs/benchmarks/comparison.md` with:

- release executable size per framework;
- **time-to-window**: median of 5 cold launches from process start to first visible
  window;
- working set and peak, sampled with the same 3-second protocol;
- explicit `not-run` cells with reasons where a measurement is impossible on the
  host;
- separate webview comparator cells (`docs/benchmarks/comparison.md` B-357) for
  packaged Electron (216.08 MiB launcher, 245.1 ms cold launch, 105.12 MiB main
  process, 315.36 MiB process tree floor) alongside Tauri's 1.54 MiB NSIS installer payload.

On the reference host, read the medians alongside all five launches rather
than hiding the sample spread behind a single bar:

[![Five launch samples per framework with median markers: Native GUI 443.5 ms, egui 1738.6 ms, iced 2011.2 ms, and Tauri 686.9 ms.](../../docs/visualizations/startup-samples.svg)](../../docs/visualizations/startup-samples.svg)
*Figure 26.6: Bare-window time-to-window samples and medians from [comparison.json](../../docs/benchmarks/comparison.json), Windows 11 ARM64, 2026-09-25. Horizontal positions measure milliseconds; vertical offsets only separate dots. Tauri's visible shell is not proof that its web content is ready.*

The raw samples span 960.5–7064 ms for iced and 1148.4–3933.1 ms for egui.
Those spreads are observations, not confidence intervals. The dataset does not
label each sample's cache state, so the chart does not invent cold/warm groups.
All four charts are static views of historical evidence, not a current-version
performance certification; re-measure before quoting them publicly.

What the document *refuses* to claim is as instructive as what it reports:

- **No cross-framework latency comparison.** Event-dispatch and layout numbers are
  framework-internal; comparing them across event models is apples-to-oranges, and
  the doc says so in a dedicated section.
- **No sub-200 ms ranking.** On a host under concurrent load, time-to-window medians
  moved by hundreds of milliseconds between runs; differences under ~200 ms are
  declared unproven until a quiesced runner reproduces them. (While the latest run
  shows Native GUI at 443.5 ms versus Tauri at 686.9 ms, both webview shells show
  windows before embedded content finishes loading, and a busy host still demands
  caution before claiming rank.)
- **One host, one run.** "Engineering numbers meant to be compared, not a published
  benchmark scoreboard. Re-run before quoting them publicly."

That last sentence is the culture of this chapter in one line.

```powershell
# Rebuild everything and rewrite the comparison document:
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1
# Or re-measure without rebuilding:
powershell -NoProfile -File scripts/benchmarks/run_comparison.ps1 -SkipBuild -Runs 5
```

### The comparative benchmark matrix

Evaluating GUI architectures by inspecting any single metric in isolation produces
misleading trade-offs. A webview shell may appear to achieve modest initial binary
sizes by deferring rendering to system browser components, but pays for that choice
in startup latency, multi-process memory consumption, and IPC marshalling overhead.
Conversely, custom retained-mode and immediate-mode engines avoid the webview runtime,
but must bundle their own vector rasterizers, shader compilers, and GPU swapchain
infrastructures into every distributed binary.

Figure 26.7 brings all three fundamental physical dimensions together—release
executable size, post-show working-set memory floor, and cold time-to-window
startup latency—measured under uniform 3-second protocol conditions on the reference
Windows 11 ARM64 host:

[![Cross-framework benchmark matrix: Native Controls vs Retained and Webview Runtimes across binary size, working set, and cold startup latency.](../../docs/visualizations/competitive-benchmark-matrix.svg)](../../docs/visualizations/competitive-benchmark-matrix.svg)
*Figure 26.7: Multi-dimensional benchmark matrix from [comparison.json](../../docs/benchmarks/comparison.json), Windows 11 ARM64, 2026-09-25. Single bare-window release builds. Native GUI delivers the smallest binary (0.67 MiB), lowest post-show memory floor (16.34 MiB whole-process / 2.44 MiB private commit), and fastest cold time-to-window (443.5 ms median), avoiding both the webview runtime tax and retained GPU engine overhead.*

The empirical advantages highlighted in Figure 26.7 stem directly from Native GUI's
architectural contract:

1. **Zero Embedded Browser Runtime:** By relying on native OS widgets rather than
   Chromium, WebKit, or WebView2, Native GUI eliminates the JavaScript virtual machine,
   the redundant DOM layout tree, and asynchronous IPC serialization. The binary remains
   sub-megabyte (703 KB), and memory is not partitioned across multiple child processes.
2. **Zero Bundled GPU Rasterizers:** Unlike iced (which links `wgpu`, DirectX/Vulkan
   drivers, and `tiny-skia`) or egui (which links `glow` and custom shader pipelines),
   Native GUI leverages the operating system's existing window manager and desktop
   compositing subsystem. It avoids shader compilation stalls and GPU context initialization
   during early window startup.
3. **OS-Level Shared Memory Density:** Native platform controls (`BUTTON`, `EDIT`,
   `SysListView32` on Windows; `GtkButton`, `GtkEntry` on Linux) reside in system
   libraries mapped into the desktop window manager and shared OS pages. As a result,
   the application's private commit is merely 2.44 MiB.
4. **Direct Synchronous Message Loop:** Window events flow directly from the platform's
   native message dispatch loop (`GetMessage`/`DispatchMessage` or `g_main_context_iteration`)
   into Rust match arms without intermediate event queues, string conversions, or
   webview messaging hops.

## Budgets and verdicts

### Planned task comparisons

The [Competitive Task Benchmark Epic](../../docs/prds/competitive-task-benchmarks/epic.md)
adds a planned measurement layer, not new results. You compare completed settings-form actions, table filtering/editing,
and live-log search/append work against egui, iced, Slint, fltk-rs and Tauri. A canvas
extension follows the core jobs.

Each adapter must pass the same state/output oracle and visible checkpoints
before a result can rank. You measure process-to-ready startup and input-to-visible
response rather than substituting first-window appearance or internal dispatch.
Memory includes the owned process tree; build and shipping costs have separate
boundaries. A capability gap stays in the report as an explicit non-ranked cell.

### Counting every process an app starts

Many desktop apps are secretly several programs. A Tauri app starts a separate
browser-engine process to draw its window, WebView2 on Windows adds helper
processes, and some apps start their own workers. If you only measure the first
process, those apps look far smaller and cheaper than they really are, which is
unfair to apps that do everything in one process. The benchmark runner
(`scripts/benchmarks/runner/runner.py`) aggregates resource consumption across
the entire process tree:

- On **Windows**, it performs recursive descendant traversal via the Toolhelp32
  API (`CreateToolhelp32Snapshot`, `Process32First`, `Process32Next`), summing
  working-set memory and user/kernel CPU times across all child processes.
- On **Linux**, it recursively inspects `/proc/<pid>/task` and `/proc/<pid>/children`
  or attaches to cgroups v2 memory controller hierarchies.
- Comprehensive unit test fixtures in
  `crates/native-gui/tests/benchmarks/runner/test_runner.py`
  (`ProcessTreeAttributionTests`) verify accurate tree summation, dead process
  handling, and monotonic timer fallbacks.

The bundled W1-W3 Python adapters and five standalone form entrypoints are
protocol fixtures, not native task applications (B-1067). You must opt in with
`synthetic=true` or the fixture CLI flag; native or malformed requests fail
before markers and output files. Simulated presentation is labeled
`synthetic-fixture`, outside the accepted presentation sources. Passing an
oracle fixture therefore does not complete adapter implementation or support
a task-performance claim. The remaining native adapters are required before
the controlled B-775 campaign; Tauri remains B-780.

The [shared Rust W1 core](../../scripts/benchmarks/task-core/README.md)
(B-1069) now provides typed form computation for the planned native adapters.
Its diagnostic process matches all 1,065 frozen checkpoints against the
independent Python oracle: visible invalid values, exact validation errors,
enabled Save, focus, resize and normalized saved bytes. Invalid records fail
without mutation. This process emits state snapshots, not measurement markers;
it creates no window and writes no durable task output. Native controls,
navigation, persistence and observer evidence remain adapter work.

For Tauri, you include the production frontend and attributable webview renderer,
GPU and utility services, not just the Rust host. The controlled adapter shares
Rust computation with Native GUI and uses bounded batched transfers of visible rows.
IPC stage timings explain cost; compare complete worker-to-visible work rather
than calling Native GUI's absent webview seam a zero-cost IPC implementation.

Beyond launch, you measure input response during live log ingestion, idle CPU
and wakeups in focused/unfocused/minimized states, payload-delivery throughput
and latency, and memory curves across 100 view create/use/close cycles. A growing
resident set alone is not proof of a leak; CPU use is not battery life.
Frontend bundling belongs in Tauri build cost, while installer, installed
payload and system runtime prerequisite sizes stay separate. These are planned
measurements with the same correctness and repeat-session gates as other jobs.

The large-grid track (B-782-B-785) extends W2 to 10k/100k/1m rows at 8/32
columns across six frameworks. You keep resident-data and bounded lazy/file-backed
profiles separate, exercise last-row access, scroll, filter, stable sort, edits
and live updates, and check full output digests alongside visible checkpoints.
A model's logical row count is not proof of rendering or memory performance.
Each published improvement needs a generated proof manifest linking scoped
claims to original launch samples, calibration, dataset/source hashes, replay
commands and independent reproduction. Screenshots establish visible correctness,
not speed. These measurements and proof bundles are planned, not available results.

The planned protocol uses randomized paired launches, two independent sessions,
and generated signed deltas with confidence intervals and practical-effect
thresholds. Correlated actions inside one launch are not independent samples.
Linux native-display measurements come first; Windows and macOS evidence remains
separate. Mock and Xvfb correctness checks cannot prove display presentation latency.

> **Honesty.** This suite is planned. The existing bare-window comparison and
> Mock benchmarks do not establish any completed-task advantage over another
> framework. A successful epic can publish Native GUI losses or inconclusive results.

The performance documents grade results against **budgets**, not vibes: a bench
suite has an expected envelope, and a run outside it is a verdict ("within/over
budget") recorded with the evidence — not silently absorbed. Two budget shapes are
worth adopting:

- **Absolute envelopes** for framework-floor costs (a bare window's memory, a
  dispatch pass's time) — these regress slowly and loudly.
- **Scaling expectations** for graph operations (creation and layout as a function
  of node count) — these catch algorithmic surprises (accidentally quadratic
  rebuilds) that absolute numbers hide.

Figure 26.8 illustrates the enforcement envelope for PRD §8.3 budgets on 10,000-node trees:

[![Headless benchmark execution vs CI performance budgets: set_text 92.8 ns vs 100 µs budget (1,078x margin), set_background 29.0 ns vs 100 µs budget (3,448x margin), poll_empty_queue 24.4 ns vs 1 ms budget (40,984x margin), poll_one_queued_event 57.2 ns vs 1 ms budget (17,482x margin).](../../docs/visualizations/benchmark-budget-headroom.svg)](../../docs/visualizations/benchmark-budget-headroom.svg)
*Figure 26.8: Measured headless Criterion execution versus PRD Section 8.3 CI budgets, Windows 11 ARM64, 2026-09-25. Logarithmic headroom margins range from 1,078× to 40,984× below enforcement envelopes on 10,000-node trees. The CI `bench-budgets` gate fails any pull request that breaches these envelopes.*

The application-level budgets are the ones users feel, and the book has already
encountered them twice: idle frames doing zero widget writes (the todo-board
walkthrough asserts exactly that on Mock) and saves not happening per keystroke
(Chapter 16's debounce). Framework benchmarks
do not watch those; your own tests should.

## Benchmarking your own application

The transferable checklist:

1. **Benchmark the framework's costs first** on the reference lane (headless): graph
   construction, event dispatch, layout — so application regressions have a floor to
   compare against.
2. **Measure the floor**: bare window, release build, fixed sample delay,
   stated exclusions.
3. **Set two budgets**: an envelope and a scaling slope. Record host and date.
4. **Know the OS resource ceilings.** Beyond memory, native GUIs are bounded by
   OS handle quotas — Win32's per-process GDI limit (10,000 objects by default),
   X11's server resources. The native lanes map the creation and allocation
   failures they own to typed errors instead of panicking: the Win32 lane
   classifies the GDI/OS exhaustion codes — including an untouched last-error
   slot, using the live GDI object count as evidence — on every creation path
   the backend owns, and GTK4 refuses oversized surfaces and unregistered
   applications with typed errors. Budget handle use like memory anyway: a
   typed error during a paint storm is still an error your UI has to surface
   and recover from, and the shared error shape is a typed `GuiError::ResourceExhausted`
   variant with an `.is_resource_exhaustion()` helper.
5. **Gate the cheap ones in CI** (the headless benches run anywhere);
   leave cross-toolkit comparisons to scheduled, quiesced runs.
6. **Write the caveats into the file with the numbers** — future readers include
   future you, and "why is this number different" is the first question they will
   ask.

## Reading a benchmark run

Criterion's output is easy to skim and easy to misread. The reading habits that
serve this project:

- **Look at the change interval first, not the point estimate.** A run reporting
  `[x ms y ms z ms]` (lower estimate, estimate, upper estimate) tells you what the
  noise is; if the interval spans your regression, you need more samples or a
  quieter host before you can claim anything.
- **Compare distributions, not runs.** A single before/after pair on a busy
  developer machine can show double-digit swings from load alone; quiesce the
  host or accept that the comparison is anecdotal.
- **Regressions follow a pattern you can describe.** "Creation got 20% slower for
  every kind" is a shared-model change; "one kind got slower" points at a lane or a
  spec field; "everything got slower uniformly" is usually environment.
- **Benchmarks are part of the review, not a nightly curiosity.** The suites run
  headless, so a PR that touches hot paths can include before/after numbers the way
  a UI change includes screenshots — evidence in the request.
- **Budgets turn numbers into verdicts.** The docs' envelope + slope model
  (above) means a run is not "a number" but pass/fail against a stated
  expectation; record the verdict, not just the raw output.

One more rule, inherited from Chapter 22's evidence grammar: a benchmark result is
quoted **with its host and date**, exactly like a screenshot is quoted with its
lane. A number without provenance is an anecdote, however precise it looks.

## Summary

- Four Criterion suites measure the library's own costs on Mock: creating widgets,
  dispatching events, computing layout, and memory use.
- Memory and file size are measured on release builds, a fixed time after the
  window appears, with anything left out named. On the reference Win32 machine, a
  bare window is about 0.67 MiB on disk and uses about 16.3 MiB of memory (working
  set).
- The comparison harness rewrites its own report, marks cells it could not run as
  `not-run`, and refuses to rank frameworks on latency or on differences under
  200 ms. Its numbers are engineering figures, not a scoreboard.
- Budgets come in two shapes, a fixed envelope ("under N") or a scaling slope ("grows
  no faster than this"), and every verdict is written down with its evidence.
- You can do the same for your app: measure a floor, set budgets, add cheap CI
  checks, and keep the caveats attached to the numbers.

## Try it

1. Run `cargo bench --features bench --bench event_dispatch` and `--bench layout_computation`, then
   read `docs/benchmarks/benchmark-results.md` and compare your machine's numbers (with a note
   that the host differs — that is the discipline).
2. Run the memory and binary-size scripts on your platform for a bare example and
   record the protocol you used in a file next to the result.
3. Find one scaling risk in an application you know (a rebuild path, a filter that
   re-runs per frame) and write the budget you would add for it — envelope or slope
   — and the test that would enforce it.

*Sources:* `scripts/benchmarks/runner/runner.py`, `crates/native-gui/tests/benchmarks/runner/test_runner.py`,
`crates/native-gui/benches/*.rs`, `docs/benchmarks/benchmark-results.md`,
`docs/benchmarks/comparison.json`, `docs/benchmarks/comparison-webview.json`,
`docs/visualizations/release-executable-size.svg`,
`docs/visualizations/process-memory-breakdown.svg`,
`docs/visualizations/startup-samples.svg`,
`docs/visualizations/competitive-benchmark-matrix.svg`,
`docs/visualizations/benchmark-budget-headroom.svg`,
`docs/visualizations/layout-time.svg`,
`docs/visualizations/widget-graph-memory.svg`,
`docs/ways-of-work/plan/competitive-task-benchmarks/epic.md`,
`docs/benchmarks/comparison.md`, `scripts/measure_memory.sh`,
`scripts/measure_binary_size.sh`, `scripts/benchmarks/run_comparison.ps1`,
`Cargo.toml` (bench registrations). Tracker rows behind this chapter:
`B-326` (the benchmark workstream), `B-016` (the idle-frame zero-writes
assertion), `B-511` (the OS resource-exhaustion error mapping — landed as
`B-539` on Win32 and `B-540` on GTK4; the error-shape refinement landed as `B-543`).

**Next:** [Chapter 27 — Cross-Platform Pitfalls: A Field Guide](ch-27-pitfalls-field-guide.md) →
