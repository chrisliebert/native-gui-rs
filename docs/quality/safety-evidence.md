# Safety Evidence (RBE-001)

Formal tool evidence over the library's safety boundary — the confirmation
defense's Mandatory Revision 2 (backlog **B-462**, supersedes the Mock-only
B-335). `scripts/safety_evidence.sh` defines and runs the lanes; this document
records the results, the exact commands, and what is excluded.

## The safety boundary

Unsafe-block counts measured 2026-09-23 (`unsafe {` occurrences; the shared core
and Mock are written entirely in safe Rust, and all FFI is confined to the
backend lanes):

| Surface | Unsafe blocks | Lane size (lines) | Tooling |
|---|---:|---:|---|
| Shared core (`crates/native-gui-core/src/lib.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/properties.rs`, …) | 0 | — | Miri (UB oracle) |
| Mock backend (`crates/native-gui-mock/src/lib.rs`) | 0 | 1,171 | Miri |
| Win32 backend (`crates/native-gui-win32/src/lib.rs`) | 413 | 15,648 | ASan |
| GTK backend (`crates/native-gui-gtk/src/lib.rs`) | 8 | 4,804 | ASan, LSan |
| Cocoa backend (`crates/native-gui-cocoa/src/lib.rs`) | 122 | 5,724 | — (see the audit below) |
| `UiProxy` async path (`crates/native-gui-core/src/async_ui.rs`) | 0 | — | TSan |

The Win32 and Cocoa rows were re-measured 2026-09-25 for the B-335 audit
(same method: `unsafe {` occurrences); the earlier 2026-09-23 counts were 300
and 100. The audit below reviews the current text of both files.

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
# equivalent manual form (raster tests excluded by default; NATIVE_GUI_MIRI_FULL=1
# runs the complete suite):
cargo +nightly miri test --lib -- --skip artprov --skip stock_icon
```

| Run | Host | Result |
|---|---|---|
| 2026-09-23 | WSL Ubuntu 24.04 (aarch64-unknown-linux-gnu), rustc 1.100.0-nightly (330d31712 2026-09-17), `miri` component | **PASS** — `213 passed; 0 failed; 0 ignored; 10 filtered out` with two provenance warnings from the pre-cutover external layout dependency (see Findings) |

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

- **Dependency provenance warning.** Miri reported `warning: integer-to-pointer
  cast` from the pre-cutover external layout dependency (`src/style/compact_length.rs:77` and `:84`, reached
  through `Ui::compute_layout`): that external crate tagged `CompactLength` values through
  exposed-provenance casts. Miri keeps checking, but warns it may miss pointer
  bugs behind that cast; `MIRIFLAGS=-Zmiri-strict-provenance` would turn the
  warning into a hard error. The casts were in that dependency, not in this
  crate's own code — recorded as a supply-chain note and an upstream/upgrade
  candidate. *(Resolved 2026-10-10 (`B-1100`/`B-1119`): the repository-owned
  layout engine in `crates/native-gui-core/src/layout/` replaced the pre-cutover
  external layout crate with 100% safe Rust and zero exposed-provenance casts.)*
- **Interpreter cost of raster math.** The `artprov` tests and the UI
  stock-icon resolution test render whole icon sets with 4×4 supersampling;
  each takes many minutes under the interpreter while carrying no unsafe or
  FFI. The default lane skips them (`NATIVE_GUI_MIRI_FULL=1` runs the complete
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

## Unsafe FFI audit (B-335 / DEFENSE-010, 2026-09-25)

Read-only audit of every `unsafe` block in the two native backends (Concurrency & Async Systems Reviewer Q3.2). No production code was changed. Snapshot: the working tree of
2026-09-25 01:56 UTC (the Win32 file was under concurrent B-332 edits, so
quoted line numbers are those of the snapshot).

| Surface | `unsafe {` blocks | `unsafe fn` | `unsafe extern` | Lines |
|---|---:|---:|---:|---:|
| `crates/native-gui-win32/src/lib.rs` | 413 | 67 | 12 | 15,648 |
| `crates/native-gui-cocoa/src/lib.rs` | 122 | 45 | 0 | 5,724 |

Method: mechanical census of the ownership-relevant calls (`SetPropW` 33 /
`GetPropW` 69 / `RemovePropW` 25; `SetWindowLongPtrW` 12 /
`GetWindowLongPtrW` 26 / `CallWindowProcW` 6; `CreateSolidBrush` 13 /
`DeleteObject` 28; 5 `transmute`, 21 `from_raw`; Cocoa: 376 `msg_send!`, zero
`forget`/`from_raw`/`transmute`) plus a line-by-line review of every ownership
family below.

### Win32 verdicts

1. **Window properties are the ownership slots.** Every property carrying an
   allocation has exactly one reclamation path: `NATIVE_GUI_A11Y`
   (`drop_a11y_snapshot`, called from the standard-control subclass and from
   `window_proc`'s `WM_DESTROY`), `NATIVE_GUI_CANVAS_SCENE` / `NATIVE_GUI_CANVAS_SURFACE` /
   `NATIVE_GUI_TOOLBAR_TIPS` (replace-then-drop on set, dropped in `WM_DESTROY`),
   `NATIVE_GUI_IMAGE_ASSET` (decode first, then swap and delete the previous
   bitmap; freed in `remove()`), `NATIVE_GUI_BG_BRUSH` / `NATIVE_GUI_LINK_FONT` (GDI
   objects deleted on replace and in `remove()`), `NATIVE_GUI_IME_RESULT`
   (create-or-reuse with a reclaim-on-attach-failure arm, freed when drained
   and on destruction), `NATIVE_GUI_CONTROL_FONT` (borrowed handle owned by
   `theme_fonts`). Flag-only properties (`NATIVE_GUI_LINK`, `NATIVE_GUI_CLOSE_GUARD`,
   `NATIVE_GUI_DEMO_CUBE`) and packed color properties carry no allocation.
2. **`GWLP_USERDATA` thin pointer** holds exactly one type, `DataGridState`:
   written by `grid_state_or_create` / `set_data_grid_model` (the replace path
   reclaims the previous box), freed in `data_grid_window_proc`'s `WM_DESTROY`;
   every read site belongs to the DataGrid window family.
3. **Subclasses** (six install sites: link static, standard-control
   accessibility, text input, grid editor, data-grid list, DataGrid create)
   park the previous `WNDPROC` in a property and forward through
   `CallWindowProcW`; the `transmute` sites are the standard
   integer-to-fn-pointer recurrence, and every procedure falls back to
   `DefWindowProcW` when the property is missing. Code-pointer properties live
   and die with their window, so no cached handle survives `DestroyWindow`.
4. **GDI handles** are created and deleted per use or per widget: the
   DIB-section failure path frees the bitmap, icon decoding deletes the
   `GetIconInfo` bitmaps, paints restore `SelectObject` state and delete their
   pens/brushes/fonts, and `remove()` frees the per-widget objects.
5. **COM**: `CoInitializeEx` / `CoUninitialize` are paired - one pair per
   backend instance, plus test-scoped pairs guarded by the boolean result
   (which also covers `RPC_E_CHANGED_MODE`); `IAccessible::from_raw` consumes
   the reference oleacc returns, `cast::<IDispatch>()` holds its own;
   `VARIANT` dispatch values go through `ManuallyDrop`; every returned string
   buffer reaches `CoTaskMemFree`; the autocomplete object is disabled before
   its binding is dropped.
6. **Clipboard**: `OpenClipboard` / `CloseClipboard` pair around a closure
   that runs on both paths; the read side bounds its slice by `GlobalSize` and
   stops at the first NUL.

Resolved (B-556, fixed 2026-09-25 by the L1 win32 lane):
`attach_background_brush` now uses `apply_widget_font`'s create-then-swap
order - the replacement `CreateSolidBrush` is created and stored in
`NATIVE_GUI_BG_BRUSH` before the previous handle is released, and a failed store
releases the replacement and keeps the previous (still-live) brush attached -
so no path can park a freed handle in the property. The `WM_DESTROY` and
`remove()` reclamation sites now also `RemovePropW` the slot after
`DeleteObject`, matching `detach_background_brush`. Runtime evidence:
`background_brush_swap_releases_the_previous_handle` (after a swap the
property names a live brush and the previous handle is released only once the
replacement is stored) and the extended
`gdi_exhaustion_surfaces_as_typed_errors_and_recovers` (under a filled GDI
quota the failed replacement leaves the previous, still-live brush attached).
GDI calls on deleted handles fail softly, so memory safety was never at stake,
but the degraded-rendering window under GDI exhaustion is now closed.

### Cocoa verdicts

1. **No pointer laundering:** the file contains zero `from_raw`,
   `mem::forget`, `ManuallyDrop`, or `transmute` sites; all Objective-C interop
   goes through `msg_send!` with typed selectors.
2. **Retain/release balance** is a consistent, documented convention: `+1`
   objects are created with `new` / `alloc` + `init`, stored on the widget
   entry (`event_object`) or in a backend map, and released in `remove()` or
   `Drop`; AppKit's non-owning references (delegates, targets, data sources)
   are cleared before release, and ownership transfers are commented in place
   ("the view retains it", "the scroll view retains its document view").
3. **Delegates and observers**: action targets, window delegates, table
   bridges, completion delegates, menu targets, display observers, and the
   appearance observer all have an identified owner and a release site;
   `Drop` drains every map, and `uninstall_display_observer` deregisters from
   the notification center before releasing.
4. **Strings and collections**: `make_nsstring` returns `+1` and every caller
   releases; row identities are retained when stored and released by
   `release_identities` / `remove`; `autorelease` appears only where a
   run-loop pool is guaranteed.

Residual (filed as B-557): `Drop` releases widget views before uninstalling
screen observers, while `remove()` uninstalls the observer first. Teardown is
single-threaded with no event dispatch, so the Drop order is not reachable in
practice; matching `remove()`'s order would close the last theoretical window.

### Miri availability on this host (2026-09-25)

The nightly toolchain was present but without the `miri` component;
`rustup component add miri --toolchain nightly` succeeded, so Miri is now
locally installable on this host. A first `cargo +nightly miri test --lib` was
launched at 01:56 UTC on the shared twelve-lane host, but it never progressed
past the shared target-directory build lock (`cargo-miri` had used ~0.08 s of
CPU after ten minutes and no Miri sysroot was created), so it was killed
rather than left holding the lock. Recorded as an availability + contention
outcome, not as a run. Two facts stay part of the record: the shared tree was
mid-edit by another lane during the attempt, and the new `ureq`
dev-dependency (B-309) pulls `rustls`/`ring`, whose aarch64-windows build needs
clang and whose native code Miri cannot interpret — the CI `safety-miri` cell
runs on ubuntu and must be re-checked after that dependency landed (B-553).
The operative evidence remains the 2026-09-23 WSL run (213 tests passed; see
Findings above) and the CI job; a local re-run needs a quiesced host.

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
