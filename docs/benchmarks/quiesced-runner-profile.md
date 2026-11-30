# Quiesced runner profile

A benchmark comparison is only as good as the host state it ran in. The
comparison runners record a *host profile* with every lane so a reader can see
whether the run was quiesced, intermediate, or loaded, and why.

## Usage

```sh
xvfb-run -a bash scripts/benchmarks/run_comparison.sh \
    --target native-gui --runs 5 \
    --profile-file docs/benchmarks/quiesced-runner-profile.example.json \
    --output-dir target/bench-comparison/linux-gtk
```

Without `--profile-file`, the runner records `--profile auto` and classifies the
observed state from `/proc/loadavg`, competing benchmark/build processes, and
the CPU governor. A declared profile supplies the thresholds that classification
uses; it never replaces the observed values.

## Profile fields

| Field | Meaning |
|---|---|
| `schema` | `nrg-bench-quiesced-profile/1` |
| `name` | Stable profile label recorded in `comparison.json` |
| `expectations.max_load1_per_cpu` | Maximum 1-minute load per logical CPU to call the host quiesced (default `0.10`) |
| `expectations.max_competing_benchmark_processes` | Allowed concurrent benchmark/build processes (default `0`) |
| `expectations.cpu_governor` | Required governor (default `performance`) |
| `host` | Descriptive host facts for the operator; not a measurement input |
| `operator.quiesce_steps` | The steps the operator followed before the run |
| `operator.advisory_only` | `true`: a loaded run is advisory evidence, not a publishable claim |

## Assessment

The runner records `assessment` as one of:

- `quiesced` — every expectation passes;
- `intermediate` — a threshold fails without high load or a competing process;
- `loaded` — 1-minute load per CPU above `0.50` or at least one competing
  benchmark/build process.

The assessment and its reasons are written to the lane's `comparison.json`
alongside the observed load average and process inventory. A shared or loaded
runner never yields a publishable claim; cross-OS cells are also labelled not
comparable, because the display path, scheduler, allocator, and system runtimes
differ.

## macOS

The macOS lane is `scripts/benchmarks/run_comparison_macos.py`, also started
by `run_comparison.sh` on Darwin. It uses a Cocoa/Quartz (`CGWindowList`)
window observer on a logged-in Mac. Do not infer a macOS cell from a Linux
or Windows run.
