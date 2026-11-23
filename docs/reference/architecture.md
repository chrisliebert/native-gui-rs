# Architecture Invariants

The correctness argument for this library leans on invariants at two boundaries: the
**FFI seam**, where Rust data meets platform APIs, and the **coordinate boundary**,
where the shared layout engine meets each platform's pixel space. The book formalizes
both in full; this page is the repository-side digest — the rule plus the code anchor,
so a change can be checked in one screen. The canonical text stays with the chapters:

- [Chapter 17 — The Backend Contract](../../book/part-3-backends/ch-17-backend-contract.md)
  owns the operational semantics: structural invariants, method pre-conditions, and
  post-conditions for the `Backend` trait.
- [Chapter 8 — State, Lifecycle, and Layout](../../book/part-2-building-applications/ch-08-state-lifecycle-layout.md)
  owns the layout lifecycle and the coordinate-space rules.
- [Chapter 19 — Win32: Real Controls on Windows](../../book/part-3-backends/ch-19-win32-backend.md)
  and [Chapter 20 — GTK4: Real Controls on Linux](../../book/part-3-backends/ch-20-gtk-backend.md)
  show how a lane implements both in practice.

This digest was added for BOOK-012 (B-512); if a rule here ever disagrees with a
chapter, the chapter wins — fix this page.

## FFI memory boundary and ownership isomorphism

Chapter 17's first structural invariant: data handed to a backend must be transferred
with explicit, lossless ownership rules.

- **Lossless strings.** Rust's UTF-8 `String` is transcoded losslessly to the native
  format, with ownership either transferred to the platform or strictly bounded by the
  FFI call. Win32 builds UTF-16 (NUL-terminated) buffers at the call site —
  `to_wide` in `crates/native-gui-win32/src/lib.rs` — and GTK consumes UTF-8 through
  gtk-rs, which owns the native conversion. No backend may hand a borrowed pointer
  into a native call that outlives the borrow.
- **Closure lifetimes.** A callback that reaches a native event loop must outlive
  that loop's dispatch cycle. GTK signal bridges capture `Rc<RefCell<…>>`-shared
  state (for example the `events: Rc<RefCell<VecDeque<UiEvent>>>` queue threaded
  through `crates/native-gui-gtk/src/lib.rs`) instead of borrowing it. Win32 keeps Rust
  state out of the window procedure entirely: per-window state lives in window
  properties (`SetPropW`/`GetPropW`) and subclassed controls report back through
  `WM_BRIDGED_*` messages, so no application closure is stored inside a `WNDPROC`.
- **The shared side owns dispatch.** Application callbacks are registered on `Ui`
  (`on_window_close`, `on_menu_item_selected`, …) and invoked from its staged event
  dispatch, never directly inside a native signal handler. Backends only translate
  platform signalling into `UiEvent`s.

Evidence lanes: the THEOREM-001 operational-contract suites in
`crates/native-gui/tests/functional_flow.rs` (setter guard matrix, unknown-id transactionality) and the
Miri/sanitizer lanes recorded in [safety-evidence.md](../quality/safety-evidence.md) exercise
these assumptions over the safety boundary.

## Coordinate-space isomorphism

The model has exactly one coordinate space, and it is logical:

- Everything an application or the shared model expresses is in **logical pixels** —
  `WidgetSpec` size/position/gap/padding (`crates/native-gui-core/src/widgets.rs`), theme spacing
  (`crates/native-gui-core/src/theme.rs`), and `Ui::compute_layout`, which runs the shared layout engine
  over the logical tree (`crates/native-gui-core/src/ui.rs`).
- Physical values exist only at the boundary — for example `DisplayInfo` bounds are
  physical pixels (`crates/native-gui-core/src/displays.rs`), and the Win32 grid's row/column overrides are
  device pixels (`crates/native-gui-win32/src/lib.rs`).

Per lane, the mapping is one-way, logical → device, applied at rendering time:

- **Win32** speaks device pixels. The lane declares Per-Monitor v2 DPI awareness
  before any window exists - the embedded application manifest for
  examples/benches/bins (WINDPI-001/B-559) and `SetProcessDpiAwarenessContext`
  in `Win32Backend::new` for test binaries and library hosts - so windows
  report the display's real DPI. The lane reads the hosting window's DPI
  (`GetDpiForWindow` in `data_grid_window_dpi`, `GetDeviceCaps` in `widget_dpi`) and
  scales logical metrics at the boundary — `scale_grid_metric`,
  `scaled_message_logfont` (via `SystemParametersInfoForDpi`, so metrics that the
  shell already scaled are never scaled twice) — rounding sub-pixel remainders so
  repeated layout cannot accumulate drift. The real-scale drift run is B-548's
  `win32_layout_scaling_real_dpi_end_to_end` + `dpi_awareness_is_declared_for_backend_windows`,
  verified end-to-end at 150% display scaling (144 DPI) under B-558.
- **GTK4** speaks logical CSS pixels: the layout engine's output maps 1:1 and physical scaling is
  the compositor's job. The lane reads monitor scale factors for display metrics
  (`crates/native-gui-gtk/src/lib.rs`).

The reverse input direction is normalized by the shared `Ui` event path (EVENT-009,
B-526): before returning each `PointerDown`, `PointerMove`, or `PointerUp` from
`wait_event`/`poll_event`, it divides the backend-provided `x` and `y` by
`max(Backend::widget_scale_factor(widget_id), 1.0)`. Applications receive widget-local
logical pixels at the 96-DPI baseline, matching the layout space. The backend
method defaults to `1.0`; a lane that does not report physical-pixel pointer input
therefore leaves coordinates unchanged, and scales below `1.0` are also treated as
identity. `Ui::logical_pointer_projection` remains available for raw positions that
did not arrive in a `UiEvent`; applying it to event coordinates would divide twice.
Native-lane conformance and host-gated evidence remain under B-1020, so this shared
contract does not by itself establish native parity.

Evidence lanes: the layout and guard-matrix suites in `crates/native-gui/tests/functional_flow.rs`;
[testing-matrix.md](../quality/testing-matrix.md) owns the cell list and capture workflow for the
visual lanes.

## Related invariants

These sit beside the two above; each has one canonical home in the book.

- **Closed-world soundness** — the 30-variant `WidgetKind` set keeps the Mock oracle
  exhaustive. [Chapter 5](../../book/part-1-foundations/ch-05-widget-model.md);
  contributor rules in [CONTRIBUTING.md](../../CONTRIBUTING.md).
- **Re-entrancy isolation** — handlers never run inside native signal dispatch.
  [Chapter 4](../../book/part-1-foundations/ch-04-architecture.md).
- **Accessibility graph homomorphism** — the semantic tree stays homomorphic to the
  layout tree across re-parenting. [Chapter 17](../../book/part-3-backends/ch-17-backend-contract.md);
  property tests tracked as ACCESS-005 (B-514).
- **Monotonic identifiers and a single-parent forest** — `WidgetId`s are never
  recycled and every widget has at most one parent. `crates/native-gui-core/src/ui.rs` module docs;
  checked by the Mock suites in `crates/native-gui/tests/functional_flow.rs`.

## Quick verification map

| Invariant | Rule lives in | Where it is checked |
|---|---|---|
| Lossless strings / closure lifetimes | Chapter 17 (structural invariants) | THEOREM-001 suites, `docs/quality/safety-evidence.md`, per-lane review |
| Logical → device mapping | Chapter 8 (coordinate space) | `crates/native-gui/tests/functional_flow.rs` layout suites; Win32 `win32_layout_scaling_drift` + B-548/B-558/B-559 real-DPI runs (verified at 150% / 144 DPI) |
| Closed-world kind set | Chapter 5 | `ALL_KINDS` table tests, `functional_all_widget_kinds_create_attach_show` |
| Single-parent forest / id monotonicity | Chapter 17 | `functional_tree_invariants_hold_under_mutation_storm`, unknown-id suites |
