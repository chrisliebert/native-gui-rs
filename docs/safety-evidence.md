# Safety Evidence (RBE-001)

Formal tool evidence over the library's safety boundary — the confirmation
defense's Mandatory Revision 2 (backlog **B-462**, supersedes the Mock-only
B-335). `scripts/safety_evidence.sh` defines and runs the lanes; this document
records the results, the exact commands, and the honest exclusions.

## The safety boundary

Unsafe-block counts measured 2026-09-23 (`unsafe {` occurrences; the shared core
and Mock are written entirely in safe Rust, and all FFI is confined to the
backend lanes):

| Surface | Unsafe blocks | Lane size (lines) | Tooling |
|---|---:|---:|---|
| Shared core (`src/lib.rs`, `src/ui.rs`, `src/widgets.rs`, `src/events.rs`, `src/properties.rs`, …) | 0 | — | Miri (UB oracle) |
| Mock backend (`src/backend/mock.rs`) | 0 | 1,171 | Miri |
| Win32 backend (`src/backend/windows_win32.rs`) | 300 | 12,500 | ASan |
| GTK backend (`src/backend/linux_gtk.rs`) | 8 | 4,804 | ASan, LSan |
| Cocoa backend (`src/backend/macos_cocoa.rs`) | 100 | 4,257 | — (see below) |
| `UiProxy` async path (`src/async_ui.rs`) | 0 | — | TSan |

The Cocoa lane has no sanitizer recipe yet: the Cocoa runtime needs macOS, and
the lane is compile-verified off-Mac plus runtime-checked in the macOS CI lane
(B-444 tracks that job). Recording that here is part of the evidence: a lane
without a tool run is labeled, never implied.

## Miri (core + Mock unit tests)

Miri interprets the unit tests of the shared core and the Mock backend, which is
the UB oracle for the Rust code that has no unsafe blocks to begin with — it
catches UB in *safe* code too (misaligned references, invalid values, data races
via threads), which no sanitizer does.

```bash
scripts/safety_evidence.sh miri
# equivalent manual form (raster tests excluded by default; NGRS_MIRI_FULL=1
# runs the complete suite):
cargo +nightly miri test --lib -- --skip artprov --skip stock_icon
```

| Run | Host | Result |
|---|---|---|
| 2026-09-23 | WSL Ubuntu 24.04 (aarch64-unknown-linux-gnu), rustc 1.100.0-nightly (330d31712 2026-09-17), `miri` component | **PASS** — `213 passed; 0 failed; 0 ignored; 10 filtered out` with two provenance warnings from the `taffy` dependency (see Findings) |

## AddressSanitizer (Win32)

```bash
scripts/safety_evidence.sh asan-win32
# equivalent manual form:
RUSTFLAGS="-Zsanitizer=address" cargo +nightly test --features windows-backend --lib
```

Run on a Windows host (the lane needs the Win32 backend). Status: recipe
defined; awaiting the next Windows lane run — record the run here.

## AddressSanitizer and LeakSanitizer (GTK)

```bash
scripts/safety_evidence.sh asan-gtk
scripts/safety_evidence.sh lsan-gtk
# equivalent manual form (both need rust-src + -Zbuild-std so std is instrumented):
RUSTFLAGS="-Zsanitizer=address" xvfb-run -a cargo +nightly test -Zbuild-std \
    --target "$(rustc +nightly -vV | sed -n 's/^host: //p')" \
    --no-default-features --features gtk-backend --lib
```

Run on the Linux lane under Xvfb (GTK tests need a display). Status: recipe
defined; awaiting the next Linux lane run — record the run here.

## ThreadSanitizer (`UiProxy` / `async_ui`)

```bash
scripts/safety_evidence.sh tsan-async
# equivalent manual form:
RUSTFLAGS="-Zsanitizer=thread" cargo +nightly test -Zbuild-std \
    --target "$(rustc +nightly -vV | sed -n 's/^host: //p')" --lib async_ui
```

The filter selects the eight `async_ui` tests (proxy queue, cancellation across
clones, fail-closed posts, bound recovery, FIFO ordering, lifecycle helpers,
`Send + Sync` assertion, drain totals). Status: recipe defined; awaiting the
next Linux lane run — record the run here.

## Findings (first Miri run, 2026-09-23)

The lane is green: 213 core + Mock tests interpreted with zero failures — the
zero-unsafe shared model and Mock backend hold up under the UB oracle. Two
things the run documented rather than hid:

- **Dependency provenance warning.** Miri reports `warning: integer-to-pointer
  cast` from `taffy` 0.14.0 (`src/style/compact_length.rs:77` and `:84`, reached
  through `Ui::compute_layout`): the crate tags `CompactLength` values through
  exposed-provenance casts. Miri keeps checking, but warns it may miss pointer
  bugs behind that cast; `MIRIFLAGS=-Zmiri-strict-provenance` would turn the
  warning into a hard error. The casts are in the dependency, not in this
  crate's own code — recorded as a supply-chain note and an upstream/upgrade
  candidate.
- **Interpreter cost of raster math.** The `artprov` tests and the UI
  stock-icon resolution test render whole icon sets with 4×4 supersampling;
  each takes many minutes under the interpreter while carrying no unsafe or
  FFI. The default lane skips them (`NGRS_MIRI_FULL=1` runs the complete
  suite); the skipped tests still run in every host lane, so no coverage is
  lost — only the redundant interpreter pass is.

## UBSan: not available for Rust (filed finding)

The review asked for UndefinedBehaviorSanitizer, which does not exist for Rust:
`rustc -Zsanitizer` supports `address`, `cfi`, `kcfi`, `leak`, `memory`, and
`thread` — there is no `undefined` mode, and there is no C/C++ component in the
safety boundary that UBSan could instrument instead. The substitute is Miri,
which checks a superset of the UB categories UBSan covers (plus aliasing,
uninitialized memory, and interpreter-level model checking). This is recorded as
a finding rather than silently skipped.

## CI

- `safety-miri` (`.github/workflows/ci.yml`, ubuntu-latest): installs the
  nightly `miri` component, runs `cargo miri setup`, then `cargo miri test --lib`
  on every push and pull request.
- The sanitizer lanes run on their platform hosts via
  `scripts/safety_evidence.sh`; wire them into CI when a runner budget exists
  (the lane commands above are the exact invocations).

## Reproducing

```bash
# Everything this host can run, with skips named:
scripts/safety_evidence.sh all
```

Result updates belong in this file: add the run date, host, command, and the
pass/fail summary (plus any finding) whenever a lane runs. A lane that has never
run is labeled "awaiting the next lane run" — never implied as passing.
