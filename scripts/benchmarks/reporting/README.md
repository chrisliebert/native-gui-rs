# BENCH-005 deterministic reporting

This directory owns analysis only. It never launches an adapter, gathers timings,
approves equivalence, or chooses a framework-wide winner. The frozen
[BENCH-001 contract](../../../docs/prds/competitive-task-benchmarks/contract-v1.md)
and its [constants](../../../docs/prds/competitive-task-benchmarks/contract-v1.json)
are read-only inputs with pinned SHA-256 digests.

```sh
python -B scripts/benchmarks/reporting/report.py \
  --input /path/to/immutable-bundle/bundle.json \
  --json /path/to/immutable-bundle/report.json \
  --markdown /path/to/immutable-bundle/report.md
# Drift gate: verify the pinned contract digests without running a report.
python -B scripts/benchmarks/reporting/report.py --check-contract
python -B crates/native-gui/tests/benchmarks/reporting/test_report.py
```

Outputs must be new, distinct paths; existing files are never overwritten. Keep
the Markdown beside the bundle so relative raw-artifact links resolve. The input
must not change during analysis. Malformed input or unreadable output produces an
explicit stderr rejection and exit 2. Semantic admission failures produce a
diagnostic report with reasons and null statistics, not zero-valued scores.
Output bytes contain no generation clock, machine path, or nondeterministic IDs.

## Re-pinning the frozen contract

`FROZEN_HASHES` in [report.py](report.py) pins the SHA-256 of both contract
files, and every run verifies them before it reads a bundle. The contract is a
read-only input, so a deliberate change to it — including an *additive* section
such as B-783's `w2_large_grid` (`BENCH-001/1.1.0`, section 7) or a new freeze
date — changes the file bytes and therefore the digests. Re-pin in the same
commit as the contract change:

```sh
python -B scripts/benchmarks/reporting/report.py --print-hashes
```

Paste the printed `FROZEN_HASHES` block over the existing one in
[report.py](report.py), then confirm:

```sh
python -B scripts/benchmarks/reporting/report.py --check-contract
```

`--check-contract` is the drift gate: it exits 0 when the pins match and exits 2
with the mismatching file names, both digests, the paste-ready block and the
re-pin command when they do not, so drift is caught before a campaign instead of
surfacing as a bare `frozen contract hash mismatch` mid-run. The same actionable
message is what a report run prints when it refuses a drifted contract. Pinned
digests prove artifact integrity, not reviewer authenticity.

Both in-tree Python suites resolve the repository root from their workspace
location at `crates/native-gui/tests/benchmarks/<suite>/` using
`Path(__file__).resolve().parents[5]`. Run them directly from the repository;
no relocated copy or import-path workaround is needed.

## Reporting-local input format

`BENCH-005/report-input/1` is a strict, reporting-local interchange format, **not
a modification of shared schemas or the parallel runner's interface**. A later
runner export/conversion must provide these fields without inventing evidence.
The executable synthetic builder in
[test_report.py](../../../crates/native-gui/tests/benchmarks/reporting/test_report.py)
illustrates the full shape. Its numbers, host, admissions and calibration are
synthetic, not runtime evidence. The immutable
[fixture specification](../../../crates/native-gui/tests/benchmarks/reporting/fixture-v1.json)
has a pinned checksum in the tests.

The validator's exact key sets are defined in [report.py](report.py). JSON
duplicate keys, nonfinite constants, unknown fields, path escapes, missing
evidence, and checksum mismatches are rejected or retained as diagnostic
admission failures. All references resolve under the input's parent directory.
Every manifest entry is checked, including entries not used by a scored cell.

- **Bundle:** schema, explicit synthetic flag, contract ID and both hashes,
  SHA-256 artifact manifest, one host, two sessions, build/replay/analyze commands,
  and cells. The host records CPU/GPU/RAM/architecture/emulation/OS/kernel/driver,
  power, display/refresh/scale and a hashed font file.
- **Sessions:** distinct IDs, distinct UTC starts, ordinals 0 and 1, and all 30
  pre-expanded six-framework and Native GUI/Tauri orders. The frozen mixer/LCG
  Fisher-Yates order is recomputed, not accepted merely because it is a
  permutation.
- **Cell:** unique ID, framework, exact frozen scenario, KPI/unit/endpoint,
  launch statistic, workload/configuration, renderer and admitted renderer,
  provenance and every attempt. Scale is part of scenario identity; operation,
  profile and cache mode are separate track axes. Different tracks never merge.
  Config includes frozen workload/geometry/limits/sampling/seed, optimization
  flags/jobs, dataset, expanded semantic JSONL trace and oracle references.
  The W1 full trace is checked byte-for-byte against all 1065 frozen records.
  W3 loaded-probe trace/sample counts are checked against the frozen 240 probes.
- **Admission/provenance:** exact reviewed repository commit; hashed tree,
  adapter source, dependency lock, toolchain and admission files; pinned
  framework/backend/renderer/component versions, release date, official docs and
  license. Admission versions, source/lock, renderer and Tauri manifest must
  agree with the cell. Required reviewers are common-core, native-UI,
  license/version, resource-ownership and independent equivalence (not author).
  Tauri additionally requires frontend/plugin/asset hashes and pinned CLI,
  package manager and actual webview engine/runtime.
- **Attempt:** session/block/run identity, status and reason, nullable KPI,
  sample count, input/accepted/applied/visible/expected counts, completion/oracle/
  visible flags, explicit censoring/boundary, UTC start, monotonic timestamps,
  raw/oracle/checkpoint/calibration/ownership references, loss and queue maximum.
  Counts must equal the expanded trace count; losses and unresolved service
  attribution are never scored.
- **Measured raw file:** same run/session/block/framework/scenario/KPI/unit/
  endpoint, host ID, configuration SHA-256, actual order position and observed runtime/renderer/webview,
  contiguous sample IDs and samples, summary, memory peak and disk bytes.
  The reporter recomputes summaries. Single-sample startup/task/reopen/build
  duration must also agree with endpoint timestamps.
  A measured completion past its frozen timeout is rejected; it must be recorded
  as a failed/censored attempt rather than a slow success.
- **Non-measured raw file:** run/session/block/status/reason/censored/
  censor-boundary, exactly matching the attempt. A failed, unsupported, invalid,
  not-run or not-implemented KPI must be null. A right-censored attempt must be
  failed; its actual boundary is evidence, never completion time.
- **Observation:** immutable calibration names a compositor-confirmed or
  external-changed-region method, real display, error, resolution, overhead,
  and warm-up count. Ownership evidence lists creation-identified processes and
  services, OS counter semantics, unresolved services and double counting.

Structural bundle errors cannot be interpreted as a campaign. For readable
campaigns, all attempts and their submitted statuses remain in JSON, along with
separate invalid-validation, failed, missing and censored counts. Missing cells
are explicitly listed across all six frameworks and every frozen base/grid
axis; their capability/status is not inferred from the initial feasibility
queue. W4 is not admitted by this freeze. Optional W5/W6 comparator records
outside Native GUI/Tauri must remain not-run.

## Analysis calibration and pre-registration (BENCH-001/1.1.0)

B-1235 adds the additive contract section 8 (`analysis_pre_registration`). The
report verifies the pinned manifest digest before emitting any analysis block:

- `preregistration_payload()` projects exactly the fields named by
  `hash_scope`; `manifest_sha256` is excluded from its own hash.
- `verify_preregistration()` recomputes the canonical SHA-256 and rejects a
  drifted or missing pin. The report records
  `preregistration_verified: true` only when it matches.

Per-host A/A calibration is a separate artifact passed with
`--aa-input <aa.json>` (schema `BENCH-001/aa-calibration/1`). It must carry the
bundle's exact host metadata, conditions, and at least 20 pairs
(`block`, `framework`, `first`, `second`). The report emits the nearest-rank
95th-percentile relative pair difference (`aa_noise`), median, max, and
absolute p95. Fewer than 20 valid pairs yields `insufficient-pairs` with no
numeric floor. A fixture with `synthetic: true` is labelled
`synthetic-fixture` and never presented as host evidence.

The paired-design MDE (`paired_mde`) is a sensitivity statement, not a
significance test: with alpha 0.05 and power 0.8 it reports
`multiplier * sd(block differences) / sqrt(blocks)`, and returns no finite MDE
for fewer than two blocks or zero variance. Inference remains the seeded
paired randomization test.

Frozen-contract pins must be refreshed whenever the additive sections change;
the current pins cover the 1.1.0 addenda. Run the fixture tests with:

```sh
python3 -m unittest discover -s scripts/benchmarks/reporting -p 'test_*.py' -v
python3 scripts/benchmarks/reporting/report.py --check-contract
```

## Estimators and gates

- Actions use nearest-rank per-launch p50/p95/p99. Campaign estimates are medians
  of per-launch summaries; correlated actions are never treated as independent
  blocks. A lifecycle slope is descriptive least-squares bytes/cycle from exactly
  100 quiescent retained-byte samples; negative slopes are allowed, but negative
  retained bytes are not. It is never called a leak.
- Each session needs exactly 30 complete independent pairs. Bootstrap resamples
  whole pairs with replacement 10,000 times, seed 770; 95% percentile intervals
  use linear interpolation at the 2.5/97.5 percentiles. Each KPI receives the
  same deterministic pair-index stream. Intervals cover absolute delta, signed
  percent delta, benefit, relative benefit and duration speedup.
- Delta is N-C, percent is 100*(N-C)/C, lower-is-better benefit is C-N,
  higher-is-better benefit is N-C, and duration speedup is C/N. Non-duration
  counters never receive speedup. Undefined denominators produce null with a
  reason. If any bootstrap denominator is undefined, that ratio interval is
  null rather than dropping resamples.
- Randomization uses two-sided sign flips of whole per-block differences and
  the absolute sum statistic. Up to 16 nonzero differences use exact sign
  enumeration; otherwise 10,000 seed-770 flips. Both use add-one p-values.
  Zero differences remain pairs but have no distinct sign effect.
- The primary family is precisely the frozen 30 tests per host OS/session:
  Native GUI versus five comparators for W1 startup/task, W2 task at both base scales,
  and W3 loaded-probe p95 at both scales. Missing/invalid hypotheses use p=1,
  so a partial input cannot shrink Holm's family. Other operations, grid, W5/W6,
  resource phases, cache modes or percentiles cannot enter that family
  retrospectively. Exploratory families require a separately frozen analysis/
  reproduction package; this tool does not infer one.
- Practical margin is max(absolute floor, relative floor*C). Win/loss require
  intervals strictly beyond the margin (and relative floor). Equivalence uses
  the closed margin interval; relative-only floors use relative intervals.
  A directional primary verdict additionally requires Holm alpha .05,
  agreement across both sessions and observation finer than the claimed effect.
  Ties may be practical equivalence, not directional significance.
- Insufficient launch-tail observations retain estimates as exploratory but
  cannot become headlines. In particular the frozen W3 240-probe p95 is
  exploratory under v1's explicit minimum-1000-observation rule, despite its
  declared primary-family slot; no extra observations are fabricated to repair
  that tension. Deterministic shipping bytes have no significance statistic.

Synthetic reports never emit an evidence claim. Actual-input scoped verdicts
still do not establish publication approval: independent rebuild/replay/report
regeneration (B-785), adapter admission authenticity, full dataset/oracle
materialization (B-783), scientific review and evidence freshness remain external
gates. Hash validation proves artifact integrity, not reviewer authenticity or
that a claimed visible observation actually happened. `publishable` therefore
remains false, and `winner` is always null.
