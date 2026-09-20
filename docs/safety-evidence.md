# Safety Evidence — RBE-001

Navigation: [documentation map](README.md) | [test plan](test-plan.md) | [testing matrix](testing-matrix.md) | [claim-to-evidence ledger](claim-evidence-ledger.md)

Formal safety evidence for the confirmation defense's Mandatory Revision 2
(RBE-001; backlog B-462). The original B-335 scope was Mock-only; this widens
it to the full safety boundary — the core + Mock library, the GTK backend, and
the `UiProxy` async path. Lanes are executed by `scripts/safety_evidence.sh`
and the results are recorded below.

## Lanes

| Lane | Surface under test | Tool |
|------|--------------------|------|
| `miri-lib` | `cargo test --lib` (default features — core + Mock) | Miri |
| `asan-gtk` | `cargo test --lib --features gtk-backend` | AddressSanitizer (leak checking disabled; the LSan lane owns leaks) |
| `ubsan-gtk` | — | **Documented skip** — rustc has no UndefinedBehaviorSanitizer (finding 1) |
| `lsan-gtk` | `cargo test --lib --features gtk-backend` | LeakSanitizer with `scripts/lsan_suppressions.txt` |
| `tsan-async` | `cargo test --lib -- async` (the `async_ui` / `UiProxy` tests) | ThreadSanitizer with `-Zbuild-std` |
| `win32-asan` | Win32 backend | Not runnable off-Windows — per-OS CI follow-up (see Platform coverage) |

## How to run

```bash
rustup toolchain install nightly --component miri
rustup +nightly component add rust-src
bash scripts/safety_evidence.sh              # all host lanes
bash scripts/safety_evidence.sh miri-lib     # or pick individual lanes
```

- Needs a nightly toolchain; the Miri and TSan lanes additionally use `rust-src`.
- GTK lanes need a display: the live session is used when `DISPLAY` is set,
  otherwise `xvfb-run` (as CI does).
- cargo-nextest is used when installed (process-per-test isolation, parallel);
  without it the script falls back to serial cargo invocations.
- Every lane writes `target/safety-evidence/<lane>.log` plus `summary.txt`
  (git-ignored). `LANE_TIMEOUT` (default 3600 s) caps each lane.
- `.github/workflows/safety-evidence.yml` runs the same script weekly and on
  demand.

## Results — 2026-09-19

Evidence run against commit `753557c` on `chris-rtx`
(Linux `x86_64-unknown-linux-gnu`, Xorg `:0.0`), rustc 1.100.0-nightly,
miri 0.1.0.

| Lane | Result | Detail |
|------|--------|--------|
| `miri-lib` | PASS | 223/223 tests (3 slow); 923.9 s — the raster test `artprov::tests::every_role_resolves_every_size_and_mode` alone takes 923.9 s |
| `asan-gtk` | PASS | 253/253 tests; 68.0 s |
| `ubsan-gtk` | SKIPPED | rustc rejects `-Zsanitizer=undefined`; UB coverage comes from Miri |
| `lsan-gtk` | PASS | 253/253 tests; 47.3 s, with suppressions |
| `tsan-async` | PASS | 8/8 `async_ui` tests; instrumented std built in 17.8 s |

No sanitizer findings were reported on the exercised paths in this pass.

## Findings

1. **rustc has no UndefinedBehaviorSanitizer.** `-Zsanitizer=undefined` is
   rejected; the supported list is address, cfi, dataflow, hwaddress, kcfi,
   kernel-address, kernel-hwaddress, leak, memory, memtag, safestack,
   shadow-call-stack, thread, realtime. Substitute coverage: the `miri-lib`
   lane (Miri checks UB, including data races, on everything it executes). A
   C/FFI component would need its own instrumented build for UBSan.
2. **The GTK stack reads as leaky at process exit.** Before suppressions, all
   30 GTK tests failed the `lsan-gtk` lane with reports whose stacks are
   entirely system-library frames (fontconfig via libexpat, Pango font maps,
   GTK/GObject type registration — process-lifetime caches). With
   `scripts/lsan_suppressions.txt` suppressing those six libraries the lane
   passes; a leak without a system-library frame still fails it. Review the
   list when libgtk is upgraded. The pre-suppression failure report is kept
   alongside the lane logs (`lsan-gtk.pre-suppression.log`).
3. **ThreadSanitizer needs an instrumented standard library.** Without
   `-Zbuild-std` the build fails on the sanitizer ABI-mismatch lint (prebuilt
   std components such as `panic_unwind` differ from the instrumented graph).
   The lane builds std with the sanitizer.
4. **GTK tests cannot run through a threaded libtest harness.** gtk4-rs
   forbids initializing GTK from a second thread and libtest gives every test
   its own thread. Lanes use nextest (process-per-test); the no-nextest
   fallback runs each `backend::linux_gtk::tests` case in its own cargo
   process.

## Platform coverage

- **Windows** — the Win32 ASan/UBSan lanes need a Windows host. The
  `win32-asan` lane name resolves to an explicit skip note off-Windows; a
  Windows CI job can grow from the same script and findings recorded here.
- **macOS** — cross-target compilation is covered by the macOS verification
  lanes; sanitizer execution needs macOS CI runners and is tracked with the
  macOS runtime-lane work (B-444).

## Related

- [unsafe-audit.md](unsafe-audit.md) — the code-level companion: inventory of
  every `unsafe` block and the ownership invariants behind the FFI boundaries
  these lanes cannot execute (B-335, DEFENSE-010).
- [test-plan.md](test-plan.md) — the L0–L4 taxonomy this evidence extends.
- [claim-evidence-ledger.md](claim-evidence-ledger.md) — evidence-level
  vocabulary used for public claims.
- Backlog: B-462 (this item), B-335 (the audit half; its tool scope was
  superseded by this item), B-539 (platform runtime audits).
