# Epic: Competitive Task Benchmarks for Rust Desktop GUIs

- **Epic ID:** BENCH; planning tracker B-769, implementation B-770-B-778.
- **Scope amendment:** B-779; required Tauri implementation B-780/B-781.
- **Large-grid amendment:** B-782; contracts, campaign and proof bundles B-783-B-785.
- **Date:** 2026-10-03.
- **Status:** Planned. This PRD defines measurement requirements, not measured
  results or a claim that native-gui outperforms another library.
- **Decision:** Which Rust GUI library completes a particular desktop job with
  the best latency, resource cost, and delivery cost on a specified host?
- **Owner:** Maintainer approves workload contracts and publication; benchmark
  contributors implement adapters; a reviewer other than the adapter author
  checks equivalence before a scored run.

## 1. Epic Name

**Competitive Task Benchmarks: Native GUI versus Rust GUI alternatives doing equivalent
application work.**

This is a measurement/product epic, not a market-share or moat analysis. No
competitor advantage, adoption ranking, or strategic score is inferred from
marketing material. Framework selection below is a proposed evaluation scope,
subject to version, licensing, and task-feasibility review in BENCH-001.

## 2. Goal

### Problem

The existing [framework comparison](../../benchmarks/comparison.md) measures
bare windows, not completed application jobs. It reports one Windows ARM64 host
with five launches, concurrent-load caveats, and no cross-framework interaction
latency claim. The [engine benchmarks](../../benchmarks/benchmark-results.md)
isolate native-gui's Mock graph operations and cannot establish native application
response time against another library. Developers need measured, reproducible
deltas for the tasks they actually ship, not framework-floor numbers extrapolated
into application performance.

### Solution

Build equivalent small applications in Native GUI and selected Rust GUI libraries.
Replay frozen user-action traces against real GUI controls, verify the resulting
state and visible output, and measure the same externally meaningful endpoints.
Generate task-by-task KPI comparisons from immutable raw data, including negative
deltas, inconclusive results, failures, and unsupported cells.

### Impact

Deliver an auditable selection tool and a regression baseline. Success means
credible coverage and reproducibility, **not a minimum percentage advantage for Native GUI**. Use results to prioritize actual native-gui bottlenecks and scope any public
performance claim to its workload, version, renderer, platform, host, and date.

## 3. User Personas

- **Application evaluator:** chooses a GUI for a settings tool, data browser,
  operational dashboard, or canvas application using measured task tradeoffs.
- **Rust application developer:** reproduces a scenario, substitutes their own
  dataset, and distinguishes framework cost from shared application computation.
- **native-gui maintainer:** finds regressions and improvement opportunities, including
  workloads where another library performs better.
- **External reviewer:** audits implementations, exclusions, sampling, and raw
  evidence without trusting a hand-authored scoreboard.
- **Documentation author:** quotes scoped results only after publication gates.

## 4. High-Level User Journeys

1. Select a job, dataset scale, OS, and renderer; see tested versions and
   capability gaps before reading rankings.
2. Inspect the frozen scenario and oracle: input actions, visible checkpoints,
   final state, and included/excluded work.
3. Build pinned standalone adapters and run the correctness suite first.
4. On an isolated display host, run randomized paired measurement blocks and
   receive raw samples, host metadata, and explicit failed/censored runs.
5. Generate a report showing absolute values, signed deltas, confidence
   intervals, meaningful-effect verdicts, and reproduction commands.
6. Repeat on a second session before quoting a result; retain wins, losses,
   and ties. Cross-OS evidence remains separate, never merged into a winner.

## 5. Business Requirements

### Functional requirements

#### BENCH-FR-01: Comparison set and version selection

| Candidate | Role in the proposed suite | Admission requirement |
|---|---|---|
| native-gui | Reference application on GTK4, Win32, or Cocoa | Native feature explicitly enabled; Mock never enters native rankings |
| egui via eframe | Rust immediate-mode alternative | Pin egui/eframe and an explicit supported renderer |
| iced | Rust application-framework alternative | Pin crate version, renderer, backend features, and fallback behavior |
| Slint | Declarative GUI alternative | Pin runtime/compiler/backend; disclose license and redistribution requirements |
| fltk-rs | Rust toolkit-binding alternative | Pin bindings and underlying FLTK version/build configuration |
| Tauri | Rust host with a production webview frontend | Pin Tauri/CLI/plugins, frontend lockfile and actual system webview version; use local bundled assets, no dev server |

All six enter the core correctness matrix. Versions are selected by a documented
stable-release rule on the contract-freeze date, not by which release loses to Native GUI; commit Cargo lockfiles and disclose patches. Review current official docs
and licenses at admission; this PRD does not assert all tasks already work in all
six. A missing implementation is `not-implemented`, not `unsupported`.

**Tauri is required, not an optional bare-window comparator.** Electron,
gtk4-rs, and additional renderers are later optional tracks. Existing bare-window
webview comparisons remain historical evidence, separate from this task suite.

#### BENCH-FR-02: Specific equivalent jobs

| ID | Job and fixed workload | Measurable completion / correctness |
|---|---|---|
| W1 | Settings form: 40 fields across text, checkbox, numeric, and choice controls; replay 1,000 edit/toggle/validation actions, keyboard traversal, resize, and Save | Validation messages and enabled state match; focus traversal is checked; saved normalized state hash and visible success marker agree |
| W2 | Data browser: seeded 10,000 and 100,000 rows, 8 columns, fixed viewport; filter, stable sort, scroll, select, edit 100 cells, and export matching rows | Exact row identities/order/count, edited values, and export hash match the oracle; displayed selection and viewport rows match |
| W3 | Live log viewer: seeded 100,000 and 1,000,000 initial lines; append 1,000 lines/s for 60 s in fixed 100-line batches, search, jump, and scroll | Search matches and visible line identities agree; every append is accounted for; bounded retention/backpressure policy and missed deadlines are recorded |
| W4 | Canvas extension: 1,000 and 10,000 seeded 2D primitives; replay 1,000 pan/zoom/hit-test actions at a declared 60 Hz input cadence | Scene/hit-test state matches and viewport updates are visible; presented-frame latency and missed cadence deadlines measured where observable |
| W5 | Worker-to-visible data delivery, required for Native GUI/Tauri: 1 KiB, 64 KiB and 1 MiB UTF-8 payloads at 1 and 10 batches/s for 60 s; fixed viewport, common Rust producer, bounded queues | Sequence/count/content hashes match; displayed viewport/summary agree; accepted-to-visible age, goodput, queue growth and dropped/late batches recorded |
| W6 | View lifecycle, required for Native GUI/Tauri: 100 create/populate/use/close cycles of the same secondary W2 view over a persistent parent; drain pending work and quiesce 5 s per cycle | Same view state/action oracle each cycle, owned resources released, memory trend/plateau and remaining processes reported; supported lifecycle primitive disclosed |

W1-W3 are core; W4 follows core adapter validation. BENCH-001 freezes exact
fixtures, action scripts, window/viewport geometry, output formats, seeds, timeouts,
and memory/disk limits in versioned contracts before timing. The scales above
are workload requirements, not statements of current native-gui capability.
W5/W6 are also required for the Native GUI-versus-Tauri pilot. Their explicit batch
and lifecycle counts override the generic interaction sample target; small
sample tails remain exploratory. Extending W5/W6 to the other libraries is
optional and cannot replace their W1-W3 coverage.

Use identical shared Rust data generation, filter/sort/search algorithms, and
serialization for the controlled track. Keep computation and I/O inside the
same boundaries for all frameworks. A separate idiomatic end-to-end variant can
use framework-specific data models, but must pass the same oracle and never be
merged with the controlled track.

Virtualization, caching, batching, and efficient update APIs are allowed equally
and disclosed. Match visible work and data semantics, not the number of widget
objects. Native appearance/accessibility quality is a separate checklist, not
a performance score; W2's common contract does not require an OS-native table.
An actual capability gap creates an explicit non-ranked cell with evidence and
a remediation link, never a weakened task just for Native GUI.

#### W2-L: Large-data grid performance and proof-point track

W2-L extends W2 rather than replacing it. Test **10,000, 100,000 and 1,000,000
rows**, each at **8 and 32 columns**, on all six frameworks including Tauri.
The million-row/32-column case represents 32 million logical cells, not a
claim that native-gui currently renders or stores them within budget. Ten million rows
is an optional exploratory stress tier after the required matrix, never a
marketing number justified only by a model's reported row count.

Freeze two separate profiles; comparisons must use the same profile:

- **Resident dataset:** identical decoded canonical data is resident before the
  interaction phase in every adapter. Report loading/decoding separately, then
  include canonical storage, ordering indexes, adapter copies, caches, native
  control state and Tauri services in total task memory. Share the same compact
  Rust core representation; do not require every library to allocate a widget
  for every cell or to duplicate the whole dataset in frontend memory.
- **Lazy/file-backed dataset:** identical immutable fixture files and bounded
  caches; common cell access/formatting contract and equal page-cache mode.
  Report logical rows, decoded/resident rows, bytes read and cache capacity.
  This measures access to a large backing store, not all-data-in-RAM performance.
  A synthetic generator variant is diagnostic and cannot replace file I/O.

Use seeded mixed numeric/text/boolean fields, stable row IDs, duplicate sort
keys, Unicode strings, and a frozen mix of short and long values. Disclose
encoded file size, decoded logical data size, string lengths and compressibility.
Fix a 1,200x800 logical-pixel viewport, readable font/row height, column widths,
and overscan/cache policy at contract freeze. Use row virtualization and column
culling where each framework supports them; disclose realized cells and model
access counts, not merely logical dimensions. Do not compare an optimized lazy
native-gui grid with a deliberately unvirtualized DOM table in Tauri.

| Operation | Frozen equivalent work | Primary proof / KPI |
|---|---|---|
| Populate and first usable view | Open fixture, parse/index as specified, install view, acknowledge first action | Open-to-correct-visible/interactive time; data-load and view-install phases; peak memory |
| Sequential scrolling | 1,000 wheel/scroll actions at 60 Hz, fixed displacement through declared row ranges | Input-to-visible p50/p95/p99; presented-frame/deadline misses where observable; CPU/task and realized-cell counts |
| Random access | 1,000 seeded row jumps including first, middle and last rows, plus horizontal column traversal | Jump-to-correct-visible latency; exact displayed IDs/values; no blank/incorrect final-row region |
| Filter | Predeclared predicates with 0%, 1%, 10% and 100% matches | Action-to-correct-visible result including index/view refresh; full match/order hash and count |
| Stable multi-column sort | Ascending/descending keys with deterministic ID tie-breaks | Action-to-visible sorted view; full ordering digest; computation versus binding/presentation phases |
| Edit and commit | 1,000 seeded visible/offscreen edits via user navigation, explicit validation and commit | Keystroke/commit-to-visible latency; updated IDs/values and reopened cell checks; correctness of final export |
| Sustained update | Common worker applies 1,000 cell updates/s in 100-update batches for 60 s while a fixed scroll/probe trace continues | Offered/accepted/applied counts; visible update age, queue depth, dropped/late batches, responsiveness under load |
| Export and close | Stream the entire logical result in fixed order, then close view | Exact export digest/row count, export completion time and retained-memory curve; streaming allowed equally |

The table defines independent scenarios with identical reset state, not one
uncontrolled sequence whose cache effects favor whichever task ran first.
Generation and oracle construction occur outside scored intervals; file load,
filter/sort computation, model updates and output I/O remain inside their named
end-to-end intervals. Instrument diagnostic phases separately without dropping
them from the headline total. Full-table hashing uses a streaming independent
oracle outside measured intervals; the observer validates viewport checkpoints
during the scenario with equal calibrated overhead.

Editing, selection, scrolling and model-change notification must work through
each framework's actual supported UI path. For Native GUI, feasibility review inspects
[`DataGridModel`](../../../crates/native-gui-core/src/widgets.rs),
[`Ui::set_data_grid_model`](../../../crates/native-gui-core/src/ui.rs) and the native backends.
The model exposes row/column counts and cell access; eager `set_data_grid_rows`
copies rows in the shared manager and GTK adapter. GTK's drawing path uses clip
bounds to choose cells, Win32 installs a model and refreshes scrollbars, and Cocoa
reloads a table model. These source facts do **not** establish bounded-memory
million-row behavior, editing parity, correct extent limits, or any speedup.
Audit coordinate/index overflow, last-row reachability, refresh semantics and
editing/selection before scoring. File capability fixes under normal library
parity rules rather than patching benchmark output or silently dropping actions.

Contract freeze sets per-profile RAM/disk quotas, timeout budgets, update-loss
policy and any UI-delay limits before seeing results. If a scale cannot finish,
retain its failed/censored row and stop only its owned run; do not silently
reduce rows or extrapolate smaller-scale throughput. A memory-scaling claim
needs the measured curve at multiple row/column scales and cache settings,
including the same data-storage cost on both sides. Linear/constant-memory
claims are hypotheses until those curves support them.

#### Documentable, verifiable large-grid proof points

Every public improvement claim has a stable claim ID and a generated evidence
manifest that links:

1. **Exact scope:** operation, row/column dimensions, resident/lazy profile,
   viewport, cache/virtualization policy, dataset seed/hash, framework/grid
   component and plugin versions/licenses, renderer and OS/webview versions.
2. **Correctness:** full output/order/edit/export digests and row counts,
   first/middle/last-row visible checkpoints, update sequence accounting and
   failure/censoring records. Record a component-backed grid separately from a
   minimal framework table; name/pin every extra dependency.
3. **Measurement:** original per-launch samples and timings, resource counters,
   observer calibration/resolution, randomized block order, offered load,
   process/service attribution, and two-session confidence/effect verdicts.
4. **Reproduction:** adapter source/lockfile hashes, contract/analysis versions,
   host/toolchain/power/display metadata, exact build/replay/analyze commands,
   immutable artifact hashes and a checksum manifest.
5. **Review/publication:** independent equivalence review, report regeneration,
   a reviewer rebuild and repeat of the prespecified primary comparison,
   claim-ledger link and revalidation date.

Screenshots or short checkpoint recordings show rendered correctness, not
timing proof; raw calibrated observations support latency claims. The analyzer
must regenerate every number and reject missing or mismatched proof links.
Keep all scales, losing results, unsupported cells and failed attempts visible.

The claim shape is: "**On [host/OS/date], for [operation] on [rows x columns,
profile], native-gui [version/backend] measured [value/unit] versus [competitor
version/component/renderer value], a [signed delta/benefit] with [interval],
reproduced in [sessions]; proof [claim ID/bundle].**" Placeholders are not results.
A claimed improvement must pass the epic's practical-effect/statistical gates.
If native-gui loses or cannot complete, publish that outcome and file remediation.
If optimizing native-gui, freeze a baseline commit and publish before/after plus the
same competitor runs; do not attribute dataset/contract/host changes to a code
improvement or withdraw the old result.

W2-L is a required deliverable of the expanded epic, with its own closeout gate
after the base pilot. B-783 freezes contracts/feasibility, B-784 builds and
measures the matrix, and B-785 publishes reviewed proof bundles. The base W2
report may land earlier but must not claim million-row grid performance.

#### Tauri application architecture and fair endpoints

The controlled Tauri track keeps filter/sort/search, persistence, and data
generation in the same Rust core as native-gui; the frontend renders the visible
viewport and owns local interaction state. Transfer visible rows or bounded
batches rather than repeatedly serializing all 100,000 rows. Freeze batching,
queue limits, payload format, virtualized viewport policy and transport selection
before measurement. Native native-gui adapters receive the same producer batches and
perform the same parsing/formatting where that work is part of the contract.

Use a minimal production DOM/TypeScript frontend for the controlled track;
pin its compiler/package-manager lockfile and bundled assets. A React/Vue/Svelte
variant is permitted as a separately labeled idiomatic application, not as the
only Tauri result or a substitute for the controlled track. No devtools,
localhost development server, remote fonts, or network data fetching in scored
runs. Preserve keyboard behavior, validation, readable geometry, error handling,
and save/export correctness; do not build a deliberately naive Tauri port.

Measure frontend input -> command/event transfer -> Rust work -> frontend update
-> actual visible result as one user-facing operation. Bridge round-trip,
serialization, payload bytes, command/event counts and DOM update/submission
timings are explanatory diagnostics. native-gui has no equivalent webview IPC seam:
compare full worker-to-visible W5 cost, not Tauri IPC latency against an invented
"0 ms IPC" for Native GUI. JavaScript `requestAnimationFrame`, DOM mutation completion,
or a Rust acknowledgement alone does not prove display presentation.

Keep the actual WebView2/WKWebView/WebKitGTK runtime and engine version in each
host's evidence. CPU/memory includes attributable renderer, GPU and utility
services as well as the Rust host. Do not assume PID ancestry captures every
service: verify attribution/ownership with OS facilities and a dedicated profile.
Report shared-service accounting and memory double-counting limits; unresolved
attribution makes total-resource cells invalid, not host-only totals. Never kill
a shared browser service to clean up a run.

#### BENCH-FR-03: KPI definitions

| KPI | Unit and boundary | Reporting requirement |
|---|---|---|
| Ready-to-work startup | ms, process creation to correct initial dataset visible and first scripted action acknowledged | First visible window is diagnostic only; process-cold and warm filesystem-cache runs separate |
| Input-to-visible response | ms, actual input injection timestamp to corresponding visible result | p50/p95/p99, samples and uncertainty; internal dispatch or render submission is not presentation |
| Task completion | ms, first task action to verified final visible checkpoint and export/save completion where specified | Total time plus named phases; include input queueing and errors |
| Sustained throughput | verified rows/actions/lines per second | Fixed correctness/loss policy and offered rate; report backlog, drops, and missed deadlines |
| Memory footprint | bytes, process-tree resident/private memory at fixed phases and sampled peak | Baseline, steady state, task peak; OS semantics and sampling interval explicit |
| CPU cost | process-tree CPU-seconds per completed task and idle 30 s | Include workers; state process-tree discovery and idle start condition |
| GPU cost, if available | GPU busy time/memory with named OS/provider semantics | Optional, `unsupported` when not observable; no synthetic zeros |
| Shipping footprint | executable and clean-install payload bytes | Both app-only and attributable bundled-runtime footprint; list system prerequisites separately |
| Build/iteration cost | wall-clock seconds for clean offline release build and fixed one-field UI edit/rebuild | Locked/pre-fetched dependencies; isolated targets and fixed toolchain/jobs; acquisition time reported separately |
| Load responsiveness | W1 probe input-to-visible ms while W3 runs at the same offered rate | p50/p95/p99 and missed 100 ms probe deadlines; baseline versus loaded delta, backlog, loss and frame misses where observable |
| Worker data delivery | W5 accepted-producer-batch to visible ms; verified bytes/s | Separate low/high offered rates and payload scales; transfer/serialization/IPC stages diagnostic, not cross-framework seam rankings |
| Idle/background activity | CPU-seconds, wakeups/s and memory over 30 s each focused, unfocused and minimized | No live feed; same caret/timer settings, quiet warm-up; unavailable wakeup counters explicit; CPU is not battery life |
| Lifecycle resource growth | W6 bytes/cycle slope, retained memory after quiescence, and surviving owned process count | Per-cycle curve, baseline/final plateau and uncertainty; distinguish allocator caches/runtime retention from confirmed leaks |
| Reopen/recovery cost | ms, W6 view-open action to populated visible/interactive view | Warm reuse separate from process startup; compare identical retained data policy and checkpoints |

For load responsiveness, embed the same small W1 probe in each W3 adapter and
inject one probe every 250 ms for 60 s without pausing the feed. Freeze its
deadline and trace for every framework; replay the same probe in a separate
no-feed session to establish the unloaded baseline. For W5, accepted means the common
producer enqueued a batch; rejected batches are counted, never excluded to make
latency look faster. Measure receive-to-visible separately to diagnose queues.
Verify all bytes even when only the viewport/summary is displayed.

Run idle states on all six core adapters and W6 on Native GUI/Tauri; use the same
retained dataset and 30 s final quiescence for retained-memory comparisons.
Estimate growth across repeated launches and report curves rather than
declaring a leak from a single RSS delta. Build KPIs include Tauri frontend
bundling and Rust linking; UI-only frontend edit and Rust-core edit are separate
iteration cells. Shipping reports separate compressed installer, installed
payload, and system webview prerequisite; do not compare a compressed Tauri
installer with an uncompressed native-gui executable or charge an already-installed
runtime as bundled application bytes.

Build cost is a delivery KPI, not human productivity. LOC, dependency count, or
agent implementation speed must not be called developer-time savings. A future
human-study track requires its own participant/experience/order controls.

Input timestamps and visible checkpoints must share a calibrated monotonic
timeline. Prefer compositor presentation observations or a common external
observer that detects the actual changed region. Record observer cadence,
clock synchronization error, and instrumentation overhead. If presentation
cannot be observed, publish input-to-state/submission as a different diagnostic
KPI and mark visible latency unavailable; never substitute it in a ranking.
Counters/timestamps must be equally enabled in all compared adapters.

#### BENCH-FR-04: Fair execution and sampling

- Use release builds, matched optimization policy, explicit renderer choices,
  display scale/refresh, viewport, font inputs, and dataset hashes. Disclose
  unavoidable native-control differences; test geometry and readability.
- Run serially on dedicated/quiesced hosts; no concurrent builds, capture lanes,
  downloads, or background dev agents. Record CPU/GPU, RAM, OS/kernel/display
  server, driver, power mode, architecture, emulation, toolchain and compiler
  flags. Mixed native/emulated binaries cannot share a headline ranking.
- Predeclare warm-up, cache semantics, sampling intervals and invalidation
  criteria. Process-cold does not mean filesystem-cache-cold. Cold-cache results
  need a documented, safe reset on a dedicated host; no shared-machine cache
  flushing. Dataset loading is included for ready-to-work measurements.
- Each scored cell needs at least 30 independent paired blocks, with each
  framework launched once in a seeded randomized order per block. Record order.
  Repeat in two separate sessions on the same host/configuration. Do not count
  thousands of actions in one launch as thousands of independent runs.
- Each interaction workload records at least 1,000 actions per launch.
  Estimate tail uncertainty across launches; p99 with insufficient effective
  tail evidence is exploratory, not a headline.
- Timeouts, crashes, oracle mismatches, dropped work and infrastructure failures
  remain in raw data with counts/reasons. Do not average only fast successes.
  Incomplete tasks are censored/failed, never assigned invented timings.
- Xvfb/offscreen runs establish functional correctness and separately labeled
  offscreen performance; they do not prove real-display presentation latency.

#### BENCH-FR-05: Real deltas, not manufactured wins

For competitor value `C` and Native GUI value `N`, show:

- **Absolute delta:** `N - C`, in the original unit.
- **Signed percent delta:** `100 * (N - C) / C`; negative is better for
  lower-is-better metrics, positive for throughput.
- **Benefit percent:** `100 * (C - N) / C` for lower-is-better;
  `100 * (N - C) / C` for higher-is-better.
- **Speedup ratio:** `C / N` for time-per-equivalent-task only; do not describe
  memory ratios as speedup. Undefined denominators yield `undefined`, not 0.

Use paired block bootstrap intervals over independent launches (95%, fixed
seed, at least 10,000 resamples); resample whole blocks, not correlated actions.
Use medians of per-launch values for startup/task/resource summaries and medians
of per-launch percentiles for interaction tails. Pooled action percentiles are
diagnostics only. Publish estimators, interval method and uncertainty.
Predeclare the primary comparison family and apply Holm correction to its
hypothesis tests at familywise alpha 0.05; unplanned/many-cell analyses are
exploratory.

Proposed practical benefit floors, frozen before measurement: latency/completion
must improve by both 5% and 2 ms, startup by both 5% and 10 ms, resident memory
by both 5% and 1 MiB, CPU/build time/throughput by 5%. Benefits below calibrated
observer resolution cannot be claimed. Deterministic package sizes report exact
bytes and exclusions, without statistical significance language.
Loaded response, data-delivery and reopen latency use the latency floors;
delivery goodput uses throughput floors, and idle CPU/retained memory use their
CPU/memory floors. BENCH-001 must freeze meaningful margins for wakeups,
deadline-miss rates and lifecycle slopes before they become scored KPIs;
otherwise publish them as exploratory diagnostics. Do not divide by a zero
idle counter or rank memory slopes whose uncertainty spans zero.

A headline win/loss requires the benefit interval wholly beyond the applicable
practical floor, a corrected primary test where relevant, and the same verdict
in both sessions. Practical equivalence requires the interval wholly inside
the predeclared two-sided practical margin; otherwise report inconclusive.
For metrics with both absolute and relative floors, freeze the equivalent
margin rule as `max(absolute_floor, relative_floor * C)` before measurement.
No composite overall winner unless a future,
predeclared user-specific weighting contract justifies it.

#### BENCH-FR-06: Evidence and report shape

Versioned raw JSON and generated Markdown/JSON include:

- Run/contract IDs and timestamp; repo commit and dirty-tree hash or refusal;
  adapter source/lockfile hashes, framework/toolchain/backend/renderer versions,
  host configuration and fixture hashes.
- Per-block/action timestamps and markers, original byte/time counters,
  correctness hashes/checkpoint evidence, instrumentation calibration, process
  ownership, run order, warm-up/cache mode, and diagnostics.
- Per-cell status: `measured`, `failed`, `unsupported`, `not-run`,
  `not-implemented`, or `invalid`; explicit reason and sample/failure counts.
  Verdict is separate from status.
- Same-host absolute summaries, native-gui-versus-each-competitor signed deltas,
  benefit intervals, verdicts, limitation text and links to raw records.
- Exact build/run/analyze commands and configuration for reproduction.

The report generator rejects schema/provenance gaps, unequal endpoints, unit
mismatches, and invalid comparisons. Never hand-edit result values or overwrite
historical bare-window reports with task results.

### Non-functional requirements

- Comparator crates stay outside the default Native GUI workspace/dependency graph.
  Reuse existing measurement utilities where valid; preserve the legacy
  [bare-window runner](../../../scripts/benchmarks/README.md).
- Framework-specific code lives in comparator adapters. Missing native-gui capability
  work belongs in the library under the normal Mock/native parity protocol,
  not platform workarounds in application examples.
- Tests/CI check contracts, oracles, schema, analysis edge cases, report
  reproducibility, failure propagation and dependency isolation. Shared hosted
  CI timing is not a public performance scoreboard.
- The runner only terminates owned process trees; timeouts fail explicitly.
  Use synthetic fixtures and isolated profiles; no real personal files,
  destructive shared-cache resets, or machine-wide process termination.
- Bound RAM, disk and run duration; pause for inadequate capacity rather than
  deleting shared caches. The active capacity gate B-752 applies.
- Pin and disclose third-party licenses and runtime prerequisites. No
  redistribution before license review; no uploads of private application data.

## 6. Success Metrics

| Epic KPI | Acceptance target |
|---|---|
| Equivalent-work coverage | W1-W3 x six frameworks x two scales where specified on Linux; every cell has correctness evidence or a reviewed explicit gap |
| Minimum comparative usefulness | All three core jobs have native-gui, Tauri and at least two other measured alternatives; remaining candidates cannot disappear from the matrix |
| Tauri depth beyond launch | Required Native GUI/Tauri W1-W3 task/resource/build/shipping cells, loaded W3 probes, W5 delivery and W6 lifecycle curves; idle states across all six; explicit gaps do not count as measured acceptance |
| Large-grid coverage | W2-L three row scales x two column widths x two profiles x six frameworks per measured OS; every cell shows actual result or explicit failure/gap, not extrapolation |
| Large-grid usefulness | At 1m rows, Native GUI/Tauri plus two other alternatives complete at least one common profile at both widths with correct full-data and viewport oracles; gaps block this acceptance, not transparency |
| Verifiable grid claims | 100% of published improvement statements have generated claim manifests/raw bundles, two-session effect gates and independent reproduction; no numerical performance claim before B-785 |
| Sampling/repeatability | Every headline cell has 30 paired blocks in each of two sessions; every performance headline passes repeat-session gates |
| Evidence completeness | 100% of measured cells link to immutable raw samples, host/configuration, contracts, versions, commands, and oracle evidence |
| Error transparency | 100% of failed/unsupported/invalid/incomplete attempts represented; zero substituted or invented KPI values |
| Reporting integrity | Generator fixtures prove negative deltas, ties, zero denominators, missing data, unequal units and censored tasks are handled explicitly |
| Independent reproduction | Reviewer regenerates the report from the raw bundle and reruns a prespecified primary comparison with the same verdict, including equivalence/inconclusive when no headline win exists |
| Desktop expansion | Windows and macOS publish separate six-framework W1-W3 matrices plus Native GUI/Tauri W5/W6 and repeat-session evidence; unavailable host cells stay not-run |

Linux pilot completion and full desktop completion are separate milestones.
Tauri W1-W3 and W5/W6 evidence is required for pilot closeout; an unavailable
Tauri lane blocks that acceptance rather than reverting Tauri to optional.
W4, GPU KPIs, and optional competitors do not block the core pilot. Unsupported
cells satisfy transparency, not comparative usefulness or measured coverage.

### Delivery slices and gates

| Package / backlog | Deliverable | Prerequisites and verification |
|---|---|---|
| BENCH-001 / B-770 | Frozen contracts, feasibility, schema and thresholds | Reviewer signs equivalence; fixture tests reject altered tasks |
| BENCH-002 / B-771 | Linux runner and calibrated instrumentation | B-770; timeout/process ownership and observer-overhead tests |
| BENCH-003 / B-772 | Five form adapters and dependency locks | B-770; identical state/focus/visible checkpoints; runner needed for measured acceptance |
| BENCH-004 / B-773 | Table/log adapters | B-772; exact output hashes and visible checkpoints; missing capability rows explicit |
| BENCH-005 / B-774 | Analysis and report generator | B-770; seeded synthetic data plus edge-case fixtures, byte-stable regeneration |
| BENCH-006 / B-775 | Controlled Linux desktop pilot including Tauri | B-771/B-772/B-773/B-774/B-780/B-781; capacity available; two sessions and reviewer reproduction |
| BENCH-007 / B-776 | Windows and macOS lanes | B-775; actual native hosts, calibrated endpoints, separate report matrices |
| BENCH-008 / B-777 | Publication and regression maintenance | Linux-scoped release after B-775; full desktop closeout after B-776; independent review and claim gates |
| BENCH-009 / B-778 | Optional canvas comparison extension | B-775; exact scene/hit-test oracle and calibrated frame observations; does not block core publication |
| BENCH-010 / B-780 | Required Tauri forms/table/log adapters | B-770; measured acceptance B-771; identical oracles, production assets, bounded bridge and attributable webview services |
| BENCH-011 / B-781 | Data-delivery, loaded response and lifecycle measurements | B-770/B-771/B-772/B-780; B-774 for analysis; exact W5/W6 oracles, idle/background observations and repeated resource curves |
| BENCH-012 / B-783 | Large-grid fixtures, profiles and feasibility | B-770; oracles, budget/extent/edit/refresh checks and six-framework equivalence review |
| BENCH-013 / B-784 | Large-grid adapters and controlled campaign | B-783/B-771/B-773/B-780/B-774; same profiles/oracles, native hosts and repeat-session evidence |
| BENCH-014 / B-785 | Verifiable grid proof bundles and claims | B-784/B-774; independent rebuild/replay and generated claim-manifest validation; B-777 grid messaging waits for this gate |

Do not claim a whole multi-package implementation row for this PRD session.
Runner, adapters and analysis can develop in separate scopes after contract
freeze; live measurements run serially after all prerequisites are green.
The planned e2e epic B-753 can supply automation after its relevant native
contracts land, but benchmark delivery does not depend on unfinished e2e APIs.
Automation that bypasses event/presentation paths is not acceptable measurement.

## 7. Out of Scope

- A predetermined native-gui victory, cherry-picked competitor configuration, or
  treating Mock dispatch nanoseconds as native response time.
- One score for all Rust GUI libraries, all jobs, or all operating systems.
- Browser targets, a market-share estimate, moat ratings, or invented
  user-adoption evidence.
- Human productivity claims from LOC, compilation time, or AI-agent speed.
- A full feature/accessibility/visual-quality contest; conformance checks keep
  tasks usable but do not substitute for those separate evaluations.
- Rewriting every production example, shipping benchmarking dependencies in Native GUI,
  or silently fixing every gap discovered. File linked remediation work.

## 8. Business Value

**High, conditional on equivalent-task evidence and independent reproduction.**
The suite turns an evaluator's question ("is native-gui better for my job?") into a
scoped measured answer and gives maintainers a concrete optimization backlog.
No adoption/revenue uplift is estimated without behavioral evidence.

### Risks and adversarial review

1. **Workload selection bias:** forms favor control-centric implementations and
   canvas favors rendered implementations. Publish all frozen jobs, including
   losing results; add evaluator-requested jobs through a new contract version.
   Reassess if the suite stops resembling the apps evaluators build.
2. **Adapter-quality bias:** a novice port can measure implementation mistakes
   rather than framework limits. Require idiomatic-code review, identical
   correctness, and disclosed tuning for every adapter. Reassess if an external
   reproduction changes a verdict after a routine optimization.
3. **Measurement-path bias:** callbacks and screenshot readbacks are not the
   user's display. Reject unequal endpoints, calibrate observer overhead, and
   downgrade unavailable presentation measurements to diagnostics. Reassess any
   benefit smaller than observer resolution or absent in an independent session.
4. **Host/renderer sensitivity:** drivers, OS control implementations and emulation
   change results. Keep lane-specific evidence; rerun after material version,
   renderer, power-policy, or host changes. Mark un-revalidated published claims
   stale after 90 days; old artifacts remain historical evidence.
5. **Tauri architecture bias:** repeatedly transferring entire datasets or forcing
   one IPC call per keystroke can measure a poor app design, not the platform.
   Review bounded batching and viewport transfer, and retain a separately labeled
   idiomatic frontend variant. Reassess if a routine transport/frontend change
   reverses the result. System webview updates invalidate engine-specific claims
   until rerun; the Rust crate lockfile alone cannot freeze the browser runtime.

### Closeout and publication

Publish commands, raw data, reviewed task implementations and the generated
report together under the benchmark documentation surface. Update the
[claim ledger](../../quality/claim-evidence-ledger.md), relevant book chapters,
changelog and README only with supportable scoped claims. Link losses and
capability gaps as prominently as wins. Freeze a new contract/version rather
than rewriting methodology to improve a score.

### Existing evidence and boundaries

- [Framework comparison](../../benchmarks/comparison.md): measured
  bare-window baseline, dated 2026-09-25; not a task-performance result.
- [Benchmark results](../../benchmarks/benchmark-results.md): native-gui engine and
  footprint evidence; Mock internals are not cross-framework native timings.
- [Runner documentation](../../../scripts/benchmarks/README.md): existing
  standalone comparator layout and reproduction protocol.
- [Testing matrix](../../quality/testing-matrix.md): host/runtime evidence
  boundaries; cross-compilation alone cannot validate native benchmark cells.
- [Active backlog](../../backlog.md): authoritative ownership, dependencies,
  capacity gates and implementation state.
