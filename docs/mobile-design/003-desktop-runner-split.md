# MOB-DESIGN-003 — Desktop runner split and compatibility RFC

> **Status:** design only. No trait has changed yet; nothing in this document is a
> shipped capability.
>
> **Backlog row:** `B-134` — MOB-DESIGN-003 desktop runner split and compatibility
> RFC.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 2 (pillar P1
> and the "Shared architecture target" sketch with `DesktopEventSource`),
> section 3 (Bet 1: "desktop examples remain source-compatible"), section 6
> (NOT-doing items 2/4/6 for the trait boundary), section 8 (Y1 Q1/Y1 Q4 gates:
> "Current `Backend` cannot be split without breaking desktop call sites";
> "No source-compatible desktop migration path exists" kill criterion), section 10
> (Recommendation 1).
>
> **Sibling designs:** `001-crate-and-host-layout.md` (module map, D9),
> `002-lifecycle-state-machine.md` (`UiHost`/`Application`, references this
> document's §3 and §6), `004-viewport-and-units.md` (`ViewportMetrics` in the
> host hooks), `005-capability-contract.md` (capability IDs named in refusals).
> Lane L8 designs the bridge ABI (B-139), Mock host (B-140), and host plans
> (B-141/B-142) that consume this split.

## 1. Scope and required outcomes

The row requires, in order: define `DesktopEventSource`; decide the
`Backend::poll_event`/`wait_event` compatibility-or-migration path; constrain
`Ui::run_until_closed`; specify callback dispatch ownership; document `Send`/`Sync`
bounds and main-thread assertions; include before/after Rust snippets for desktop
and mobile apps; and prove with fixtures that desktop call sites stay valid while
mobile host types cannot accidentally satisfy the desktop blocking runner.

## 2. Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | `Backend::poll_event`/`wait_event` **move** to `pub trait DesktopEventSource: Backend`, implemented by `MockBackend`, `GtkBackend`, `Win32Backend`, `CocoaBackend`. This is a documented **migration path**, not a compatibility shim. | The plan's section 8 kill criterion says "no source-compatible desktop migration path exists" fails the gate — a mechanical, documented path satisfies it; keeping *two* ways to own the desktop loop re-opens the runtime hole the split closes. `Backend` keeps its portable method set (79 methods), and the trait doc's method-group table is updated at implementation time. |
| D2 | The mobile-side counterpart is `pub trait MobileHostBackend: Backend` in `src/mobile/host.rs` with `host_attach`/`host_detach`. `UiHost<B>` is bounded on it; `UiHost` docs in 002 are refined to this bound. | Symmetry: desktop backends satisfy `DesktopEventSource`, mobile backends satisfy `MobileHostBackend`, `MockBackend` satisfies both because it is the test backend for both worlds. Layering: `src/ui.rs` never names mobile types; the mobile module declares its own subtrait. |
| D3 | The whole runner family — `poll_event`, `wait_event` (today private), `dispatch_events(_with)`, `run_until_closed(_with)`, `run_routed`, `dispatch_routed` — moves into `impl<B: DesktopEventSource> Ui<B>` with **unchanged signatures and behavior**. | Constraining only `run_until_closed` would leave `dispatch_events` callable over a mobile backend, recreating ambiguity. Concrete-backend call sites (all examples, tests, and `app::run`) compile unchanged. |
| D4 | No deprecated aliases, no `#[deprecated]` forwarding methods on `Backend`. | Two spellings of "this backend owns an event pump" would let a mobile backend opt into a runner whose `wait_event` can never succeed. |
| D5 | `UiProxy` stays the only cross-thread channel (existing `src/async_ui.rs`). Neither new trait adds `Send`/`Sync` bounds; `UiHost` is `!Send + !Sync` by construction plus a runtime UI-thread assertion (§6). | The plan's MOB-C09 keeps background work behind the sendable proxy; native hosts must never be touched off the UI thread. |
| D6 | `Backend` keeps `wake_handle()` unchanged (default `None`). Mobile backends may later return a closure that schedules a UI-thread pump; B-138 owns that contract. | No trait surgery needed for the wake path; `Ui` already treats it as optional. |
| D7 | The `Ui` task drain (`drain_task_commands`, today a private step inside `poll_event`) becomes independently callable at `pub(crate)` scope so `UiHost` can service `UiProxy` completions **without** a `DesktopEventSource`. | Without this, mobile could not drain background completions at all; B-138's whole contract depends on it. |
| D8 | Migration lands in one change set with a `CHANGELOG.md` entry and a `docs/guides/backend-development.md` §10 expansion record (two traits, two refusal rows). | Repo conventions: backend surface changes are recorded where backend authors look. |
| D9 | `app::run`/`App<B>` are unchanged; the mobile entry point is `UiHost` (002). Desktop and mobile deliberately share the `App` trait, not the runner. | "One runner shape" from the backlog coordination note means one *application* shape: `build`/`update`/`finish` + `lifecycle` on mobile; the process-level driver stays platform-owned. |
| D10 | This is a pre-1.0 breaking change for external `Backend` implementors, accepted and documented in the migration section. | crate version is 0.1.x; the plan sequences it in the substrate phase, before any mobile widget row (Y1 Q1-Q2), so nothing else is destabilized. |

## 3. Trait surgery

### 3.1 `Backend` — after

```rust
// src/ui.rs — portable subset only (79 methods today minus the two moved ones)
pub trait Backend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()>;
    // … all widget/collection/presentation/menu/dialog/clipboard/theme/
    //    display/canvas/accessibility methods, unchanged …
    fn wake_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>> { None }
    // NOT here anymore: poll_event, wait_event (→ DesktopEventSource)
}
```

### 3.2 `DesktopEventSource` — new, in `src/ui.rs`

```rust
/// A backend that owns a desktop-style blocking event pump.
///
/// Implemented by MockBackend, GtkBackend, Win32Backend, and CocoaBackend.
/// Mobile backends deliberately do **not** implement it: their events are
/// delivered by the host bridge through `UiHost` (002), never by blocking.
pub trait DesktopEventSource: Backend {
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;
    fn wait_event(&mut self) -> GuiResult<UiEvent>;
}
```

Implementation notes frozen here: method bodies move verbatim from the four
existing `impl Backend` blocks; `MockBackend`'s queue semantics (including the
`TasksPending` wake marker) are unchanged, so every existing Mock test and
`tests/functional_flow.rs` scenario runs against the same behavior.

### 3.3 `MobileHostBackend` — new, in `src/mobile/host.rs`

```rust
/// A backend that can host the mobile lifecycle contract (002).
pub trait MobileHostBackend: Backend {
    /// Binds the native host surface for a new generation. Called before the
    /// retained graph is replayed and before `HostAttached` is delivered.
    fn host_attach(&mut self, generation: HostGeneration, metrics: &ViewportMetrics) -> GuiResult<()>;

    /// Drops every native object for the ending generation. After this returns,
    /// no backend method may touch the old generation's native handles.
    fn host_detach(&mut self, generation: HostGeneration) -> GuiResult<()>;

    /// Moves backend-queued events into `out`. Real hosts return 0 (their glue
    /// delivers through `UiHost::deliver_event`); the Mock host injects here.
    fn drain_queued_events(&mut self, out: &mut Vec<UiEvent>) -> GuiResult<usize> { Ok(0) }
}
```

Rebuild after detach: `UiHost` replays the retained graph through the **existing**
`Backend` methods — `create_widget` per spec in creation order (specs keep their
original `WidgetId`s), then `add_child` per retained edge, then a spec-faithful
re-apply pass — with no additional trait method. Backends may add a private fast
path behind `host_attach`; the observable contract (002 §6) is
"native controls match the retained specs before `HostAttached`".

`UiHost` bound after this RFC:

```rust
pub struct UiHost<B: MobileHostBackend> { … }
```

### 3.4 `Ui` — runner family bound

```rust
impl<B: Backend> Ui<B> {
    pub fn new(backend: B) -> Self;
    pub fn create(&mut self, kind: WidgetKind, text: Option<&str>) -> GuiResult<WidgetId>;
    // …all builder/setter/menu/dialog methods, unchanged…
}

impl<B: DesktopEventSource> Ui<B> {
    pub fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;              // unchanged behavior
    fn wait_event(&mut self) -> GuiResult<UiEvent>;                         // unchanged behavior
    pub fn dispatch_events<F>(&mut self, handler: F) -> GuiResult<usize> where F: FnMut(UiEvent);
    pub fn dispatch_events_with<F>(&mut self, handler: F) -> GuiResult<usize> where …;
    pub fn run_until_closed<F>(&mut self, handler: F) -> GuiResult<()> where F: FnMut(UiEvent);
    pub fn run_until_closed_with<F>(&mut self, handler: F) -> GuiResult<()> where …;
    pub fn run_routed<M, F>(&mut self, routes: &Routes<M>, handler: F) -> GuiResult<()> where …;
    pub fn dispatch_routed<M, F>(&mut self, routes: &Routes<M>, handler: F) -> GuiResult<usize> where …;
}
```

## 4. `Ui::run_until_closed` constraints (normative)

1. **Availability:** compiles only for `B: DesktopEventSource`. Mobile backends
   cannot satisfy it, accidentally or otherwise (§9 negative fixture).
2. **Ownership:** it owns the calling thread until `WindowClosed`/`AppFlow::Exit`
   — the desktop contract stays exactly as documented in `src/ui.rs` today
   (efficient blocking through `wait_event`; `pre_dispatch` → registered
   callbacks → handler).
3. **Not for mobile:** mobile hosts must never call it (it cannot be expressed on
   a mobile backend, which is the enforcement); the reference app's desktop-only
   runs go through `app::run` as today.
4. **No new thread checks on desktop:** the existing thread discipline of each
   backend is unchanged; this RFC adds no runtime assertion to desktop runners.
5. **Reentrancy:** unchanged — the `&mut Ui` borrow prevents re-entering runners,
   and handler-produced events are queued and delivered in the same drain,
   exactly as the current doc comments state.

## 5. Callback dispatch ownership (normative)

- The **event driver** owns the loop: desktop `run_until_closed*`/`dispatch_*`,
  mobile `UiHost::deliver_event`/`pump`. There is exactly one driver per `Ui`.
- `Ui` owns callback invocation: for each event, `pre_dispatch` runs (layout-root
  recompute, focus bookkeeping), then registered `Ui::on_*` callbacks, then the
  driver's handler (`App::update` on mobile).
- Backends **never** invoke application code; they only queue events
  (`DesktopEventSource`) or expose the host surface (`MobileHostBackend`). This
  is already true today and becomes normative here.
- Mobile dispatch helpers needed by `UiHost` (per-call single-event dispatch and
  the task drain, D7) are crate-internal (`pub(crate)`); no new public `Ui` API
  is added beyond the bound move.

## 6. `Send`/`Sync` bounds and main-thread assertions

| Type | `Send` | `Sync` | Rationale |
|---|---|---|---|
| `Backend` trait / impls | no bound (native handles are usually `!Send`) | no bound | unchanged; desktop backends own OS objects |
| `Ui<B>` | auto (`!Send` when `B` is) | auto | unchanged |
| `DesktopEventSource` | no bound | no bound | blocking pump stays on its owner thread |
| `UiProxy` | **`Send + Sync`** | yes | the only sanctioned cross-thread channel (existing `async_ui`) |
| `Application<B>` | no bound | no bound | runs only inside drivers on the UI thread |
| `UiHost<B>` | **`!Send`** (enforced) | **`!Sync`** (enforced) | native host callbacks must never be driven from another thread |
| `AttachToken` | `Copy` (sendable value, not a credential for another thread) | | misuse is caught by the runtime assertion below |

Enforcement of `UiHost`:

1. **Compile time:** `UiHost` carries `PhantomData<*mut ()>` so it is `!Send +
   !Sync` even when `B: Send`. Worker threads cannot move or share it.
2. **Runtime (defense in depth):** `attach` records `std::thread::ThreadId`.
   Every entry point checks `thread::current().id()` **first** — before the
   generation guard of 002 §5 — and returns
   `GuiError::HostThreadViolation` on mismatch, incrementing
   `diagnostics.thread_violations`. Never panics (a panic across JNI/Objective-C
   would unwind into the host).
3. **Sanctioned pattern:** background work posts through `UiProxy`; the UI
   thread drains it in `UiHost::pump`/`deliver_event` (D7). B-138 designs the
   completion/queue-limit details; this RFC only guarantees the drain exists.

Error surface: `GuiError::HostThreadViolation` is the fourth additive variant of
002 §9 (`IllegalLifecycle`, `StaleAttachToken`, `HostTerminated`,
`HostThreadViolation`); all four land together with `#[non_exhaustive]`.

## 7. Compatibility and migration

| User class | Impact | Action |
|---|---|---|
| Desktop apps using concrete backends (`Ui<Win32Backend>`, `Ui<GtkBackend>`, `Ui<MockBackend>`, `app::run`) | none | none — identical call sites, identical behavior |
| Desktop apps using `Box<dyn Backend>`/generic `B: Backend` + runner methods | compile error on the runner call | add `+ DesktopEventSource` to the bound (snippet 2 below) |
| In-repo backends (`mock`, `linux_gtk`, `windows_win32`, `macos_cocoa`) | mechanical | move `poll_event`/`wait_event` bodies into `impl DesktopEventSource for X` (snippet 3) |
| External `Backend` implementors | mechanical, **breaking** | same as above; the crate is pre-1.0, the change is announced in `CHANGELOG.md`, and the compiler error names the missing trait |
| Mobile backends (new code) | none | implement `Backend + MobileHostBackend`; runner methods do not exist for them |
| Mock tests / `tests/functional_flow.rs` / benches | none | `MockBackend` implements both traits; call sites unchanged |

No compatibility shims (D4). The migration is three mechanical steps, and §9
pins a compile-only fixture proving the desktop surface did not move.

## 8. Before/after snippets

**1. Desktop app — unchanged in both worlds.**

```rust
// BEFORE (today) and AFTER (post-split): byte-identical
let backend = platform_backend();               // Win32/GTK/Cocoa/Mock
let mut ui = Ui::new(backend);
let window = ui.create(WidgetKind::Window, Some("Demo"))?;
ui.show(window)?;
ui.run_until_closed(|event| {
    if let UiEvent::WindowClosed { .. } = event { /* exiting */ }
})?;
```

**2. Generic helper over `B: Backend` — bound widens.**

```rust
// BEFORE
fn drain_all<B: Backend>(ui: &mut Ui<B>) -> GuiResult<usize> {
    ui.dispatch_events(|_| {})
}

// AFTER
fn drain_all<B: DesktopEventSource>(ui: &mut Ui<B>) -> GuiResult<usize> {
    ui.dispatch_events(|_| {})
}
```

**3. Backend implementor — methods move, bodies verbatim.**

```rust
// BEFORE
impl Backend for MyBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> { … }
    // …
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> { self.queue.pop_front().map(Ok).unwrap_or(Ok(None)) }
    fn wait_event(&mut self) -> GuiResult<UiEvent> { self.block_until_event() }
}

// AFTER
impl Backend for MyBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> { … }
    // … (poll_event/wait_event removed here)
}
impl DesktopEventSource for MyBackend {
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> { self.queue.pop_front().map(Ok).unwrap_or(Ok(None)) }
    fn wait_event(&mut self) -> GuiResult<UiEvent> { self.block_until_event() }
}
```

**4. Desktop `app::run` — unchanged; the bound is satisfied by construction.**

```rust
// unchanged
app::run("Counter", CounterApp::default())?;
// app.rs selects the concrete backend per target and only compiles the call
// for backends that implement DesktopEventSource.
```

**5. Mobile app entry — `run_until_closed` is absent by design.**

```rust
// AFTER (mobile) — host glue (JNI/Swift, host-private) drives; app code implements
// `App<B>` + `Application<B>` (002).
let host = UiHost::new(CounterApp::default(), AndroidBackend::new()?);
// Kotlin: onStart → host.attach(metrics)?; onResume → host.resume(token)?;
//         input   → host.deliver_event(token, event)?; onDestroy → host.detach(token)?;
// There is no run_until_closed call here — `AndroidBackend: MobileHostBackend`
// does not implement `DesktopEventSource`, so it would not compile (negative fixture, §9).
```

## 9. Verification fixtures (frozen expectations; implemented with the split)

**Positive, compile-only — `tests/desktop_runner_compat.rs`** (Mock backend):

```rust
#[test]
fn desktop_runner_surface_is_unchanged_on_mock() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("compat"))?;
    ui.show(window)?;
    let _ = ui.poll_event()?;
    let _ = ui.dispatch_events(|_| {})?;
    let _ = ui.dispatch_events_with(|_ui, _event| Ok(LoopFlow::Continue))?;
    let _: fn(&mut Ui<MockBackend>, fn(UiEvent)) -> GuiResult<()> = Ui::run_until_closed;
    Ok(())
}
```

This test is byte-for-byte the existing desktop call shapes; it must compile and
pass **before and after** the split (it is written first, against today's tree,
as the red/green anchor).

**Negative, compile-fail — rustdoc `compile_fail` doctest on `DesktopEventSource`:**

```rust,compile_fail
// A backend that only implements `Backend` cannot run the desktop loop.
struct HeadlessOnly;                       // implements Backend (no DesktopEventSource)
let mut ui = Ui::new(HeadlessOnly);
ui.run_until_closed(|_| {});               // ERROR: `HeadlessOnly: DesktopEventSource` not satisfied
```

A second `compile_fail` doctest covers `ui.poll_event()` on the same stub, pinning
that the whole runner family, not just `run_until_closed`, requires the trait.

**Behavioral — existing suites unchanged:** `cargo nextest run --profile ci`,
`cargo test --doc`, and the Mock walkthroughs must pass with no test edits other
than the two fixtures above.

**Host-role symmetry check (compile-time):** a stub implementing only
`DesktopEventSource` cannot be passed to `UiHost::new` (needs
`MobileHostBackend`), and the mobile backends cannot be driven by
`run_until_closed` — both directions are type errors, demonstrated by the
`compile_fail` doctests plus the Mock fixtures.

## 10. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | `DesktopEventSource` naming: keep the plan's name (chosen) vs `DesktopEventPump`; both fixtures name it either way. | B-139 |
| OQ-2 | Should `dispatch_events`/`poll_event` also move behind the bound, or stay available to any backend for manual queue-driving? (Chosen: move; revisit if a real host needs manual polling.) | B-141/B-142 |
| OQ-3 | `drain_queued_events(&mut self, out: &mut Vec<UiEvent>)` vs an iterator shape. | B-140 |
| OQ-4 | `HostThreadViolation` payload: unit (chosen) vs `ThreadId` pair; `ThreadId` is opaque but `Debug`-printable. | B-543 |
| OQ-5 | The refactor that extracts the task drain (D7): pure internal, or expose `Ui::drain_tasks()` publicly as a desktop convenience too? | B-138 |

## 11. Cross-dependencies

- **001:** traits keep the module homes frozen there (`DesktopEventSource` in
  `src/ui.rs`; `MobileHostBackend` in `src/mobile/host.rs`).
- **002:** consumes `MobileHostBackend` (bound refinement noted in D2), the
  thread assertion (§6), and the dispatch ownership rules (§5). 002's `pump`
  becomes available for every `MobileHostBackend` via `drain_queued_events`.
- **004:** `ViewportMetrics` is a parameter of `host_attach`.
- **005:** capability IDs used in refusal payloads (`mob.c01.*`) follow its
  vocabulary; refusals never return silent `Ok`.
- **B-138:** builds on the task-drain extraction (D7) and `UiProxy`; owns queue
  limits, cancellation, and host-generation checks for completions.
- **B-139:** owns the ABI whose Rust side these traits define.
- **B-140:** implements `MockMobileHost` over `MockBackend` (both traits).
- **Desktop v1:** all desktop examples/tests must compile with zero source edits
  except bound additions where generics were used; `app::run` untouched.
