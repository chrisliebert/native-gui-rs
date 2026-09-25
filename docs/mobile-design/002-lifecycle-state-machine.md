# MOB-DESIGN-002 — Lifecycle state machine and callback contract

> **Status:** design only. No mobile code exists; this contract is not implemented
> and must not be cited as shipped behavior.
>
> **Backlog row:** `B-133` — MOB-DESIGN-002 lifecycle state machine and callback
> contract.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 2 (pillar P1,
> the "Shared architecture target" sketch, MOB-C01/MOB-C02), section 3 (Bet 1
> success and kill criteria), section 4 (critical path: lifecycle RFC before any
> widget work), section 8 (Y1 Q1-Q4 gates), section 10 (Recommendation 1).
>
> **Sibling designs:** `001-crate-and-host-layout.md` (module map: this contract
> lives in `src/mobile/lifecycle.rs` + `src/mobile/host.rs`),
> `003-desktop-runner-split.md` (desktop runner + `Backend` trait surgery),
> `004-viewport-and-units.md` (`ViewportMetrics`), `005-capability-contract.md`,
> `006-resource-handles.md`; `007…`–`012…` (lane L8: proxy, ABI, Mock host,
> host plans, manifest).

## 1. The four questions this design must answer

The row requires explicit answers before any native widget work starts:

| Question | Answer |
|---|---|
| Does `Ui` survive host recreation? | **Yes within one process.** `UiHost<B>` owns one `Ui<B>` for its whole lifetime; Android Activity recreation and iOS scene disconnect deliver `HostDetached` + `HostAttached` on the *same* `UiHost`, so the retained `WidgetSpec` graph survives. **No across process death:** a new process constructs a new `UiHost`; restoration is the application's own persistence (via `Backend::data_dir` or B-137 resources), not framework magic. |
| Which object owns application state? | The application: the `Application` impl owns state; `UiHost` owns the widget graph and dispatch. `UiHost` never serializes app state; `Terminating` is the app's documented last chance to persist. |
| When are native widget IDs invalid? | Native handles are backend-private and valid **only between `host_attach` and `host_detach`** (see §7). `WidgetId` values are portable, monotonic, never reused, and remain valid for the whole `UiHost` lifetime — including across generations. |
| How are callbacks after detach rejected? | Two independent guards: the **generation guard** (token mismatch → `GuiError::StaleAttachToken`) and the **state guard** (legal-transition table → `GuiError::IllegalLifecycle`). Rejection is transactional — no state change, no app callback, one diagnostics counter — and never a panic. |

## 2. Vocabulary and entry points

All types below live in `src/mobile/lifecycle.rs` and `src/mobile/host.rs` (001 §3).

```rust
/// Monotonic counter of host attach cycles within one UiHost. 0 = never attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HostGeneration(pub u64);

/// Opaque, copyable credential minted by `UiHost::attach`.
/// Host glue must present it with every subsequent callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachToken { generation: HostGeneration }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostState { Created, Attached, Active, Suspended, Detached, Terminated }

#[derive(Debug, Clone, PartialEq)]
pub enum LifecycleEvent {
    HostAttached(ViewportMetrics),   // ViewportMetrics: B-135 / 004
    Resumed,
    Suspended,
    MemoryWarning,
    HostDetached,
    Terminating,
}
```

`Application` extends the existing `app::App<B>` trait (which already defines
`build(&mut self, ui) -> GuiResult<WidgetId>`, `update(&mut self, ui, event) ->
GuiResult<AppFlow>`, and `finish(&mut self)`), so desktop and mobile share one
application shape — the B-134 "one runner shape" requirement:

```rust
/// Host-driven mobile application. Implemented by app code; `App<B>` supplies
/// build/update/finish, this trait adds lifecycle.
pub trait Application<B: Backend>: crate::app::App<B> {
    /// Host lifecycle callback. Default: continue.
    fn lifecycle(&mut self, _ui: &mut Ui<B>, _event: LifecycleEvent) -> GuiResult<AppFlow> {
        Ok(AppFlow::Continue)
    }
}
```

`UiHost` entry points (host glue and the B-140 Mock simulator call only these):

```rust
pub struct UiHost<B: MobileHostBackend> { /* owns Ui<B>, Box<dyn Application<B>>, state */ }

impl<B: MobileHostBackend> UiHost<B> {
    pub fn new(app: impl Application<B> + 'static, backend: B) -> Self;

    // Host → Rust lifecycle entry points. All are UI-thread-only (003 §6).
    pub fn attach(&mut self, metrics: ViewportMetrics) -> GuiResult<AttachToken>;
    pub fn resume(&mut self, token: AttachToken) -> GuiResult<()>;
    pub fn suspend(&mut self, token: AttachToken) -> GuiResult<()>;
    pub fn detach(&mut self, token: AttachToken) -> GuiResult<()>;
    pub fn memory_warning(&mut self, token: AttachToken) -> GuiResult<()>;
    pub fn terminate(&mut self, token: AttachToken) -> GuiResult<()>;
    pub fn shutdown(&mut self) -> GuiResult<()>;      // idempotent final teardown (§8); token-free

    // Host → Rust input and dispatch.
    pub fn deliver_event(&mut self, token: AttachToken, event: UiEvent) -> GuiResult<()>;
    pub fn pump(&mut self, token: AttachToken) -> GuiResult<usize>;   // drains backend queue (Mock)

    // Viewport updates (B-135 / 004) — not a lifecycle event.
    pub fn set_viewport(&mut self, token: AttachToken, metrics: ViewportMetrics) -> GuiResult<()>;

    // Queries.
    pub fn state(&self) -> HostState;
    pub fn generation(&self) -> HostGeneration;
    pub fn viewport(&self) -> Option<&ViewportMetrics>;
    pub fn diagnostics(&self) -> &HostDiagnostics;
    pub fn is_exit_requested(&self) -> bool;      // AppFlow::Exit seen (§6)
    pub fn ui(&self) -> &Ui<B>;                    // tests/diagnostics; host glue never mutates
    pub fn ui_mut(&mut self) -> &mut Ui<B>;        // between callbacks only (documented)
}
```

`UiHost` is deliberately **not** generic over the app type (`Box<dyn
Application<B>>`) so the ABI layer (B-139) carries one opaque pointer type.
`Application<B>` stays object-safe: no generics and no associated types in its
methods.

`HostConfig { pub app_name: String }` (non-exhaustive; grows additively) is the
one knob passed alongside the app for diagnostics and future saved-state keys.

## 3. State semantics

| State | Meaning | App callbacks allowed | Event delivery | Native handles |
|---|---|---|---|---|
| `Created` | `UiHost` constructed; no native context; `build` not yet run. | only `Terminating` | reject | none |
| `Attached` | Native surface bound, viewport known, `build` has run; not yet interactive. Android `onCreate`-`onStart`; iOS scene connect before activation. | yes | dropped (not yet interactive) | valid |
| `Active` | Foreground and interactive. | yes | delivered | valid |
| `Suspended` | Backgrounded; viewport frozen; input stops. | yes (state mutations allowed) | dropped | valid |
| `Detached` | Native context gone (Activity destroyed, scene disconnected). Portable graph mutations inside the `HostDetached`/`HostAttached` callbacks are allowed and applied natively at the next attach. | only `HostAttached`, `Terminating` | reject | **invalid** |
| `Terminated` | Host generation ended for good; the `UiHost` is spent. | none | reject | none |

## 4. State machine

```mermaid
stateDiagram-v2
    [*] --> Created
    Created --> Attached : HostAttached (build runs once)
    Created --> Terminated : shutdown()
    Attached --> Active : Resumed
    Attached --> Suspended : Suspended
    Attached --> Detached : HostDetached
    Attached --> Terminated : Terminating
    Active --> Suspended : Suspended
    Active --> Active : Resumed (absorbed)
    Active --> Detached : HostDetached
    Active --> Terminated : Terminating
    Suspended --> Active : Resumed
    Suspended --> Suspended : Suspended (absorbed)
    Suspended --> Detached : HostDetached
    Suspended --> Terminated : Terminating
    Detached --> Attached : HostAttached (generation + 1, native rebuild)
    Detached --> Detached : HostDetached (absorbed)
    Detached --> Terminated : Terminating
    Terminated --> [*]
    note right of Detached
        MemoryWarning is absorbed here.
        Resume/Suspend are rejected.
    end note
```

## 5. Transition table (normative)

Legend: **OK** = callback delivered; **absorb** = documented idempotency, no
callback, `absorbed_duplicates += 1`; **drop** = input discarded, no callback,
`dropped_events += 1`; **reject** = typed error, no state change, no callback,
`rejected_calls += 1`.

| # | From | Call / event | To | App callback | Result |
|---:|---|---|---|---|---|
| 1 | `Created` | `attach(HostAttached(m))` | `Attached` | `build()` then `lifecycle(HostAttached(m))` | OK, token with generation 1 |
| 2 | `Created` | `resume` / `suspend` / `detach` | — | — | reject `IllegalLifecycle` |
| 3 | `Created` | `shutdown()` | `Terminated` | — | OK (host died before first attach; no callbacks, `finish` not run) |
| 4 | `Attached` | `resume` | `Active` | `lifecycle(Resumed)` | OK |
| 5 | `Attached` | `suspend` | `Suspended` | `lifecycle(Suspended)` | OK |
| 6 | `Attached` | `memory_warning` | `Attached` | `lifecycle(MemoryWarning)` | OK |
| 7 | `Attached` | `attach` | — | — | reject `IllegalLifecycle` (duplicate attach without detach) |
| 8 | `Attached` | `detach` | `Detached` | `lifecycle(HostDetached)` | OK; native handles dropped |
| 9 | `Attached` | `terminate` | `Terminated` | `lifecycle(Terminating)` | OK |
| 10 | `Active` | `resume` | `Active` | — | absorb |
| 11 | `Active` | `suspend` | `Suspended` | `lifecycle(Suspended)` | OK |
| 12 | `Active` | `memory_warning` | `Active` | `lifecycle(MemoryWarning)` | OK |
| 13 | `Active` | `detach` | `Detached` | `lifecycle(HostDetached)` | OK; native handles dropped |
| 14 | `Active` | `terminate` | `Terminated` | `lifecycle(Terminating)` | OK |
| 15 | `Suspended` | `resume` | `Active` | `lifecycle(Resumed)` | OK |
| 16 | `Suspended` | `suspend` | `Suspended` | — | absorb |
| 17 | `Suspended` | `memory_warning` | `Suspended` | `lifecycle(MemoryWarning)` | OK |
| 18 | `Suspended` | `detach` | `Detached` | `lifecycle(HostDetached)` | OK; native handles dropped |
| 19 | `Suspended` | `terminate` | `Terminated` | `lifecycle(Terminating)` | OK |
| 20 | `Detached` | `attach` | `Attached` (generation + 1) | native rebuild **then** `lifecycle(HostAttached(m))`; `build()` does **not** run | OK, new token |
| 21 | `Detached` | `resume` / `suspend` | — | — | reject `IllegalLifecycle` |
| 22 | `Detached` | `memory_warning` | `Detached` | — | absorb |
| 23 | `Detached` | `detach` | `Detached` | — | absorb |
| 24 | `Detached` | `terminate` | `Terminated` | `lifecycle(Terminating)` | OK |
| 25 | `Terminated` | any token-taking call except `terminate` | — | — | reject `HostTerminated` |
| 26 | `Terminated` | `terminate` | `Terminated` | — | absorb |
| — | any | any token-taking call with `token.generation != generation()` | — | — | reject `StaleAttachToken` (checked **before** the state guard) |

Call-order checks for every token-taking entry point:
**(1) generation guard → (2) terminated guard → (3) transition/state guard →
(4) mutate state and deliver the callback(s).** A rejection at any step leaves
`HostState`, `HostGeneration`, the widget graph, and `HostDiagnostics`
(excluding the rejection counters) byte-identical.

## 6. Dispatch ownership and event ordering

- **Ownership.** `UiHost` owns dispatch. Host glue (Kotlin/Swift) never calls
  `Application` methods directly; it calls `UiHost` entry points. Inside
  `deliver_event`/`pump`, the pipeline is the existing one:
  backend queue → `Ui::pre_dispatch` (layout-root recompute, focus bookkeeping)
  → registered `Ui::on_*` callbacks → `Application::update`.
- **`build` runs exactly once** per `UiHost`, inside the first `attach`, before
  `lifecycle(HostAttached)` is delivered; `diagnostics.build_count` must stay 1.
  Build must create the root `WidgetKind::Window` and return it (`App::build`
  already returns `GuiResult<WidgetId>`); a build that returns an
  unknown/non-window id fails the attach with `GuiError::Backend` **before** any
  callback runs and leaves the state untouched.
- **Reattach rebuild contract.** On `attach` from `Detached`, the backend
  restores native controls to match the retained spec graph *before* the
  `HostAttached` callback. Mechanism is backend-private (single rebind call or
  replay of `create_widget`/`add_child`/setters); conformance is asserted by the
  Mock fixtures plus device scenarios (B-143).
- **Render queue naming note.** After a viewport change, `Ui` must recompute the
  layout root once per batch; the app-visible notification stays the existing
  `UiEvent::WindowResized` (B-135 / 004 owns coalescing).
- **Ordering guarantees.** All entry points are serialized on the UI thread
  (§003 §6). A callback completes before the next entry point begins; no
  interleaving, no reentrancy (the `&mut Ui` borrow prevents it). Events
  delivered inside one `deliver_event` call are dispatched in that call; events
  produced by a handler are queued and delivered within the same drain, exactly
  as desktop `dispatch_events_with` documents today.
- **`AppFlow::Exit` on mobile.** There is no loop to end. `Exit` sets
  `exit_requested`; host glue polls `UiHost::is_exit_requested()` after each call
  and is expected to finish the Activity/scene. After the flag is set, further
  `deliver_event`/`pump` calls are absorbed (counted); lifecycle callbacks
  continue normally until `Terminating` (so state still saves cleanly).
- **`finish`.** `UiHost::terminate` (or `shutdown`, below) calls `App::finish()`
  exactly once after the `Terminating` callback. `finish` takes no `Ui`, so
  persistence must happen in the `Terminating` callback.

## 7. Detach invalidation and native handle lifetime

- `Backend` native handles are valid only between `host_attach` and `host_detach`
  (B-134 freezes the `Backend`-side hook names). On `detach`, the backend must
  drop them; any subsequent native operation before the next attach is a backend
  bug — host backends must not retain native objects beyond detach.
- `WidgetId`s, `MenuId`s, and the retained specs are unaffected by detach. A
  rebind may not renumber, drop, or duplicate them; `functional_all_widget_kinds_*`
  style enumeration stays valid across generations.
- While `Detached`, code running inside the `HostDetached` callback may still
  mutate the portable graph (create/update/remove). Those changes are spec-level
  only and must appear natively after the next attach's rebuild. No native call
  may be attempted in this window.
- `set_viewport` while `Detached` is rejected (`IllegalLifecycle`); the next
  `attach` carries fresh metrics.

## 8. Termination and restoration handoff

- **`Terminating` is delivered at most once** per `UiHost` (rows 3/9/14/19/24).
  It is the app's last callback with a usable `Ui`; it must be synchronous and
  bounded (the plan's deterministic-teardown requirement, MOB-C01).
- **`shutdown()`** may be called by host glue after `terminate` or on its own
  (idempotent, token-free): it finalizes the backend (drop native objects, close
  resource grants — B-137), calls `finish()` once if `build` ran and `finish` was
  not already called, and moves to `Terminated`. In `Created` it completes
  silently (§5 row 3). `Drop` calls `shutdown()` as a fallback; a `UiHost` dropped
  without `terminate` records `shutdown_without_terminate = true` in diagnostics
  so leak-oriented tests (B-140) can assert the preferred path.
- **Process death** is not an event: the process simply ends. Restoration in a
  new process means a new `UiHost` + new `Application` instance; the app reloads
  its own persisted state. The framework guarantees nothing across process
  death — no serialized widget graph, no handle carry-over.
- **Same-process recreation** (rotation, multi-window, scene reconnect) is
  `detach` (generation N) → `attach` (generation N+1) on the same `UiHost`;
  application state and `WidgetId`s survive, native controls are rebuilt.
- **Host-side saved-state** (Android `onSaveInstanceState`, iOS state
  restoration) stays host-private. A future RFC may add an app-facing restore
  payload; it is explicitly out of scope here (OQ-2).

## 9. Errors

Three additive `GuiError` variants from this contract — `IllegalLifecycle`,
`StaleAttachToken`, `HostTerminated` — plus `HostThreadViolation` from the
thread assertion in `003-desktop-runner-split.md` §6 (four total). They land
together with the implementation and make `GuiError` `#[non_exhaustive]` in the
same change; coordinate the shared error surface with B-543:

```rust
GuiError::IllegalLifecycle { state: HostState, event: LifecycleEvent }
GuiError::StaleAttachToken { generation: u64 }        // token generation, for logs
GuiError::HostTerminated
```

Error semantics: rejections are **refusals, never panics**; they carry enough
payload for host glue logs and B-140 assertions; they never mutate state (§5).

## 10. Mock transition fixtures (to be implemented by B-140; expected results frozen here)

| Fixture | Scenario | Expected result |
|---|---|---|
| F1 | `new → attach → resume` | states Created→Attached→Active; callbacks exactly `build`, `HostAttached`, `Resumed`; `build_count == 1` |
| F2 | Android rotation: `active → detach → attach(m2) → resume` | generation 2; `WidgetId`s unchanged; `build_count == 1`; app counter value preserved; one `HostAttached(gen2)` |
| F3 | Background: `active → suspend → resume` | `Suspended` then `Resumed` callbacks; events delivered during `Suspended` counted in `dropped_events` and dropped, not queued |
| F4 | Process death: drop `UiHost`, construct a fresh one | fresh app reloads persisted counter from `data_dir`; no callback from the old host reaches the new one |
| F5 | Late callback after reattach: `attach(gen2)`, then `deliver_event(gen1 token, …)` | `Err(StaleAttachToken { generation: 1 })`; `rejected_calls == 1`; graph unchanged |
| F6 | Illegal: `resume` in `Created`; second `attach` in `Attached` | `Err(IllegalLifecycle)` each; state unchanged; no callbacks |
| F7 | Duplicates: `resume` in `Active`; `suspend` in `Suspended`; `detach` in `Detached` | absorbed; `absorbed_duplicates` increments; no callback |
| F8 | Termination: `active → terminate → shutdown` | one `Terminating`, one `finish`; state `Terminated`; later calls rejected `HostTerminated`; drop is a no-op |
| F9 | Detach-window mutation: in the `HostDetached` callback, `remove` a widget and `create` a replacement | specs update while `Detached`; after reattach both changes are natively present; no native call attempted in the window |
| F10 | Memory pressure: `memory_warning` in Active (callback), in Detached (absorbed), in Created (rejected) | per table rows 6/12/17/22/2 |
| F11 | `AppFlow::Exit` from `update` | `is_exit_requested()` true; further events absorbed; `Terminating` still delivered; `finish` still runs once |

## 11. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | Should `deliver_event` while `Suspended` drop (chosen) or queue-until-resume? Chosen drop avoids stale UI; revisit with B-141/B-142 evidence. | B-141/B-142 |
| OQ-2 | App-facing restore payload for zero-flash Android rotation (`onSaveInstanceState` bridge): later RFC? | B-108 |
| OQ-3 | Does `UiHost::ui_mut()` stay public, or become test-only (`#[cfg(any(test, feature = "mobile-test-support"))]`)? | B-140 |
| OQ-4 | `HostState` observability for apps: does `Application` need `on_state_change` beyond the six events? (Current answer: no.) | B-143 |
| OQ-5 | Error spelling (`IllegalLifecycle` vs `IllegalLifecycleTransition`) — freeze before implementation with B-543 in flight. | B-543 |

## 12. Cross-dependencies

- **001** freezes this file's module paths (`lifecycle.rs`, `host.rs`) and the
  always-compiled substrate.
- **003** freezes `DesktopEventSource`, the mobile host hooks
  (`MobileHostBackend::host_attach`/`host_detach`/`drain_queued_events`, which
  refine the `UiHost` bound used throughout this document) and the main-thread
  assertion that this contract assumes.
- **004** defines `ViewportMetrics` (payload of `HostAttached` and `set_viewport`)
  and the coalescing rules for `WindowResized`.
- **005** maps MOB-C01/C02 to capability IDs; the lifecycle states above are the
  semantics behind `mob.c01.*`/`mob.c02.*`.
- **006** closes resource grants in `shutdown()` (§8).
- **B-105** is the disconfirming consumer: if a host needs platform objects in
  shared code or cannot rebuild deterministically, this design fails and the
  boundary is redesigned (plan section 3 Kill criteria).
- **B-140** implements F1-F11; **B-143** version-map each fixture to a scenario ID.
- **Desktop v1:** untouched; `app::App` is reused, not modified.
