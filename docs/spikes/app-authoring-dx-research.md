# App-Authoring Developer-Experience Research (DX-001)

Status: research complete — proposals filed as DX-002 … DX-009 in `docs/backlog.md`.
Date: 2026-09-13 · Backlog: **B-246** · Prototype: `apps/native-gui-examples/examples/dx_api_prototype.rs`

Related: `docs/roadmaps/product-improvements-roadmap.md` (M5 state/binding, M8 declarative macro),
`docs/roadmaps/widget-expansion-roadmap.md` (doc-first rule), `docs/guides/tutorial.md`,
`apps/native-gui-examples/examples/common/platform_backend.rs`, `crates/native-gui-core/src/state.rs`, `crates/native-gui-core/src/declarative.rs`,
`crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/async_ui.rs`.

## 1. Executive summary

**Question.** How can `native-gui` make application code dramatically easier to write —
through high-level abstractions or macros — without weakening the invariants that make the
library what it is (backend-agnostic core, Mock as the semantic reference, native backends own
platform behavior, additive public API)?

**Findings, ranked by leverage:**

1. **Bootstrap is the first wall for every new app.** 47 example files carry a private copy of
   the `platform_backend` module (cfg-gated backend selection + a fallback `main`); the examples
   contain 210 `#[cfg(any(...))]` lines and 46 `#[cfg(not(any(...)))]` fallback mains. The
   library exposes no supported way to say "run this app natively on whatever backend this build
   targets".
2. **Error plumbing dominates app code.** Examples make **1,207** `.expect(...)` calls across 77
   files. `Ui` has 88 public methods and most return `GuiResult`, so a 100-line app is mostly
   `?`/`expect`. The errors are real for dynamic code, but app authors write their widget trees
   statically and pay for a dynamism they do not use.
3. **Event handling is entirely manual.** There are 32 `UiEvent` variants. The handler passed to
   `dispatch_events`/`run_until_closed` is `FnMut(UiEvent)` — **no `&mut Ui`** — so application
   code cannot react to an event by updating a widget. The flagship `gui_todo_board` works around
   this with a two-phase queue (`handle_event → Vec<Action>` → `apply` → `render`,
   `apps/native-gui-examples/examples/gui_todo_board.rs`). Across examples there are 88 `widget_id ==` comparisons and 20
   event `match` blocks doing routing a routing table should do.
4. **There is no state→widget binding.** `Signal<T>` (`crates/native-gui-core/src/state.rs`) notifies subscribers, but
   nothing connects it to widgets; every app hand-writes "if state changed, call `set_*`". The
   todo board's B-016 fix (per-column dirty flags so `render()` writes zero widgets when idle) is
   precisely this pattern, reinvented.
5. **The declarative story is split.** `native_gui::ui!` (B-151) builds static trees with
   literal text and no attributes; `declarative::Node` + `DeclarativeUi::render` builds dynamic
   trees with flexbox styling. Both are good; together they are a discoverability problem ("which
   one do I use?") and neither covers properties, events, or loops.
6. **Collections are whole-value.** `set_data_list_items`/`set_tree_items` replace entire
   contents; there is no memoization or keyed sync helper. Any state change risks a full reload,
   which destroys scroll position and hover state — the exact defect class B-016 fixed by hand.

**Recommendation.** Sequence eight additive items (**DX-002 … DX-009**, filed as B-256…B-263):
bootstrap API → handler context → event routes + message step → retained bindings → `ui!`/`menu!`
extensions → typed-handle/proc-macro RFC (gated) → docs + starter refresh → keyed collection
APIs (design-first). The first four are small, need **no backend work**, are fully testable on
`MockBackend`, and together remove the four dominant friction classes. DX-006 and DX-009 are
gated behind their predecessors; DX-007 is an explicit decision point, not a commitment.

**Prototype evidence (already in-tree).** `apps/native-gui-examples/examples/dx_api_prototype.rs` implements the DX-003/004/005
shapes on top of the current public API only and passes 7 unit tests plus a 9-scenario headless
walkthrough (`cargo test --example dx_api_prototype`, `cargo run --example dx_api_prototype`).
It demonstrates: id → message routes (no event matching in app code), `update(&mut Ui, Msg)` /
`sync(&mut Ui)` with direct UI access, retained writers that perform **zero writes on idle
passes**, and a list that reloads only when its rows change.

## 2. Evidence base and method

Measurements taken 2026-09-13 on the working tree (PowerShell, recursive over `apps/native-gui-examples/examples/` and
`src/`). The tree is under concurrent development; re-measure before optimizing.

| Metric | Value | Command (abridged) |
|---|---|---|
| Example Rust files | 104 (46 `gui_*`, 38 `mock_*`, 20 shared) | `Get-ChildItem examples -Filter *.rs -Recurse` |
| `.expect(` calls in examples | **1,207** across **77** files | `[regex]::Matches($all,'\.expect\(')` |
| `#[cfg(any(...))]` lines in examples | **210** | regex count |
| `#[cfg(not(any(...)))]` fallback mains | **46** | regex count |
| Files referencing `platform_backend` | **47** | grep `mod platform_backend` / `make_backend(` |
| `match event`-style blocks in examples | 20 | regex count |
| `widget_id ==` comparisons in examples | 88 | regex count |
| `Ui` public methods | 88 | `grep '    pub fn ' crates/native-gui-core/src/ui.rs` |
| `GuiResult<` references in `crates/native-gui-core/src/ui.rs` | 128 | regex count |
| `UiEvent` variants | 32 | `crates/native-gui-core/src/events.rs` |
| Library surface | 20 files, 22,104 lines, 240 `pub fn` | `Get-ChildItem src -Recurse` |
| `docs/guides/tutorial.md` | 283 lines | length |

Qualitative method: read the flagship application pair (`gui_todo_board` + `apps/native-gui-examples/examples/common/todo_board.rs`),
the declarative surfaces (`crates/native-gui-core/src/declarative.rs`), the state module (`crates/native-gui-core/src/state.rs`), the event and
runner contracts (`crates/native-gui-core/src/ui.rs`), and the platform bootstrap (`apps/native-gui-examples/examples/common/platform_backend.rs`);
then prototype the proposed abstractions against the real API to disprove or confirm each idea
(section 6).

## 3. What exists today

| Mechanism | Where | What it gives | What it does not |
|---|---|---|---|
| `Ui` widget API | `crates/native-gui-core/src/ui.rs` (88 methods) | Backend-agnostic create/attach/set/lifecycle/menus/theme/focus/accessibility/async | No app-level structuring; every call fallible; ids are bare values |
| `ui!` macro | `crates/native-gui-core/src/declarative.rs` (B-151) | Terse static tree + caller-scope id bindings | No attributes, properties, events, loops, or conditionals; panics on failure |
| `Node` + `DeclarativeUi::render` | `crates/native-gui-core/src/declarative.rs` | Typed builders for every `WidgetKind`, flexbox (taffy) styling, dynamic trees | No binding; still fallible per node; separate from `ui!` |
| `Signal<T>` | `crates/native-gui-core/src/state.rs` (B-151) | Change-only notifications, `update`, `subscribe` | No widget integration; subscribers cannot touch `Ui` |
| Registered callbacks | `Ui::on_menu_item_selected`, `on_window_close`, `on_window_resize` | Callback dispatch for three event types | `FnMut()`/`FnMut(i32,i32)` without `Ui`; not generalized to widget events |
| Event runner | `Ui::wait_event`, `poll_event`, `dispatch_events`, `run_until_closed` | Blocking, no busy loop; layout-root recompute | Handler is `FnMut(UiEvent)` — no `&mut Ui`, no routing, no filtering |
| Async bridge | `crates/native-gui-core/src/async_ui.rs` (`UiProxy`, `TaskToken`, B-149) | Sendable work, cancellation, wakeup | Separate from the synchronous update path; app still hand-wires |
| Platform services | `app_data_dir`, theme (CAP-004), i18n (CAP-003), focus/accessibility (CAP-001/002) | Real, tested shared models | Not packaged into an app scaffold |
| Example conventions | `apps/native-gui-examples/examples/common/*` cores + thin entries; `starter-template/` | Daunting but proven pattern | The library itself offers no `App`, no prelude, no bootstrap |

## 4. Friction inventory

Severity: **S1** = blocks adoption of the library for real apps; **S2** = significant tax on
every app; **S3** = papercut.

### F1 — Bootstrap duplication (S1)

**Evidence.** `apps/native-gui-examples/examples/common/platform_backend.rs` (54 lines) is re-declared with
`#[path = "common/platform_backend.rs"]` in 46 `gui_*` examples; each entry point adds
`#[cfg(any(all(target_os = "linux", feature = "gtk-backend"), all(target_os = "windows",
feature = "windows-backend")))]` around its `main`, imports, and module declarations, plus a
`#[cfg(not(any(...)))]` fallback `main`. Totals: 210 `#[cfg(any(...))]` lines, 46 fallback
mains, 0 supported library entry points.

**Why it hurts.** A newcomer's first 40 lines are platform configuration, and getting them wrong
produces confusing errors under `cargo check --examples` (default features). The instructions in
`AGENTS.md` (“examples must compile with default features”) force the duplication.

**Fix class.** A library bootstrap API (`DX-002`) that selects the backend at compile time behind
the existing feature flags and keeps the Mock path default. This is the single highest-leverage
change: it deletes ~40 lines and 4 cfg blocks from every new app.

### F2 — Per-call `GuiResult` and `.expect(` noise (S1)

**Evidence.** 1,207 `.expect(` calls in example code; 128 `GuiResult<` occurrences in
`crates/native-gui-core/src/ui.rs` alone. `ui.set_text(id, ...)` returns `GuiResult<()>`, as do `attach`, `show`,
`set_size`, `set_value`, and 80 more. App code treats failures as impossible (`expect("attach
root")`) because it wrote the tree itself.

**Why it hurts.** The dominant visual texture of app code is error plumbing rather than
structure, and the failure mode is a runtime panic whose message is a string, not a compile
error pointing at the wrong widget kind. Rust's strength — the compiler knowing the widget
graph — is left unused.

**Fix class.** Keep the existing fallible API (dynamic code needs it) and add layers above it:
(a) the `DX-004` message step lets `update`/`sync` propagate with `?` inside one function;
(b) the `DX-007` gate decides whether typed handles (compile-time widget-kind checking) justify a
proc macro; (c) `DX-002`'s builder can collect errors and report once at `build()`.

### F3 — Manual event routing, no handler context (S1)

**Evidence.** 32 `UiEvent` variants in `crates/native-gui-core/src/events.rs`. `dispatch_events`/`run_until_closed` take
`F: FnMut(UiEvent)` (`crates/native-gui-core/src/ui.rs`), so the handler cannot call `ui.set_*`; the flagship board must
serialize its reaction into `Vec<Action>`, then `apply`, then `render`
(`apps/native-gui-examples/examples/gui_todo_board.rs`). Examples contain 88 `widget_id ==` comparisons and 20 event
`match` blocks. The only registered-callback APIs cover menu items and window close/resize.

**Why it hurts.** Three problems in one: (1) the borrow contract forces an action-queue
architecture most apps do not want; (2) routing by id comparison is error-prone and invisible —
a typo silently does nothing; (3) payload events (`Toggled { checked }`, `TextSubmitted { text }`)
require repetitive destructuring at every call site.

**Fix class.** `DX-003`: an additive method giving handlers `&mut Ui` (e.g.
`run_until_closed_with(|ui, event| ...)`). `DX-004`: a `Routes<M>`/message-step layer (prototype
proven) so app code answers `Msg` values, not events. Both are library-local and testable on
Mock; keep the runner shape consistent with the desktop `Application` contract.

### F4 — No state→widget binding (S2)

**Evidence.** `Signal` (B-151) is an observer with no widget story. Every app writes its own
sync logic; the todo board's per-column dirty flags (B-016) and the file manager's `*_dirty`
booleans are two independent, hand-rolled implementations of the same idea.

**Why it hurts.** The natural Rust pattern — model in plain structs, render from the model — is
punished: a naive `render()` rewrites every widget every frame, which on native backends destroys
scroll/hover/IME state (documented in B-016).

**Fix class.** `DX-005`: retained writers (`Bindings::text(ui, id, value)` writes only on change;
prototype implements 5 property kinds) plus a documented `Signal` → message-queue bridge. True
two-way binding for text inputs is deferred until the IME echo rules (B-016, B-225/B-228) are
settled — an echo loop that resets composition is worse than no binding.

### F5 — Collections are whole-value (S2)

**Evidence.** `set_data_list_items`, `set_tree_items`, `set_data_grid_rows` replace entire
contents. No memoization helper exists. Examples maintain parallel row→identity vectors by hand
(`places_paths`, `tree_paths`, `visible_entries` in the file manager).

**Why it hurts.** Every model change risks reload churn; identity mapping is manual and drifts
from the widget; keyed updates (the thing real kanban boards need) are impossible without
rebuilding rows.

**Fix class.** Short term, `DX-005`'s memoized `rows()` (prototype proven: no reload when rows are
unchanged). Medium term, `DX-009`: a doc-first, Mock-first design for keyed row updates
(`set_rows_keyed`-style API with stable keys), which needs backend work (GTK/Win32 list rebuild
semantics) and therefore starts with `docs/roadmaps/widget-expansion-roadmap.md`, per `AGENTS.md`.

### F6 — Two declarative surfaces, neither complete (S2)

**Evidence.** `ui!` supports: window root; `label|button|checkbox|text_input|text_area` with
literal text; `progress_bar|slider`; `container`; `any <id>: [WidgetKind]`. It has no layout
attributes, no `set_*` properties, no events, no children loops, and fixed panic messages.
`Node` has 26 typed constructors and full flexbox styling but no macro ergonomics and is separate
from `ui!`.

**Why it hurts.** Authors must choose between two partial tools and drop to raw `create`/`attach`
for anything real (all app examples do). Generated docs and examples show both, teaching neither
as *the* way.

**Fix class.** `DX-006`: extend `ui!` with attributes (`size`, `gap`, `padding`, `direction`,
`bg`, `checked`, `value`, `tooltip`, `enabled`) and an optional `attach`-style block, and add a
`menu!` companion (F7). Document the split clearly: `ui!` = static structure, `Node` = dynamic
structure, both = same `Ui`. A future proc macro (`DX-007`) would unify them only if the gate
passes.

### F7 — Menu construction is verbose (S3)

**Evidence.** Building a menu bar takes 4 API calls per item plus id bookkeeping
(`create_menu`, `add_submenu`, `add_menu_item(_with_shortcut)`, `attach_menu_to_window`), and
every app re-rolls its own `MenuItemId` capture pattern (menu items are match arms keyed by id in
all app examples).

**Why it hurts.** Menus are the most common "real app" feature and the least ergonomic surface;
shortcut parsing exists but presentation is per-backend (B-218).

**Fix class.** `DX-006` `menu!` macro returning a struct/map of ids, combined with `Routes::on_menu`.

### F8 — Lifecycle scaffolding and discoverability (S2)

**Evidence.** Each app re-implements: data-dir resolution, seeded first run, versioned/atomic
persistence, debounced save, dirty title, close handling (`gui_todo_board` ~90 lines of it).
`docs/guides/tutorial.md` is 283 lines and teaches imperative plumbing. There is no `prelude`, no
cookbook page, and `starter-template/` predates the recent API growth (theme, focus, async,
i18n). The product roadmap's M8 row still says “Planned” although `ui!` shipped in B-151.

**Why it hurts.** "Batteries included" is a selling point for app frameworks; here every adopter
rebuilds batteries, and the roadmap under-reports shipped work.

**Fix class.** `DX-008`: a `prelude`, an "app in 30 lines" tutorial built on DX-002…005, a
refreshed `starter-template/`, a cookbook page (dialogs, persistence, async, menus), and a
roadmap status sync. Also update `docs/example-gallery.md` with a DX before/after entry.

## 5. Option families

| Option | Shape | Cost | Benefit | Risk | Verdict |
|---|---|---|---|---|---|
| **A. Extend `ui!` (macro_rules)** | Attributes, menu macro, optional blocks | S–M, no deps | Immediate ergonomics; stays in-crate; Mock-testable | macro_rules cannot type-check attributes or give good errors; grammar can become cryptic | **Do** (DX-006) for attributes + `menu!`; do not stretch it into a general DSL |
| **B. Route table (`Routes<M>`)** | Id → message mapping, consumed by a step function | S, no deps | Removes event matching entirely; ignore-by-default; payload mappers stay typed | Two lookup maps + closures per app; needs a documented ownership story for dynamic widgets | **Do** (DX-004), prototype proven |
| **C. Retained bindings + `Signal` bridge** | Change-only writers; signal → queue | S, no deps | Zero-write idle frames; model-driven rendering; kills the dirty-flag reinvention | Two-way text binding needs IME echo policy; naive subscription closures cannot touch `Ui` | **Do** (DX-005) for one-way writes; defer two-way |
| **D. Thin app runner (`Application`)** | `build`/`update`/`sync` + backend bootstrap | M | Single entry point; hands `&mut Ui` to app code; hides cfg boilerplate | Must not grow into a scheduler; over-abstraction obscures backend behavior | **Do a thin version** (DX-002 + DX-003) |
| **E. Proc-macro DSL (`view!`)** | Typed handles, checked attributes, real span errors, loop syntax | L (new crate, syn/quote, MSRV, CI lanes) | Highest DX ceiling; compile-time widget-kind safety | Toolchain/dep cost; "small public API" principle; maintenance burden across backends | **Defer** (DX-007 RFC with kill criteria); revisit after DX-002…006 land |

Design constraints that apply to all options (from `AGENTS.md`): additive API only, backend-agnostic
core, Mock-first with at least one native backend parity, no platform work in examples, doc-first
for new widget/API designs.

## 6. Prototype evidence (`apps/native-gui-examples/examples/dx_api_prototype.rs`)

The prototype implements the F3/F4/F5 fixes **entirely on top of the current public API** (no
library changes) to prove the shapes are expressible and the ergonomics hold. It is a spike
artifact, intentionally not wired into the example runners.

What it contains:

- `Routes<M>` — `on(id, msg)`, `on_event(id, mapper)` for payload events, `on_menu(item, msg)`,
  `translate(&UiEvent) -> Option<M>` with unmatched events ignored. Internally one widget map and
  one menu map; routing is data, not control flow.
- `Bindings` — retained writers `text`, `checked`, `value`, `enabled`, `rows` that write only on
  change and count writes/skips for assertions.
- `DemoApp::build` / `update(&mut Ui, Msg)` / `sync(&mut Ui, &mut Bindings)` and a
  `step(ui, app, ids, routes, bindings, event)` that translates → updates → renders once.
- 7 unit tests (route translation incl. payloads and menu items; write-once-then-suppress;
  message application; disabled-state gating; unknown events; typed error surfacing) and a
  9-scenario headless walkthrough in `main`.

Observed results (2026-09-13):

- `cargo test --example dx_api_prototype` → **7 passed, 0 failed**.
- `cargo run --example dx_api_prototype` → **PASS — 9 scenarios, 0 failures**, exit 0.
- Idle sync performs **zero** widget writes; a list reload happens only when rows change.
- An unrouted event (`WidgetId(9999)`) is a no-op with zero writes and no panic.

What it proves:

1. A routing layer needs no backend or core changes; it composes with existing events and ids.
2. Retained, change-only writing is trivial to implement and observable — the B-016 class of
   defect can be structurally prevented, not just fixed case by case.
3. `update(&mut Ui, Msg)` is the natural authoring shape; the missing piece in the library is
   only *handing `&mut Ui` to the step* (DX-003).

What it does **not** prove (honest limits):

- It does not measure native backends; only Mock. A native smoke run belongs to each follow-up.
- `rows()` is memoization, not incremental keyed sync — scroll preservation on *changed* data
  still depends on DX-009 and backend capabilities.
- Routing closures run at dispatch time; callback ordering relative to registered
  `Ui::on_*` callbacks is inherited from `dispatch_event` and must be documented as a contract.
- It says nothing about proc-macro ergonomics (DX-007) — that gate stays open.

## 7. Recommended plan (DX-002 … DX-009)

Each item is scoped to land independently with Mock tests, and any native code follows the
existing parity rules.

### DX-002 — Application bootstrap API (B-256, P1)

**Outcome.** `native_gui::app` with `App::run(title, build)` / `run_app(...)`: picks the
compile-time backend (GTK/Win32/Cocoa behind existing features), falls back to Mock under default
features, normalizes the platform init (GTK `init`, Win32 class name), owns the loop, and returns
`GuiResult<()>`. Examples 47…90 then shrink to one `main`.
**Evidence plan.** Migrate `gui_todo_board`, `gui_controls_lab`, `gui_preferences`: measured
removal of ~40 cfg/boilerplate lines each; Mock test drives `run_app` to `WindowClosed`.
**Kill criterion.** If the generic type cannot be hidden without exposing backend types in the
public signature (e.g., `App<B: Backend>` leaks), ship bootstrap helpers per backend
(`native_gui::app::run_default`) instead of a generic builder.

### DX-003 — Handler context access (B-257, P1, small)

**Outcome.** Additive runner/step APIs that hand handlers `&mut Ui<B>`:
`Ui::run_until_closed_with(|ui, event| ...)` and `Ui::dispatch_events_with(|ui, event| ...)`,
with documented reentrancy rules (handlers may call any `Ui` API; registered callbacks run
before the handler, exactly as today).
**Evidence plan.** Mock test: handler calls `set_text` during dispatch; ordering assertions;
cross-check with the desktop `DesktopEventSource` design.
**Kill criterion.** If reentrancy proves unsound (an event produced by a handler drops output),
restrict to a `Ctx` newtype that hides event-source methods.

### DX-004 — Event routes + message step (B-258, P1)

**Outcome.** `Routes<M>` (prototype lift) plus an integration point: either
`run_app(|ui, app| ...)`-style step or `Ui::run_routed(&routes, |ui, msg| ...)`. Ignore-by-default
semantics, payload mappers, menu routes, and a defined ordering relative to registered callbacks.
**Evidence plan.** Prototype tests move into the library; migrate the todo board's event match to
routes and compare line counts (expected: the 3-phase queue collapses to `update`).
**Kill criterion.** If every real example needs mappers that return `Option<M>` with no reduction
in code, keep `Routes` as an example/utility crate instead of core.

### DX-005 — Retained bindings + `Signal` bridge (B-259, P1)

**Outcome.** `Bindings` (five property writers + rows) in the shared crate, documented
one-way model→widget flow; `Signal` gains a documented bridge pattern (subscribe → bounded queue →
apply on the UI thread, using `async_ui` primitives). Explicitly defer two-way text binding until
IME echo rules are settled; document the guard when it lands.
**Evidence plan.** Prototype tests into the library; todo board switches its dirty flags to
`Bindings` with identical idle-write behavior (assert 0 idle writes in `mock_todo_board`).
**Kill criterion.** If `Bindings` grows per-widget special cases beyond simple scalars/rows,
split it: keep scalar writers, and push collections into DX-009.

### DX-006 — `ui!` attributes and `menu!` (B-260, P2)

**Outcome.** `ui!` accepts per-node attributes (`size`, `gap`, `padding`, `direction`, `bg`,
`checked`, `value`, `tooltip`, `enabled`) and keeps a static-tree contract; `menu!` builds,
attaches, and returns named menu/item ids; both documented as macros over the same `Ui` calls.
**Delivered in two slices.** B-260 shipped `size`/`tooltip`/`enabled`/`checked`/`value`/
`direction`/`bg` plus `menu!`; the `gap`/`padding` slice (B-389) needed runtime setters first and
landed with `Ui::set_container_gap`/`Ui::set_container_padding` (+ `WidgetSpec` fields and
`WidgetProperty` rows restricted to `Container`/`GroupBox`), uniform logical-pixel values, GTK box
spacing plus CSS padding and the Win32 planner gap/inset, documented in
`docs/roadmaps/widget-expansion-roadmap.md` section "Container gap and padding (DX-006b, B-389)".
**Evidence plan.** Doctests + Mock tests (attribute → `WidgetSpec`), menu test emitting
`MenuItemSelected`, plus one real example rewritten.
**Kill criterion.** If macro grammar needs error-prone punctuation (lookahead hacks), stop at
`menu!` and route attributes through a `style`/`props` builder method instead.

### DX-007 — Typed handles / proc-macro decision (B-261, P2, gated)

**Outcome.** An RFC deciding whether `native-gui-macros` (proc macro crate, optional feature)
should provide `view!` with typed handles (`LabelId`, `ButtonId`) and compile-time attribute
checking; includes workspace layout, MSRV, dependency, CI lane, and API-stability costs.
**Gate.** Only start after DX-002…006 have shipped and the tutorial/starter rewrite (DX-008) shows
which frictions remain. Required disconfirmation: a prototype in a branch that compiles one real
example and reports error quality.
**Kill criterion.** If the macro cannot improve on `ui!` for the three migrated apps, close as
"not pursuing" and invest in DX-009 instead.

### DX-008 — DX docs, prelude, starter refresh (B-262, P2)

**Outcome.** `native_gui::prelude`; tutorial rewritten to "app in ~30 lines" on
DX-002…005; `starter-template/` updated; cookbook page (dialogs, persistence, async, menus,
theming); `docs/example-gallery.md` before/after entry; roadmap M8 status corrected; CHANGELOG.
**Evidence plan.** Doc builds + `cargo check` on the template; links verified per B-065 rules.

### DX-009 — Keyed collection updates (B-263, P2, design-first)

**Outcome.** Doc-first design in `docs/roadmaps/widget-expansion-roadmap.md` for stable-key row updates
(`set_rows_keyed` or `RowSet` with keys) including removal/insert/update semantics per backend,
selection preservation, and Mock reference behavior; implementation only after the design passes
review (same pattern as B-039/B-040).
**Evidence plan.** Design doc + Mock-only prototype; native parity scoped in the implementation
row.

## 8. Program-level acceptance metrics

Proposed targets to judge the DX program (all measurable in CI/headless):

1. A new app's entry point contains **0** `#[cfg(...)]` lines (DX-002).
2. The demonstration app core contains **0** `.expect(`, **0** `match UiEvent`, **0**
   `widget_id ==` (DX-003/004; prototype meets this today).
3. Idle loop passes perform **0** widget writes, asserted in Mock walkthroughs (DX-005; prototype
   asserts this).
4. First-app tutorial ≤ ~30 lines of code, no platform cfg (DX-008).
5. `starter-template/` compiles with default features and runs on Mock out of the box.

Metrics 1, 2, 4, and 5 are enforced by `scripts/check_dx_metrics.py --run` (with
fixture tests in `scripts/check_dx_metrics_test.py`), which renders the template
into a scratch directory, substitutes the path dependency, and asserts the
headless Mock banner. Metric 3 stays owned by the Mock walkthroughs
(`mock_todo_board`, `dx_api_prototype`).

## 9. Non-goals and explicit deferrals

- **No immediate-mode rendering model.** The library is retained and native; egui-style
  immediate ergonomics are adopted locally (builders return useful handles), not as an
  architecture.
- **No proc-macro dependency before DX-007's gate.** Keeping `default = []` and a small
  dependency tree is a feature.
- **No hidden global state.** No thread-local `Ui`, no `Any`-downcasting registries; `&mut Ui`
  is passed explicitly.
- **No reactive dependency graph.** Retained writers, not subscription graphs; when a graph is
  needed, `Signal` + explicit messages suffice and are debuggable.
- **No breaking signature changes.** All runner/macro additions are additive; existing
  `run_until_closed`, `dispatch_events`, `ui!`, and `Node` continue to work.
- **No platform work in examples.** Everything in DX-002…005 lives in the library with Mock +
  native coverage, per `AGENTS.md`.

## 10. Peer comparison (concepts, not code)

| Ecosystem | Authoring model | Borrow | Avoid |
|---|---|---|---|
| egui | Immediate mode; `ui.button("x").clicked()` returns a response | Local ergonomics: answers instead of events; builder returns handle | Immediate re-layout model; not compatible with native retained widgets |
| iced | Elm/MVU: `Message` enums, `update(state, msg) -> Command` | Message-driven update (DX-004) and explicit app state | Forcing a single state ownership model and command runtime |
| Slint | Dedicated `.slint` DSL + compiler, generated Rust | Proves the DX ceiling of a typed declarative language | New language/toolchain; far beyond this crate's scope today |
| Dioxus | RSX proc macro; typed components/props | Typed handles + compile-time props are the target of DX-007 | Proc-macro-first design before the gate |
| gpui | Retained, context-centric handlers (`cx.listener(...)`) | Handlers receive a context giving UI access (DX-003) | Entity/context framework weight |
| GTK-rs / Win32 (native) | Builder patterns; message loops | Native control semantics the backends already abstract | Re-exposing native types in the portable API |
| Qt/QML, WinUI/XAML | Markup + codegen + properties | Declarative markup with bindings is the long-term direction | Code generation as a prerequisite for basic apps |

## 11. Open questions

1. **Runner ownership.** Should the routed step live on `Ui` (`Ui::run_routed`) or in an `app`
   module (`App::run`)? DX-003 should follow the desktop runner contract.
2. **Routing vs callbacks.** Registered `Ui::on_*` callbacks and `Routes` overlap; do we keep both
   (callbacks for immediate no-state actions, routes for the update loop) or deprecate one
   pattern? Recommend: keep both, document the precedence contract.
3. **Two-way binding.** Text inputs need echo and IME rules (B-016/B-225/B-228); until then,
   one-way retained writes are the supported binding.
4. **Error UX.** Should `Bindings` return `GuiResult<bool>` (as prototyped) or silently skip on
   wrong kinds? Recommend keeping typed errors; the prototype shows the cost is one `?`.
5. **Metric ownership.** Who re-measures the counters in section 2 when DX items land, and where
   are the results recorded? Recommend folding the metrics table into the DX-008 docs item.

## Appendix A — measurements and commands

```powershell
$ex = Get-ChildItem examples -Filter *.rs -Recurse
$all = ($ex | Get-Content -Raw) -join "`n"
"expect=$( ([regex]::Matches($all,'\.expect\(')).Count )"
"cfg_any=$( ([regex]::Matches($all,'#\[cfg\(any\(')).Count )"
"widget_id_eq=$( ([regex]::Matches($all,'widget_id == ')).Count )"
"ui_pub_fns=$( ([regex]::Matches((Get-Content src\ui.rs -Raw),'    pub fn ')).Count )"
```

Reproduce the prototype evidence:

```powershell
cargo test --example dx_api_prototype
cargo run --example dx_api_prototype
```

## Appendix B — before / after sketch (counter + notes)

Current style (condensed from real examples — event match, id comparisons, three-phase queue):

```rust
let dispatched = ui.dispatch_events(|event| {
    if let UiEvent::Clicked { widget_id } = event {
        if widget_id == increment { counter += 1; }
    }
})?;
ui.set_text(status, &format!("Count: {counter}"))?;  // and again after every pass
```

Prototyped style (routes + message step + retained sync, all on the current public API):

```rust
routes.on(increment, DemoMsg::Inc);
// ...
while let Some(event) = ui.poll_event()? {
    step(&mut ui, &mut app, &ids, &routes, &mut bindings, event)?;
}
```
