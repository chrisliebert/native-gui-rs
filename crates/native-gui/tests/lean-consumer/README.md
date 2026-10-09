# Isolated lean consumer and size probe

This fixture has its own workspace and no dev-dependencies. A root workspace
build can unify `full` through other members, so it is **not** evidence of a
lean consumer. The `lean_consumer` integration test checks this fixture's graph
and resolved core feature sets.

```sh
cargo check --manifest-path crates/native-gui/tests/lean-consumer/Cargo.toml --no-default-features
cargo check --manifest-path crates/native-gui/tests/lean-consumer/Cargo.toml --features full
cargo tree --manifest-path crates/native-gui/tests/lean-consumer/Cargo.toml --no-default-features -e normal,features
cargo build --manifest-path crates/native-gui/tests/lean-consumer/Cargo.toml --profile release-small --features mock
cargo build --manifest-path crates/native-gui/tests/lean-consumer/Cargo.toml --profile release-small --features cocoa-backend
```

The three-widget workload mirrors `tools/size-probe`. Its existing
`measure.py::build_and_measure` function accepts this fixture's manifest, so
the same builder, binary locator, size measurement, and smoke runner can be
used without changing shared tooling. For the Mock measurement, map
`feature_flag_for_backend("mock")` to `["--features", "mock"]`; Cocoa uses the
existing `cocoa-backend` mapping unchanged. Mock smoke constructs/shows the
three widgets and exits. Native measurements must use `smoke=False`: the
native-only binary opens a real window and must not be launched unattended.

`release-small` exactly matches the root profile (`s`, fat LTO, one codegen
unit, abort, strip). The bare consumer has no backend and does not exercise a
UI; its binary size is not a GUI size claim.

On 2026-10-07, B-1022's isolated stripped Mock probe measured:

| Dependency step | Bytes |
| --- | ---: |
| Baseline: inherited core defaults, mandatory Mock | 335,888 |
| Root core default opt-out, backend defaults retained | 335,888 |
| Backends use only core display enumeration | 335,808 |
| Facade Mock optional, explicitly selected by fixture | 335,792 |

The final native-only Cocoa binary linked at **734,528 bytes** on
`aarch64-apple-darwin`, without Mock or serde in its graph; it was not launched.
Small linked-byte deltas do not imply large savings: LTO already eliminated
unused module code. The principal improvement is the effective compile-time
feature/dependency graph, not a claimed binary-size percentage.
