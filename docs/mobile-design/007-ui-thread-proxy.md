# MOB-DESIGN-007 - UI-Thread Proxy and Async Completion Contract

| Field | Value |
|---|---|
| Item | B-138 (MOB-DESIGN-007) |
| Status | Design complete - 2026-09-25 |
| Lane | L8 mobile design B (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` section 2 (pillars P1/P3, "Shared architecture target"), MOB-C09 in the capability manifest, Bet 1, section 5 (stable widget IDs vs host recreation), section 8 (Y1 Q3 gate) |
| Depends on | B-149 (landed desktop `UiProxy`), B-069/B-359 (landed `OperationId` substrate), B-133/B-134 (L7 contracts, read-only), B-135 (`ViewportMetrics`), B-136 (`PlatformCapabilities`), B-137 (`ResourceHandle`) |
| Related rows | B-139 (bridge ABI), B-140 (Mock mobile host), B-141/B-142 (host plans), B-143 (conformance manifest) |

This document freezes the mobile threading contract: the shape of the sendable
command channel, what may cross it, how operations are identified, cancelled,
completed, fenced across host generations, and torn down. It is an interface
design - no code is added by this row. Implementation is tracked by B-108
(Android host), B-113 (UIKit host), and B-106 (conformance substrate).

---

## 1. Scope and non-goals

**In scope (this contract defines):**

1. The cloneable, `Send + Sync` proxy type workers hold (`UiProxy`), its
   command payloads, and the sendable-payload restrictions.
2. Operation identity: one ID type for background operations, cancelled and
   completed through the already-landed B-069 primitives.
3. Cancellation semantics, completion/error event delivery, and the
   host-generation fence that makes stale completions harmless.
4. Reentrancy rules, queue limits/backpressure, and shutdown behavior across
   the B-133 lifecycle transitions.
5. The background-thread test harness and the required deterministic
   scenarios that Mock CI runs in default-feature builds.

**Non-goals (explicitly out of scope):**

- No new mobile-only token/ID type. Per the B-138 row note, this contract
  reuses the B-069 `OperationId`; the desktop `TaskId` is unified onto it
  (section 4.3).
- No worker-thread access to `Ui`, `Backend`, native handles, or `WidgetSpec`
  mutation. Workers post data; the UI thread applies (acceptance criterion).
- No thread pool, no worker spawning, no join-on-shutdown: the library never
  owns worker threads (they are application/`common/` code); it only makes
  their cooperation observable through tokens.
- No per-property native chatter: the channel is coarse-grained (whole rows,
  whole strings), matching the B-139 ABI rule.
- No promise that arbitrary future commands are safe: section 3.2 defines the
  admission test a new payload must pass before it is added to `TaskCommand`.

---

## 2. Contract sources and anchors

| Anchor | What this document takes from it |
|---|---|
| Five-year plan, pillar P1 | Hosts own the run loop; the proxy must never require a desktop blocking `wait_event` to make progress - it targets `Application`-style drains instead. |
| Five-year plan, pillar P3 | Rust owns state and command handling; Kotlin/Swift glue only translates native callbacks into this channel's inputs. |
| Five-year plan, architecture properties | "UI mutation is main-thread-only. A sendable `UiProxy` or command channel posts results from background work without making native controls `Send` or `Sync`." |
| MOB-C09 (Y1-Y3) | Main-thread contract, sendable command proxy, cancellation, background completion, deterministic event ordering. |
| Section 8, Y1 Q3 gate | "teardown has no late callbacks"; stale completions must be classified, counted, and dropped without panics. |
| `src/async_ui.rs` (B-149) | The landed desktop substrate this contract extends: `UiProxy`, `TaskCommand`, `TaskClass` (lossy/lossless), `TaskToken`, `TaskSendError`, `TaskDrainReport`, `TaskEvent::Aborted` (ASYNC-009 dead letters), `DEFAULT_TASK_QUEUE_CAPACITY = 256`. |
| `src/advanced.rs` (B-359) | `OperationId` (opaque, `Ui`-allocated), `Ui::operation_pending` / `cancel_operation` / `complete_operation`. |
| `src/ui.rs` (landed) | Drain points (`drain_task_commands` inside `wait_event` / `poll_event` / `dispatch_events*`), `UiEvent::TasksPending` wake marker (internal), `pending_events` FIFO. |

### 2.1 Interfaces consumed from the L7 design documents (B-132 through B-137)

Sibling documents `001-crate-and-host-layout.md` (B-132) and
`002-lifecycle-state-machine.md` (B-133) landed 2026-09-24; this file is
reconciled against both. The names below are theirs, not proposals:

| Type/entry point | Owner row | Use here |
|---|---|---|
| `HostGeneration(pub u64)` - monotonic attach counter, `0` = never attached | B-133 (002) | Fence identity for host-bound operations (section 6). |
| `AttachToken` - opaque credential stamped with the generation | B-133 (002) | Not consumed by the proxy; recorded because the lifecycle entry points that accept it are the only places that drive drains and fences. |
| `HostState { Created, Attached, Active, Suspended, Detached, Terminated }` | B-133 (002) | The state whose transitions section 7 maps onto channel behavior. |
| `LifecycleEvent { HostAttached(ViewportMetrics), Resumed, Suspended, HostDetached, MemoryWarning, Terminating }` | B-133 (002) | The transitions in section 7 that fence, cancel, or close the channel. |
| `UiHost<B>` entry points (`attach`, `resume`, `suspend`, `detach`, `memory_warning`, `terminate`, `shutdown`, `deliver_event`, `pump`) | B-133 (002) | The only callers of the substrate hooks in section 6.2; drains run inside them. |
| `ViewportMetrics` | B-135 | Not carried by commands; viewport data must never be marshaled through the proxy - the host sets it from the main thread. |
| Module homes: `src/mobile/lifecycle.rs`, `src/mobile/host.rs`, `src/mobile/mock_host.rs`; substrate always compiled | B-132 (001) | Where the hooks and the Mock harness of sections 6.2/9 eventually live. |

---

## 3. Channel shape and payload restrictions

### 3.1 Shape

One bounded channel per `Ui`, created lazily (landed behavior), shared by all
proxy clones:

```rust
// src/async_ui.rs (existing shape; changed pieces marked)
pub struct UiProxy { /* Arc<UiProxyInner> */ }          // Clone + Send + Sync
impl UiProxy {
    pub fn post(&self, command: TaskCommand) -> Result<(), TaskSendError>;      // lossy
    pub fn send_lossless(&self, command: TaskCommand, timeout: Duration)
        -> Result<(), TaskSendError>;                                           // worker-only
    pub fn capacity(&self) -> usize;
    // typed helpers unchanged: set_text / set_value / set_checked / set_enabled /
    // set_visible / set_data_list_items / set_data_grid_rows / progress /
    // finish / fail / finish_lossless / fail_lossless
    // REMOVED in the unified model: start_task() (proxies no longer mint IDs;
    // operations begin on the UI thread - section 4)
}

pub enum TaskSendError { Full, Closed }                  // existing
pub const DEFAULT_TASK_QUEUE_CAPACITY: usize = 256;      // existing
```

Wiring: every successful post signals the backend wake hook
(`Backend::wake_handle`) so a host parked in `wait_event` returns and drains.
Mobile hosts drain at their defined UI-thread points (main-loop pump, lifecycle
transition delivery, and after wake - B-141/B-142 name the exact call sites).

### 3.2 Sendable payload restrictions (admission test)

Every `TaskCommand` payload MUST be `Send + 'static` with owned data only.
A new command variant is admitted only if all of the following hold:

| # | Rule | Rationale |
|---|---|---|
| 1 | Owned values only (`String`, `Vec<String>`, `Vec<Vec<String>>`, primitives, `WidgetId`, `OperationId`, small plain enums). | No borrowed slices/`&str` can outlive the post; the queue outlives any borrow. |
| 2 | No native handles (`HWND`, `jobject`, Objective-C `id`), no raw pointers, no `NonNull`, no `Arc<dyn Fn>`. | Mirrors B-139 and the plan's "no raw host objects in the portable prelude"; the queue cannot participate in native lifetime rules. |
| 3 | No closures or trait objects. | Commands must be `Clone + PartialEq + Debug` for deterministic tests and lossless retry. |
| 4 | Bounded size guidance: keep a single command under 1 MiB of owned data; bulk payloads (documents, images) travel by `ResourceHandle`/document contract (B-137), not as command bytes. | The bounded queue multiplies payload size by capacity; large blobs must not live in it. |
| 5 | Widget-targeted commands name a `WidgetId` only - never an index, native pointer, or title. | Stable IDs survive host recreation (plan section 5); everything else can be rebound. |
| 6 | A compile-time assertion (`fn assert_send_static<T: Send + 'static>()`) covers `TaskCommand` and every new variant in the unit tests. | Cheap regression guard. |

`TaskCommand` stays `#[derive(Debug, Clone, PartialEq)]`; adding a variant
requires updating the class table (section 8.2), the payload test, and the
conformance manifest row for B-143.

---

## 4. Operation identity

### 4.1 One ID: `OperationId`

The mobile contract uses the B-069 `OperationId` for every background
operation. No mobile-only token type exists (row requirement).

```rust
// src/advanced.rs (existing, becomes unconditionally allocated)
pub struct OperationId(pub u64);        // opaque; Display; Eq + Hash + Ord
```

`Ui` remains the only allocator (monotonic per instance, so two `Ui`s in one
process cannot collide). The current `allocate_operation_id` is gated behind
`feature = "property-grid"`; implementation removes that gate (or routes both
callers through one private allocator) so mobile builds - which enable no
desktop feature - can allocate IDs. The property-grid facade keeps its
behavior unchanged.

### 4.2 Beginning an operation (UI thread only)

```rust
// New entry point; runs on the UI thread, typically inside Application::build/event
impl<B: Backend> Ui<B> {
    pub fn begin_operation(&mut self, scope: OperationScope) -> OperationToken;
    pub fn operation_pending(&self, id: OperationId) -> bool;          // existing
    pub fn cancel_operation(&mut self, id: OperationId) -> bool;       // existing, upgraded (4.4)
    pub fn complete_operation(&mut self, id: OperationId) -> bool;     // existing
    pub fn operation_scope(&self, id: OperationId) -> Option<OperationScope>;   // new, diagnostics
    pub fn operation_generation(&self, id: OperationId) -> Option<HostGeneration>; // new, diagnostics
}

pub enum OperationScope {
    /// Completion is only meaningful while the host binding that started it
    /// is current. Examples: modal dialogs, document pickers, native
    /// confirmations. Fenced at HostDetached (section 6).
    HostBound,
    /// Pure computation or background I/O whose result remains valid across
    /// detach and host recreation. Examples: file parse, network fetch,
    /// image decode. Completions deliver normally after reattach.
    HostIndependent,
}
```

`OperationScope` is `#[non_exhaustive]`; further variants (for example a
`ResourceBound` scope tied to a B-137 handle) require a manifest update and a
Mock scenario before they may appear.

Internally `Ui` replaces `pending_operations: HashSet<OperationId>` with a
record map:

```rust
struct OperationRecord {
    scope: OperationScope,
    generation: HostGeneration,          // generation that began the operation
    cancelled: Arc<AtomicBool>,          // shared with every OperationToken clone
}
```

`operation_pending` / `cancel_operation` / `complete_operation` keep their
existing signatures and the B-359 semantics (returns `false` for unknown or
already settled ids; callers treat `false` as harmless - section 5.2).

### 4.3 Token and ID unification with the desktop substrate

```rust
pub struct OperationToken {              // renamed from TaskToken; Clone + Send + Sync
    id: OperationId,
    cancelled: Arc<AtomicBool>,
}
impl OperationToken {
    pub fn id(&self) -> OperationId;
    pub fn cancel(&self);                // idempotent; sets the shared flag
    pub fn is_cancelled(&self) -> bool;
}

// Source-compatibility bridge for the landed B-149 API:
pub type TaskId = OperationId;           // so `TaskId(7)` and `task.id()` keep compiling
pub type TaskToken = OperationToken;     // alias; both spellings name one type
```

Migration notes (sequenced by B-134, which owns desktop compatibility):

- `UiProxy::start_task()` is deprecated and removed once desktop examples
  migrate to `Ui::begin_operation`. Operations begun through the old path get
  a `HostIndependent` record so behavior is preserved.
- `TaskEvent`'s operation fields change type from `TaskId` to `OperationId`;
  through the alias this is source-compatible at every call site that treats
  IDs opaquely (only `TaskId(1)`-style construction moved to tests already).
- The ID counter moves from the proxy into `Ui`; a proxy clone no longer mints
  IDs (two proxies of one `Ui` previously had one counter - that property is
  kept, now with `Ui` as the owner).

---

## 5. Cancellation and completion

### 5.1 Cancellation semantics (cooperative, main-thread initiated)

| Step | Behavior |
|---|---|
| Request | UI thread calls `ui.cancel_operation(id)` (or the B-133 host contract does it at `HostDetached` for `HostBound` records, section 6). |
| Effect | Sets the record's shared `AtomicBool`, removes the record, returns whether it was pending. Idempotent; second call returns `false`. Never blocks, never calls natives. |
| Worker side | `token.is_cancelled()` becomes `true` (any thread, `SeqCst` ordering). The worker decides stop points and then posts one final completion or, if it stopped due to cancellation, `TaskCommand::Failed` with `TaskFailureKind::Cancelled`. |
| Race | Cancellation never preempts. Whether a completion arrives before or after the cancel, the **record** decides: drained first -> event delivered and later cancel returns `false`; cancelled first -> the completion is stale (5.2). Exactly one of the two classifications occurs. |
| Host-independent work | Cancellation is a request, not a guarantee: a worker that ignores the flag still delivers a completion; the app must treat late completion of a cancelled operation as stale. |

### 5.2 Completion and error events

```rust
pub enum TaskEvent {
    Progress { task: OperationId, value: f64 },                  // existing (task: was TaskId)
    Finished { task: OperationId },                              // completion; outcome is app state
    Failed { task: OperationId, error: TaskFailure },            // error (see migration note)
    Aborted { widget_id: WidgetId, command: TaskCommandKind,     // existing ASYNC-009 dead letter
              reason: TaskAbortReason },
}

pub struct TaskFailure {
    pub message: String,
    pub kind: TaskFailureKind,
}
pub enum TaskFailureKind {
    /// Generic worker-reported error (replaces the bare string).
    Message,
    /// The worker observed its cancellation token and stopped.
    Cancelled,
    /// A typed library error, e.g. `GuiError::UnsupportedCapability(id)`;
    /// the "no silent no-op" rule needs the typed payload.
    Gui(GuiError),
}
impl TaskFailure {
    pub fn message(&self) -> &str;
}
```

Delivered through `UiEvent::Task(TaskEvent)` (existing variant). Transition
rule at drain for `Finished`/`Failed`:

1. `ui.complete_operation(id)` returns `true` -> record existed: queue the
   `TaskEvent` for delivery in this drain, in command order.
2. Returns `false` -> **stale completion**: increment
   `TaskDrainReport.stale`, do not deliver an app event, do not panic. Cases:
   duplicate completion, completion of a cancelled/fenced operation,
   completion after termination drain.
3. Widget-targeted commands keep the existing ASYNC-009 path: refused or
   tombstoned targets count into `rejected` and emit `TaskEvent::Aborted`.

`TaskDrainReport` gains one field (implementation change to schedule with
B-134 because struct literals exist in tests):

```rust
pub struct TaskDrainReport {
    pub applied: usize,
    pub rejected: usize,
    pub stale: usize,     // NEW: classified-and-dropped completions
}
impl TaskDrainReport { pub fn total(&self) -> usize; }   // unchanged: applied + rejected
```

Rationale for silence on stale: the only documented producers of stale
completions are (a) the detach fence, which the host itself caused, and
(b) duplicate posts, which are an application bug. Both are counted
deterministically and observable through `Ui::task_channel_stats()`; turning
them into app events would create feedback loops during teardown.

---

## 6. Host-generation checks

### 6.1 Model

`HostGeneration` is the lifecycle contract's monotonic attach counter
(B-133/002): `0` = never attached, the first attach mints generation 1, and a
reattach from `Detached` increments it (002 transition rows 1 and 20). The
increment happens before the `HostAttached` app callback runs, so an operation
begun inside that callback already records the new generation.

The channel itself is **generationless by design**: workers never learn the
generation number, and commands carry no generation field. A worker started in
generation N may post in generation N+1 after a rotation; its payload is
limited to owned data plus stable `WidgetId`s, so it remains meaningful. The
generation check therefore lives entirely on the UI side and is a property of
the **operation**, not of the message:

| Operation scope | At `HostDetached` | Completion after reattach |
|---|---|---|
| `HostBound` | Fenced: record cancelled, token flag set, record removed. | Stale (counted, dropped); the app already knows the presentation died. |
| `HostIndependent` | Untouched; may keep running while detached. | Delivered at the first drain after reattach (MOB-C09 "background completion"); delivery obeys the B-133 state policy at drain time (section 7). |

This is the whole of "stale completions are harmless": by construction a stale
completion can only belong to a fenced or already-settled record, its only
consequence is a counter, and it can never reach a native control because
widget mutations are validated against the live graph at drain time anyway.

### 6.2 Integration with the landed B-133 host contract

B-133/002 owns generation bookkeeping (`UiHost::attach`/`detach`); this
contract adds requirements on what those transitions do to the operation
registry and the command channel. They are substrate-private hooks called by
`UiHost` (implementation names frozen with B-140; none of them is exported
from `native_gui_rs::mobile` per 001 D11):

| # | Requirement | When |
|---|---|---|
| R6.1 | A new operation records the current `HostGeneration`; existing `HostIndependent` records keep theirs for diagnostics only (they are exempt from generation checks). | `begin_operation`, inside `attach`/`resume`/`update` callbacks |
| R6.2 | Every `HostBound` record is fenced (token flag set, record removed, counted) before the `HostDetached` app callback observes the transition, so the callback sees a clean registry. | `UiHost::detach` from Attached/Active/Suspended |
| R6.3 | The command channel is closed (section 7.1) before the `Terminating` callback returns control, so no post after termination is ever accepted. | `UiHost::terminate` / `UiHost::shutdown` |
| R6.4 | Drains run inside `UiHost` entry points only (`deliver_event`, `pump`, and the lifecycle callbacks that may drain per 002 section 6); `run_until_closed`/`wait_event` are never called on a mobile host (B-134 owns the desktop/mobile runner split). | every entry point |

`UiHost::pump` is the mobile equivalent of a desktop drain tick; the exact
call sites are named by B-140 (Mock) and B-141/B-142 (Android/iOS).

---

## 7. Lifecycle interaction and shutdown

| Lifecycle transition (B-133/002) | Channel state | Operations | Drain behavior |
|---|---|---|---|
| first `attach` (Created -> Attached) | open (created lazily on first `task_proxy`) | new records get generation 1 | `build` runs once, then `HostAttached`; drains run inside `pump` |
| reattach (Detached -> Attached) | open | new records get generation N+1; `HostIndependent` survivors keep running | the backend rebuilds natives from retained specs **before** `HostAttached` (002 row 20); queued commands apply at the first drain after the callback |
| `resume` (-> Active) | open | - | host pumps and drains; queued work flushes FIFO |
| `suspend` (-> Suspended) | open | operations keep running (OS may kill the process; nothing is promised after that) | drains may still run; `UiEvent::Task` notifications produced in this state follow 002's event policy (dropped and counted while suspended - 002 F3, OQ-1); pending-ness stays observable through `operation_pending` |
| `memory_warning` | open | app decides which tokens to cancel | drain normally |
| `detach` (-> Detached) | open; commands stay queued (bounded) | `HostBound` records fenced at the transition (R6.2); `HostIndependent` untouched | 002 rejects event delivery while detached, so drains typically do not run; queued commands apply after the reattach rebuild, so model and natives converge |
| `terminate`/`shutdown` (-> Terminated) | **closed** (section 7.1) | all remaining records cancelled | one final non-delivering drain, then the channel accepts nothing |

### 7.1 Shutdown behavior

```rust
// Ui:
pub fn shutdown_task_channel(&mut self) -> TaskShutdownReport;
pub struct TaskShutdownReport {
    pub cancelled_operations: usize,
    pub drained: usize,     // commands still queued at shutdown (applied or dropped)
    pub dropped: usize,     // commands discarded because delivery was off
}
```

Order of operations when the host contract delivers `Terminating` (or when the
app calls it directly):

1. Signal every pending operation's token (`is_cancelled() == true`).
2. Drop the receiver, so every subsequent `post`/`send_lossless` returns
   `TaskSendError::Closed` - this is the only correct signal for workers, and
   it is deterministic (not a "may").
3. Drain whatever is already queued, applying widget mutations to the shared
   model but **not** queuing `TaskEvent`s (the app is tearing down; events
   would be dropped anyway). Count `drained` and `dropped`.
4. Mark the channel closed for diagnostics (`Ui::task_channel_stats()` keeps
   final counters). Idempotent.

The library never joins or kills worker threads; it makes their next post
deterministically fail and their tokens observably cancelled. Workers that
must release resources do so in their own thread after observing either
signal.

`Ui` drop collapses `Terminating` into the same path implicitly (receiver drop
-> `Closed`), which is the landed B-149 behavior kept intact.

---

## 8. Determinism, reentrancy, and queue limits

### 8.1 Event ordering guarantees

1. Commands are applied in FIFO post order (landed).
2. Task notifications are delivered before backend events whenever both are
   ready at a drain point (landed rule, kept).
3. `TaskEvent`s produced by one drain are delivered in command order.
4. `Aborted` events are emitted in drain order, one per aborted command
   (landed ASYNC-009).
5. Across a `HostDetached`/`HostAttached` pair, surviving
   `HostIndependent` completions keep their post order relative to each
   other; lifecycle events are not reordered into the middle of a drain.

### 8.2 Reentrancy rules

| # | Rule | Enforcement |
|---|---|---|
| 1 | Workers only ever call `UiProxy` and token methods. Calling `Ui`/`Backend` from any thread but the UI thread is forbidden. | Documented + the payload restrictions make it impossible through `TaskCommand`; conformance scenario S-014 asserts a worker thread cannot name a native. |
| 2 | `drain_task_commands` is UI-thread-only and may be re-entered from application handlers (the `dispatch_events_with` pattern). Each command is popped before application, so it is applied exactly once; newly posted commands apply at the next drain, never synchronously inside the current handler. `UiHost` entry points are serialized on the UI thread (002 section 6), so a nested drain can only originate from an application callback inside one drain. | Implementation: pop-then-apply (landed); test scenario S-010. |
| 3 | `send_lossless` is worker-only: called from the UI thread it can wait for capacity that only the UI thread would create. `UiProxy` records its creating thread id and `debug_assert!`s in `send_lossless`. | `debug_assert` + scenario S-013. |
| 4 | `Ui::on_*` callbacks run inside the drain; posting from them is allowed (rule 2 applies). Cancelling operations from them is allowed. | Scenario S-008. |
| 5 | No locks are held across application code during drain; the channel's `try_send` is the only cross-thread interaction and is non-blocking (lossy) or caller-timeout-bounded (lossless). | Design invariant. |

### 8.3 Queue limits and backpressure (kept from B-149, restated as mobile policy)

- Capacity: `DEFAULT_TASK_QUEUE_CAPACITY = 256` per `Ui`; fixed, not
  configurable in this design (a per-host override is an open question, 12).
- Classes: `TaskClass::Lossy` (telemetry; `post`, drop on `Full`),
  `TaskClass::Lossless` (`Finished`/`Failed`/final commits; `send_lossless`
  waits with backoff to a caller deadline, then reports `Full` - never
  silently dropped).
- Worker pattern (documented for examples): post progress samples
  coalescently (skip on `Full`, let the next supersede), always deliver the
  final token losslessly.
- Overflow is observable deterministically in tests via
  `Ui::task_channel_stats()`:

```rust
pub struct TaskChannelStats {
    pub capacity: usize,
    pub posted: u64,
    pub applied: u64,
    pub rejected: u64,
    pub stale: u64,
    pub closed_at: Option<HostGeneration>,   // None while open
}
```

(Counters are `u64` saturating; the struct is read-only for applications.)

---

## 9. Background-thread test harness

All scenarios run on the **Mock backend with default features**: no Android or
iOS SDK is needed, matching the B-140 requirement that lifecycle edge cases
are executable in plain CI.

Proposed harness (`tests/common/worker_harness.rs`, first consumer
`tests/mobile_thread_proxy.rs`; final module names align with the B-143
manifest):

```rust
pub struct WorkerHarness { /* scripted worker + control channel */ }
impl WorkerHarness {
    /// Spawns a worker that runs `script` against the given proxy.
    pub fn spawn(proxy: UiProxy, script: Script) -> Self;
    /// Blocks until the worker reports a named checkpoint (bounded wait; a
    /// timeout fails the test - no unbounded sleeps).
    pub fn wait_for(&self, checkpoint: &'static str) -> Result<(), HarnessError>;
    /// Releases the worker past a gate so the test controls interleavings.
    pub fn release(&self, gate: &'static str);
    /// Joins and returns the worker's post outcomes.
    pub fn finish(self) -> WorkerReport;
}
```

Determinism discipline: gates/barriers define every interleaving (tests may
not rely on `sleep` for ordering); the UI side is drained explicitly, never
via a wall-clock loop.

Required scenarios (each is also a B-143 manifest candidate):

| ID (draft) | Scenario | Expected result |
|---|---|---|
| S-001 | Completion before detach (`HostIndependent`) | `Finished` delivered; `applied = 1`, `stale = 0`. |
| S-002 | Completion before detach (`HostBound`) | delivered; then detach fences nothing pending. |
| S-003 | Completion of a `HostBound` op after detach | the detach fence (R6.2) cancels the record; completion counts `stale = 1`; no app event; no panic; token flag observed by the worker. |
| S-004 | Completion of a `HostIndependent` op after detach | queued until a drain runs; delivered at the first drain after reattach (or dropped-and-counted per the B-133 state policy if a drain runs while Suspended); exact event order asserted. |
| S-005 | Cancellation race: cancel wins | completion stale; `cancel_operation == true`; token flag observed by worker. |
| S-006 | Cancellation race: completion wins | event delivered; later `cancel_operation == false`; no duplicate. |
| S-007 | Queue overflow: fill to capacity, then `post` | 257th lossy post returns `Full`; after one drain a post succeeds again. |
| S-008 | Overflow: `send_lossless` with an expired deadline | returns `Full` (never blocks forever, never silently drops); `stale` unchanged. |
| S-009 | Duplicate completion | first delivered, second `stale = 1`, exactly one app event. |
| S-010 | Callback reentrancy: handler posts + cancels | no nested application; FIFO preserved; exactly one delivery per command. |
| S-011 | Deterministic order under scripted interleaving | exact `Vec<TaskEvent>` equality with the scripted order. |
| S-012 | Shutdown: terminate with queued work and a live worker | `Closed` on next post; token cancelled; `Ui::shutdown_task_channel()` idempotent; no panic. |
| S-013 | `send_lossless` from the UI thread | `debug_assert` fires (debug builds); documented misuse. |
| S-014 | Native-mutation prohibition (compile-time) | `Ui`/`Backend` are not `Send`-accessible to workers; `TaskCommand: Send + 'static` assertion; a worker holding only `UiProxy` + tokens type-checks. |

---

## 10. Implementation delta (scheduled work, not part of this row)

| File | Change |
|---|---|
| `src/async_ui.rs` | Add `OperationScope`, `OperationToken` (rename), `TaskId`/`TaskToken` aliases, `TaskFailure`/`TaskFailureKind`, `TaskDrainReport.stale`, `TaskChannelStats`, `TaskShutdownReport`; remove proxy-side ID minting; keep `UiProxy` name. |
| `src/advanced.rs` | Route `allocate_operation_id` through the shared allocator; remove the `property-grid` gate on allocation while keeping facade behavior. |
| `src/ui.rs` | `OperationRecord` map; `begin_operation`, `operation_scope`, `operation_generation`, `shutdown_task_channel`, `task_channel_stats`; substrate fence/close hooks (R6.1-R6.4, called by `UiHost`); drain-side stale classification; `#[cfg(feature = "property-grid")]` removal on `next_operation_id`. |
| `tests/common/worker_harness.rs`, `tests/mobile_thread_proxy.rs` | Harness + S-001...S-014. |
| Desktop examples/tests using `TaskId`/string `Failed` | Mechanical migration (alias keeps most call sites; pattern matches on `Failed { message }` move to `error.message()`). |
| Docs | `docs/reference/widget-reference.md` (async section), CHANGELOG, book threading chapter - after implementation, via the book-update skill. |

---

## 11. Acceptance mapping (row criterion -> where satisfied)

| Row acceptance | Satisfied by |
|---|---|
| "Reuse B-069 operation primitives instead of inventing a mobile-only token type" | Section 4: single `OperationId`; aliases preserve the landed names; no new ID type. |
| "Mock tests must cover completion before/after detach" | S-001...S-004. |
| "cancellation races" | S-005, S-006. |
| "queue overflow" | S-007, S-008. |
| "duplicate completion" | S-009. |
| "callback reentrancy" | S-010, section 8.2. |
| "deterministic event order" | S-011, section 8.1. |
| "forbids native UI mutation from worker threads" | Section 3.2 rules 1-2, S-014, section 8.2 rule 1. |
| "makes stale completions harmless" | Section 5.2 rule 2, section 6.1, S-003/S-009. |
| "background-thread test harness" | Section 9. |

---

## 12. Open questions and cross-dependencies

| # | Question / dependency | Owner |
|---|---|---|
| Q1 | `TaskEvent::Failed` payload migration (`String` -> `TaskFailure`) vs an additive second variant; which does the desktop compatibility RFC accept? | B-134 |
| Q2 | `TaskDrainReport.stale` addition changes a public struct used in literals; acceptable with a migration note, or should stale counts live only in `TaskChannelStats`? | B-134 |
| Q3 | Internal hook names for R6.1-R6.4 and their placement (`Ui` methods vs `UiHost` internals) - semantics fixed here; names to freeze with B-140. | B-133/B-140 |
| Q3b | Task-notification delivery while `Suspended`: this contract adopts 002's drop-and-count policy; if B-141/B-142 evidence shows completions must queue until resume, the policy change lands in 002's OQ-1, not here. | B-133/B-141/B-142 |
| Q4 | Queue capacity fixed at 256 for determinism vs a host-configured override; deferred until a measured need. | B-106/B-140 |
| Q5 | Whether `OperationScope` needs a resource-tied third variant once B-137's security-scoped sessions land. | B-137 follow-up |
| Q6 | Drain call sites on each host (which pump/lifecycle points call `drain_task_commands`) - this document requires at least: main-loop pump, wake delivery, `Resumed`, `HostAttached`, and before any termination drain. | B-141/B-142 |
| Q7 | `debug_assert` on UI-thread `send_lossless` requires capturing a `ThreadId` in the proxy; confirm no cost concern on the hot post path (only the lossless path checks). | B-108/B-113 implementation |

Cross-dependencies recorded for the design tranche: this contract is consumed
by B-140 (the Mock host simulator must drive S-001...S-014 without SDKs),
B-141/B-142 (host plans must name the drain sites and the lifecycle fence
points), and B-143 (scenario IDs S-001...S-014 are manifest candidates and
must map one-to-one to eventual Mock/Android/iOS test modules).
