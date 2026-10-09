# Shared Rust task computation

This standalone crate implements the frozen W1 form computation for
[BENCH-001/1.0.0](../../../docs/prds/competitive-task-benchmarks/contract-v1.md)
(B-1069, child of B-1068). It stays outside the default workspace.

`FormState` owns ten groups of four typed fields. `Action::from_record` reads
the frozen JSON-array actions; `apply` checks field kinds, indexes, choices,
navigation and dimensions before mutation. Empty text and out-of-range
integers remain visible and disable Save, with exact `required` / `range`
errors. Save records the trimmed field-ordered snapshot only when valid.
The core does not write files or announce durable output; native adapters must
perform and verify atomic persistence themselves.

```bash
cargo test --manifest-path scripts/benchmarks/task-core/Cargo.toml
cargo clippy --manifest-path scripts/benchmarks/task-core/Cargo.toml --all-targets -- -D warnings
```

The diagnostic binary consumes one action per input line and emits one state
snapshot per accepted action. Invalid input returns an explicit nonzero error,
not a success-shaped snapshot. It emits no runner measurement markers.

The independent Python conformance suite compares all 1,065 frozen action
checkpoints with its existing `FormState`, including validation, enabled Save,
focus, geometry and final normalized bytes:

```bash
python3 -m unittest discover -s crates/native-gui/tests/benchmarks/runner -v
```

W2/W3 computation, native UI adapters, observer calibration and scored campaigns
remain separate work. A shared-state test is not native runtime evidence or a
performance result.
