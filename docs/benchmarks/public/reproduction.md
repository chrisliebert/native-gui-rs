# Reproducing a published benchmark claim

This package makes every claim on the [public benchmark page](benchmarks.md)
independently checkable without trusting this repository's summary numbers.
It is intentionally conservative: it re-hashes the immutable artifacts first,
compares the local host with the host the bundle was measured on, and records a
`not-comparable` result rather than presenting a cross-host rerun as a
reproduction.

## Quick start

```sh
# Verify the bundle and record why this host can or cannot reproduce the cell.
scripts/benchmarks/publish/reproduce.sh biz-003-bare-window-2026-09-25 \
    --claim time-to-window \
    --out docs/benchmarks/public/reproduction-runs/<date>-<host>.json

# On a matching host, also execute the bundle's allow-listed command.
scripts/benchmarks/publish/reproduce.sh biz-003-bare-window-2026-09-25 \
    --claim time-to-window --run \
    --out docs/benchmarks/public/reproduction-runs/<date>-<host>.json
```

The script exits `0` for a verified/reproduced cell, `3` when the host is not
comparable, and `4` when artifact verification or the command allow-list fails.
The evidence JSON is the durable record; link it from the
[discrepancy log](discrepancies.md) when reporting a result.

## What is verified

1. Every artifact pinned by `manifest.json` is re-hashed against the checkout.
2. Every pinned component source is re-hashed; drift is reported but does not
   abort the page (the claim is marked `INVALIDATED`).
3. The bundle's `host.os`, `host.arch`, and `quiesced` flag are compared with
   the local environment.

A missing or mismatched artifact is a hard failure: the package never publishes
or reproduces a cell from a stale or tampered bundle.

## Environment manifest

Each run records:

| Field | Meaning |
|---|---|
| `os`, `arch`, `release` | Local operating system and architecture |
| `normalized_os`, `normalized_arch` | Alias-normalized values used for comparability |
| `python` | Python version used by the verifier |
| `cpu_count` | Logical processor count |
| `load_average` | 1/5/15-minute load at run time |
| `quiesced` | Always `false` unless the operator explicitly quiesced the host |
| `git_rev` | Checkout revision that produced the evidence |

## Disclosure table

| Disclosure | Rule |
|---|---|
| Host identity | Record the OS, architecture, CPU label, and logical processor count. Never merge hosts in one comparison cell. |
| Quiescence | A bundle measured on a non-quiesced host cannot support fine-grained deltas; the bundle's own conditions text must say so. |
| Concurrency | Concurrent builds, browsers, or benchmarks must be listed; a cross-host rerun under load is advisory, not a contradiction. |
| Component versions | Record each framework version; a recorded update invalidates the affected claims. |
| Sample count | A single observation is a point value, not stability evidence; only repeated samples carry a confidence interval. |

## Version and date scope

A claim is scoped to the bundle's `measured_at` date, host, component versions,
and pinned source hashes. It is not a statement about later versions. The page
marks claims older than the configured `stale_after_days` as `STALE` and claims
post-dating a component update or source change as `INVALIDATED`; only a new
bundle clears either flag.

## Reporting a discrepancy

Add a row to the [public discrepancy log](discrepancies.md) with the claim,
your environment, the result (`confirmed`, `contradicted`, or
`not-comparable`), and a link to the evidence JSON. Contradictions are kept in
the log; they are not deleted when a later run agrees.
