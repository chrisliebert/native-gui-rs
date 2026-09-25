# MOB-002 — Mobile application and lifecycle RFC

> **Status:** RFC complete, design only. No mobile code exists; nothing in this
> document is shipped behavior. Substrate implementation is gated by B-105
> (§9) and the B-102 research-only capacity decision
> ([mobile-platform-five-year-plan.md](../platforms/mobile-platform-five-year-plan.md)
> section 7).
>
> **Backlog row:** `B-103` — MOB-002 mobile application and lifecycle RFC.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` sections 1-2 (vision,
> pillars P1-P3, the "Shared architecture target" sketch) and MOB-C01, MOB-C02,
> MOB-C03, MOB-C09; section 4 (critical path: lifecycle RFC before any mobile
> widget work); section 8 (Y1 Q1/Y1 Q2 gate wording); section 10
> (Recommendation 1).
>
> **Binds and cites the design tranche.** This RFC is the top-level boundary
> record for the mobile program; the normative mechanics live in its sibling
> designs, which it ratifies rather than repeats:
> [001](001-crate-and-host-layout.md) (crate and host-project layout),
> [002](002-lifecycle-state-machine.md) (state machine, `UiHost`,
> `Application`), [003](003-desktop-runner-split.md) (trait split, thread rules,
> desktop migration), [004](004-viewport-and-units.md) (viewport metrics),
> [005](005-capability-contract.md) (capability contract),
> [006](006-resource-handles.md) (resource handles),
> [007](007-ui-thread-proxy.md) (UI-thread proxy and async completion),
> [008](008-host-bridge-abi.md) (host bridge ABI),
> [009](009-mock-mobile-host.md) (Mock mobile host),
> [010](010-android-host-plan.md) / [011](011-ios-host-plan.md) (host plans),
> [012](012-conformance-manifest.md) (conformance manifest).
>
> **Related rows:** B-069/B-359 (`OperationId`, `DecisionToken`,
> `GuiError::UnsupportedCapability` — the shared advanced-control primitives
> this RFC consumes instead of duplicating), B-149 (`UiProxy`), B-134/B-138
> (sibling design rows), B-104 (semantic profile RFC), B-105 (mandatory
> disconfirming spike), B-106 (conformance substrate), B-107/B-112 (production
> backends — blocked until B-105 passes), B-543 (shared `GuiError`
> `#[non_exhaustive]` work).

---

## 1. Scope and required outcomes

The row requires one normative RFC that, in order: separates portable widget
operations from desktop blocking event sources; defines `Application`,
lifecycle events, host attach/detach, stable widget identity, graph
restoration, UI-thread rules, a sendable command proxy, and teardown/
reentrancy/error behavior; and preserves existing desktop `Ui` building calls
and `run_until_closed` behavior while allowing OS-owned mobile loops. The RFC
must coordinate with B-069 so capability and async primitives are shared rather
than duplicated, and must hold the line that **no mobile widget implementation
stabilizes before B-105 passes its disconfirming check**.

| Requirement | Where it is frozen | Status |
|---|---|---|
| Portable widget operations separated from event sources | §2 (D1-D3), [003](003-desktop-runner-split.md) §3 | Design |
| `Application`, lifecycle events, host attach/detach | §4, [002](002-lifecycle-state-machine.md) §2, §4, §5 | Design |
| Stable widget identity | §5, [002](002-lifecycle-state-machine.md) §7 | Design |
| Graph restoration after host recreation | §5, [002](002-lifecycle-state-machine.md) §6, [003](003-desktop-runner-split.md) §3.3 | Design |
| UI-thread rules | §6, [003](003-desktop-runner-split.md) §6 | Design |
| Sendable command proxy | §6, [007](007-ui-thread-proxy.md), existing `src/async_ui.rs` | Design |
| Teardown, reentrancy, error behavior | §7, [002](002-lifecycle-state-machine.md) §5, §8, §9, [003](003-desktop-runner-split.md) §5, §6 | Design |
| Source-compatible desktop runner migration | §8, [003](003-desktop-runner-split.md) §7 | Design |
| B-105 stabilization gate | §9 (D7) | Open gate |

---

## 2. The boundary (normative decisions)

The mobile strategy's local hypothesis is that native-gui-rs can preserve its
portable widget-building API if **event-loop ownership is separated from widget
operations** and mobile hosts deliver lifecycle and UI callbacks into a
Rust-owned application model. This RFC ratifies that hypothesis as the
following boundary.

```mermaid
graph LR
    APP[Application impl - portable Rust] --> UI[Ui / Backend - portable widget operations]
    DESK[Desktop driver: Ui::run_until_closed over DesktopEventSource] --> UI
    HOST[Mobile host glue: Activity / scene - host-private] --> UIHOST[UiHost: lifecycle + dispatch]
    UIHOST --> UI
    PROXY[UiProxy - the only Send + Sync channel] --> UIHOST
```

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | `Backend` is a **portable widget-operation trait only**. It keeps create/attach/set/menu/dialog/clipboard/theme/display/canvas/accessibility operations and gains no event-loop responsibility. | The plan's section 2 sketch: portable operations stay in `Backend`; loop ownership moves out. The trait stays the one shared surface every backend implements. |
| D2 | Desktop blocking event ownership moves to `pub trait DesktopEventSource: Backend` (implemented by Mock, GTK, Win32, Cocoa). `poll_event`/`wait_event` **move** there; the whole runner family is bounded on it. No compatibility shims, no deprecated forwards. | [003](003-desktop-runner-split.md) D1/D3/D4. Two spellings of "this backend owns a pump" would let a mobile backend satisfy a runner whose `wait_event` can never succeed — the runtime hole the split exists to close. |
| D3 | Mobile event ownership is `pub trait MobileHostBackend: Backend` (`host_attach`, `host_detach`, `drain_queued_events`) plus `UiHost`, which owns the single driver, the retained graph, and dispatch. Mobile backends never implement `DesktopEventSource`. | [003](003-desktop-runner-split.md) D2, [002](002-lifecycle-state-machine.md) §6. Symmetry: each world has exactly one loop owner, and `src/ui.rs` never names mobile types. |
| D4 | One application shape: `Application<B>: app::App<B>` adds only `lifecycle(&mut self, &mut Ui<B>, LifecycleEvent) -> GuiResult<AppFlow>`; `build`/`update`/`finish` are reused unchanged. Desktop and mobile deliberately share the app trait, not the runner. | [002](002-lifecycle-state-machine.md) §2, [003](003-desktop-runner-split.md) D9. Keeps shared app cores real: a mobile app is a desktop app plus lifecycle handling, and the B-105 counter app has no target branch. |
| D5 | The mobile substrate is **always compiled** and has zero platform dependencies; Android/iOS hosts are target- and feature-gated. Capability truth is expressed only in the capability map, never in `cfg`-conditional behavior inside a compiled backend. | [001](001-crate-and-host-layout.md) D1, [005](005-capability-contract.md) §4. Makes the contract testable in default-feature CI (Mock) and portable prelude publishable on any target. |
| D6 | Capability and async primitives are **shared with B-069, not duplicated**: `OperationId` and `DecisionToken` (existing `src/advanced.rs`), the `GuiError::UnsupportedCapability(String)` payload rule ([005](005-capability-contract.md) D5/D6), and `UiProxy`/`TaskId` (existing `src/async_ui.rs`). Mobile adds only what is new: `OperationScope::{HostBound, HostIndependent}` and lifecycle fencing ([007](007-ui-thread-proxy.md) §4). | The row's coordination requirement; the advanced-control RFC ([advanced-control-architecture-rfc.md](../spikes/advanced-control-architecture-rfc.md) §7-§8) already froze the token vocabulary and default-deny policy. A mobile-only token type would be a third ID space with no consumer. |
| D7 | **No mobile widget implementation stabilizes before B-105 passes.** Until the dual-host counter app proves the boundary, every tier in [005](005-capability-contract.md)/[012](012-conformance-manifest.md) stays `Unsupported`, and this RFC plus its siblings remain design artifacts. If B-105 fails, the boundary is redesigned before any backend row proceeds. | Plan section 3 Bet 1 kill criteria, section 8 Y1 Q2 gate; [005](005-capability-contract.md) D8/D9 (tiers describe shipped, scenario-verified support only). |
| D8 | Mobile work is additive at the runner layer only: desktop `create`/`attach`/setters/`UiEvent`/`dispatch_events`/`run_until_closed` call sites keep compiling with identical behavior. The one documented break is the `Backend` implementor split (§8). | Plan vision item 5 ("desktop-compatible"), section 8 Y1 Q1/Q4 gate wording; [003](003-desktop-runner-split.md) D10. |

---

## 3. Type and ownership map

All names below are frozen by the cited design; this table is the index, not a
second definition.

| Type / trait | Module | Normative home | Role |
|---|---|---|---|
| `Backend` | `src/ui.rs` | [003](003-desktop-runner-split.md) §3.1 | Portable widget operations (no event pump) |
| `DesktopEventSource` | `src/ui.rs` | [003](003-desktop-runner-split.md) §3.2 | Desktop blocking pump; bounds the runner family |
| `MobileHostBackend` | `src/mobile/host.rs` | [003](003-desktop-runner-split.md) §3.3 | Host attach/detach hooks; bounds `UiHost` |
| `UiHost<B: MobileHostBackend>` | `src/mobile/host.rs` | [002](002-lifecycle-state-machine.md) §2 | Owns the `Ui`, the single driver, lifecycle state |
| `Application<B>`, `LifecycleEvent`, `HostState`, `HostGeneration`, `AttachToken`, `AppFlow` reuse | `src/mobile/lifecycle.rs` | [002](002-lifecycle-state-machine.md) §2, §3 | Application contract and lifecycle vocabulary |
| `ViewportMetrics`, `Insets`, `SizeClasses`, `Orientation`, `KeyboardMetrics` | `src/mobile/viewport.rs` | [004](004-viewport-and-units.md) §4 | Logical units, safe area, keyboard, size classes |
| `PlatformCapabilities`, `CapabilityId`, `SupportTier`, `UnsupportedReason`, `DeviceProfile` | `src/mobile/capabilities.rs` | [005](005-capability-contract.md) §3 | Capability truth and refusal payloads |
| `ResourceHandle`, `ResourceId` | `src/mobile/resources.rs` | [006](006-resource-handles.md) | Opaque document resources (no URI/path in the prelude) |
| `OperationId`, `DecisionToken`, `AdvancedFamily` | `src/advanced.rs` (existing) | [advanced-control-architecture-rfc.md](../spikes/advanced-control-architecture-rfc.md) §7-§8 | Shared async correlation / default-deny policy |
| `UiProxy`, `TaskId`, `TaskCommand`, `TaskToken`, `TaskDrainReport` | `src/async_ui.rs` (existing) | B-149; mobile extensions in [007](007-ui-thread-proxy.md) §3-§5 | The only `Send + Sync` command channel |
| `MockMobileHost`, `HostGatedBackend` | `src/mobile/mock_host.rs` (per 009) | [009](009-mock-mobile-host.md) §2 | Default-feature CI host simulator |

---

## 4. The application contract

### 4.1 Shape

```rust
/// Host-driven mobile application. Implemented by shared app code; the
/// existing `App<B>` supplies build/update/finish, this trait adds lifecycle.
pub trait Application<B: Backend>: crate::app::App<B> {
    fn lifecycle(&mut self, _ui: &mut Ui<B>, _event: LifecycleEvent) -> GuiResult<AppFlow> {
        Ok(AppFlow::Continue)
    }
}
```

- `Application` is object-safe (`Box<dyn Application<B>>` inside `UiHost`) so the
  host bridge carries one opaque pointer type ([008](008-host-bridge-abi.md)).
- `build` runs exactly once per `UiHost`, inside the first `attach`, before the
  `HostAttached` callback; a build that does not return a root `Window` fails
  the attach before any callback ([002](002-lifecycle-state-machine.md) §6).
- `finish` runs exactly once after `Terminating`; it gets no `Ui`, so
  persistence happens inside the `Terminating` callback.

### 4.2 Lifecycle events and attach/detach

The event vocabulary is frozen in [002](002-lifecycle-state-machine.md) §2:

```rust
pub enum LifecycleEvent {
    HostAttached(ViewportMetrics),   // first attach: build() then lifecycle()
    Resumed,
    Suspended,
    MemoryWarning,
    HostDetached,
    Terminating,
}
```

Normative sequence rules (detail, including the 26-row transition table and
absorb/reject classes, stays in [002](002-lifecycle-state-machine.md) §5):

1. `attach(metrics) -> AttachToken`: `host_attach` makes the native surface
   valid, the retained graph is rebuilt natively, and only then are
   `HostAttached` and the token delivered. `HostGeneration` increments.
2. `detach(token)`: the `HostDetached` callback runs while the portable graph
   is still mutable, then `host_detach` drops every native object. After it
   returns, no native handle for that generation may be touched.
3. Reattach is `detach` (generation N) → `attach` (generation N+1) on the same
   `UiHost`: app state and `WidgetId`s survive, `build` does not re-run, native
   controls are rebuilt.
4. Duplicate and out-of-order callbacks are absorbed or rejected by the frozen
   table — never panics, never silent state change. Stale tokens are rejected
   `StaleAttachToken` **before** the state guard.
5. `shutdown()` is the token-free, idempotent final teardown; process death is
   not an event (new process = new `UiHost`, app-owned persistence only).

---

## 5. Stable widget identity and graph restoration

1. **Identity.** `WidgetId` values are portable, monotonically allocated,
   never reused, and valid for the whole `UiHost` lifetime — including across
   host generations. `MenuId`s and retained `WidgetSpec`s behave the same.
   Native handles are backend-private and valid **only** between `host_attach`
   and `host_detach`.
2. **Rebuild protocol.** After `host_attach`, the backend restores native
   controls to match the retained spec graph before `HostAttached` is
   delivered: `create_widget` per spec in creation order, `add_child` per
   retained edge, then a spec-faithful re-apply pass. The mechanism may be a
   private rebind fast path; the observable contract is "native controls match
   the retained specs". No new `Backend` method is required for this.
3. **Detached-window mutation.** Inside the `HostDetached` callback the app may
   still create/update/remove widgets; those are spec-level changes that must
   appear natively after the next attach. No native call may be attempted while
   detached.
4. **Determinism.** Enumeration-style tests (`functional_all_widget_kinds_*`)
   and the retained-graph invariants must hold identically across generations;
   rebinding may not renumber, drop, or duplicate ids.
5. **Process death.** The framework guarantees nothing across processes: no
   serialized widget graph, no handle carry-over. Restoration is the app
   reloading its own persisted state (via `Backend::data_dir()` or
   [006](006-resource-handles.md) handles) into a fresh `UiHost`.
6. **Host-side saved state** (Android `onSaveInstanceState`, iOS state
   restoration) stays host-private; an app-facing restore payload is a
   possible later RFC ([002](002-lifecycle-state-machine.md) OQ-2).

---

## 6. UI-thread rules and the sendable command proxy

1. **Single-thread UI.** Every `UiHost` entry point is UI-thread-only. `UiHost`
   is `!Send + !Sync` by construction (compile-time), and `attach` records the
   `ThreadId` so every later entry point checks the thread **first** and
   returns `GuiError::HostThreadViolation` on mismatch (runtime, defense in
   depth). Violations never panic — unwinding across JNI/Objective-C is
   forbidden ([008](008-host-bridge-abi.md)).
2. **One driver.** Exactly one event driver exists per `Ui`; desktop runners
   and the mobile `deliver_event`/`pump` pair are the two implementations, and
   `Ui` owns callback invocation (`pre_dispatch` → registered callbacks →
   driver handler) in both ([003](003-desktop-runner-split.md) §5).
3. **The proxy is the only cross-thread channel.** Background work posts
   `TaskCommand`s through `UiProxy` (`Send + Sync`); worker threads never hold
   or mutate `Ui`/`UiHost`. Completions are applied on the UI thread during a
   pump/drain, never directly.
4. **Shared primitives, no duplication.** Correlated work uses the existing
   `OperationId` (allocated by the `Ui` facade); mobile classifies operations
   as `HostBound` (must abort/complete before detach invalidation) or
   `HostIndependent` (survives, result still delivered through the proxy), and
   stale completions are harmlessly classified via `TaskDrainReport.stale`
   rather than applied ([007](007-ui-thread-proxy.md) §4, §6).
5. **Bounded queues and shutdown.** Proxy queues have explicit limits and
   backpressure errors; `shutdown()` drains/terminates the channel so no
   callback fires after `Terminated` ([007](007-ui-thread-proxy.md) §8-§9,
   [002](002-lifecycle-state-machine.md) §8).

---

## 7. Teardown, reentrancy, and error behavior

| Concern | Rule | Home |
|---|---|---|
| Teardown ladder | `terminate` → `Terminating` callback (at most once, bounded, synchronous) → `finish` once → `shutdown` (idempotent, closes resource grants, drops native objects). `Drop` is a fallback and records `shutdown_without_terminate`. | [002](002-lifecycle-state-machine.md) §8, [006](006-resource-handles.md) |
| No callbacks after detach | While detached, only `HostAttached`/`Terminating` callbacks are legal; everything else is rejected or absorbed per the transition table. `Terminated` accepts nothing. | [002](002-lifecycle-state-machine.md) §5 |
| Reentrancy | Entry points are serialized on the UI thread; the `&mut Ui` borrow prevents re-entering a runner/dispatch; events produced by a handler are queued and delivered in the same drain, exactly as desktop `dispatch_events_with` documents today. No app callback runs inside a rejection. | [003](003-desktop-runner-split.md) §5, [002](002-lifecycle-state-machine.md) §6 |
| Refusals | Transactional: a rejected call leaves state, graph, and diagnostics (excluding rejection counters) byte-identical, and is counted for tests. Errors carry payloads for host-glue logs. | [002](002-lifecycle-state-machine.md) §5, §9 |
| Unsupported capabilities | Refusal returns exactly `Err(GuiError::UnsupportedCapability(<id>))` with the [005](005-capability-contract.md) payload grammar; never `Ok`, never a no-op. | [005](005-capability-contract.md) D5/D6 |
| Error surface change | Four additive `GuiError` variants land together with the substrate — `IllegalLifecycle`, `StaleAttachToken`, `HostTerminated`, `HostThreadViolation` — and make `GuiError` `#[non_exhaustive]` in the same change; coordinate with B-543. | [002](002-lifecycle-state-machine.md) §9, [003](003-desktop-runner-split.md) §6 |
| FFI containment | No unwinding across the bridge; panics are caught at the boundary and converted to typed errors/host abort per [008](008-host-bridge-abi.md). | [008](008-host-bridge-abi.md) |

---

## 8. Desktop compatibility and the runner migration

**What stays source-compatible (plan vision item 5):** `Ui` building calls
(`create`, `attach`, setters), `UiEvent`, `dispatch_events`,
`run_until_closed`, `app::run`, and every example call site on concrete
backends. Behavior is unchanged: efficient blocking via `wait_event`, the same
`pre_dispatch` pipeline, the same reentrancy rules.

**The one documented break:** `poll_event`/`wait_event` move from `Backend` to
`DesktopEventSource` ([003](003-desktop-runner-split.md) D1). Migration impact,
frozen in [003](003-desktop-runner-split.md) §7:

| User class | Impact | Action |
|---|---|---|
| Desktop apps on concrete backends / `app::run` | none | none |
| Generic code over `B: Backend` calling runner methods | compile error naming the trait | add `+ DesktopEventSource` |
| In-repo backends | mechanical | move the two method bodies into `impl DesktopEventSource for X` |
| External `Backend` implementors | mechanical, breaking (pre-1.0) | same; announced in `CHANGELOG.md` |
| Mobile backends | none | implement `Backend + MobileHostBackend`; runners do not exist for them |
| Mock tests / `functional_flow.rs` / benches | none | `MockBackend` implements both |

Sequencing: the split lands **before** any mobile widget work, in one change
set with a `CHANGELOG.md` entry and the `docs/guides/backend-development.md` record
([003](003-desktop-runner-split.md) D8); positive and negative compile
fixtures pin both directions ([003](003-desktop-runner-split.md) §9).

---

## 9. Gates, conformance, and kill criteria

1. **B-105 is the mandatory disconfirming check** (D7): one shared counter app
   must run through an Android Activity and an iOS scene host, deliver native
   click events, survive detach/reattach, and restore stable `WidgetId`s with
   no target-specific branch in shared Rust. If either host needs platform
   objects in shared app code or cannot rebuild deterministically, stop
   B-107/B-112 and redesign this boundary (plan section 3 Bet 1 and section 7
   revision triggers).
2. **Acceptance is scenario-based.** The F1-F11 fixtures frozen in
   [002](002-lifecycle-state-machine.md) §10 and the S-001-S-014 proxy
   scenarios in [007](007-ui-thread-proxy.md) map to versioned IDs in
   [012](012-conformance-manifest.md); tier movement requires that evidence
   ([005](005-capability-contract.md) §9).
3. **Mock first.** [009](009-mock-mobile-host.md) must make every lifecycle,
   restoration, and late-callback edge executable in default-feature CI before
   either native host is trusted.
4. **Capacity reality.** Under the B-102 research-only decision, this RFC
   commits no dates and authorizes only time-boxed architecture and spike work
   (plan section 7). The Y1 Q1 gate's remaining external inputs — two adopter
   problem interviews (open as B-198) — are not satisfied by this document.

---

## 10. Rejected alternatives

| Alternative | Why rejected |
|---|---|
| Keep `poll_event`/`wait_event` on `Backend` with default impls | A mobile backend could satisfy `run_until_closed` whose `wait_event` can never succeed; two spellings of loop ownership re-open the ambiguity the split closes ([003](003-desktop-runner-split.md) D1/D4). |
| Per-platform app traits (`AndroidApp`, `IosApp`) | Duplicates the application model and contradicts the shared-app-core claim; `Application<B>` plus lifecycle is the smallest extension of the existing `App<B>` ([002](002-lifecycle-state-machine.md) §2). |
| A mobile-only task/operation token | B-069 already froze `OperationId`/`DecisionToken` in `src/advanced.rs`; a third ID space adds conversion churn with no consumer ([007](007-ui-thread-proxy.md) §4). |
| Serialize and restore the widget graph in the framework | Restoration determinism is an application-persistence concern; the framework guarantees identity and native rebuild within one process only ([002](002-lifecycle-state-machine.md) §8). |
| Queue events while `Suspended` instead of dropping | Chosen to drop (stale UI beats delayed UI); revisitable with host evidence ([002](002-lifecycle-state-machine.md) OQ-1). |
| Expose host objects (`Activity`, `UIView`, JNI refs, ObjC pointers) in the prelude | Plan section 6 item 6; raw handles create lifetime/thread hazards and platform-specific shared code. |

---

## 11. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | Landing order of the [003](003-desktop-runner-split.md) trait split vs B-543's `GuiError` shape work: one combined breaking change or strict sequence? Both touch the shared error/API surface. | B-543 / substrate row |
| OQ-2 | Does `UiHost::ui_mut()` stay public or become test-only (`#[cfg(test)]`/`mobile-test-support`)? | B-140 |
| OQ-3 | App-facing restore payload for zero-flash rotation (`onSaveInstanceState` bridging) — later RFC? | B-108 |
| OQ-4 | With mobile in research-only mode: is the substrate implementation row filed now (blocked on B-105) or when B-105 is scheduled? | W0 planning |

---

## 12. Cross-dependencies

- **001** freezes the module/feature map this RFC indexes; the substrate is
  always compiled, hosts are target-gated.
- **002** owns every lifecycle mechanics decision (states, table, fixtures);
  **003** owns the trait split, thread enforcement, and migration; **004-007**
  own the payload types the contract carries (metrics, capabilities,
  resources, proxy scopes). This RFC adds no second definition of any of them.
- **008** carries the `Application`/`UiHost` boundary across FFI without
  unwinding; **009** makes the contract executable on Mock; **010/011** are the
  host plans that must not require platform objects in shared code.
- **012** converts the fixtures referenced here into permanent scenario IDs.
- **B-069/B-359** primitives (`OperationId`, `DecisionToken`,
  `UnsupportedCapability`) are consumed as-is; **B-149** `UiProxy` is extended,
  not replaced.
- **B-104** builds the semantic profile on this boundary; **B-105** is the
  gate; **B-106** is the harness; **B-107/B-112** stay blocked.
- **Desktop v1:** untouched — `Ui` building calls, `UiEvent`, and
  `run_until_closed` behavior are preserved by D8 and §8.
