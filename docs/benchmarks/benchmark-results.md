# Benchmark Results

Measured performance evidence for `native-gui`.
Every number here comes from a checked-in benchmark or measurement script; nothing
in this document is estimated.

> **Benchmark program strategy:** see the [Competitive Benchmark Map](competitive-benchmark-map-2026-10.md) for the competitive credibility landscape and the prioritized plan to make these benchmarks the neutral reference.

- **Date:** 2026-12-05 (budget run, process memory, binary size, widget-graph
  memory); earlier runs on 2026-09-13 (full suite) and 2026-09-25 (scoped budget
  re-measurement) are described below as history
- **Host:** Windows 11 on ARM64 (Snapdragon X Elite X1E78100, 32 GB), `rustc 1.94.1`,
  release/bench profile, commit `fff695e7`; on AC power with the Balanced power plan
- **Raw output:** [`runs/2026-12-05-win11-arm64/`](runs/2026-12-05-win11-arm64/README.md)
- **Suite:** `criterion 0.8.2` (MockBackend, headless — no display server needed)
- **Enforcement:** the PRD §8.3 budgets fail CI, not documentation — the
  `bench-budgets` job runs `scripts/benchmarks/check_bench_budgets.sh`
  ([Enforcement](#enforcement-ci)).
- **Caveat:** the September timing runs were taken while the host ran
  concurrent development workloads (2026-09-13 agent load; 2026-09-25 a
  twelve-lane wave). Background processes were not logged for the 2026-12-05
  run, so it is not recorded as a quiesced pass either. The deterministic memory
  numbers are unaffected; the Criterion budget medians use short scoped settings
  and are margin evidence, not stable published medians (see
  [Reproducibility](#reproducibility)).

## How to run

```bash
# All Criterion benchmarks (quick profile for a smoke run)
cargo bench --features bench -- --warm-up-time 0.3 --measurement-time 0.6 --sample-size 10

# CI smoke: run every benchmark once (no timing, catches build/regression breakage)
cargo bench --features bench --benches -- --test

# PRD section 8.3 budget enforcement (what the CI `bench-budgets` job runs)
bash scripts/benchmarks/check_bench_budgets.sh
bash scripts/benchmarks/check_bench_budgets.sh --self-test   # parser fixtures

# Library-side widget-graph memory (counting allocator, deterministic)
cargo bench --bench memory_footprint

# Process + binary size measurements (per-OS backend selected via uname)
bash scripts/measure_memory.sh
bash scripts/measure_binary_size.sh
```

The three Criterion suites live behind the optional `bench` feature so
the default example/test dependency graph stays free of `alloca`/`cc`;
`memory_footprint` is a plain counting-allocator harness and needs no feature.

## Budget verdicts

### Enforcement (CI)

The PRD §8.3 budgets are enforced as failures, not documentation: the CI
`bench-budgets` job runs `scripts/benchmarks/check_bench_budgets.sh`, which
executes the four budget-relevant Criterion benchmarks with short scoped
settings and fails the job when a measured **median** exceeds its budget
(criterion's lower..upper interval is printed either way):

| Benchmark | Budget |
|---|---|
| `mutation/set_text_on_10k_tree` | < 100 µs (widget-graph mutation, 10,000-node Mock tree) |
| `mutation/set_background_on_10k_tree` | < 100 µs (widget-graph mutation, 10,000-node Mock tree) |
| `event_dispatch/poll_empty_queue` | < 1 ms (`poll_event` dispatch) |
| `event_dispatch/poll_one_queued_event` | < 1 ms (`poll_event` dispatch) |

The raw capture lands in `target/bench-budget/last-run.txt` (CI uploads it as
an artifact); `--self-test` runs five parser fixtures — pass, threshold
violation, missing measurement, unknown unit, ANSI color — so a criterion
capture-format drift fails loudly instead of silently passing nothing.

### 2026-12-05 scoped run

`bash scripts/benchmarks/check_bench_budgets.sh` (0.5 s warm-up, 1 s
measurement, 20 samples) on the host above. The capture is committed as
[`bench-budget-last-run.txt`](runs/2026-12-05-win11-arm64/bench-budget-last-run.txt).

| Benchmark | Median | Criterion interval | Budget | Verdict |
|---|---|---|---|---|
| `mutation/set_text_on_10k_tree` | 98.369 ns | 87.695 – 121.31 ns | < 100 µs | **PASS** |
| `mutation/set_background_on_10k_tree` | 21.458 ns | 21.404 – 21.525 ns | < 100 µs | **PASS** |
| `event_dispatch/poll_empty_queue` | 55.149 ns | 55.084 – 55.211 ns | < 1 ms | **PASS** |
| `event_dispatch/poll_one_queued_event` | 89.883 ns | 89.255 – 90.645 ns | < 1 ms | **PASS** |

### 2026-09-25 scoped re-measurement (loaded host)

Two scoped runs of the budget benchmarks were made during the wave-3 dispatch
(twelve concurrent lanes on one host). The raw Criterion output from those runs
is not committed, so the per-run medians are not listed here. The enforcement
script writes its own capture to `target/bench-budget/last-run.txt`.

Load caveat: medians moved noticeably between the two runs while builds and
eleven sibling agent lanes were active, so these runs are enforcement evidence
only, not the stable single medians this document eventually wants from a
quiesced pass.

## Framework comparisons

Cross-framework comparator numbers (bare windows, release builds, one protocol) are published separately in [Framework Comparison](comparison.md), generated by `scripts/benchmarks/run_comparison.ps1`: release exe size, time-to-window, and post-show working set for Native GUI vs egui, iced, and Tauri. The Windows 11 ARM64 run of the same script is in [comparison-arm64.md](comparison-arm64.md). They complement - and do not replace - the per-budget verdicts below.

| Source | Budget | Measured | Verdict |
|---|---|---|---|
| `docs/prds/prd-core.md` §8.3 | widget graph mutation < 100 µs on 10,000 nodes (Mock) | checked in CI by `check_bench_budgets.sh` | **Gated** |
| `docs/prds/prd-core.md` §8.3 | `poll_event` dispatch < 1 ms | checked in CI by `check_bench_budgets.sh` | **Gated** |
| the internal `the-webview-tax` doc | < 2 MB binary | 1.16 MiB single-window release example (2026-12-05) | **PASS** |
| the internal `the-webview-tax` doc | < 5 MB RAM | 2.62 MiB private bytes; 19.01 MiB peak working set (2026-12-05) | **REVISED** — claim now states the metric; see below |

The `< 5 MB RAM` marketing claim was replaced with measured, metric-labelled
values (private commit vs working set) in the internal `the-webview-tax` doc and
commercial research documentation, because working-set RSS — the metric
used for the Electron/Tauri comparisons — is ~19 MiB, not < 5 MB.

## Widget creation and mutation (Mock)

`widget_creation.rs` builds whole trees, from a minimal window (window plus
container) up to flat trees of 10,000 children, and measures single mutations
and a mutate-plus-full-`compute_layout` round trip on a 10,000-node tree.
Creation cost comes mostly from per-widget allocation and map insertion.
The mutation budget in `docs/prds/prd-core.md` §8.3 is checked in CI against
`set_text` and `set_background_color` on a 10,000-node tree.

## Event dispatch latency (Mock)

The `event_dispatch` suite covers `poll_event` on an empty queue and with one
queued event, `wait_event` with one queued event, and `dispatch_events` in
batches of 1, 100 and 1,000. The PRD `< 1 ms` poll budget is checked in CI by
`check_bench_budgets.sh`. The raw Criterion output for these benchmarks is not
committed, so no medians are listed here.

## Layout computation (Mock)

`layout_computation.rs` runs a full `compute_layout` pass over flat trees, a
10,000-node resize sweep, and nested trees from depth 2 × breadth 4 to depth 6 ×
breadth 4 (plus depth 3 trees with breadth 2, 4 and 8). Nested trees are
containers with label leaves (`nested_tree` in
`crates/native-gui/benches/common/mod.rs`). It also measures a forced full pass,
a cached pass on an unchanged tree, and a resize sweep on the post-cutover
engine. These are shared-layout calculations on Mock, not native painting or
end-to-end frame times, and they do not describe native FPS.

## Memory footprint

### Widget graph (counting allocator, deterministic)

`memory_footprint.rs` measures live heap bytes while a tree is held, in-process,
for a minimal window, flat trees and a nested 4×4 tree. The counts are
deterministic. 2026-12-05 run ([`measure_memory.txt`](runs/2026-12-05-win11-arm64/measure_memory.txt)):

| Tree | Widgets | Live bytes |
|---|---|---|
| `minimal_window` | 2 | 9,486 |
| `flat_100` | 102 | 296,730 |
| `flat_1k` | 1,002 | 4,236,474 |
| `flat_10k` | 10,002 | 37,799,346 |
| `nested_4x4` | 598 | 2,381,914 |

Baseline before the first tree is 1,024 live bytes. Marginal cost over the
minimal window is 2,872 bytes per widget for `flat_100`, 4,226 for `flat_1k` and
3,778 for `flat_10k`, so heap use grows roughly linearly with widget count.

### Process (release example, single window)

Measured three seconds after the window is shown, 2026-12-05. Working set comes
from `scripts/measure_memory.sh`; that script does not report private bytes on
Windows, so the private figure is the same 3 s sample taken by
`scripts/benchmarks/run_comparison.ps1` in the
[2026-12-05 comparison bundle](public/bundles/biz-003-bare-window-2026-12-05/comparison.json).

| Metric | Value | September 2026 |
|---|---|---|
| Peak working set | 19,935,232 B (19.01 MiB) | 17,104,896 B (16.31 MiB) |
| Working set | 19,914,752 B (18.99 MiB) | not listed |
| Private bytes | 2,748,416 B (2.62 MiB) | 2,560,000 B (2.44 MiB, private commit) |

The working set includes shared/mapped OS pages and Rust runtime mappings;
private commit is the memory the process itself owns. Both numbers are now used
in the marketing docs instead of the previous unqualified `< 5 MB` claim.

## Release binary size (Windows, `windows-backend`)

2026-12-05, `bash scripts/measure_binary_size.sh`
([log](runs/2026-12-05-win11-arm64/measure_binary_size.txt)):

| Artifact | Bytes | MiB | September 2026 |
|---|---|---|---|
| `libnative_gui.rlib` | 86,080 | 0.08 | 3,540,380 (3.38) |
| `gui_widget_window` example (single window) | 1,221,120 | 1.16 | 694,784 (0.66) |

The single-window application binary is 1.16 MiB, inside the `< 2 MB` budget.
The `native-gui` rlib is now a small facade over the `native-gui-core` and
backend crates, so its size is no longer comparable with the September figure. Run `bash scripts/measure_binary_size.sh` on Linux/macOS for
the GTK/Cocoa lanes.

## Reproducibility

- The memory table is deterministic (allocator counter): repeated runs produce
  identical byte counts.
- Timing medians varied between reruns while the host was under concurrent
  load; criterion's change report flagged some of these as statistically
  significant. Use the default criterion profile (100 samples,
  3 s measurement) on a quiesced runner for publishable figures.
- `cargo bench --features bench --benches -- --test` is wired into the CI `test` job
  (`mock-ubuntu` cell) so the suite always builds and runs without timing; the
  PRD §8.3 budgets are enforced separately by the CI `bench-budgets` job
  (`scripts/benchmarks/check_bench_budgets.sh`, see [Enforcement](#enforcement-ci)).
- 2026-12-05: one scoped budget run (table above); all four budgets passed with
  medians under 100 ns.
- 2026-09-25 scoped runs on a loaded host: budget medians moved between runs
  and criterion flagged
  statistically significant changes against the stored 2026-09-13 baseline for
  every budget benchmark — a loaded host is not a quiesced runner. The
  deterministic checks (memory table, threshold margins) are unaffected;
  stable single medians still need a quiesced run.

## Files

| Path | Purpose |
|---|---|
| `crates/native-gui/benches/common/mod.rs` | shared Mock tree builders (flat/nested) |
| `crates/native-gui/benches/widget_creation.rs` | creation + mutation + mutate-and-relayout |
| `crates/native-gui/benches/event_dispatch.rs` | poll/wait latency and batched dispatch |
| `crates/native-gui/benches/layout_computation.rs` | layout across depth/breadth/flat shapes |
| `crates/native-gui/benches/memory_footprint.rs` | counting-allocator live-byte table |
| `scripts/benchmarks/check_bench_budgets.sh` | PRD §8.3 budget enforcement (CI `bench-budgets`) |
| `scripts/measure_binary_size.sh` | release artifact sizes per OS backend |
| `scripts/measure_memory.sh` | graph + process memory per OS |
