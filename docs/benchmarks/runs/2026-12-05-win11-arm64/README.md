# 2026-12-05 measurement-script run (Windows 11 on ARM64)

Raw output from the scripts that [benchmark-results.md](../../benchmark-results.md)
quotes, rerun on the same machine as the September 2026 figures.

- **Run:** 2026-12-05, 08:02–08:03 PST (16:02–16:03 UTC)
- **Host:** Snapdragon X Elite X1E78100 (12 cores / 12 threads), 32 GB LPDDR5-8448,
  Windows 11 Home ARM64 26H2 (build 26300.10075); on AC power, Balanced power plan.
  Background processes were not logged, so the host is not recorded as quiesced.
- **Toolchain and source:** Rust 1.94.1, commit `fff695e7`, scripts run from Git Bash.

| File | Command |
|---|---|
| `measure_binary_size.txt` | `bash scripts/measure_binary_size.sh` |
| `measure_memory.txt` | `bash scripts/measure_memory.sh` |
| `check_bench_budgets.txt` | `bash scripts/benchmarks/check_bench_budgets.sh` |
| `bench-budget-last-run.txt` | the raw Criterion capture that script writes to `target/bench-budget/last-run.txt` |

Cargo's `Compiling`, `Finished` and `Running` progress lines were removed from the
logs; nothing else was changed.

The cross-framework comparison from the same machine and commit is published in
[`biz-003-bare-window-2026-12-05`](../../public/bundles/biz-003-bare-window-2026-12-05/comparison.md).
