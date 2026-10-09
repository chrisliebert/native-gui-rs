# CAP-006 contract: power and session lifecycle

- **Backlog row:** B-159 (CAP-006), lane L3 (cap-contracts-a) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-25 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the row's doc-first requirement. No API named here exists in `src/` yet unless section 2
  says it does.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`power`; summary row at line 92 and
  detail row at line 168), `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`,
  `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-mock/src/lib.rs`, `docs/backlog.md`
  (B-159, B-158, B-149, B-160, B-163).

## 1. Problem statement

The wxWidgets `power` sample covers a family of platform lifecycle behaviour that the current
portable model cannot express:

- **suspend / resume** - the app requests the OS to suspend (sleep) the session and later
  resumes it, and observes the transition;
- **lock / unlock** - the app requests the OS to lock the workstation (and observes the
  unlock), a distinct transition from suspend;
- **battery / power-source state** - the app queries the current power source (battery vs AC vs
  UPS) and the battery level/percent;
- **change events** - the app is notified when any of the above transitions, so it can pause
  work, persist state, or re-acquire resources.

The row's acceptance criteria are explicit: **unsupported states return capability errors**, and
the work must begin with a **doc-first API design** and a **Mock fixture** before any
OS-specific implementation. The source audit (B-159's own note) already confirmed there is no
existing power/session vocabulary in `src/` or `apps/native-gui-examples/examples/`; current lifecycle support is limited
to theme/display changes and async wakeups.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Window widget + lifecycle | `WidgetKind::Window`, `Ui::{create, show, hide, remove, set_enabled}`, `Backend::{show, hide, remove, set_enabled}` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` |
| Close semantics | `Ui::set_close_guard`, `UiEvent::CloseRequested`, `UiEvent::WindowClosed` | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` |
| Theme change events | `UiEvent::ThemeChanged { mode }`, `ThemeCapabilities.change_events`, `Ui::system_theme_mode` | `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/theme.rs` |
| Display change events | `UiEvent::DisplayChanged { display }`, `DisplayCapabilities.dpi_change_events`, `Ui::displays()` | `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/displays.rs` |
| Async readiness substrate | `UiProxy`, `TaskEvent`, `Ui::{task_proxy, drain_task_commands}`, `Backend::wake_handle` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Capability reporting precedent | `DisplayCapabilities`/`DisplayInfo` (B-158), `ArtCapabilities`, `GuiError::UnsupportedCapability(String)` with identifiers like `"display_metrics"`, `"image_fit_none"`, `"toolbar_vertical"` | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/error.rs` |
| Error contract | `GuiError::{WidgetNotFound, InvalidParentChild, UnsupportedWidget, UnsupportedCapability, Backend}`, `GuiResult<T>` | `crates/native-gui-core/src/error.rs` |

**Gaps this contract closes (none of these exist):** any power-source or battery-state query;
any suspend/resume request or transition event; any lock/unlock request or transition event; any
runtime `PowerCapabilities` report. The only lifecycle-adjacent events today are
`ThemeChanged` and `DisplayChanged` (both informational, both capability-gated) and the internal
`TasksPending` wake marker - none of which model OS power or session state.

## 3. Contract vocabulary (proposed - validated at implementation)

Shared vocabulary in a new portable module (proposal: `src/power.rs`, mirroring
`crates/native-gui-core/src/displays.rs`; the exact module name is an implementation-phase decision):

```rust
pub struct PowerCapabilities {          // honest per-backend report; defaults all-false
    /// The backend can report the current power source and battery state.
    pub power_state: bool,
    /// The backend can request a suspend/resume transition.
    pub suspend_resume: bool,
    /// The backend can request a lock/unlock transition.
    pub lock_unlock: bool,
    /// The backend reports power/session transitions through `UiEvent`.
    pub change_events: bool,
}

pub enum PowerSource { Unknown, Battery, Ac, Ups }

pub enum BatteryLevel { Unknown, Critical, Low, Normal, Charging, Full }

pub enum SessionKind { Unknown, Active, Suspended, Locked }

pub struct PowerState {
    pub source: PowerSource,
    pub battery_level: BatteryLevel,
    /// 0..=100 when the backend can report it; `None` otherwise (e.g. AC-only).
    pub battery_percent: Option<u8>,
}

pub struct SessionState {
    pub kind: SessionKind,
}
```

**Backend/Ui additions (design level):** `Backend::power_capabilities() -> PowerCapabilities`
(default `none()`, like `DisplayCapabilities`), plus `Backend::power_state()`,
`Backend::session_state()`, `Backend::suspend()`, `Backend::resume()`, `Backend::lock()`,
`Backend::unlock()` and their `Ui::power_state` / `Ui::session_state` / `Ui::suspend` /
`Ui::resume` / `Ui::lock` / `Ui::unlock` wrappers. Every request method validates the capability
flag before touching the backend and returns the typed identifier from section 3 when the flag is
false.

**Events:**

```rust
/// The power source or battery level changed (CAP-006).
///
/// Reported by backends whose `Backend::power_capabilities().change_events` is true.
/// Informational: the app decides whether to pause work or persist state.
UiEvent::PowerChanged { state: PowerState }

/// The session state changed (suspend/resume/lock/unlock) (CAP-006).
///
/// Reported by backends whose `Backend::power_capabilities().change_events` is true.
/// Exactly one event per transition; the backend de-duplicates so the event only
/// arrives on an actual state change.
UiEvent::SessionChanged { state: SessionState }
```

**Typed unsupported-capability identifiers** (the `UnsupportedCapability(String)` style used by
`image_fit_none` / `toolbar_vertical`):

| Identifier | Refused operation |
|---|---|
| `power_state` | `Ui::power_state()` without `power_state` |
| `power_session` | `Ui::session_state()` without `change_events` (session state is only observable where transitions are) |
| `power_suspend` | `Ui::suspend()` without `suspend_resume` |
| `power_resume` | `Ui::resume()` without `suspend_resume` |
| `power_lock` | `Ui::lock()` without `lock_unlock` |
| `power_unlock` | `Ui::unlock()` without `lock_unlock` |

## 4. Capability specifications

### 4.1 Power-source and battery state

- **Query:** `Ui::power_state()` returns a `PowerState` snapshot. It is a **pull** query - the
  app can call it at any time to read the current source/level, independent of whether change
  events are enabled.
- **Honesty:** a backend that cannot read the power source reports `PowerSource::Unknown` and
  `BatteryLevel::Unknown` with `battery_percent: None` **only** when it also reports
  `power_state: false` (in which case the query is refused with `power_state`). A backend that
  reports `power_state: true` must return a real source; it may still return
  `BatteryLevel::Unknown` / `battery_percent: None` on an AC-only machine where no battery is
  present. **No silent approximation** - a backend never invents a battery level.
- **Levels:** `BatteryLevel` is a coarse band (`Critical` < `Low` < `Normal` < `Charging` <
  `Full`) so apps do not depend on exact thresholds; `battery_percent` carries the precise value
  when available. The band boundaries are backend-defined and documented per backend.

### 4.2 Suspend / resume

- **Request:** `Ui::suspend()` asks the OS to suspend (sleep) the session; `Ui::resume()` asks
  it to resume. Both are **fire-and-observe** - they return `Ok(())` once the request is
  accepted by the OS, and the actual transition is reported asynchronously through
  `UiEvent::SessionChanged { kind: Suspended }` / `{ kind: Active }`.
- **Ownership:** the OS owns the transition. A `suspend()` request that the OS declines (e.g. a
  running exclusive app blocks sleep) is reported as a `SessionChanged` that does **not** reach
  `Suspended`; the app must not assume the request succeeded just because it returned `Ok`.
- **Idempotence:** calling `suspend()` while already suspended, or `resume()` while already
  active, is a no-op that returns `Ok(())` and emits no event.

### 4.3 Lock / unlock

- **Request:** `Ui::lock()` asks the OS to lock the workstation; `Ui::unlock()` is the inverse.
  Lock is distinct from suspend: a locked session is still running (the screen is secured),
  whereas a suspended session is asleep.
- **Unlock is OS-gated:** on most platforms the OS does not allow an app to programmatically
  unlock a locked session (that would defeat the lock). `Ui::unlock()` is therefore a
  **capability-gated** request: backends that cannot honor it report `power_unlock` at call
  time rather than pretending. The `SessionChanged { kind: Active }` event after a lock is
  emitted by the OS when the user unlocks, not by the app.
- **Idempotence:** calling `lock()` while already locked is a no-op returning `Ok(())` with no
  event.

### 4.4 Change events

- **De-duplication:** the backend de-duplicates so `PowerChanged` / `SessionChanged` arrive only
  on an actual transition (the same discipline as `ThemeChanged` and `DisplayChanged`).
- **Ordering:** events are delivered through the existing event loop; they never open a modal or
  nested pump (the B-520 Mock model of what must NOT happen). An app that reacts to a
  `SessionChanged { Suspended }` by persisting state does so from its event handler, on the UI
  thread, with the existing `Ui` guarantees.
- **Informational:** like `ThemeChanged` and `DisplayChanged`, these events are informational -
  the library does not pause the event loop or auto-persist; the app decides the reaction.

## 5. Per-backend support matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal identifier), `-` = structurally unavailable in v0 (always gated).

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| power_state (source + battery) | T | T | G | T |
| suspend_resume | T | T | G | T |
| lock_unlock | T | T | G | T |
| change_events | T | T | G | T |

Intended mechanisms (each **verified during implementation before the capability flag may be
set** - the flag must not be raised on hope):

- **Win32:** power state via `GetSystemPowerStatus` (source + battery percent); suspend/resume
  via `SetSuspendState` (with the `SuspendProcessTree` caveat documented); lock via
  `LockWorkStation` (unlock is OS-gated, so `power_unlock` is the honest refusal); change events
  via `RegisterPowerSettingNotification` / `WM_POWERBROADCAST` and the session-broadcast
  callback (`WTSRegisterSessionNotification`).
- **GTK4:** GTK4 exposes **no** power or session API. The honest target is all-false
  capabilities (`none()`) with typed refusals for every operation. A future implementation could
  shell out to a platform service, but that is **out of v0 scope** and must not be faked.
- **Cocoa:** power state via `IOPSCopyPowerSourcesInfo` / `IOPSGetBatteryWarningLevel`;
  suspend/resume via `IOPMAssertion` / `IOPMAssertionCreateWithName` (or the
  `NSProcessInfo` power-state notifications); lock via the screensaver/lock API where available
  (unlock OS-gated); change events via `NSWorkspace` / `NSProcessInfo` power-state
  notifications. Runtime evidence is Mac-gated like the rest of the Cocoa row set.
- **Mock:** the fixture supports the full surface so downstream app code and tests can exercise
  every path deterministically, including forced-refusal modes for every capability flag and
  injected `PowerChanged` / `SessionChanged` transitions.

Evidence rules: a `T` becomes "supported" only with the lane evidence required by the test
matrix - Mock tests for every path, Win32 runtime evidence on the Windows host, GTK runtime
evidence under Xvfb in WSL (expected to stay gated), Cocoa cross-compile evidence here plus
runtime evidence on the Mac lanes. Until then, the backend reports the capability as false and
the setter returns the typed identifier.

## 6. Honesty rules and error contract

1. **No silent approximation.** Every operation either applies exactly, or is refused with the
   identifier from section 3 at call time. `PowerCapabilities` is the single source of truth a
   caller can query before requesting a transition. A backend never invents a battery level or
   pretends a suspend/lock succeeded.
2. **Mock-first.** The Mock backend implements the full semantic reference first, including a
   fixture for every capability flag and for each transition; native backends may then diverge
   only by honest gating.
3. **Capability guards everywhere.** All request methods validate the relevant capability flag
   before touching the backend and honour the existing `GuiError` shapes.
4. **Deterministic teardown.** Removing the last window tears down any registered power/session
   notifications; no pending `PowerChanged` / `SessionChanged` events are delivered after
   teardown.
5. **Docs parity.** `docs/reference/widget-reference.md` gains a power/session section and the support
   matrix once implemented; the book chapter on platform services is updated through the
   book-update skill when the implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock (foundation, no OS code):** new portable module
  (`src/power.rs` proposal) with `PowerCapabilities`/`PowerState`/`SessionState`/enums;
  `Backend::power_capabilities()` default `none()`; `Ui::power_state` / `Ui::session_state` /
  `Ui::suspend` / `Ui::resume` / `Ui::lock` / `Ui::unlock` + validation; `UiEvent::PowerChanged`
  / `UiEvent::SessionChanged`; Mock fixture (capability override, state injection, transition
  injection) + unit/functional tests for every identifier and every transition. Exit:
  `cargo test` green, Mock matrix complete.
- **Phase 2 - Win32:** `GetSystemPowerStatus`, `SetSuspendState`, `LockWorkStation`,
  `RegisterPowerSettingNotification` / session-broadcast bridge, runtime evidence on this host.
  Exit: Windows lane tests + example smoke.
- **Phase 3 - GTK4:** confirm the all-gated target (no GTK4 power/session API); document the
  refusal behaviour; WSL/Xvfb evidence that the gates fire.
- **Phase 4 - Cocoa:** IOPS power-source query, IOPMAssertion suspend/resume, lock API,
  `NSProcessInfo` power-state notifications; compile-verified on the cross lane, runtime evidence
  queued for the Mac lanes.
- **Phase 5 - examples + docs:** a power/session example pair (native + headless) under the
  app-example conventions, `docs/reference/widget-reference.md`, README if the capability surface is
  user-facing, capture needs recorded for the capture lane.
- Each phase may be delivered by the implementation row(s) as they are scheduled; the Mock phase
  is the merge gate for everything after it.

## 8. Acceptance criteria (traceable to B-159)

1. **Unsupported states return capability errors:** `PowerCapabilities` is queryable per
   backend; every unsupported request returns its typed identifier (table in section 3); Mock
   tests prove one refusal per identifier.
2. **Mock fixture first:** the Mock backend implements the full semantic reference (every
   capability flag, every transition, forced-refusal modes) before any OS code; the section 5
   matrix is updated to evidence statuses as lanes land.
3. **Change events are de-duplicated and non-blocking:** `PowerChanged` / `SessionChanged`
   arrive only on an actual transition; they never open a modal loop (Mock asserts
   `modal_loop_depth() == 0`); the documented reaction flow uses the existing event loop.

## 9. Boundaries (explicitly out of scope)

- Programmatic **unlock** of a locked session (OS-gated; `power_unlock` is the honest refusal on
  backends that cannot honor it).
- Per-adapter / multi-battery detail, thermal state, and power-profile (performance/battery-saver)
  selection - v0 reports a single source + level band.
- Scheduling or auto-suspend policies (the app decides when to call `suspend()`; the library does
  not add a timer). Timers belong to **B-163 (CAP-010)**.
- Tray/taskbar integration for power notifications (B-160) and any notification surface.
- A public `Ui::widget_rect` or other geometry query (unrelated to this contract).

## 10. Open questions and risks

1. **GTK4 is structurally gated** - GTK4 has no power/session API. The contract is deliberately
   shaped so GTK4 reports `none()` and refuses with typed identifiers; a future shell-out to a
   platform service is a follow-up, not a v0 promise.
2. **Suspend request semantics vary** - `SetSuspendState` (Win32) and `IOPMAssertion` (Cocoa)
   have different success/failure contracts; the "fire-and-observe" model in section 4.2 is the
   portable abstraction, and each backend must map its native result onto it honestly (a declined
   suspend is a `SessionChanged` that does not reach `Suspended`, not an `Ok` that implies
   success).
3. **Unlock is OS-gated** on most platforms; the contract keeps `Ui::unlock()` in the API for
   symmetry and for the Mock reference, but backends that cannot honor it must report
   `power_unlock` rather than pretend.
4. **Battery band boundaries** are backend-defined; the contract fixes the enum shape but not the
   thresholds, so adopter code must not depend on exact `Critical`/`Low` cutoffs across
   platforms.
