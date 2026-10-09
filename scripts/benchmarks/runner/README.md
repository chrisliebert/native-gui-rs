# BENCH-002 runner

This standalone Python runner consumes the frozen
[`BENCH-001/1.0.0` contract](../../../docs/prds/competitive-task-benchmarks/contract-v1.md)
as read-only input. It does not build adapters, clear shared caches, start GUI
examples, or perform a benchmark campaign.

## Current capability boundary

The runner launches one explicitly named argv command per adapter/block, sends
the frozen task identity and seeded block order as a JSON start request on
stdin, and accepts JSON-lines markers on stdout. `ready`, `input`,
`first_action_ack`, `presentation`, and `complete` markers require positive host
`CLOCK_MONOTONIC_RAW` timestamps. Input events must name a supported input
path; presentation requires a compositor-confirmed or external
changed-region observer and a hashed evidence artifact; completion requires
both oracle success and durable output. Request-animation-frame, submission,
acknowledgement-only, Xvfb, and state-update markers do not qualify as
presentation.

An observer must supply calibration samples satisfying the frozen 1 ms
maximum error, 1% maximum overhead, and finer-than-effect resolution gates.
Host and observer clocks require hashed calibration records; Tauri additionally
requires frontend-clock calibration. Resource samples are accepted only from
a dedicated, empty-at-start Linux cgroup v2 scope with a contract-bounded
`memory.max`, `memory.current`, `memory.peak`, `cpu.stat`, and a complete
process/service identity inventory. The child is moved into that scope before
exec; descendants inherit ownership. Tauri must register every declared
webview/service role, and each registration must match a process identity in
the cgroup inventory. PID ancestry alone is not sufficient. No process-wide
or whole-system fallback is used. Where a host cannot supply those inputs, the raw result remains
`invalid`/`unsupported` with reasons and is never a zero-valued measurement.

Cache mode is mandatory and explicit: process-cold/warm-filesystem-cache is
the primary track; dedicated-host cold cache requires explicit host isolation;
offscreen diagnostics cannot become presentation rankings. The runner never
flushes or deletes shared caches.

## Commands and adapter protocol

```text
python3 scripts/benchmarks/runner/runner.py paired-order --task W1 --block 0 --session 0
python3 scripts/benchmarks/runner/runner.py run --manifest adapter-run.json --output raw/block-000.json
```

Fixture-only protocol checks may add `--synthetic`; this boolean is passed to
the child start request and cannot produce a scored result. The bundled
Python and standalone form fixtures reject native admission and label
simulated presentation `synthetic-fixture`. Real native adapters and calibrated
presentation observers are separate prerequisites (B-1067).

The manifest supplies task/framework/backend/renderer, explicit cache evidence,
block/session and the exact `paired-order` result, argv command and contract-
bounded timeout, complete host/build/adapter provenance, observer and host
clock calibrations (plus frontend calibration for Tauri), and the dedicated
cgroup path plus expected Tauri service roles for resource totals. The child
reads one compact JSON request from stdin, then emits one JSON object per line.
Its completion record includes frozen trace/dataset/oracle hashes, exact-work
and event counts, correctness, and durable-output evidence. Unknown protocol
noise, missing markers, wrong marker clocks, early exit, timeout, incomplete
attribution, or failed cleanup prevent a complete artifact.

Raw files are published by an atomic no-replace link, fsynced, and made
read-only. `.pending` files are never considered complete artifacts. A result
is marked complete only when all provenance, marker, observer, attribution,
process-cleanup, and contract gates pass; fixture runs are synthetic and can
never become measured results.

Focused deterministic tests:

```text
python3 -m unittest discover -s crates/native-gui/tests/benchmarks/runner -v
```

The suite resolves imports from the repository root after the workspace split.
On non-Linux hosts, seven process-instrumentation tests are explicitly skipped;
portable validation and adapter-state tests still run, including a test proving
that an unsupported host produces a diagnostic artifact without launching a
child. The process tests require Linux `/proc` and must run on that lane.
