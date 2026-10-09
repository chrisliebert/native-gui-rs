# CAP-010 contract: motion, timers, and animated images

- **Backlog row:** B-163 (CAP-010), lane L5 (cap-design) of the 2026-09-25 wave-4 dispatch.
- **Status:** **shared timer API and Mock virtual clock landed 2026-10-07
  (B-1028).** `timer.rs` exports timer vocabulary and `Ui` allocates ids.
  Mock linear motion landed in B-1050 using those timers; bounded RGBA resource
  storage landed in B-1048. Native timers remain B-1049 and resource-backed
  playback B-1051 remains open under B-576. Section 2 is the historical audit;
  animated-image signatures below remain proposals.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`animate`; detail row at line 120, summary
  row at line 96), `docs/roadmaps/product-improvements-roadmap.md` (M12, lines 30/73),
  `crates/native-gui-core/src/async_ui.rs` (B-149 proxy/wake), `crates/native-gui-core/src/ui.rs` (event loop, canvas setters),
  `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs` (5 ms condvar park, B-520 modal
  loops), `crates/native-gui-gtk/src/lib.rs` / `crates/native-gui-win32/src/lib.rs` /
  `crates/native-gui-cocoa/src/lib.rs` (event pumps), `crates/native-gui-core/src/artprov.rs` ("until typed image resources
  accept pixels directly"), `crates/native-gui-core/src/advanced.rs` (feature-gated extension-family precedent),
  `docs/backlog.md` (B-149, B-161, B-125, B-173, B-175, B-520).

## 1. Problem statement

At the design baseline there was no timing surface: no UI timer/interval, no transition or
animation progress callbacks, no animated-image resource or playback semantics. The wxWidgets
`animate` sample (an animated-image control with load/play/stop and loop behaviour) and the M12
product milestone both point at B-163, whose audit conclusion is explicit: *"A Mock clock and
lifecycle cancellation contract are required before backend work"*, and the audit's acceptance
line is *"Mock-deterministic timers that stop on remove/hide"*.

The contract must also draw its boundary against two neighbours: **B-149 async tasks** (worker
completion wakeups, not timing) and **Canvas animation** (app-driven scene updates; the timer
contract drives them but must not conflate with them).

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Background-work wakeups | `UiProxy`, `TaskEvent`, `Ui::{task_proxy, drain_task_commands}`, `Backend::wake_handle` (default `None`; Mock condvar + flag, Win32 `PostMessageW` wake) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| Event loop | `Backend::{poll_event, wait_event}`; Mock parks on a condvar for a 5 ms poll interval; GTK main-context pump with bounded iteration/deadline; Win32 `GetMessageW`; Cocoa `nextEventMatchingMask` pump | `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| Timers | **None.** No `SetTimer`/`WM_TIMER`, no `glib::timeout_add*`, no `NSTimer`, no Rust timer anywhere in `src/` (grep-verified) | - |
| Clock | No clock abstraction; the Mock's only time use is the real-time 5 ms park | `crates/native-gui-mock/src/lib.rs` |
| Images | `WidgetKind::Image` with `set_image_source` (path string) + `set_image_fit`; no frame concept, no decode of animated formats | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, backends |
| Typed resources | Not shipped for widgets (`artprov` documents the gap); B-125 (Canvas `CanvasImageId`) and B-175 (codec coverage) are open | `docs/backlog.md` |
| Canvas | `CanvasScene`/`CanvasSurface` + `Ui::set_canvas_scene` - app-driven updates; no library animation loop | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` |
| Nested pump model | Mock `run_modal_loop`/`ModalLoopOutcome` (B-520) models nested OS pumps; drag sessions and modal dialogs run inside it | `crates/native-gui-mock/src/lib.rs` |
| CAP-008 hand-off | The B-161 contract defers window-effect completion callbacks to this timer contract | `docs/decisions/cap-008-extended-windows-contract.md` |
| Optional-family precedent | Feature-gated extension traits (`PropertyGridBackend` behind `property-grid`) with runtime capability records | `crates/native-gui-core/src/advanced.rs` |

## 3. Contract vocabulary (proposed - validated at implementation)

### 3.1 Timers

```rust
pub struct TimerId(pub u64);                    // stable per Ui, monotonic

pub struct TimerSpec {
    pub first_delay: Duration,                  // delay before the first fire
    pub interval: Option<Duration>,             // Some(_) = repeating; None = one-shot
    pub coalesce: bool,                         // busy loop fires once per wake, not once per missed deadline
}

pub enum TimerStopPolicy { Remove, RemoveOrHide } // RemoveOrHide cancels when the widget hides

// Ui/Backend additions (design level):
//   Backend::start_timer(TimerSpec) -> GuiResult<TimerId>;  Backend::cancel_timer(TimerId) -> GuiResult<()>
//   Ui::start_timer / Ui::cancel_timer  (Ui allocates and validates)
//   Ui::start_widget_timer(widget_id, TimerSpec, TimerStopPolicy) -> GuiResult<TimerId>

pub struct TimerFire { pub timer: TimerId, pub elapsed: Duration, pub missed: u32 }
// delivered as UiEvent::TimerFired { timer, elapsed, missed }
```

Normative semantics:

1. **Deadlines are at-least**: a timer never fires before its deadline; `elapsed` is the time
   since the timer's anchor (start), not since the previous fire.
2. **Coalescing is mandatory** under `coalesce: true`: N due deadlines produce one fire with
   `missed = N - 1` (additional skipped deadlines); the library never replays a tick storm into a busy queue. `coalesce: false`
   exists only for Mock-driven scripted tests and must still deliver in deadline order.
3. **Ordering**: due timers fire in deadline order, ties broken by `TimerId`; `UiEvent::TimerFired`
   values are enqueued through the normal queue and dispatched in FIFO order relative to other
   events.
4. **Cancellation**: `cancel_timer` on a live id cancels and returns `Ok(())`; on an id that
   already fired (one-shot), was cancelled, or never existed, it returns the menu-not-found
   convention error shape `GuiError::Backend("Timer not found: {id}")` (consistent with the
   existing menu lookup error in `crates/native-gui-core/src/ui.rs`).
5. Every fire is generated from the UI thread - timers are not a second async channel; they
   complement B-149, they do not replace it.

### 3.2 Motion (transition/animation timing callbacks)

**Implemented on Mock (B-1050):** `Ui::{motion_capabilities,start_motion,
cancel_motion}` uses `MotionSpec { duration }` and stable `MotionId`s.
`MOTION_TICK_CADENCE` is 16 ms; the first deadline is the smaller of duration
and cadence, with completion on the first tick at or after the duration.
Zero duration and clock/deadline overflow fail explicitly. Coalesced progress
is linear and clamped to 1.0, followed by exactly one `MotionFinished`.
Cancelling or removing the widget purges undelivered progress/completion
events; hiding preserves motion (`TimerStopPolicy::Remove`). Cancelling an
unknown or completed id returns `GuiError::Backend("Motion not found: {id}")`.
Both events route to their `widget_id`. Native backends advertise no motion
support and return `UnsupportedCapability("ui_motion")`; no native animation,
easing, styling or playback is implied.

A thin, bounded convenience layer over timers - **no styling, no easing library, no Canvas
coupling**:

```rust
pub struct MotionId(pub u64);
pub struct MotionSpec { pub duration: Duration }   // linear progress only in v0

// Ui::start_motion(widget_id, MotionSpec) -> GuiResult<MotionId>
// Ui::cancel_motion(MotionId) -> GuiResult<()>
// UiEvent::MotionTicked { motion: MotionId, widget_id: WidgetId, progress: f32 }  // 0.0 -> 1.0
// UiEvent::MotionFinished { motion: MotionId, widget_id: WidgetId }
```

Rules: ticks are derived from the shared timer deadlines (at-least, coalesced); `progress` is
linear - applications apply easing themselves; `MotionFinished` is delivered exactly once;
removing the widget cancels the motion and drops pending ticks. The CAP-008 window-effect
completion hook (B-573) may reuse this vocabulary if a completion event is ever demanded; no
such event exists in either contract's v0.

### 3.3 Animated-image resource and control semantics

```rust
pub struct AnimationResourceId(pub u64);            // opaque, Copy, stable; owned by Ui

pub struct AnimationFrame { pub image: ImageResourceId, pub delay: Duration }
pub struct AnimationData {                          // v0: PRE-DECODED frames only
    pub frames: Vec<AnimationFrame>,
    pub loop_count: LoopCount,                      // Infinite | Count(u32)
}
// Ui::load_animation_resource(&AnimationData) -> GuiResult<AnimationResourceId>
// Ui::release_animation_resource(id) -> GuiResult<()>

// Image-widget extension (no new WidgetKind - see 4.5):
// Ui::set_image_animation(widget_id, Option<AnimationResourceId>) -> GuiResult<()>   // set + autoplay
// Ui::start_image_animation(widget_id) -> GuiResult<()>     // restart from frame 0
// Ui::stop_image_animation(widget_id) -> GuiResult<()>      // frame returns to frame 0
// UiEvent::AnimationFinished { widget_id }                  // finite loop counts only
```

Normative semantics:

1. **Frame timing**: frame `k` displays for `frames[k].delay`; playback advances on the
   animation's own internal timer (coalesced, owned by the backend controller).
2. **Hide/show**: hiding the widget pauses playback with frame continuity (no skipped frames);
   showing resumes it. Removing the widget stops playback and releases the controller's timer
   (the audit's "stop on remove/hide" line).
3. **Loops**: `LoopCount::Count(n)` fires `AnimationFinished` exactly once after the final
   frame of loop `n`; `LoopCount::Infinite` never finishes. `start_image_animation` always
   restarts from frame 0.
4. **Decode is provider-gated.** v0 accepts **pre-decoded frames** only - the resource model
   ships without a codec dependency. Encoded blobs (GIF/APNG/WebP) are refused with the typed
   identifier `animation_decode` until a provider is chosen; provider selection is coordinated
   with B-175 (typed image codec coverage) and the frame-decode work is recorded there or in a
   dedicated follow-up row - this contract does not pick a codec.
5. **Resource identity**: `ImageResourceId` (frame pixels) follows the same identity decision
   as CAP-009's preview resource and B-125's typed Canvas resources - the implementation row
   must reconcile to one shared type, not ship two.

## 4. Specifications

### 4.1 Mock clock contract (acceptance-critical)

- The Mock backend gains a **virtual clock**: `MockBackend::advance_time(Duration)` advances it
  and fires every due timer in deadline order (ties by `TimerId`), incrementing `missed` on
  coalesced intervals; `MockBackend::now()` reads it. Tests never sleep.
- `wait_event` auto-advance rule (decide in Phase 1, recommended shape): when the event queue is
  empty and a timer/frame deadline is pending, Mock `wait_event` advances the clock to the
  earliest deadline instead of parking - so headless examples run deterministically with no
  real time; when other events are queued, the clock does not move (FIFO discipline preserved).
- **Modal/hidden interleaving** follows the B-520 nested-pump model: inside
  `Ui::run_modal_loop`, scripted events are delivered first; timer deadlines that pass while
  the loop is open are serviced by the nested pump in deadline order, so an animation inside a
  modal dialog keeps advancing deterministically.

### 4.2 Lifecycle cancellation contract (acceptance-critical)

| Trigger | Timer | Animation | Motion |
|---|---|---|---|
| `cancel_timer`/`cancel_motion` | cancelled; later fires dropped | - | cancelled |
| owning `Ui` dropped | all timers die (analogous to `UiProxy::Closed`) | stops | stops |
| widget removed | widget-scoped timer cancels (`TimerStopPolicy::Remove`) | stops, controller timer released | cancels |
| widget hidden | `RemoveOrHide` policy cancels; `Remove` policy keeps running (documented) | pauses with frame continuity (resumes on show) | keeps running (motions are not hide-scoped) |

Pending `TimerFired`/`MotionTicked` events for a cancelled or removed target are dropped, never
delivered stale (the ASYNC-009 stale-rejection discipline). A cancelled one-shot never fires.

### 4.3 Native backend mapping targets (verify at implementation)

- **GTK4:** `glib::timeout_add_local` on the main context; the `wait_event` pump must keep
  iterating so deadlines are serviced without busy loops.
- **Win32:** `SetTimer`/`WM_TIMER` per timer (register in the existing message bridge). WM_TIMER
  granularity is coarse (user-timer resolution, typically ~10-16 ms) and coalesces by nature -
  the contract's `missed`/at-least semantics are the honest fit; documented in the capability
  note. If frame pacing demands it, `SetCoalescableTimer` or a waitable timer is the upgrade
  path (recorded as an implementation option).
- **Cocoa:** `NSTimer` scheduled in the run loop, serviced by the existing `nextEventMatchingMask`
  pump; compile-verified on the cross lane, runtime evidence Mac-gated.
- **Mock:** the virtual clock above is the semantic reference.

### 4.4 Canvas relationship

The timer contract drives Canvas animation **without owning it**: an app starts an interval
timer, computes the frame, and calls `Ui::set_canvas_scene` per tick. No Canvas-specific
animation API is added by CAP-010; a game-loop helper is explicitly out of scope and only
revisited if a measured consumer needs pacing the existing `set_canvas_scene` path cannot give.

### 4.5 Animated image: why extend `Image`, not a new `WidgetKind`

The animated image is a rendering mode of the existing `WidgetKind::Image` surface (same
picture plumbing on all four backends). Adding a new `WidgetKind` would double the parity lane
(add-widget skill, example pairs, capture entries, functional matrix) for no semantic gain. The
contract therefore extends `Image` with animation metadata + setters, and records the rejected
alternative here. Backends without frame playback refuse `set_image_animation` with
`image_animation` rather than showing only frame 0.

### 4.6 Typed unsupported-capability identifiers

| Identifier | Refused operation |
|---|---|
| `ui_timer` | timer/interval service on a backend that cannot schedule deadlines |
| `widget_timer` | widget-scoped timers (auto-cancel) unsupported |
| `motion` | motion progress ticks unsupported |
| `image_animation` | animated-image playback on a backend without frame control |
| `animation_decode` | encoded animation blobs without a decode provider |

### 4.7 Per-backend capability matrix (targets, not evidence)

`T` = implementation target, `G` = typed gate, `-` = out of v0.

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| one-shot + interval timers | T (virtual clock) | T (`SetTimer`/`WM_TIMER`) | T (`glib::timeout_add_local`) | T (`NSTimer`; runtime Mac-gated) |
| widget-scoped timers + `RemoveOrHide` | T | T | T | T |
| coalescing + `missed` | T | T (inherent) | T | T **verify** |
| motion ticks | T | T | T | T |
| animated image, pre-decoded frames | T | T **verify** frame control | T **verify** (gdk-pixbuf animation path) | T **verify** |
| encoded animation decode | G | G | G (until provider) | G (until provider) |

Evidence rules follow the project matrix: Mock tests carry the semantics; native lanes raise a
capability flag only with their runtime evidence (GTK under Xvfb, Win32 on the Windows host,
Cocoa compile lane + Mac runtime lanes).

## 5. Implementation plan (Mock first)

- **Phase 1 - Mock clock + timers:** vocabulary (`TimerId`/`TimerSpec`/`TimerFire`),
  `Backend` defaults + Mock implementation with the virtual clock, `wait_event` auto-advance,
  B-520 modal-loop timer servicing, lifecycle tests (cancel, remove, hide policy, stale drop).
  Exit: `cargo test` green, no test sleeps.
- **Phase 2 - motion helper:** `MotionId`/`MotionSpec`, tick/finish events derived from timers,
  widget-removal cancellation, progress math tests.
- **Phase 3 - GTK timers + motion**, then **Phase 4 - Win32**, then **Phase 5 - Cocoa**
  (compile lane; runtime queued to the Mac lanes). Each phase includes its capability-note
   update in `docs/reference/widget-reference.md` when it lands.
- **Phase 6 - animated images:** resource model + pre-decoded playback on Mock first, then
  per-backend frame control; decode provider coordination with B-175 recorded as a dependency,
  not assumed.
- The animation phases may be split into their own row if the timer phases land first - the
  contract explicitly allows that ordering (timers have independent value and unblock canvas
  pacing).

## 6. Acceptance criteria (traceable to B-163)

1. **Mock-clock-first determinism:** timer firing order, `missed` coalescing, modal-pump
   servicing, and animation frame stepping are all tested by advancing the virtual clock - no
   sleeps, no wall-clock dependence.
2. **Lifecycle cancellation:** stop-on-remove and stop/pause-on-hide are covered by tests for
   timers and animations respectively; stale events for cancelled targets never dispatch.
3. **Timer/interval abstraction:** one-shot, interval, cancel, and the not-found error shape are
   each covered.
4. **Transition/animation timing callbacks:** `MotionTicked` progress and one
   `MotionFinished` per motion are covered; the CAP-008 effect-completion hook is noted.
5. **Animated-image control semantics:** autoplay on set, restart on start, frame-0 on stop,
   hide-pause/show-resume continuity, and exactly-once `AnimationFinished` for finite loops are
   covered on Mock; decode remains typed-gated until a provider lands.

## 7. Boundaries (explicitly out of scope)

- Async task lifecycle and proxy semantics (B-149 ships them; timers complement, never replace).
- Window show/hide effects and their platform mapping (CAP-008/B-161; only a completion hook
  may later ride on this contract).
- Canvas-specific animation APIs, game loops, frame pacing policy.
- A styling/transition engine (opacity-property animation, CSS-like transitions), easing
  libraries, or property interpolation - applications map `progress` themselves.
- Media playback (B-173) and notification audio (B-160).
- Codec selection/decoding of animated formats (B-175 coordination; `animation_decode` gate).
- Per-frame animation events (v0 exposes only `AnimationFinished`; a per-frame opt-in event is
  a follow-up if a consumer needs it).

## 8. Open questions and risks

1. **Win32 timer granularity** - WM_TIMER's coarse resolution may visibly pace small animations;
   the implementation must measure and either document the cap or switch to `SetCoalescableTimer`
   / a waitable timer with runtime evidence (the capability note must state the real behaviour).
2. **Mock `wait_event` auto-advance** - recommended in 4.1, but it changes wait semantics; Phase
   1 must lock the rule down with tests (especially the "queue non-empty => clock frozen" case).
3. **`ImageResourceId` reconciliation** across CAP-009, B-125, and this contract - one shared
   type decision, tracked in all three rows; divergence is the main integration risk.
4. **Nested-pump timer fairness on native backends** - whether timers fire inside modal dialogs
   depends on the backend pump; each native lane must document its observed behaviour rather
   than the contract pretending uniformity.
