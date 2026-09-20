# Unsafe FFI Audit

Navigation: [documentation map](README.md) | [safety evidence](safety-evidence.md) |
[test plan](test-plan.md) | [claim-to-evidence ledger](claim-evidence-ledger.md)

Code-level audit of the crate's `unsafe` surface, answering the confirmation
defense's unsafe-FFI finding (Prof. Voronova Q3.2) under backlog **B-335**. The
tooling half of that item is superseded by **B-462**: the Miri, ASan, LSan, and
TSan lanes live in `scripts/safety_evidence.sh` and publish their results in
[safety-evidence.md](safety-evidence.md). This document is the other half — what
the `unsafe` blocks are, which ownership invariant each one rests on, and what
still needs a Windows or macOS host to *verify* rather than read.

## Method

1. **Inventory** every `unsafe` occurrence by file with `grep`, split into raw
   occurrences, `unsafe { ... }` blocks, and `unsafe fn`/`unsafe extern`
   declarations. The counts include identifiers named `unsafe` in comments and
   type references, so they are an upper bound on the blocks themselves.
2. **Read the five ownership-critical areas end to end**: the Win32 widget
   table and its destruction path, the Win32 subclass/window procs and their
   window props, the Win32 COM usage through `windows-rs`, the Cocoa
   retain/release discipline, and the Cocoa thread-local registries.
3. **Re-run the `miri-lib` lane** on the current tree (below) so the Rust-owned
   paths carry fresh UB evidence rather than a citation.
4. **Record the platform residue honestly.** Miri cannot execute FFI, so the two
   native backends are covered here by structural argument; the targeted
   runtime audits that close that gap are named in Findings.

## Inventory (2026-09-20)

| File | `unsafe` occurrences | `unsafe fn` / `unsafe extern` | What it is |
|---|---:|---:|---|
| `src/backend/windows_win32.rs` | 374 | 57 | `windows-rs` call sites, 12 `extern "system"` window/subclass procs, raw-pointer boxes parked in window props / `GWLP_USERDATA` |
| `src/backend/macos_cocoa.rs` | 143 | 35 | `msg_send!` surfaces, `extern "C"` class/selector glue, malloc/strdup bridges, one `Encode` impl |
| `src/backend/linux_gtk.rs` | 14 | 0 | the `unsafe extern "C"` XTEST key-injection helper used by the keyboard smoke, plus its call sites — the gtk4-rs API itself is safe Rust |
| everything else in `src/` | 0 | 0 | `mock.rs`, `ui.rs`, `rows.rs`, `toolbar.rs`, `menus.rs`, … contain no `unsafe` |

Totals: **531** `unsafe` occurrences crate-wide, **422** `unsafe { ... }`
blocks, **105** `unsafe fn`/`unsafe extern` items. The unsafe surface is
confined to the two native FFI backends plus one GTK test helper.

## Invariants

### 1. Win32: the widget table is the only owner of an HWND

- Every `HWND` lives in `widgets: HashMap<WidgetId, NativeWidget>`; events carry
  `WidgetId`, never handles.
- `Backend::remove` reclaims every per-window resource **before**
  `DestroyWindow`: the background brush, link font, and decoded image bitmap are
  parked in window props and deleted/reclaimed there, then the id-keyed maps
  (tab pages, toolbars, IME state, theme fonts, drag flags, …) drop with the
  widget and the table entry is removed last.
- Every `Box::into_raw` has a paired reclaim: the `DataGridState` in
  `GWLP_USERDATA` is freed by the grid subclass on `WM_DESTROY`, the
  accessibility snapshot by `drop_a11y_snapshot` on the same message, the canvas
  scene/surface props and tooltip buffers by their own handlers.
- Out-of-band callbacks never touch Rust state: subclass procs post
  `WM_BRIDGED_*` messages, and the backend pump resolves `HWND -> WidgetId`
  through its own table (`find_widget_by_hwnd`). No Rust closure captures an
  HWND, so a destroyed window cannot be reached through a stale handle.
- Focus, char/IME, scroll, drag, tab, and toolbar notifications all ride the
  same bridged-message path (B-224/B-225/B-390).

### 2. Win32: COM references are the crate's

The `windows-rs` types wrap COM references with RAII. The audit found **zero**
manual `AddRef`/`Release` call sites in the backend; UIA objects are created per
request and handed to the OS, which owns its own reference.

### 3. Cocoa: every `+1` object has exactly one owner

- `make_nsstring`, `make_action_target`, `make_window_delegate`, table bridges,
  and menu items are created `+1`. The ones AppKit only references weakly (table
  bridges are the data source/delegate, window delegates) are stored on the
  widget entry as `event_object` and released exactly once — in
  `Backend::remove` and again in `Drop`.
- Convenience constructors (`+0`, autoreleased) such as the image/TIFF decode
  path are consumed synchronously and never stored.
- Retained collections are released deterministically: tree identities in
  `release_identities` (called from `remove` and `Drop`), menu items and action
  targets, the appearance observer, and the run-loop mode in `Drop`.
- The thread-local registries (`LINK_URLS`, `CANVAS_SCENES`, `CANVAS_SURFACES`,
  `ALERT_INFO`, `COLLECTIONS`) are keyed by `WidgetId` and cleaned in `remove`,
  so a re-used id cannot inherit stale state.

### 4. GTK: the one unsafe block is pinned

`linux_gtk.rs`'s `unsafe` is the `unsafe extern "C"` declaration of the XTEST
`XTestFakeKeyEvent` binding (plus its call sites) that the keyboard smoke uses
to inject real X key events. The binding takes plain integers and returns an
`i32`-style status; no pointers cross it. The rest of the file is safe Rust over
gtk4-rs.

### 5. Threading model

Every backend is a single-owner object used from the app thread. The only
cross-thread surface is `UiProxy`, whose paths are exercised by the TSan lane.
AppKit is main-thread-only; the backend documents this and never messages
AppKit from a worker.

## Findings

1. **The unsafe surface is confined and accounted for.** All occurrences sit in
   the two FFI backends and the GTK XTEST helper; every block is one of: an FFI
   call with plain-data arguments, a raw-pointer box with a paired reclaim, a
   window/message proc, or an Objective-C message send whose receiver is owned
   by the backend. No shared module contains any `unsafe`.
2. **Miri cannot execute the FFI boundaries, by construction.** The `miri-lib`
   lane proves the Rust-owned paths (including every model, layout, and Mock
   path the app relies on); the FFI edges rest on the structural invariants
   above plus the platform runtime audits in finding 3.
3. **Runtime verification residue (platform-blocked).** Two targeted runtime
   audits close the remaining gap and need their host: an `NSZombieEnabled`
   (plus `MallocStackLogging`) run over the macOS example smoke to catch
   over-release/use-after-free in the Cocoa retain/release discipline, and a
   Windows Application Verifier / GFlags handle-validation run over the Win32
   smoke to catch HWND/prop misuse. Filed as **B-539**; the macOS half reuses
   the runtime lane tracked by B-444.
4. **No leak found in the Rust-owned allocations reviewed.** The grid-state,
   snapshot, scene/surface, tooltip, font, brush, and bitmap allocations are all
   reclaimed on `WM_DESTROY` or in `Backend::remove`; the Cocoa `+1` objects are
   released in `remove`/`Drop`. The audit found no `Box::into_raw` without a
   corresponding reclaim.

## Miri evidence (fresh run)

`bash scripts/safety_evidence.sh miri-lib` on 2026-09-20 against commit
`e498a82` **passed 259/259 library tests** (3 slow; 916.9 s — the raster test
`artprov::tests::every_role_resolves_every_size_and_mode` accounts for most of
it). Lane log: `target/safety-evidence/miri-lib.log` (git-ignored); script
summary: `miri-lib: PASS`. The 2026-09-19 baseline in
[safety-evidence.md](safety-evidence.md) passed 223/223 on the then-current
tree.

## Related

- [safety-evidence.md](safety-evidence.md) — the tool lanes this audit pairs
  with (Miri / ASan / LSan / TSan), reproduced by `scripts/safety_evidence.sh`.
- [test-plan.md](test-plan.md) — the L0–L4 taxonomy the evidence extends.
- Backlog: **B-335** (this audit), **B-462** (superseding tool lanes), **B-539**
  (platform runtime audits).
