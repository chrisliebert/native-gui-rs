# Public benchmark discrepancy log

This log records independent reproduction attempts for claims published on the
[public benchmark page](benchmarks.md), whether they confirm or contradict the
claim. Entries are append-only: a later agreement does not erase an earlier
contradiction.

Rules:

- One row per attempt, with the bundle, claim, local environment, result, and a
  link to the evidence JSON produced by
  [`scripts/benchmarks/publish/reproduce.sh`](../../../scripts/benchmarks/publish/reproduce.sh).
- Use `not-comparable` when the host differs from the bundle host in operating
  system, architecture, quiescence, or load conditions. A cross-host rerun is
  never presented as a confirmation or a contradiction.
- A contradiction is a finding, not a failure of the log. Keep it visible until
  a replacement bundle addresses it.

| Date (UTC) | Bundle | Claim | Local environment | Result | Evidence |
|---|---|---|---|---|---|
| 2026-10-18 | `biz-003-bare-window-2026-09-25` | `native-gui` time-to-window (median), 443.5 ms | Linux x86_64, 24 logical CPUs, load 5.36/8.92/9.73, not quiesced | `not-comparable` — bundle host is Windows 11 ARM64 and was not quiesced | [evidence](reproduction-runs/2026-10-18-linux-x86_64.json) |

## Interpreting a result

- **confirmed** — the same cell, on a comparable host, lands inside the
  published confidence interval (or exactly matches a single-observation cell).
- **contradicted** — the same cell, on a comparable host, falls outside the
  published interval or exact value. Attach the raw artifact.
- **not-comparable** — the host, quiescence, or component versions differ too
  much for the rerun to speak to the claim. This is the correct result for the
  first entry above: the published bundle was measured on Windows ARM64.
