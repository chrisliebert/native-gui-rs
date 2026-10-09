# RFC: Removing the `native-gui-core` `test_support` source-inclusion shim

**Status: design record - the refactor is explicitly *not* executed by this
document.** It defines the constraint, the evidence, the candidate designs, and
the acceptance gates for the work. Backlog: **B-890** part (c) fixed
2026-10-05; this document covers the deferred part (d), whose implementation is
tracked by a follow-up row. Related: **B-880** (introduced the shim), **B-882**
(doctest follow-ups that kept the `native-gui-mock` dev-dependency).

## Summary

`crates/native-gui-core` unit tests that drive the shared `Ui<B>` manager need a
concrete `Backend`. They use `crate::test_support::MockBackend`, which
`crates/native-gui-core/src/lib.rs` supplies by **source-including**
`crates/native-gui-mock/src/lib.rs` under native-gui-core's own crate identity:

```rust
#[cfg(test)]
extern crate self as native_gui_core;

#[cfg(test)]
#[doc(hidden)]
#[allow(unexpected_cfgs)]
#[path = "../../native-gui-mock/src/lib.rs"]
pub mod test_support;
```

This shim is the last piece of source-inclusion in the library and is the
subject of B-890 part (d).

## Why a plain dev-dependency cannot replace the shim

`native-gui-mock` is already an `native-gui-core` dev-dependency, yet `MockBackend` cannot be
used directly from native-gui-core's unit tests: the unit-test build links **two
distinct `native_gui_core` crates** - the one under test and the one that `native-gui-mock`
depends on. `native_gui_mock::MockBackend` therefore implements the *other* crate's
`Backend` trait, and `Ui::new(MockBackend::default())` fails with a trait-bound
mismatch. The obstacle is type identity, not crate layering, so no Cargo
dependency arrangement fixes it. The shim works because the included source is
compiled *inside* native-gui-core, where `native_gui_core` resolves to the crate under test.

## What part (c) fixed (2026-10-05)

The shim also dragged `native-gui-mock`'s own `#[cfg(test)] mod tests` into native-gui-core's
test build, compiling and running those tests a second time under native-gui-core's
crate identity. Part (c) removed the duplication without touching the shim: the
`native-gui-mock` tests moved to `crates/native-gui-mock/tests/modal_loops.rs`, an ordinary
integration test that links `native-gui-mock` as a normal dependency. The `#[path]`
included source now contains no test module.

Evidence:

| Command | Before | After |
|---|---|---|
| `cargo test -p native-gui-core` | `running 335 tests`, including `test_support::tests::*` (7 duplicated native-gui-mock tests) | `running 328 tests`, no `test_support::tests` |
| `cargo test -p native-gui-mock` | `running 7 tests` (unit) | `running 0 tests` (unit) + `running 7 tests` (`tests/modal_loops.rs`) |

The shim itself is unchanged, so part (d) - deleting
`extern crate self as native_gui_core` plus the `#[path]` include - remains open.

## Remaining scope (part d): drop the shim

The consumers of `crate::test_support::MockBackend` are four native-gui-core source
files. Their test modules are **unit** tests: they use `use super::*` and
private test helpers, so they cannot simply be copied into `crates/native-gui/tests/`
as integration tests.

| File | `MockBackend` references | Private test helpers |
|---|---|---|
| `crates/native-gui-core/src/ui.rs` | 147 | `CustomMeasuringBackend` (10 references), `use super::*` |
| `crates/native-gui-core/src/declarative.rs` | 36 | `use super::*` |
| `crates/native-gui-core/src/bindings.rs` | 5 | `use super::*` |
| `crates/native-gui-core/src/advanced.rs` | 3 | `use super::*` |

## Candidate designs

### Option A - extract the shared surface into a new backend-contract crate

Move `Backend` and the shared model types (`WidgetId`, `WidgetKind`,
`WidgetSpec`, `UiEvent`, `Color`, ...) into a new leaf crate (for example
`native-gui-backend`) that both `native-gui-core` and `native-gui-mock` depend on. Then
`native-gui-core`'s trait and `native-gui-mock`'s impl refer to the same crate, so a plain
dev-dependency reaches the unit tests and the shim (and the `extern crate self`
trick) disappear.

- Pros: removes source-inclusion permanently; the "shared surface" gains its
  own home; helps any future backend.
- Cons: the largest blast radius of the options - every `crate::` path in
  native-gui-core's ~30 modules and every backend would move or gain a re-export;
  touches all four backend crates plus the `native-gui` facade; needs a compatibility
  re-export layer so `native_gui::*` paths do not break.
- Risk: high. A crate-boundary refactor of this size is not a one-sitting lane.

### Option B - relocate the MockBackend-consuming unit tests to `crates/native-gui/tests/`

Move the four test modules to integration tests in the `native-gui` facade crate,
where `native_gui_mock::MockBackend` and the (re-exported) `native_gui_core` types share one
crate identity.

- Pros: no new crate; `native-gui` already depends on both native-gui-core and native-gui-mock.
- Cons: the tests are unit tests that reach into private internals
  (`super::*`, `CustomMeasuringBackend`, private `Ui` fields). Rewriting them
  against the public API is a large, behavior-sensitive surgery (147
  `MockBackend` references in `ui.rs` alone) and risks losing coverage of
  internals that public tests cannot reach.
- Risk: high for the `ui.rs` module; moderate for the other three.

### Option C - a crate-local test backend in native-gui-core

Define a minimal mock backend inside native-gui-core's own `#[cfg(test)]` module and
stop including native-gui-mock at all.

- Pros: smallest blast radius; no crate-boundary change.
- Cons: duplicates MockBackend behaviour (the recording surface the tests
  assert on: `shown`, `created`, `row_writes`, `modal_loop_*`, ...), which is
  exactly the drift B-880 avoided; two mocks to keep in sync.
- Risk: medium, and a maintenance liability.

### Option D - keep the shim (status quo, with part (c) fixed)

- Pros: zero code risk; the two known costs are now bounded - the shim is
  `#[doc(hidden)]` and test-only, and part (c) already removed the duplicate
  test compilation.
- Cons: source-inclusion remains an unusual construct a contributor must
  understand; it constrains how `native-gui-mock/src/lib.rs` may be edited (for
  example, it must not gain unconditional `#[cfg]`-gated items that break the
  included build).

## Recommendation

Adopt **Option D for now**. Part (c) has already removed the concrete defect
(duplicate tests), so the remaining cost is stylistic plus a documented editing
constraint. Revisit **Option A** if and when a backend-contract crate is
planned for other reasons; that is the only option that removes the shim
cleanly without duplicating behaviour or rewriting private-access tests.

If Option A is later chosen, this document's consumer table and gates are the
starting plan.

## Acceptance gates for whichever option is chosen

Any shim-removal change must keep every gate green, with no behavior change:

- `cargo test -p native-gui-core` (no `test_support::tests` entries)
- `cargo check -p native-gui-core --all-targets --all-features`
- `cargo test -p native-gui-core --doc`
- `cargo test`
- `cargo check --examples`
- `python scripts/check_all.py`

The change must be additive in public API terms (no public path removed
without a compatibility re-export) and must not alter runtime behavior.
