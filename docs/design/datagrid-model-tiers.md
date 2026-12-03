# DataGrid Model Storage Tiers and Lazy Loading

Status: **design record, 2026-10-05** (backlog B-875, B-866 child 6). This
document describes *how* a lazy and file-backed `DataGridModel` could be built
and *what each backend would have to guarantee*. It is deliberately **not**
an implementation and states **no performance result**. Every capacity number
below is a target to be measured, never a claim. The implementation is filed
separately (see §12) and must not be started before this contract is frozen.

Derived from the source-read audit in `docs/prds/competitive-task-benchmarks/contract-v1.md`
§7.3, which established that "no lazy/file-backed `DataGridModel`
implementation or I/O hooks" exist and that "a reported or lazy `row_count`
alone is never proof of large-grid support". This document exists so that a
lazy profile is designed **before** any lazy-profile or million-row claim is
made.

## 1. Scope

In scope:

- The storage tiers a `DataGridModel` may sit on: in-memory (shipped),
  windowed, and file-backed.
- Eviction and lifetime rules for a windowed or file-backed model.
- How the `!Send` main-thread contract interacts with background loading.
- Per-backend feasibility for Mock, GTK, Win32, and Cocoa, and the exact
  guarantee `DataGridModel` must provide on each lane.
- What can be verified on a Windows host versus what needs a Linux or macOS
  host.

Out of scope (explicit non-goals):

- No laziness for row-list widgets. Only `DataGridModel` is virtual today
  (the internal `widget-expansion-roadmap` doc, the "Virtualization" gap
  bullet: "only `DataGridModel` is virtual"); `DataList`/`ListView`/
  `TreeView` keep eager rows.
- No `TreeGrid`, hierarchy, sorting, or filtering model — the CAP-013
  composition contract owns those and its revisit gate is unchanged
  (the internal `widget-expansion-roadmap` doc, "Tree-grid data widget
  (CAP-013)" and its normative "Composition contract" gate).
- No change to the per-cell formatting/editing hooks beyond what laziness
  forces.
- No async runtime dependency. Background loading rides the existing
  `UiProxy`/`TaskCommand` substrate (`crates/native-gui-core/src/async_ui.rs`).

## 2. What exists today (grounded source audit)

Every line below was read for this record. Anchors name the symbol (or the
enclosing function) rather than a line number, so an edit above them cannot
invalidate the evidence; re-verified against the 2026-10-06 tree under B-1012,
after every line number this table originally carried had drifted.

| Layer | Evidence | What it does |
|---|---|---|
| Model trait | `crates/native-gui-core/src/widgets.rs` — `trait DataGridModel` | `DataGridModel` with `row_count`, `col_count`, `value_at`, plus optional `get_attr`/`set_value_at`/`get_editor`/`get_renderer`/`cell_span`. Object-safe, **no `Send`/`Sync` bound, no I/O hooks**. |
| In-memory model | `crates/native-gui-core/src/widgets.rs` — `SimpleDataGridModel`, and its `col_count` | `SimpleDataGridModel { rows: Vec<Vec<String>> }`. `col_count` reads only the first row (`rows.first()`), so ragged rows under-count. |
| Spec field | `crates/native-gui-core/src/widgets.rs` — `WidgetSpec::data_grid_rows` | `data_grid_rows: Arc<Vec<Vec<String>>>` — one shared eager matrix between the manager and the backend (B-870). |
| Manager row path | `crates/native-gui-core/src/ui.rs` — `Ui::set_data_grid_rows` | `Ui::set_data_grid_rows` clones the caller's slice once into the `Arc`, stores it on the spec, and forwards the same `Arc` to the backend. |
| Manager model path | `crates/native-gui-core/src/ui.rs` — `Ui::set_data_grid_model` | `Ui::set_data_grid_model` **moves** the `Box<dyn DataGridModel>` to the backend and stores nothing on the spec; `WidgetSpec` has no model slot. |
| `Backend` contract | `crates/native-gui-core/src/ui.rs` — `Backend::set_data_grid_rows`, `Backend::set_data_grid_model` | `set_data_grid_rows(Arc<…>)` and `set_data_grid_model(Box<dyn …>)`; both are UI-thread methods on a `!Send` manager. |
| Mock | `crates/native-gui-mock/src/lib.rs` — `RetainedDataGridModel`; `MockBackend::data_grid_model`, `::data_grid_model_row_count`, `::data_grid_model_col_count` | Retains the boxed model in `RetainedDataGridModel`, exposes `data_grid_model` / `data_grid_model_row_count` / `_col_count`, and never materialises it into `data_grid_rows` (B-871). |
| GTK | `crates/native-gui-gtk/src/lib.rs` — `NativeDataGrid`; the `WidgetKind::DataGrid` arm's `DrawingArea::set_draw_func` closure; `data_grid_content_extent`; `Backend::set_data_grid_rows`/`set_data_grid_model` | `NativeDataGrid` is a custom-painted `gtk::DrawingArea`; the draw func is clip-culled (only visible cells call `value_at`), and both setters clone rows into a `SimpleDataGridModel` for the legacy path. |
| Win32 | `crates/native-gui-win32/src/lib.rs` — `DataGridState` (`GWLP_USERDATA`); `data_grid_window_proc`'s `WM_PAINT` cell pass; `partition_point`; `GridMetrics` and `data_grid_prefix_tops` | `DataGridState` holds the model in `GWLP_USERDATA`; the `WM_PAINT` loop culls with `partition_point` over `GridMetrics` prefix sums, so only visible cells call `value_at`; `GridMetrics` rebuilds `row_heights`/`row_tops`/`col_tops` as full `Vec<i32>`. |
| Cocoa | `crates/native-gui-cocoa/src/lib.rs` — `NativeGuiTableBridge`, `table_number_of_rows`, `table_object_value` | `NSTableView` is driven by the `NativeGuiTableBridge` data source: `numberOfRowsInTableView:` reads `row_count`, `tableView:objectValueForTableColumn:row:` reads one `value_at` per requested cell. |
| Thread contract | `crates/native-gui-core/src/async_ui.rs` — `UiProxy`, `TaskCommand`; the internal `product-improvements-roadmap` doc — "M15 — Shipped" | `Ui<B>` is `!Send`/`!Sync`; workers are `Send` and post `TaskCommand`s through the `Send + Sync` `UiProxy`, applied only when the UI thread drains the queue. |

Conclusions that constrain everything below:

1. A model is owned by **one backend, on the UI thread**. There is no shared
   model slot, no `Arc`, and no `Send` bound.
2. Both shipped lanes that render a grid already call `value_at` only for
   visible cells. The rendering *consumer* is effectively virtual already; the
   gap is that the *provider* (`SimpleDataGridModel`) is an eager
   `Vec<Vec<String>>`, and the eager setter builds a second resident copy
   inside the backend (`SimpleDataGridModel` at the GTK/Win32/Cocoa setters).
3. Nothing in the trait expresses "this cell may not be resident yet", so a
   lazy model can only block, return a placeholder, or be pre-warmed.

## 3. The `DataGridModel` contract as it stands

A conforming model must satisfy, on every lane:

- `row_count()` and `col_count()` are cheap and constant-time for the lifetime
  of one installed model. They are called on the UI thread during paint, hit
  test, scrollbar refresh, and selection pruning, so an `O(rows)` count is a
  contract violation for a large model.
- `value_at(row, col)` is total: out-of-range coordinates return an empty
  string rather than panicking. Backends already rely on this (Win32 clamps
  and then reads; Mock reads through `DataGridModel::value_at`).
- The trait object may not be `Send`; it is moved to the backend and never
  leaves the UI thread.
- Optional hooks default to "no formatting / not editable / no renderer /
  1×1 span"; a lazy model that cannot answer them for an unfetched cell must
  default safely rather than fetch.

## 4. Storage tiers

The tiers differ in *where a cell's bytes live*, not in the rendering
contract. All three implement the same `DataGridModel` trait.

### 4.1 T0 — In-memory (shipped)

`SimpleDataGridModel` or an app-provided `Vec`-backed model. The whole matrix
is resident. This is the only tier with real usage today.

- Lookup: `O(1)` index into `Vec<Vec<String>>`.
- Resident cost: `rows × cols × per-cell-bytes`, plus the eager
  `Arc<Vec<Vec<String>>>` on the spec **and** a second copy inside the
  backend's `SimpleDataGridModel`.
- Contract risk: `col_count` reads the first row only, so a ragged model
  under-reports columns; callers must pre-rectangularise.

### 4.2 T1 — Windowed (bounded resident window)

The model owns a bounded resident window (a row cache) over an addressable
source, fetching rows on demand and evicting by policy. The source may be an
in-memory builder, a decoded column store, or the front end of T2.

- Lookup: `O(1)` in the resident window, `O(fetch)` on a miss.
- Resident cost: bounded by the window, independent of `row_count`.
- Contract impact: `value_at` can now miss. The trait has no fallible return,
  so the design must choose one of: (a) block on the UI thread until the row
  is resident (simple, but stalls paint); (b) return a placeholder and repaint
  when the row arrives (needs an invalidation signal); or (c) pre-warm the
  window off the UI thread and only ever install a model whose visible band is
  resident. §6 argues for (c) combined with (b).

### 4.3 T2 — File-backed (indexed on disk)

The source is an immutable file plus an index (for example fixed-stride rows,
or an offset table): the same shape the benchmark contract's "Lazy profile"
assumes (`docs/prds/competitive-task-benchmarks/contract-v1.md`, section 2).
T2 is not a new trait; it is a T1 source.

- Lookup: decode one row from an offset/stride; `O(row-bytes)`.
- Resident cost: bounded index + bounded window.
- Contract impact: identical to T1, plus **all I/O must stay off the UI
  thread** because `value_at` runs inside `WM_PAINT` / `draw_func` / an
  AppKit data-source callback. A T2 model that reads the file inside
  `value_at` is a design error.

## 5. Eviction and lifetime rules

These rules are proposed as the contract (not yet implemented):

1. **Single owner.** A model is owned by exactly one backend for the lifetime
   of the widget; replacing it via `set_data_grid_model` drops the previous
   model (and therefore its window and any file handle) synchronously on the
   UI thread. No `Arc` sharing, matching today's move semantics
   (`crates/native-gui-core/src/ui.rs`, `Ui::set_data_grid_model`).
2. **Window bound is explicit.** A T1/T2 model declares a maximum resident
   row count **and** a maximum resident byte budget; the smaller bound wins.
   Cache capacity is not inferred from `row_count`.
3. **Deterministic eviction.** Eviction order is LRU over fetched rows, with
   the *currently visible band pinned* for the duration of a paint/hit-test
   pass so a working set can never evict the row being asked for. Pinning is
   scoped to one `value_at` sequence, not a timer.
4. **No eviction of identity.** Row identity and any per-row metadata stay
   addressable even when the row's cells are evicted; only decoded payload is
   dropped.
5. **Invalidation is explicit.** A miss that resolves asynchronously must
   trigger a repaint through a library-owned signal — the design must not
   rely on the app to poll. The existing `UiProxy` drain already drives
   `UiEvent::TasksPending`, so this is the natural hook.
6. **Close on drop.** Dropping the model (widget destroyed, model replaced,
   or `Ui` dropped) closes file handles and stops workers; a cancelled
   background fetch must not write into a dropped model (the `UiProxy`
   fail-closed-on-close behaviour already covers the channel side).
7. **Model dimension stability.** `row_count`/`col_count` must not change
   under a run without an explicit re-install; a lazy source that grows must
   be re-installed with `set_data_grid_model`, matching the existing
   "model swap resets the rows baseline" rule on Win32
   (`crates/native-gui-win32/src/lib.rs`, `Backend::set_data_grid_model`).

## 6. Threading: `!Send` model versus background loading

`Ui<B>` is `!Send`/`!Sync` and a model is moved to the backend on the UI
thread, so **the model itself may not be shared with a worker**. Two legal
shapes follow.

**Shape A — worker produces rows, UI thread owns the cache.** A `Send`
worker decodes rows for a requested window and posts them through `UiProxy`;
the UI thread applies them to the model (or to a slot the model reads) during
its existing drain. The model stays UI-thread-only. This is the recommended
shape: it reuses `TaskCommand`, backpressure, cancellation, and the
`TasksPending` wake path unchanged.

**Shape B — behind-the-model thread-local fetch.** The model holds a
`Send` source handle plus a channel of loaded rows, but any actual I/O is
performed on a worker and delivered asynchronously. The model never touches
the file directly.

What is **not legal**:

- `value_at` doing blocking file I/O on the UI thread (it runs inside the OS
  paint callback on all three native lanes).
- Making the trait `Send` and moving the model to a worker — the model is
  consumed by main-thread rendering, and no lane's render path can accept a
  lock from a worker.
- Hiding a fetch behind `row_count`, which is called on every paint and
  scrollbar refresh.

The contract therefore gains one requirement: **a lazy model must expose a
cheap, non-blocking "is the visible band resident?" signal, and a miss must
schedule a repaint, never block the paint.** The exact spelling of that
signal (a trait method, a `UiEvent`, or a drain-time callback) is an open
question (§11) and belongs to the implementation row.

## 7. Per-backend feasibility

The key finding is that **display-side virtualization already exists on every
native lane**; the work is provider-side plus, on some lanes, bounding the
resident metric arrays.

### 7.1 Mock

- Today: retains the model and exposes `row_count`/`col_count`/`value_at`
  (`crates/native-gui-mock/src/lib.rs`, `MockBackend::data_grid_model`), never
  materialises it (B-871).
- Feasibility: **fully testable headlessly.** A Mock fixture can install a
  T1/T2 model and assert access counts, eviction order, resident-window
  bounds, and re-entrancy without a display. This is where the lazy contract
  must be proven first, per the project's Mock-first rule.
- Required guarantee: Mock must be able to host a model that counts
  `value_at` calls and evictions, so tests can assert "touching row *r*
  fetched exactly one row" and "the resident bound was never exceeded". The
  trait must therefore let the model observe/count without a native lane.

### 7.2 GTK (`GtkColumnView` / `GtkTreeModel`)

- Today: `DataGrid` is **not** a `GtkColumnView`. It is a custom-painted
  `gtk::DrawingArea` (`crates/native-gui-gtk/src/lib.rs`, `NativeDataGrid`) inside a
  `ScrolledWindow`; the draw func is clip-culled (the `WidgetKind::DataGrid`
  arm's `area.set_draw_func` closure) and the
  content extent is set through `data_grid_content_extent` as
  `row_count * 24` and `col_count * 120` `i32`.
- Feasibility: the shipped paint path is already virtual for *reads*; a lazy
  provider can drop in behind `value_at` with no GTK-side structural change.
  Migrating to a real `GtkColumnView` + `GtkTreeModel` is **not required** for
  laziness and would be a separate, larger change; the custom painter is the
  lower-risk host. `GtkTreeModel`'s own lazy idiom (`GTK_TREE_MODEL_ITERS_PERSIST` +
  on-demand children) does not fit a flat grid well.
- The real GTK blocker is the **`i32` extent cast**: `set_content_height`
  silently wraps above ~89.4M rows at 24 px (the GTK half of B-873, gated on a
  Linux host). A lazy model narrower than that range is unaffected.
- Required guarantee: `row_count` is cheap and stable (the extent is computed
  once per install), and `value_at` is non-blocking.

### 7.3 Win32 (`LVS_OWNERDATA` virtual list)

- Today: `DataGrid` is **not** a `SysListView32` with `LVS_OWNERDATA`; it is a
  custom window whose `WM_PAINT` (`data_grid_window_proc`) draws cells and
  stores `DataGridState` in `GWLP_USERDATA` (`crates/native-gui-win32/src/lib.rs`).
  `LVS_OWNERDATA` is therefore **not** the mechanism in use, and there is no
  native item list to virtualize.
- Feasibility: the paint loop already culls to the visible band with
  `partition_point` and only then calls `value_at`, so a lazy provider drops in
  behind the model with no control swap. This is the strongest lane for
  laziness because the widget is already owner-drawn.
- The cost that must be bounded is the **resident metric arrays**: `GridMetrics`
  rebuilds `row_heights`, `col_tops`, and `row_tops` as full
  `Vec<i32>` per build (`data_grid_prefix_tops`), an `O(rows)`
  allocation independent of the model tier (B-872 cached the *rebuild*, not
  the `O(rows)` memory). Uniform default heights can be represented as a
  scalar; per-row overrides stay small. **Capacity is a target to be
  measured, not a result.**
- Required guarantee: `value_at` is non-blocking and the model tolerates
  being queried for rows far outside the visible band during hit-test and
  scrollbar refresh (Win32 clamps to `row_count - 1` before reading, in
  `data_grid_cell_at`).

### 7.4 Cocoa (NSTableView data source)

- Today: cell-based `NSTableView`; the `NativeGuiTableBridge` data source
  (`crates/native-gui-cocoa/src/lib.rs`) answers
  `numberOfRowsInTableView:` from `row_count` (`table_number_of_rows`) and
  `tableView:objectValueForTableColumn:row:` from one `value_at`
  (`table_object_value`). AppKit already asks only for visible rows.
- Feasibility: **the closest native fit**; AppKit's data-source pull model is
  intrinsically lazy, so a T1/T2 provider needs no Cocoa-side change. The
  lane is, however, **runtime-verified only on macOS**.
- Required guarantee: `value_at` must be **fast and side-effect-free** because
  AppKit calls it during its own layout/draw; a miss must be resolved without
  blocking, and the model must be safe to call from the main thread only
  (which matches the existing `SAFETY:` contract on every `msg_send!`).
- Note: B-874 lifted the read-only limit. A grid's cells get
  `NSTextFieldCell::setEditable:` set to `is_grid` in `sync_columns`
  (`crates/native-gui-cocoa/src/lib.rs`);
  `tableView:willDisplayCell:forTableColumn:row:` (`table_will_display_cell`)
  applies the model's `GridCellAttr`; and `tableView:shouldEditTableColumn:row:`
  (`table_should_edit_cell`) opens AppKit's in-place editor only for a model
  `GridCellEditor::Text` cell, whose commit (`table_set_object_value`) routes
  into `DataGridModel::set_value_at`. Both paths still await macOS runtime
  evidence.

### 7.5 Per-lane guarantee summary

| Lane | Display virtualization today | Provider gap | Structural change needed | Host to verify |
|---|---|---|---|---|
| Mock | n/a (no rendering) | none | none | any (headless) |
| GTK | yes (clip-culled `draw_func`) | `i32` extent wrap | none | Linux + GTK4 |
| Win32 | yes (`partition_point` cull) | `O(rows)` metric arrays | none | Windows |
| Cocoa | yes (AppKit data source) | runtime evidence | none | macOS |

## 8. Contract impact

A lazy tier is adoptable **without breaking the current trait** if and only
if the following hold. These are the guarantees the implementation row must
encode and test:

1. `row_count()` / `col_count()` are `O(1)` for the model's lifetime.
2. `value_at(row, col)` is total and **non-blocking**; a miss returns a
   safe placeholder and schedules a repaint.
3. The resident window is bounded by count **and** bytes and is observable in
   tests (access + eviction counters) through the Mock backend.
4. Background loading is expressed only through `UiProxy`/`TaskCommand`; the
   model is never `Send` and never touches I/O on the UI thread.
5. Replacing or dropping the model closes resources and cancels in-flight
   fetches; a late result for a dropped model is discarded (fail-closed).
6. No capacity claim may be published without a measurement on the lane it is
   claimed for.

Optional, additive (proposed, not implemented): a `DataGridModel::is_row_resident(row) -> bool`
(or a `DataGridModelEvent::RowsChanged { first, count }`) so a backend can
repaint precisely on arrival instead of on every drain. This is the one
trait-surface decision the implementation row owns.

## 9. Verification plan

| Level | What it proves | Where it can run |
|---|---|---|
| L1 Mock unit | access counts, eviction order, byte/count bounds, miss→repaint, drop-cancels-fetch | Any host (headless), CI |
| L2 Mock functional | install a T1/T2 fixture, paint-equivalent read pass touches only the visible band | Any host (headless), CI |
| L3 GTK contract | `row_count`/extent math, cull behaviour, `i32` guard past the representable range (B-873) | Linux + GTK4 (CI `ubuntu-latest` or WSL) |
| L3 Win32 contract | cull correctness, hit-test at culled edges, metric-array bound | Windows (CI `windows-latest`) |
| L3 Cocoa contract | data-source call pattern, main-thread safety, cell formatting and the edit gate (B-874) | macOS (CI `macos-latest`); lib/examples compile off-Mac |
| L4 benchmark | resident bytes and per-operation budgets versus the resident profile | Each measured OS, per the W2-L contract |

**Verifiable on this Windows host:** Mock L1/L2, Win32 L3, and the off-Mac
compile of the Cocoa/GTK changes. **Not verifiable here:** GTK runtime (needs
Linux + GTK4) and Cocoa runtime (needs macOS). Those lanes stay gated, exactly
as B-873/B-874 are.

## 10. Honesty and limits

- **No performance or row-count result is claimed here.** Any number in this
  document is a design target. The only admissible proof of large-grid support
  is the W2-L evidence bundle (`contract-v1.md` §7.2), which requires a
  measured digest, viewport checkpoints, access counts, and an independent
  oracle — a `row_count` alone is explicitly rejected.
- The provider gap is real and unmeasured: today's eager path keeps at least
  two resident copies (the manager `Arc` and the backend's
  `SimpleDataGridModel`), and no lane has ever run a lazy model because none
  exists.
- Win32's custom paint path is a strength for laziness but a liability for
  resident metric arrays; both statements must be measured before either
  becomes a claim.
- Cocoa can host a lazy model today, and B-874 gave its grid per-cell
  formatting and model-backed editing; both paths are still
  runtime-unverified, so a Cocoa laziness claim would need a Mac capture.

## 11. Open questions

1. Placeholder on a miss (blank cell vs. skeleton) and the exact repaint
   signal: `is_row_resident` on the trait, a `UiEvent::RowsChanged`, or a
   drain-time callback. Owned by the implementation row.
2. Whether the resident window is library-owned (a `WindowedDataGridModel`
   adapter shipped in `native-gui-core`) or left to adopters. Shipping an adapter is
   the stronger Mock-testable choice.
3. Whether the Win32 uniform-metric fast path (scalar height when no per-row
   override exists) is worth landing before or with laziness; it is
   independent but on the critical path for large `row_count`.
4. Interaction with DX-009 keyed updates: a keyed apply against a lazy model
   has no row identity to diff; the design must state that keyed applies are
   outside the lazy contract until a `row_key(row)` hook exists.

## 12. Implementation follow-up

### 12.1 Landed: core adapter and Mock evidence (B-891, 2026-10-05)

The T1 windowed adapter from §11 item 2 is now implemented as a
library-owned type in `crates/native-gui-core/src/widgets.rs`:

- `WindowedDataGridModel` is `!Send` and UI-thread-only, matching §6, and is
  constructed over two app-supplied hooks: a fetch-request callback
  (`row -> ()`) and a repaint callback (`() -> ()`). `value_at` is total and
  non-blocking: a resident row returns its cells; an in-range miss returns
  the configured placeholder, schedules one fetch and one repaint signal per
  row (repeat reads while in flight only return the placeholder);
  out-of-range coordinates return `""`.
- The §11 item 1 trait decision is resolved as a **defaulted
  `DataGridModel::is_row_resident(row) -> bool`** (`true` for every eager
  model, `false` for a windowed model's un-fetched in-range rows). It is
  additive, so `SimpleDataGridModel`, the Win32 editor model, the spreadsheet
  and CSV-editor models, and the Mock fixtures compile and behave unchanged.
- The **repaint signal** is the constructor-provided callback (paired with
  the fetch-request callback); the adapter names no event type, which keeps
  the model contract free of `Ui` vocabulary.
- The window is bounded by count **and** bytes
  (`WindowedDataGridConfig::max_resident_rows` / `max_resident_bytes`), with
  LRU eviction. `WindowedDataGridHandle::pin_visible_band` /
  `clear_pinned_band` pin the visible band for one `value_at` sequence (a
  paint/hit-test pass - a new band replaces the old; nothing is timer-based).
  A delivery that would need to evict a pinned row is refused
  (`WindowedDeliveryRejection::NoEvictableVictim`), so the bound always holds
  and the refused row returns to the un-loaded state for a later pass. Reads
  touch LRU order, so the row currently being asked for is the last eviction
  candidate.
- Observability: `hits`, `misses`, `fetches_requested`, `evictions`,
  `rejected_deliveries`, `resident_row_count`, `resident_bytes`,
  `in_flight_count`, `is_row_in_flight` on the handle; on the Mock lane,
  `MockBackend::data_grid_model_is_row_resident` and the
  `native_gui_mock::windowed_fixture` producer/repaint harness
  (`MockRowProducer`, `RepaintCounter`).
- Fail-closed lifetime: `deliver_row` accepts a row only while its fetch is
  in flight, so stale, duplicated, or out-of-range results are refused;
  dropping the model drops its request callback, a connected producer
  observes the closed channel and stops, and the existing move semantics of
  `Ui::set_data_grid_model` make replacement the same cancellation. L1 unit
  and L2 Mock tests cover misses/repaints, eviction order, count/byte
  bounds, pinning, refusal outcomes, and drop-cancellation; no GTK, Win32,
  or Cocoa runtime behaviour was exercised.

**Production wiring (design intent, not built in B-891).** The app constructs
the model with hooks that post toward a worker through the cloneable
`Send + Sync` `UiProxy` (`crates/native-gui-core/src/async_ui.rs`) and signal a
repaint (a post wakes a parked `wait_event` via the backend wake hook, and
the drain already produces `UiEvent::TasksPending`). On the UI thread the
app keeps the `WindowedDataGridHandle` from `WindowedDataGridModel::handle()`;
when a worker result arrives, the drain applies it with
`handle.deliver_row(row, cells)`, and the next paint reads the resident row
through `value_at`. There is no `TaskCommand` row-fetch variant yet, so the
worker protocol (and whether the fetch posts via `TaskCommand` or a
model-owned slot) is deliberately left to B-917 - this record only fixes the
model-side contract: non-blocking `value_at`, a repaint signal, and an
apply-through-handle drain path.

### 12.2 Landed: native band bracketing and worker protocol decision (B-917, 2026-10-05)

- **Trait surface.** `DataGridModel` gains two defaulted methods:
  `pin_visible_band(first_row, count)` and `clear_pinned_band()`. The
  default is a no-op, so every eager model (the Win32 editor model, the
  spreadsheet and CSV-editor models, the Mock fixtures) is unchanged;
  `WindowedDataGridModel` forwards both to its handle. A backend brackets
  its read pass with the pair; `count == 0` clears, and a later pin
  replaces the previous band.
- **Win32.** The custom `WM_PAINT` cell loop brackets its four draw loops
  (the scrolling band, plus frozen rows while the intervals touch) with the
  trait pair. Runtime evidence:
  `crates/native-gui-win32` `data_grid_paint_pins_visible_band_and_reads_only_visible_rows`
  forces a real paint of a 1,000-row windowed provider and asserts one
  pin/clear per pass, every requested row inside the pinned band, one
  request per visible row (deduped while in flight), no off-screen fetch,
  and zero resident rows afterwards - the paint never blocks.
- **GTK.** The `DrawingArea` draw func brackets its four cell loops
  identically. Runtime evidence under Xvfb/GTK4:
  `data_grid_draw_pass_pins_visible_band_and_stays_non_blocking` renders a
  realized grid through `gtk::WidgetPaintable` and asserts the same
  invariants against a spy provider.
- **Mock.** `crates/native-gui-mock/tests/windowed_datagrid.rs`
  `band_pinned_through_the_retained_trait_object_refuses_mid_pass_eviction`
  proves that a band pinned through the backend-retained trait object
  refuses a mid-pass eviction (`WindowedDeliveryRejection::NoEvictableVictim`)
  and that releasing the band restores normal LRU eviction.
- **Cocoa: no bracket, by measurement.** AppKit's grid reads are per-cell
  `objectValueForTableColumn:row:` callbacks on the main thread
  (`crates/native-gui-cocoa/src/lib.rs` `table_object_value`); there is no
  backend-owned multi-read pass to bracket, and pinning the single row a
  callback serves would protect nothing (the returned string is owned
  before any other main-thread work can run). Windowed providers remain
  correct on Cocoa because `value_at` is non-blocking and AppKit asks only
  for visible cells. Runtime verification stays macOS-gated; only the
  off-Mac cross-target compile is exercised here.
- **Worker protocol decision.** No `TaskCommand` row-fetch variant is
  added. The fetch hook stays an app callback: the app routes the request
  to its worker through the cloneable, `Send + Sync` `UiProxy` (or any
  channel), wakes a parked UI loop with the existing wake hook, and applies
  results on the UI thread by calling
  `WindowedDataGridHandle::deliver_row` from its drain. This keeps the
  model contract free of `Ui` vocabulary and keeps `TaskCommand` focused on
  widget mutations; a typed row-fetch variant stays a deliberate
  non-decision until adoption shows a need for library-owned delivery.
- **Honesty.** No capacity or performance claim is attached. The GTK
  runtime evidence ran under Xvfb and the Win32 evidence natively; Cocoa
  runtime evidence and the W2-L measurement bundle remain outstanding, as
  recorded below.

### 12.3 Deferred

- **Cocoa runtime evidence**: the per-cell data-source path is integrated
  by measurement (see §12.2), but no windowed provider has run against a
  live AppKit table; the off-Mac lane is compile-only.
- File-backed T2 sources, per-row metadata hooks, and the editing/keyed
  interaction of §11 item 4 remain undesigned contracts (editing is outside
  the lazy contract; the trait defaults hold).
- **No capacity, performance, or million-row claim is attached to this
  landing.** Measurement stays gated on the W2-L evidence bundle (§9 L4,
  §10); no lazy-profile claim may be published until that bundle is
  complete.

## References

- `crates/native-gui-core/src/widgets.rs` — `DataGridModel`, `SimpleDataGridModel`.
- `crates/native-gui-core/src/ui.rs` — `set_data_grid_rows`, `set_data_grid_model`.
- `crates/native-gui-core/src/async_ui.rs` — `UiProxy`, `TaskCommand`.
- `crates/native-gui-mock/src/lib.rs` — retained-model accessors (B-871).
- `crates/native-gui-gtk/src/lib.rs` — custom-painted `DataGrid`, culled draw.
- `crates/native-gui-win32/src/lib.rs` — `DataGridState`, `GridMetrics`, paint cull.
- `crates/native-gui-cocoa/src/lib.rs` — `NativeGuiTableBridge` data source.
- `docs/prds/competitive-task-benchmarks/contract-v1.md` §7 — W2-L rules and
  the source audit this record extends.
- the internal `widget-expansion-roadmap` doc — DataGrid/TreeGrid boundaries.
- the internal backlog B-866 (parent), B-870 (shared rows), B-871 (Mock
  retention), B-872 (Win32 metric cache), B-873 (GTK extent guards),
  B-874 (Cocoa formatting/editing).
