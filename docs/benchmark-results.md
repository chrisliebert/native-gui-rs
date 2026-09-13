# Benchmark Results

Measured performance evidence for `native-gui-rs` (backlog **B-326 / DEFENSE-001**).
Every number here comes from a checked-in benchmark or measurement script; nothing
in this document is estimated.

- **Date:** 2026-09-13
- **Host:** Windows 11 on ARM64, `rustc 1.94.1`, release/bench profile
- **Suite:** `criterion 0.8.2` (MockBackend, headless — no display server needed)
- **Caveat:** the host was running concurrent development workloads while these
  figures were taken. The deterministic memory numbers are unaffected; timing
  medians varied run-to-run (see [Reproducibility](#reproducibility)). Re-run on
  a quiesced CI runner before quoting numbers publicly.

## How to run

```bash
# All Criterion benchmarks (quick profile for a smoke run)
cargo bench -- --warm-up-time 0.3 --measurement-time 0.6 --sample-size 10

# CI smoke: run every benchmark once (no timing, catches build/regression breakage)
cargo bench --benches -- --test

# Library-side widget-graph memory (counting allocator, deterministic)
cargo bench --bench memory_footprint

# Process + binary size measurements (per-OS backend selected via uname)
bash scripts/measure_memory.sh
bash scripts/measure_binary_size.sh
```

## Budget verdicts

| Source | Budget | Measured | Verdict |
|---|---|---|---|
| `prd.md` §8.3 | widget graph mutation < 100 µs on 10,000 nodes (Mock) | `set_text` 77–103 ns, `set_background_color` 26–41 ns | **PASS** (~1,000× margin) |
| `prd.md` §8.3 | `poll_event` dispatch < 1 ms | 60–93 ns single poll, ~64 ns/event batched | **PASS** (~10,000× margin) |
| `docs/the-webview-tax.md` | < 2 MB binary | 0.66 MiB single-window release example | **PASS** |
| `docs/the-webview-tax.md` | < 5 MB RAM | 2.44 MiB private commit; 16.31 MiB working set | **REVISED** — claim now states the metric; see below |

The `< 5 MB RAM` marketing claim was replaced with measured, metric-labelled
values (private commit vs working set) in `docs/the-webview-tax.md` and
`docs/monetization-market-research.md`, because working-set RSS — the metric
used for the Electron/Tauri comparisons — is ~16 MiB, not < 5 MB.

## Widget creation and mutation (Mock)

Whole-tree construction, medians of two runs. Per-node = total ÷ node count.

| Benchmark | Run A | Run B | Notes |
|---|---|---|---|
| minimal window (2 widgets) | 1.25 µs | 1.15 µs | window + container |
| flat tree, 100 children | 88 µs | 179 µs | ~0.9–1.8 µs/node |
| flat tree, 1,000 children | 3.38 ms | 5.13 ms | ~3.4–5.1 µs/node |
| flat tree, 10,000 children | 28.2 ms | 39.6 ms | ~2.8–4.0 µs/node |

Single mutations on an existing **10,000-node** tree:

| Benchmark | Run A | Run B |
|---|---|---|
| `set_text` | 77 ns | 103 ns |
| `set_background_color` | 26 ns | 41 ns |
| mutate + full `compute_layout` | 1.28 ms | 3.47 ms |

Creation throughput is dominated by per-widget allocation and map insertion;
the mutation budget in `prd.md` §8.3 is met with three orders of magnitude to
spare, and relayout of a 10,000-node tree costs 1.2–3.5 ms.

## Event dispatch latency (Mock)

| Benchmark | Median |
|---|---|
| `poll_event`, empty queue | 60.5 ns |
| `poll_event`, one queued event | 84.8 ns |
| `wait_event`, one queued event | 59.2 ns |
| `dispatch_events`, batch of 1 | 93.1 ns |
| `dispatch_events`, batch of 100 | 6.48 µs (~65 ns/event) |
| `dispatch_events`, batch of 1,000 | 63.6 µs (~64 ns/event) |

Dispatching scales linearly at ~64 ns/event; the PRD `< 1 ms` poll budget holds
with a ~10,000× margin.

## Layout computation (Mock)

`compute_layout` full pass per tree. Depth/breadth trees are nested containers
with label leaves (`nested_tree` in `benches/common/mod.rs`).

| Tree | Widgets | Median |
|---|---|---|
| flat, 100 children | 102 | 7.35 µs |
| flat, 10,000 children | 10,002 | 1.19–1.34 ms |
| flat 10,000, resize sweep | 10,002 | 12.1 ms per 8-size sweep |
| nested depth 2 × breadth 4 | 38 | 2.9 µs |
| nested depth 4 × breadth 4 | 598 | 40–43 µs |
| nested depth 6 × breadth 4 | 9,558 | 1.02–1.19 ms |
| nested depth 3 × breadth 2 | 24 | 1.9 µs |
| nested depth 3 × breadth 4 | 170 | 9.9–10.5 µs |
| nested depth 3 × breadth 8 | 1,170 | 70–84 µs |

## Memory footprint

### Widget graph (counting allocator, deterministic)

Live heap bytes while the tree is held, measured in-process:

| Tree | Widgets | Live bytes | Marginal bytes/widget |
|---|---|---|---|
| minimal window | 2 | 24,934 | — |
| flat tree | 102 | 294,014 | 2,690 |
| flat tree | 1,002 | 3,370,558 | 3,345 |
| flat tree | 10,002 | 37,571,318 | 3,754 |
| nested 4×4 | 598 | 2,346,562 | — |

A 1,000-widget view costs ~3.2 MiB of widget-graph memory; a 10,000-widget view
costs ~35.8 MiB. Typical application windows (tens of widgets) stay well under
1 MiB.

### Process (release example, single window)

Measured three seconds after the window is shown (`scripts/measure_memory.sh`):

| Metric | Value |
|---|---|
| Peak working set | 17,104,896 B (16.31 MiB) |
| Private commit | 2,560,000 B (2.44 MiB) |

The working set includes shared/mapped OS pages and Rust runtime mappings;
private commit is the memory the process itself owns. Both numbers are now used
in the marketing docs instead of the previous unqualified `< 5 MB` claim.

## Release binary size (Windows, `windows-backend`)

| Artifact | Bytes | MiB |
|---|---|---|
| `libnative_gui_rs.rlib` (static library) | 3,540,380 | 3.38 |
| `gui_widget_window` example (single window) | 694,784 | 0.66 |

The single-window application binary is 0.66 MiB, comfortably inside the
`< 2 MB` budget. Run `bash scripts/measure_binary_size.sh` on Linux/macOS for
the GTK/Cocoa lanes.

## Reproducibility

- The memory table is deterministic (allocator counter): repeated runs produce
  identical byte counts.
- Event-dispatch medians were stable within ~±10% across reruns.
- Creation/layout medians varied up to ~2× between reruns while the host was
  under concurrent load; criterion's change report flagged some of these as
  statistically significant. Use the default criterion profile (100 samples,
  3 s measurement) on a quiesced runner for publishable figures.
- `cargo bench --benches -- --test` is wired into the CI `test` job
  (`mock-ubuntu` cell) so the suite always builds and runs; timing enforcement
  against the budgets runs locally or on the benchmark lane.

## Files

| Path | Purpose |
|---|---|
| `benches/common/mod.rs` | shared Mock tree builders (flat/nested) |
| `benches/widget_creation.rs` | creation + mutation + mutate-and-relayout |
| `benches/event_dispatch.rs` | poll/wait latency and batched dispatch |
| `benches/layout_computation.rs` | layout across depth/breadth/flat shapes |
| `benches/memory_footprint.rs` | counting-allocator live-byte table |
| `scripts/measure_binary_size.sh` | release artifact sizes per OS backend |
| `scripts/measure_memory.sh` | graph + process memory per OS |
