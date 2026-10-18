# Criterion trend tracking and regression gates

`scripts/benchmarks/criterion_trends.py` turns Criterion medians into a
noise-aware trend record and a CI gate. It blocks only when a regression is
both large and repeatable.

## Rule

For each benchmark:

```text
threshold = max(A/A noise, practical significance)
```

A run is over threshold when its relative change exceeds that value. A
regression **blocks** only when two consecutive quiesced runs from the same
host profile exceed the threshold. One over-threshold run is a **warn**. A run
from a shared or loaded runner is **advisory** and never blocks. A first
observation has no baseline and is **insufficient**.

A/A noise comes from the per-host null-pair calibration added in
`BENCH-001/1.1.0` (see [reproduction.md](public/reproduction.md) and the
reporting calibration path). Practical significance is the smallest change the
project is willing to act on; both can be overridden per benchmark in the trend
document.

## Usage

```sh
# target/estimates.json is a map of benchmark name -> median nanoseconds
python3 scripts/benchmarks/criterion_trends.py \
    --trend target/criterion-trends.json \
    --estimates target/estimates.json \
    --run-id "$GITHUB_RUN_ID" --host-id ci-linux --quiesced \
    --practical 0.03 --aa-noise 0.02 \
    --update --check
```

`--update` appends the run with host metadata and the quiesced flag;
`--check` exits `1` on a block and `0` otherwise. The trend JSON is the durable
record and should be committed or retained by the dedicated runner.

## Shared runners

A runner that is not quiesced (load per CPU above the profile threshold, a
competing benchmark/build process, or a non-performance governor) records
`quiesced: false`. Its measurements are still useful as advisory trend points,
but they cannot satisfy the two-consecutive-run blocking rule. Use
[quiesced-runner-profile.md](quiesced-runner-profile.md) to declare the host
expectations.

## Tests

```sh
python3 -m unittest discover -s scripts/benchmarks -p 'test_criterion_trends.py' -v
```

The fixture suite covers the max-threshold rule, per-benchmark overrides,
insufficient/warn/block transitions, advisory shared runs, host-baseline
selection, and the update/check CLI.
