# MOB-DESIGN-009 - Mock Mobile Host and Lifecycle Simulator

| Field | Value |
|---|---|
| Item | B-140 (MOB-DESIGN-009) |
| Status | Design complete - 2026-09-25 |
| Lane | L8 mobile design B (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` MOB-C01-C12, section 8 (Y1 Q3 "Mock lifecycle" gate), Bet 4 (conformance as product work) |
| Depends on | B-133/002 (lifecycle state machine + F1-F11), B-132/001 (`src/mobile/mock_host.rs`, default-CI substrate), B-138/007 (proxy + S-001...S-014), B-135 (`ViewportMetrics`), B-136 (`PlatformCapabilities`), B-137 (`ResourceHandle`), B-134 (backend host hooks) |
| Related rows | B-106 (conformance substrate consumes the simulator), B-141/B-142 (host behavior parity), B-143 (manifest scenario IDs) |

This document is the pre-implementation test API proposal for the Mock mobile
host: how the substrate simulates an Android/iOS host **without any platform
SDK**, how it models native-widget generations and recreation, how fixtures
inject viewport, capability, touch, IME, and document behavior, and which
assertions make the B-133/B-138 edge cases executable in default-feature CI.
No code lands in this row.

---

## 1. Scope and non-goals

**In scope:**

1. The `MockMobileHost` type: state, construction, lifecycle injection, and
   the native-side bookkeeping that lets tests assert what a real host would
   have done.
2. The native-widget generation model: what is "native", when it is rebuilt,
   and the invariants a rebuild must satisfy (stable `WidgetId`s, state
   reapplication, no callbacks after teardown).
3. Injection APIs: viewport, resources, capabilities, lifecycle events, touch
   and keyboard/IME, document results, and a deterministic clock.
4. Restoration snapshots and the rotation/process-death recipes.
5. The diagnostics and assertion catalog, including late callbacks and
   unsupported capabilities.
6. The default-CI test plan mapping this simulator onto 002's F1-F11 and 007's
   S-001…S-014.

**Non-goals:**

- Not a backend: `MockMobileHost` never implements `Backend` itself; it wraps
  `UiHost<HostGatedBackend<MockBackend>>` (section 3).
- No Android/iOS SDK, emulator, or signing anywhere in this design.
- No wall-clock waits in tests: scheduling is virtual (section 7); the only
  real-time code in the system is worker-side `send_lossless` backoff, which
  the 007 harness drives with gates, and which this simulator deliberately
  does not virtualize (Q6).
- Not the conformance manifest: B-143 assigns scenario IDs and evidence
  formats; this document produces the mechanism those scenarios run on.

---

## 2. Anchors

| Anchor | Constraint taken from it |
|---|---|
| 001 D1/D10 | `MockMobileHost` lives in `src/mobile/mock_host.rs`, substrate always compiled, zero platform deps; it must run in the default CI lane. |
| 002 §5/§6/§8 + F1-F11 | `UiHost` is the only dispatch owner; the simulator drives `UiHost` entry points and never bypasses them; expected results for every lifecycle fixture are frozen there. |
| 002 §7 | Native handles are valid only between attach and detach; in the detach window, portable graph mutations are allowed and must appear natively after the rebuild, with no native call attempted. |
| 002 diagnostics | `HostDiagnostics` counters (`build_count`, `rejected_calls`, `absorbed_duplicates`, `dropped_events`, `shutdown_without_terminate`) already exist conceptually; the simulator reports and asserts on them. |
| 007 §6-§9 | Operation scopes, the detach fence (R6.2), channel shutdown (R6.3), and scenarios S-001…S-014; the simulator is the vehicle that runs them. |
| Plan MOB-C02 | "Stable IDs … backend rebind after host recreation, and state reapplication" - the rebuild invariants in section 5. |

---

## 3. Architecture

```mermaid
flowchart LR
    T[Test] -->|lifecycle, fixtures, clock, scripts| MH[MockMobileHost]
    MH -->|attach/resume/suspend/detach/terminate/deliver_event/pump| UH[UiHost B-133]
    MH -->|viewport, capability, resource injection| UH
    UH --> UI[Ui]
    UI --> GB[HostGatedBackend]
    GB --> MB[MockBackend]
    GB -->|per-call log + native registry| NR[NativeRegistry]
    MH -->|snapshots, assertions| NR
    MH -->|virtual time| CLK[MockClock]
    FX[MockFixtures: touch/IME/document] --> MH
```

Three layers, each with one job:

1. **`MockBackend`** (existing, unchanged): records portable state exactly as
   today - `created`, `shown`, `events`, focus, theme, and the injected
   dialog/display fixtures. It knows nothing about hosts.
2. **`HostGatedBackend<B>`** (new, in `mock_host.rs`): wraps `MockBackend` and
   adds the *native* dimension: a per-call log tagged with the host
   generation, a native registry that exists only while a binding is active,
   the rebind-on-attach behavior, and first-class recording of calls made
   while detached ("deferred"). It implements `Backend` delegation plus the
   B-134 host hooks (`host_attach`/`host_detach` names are B-134's; this
   design consumes them).
3. **`MockMobileHost`** (new): the test-facing host simulator. It owns the
   `UiHost`, drives lifecycle transitions (with bookkeeping), injects
   fixtures, owns the virtual clock, and exposes the assertion catalog
   (section 8). Tests never touch `UiHost` directly, mirroring the rule that
   real host glue speaks only to `UiHost`.

---

## 4. State model

```rust
// src/mobile/mock_host.rs (design proposal; implemented by the B-140 follow-up work)
pub struct MockMobileHost {
    host: UiHost<HostGatedBackend<MockBackend>>,
    config: MockHostConfig,
    clock: MockClock,
    fixtures: MockFixtures,
    scheduled: Vec<ScheduledStep>,          // due-time ordered; section 7
    diagnostics: MockHostDiagnostics,
}

pub struct MockHostConfig {
    /// Host profile the simulator emulates; adaptation scenarios run both.
    pub platform: MockPlatform,             // Android | Ios
    pub viewport: ViewportMetrics,          // B-135
    pub capabilities: PlatformCapabilities, // B-136
    /// Optional data dir fixture for persistence round-trips (B-019).
    pub data_dir: Option<std::path::PathBuf>,
    /// Virtual epoch; tests start at a fixed instant, never `Instant::now()`.
    pub epoch: Duration,                    // default: 1_000 ms
}

pub struct MockHostDiagnostics {
    // mirrored from B-133's UiHost diagnostics (asserted, not re-derived)
    pub build_count: u32,
    pub rejected_calls: u32,
    pub absorbed_duplicates: u32,
    pub dropped_events: u32,
    // simulator-side
    pub native_calls: u32,                  // applied while attached
    pub deferred_calls: u32,                // backend calls while detached
    pub rebuilds: u32,                      // rebind-on-attach runs
    pub native_calls_in_detached_window: u32, // MUST stay 0 (invariant I3)
    pub late_callbacks: u32,                // stale-token deliveries observed
    pub unsupported_hits: u32,              // capability assertions exercised
    pub fixture_rejections: u32,            // fixtures used without a mapping
}
```

Every field is plain data; the simulator has no `Send`/thread requirements
beyond owning the `UiHost`.

---

## 5. Native-widget generation model

### 5.1 What the gated backend records

```rust
pub struct NativeCall {
    pub seq: u64,                     // global monotonic order
    pub generation: HostGeneration,   // generation active when called
    pub widget: Option<WidgetId>,     // None for non-widget calls
    pub op: NativeOp,                 // Create | Attach | SetText | ... | Remove
    pub applied_natively: bool,       // false => deferred (detached window)
}

pub struct NativeRecord {             // one per live widget in the registry
    pub widget_id: WidgetId,
    pub kind: WidgetKind,
    pub parent: Option<WidgetId>,
    pub text: Option<String>,
    pub checked: Option<bool>,
    pub value: Option<i32>,
    pub enabled: bool,
    pub visible: bool,
}
```

`NativeRegistry`: `HashMap<WidgetId, NativeRecord>` plus `generation:
HostGeneration`. It is cleared on detach (natives are dropped) and rebuilt on
attach.

### 5.2 Rebind semantics

On `host_attach` (B-134 hook, fired by `UiHost::attach` per 002 row 20):

1. Rebuild the registry from the retained portable specs (the `MockBackend`
   `created` map), recreating one `NativeRecord` per live widget with current
   properties.
2. Apply every deferred intent recorded since detach, in call order, so the
   registry converges to the current model.
3. Stamp the registry with the new generation and increment
   `diagnostics.rebuilds`.
4. Only then does `UiHost` deliver the `HostAttached` callback (002 row 20
   ordering: rebuild first).

### 5.3 Invariants (asserted by `MockMobileHost::check_invariants`)

| # | Invariant | Check |
|---|---|---|
| I1 | While Attached/Active/Suspended, `registry.generation == host.generation()` | generation compare |
| I2 | After a rebuild, every live spec in `MockBackend.created` has exactly one `NativeRecord`, and no record exists for a removed widget | set equality both ways |
| I3 | No call is ever `applied_natively` between a detach and the next attach | scan `NativeCall` log between generation boundaries |
| I4 | The rebuild completes before the `HostAttached` callback runs | call-log ordering (rebuild entries precede the callback's recorded entry) |
| I5 | A rebuild preserves `WidgetId`s and portable properties exactly | `NativeSnapshot` equality modulo generation (section 6) |
| I6 | Detach leaves no live native record | registry empty while Detached |

---

## 6. Restoration snapshots

```rust
pub struct NativeSnapshot {
    pub generation: HostGeneration,
    pub records: Vec<NativeRecord>,       // sorted by WidgetId; purely portable data
}

impl MockMobileHost {
    /// Captures the native registry plus the host's generation.
    pub fn snapshot_native(&self) -> NativeSnapshot;

    /// Asserts the rebuilt registry equals the snapshot (same WidgetIds,
    /// same kind/parent/properties), ignoring the generation field.
    pub fn assert_restored_from(&self, snapshot: &NativeSnapshot);
}
```

Recipes:

- **Rotation / scene reconnect** (002 F2):
  `let s = host.snapshot_native(); let token2 = host.rotate(token, metrics2)?; host.assert_restored_from(&s);`
  `rotate` = `detach(token)` + `attach(metrics2)` on the same `UiHost`; asserts
  `build_count == 1`, generation + 1, and one `HostAttached` callback.
- **Detach-window mutation** (002 F9): inside a scripted `HostDetached`
  callback, create/remove widgets; after reattach,
  `assert_restored_from` on a snapshot taken *after* the callback plus I2
  cover "spec-level only, present after rebuild" and I3 covers "no native
  call attempted".
- **Process death** (002 F4): the simulator exposes
  `MockMobileHost::restart(self, factory: impl FnOnce() -> MockMobileHost)`:
  drops the host entirely and constructs a fresh one, asserting only that the
  old instance's tokens/diagnostics are unreachable (type-level) and that the
  app reloads persisted state through the `data_dir` fixture
  (`MockPersistDir`, which records read/write calls and can inject a foreign
  version).

---

## 7. Deterministic clock

```rust
pub struct MockClock { /* epoch + virtual elapsed */ }
impl MockClock {
    pub fn now(&self) -> Duration;                 // epoch + elapsed, virtual
    pub fn advance(&mut self, delta: Duration);    // fires due scheduled steps
}
```

Guarantees:

1. **Nothing happens because time passed.** Steps scheduled with
   `schedule_after(delay, step)` fire only inside an explicit
   `clock.advance(..)` (or `advance_to`), in `(due_time, insertion_order)`
   order, before any other work the advance call performs.
2. **No test needs `sleep`.** Ordering comes from gates (007 §9), explicit
   `advance`, and explicit `pump`.
3. **Event order is unaffected by the clock.** The script runner (section 8)
   processes steps synchronously; the clock only decides *when* scheduled
   steps become due.
4. **Scope limitation (documented, not hidden):** worker-side
   `send_lossless` deadlines use real time; the simulator does not virtualize
   them. Worker interleavings are controlled by the 007 harness gates and by
   the timeout parameter the test chooses (Q6).

---

## 8. Test API proposal

### 8.1 Construction

```rust
impl MockMobileHost {
    pub fn new(
        app: impl Application<HostGatedBackend<MockBackend>> + 'static,
        config: MockHostConfig,
    ) -> Self;
    pub fn config(&self) -> &MockHostConfig;
    pub fn diagnostics(&self) -> &MockHostDiagnostics;
    pub fn ui(&self) -> &Ui<HostGatedBackend<MockBackend>>;          // assertions
}
```

### 8.2 Lifecycle injection

| Method | Effect | Mirrors |
|---|---|---|
| `boot() -> GuiResult<AttachToken>` | Created -> Attached; runs `build` once; mints generation 1 | 002 row 1 |
| `resume(&mut self, token) -> GuiResult<()>` | Attached/Suspended -> Active | 002 rows 4/15 |
| `suspend(&mut self, token) -> GuiResult<()>` | -> Suspended | 002 rows 5/11 |
| `memory_warning(&mut self, token) -> GuiResult<()>` | callback-only | 002 rows 6/12/17/22 |
| `detach(&mut self, token) -> GuiResult<()>` | -> Detached; drops natives; fences host-bound operations (007 R6.2) | 002 row 8/13/18 |
| `terminate(&mut self, token) -> GuiResult<()>` | -> Terminated; closes the command channel (007 R6.3) | 002 row 9/14/19/24 |
| `shutdown(&mut self) -> GuiResult<()>` | idempotent final teardown | 002 §8 |
| `rotate(&mut self, token, metrics) -> GuiResult<AttachToken>` | detach + attach with new metrics in one step | 002 F2 |
| `background(&mut self)` / `foreground(&mut self, token)` | convenience pairs for suspend/resume | 002 F3 |
| `deliver(&mut self, token, event) -> GuiResult<()>` | event injection with the token guard | 002 F5 |
| `pump(&mut self, token) -> GuiResult<usize>` | drain tick (007 R6.4) | 002 §2 |
| `set_viewport(&mut self, token, metrics) -> GuiResult<()>` | relayout trigger with coalescing | B-135/002 |

Late-callback assertion: `deliver(stale_token, ..)` must return
`GuiError::StaleAttachToken` (002), increment `late_callbacks` +
`rejected_calls`, and change nothing else (I6/002 §5 transactional rule).
The simulator provides `assert_late_callback_rejected(...)` for scripts.

### 8.3 Touch and keyboard/IME fixtures

Fixture mapping is explicit; a fixture with no shared-vocabulary mapping is
**rejected and counted** (`fixture_rejections`), never silently dropped:

| Fixture | Emitted portable event(s) | Notes |
|---|---|---|
| `touch_tap(widget)` | `UiEvent::Clicked { .. }` (or the control's activation event: `Toggled` for checkbox/radio, `SelectionChanged` for lists when a row is tapped, `LinkActivated` for links) | one event per tap, exactly the backend mapping |
| `touch_tap_canvas(widget, x, y)` | `PointerDown` then `PointerUp` (same coordinates, logical units) | canvas keeps button/coords from the real vocabulary |
| `touch_press_move(widget, x, y, dx, dy)` | `PointerDown`, `PointerMove`, `PointerUp` | drag-style sequences |
| `type_text(widget, text)` | one `Char` per committed scalar run + `TextChanged` | mirrors direct keyboard input |
| `ime_compose(widget, preedits: &[&str])` | `CompositionChanged { Some(preedit) }` per update, then `Char` + `CompositionChanged { None }` | preedit de-duplication follows the landed `UiEvent` doc; `Char`/`None` order is platform-defined and tests must not depend on it |
| `ime_cancel(widget)` | `CompositionChanged { None }` only | cancel path |
| `key_down/up(widget, key, mods)` | `KeyDown`/`KeyUp` | shortcut precedence tests |
| `select_row(widget, index, text)` | `SelectionChanged { index, text }` | identity by index first |
| `set_value_via_ui(widget, value)` | `ValueChanged` | slider/spin fixture |
| `long_press(widget)` | *reserved* - no shared context-menu event exists yet; the fixture is rejected and counted until the vocabulary lands (B-136/B-143) | honest blocker, recorded |

### 8.4 Viewport, resources, and capabilities

```rust
// Viewport (004 landed; names adopted as-is)
pub fn set_viewport(&mut self, token: AttachToken, metrics: ViewportMetrics) -> GuiResult<()>;
pub fn set_safe_area(&mut self, token: AttachToken, insets: Insets) -> GuiResult<()>;
pub fn set_keyboard_inset(&mut self, token: AttachToken, height: KeyboardMetrics) -> GuiResult<()>;
pub fn set_orientation(&mut self, token: AttachToken, orientation: Orientation) -> GuiResult<()>;
// helpers return the number of relayouts triggered (assert coalescing)

// Capabilities (005 landed; names adopted as-is)
pub fn set_capability(&mut self, id: CapabilityId, tier: SupportTier);
pub fn clear_capability(&mut self, id: CapabilityId);
pub fn assert_unsupported_capability<R>(
    &mut self,
    id: CapabilityId,
    f: impl FnOnce(&mut UiHost<..>) -> GuiResult<R>,
);  // asserts Err(UnsupportedCapability(id)) AND that no portable state changed

// Resources (006 landed; Mock injector surface frozen there and adopted here)
pub fn add_memory_resource(&mut self, name: &str, bytes: Vec<u8>, mode: ResourceMode) -> ResourceHandle;
pub fn simulate_picker_select(&mut self, widget: WidgetId, handle: &ResourceHandle);
      // queues exactly one UiEvent::ResourceSelected { widget_id, resource: Some(handle) } (006 section 7)
pub fn simulate_picker_cancel(&mut self, widget: WidgetId);
      // queues ResourceSelected { resource: None }; mints nothing (006 R3)
pub fn resource_bytes(&self, id: ResourceId) -> Option<Vec<u8>>;   // assertion accessor (006)
pub fn live_resource_count(&self) -> usize;                        // == diagnostics.live (006)
```

Resource fixtures are in-memory only; 006's R1-R10 fixtures run through
this surface, and no filesystem path may leak into a portable type (006 D7).
Permission denial is an operation error (`ResourceError::PermissionDenied`),
not a picker outcome (006 R4).

### 8.5 Scripts

```rust
pub enum Step {
    Boot, Resume, Suspend, MemoryWarning, Detach, Terminate, Shutdown,
    Rotate { metrics: ViewportMetrics },
    SetViewport { metrics: ViewportMetrics },
    Deliver { token: AttachToken, event: UiEvent },
    DeliverStale { generation: HostGeneration, event: UiEvent },   // expects rejection
    Tap { widget: WidgetId },
    TypeText { widget: WidgetId, text: String },
    ImeCompose { widget: WidgetId, preedits: Vec<String> },
    Advance { delta: Duration },
    SpawnWorker { script: WorkerScript },     // 007 harness integration
    Assert { assertion: MockAssertion },
}

impl MockMobileHost {
    pub fn run_script(&mut self, steps: &[Step]) -> ScriptReport;
}

pub struct ScriptReport {
    pub steps_run: usize,
    pub diagnostics: MockHostDiagnostics,     // snapshot at the end
}

pub struct StepFailure {
    pub index: usize,
    pub step: String,
    pub expected: String,
    pub observed: String,
    pub diagnostics: MockHostDiagnostics,
}
```

`run_script` is the B-143 handoff surface: each frozen fixture/scenario
becomes one script, and the manifest names the script plus its expected
diagnostics. Failure carries the whole diagnostics snapshot so evidence is
attached to the failing step, not reconstructed later.

---

## 9. Assertion catalog and scenario mapping

### 9.1 Fixture coverage (002 F1-F11)

| Fixture | Simulator driver |
|---|---|
| F1 boot sequence | `boot()`; assert callback order + `build_count == 1` |
| F2 rotation | `snapshot_native` + `rotate` + `assert_restored_from` |
| F3 background | `background` / `foreground`; assert drop counters |
| F4 process death | `restart` + `MockPersistDir` |
| F5 late callback | `deliver` with gen-1 token after rotate; assert `StaleAttachToken` |
| F6 illegal calls | `resume` before boot; double `boot`; assert `IllegalLifecycle` |
| F7 duplicates | repeat resume/suspend/detach; assert absorb counters |
| F8 termination | `terminate` + `shutdown`; assert single `finish`, idempotence |
| F9 detach-window mutation | scripted detach callback mutation + rebuild checks (I2/I3/I5) |
| F10 memory pressure | `memory_warning` in each state |
| F11 app exit | app returning `AppFlow::Exit`; assert `is_exit_requested` behavior |

### 9.2 Proxy scenarios (007 S-001…S-014)

The 007 harness gets its proxy from the simulator's `UiHost` (same `Ui`), so
every S-scenario runs unchanged; `MockMobileHost` additionally asserts I3
around S-002/S-003/S-004 (completion after detach must not produce a native
call) and reports `late_callbacks` for S-003.

### 9.3 Simulator-only scenarios (new; manifest candidates)

| ID | Scenario | Expected result |
|---|---|---|
| M-01 | Viewport change while Active | one coalesced relayout; `WindowResized` semantics per B-135; no widget churn beyond layout |
| M-02 | Keyboard inset appear/disappear | relayout twice; values restored; no oscillation |
| M-03 | Unsupported capability | `assert_unsupported_capability` passes: typed error, zero portable-state mutation, `unsupported_hits` + 1 |
| M-04 | Document open denied/cancelled/unavailable/oversized | typed outcome recorded on the operation; no `ResourceHandle` minted on non-granted outcomes |
| M-05 | IME commit | preedit sequence, `Char`, end marker; `TextChanged` consistent; exactly one commit |
| M-06 | IME cancel | end marker only; no `Char`; text unchanged |
| M-07 | Touch drag on canvas | `PointerDown`/`Move`/`Up` order and coordinates preserved |
| M-08 | Unmapped fixture (long-press) | rejected and counted; test cannot silently pass |
| M-09 | Deferred mutations while Detached | I2/I3/I5 hold; all mutations visible after reattach |
| M-10 | Clock ordering | scheduled steps fire in `(due, insertion)` order; nothing fires early |
| M-11 | Kill/restart persistence | fresh host reloads persisted state; old graph unreachable |
| M-12 | Platform profile switch | the same script runs under `MockPlatform::Android` and `Ios`; any adaptation difference is explicit in diagnostics, not incidental |

---

## 10. Determinism guarantees (contract summary)

1. **Stable IDs across recreation:** `WidgetId`s survive attach/detach/rotate
   (I5); new widgets mint new ids normally; ids are never reused (B-133).
2. **Event ordering matches the host contract:** scripts use the same entry
   points and ordering as 002 §6 and 007 §8.1; the simulator adds no
   reordering, and rejection paths are transactional (no partial state).
3. **No timing leaks:** virtual clock only (section 7), gates for worker
   interleavings, no `sleep`.
4. **Failures are loud:** unmapped fixtures, unexpected native calls in the
   detach window, and invariant violations fail the step with a diagnostics
   snapshot; nothing is a silent no-op (plan portability rule).
5. **No SDK dependency:** everything in this document compiles and runs in
   the default-feature lane (001 D1).

---

## 11. Implementation notes (scheduled work, not part of this row)

| Piece | Where | Notes |
|---|---|---|
| `HostGatedBackend<B>`, `NativeCall`, `NativeRecord`, `NativeRegistry` | `src/mobile/mock_host.rs` | Pure data + `Backend` delegation; implements the B-134 host hooks. |
| `MockMobileHost`, `MockHostConfig`, `MockHostDiagnostics`, scripts | `src/mobile/mock_host.rs` | Public test API under `native_gui_rs::mobile` (001 D11: not in prelude). |
| `MockClock`, scheduling | `src/mobile/mock_host.rs` | No dependency on `std::time::Instant` for virtual time. |
| Fixture enums + resource injectors | `src/mobile/mock_host.rs` | 004/005/006 vocabulary adopted (all landed); keep the R1-R10 and V10 mapping current. |
| Unit tests | `src/mobile/mock_host.rs` `#[cfg(test)]` | Invariants, clock ordering, snapshot equality. |
| Integration tests | `tests/mobile_mock_host.rs` | F1-F11, M-01…M-12; S-001…S-014 run through the 007 harness on this host. |
| Docs | `docs/mobile-conformance.md` (B-143), book mobile chapter later | Scenario IDs and evidence format reference these tests. |

---

## 12. Open questions and cross-dependencies

| # | Question / dependency | Owner |
|---|---|---|
| Q1 | Resolved: 004 landed; `LogicalSize`/`Insets`/`KeyboardMetrics`/`SizeClasses` adopted as-is. | - |
| Q2 | Resolved: 005 landed; `CapabilityId`/`SupportTier`/`UnsupportedReason` adopted; M-03 asserts the exact refusal payload. | - |
| Q3 | Resolved: 006 landed; mint via `UiHost::create_resource` + the 008 section 3.6 RPC; the 006 Mock injector surface is adopted. | - |
| Q4 | Backend host hook names (`host_attach`/`host_detach`/rebind) implemented by `HostGatedBackend` | B-134 (003) |
| Q5 | Long-press/context-menu fixture unblocking: which shared event carries it | B-136/B-143 |
| Q6 | Whether worker-side `send_lossless` deadlines should become virtualizable (a `TimeSource` seam) or stay real-time with gate-driven tests | B-138 follow-up/B-140 |
| Q7 | Whether `MockPersistDir` belongs here or in `data_dir` test support; foreign-version injection behavior | B-137/B-140 |
| Q8 | Whether `MockMobileHost` should expose `ui_mut()` for mutation-style tests, or assertions stay read-only (`ui()`) | B-133 OQ-3 |

Cross-dependencies: B-106 turns F/M/S scenario IDs into CI lanes; B-141/B-142
must reproduce the authoritative host behavior this simulator approximates
(any divergence between simulated and real ordering is a host-plan bug, not a
simulator tweak); B-143 owns the manifest mapping and evidence format.

Answers recorded for sibling documents: the
`drain_queued_events(&mut self, out: &mut Vec<UiEvent>) -> GuiResult<usize>`
out-param shape is adopted (003 OQ-3); `WindowResized` stays byte-identical to
its desktop variant and tests assert through diagnostics (004 OQ-3); the
capability registry extends additively with snapshot-diff review (005 OQ-1);
one capability snapshot per Mock platform profile, starting with
`android-phone` and `ios-phone`, tablet variants added when size-class
scenarios land (005 OQ-5).
