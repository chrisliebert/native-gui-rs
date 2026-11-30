# Specification: Backend-agnostic end-to-end automation

> **Spec type:** API contract; load-bearing F2 (acceptance), F4 (executor context),
> F5 (failure conditions); supporting F1 (outcome), F3 (scope), F6 (ambiguity).
> **Date:** 2026-10-03. **Author:** wave17-L3 e2e-contract.
> **Decision owner:** Native GUI maintainers. **Zero-Question Score:** 0 unassigned
> contract questions; native feasibility gates remain explicitly assigned.
> **Status:** Design baseline with initial driver/adapters under B-755/B-756;
> E2E-001 / B-754 remains the normative contract under epic B-753.
> The `e2e` feature currently exposes in-process locators, session-bound
> elements, Mock click/type/check actions, per-operation capabilities and exact
> fidelity refusal. GTK button activation, committed text insertion and checkbox
> actions/readback passed `gtk_native_contracts` on 2026-10-05 under WSL
> Ubuntu-24.04, GTK 4.14.5 and Xvfb after B-909/B-918 repairs (B-911).
> `ScenarioRegistry` itself is Mock-only; native backend coverage uses
> `Driver` directly in backend-specific fixtures.
> The GTK CI cell explicitly runs the `gtk-backend` contract target;
> the MCP `gtk_e2e_contract` lane invokes the same command without a test filter.
> Win32 button activation is
> cross-target compile-checked only. Additional actions/readiness auto-wait
> (B-822), Cocoa adapters, capture, dialogs and portable parity remain open.
> A headless cell-grid TUI lane is specified below as design intent (B-1201);
> it is not implemented, and its capture is a synthetic raster, never a
> native-rendering claim.

## How to Read This Spec

| Reader | Start here | Then consult |
|---|---|---|
| Core implementer (B-755-B-757) | Sections 3, 4 and 7 | Failure conditions and ambiguity audit |
| Native/dialog implementer (B-758-B-761) | Existing evidence in section 4 | Threading, capabilities and dialogs in section 7 |
| Harness/QA implementer (B-762-B-766) | Acceptance and failure conditions | Waits, capture and security boundaries |
| Maintainer/adoption author (B-767) | Outcome and scope | Open tensions, assumptions and roadmap |

Companion records: [ADR](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/e2e-001-in-process-driver-contract.md),
[M19 roadmap](../roadmaps/product-improvements-roadmap.md#m19-native-end-to-end-automation),
and [live backlog](../backlog.md).

## Notation Key

- **[Validated]** names evidence from current code or the explicit B-753/B-754
  request; it does not establish unexecuted native behavior.
- **[Design intent]** is a normative decision for child implementation work,
  not an existing API or a support claim.
- **[Assumed: verify]** names a feasibility assumption and its validation owner
  and gate. H means high confidence (>70%); M means medium (40-70%); L means
  low (<40%). Unknown mechanisms stay unsupported until verified.
- Acceptance score **3** means binary-testable against a named observation;
  scores 0-2 would require clarification. All criteria below score 3.
- API sketches describe proposed shapes, not compiling Rust samples.

## 1. Outcome Statement

After the implementation children pass their gates, one scenario can locate,
act on and capture application-owned surfaces on a selected backend, with
explicit unsupported results instead of silently substituting model edits for
native interaction. **[Validated: B-753 goal; Design intent: this contract]**

**Verification:** run the same scenario on Mock and each claimed native lane;
record action mode, event/result assertions and capture provenance independently.
Outcome score: **3**. B-754 itself completes only this documentation contract.

## 2. Scope

### IN Scope

| Capability | Boundary | Criteria |
|---|---|---|
| Driver, Locator, Element, Capture | In-process, backend-agnostic contracts under proposed `e2e` feature | AC-1, AC-2 |
| Actions and bounded waits | Explicit native versus simulated modes; single event owner | AC-3, AC-4 |
| Secondary windows and dialogs | Owned surfaces, modal pre-arming and typed refusals | AC-5 |
| Capture and capability results | RGBA contract, scale/provenance and no fabricated images | AC-6, AC-7 |
| Security and child sequencing | No automatic remote listener or runtime parity claim | AC-8, AC-9 |

All IN boundaries are **[Validated: B-754 scope; Design intent: semantics below]**.

### OUT of Scope

| Exclusion | Rationale and destination |
|---|---|
| Source, manifests, implementation tests and captures in B-754 | This is the gate, not the implementation; B-755-B-766 own these deliverables |
| Remote JSON protocol, CLI and MCP automation endpoints | Separate B-765, proposed separate `e2e-remote` opt-in and security review |
| Whole-desktop or arbitrary other-process automation/capture | Owned-surface isolation is essential; broader capture belongs to CAP-026 |
| Visual comparison engine and automatic baseline approval | B-763; baseline updates must be explicit and reviewable |
| Gallery migration, book, README and claim-ledger publication | B-764/B-767 after evidence exists |
| Browser DOM selectors, arbitrary scripts, OS permission bypass | Not native-widget automation; never implicit fallbacks |
| Universal hardware input, IME composition and GPU/WebView pixel guarantees | Semantic actions cannot establish those paths; require separate evidence/capabilities |

These exclusions are **[Validated: lane scope and B-753 child separation]**.
Adjacent feature map: locator discovery excludes desktop accessibility scraping
and DOM queries; semantic actions exclude unrestricted global input and shared
model setters; owned capture excludes desktop screenshots and golden approval.

### Scope Dependencies

Documentation requires no new runtime dependency. Implementing the contract
depends on B-755 enumeration/identity and event integration, B-756 native action
methods, B-757 capture, B-761 modal scheduling and B-762 deadline enforcement.
They are OUT of this row, not assumed ready. **[Validated: backlog ordering]**

### Open Scope Tensions

Uniform syntax must not imply uniform input fidelity. Resolve by returning
capabilities per operation and target, and exposing mode in results/evidence.
This is a contract decision, not a requirement to implement every action on
every widget. **[Design intent]**

## 3. Acceptance Criteria

These are child acceptance requirements, not tests executed by B-754.

| ID | Type | Binary criterion | Score | Annotation |
|---|---|---|:---:|---|
| AC-1 | Behavioral | Identity, test-id, accessible role+label, kind, text and parent-scoped queries match fixtures; two matches make `expect_one` fail without selecting the first | 3 | [Design intent: B-755] |
| AC-2 | Edge case | A removed element or an element from another driver cannot act on a subsequently created widget; stale ID returns `WidgetNotFound`, foreign session returns explicit `Backend` error | 3 | [Design intent: B-755] |
| AC-3 | Behavioral | Each supported action delivers its documented application-visible event/result through the normal handler; a setter-only native implementation fails conformance | 3 | [Design intent: B-755/B-756/backend lanes] |
| AC-4 | Non-behavioral | An unmet predicate with a 100 ms deadline and 10 ms poll interval terminates by 200 ms in a controlled nonblocking fixture; continuously queued events cannot prevent expiry | 3 | [Design intent: B-755/B-762] |
| AC-5 | Behavioral | Secondary close does not stop the main scenario; pre-armed modal accept/cancel and capture finish with the correct owner/session and exactly one terminal dialog result | 3 | [Design intent: B-761] |
| AC-6 | Behavioral | Successful capture has positive dimensions and exactly `width * height * 4` bytes; widget/region bounds and scale metadata reproduce the intended owned crop | 3 | [Design intent: B-757-B-760] |
| AC-7 | Edge case | Unsupported operation returns `UnsupportedWidget` before side effects; invalid bounds and permission/OS failures return explicit errors, never a placeholder image or panic | 3 | [Validated: B-754 error requirement; Design intent: mappings below] |
| AC-8 | Negative | Enabling only `e2e` starts no listener, automates no foreign process and writes no artifact unless explicitly requested/configured | 3 | [Design intent: B-755/B-762] |
| AC-9 | Dependency | Each advertised native capability has a host runtime fixture; absent permission/display or an unsupported required step is reported as refusal/skip, not pass | 3 | [Design intent: B-758-B-766] |

Complexity: nine criteria; backend fixture details belong to their child rows.
**B-754 definition of done:** design, ADR and roadmap saved; book/mojibake checks,
local links and diff whitespace pass. **Epic definition of done:** all child
criteria plus backend evidence and B-767 publication, not documentation alone.

## 4. Context and Decisions

### Executor Profile

Child executors are Rust engineers or unattended agents with no assumed native
automation context. Current source references below are evidence as of
2026-10-03 and must be re-read before implementation. Maintainers approve
contract changes through the backlog/ADR; no synchronous user consultation is
required for the documented capability gates.

### Glossary

| Term | Meaning |
|---|---|
| Session | One Driver owning one Ui/backend; identity cannot cross sessions |
| Element | Session-bound widget identity, not a native pointer or long-lived borrow |
| Surface | Registered top-level window or transient owned native dialog |
| SemanticNative | Native control action/input path, not necessarily hardware pointer/key injection |
| Simulated | Mock fixture/model-backed action or capture; never native evidence |
| HardwareNative | Explicit optional OS input path, with focus and permission prerequisites |
| Label | Effective accessible name, not tooltip or arbitrary descendant text |

### Decisions Already Made

| Decision | Reason and evidence |
|---|---|
| Feature name `e2e`; Mock remains usable without a native feature | [Validated: B-754; current default features are empty in Cargo.toml] |
| In-process ownership and operation-specific Capability enum | [Design intent: avoid unsafe cross-thread widget handles and optimistic backend-wide booleans] |
| Preserve application handler and one event consumer | [Design intent: normal events must exercise the application, not be swallowed by tests] |
| Use current GuiError vocabulary for initial implementation | [Validated: crates/native-gui-core/src/error.rs; Design intent: no assumed future timeout/parameter variants] |

### Existing Evidence and Missing Prerequisites

| Surface | Current capability, not future intent | Gap and implementation owner |
|---|---|---|
| [Backend and Ui](../../crates/native-gui-core/src/ui.rs) | `activate`, setters, focus, row scroll, event poll/wait and dispatch exist | No portable general automation/capture methods; B-756/B-757 |
| [WidgetSpec and WidgetId](../../crates/native-gui-core/src/widgets.rs) | `WidgetId(pub u64)` allocated per Ui; text, kind, parent, enabled/checked/selection and accessibility metadata | No general widget name/test-id field; B-755 registry below |
| [Ui lookup](../../crates/native-gui-core/src/ui.rs) | `widget(id)` and count are public; widget map/child index are private; multiple layout roots exist | Complete locator/window enumeration needs a feature-local shared-model view, not integer probing; B-755 |
| [AccessibilitySpec](../../crates/native-gui-core/src/access.rs) | Role derived from kind; optional accessible `name` and `description`; no `label` field | Role+label queries use effective name, not a presumed native AX tree; B-755/B-761 |
| [UiEvent](../../crates/native-gui-core/src/events.rs) | Click, text, toggle, selection, keyboard, pointer, drag, close and dialog result vocabulary exists | Event presence does not prove portable synthesis or automatic WidgetSpec readback; B-755/B-756 |
| [UiProxy](../../crates/native-gui-core/src/async_ui.rs) | Bounded Send command channel; commands apply only on UI-thread drain | Not a sendable driver or general action RPC; no modal progress guarantee; B-762 |
| [MockBackend](../../crates/native-gui-mock/src/lib.rs) | `push_event`, activation, color/font result injection, scripted modal frames | Not a full click/type/key/drag driver or dialog screenshot renderer; B-755/B-757/B-761 |
| [GTK backend](../../crates/native-gui-gtk/src/lib.rs) | Poll drives GLib context; confirm uses async AlertDialog `choose`; wake hook exists | General automation and owned dialog capture unverified; B-756/B-758/B-761 |
| [Win32 backend](../../crates/native-gui-win32/src/lib.rs) | Confirm calls blocking MessageBoxW; `capture_client_rgba` is a private test helper with assertions | Must not expose test helper unchanged as a production capture API; B-759/B-761 |
| [Cocoa backend](../../crates/native-gui-cocoa/src/lib.rs) | Poll pumps native events; confirm uses blocking NSAlert `runModal`; wake hook exists | Main-thread modal progress and generalized native capture need Mac evidence; B-760/B-761 |
| [Existing screen-capture ADR](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-screen-capture-contract.md) | CAP-026 defines a broader proposed capture design | Not implemented evidence; desktop targets and an `InvalidParameter` variant cannot be assumed here; B-757 reconciliation |

### Dependencies

All E2E implementation children are gated by B-754; the
[roadmap](../roadmaps/product-improvements-roadmap.md#m19-native-end-to-end-automation)
records their additional order. Native-host/display/permission dependencies
block native acceptance, not this document. Owners are the respective child
claimants, with maintainers resolving contract deviations.

### Constraints

**[Validated: current architecture]** Ui/backend mutations stay on their owner
thread; GTK context and AppKit must remain on the process main thread in native
scenarios. Generic `Backend` does not grant Send/Sync safety. Do not infer a
driver guarantee from Mock being usable headlessly or from sendable UiProxy.

**[Validated: user scope]** Only the design, dedicated ADR, roadmap and B-754
claim/result may change in this row. Runtime, central publication and book work
belong to later children.

### Stakeholders

Maintainers own normative decisions; child claimants own implementation and
host evidence; B-767 owns adoption/public claims. These role assignments are
**[Design intent]**, not invented named approvers or external dependencies.

## 5. Failure Conditions

| ID | Type | Assumption at risk / deviation signal | Action | Severity |
|---|---|---|---|---|
| FC-1 | Data model | Enumeration misses unattached/secondary widgets, or IDs/test-ids cross sessions | STOP B-755 acceptance; correct registry and identity fixtures before native work | Major |
| FC-2 | Integration | An advertised native action emits no real control event, or reads only an outdated shared spec | Refuse capability; backend claimant supplies native readback/event evidence before advertising it | Major |
| FC-3 | Workflow | Native activation enters a blocking modal without an armed executor, or event draining exceeds deadline | STOP the scenario via harness watchdog; B-761/B-762 must add tested scheduling, not cross-thread Ui access | Critical |
| FC-4 | Authorization | Capture/input denied, target belongs to another process, or artifact escapes configured root | Return explicit error; never elevate, broaden capture, or silently fall back | Critical |

All four conditions are typed and actionable (failure-condition score 2).
Worst misinterpretation test: injecting `Clicked` alone into a native lane,
returning a Mock raster as a native screenshot, or accepting the wrong modal
all fail AC-3, AC-6 or AC-5 respectively.

## 6. Ambiguity Audit

| Type | Question | Resolution | Confidence |
|---|---|---|---|
| Definition | Is name a test-id or accessible name? | Separate namespaces and effective accessibility fallback below | H |
| Behavior | Can an Element borrow Ui while a wait pumps it? | Detached identity handle; each operation takes the owning driver | H |
| Precedence | Does unsupported become a timed retry? | Capability refusal is immediate; only readiness conditions retry | H |
| Temporal | Can timeout interrupt arbitrary modal/callback code? | No; native scheduler plus process watchdog required | H |
| Ownership | Who proves platform mechanisms? | Native child owner before capability acceptance; maintainers resolve revisions | H |

Zero-Question Score: **0 unassigned questions** for the contract; mechanism
choices are deliberately child-gated, not treated as implemented.

## 7. Implementation Guidance

### Proposed API and Ownership

**[Design intent]** Public names live under `native_gui::e2e` with opt-in `e2e`.
No backend dependency or listener is enabled merely by this feature. Backend
selection composes with the existing platform feature. B-756 adds
`Backend::e2e_capability`, separate action/readback hooks and explicit
unsupported defaults. Native operations never fall back to shared setters
or injected events. The initial GTK adapters report `SemanticNative`, not
`HardwareNative`; Win32 currently maps only button activation. Every other
operation stays unsupported until its adapter and native evidence land.

The API sketch below is the target contract; only the Mock core listed in the
status note above is implemented so far. Type names below are proposed unless
listed in section 4:

```text
Driver<B, H>::new(ui: Ui<B>, handler: H, options: DriverOptions) -> GuiResult<Driver>
  H: FnMut(&mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>
Driver::find(&Locator) -> GuiResult<Option<Element>>
Driver::find_all(&Locator) -> GuiResult<Vec<Element>>
Driver::expect_one(&Locator) -> GuiResult<Element>
Driver::wait_for(&Locator, WaitOptions) -> GuiResult<Element>
Driver::bind_name(WidgetId, &str) / bind_test_id(WidgetId, &str) -> GuiResult<()>
Driver::capability(target, operation: Operation) -> GuiResult<Capability>
Driver::wait_until(WaitOptions, predicate) -> GuiResult<()>
  predicate: FnMut(&mut Driver) -> GuiResult<bool>
Driver::windows() -> GuiResult<Vec<WindowHandle>>
Driver::wait_for_dialog(DialogLocator, WaitOptions) -> GuiResult<DialogHandle>
Driver::arm_dialog(DialogPlan) -> GuiResult<PlanHandle>
Driver::screenshot(CaptureTarget, CaptureOptions) -> GuiResult<Capture>
Element::{click, type_text, press, select, check, set_value, scroll, drag_to, close}
  (&mut Driver, action arguments) -> GuiResult<()>
Element::{text, is_enabled, is_visible}(&mut Driver) -> GuiResult<value>
Element::screenshot(&mut Driver, CaptureOptions) -> GuiResult<Capture>
Capture::{rgba, dimensions, metadata}; Capture::save_png(path) -> GuiResult<()>
```

Driver owns Ui and one application handler (closure can capture app state).
No second runner consumes events. Borrowed native pointers never escape.
Element carries session identity and WidgetId, validated on every access;
it is non-Send/non-Sync and does not borrow Driver across calls. Removal
invalidates handles; recreation never retargets an old handle. Queries can
re-resolve a Locator during waits but cannot substitute a new widget for an
already resolved Element. Expose only controlled Ui access between steps,
not a second mutable borrow or reentrant event runner.

### Locators

**[Design intent]** Query the owning Ui's shared widget graph, not native object
addresses or a guessed `1..widget_count` ID range. B-755 supplies complete
feature-local enumeration of all live specs, including unattached widgets.

| Strategy | Defined match |
|---|---|
| `Locator::id(WidgetId)` | Exact ID in this session |
| `Locator::name("save")` | Explicit automation name registered by `bind_name` |
| `Locator::test_id("save-button")` | Separate explicit test-id registered by `bind_test_id` |
| `Locator::role(AccessibleRole, label)` | Stored role plus effective label: `AccessibilitySpec.name`, otherwise `WidgetSpec.text`, otherwise empty |
| `Locator::kind(WidgetKind)` | Exact shared kind, independent of platform native class |
| `Locator::text(value)` | Exact current text projection; never tooltip, substring or guessed descendant label |
| `locator.child_of(parent)` | Immediate parent matches the parent locator |
| `locator.descendant_of(ancestor)` | Any ancestor matches; repeated `child_of` expresses an exact parent chain |
| `locator.in_window(window)` | Restricted to the selected root and its descendants |

String matching is exact, case-sensitive Unicode equality with no implicit
normalization or localization. No regex/CSS/XPath language is required.
Duplicate role/text/kind matches are valid; name/test-id registration rejects
duplicates within its session namespace. IDs from a declarative builder may be
explicitly registered; a Rust variable name is not automatically runtime
metadata. Registry bindings disappear when their widget is removed.

`find` returns None only for zero matches, errors for ambiguity; `find_all`
returns all matches sorted by WidgetId, never HashMap iteration order.
`expect_one` requires exactly one. Hidden widgets remain discoverable for
assertions; action readiness is separate. Parent traversal must detect
cycles/inconsistent edges and error rather than hang.
`wait_for` retries zero matches within its deadline, returns the one live
Element, and fails immediately on ambiguity. Immediate queries do not wait.

Shared metadata supplies locator discovery; observations of editable native
text/selection require backend readback or a tested driver event projection.
Do not assume the event dispatcher synchronizes every WidgetSpec field.
When observation is unavailable, refuse its capability rather than reading
stale model state as native truth. Querying metadata is not evidence of an
OS accessibility bridge.

### Actions and Application Events

**[Design intent]** Default native actions exercise native control semantics;
Mock simulates the same documented application result. Never silently replace
native actions with `Ui::set_*`. SemanticNative is distinct from HardwareNative;
requesting hardware fidelity on a semantic-only backend is unsupported.

| Action | Contract and required readiness |
|---|---|
| `click()` | Activate one supported control, visible/enabled and actionable; observe normal Clicked/LinkActivated/etc. for its kind |
| `type_text(text)` | Insert committed Unicode at current selection/caret in editable focused control; not replace-all or IME synthesis |
| `press(chord)` | Focus target; press/release explicit keys/modifiers as one stroke; preserve existing shortcut/text ordering, release modifiers on failure |
| `select(selection)` | Typed index, index set or keyed-row selection appropriate to control; duplicate labels never choose implicitly |
| `check(bool)` | Checkbox desired state, idempotent; already-correct state produces no extra toggle; radio clearing is unsupported unless separately defined |
| `set_value(i32)` | Supported numeric control, validate its range before action; observe user-like ValueChanged, not only a setter echo |
| `scroll(delta)` | Logical pixel delta on a supported scrollable target; row scrolling is a distinct typed selection/scroll target, not arbitrary wheel emulation |
| `drag_to(target, options)` | Both ends owned and live, bounded logical coordinates/gesture; preserve applicable drag/drop events; never arbitrary OS file drop |
| `close()` | Native close request for window/dialog; respect close guard and CloseRequested, do not force `remove` or kill process |

Text/password readback must obey redaction policy. `is_visible` distinguishes
shared effective visibility from native mapped/actionable visibility: current
Ui visibility alone does not prove a widget is shown, unobscured or laid out.
Ancestor enabled state, focus, native allocation and target-modal eligibility
are checked when relevant. Assertions such as `expect_text` use the same bounded
wait and observation contract; action success means dispatch completion, not
that application-specific async work has completed.

Observe through the normal Ui pre-dispatch/registered callbacks/app handler,
in FIFO order; driver diagnostics tap without consuming events. No event
fabrication for native lanes, duplicate setter echoes, or recursive dispatcher.
A guarded close can complete its request while leaving the window open; use an
explicit wait for disappearance when that is the scenario's required result.

### Bounded Waits, Auto-wait and Threading

**[Design intent]** `WaitOptions` has finite timeout and positive poll interval;
defaults are 5 seconds and 10 milliseconds. Zero timeout evaluates once; zero
poll, overflowed durations and negative/invalid geometry error explicitly.
One monotonic deadline covers readiness, action and dispatch; nested waits
consume remaining time rather than restarting the clock.

`wait_until` evaluates immediately, pumps a bounded event/native-work slice,
then reevaluates until true or expired. Cap each driver slice at 64 dispatched
events and 5 ms elapsed, checking the deadline between events. Keep undispatched
events queued. Existing `dispatch_events[_with]` drains until empty and native
poll implementations can drain native queues, so simply calling them in a
timeout loop does NOT prove a bound. B-755/B-756/B-762 must supply or verify a
bounded pump before AC-4 is claimed. Never use unbounded `wait_event` to wait
for a test predicate, nor sleep through GLib/AppKit service opportunities.

`wait_for` retries absent locators; Element action auto-wait retries readiness
(visible, enabled, focused as needed,
nonzero native bounds and not blocked by another modal). Ambiguity, stale
resolved handles, invalid arguments, permission failures and unsupported
capabilities fail immediately. Do not replay an action after side effects or
timeout: report uncertain completion, avoiding duplicate clicks/submissions.
Predicate errors propagate. Predicates may observe/pump but must not recursively
wait or issue actions; application callbacks must return, not run tests inline.
Validate identity, argument shape and operation capability before readiness
waiting or input side effects. If the app handler returns LoopFlow::Exit,
stop the scenario's event runner; subsequent steps error explicitly instead
of continuing without an application handler.

GTK scenarios initialize and service GLib on the process main thread; Cocoa
scenarios initialize/pump AppKit on the process main thread. Win32 remains on
its UI-owning thread with the message pump active. Parallel native cases run
in isolated processes, not Rust test-worker threads sharing the UI context.
UiProxy permits worker computation plus bounded commands, not moving Driver
or pumping native controls off-thread. Current GTK/Cocoa wake hooks exist,
but a wake marker alone does not guarantee progress inside a modal loop.

Timeouts cannot preempt an arbitrary blocking callback or OS modal call.
B-762 must provide a separate process watchdog (default 30 seconds per scenario,
explicit configurable finite budget), terminate only the scenario process,
and report the stuck step. A timed-out native action is failure, not an
automatic retry or successful cancellation.

### Explicit Capability and Error Mapping

Proposed `Capability` enum: **[Design intent]**

```text
Supported { mode: Simulated | SemanticNative | HardwareNative }
Unsupported { reason: owned string }
```

`Operation` distinguishes every action, readback, capture target/fidelity and
dialog operation. A query is per target/backend/host, returning
`GuiResult<Capability>`; unknown IDs/query failure are errors, not Unsupported.
This is separate from existing GPU/display/keyboard capabilities.

| Condition | GuiResult behavior |
|---|---|
| Unsupported action, widget/target or requested fidelity | `GuiError::UnsupportedWidget("e2e.<operation>")`, stable static operation name; query retains detailed reason |
| Widget removed/nonexistent | `GuiError::WidgetNotFound(id.0)` |
| Foreign session, ambiguous match, invalid argument, timeout | `GuiError::Backend` with stable `e2e.session`, `e2e.ambiguous`, `e2e.invalid_argument`, `e2e.timeout` prefix and bounded context |
| OS/permission/encoding/file-write failure | Explicit `GuiError::Backend` with operation and source diagnostic; retain underlying `ResourceExhausted` when known |
| Existing non-E2E capability calls | Preserve their existing `UnsupportedCapability`/other errors; do not rewrite unrelated APIs |

The backlog specifically requires `UnsupportedWidget` for unsupported E2E
actions; existing GuiError also contains `UnsupportedCapability`. This scoped
mapping reconciles the two without pretending a Timeout, PermissionDenied or
InvalidParameter variant already exists. No panic, silent cancel, zero-filled
successful capture or setter-shaped fallback is acceptable.

Future evidence matrix, not a current support matrix:

| Operation | Mock intended mode | GTK / Win32 / Cocoa intended boundary | Gate |
|---|---|---|---|
| Shared graph locators | Simulated | Shared model discovery; owned native dialogs need adapters | B-755/B-761 |
| Click/type/key/select/check/value | Simulated | SemanticNative where control mapping is demonstrated; hardware input separately queried | B-756/B-760 |
| Scroll/drag/close | Simulated | Operation/kind-specific refusal until native event fixtures pass | B-756/B-760 |
| Window/widget capture | Synthetic layout raster | Native rendered pixels, scope/DPI/fidelity-specific | B-757-B-760 |
| Dialog observe/respond/capture | Explicit fixture | Async GTK or tested nested-modal executor on Win32/Cocoa | B-761 plus capture lanes |
| Desktop capture or foreign process | Unsupported | Unsupported in this E2E contract | Outside scope |

None of these E2E capability rows is currently implemented by this document.
Unsupported required steps fail; optional skips require an explicit scenario
declaration and reason. Reports cannot count skipped steps as passes.

### Dialogs and Secondary Windows

**[Design intent]** `windows()` enumerates all registered live top-level windows,
not just a last-window pointer or one layout root. WindowHandle for custom
secondary windows resolves to WidgetId. Native dialog controls often have no
WidgetId: DialogHandle uses a separate session-scoped transient identity with
owner window, kind, title/effective accessible label and generation. Never mint
fake WidgetIds or assume `DialogResponse.token` is a widget identity.

`DialogLocator` matches kind, owner and optional exact title/label/token when
known. `DialogHandle::{accept,cancel,fill,choose_file,screenshot}` is individually
capability-gated: alerts do not acquire fictional text fields, font/color/file
pickers need their own typed field/value adapters. File choice uses a test
fixture path, not unrestricted filesystem traversal. Cancel maps to the
existing cancellation result of that dialog kind; exactly one terminal result
must reach the application.

Custom dialogs built from registered windows/controls use ordinary locators,
layout roots and Element actions. Native alert/file/color/font surfaces require
owned native discovery and adapters; system permission prompts or foreign
portal windows are not automatically controllable. Refuse when ownership cannot
be established. Closing a secondary surface cannot end the whole driver merely
because `run_until_closed` would stop on any WindowClosed.

Blocking-modal sequence:

1. Register a finite `DialogPlan` BEFORE the triggering action: owner, expected
   kind/title, deadline, optional owned capture and explicit response.
2. Native adapter arms servicing in the UI thread's modal-capable native loop;
   at most one matching dialog consumes the plan. Ambiguity is failure.
3. Activate the control/app handler that opens the dialog. The adapter locates,
   optionally captures BEFORE responding, and applies the one-shot response.
4. After the native call returns, normal Ui dispatch delivers the dialog result;
   expire/disarm the plan and invalidate the transient handle.

A plain `click(); wait_for_dialog()` works only with a nonblocking dialog path.
Win32 MessageBox/common-dialog calls and Cocoa `runModal` cannot use that
sequence. Ui's confirm token is returned AFTER the backend call; do not require
it to pre-arm a blocking dialog. Match by owner/kind/title and correlate the
token once the application receives it. Existing API ownership selection may
be ambiguous with multiple windows; B-761 must expose/verify actual ownership
or refuse, not guess.

B-761 evaluates UI-thread modal hooks/timers or asynchronous adapters. Such
callbacks may perform bounded native adapter work but cannot reborrow Ui or
invoke the application handler while it is already borrowed. No general
reentrant Driver closure is promised. Mock scripts verify the sequence and
result correlation, not OS modal scheduling. Until a modal executor exists,
refuse known modal-producing E2E actions; unknown app callbacks that block are
bounded only by the harness watchdog, not a claimed safe auto-wait.

### Capture Contract and CAP-026 Reconciliation

**[Design intent]** `CaptureTarget` distinguishes `Window(WindowHandle)`,
`Widget(Element)`, `Dialog(DialogHandle)` and `Region { surface, logical_rect }`.
Region is relative to an explicitly owned window/dialog client surface, not a
desktop rectangle. Default capture is client/content only, no cursor or frame.
Decoration/frame-inclusive capture is a separate capability and cannot
silently fall back to client-only pixels.

Capture is an immutable owned image: positive physical pixel width/height,
top-down tightly packed RGBA8 bytes, straight alpha (convert premultiplied
native buffers), sRGB output, scale factor, logical origin/bounds, target
identity, backend and Simulated/native provenance. Convert crop starts with
floor and ends with ceil at the recorded positive scale; reject empty/outside
regions, arithmetic overflow and unknown scale rather than fabricating bounds.
Check length/allocation limits before returning bytes.

Capture only after bounded layout/native service, with no concurrent event
drain during pixel acquisition; do not claim that immutable Ui borrowing alone
settles native rendering. Hidden/unmapped/occluded surfaces are supported only
where the backend demonstrates the requested fidelity. Blank or unavailable
pixels must not produce a successful placeholder.

Mock B-757 proposes deterministic layout/text wireframes, not native rendering
and not a cross-platform visual oracle. Native B-758/B-759/B-760 evaluate their
own rendering substrates, HiDPI and permission behavior; this contract does
not mandate speculative GTK snapshot, PrintWindow or AppKit APIs as proven
solutions. Win32's test-only capture helper must acquire typed errors and
resource cleanup rather than exporting its assertions.

CAP-026 remains the broader screen-capture proposal. B-757 must share validated
image conversion/types where feasible, or document a namespace/adapter; it must
not assume CAP-026's proposed Ui API, error variants, checkerboard renderer or
desktop permission mechanisms have landed. E2E's owned Region/Dialog and Mock
wireframe requirements are explicit additions, not a rewrite of that ADR.
PNG encoding/save is future optional E2E infrastructure; a requested write
failure is an error, not a capture success.

### TUI Backend Lane

**[Design intent]** `native-gui-tui` (B-1183) is a headless, in-process
cell-grid backend. It gives E2E a deterministic lane that needs no display
server, Xvfb, PTY, browser, or compositor, so the full driver contract can run
on any host in CI. It is **not** a native-fidelity lane: every action reports
`Simulated`, every capture is a synthetic raster, and none of its evidence
substitutes for GTK, Win32 or Cocoa claims.

The screenshot contract that owns lane ids, output paths and gallery status is
the B-1182 design (`docs/design/tui-and-wasm-screenshot-contract.md`, in
progress). This section owns only the
scenario-driver semantics, capability/refusal mapping and the contract suite;
the headless gallery runner (B-1188) shares the same backend, settle helper and
raster function but not the control path.

#### Backend and frame model

| Concern | Design |
|---|---|
| Type | `TuiBackend` implements `Backend + TextMeasure`; `NativeHandle = ()`; `backend_name() == "tui"` |
| Surface | One styled cell grid per backend, `cols x rows` cells, with a bounded scrollback-free window |
| Metrics | Fixed 8x16 px cell, built-in 8x8 bitmap glyphs, no font discovery, no DPI scaling (`widget_scale_factor` = 1.0) |
| Layout | `TextMeasure::measure_text` returns cell-quantized natural sizes; the harness calls `set_layout_root` then `compute_layout(window, cols*8, rows*16)` |
| Geometry | `set_size`/`set_position` store integer pixel rects; the renderer maps them onto the cell grid with floor origin and ceil extent |
| Time | Virtual clock; timers and motion tick only when the scenario pumps them, so screenshots and event sequences are reproducible |
| Threads | None owned by the backend; the event queue is an in-process `VecDeque`, and `wake_handle` follows the shared wake contract for the optional terminal loop |

The backend has two modes that share one frame model. **Headless** is the
default and the only mode the E2E harness and gallery runner use: no TTY is
opened, no ANSI is written, and the frame exists only as a cell grid plus RGBA
snapshot. **Interactive terminal** is an optional feature for humans; it writes
the settled grid to a TTY and reads keys back into the same event queue. CI
never enables it, and no E2E assertion may depend on terminal output.

The backend must not silently accept a kind it cannot draw. `create_widget`
returns `UnsupportedWidget` for unmapped kinds until B-1184 lands the mapping,
and the widget then fails the same way on every operation rather than becoming
an empty rectangle.

#### Driver semantics

`Driver<TuiBackend, H>` is constructed exactly like the GTK and Win32 fixtures:
one `Ui`, one application handler, no second runner. `ScenarioRegistry` remains
Mock-only and is not generalized for this lane; the TUI suite uses `Driver`
directly, matching the existing native-backend pattern.

Locators are unchanged because they read the shared `Ui` widget graph. The
backend supplies observations only where a real control has state:

| Operation | TUI behaviour | Mode |
|---|---|---|
| Click | `e2e_click` queues exactly one `Clicked` (or `LinkActivated`/`Activated` for the documented kind) and does not mutate the shared spec itself | `Simulated` |
| TypeText | `e2e_type_text` inserts committed Unicode at the current selection, updates the backend text, and queues one `TextChanged` | `Simulated` |
| Check | `e2e_check` sets the backend checked state and queues `Toggled` only when the state changes | `Simulated` |
| Text / Checked | `e2e_text` / `e2e_checked` read the backend's authoritative value, not only `WidgetSpec` | `Simulated` |
| Select / SetValue | Queue the documented `SelectionChanged` / `ValueChanged` after validating the index or range | `Simulated` |
| Close | Queue `CloseRequested`; a registered close guard is honoured and the surface is not force-removed | `Simulated` |
| Screenshot | `capture_window_rgba` / `capture_widget_rgba` return the raster described below | `Simulated` |
| Press / Scroll / DragTo | Refuse with `UnsupportedWidget("e2e.<operation>")` until a key/pointer adapter and fixtures exist | `Unsupported` |

`e2e_capability` must agree with the action table per kind and per operation:
a hidden or disabled widget is a readiness failure, not a capability downgrade,
and a refused action must leave both the backend record and `WidgetSpec`
byte-identical. Readback and event projection stay separate; the fact that a
`TextChanged` event updated `WidgetSpec::text` is not evidence that a terminal
user typed into the cell grid.

#### Settle contract

The TUI lane is synchronous, so "settled" has a narrower meaning than on a
native compositor. A frame is settled when all three hold:

1. every queued application and backend event has been dispatched to empty;
2. layout has no pending invalidation (`Ui::has_dirty_layout() == false`) and
   the last render pass observed the same frame sequence as the previous one;
3. at most the configured event/render budget was consumed.

Proposed backend surface (names are design intent):

```text
TuiBackend::render(&mut self) -> &CellGrid
TuiBackend::snapshot_rgba(&self) -> (u32, u32, Vec<u8>)
TuiBackend::frame_seq(&self) -> u64
TuiBackend::mark_settled(&mut self)
TuiBackend::is_settled(&self) -> bool
```

Settling needs both the `Ui` and the application handler, so it is a harness
function rather than a method on the backend:

```text
native_gui_tui::e2e::settle<H>(
    ui: &mut Ui<TuiBackend>,
    handler: &mut H,
    budget: SettleBudget,
) -> GuiResult<SettleReport>
where H: FnMut(&mut Ui<TuiBackend>, UiEvent) -> GuiResult<LoopFlow>
```

`settle` loops `Ui::poll_event` plus the handler, flushes layout, renders until
the queue is empty and the frame sequence stabilises, then calls
`mark_settled`. The default budget is 64 events, 8 render passes and a 1000 ms
safety bound; exhausting it returns
`GuiError::Backend("e2e.timeout: tui settle ...")`, never a blank or partial
frame. The gallery runner (B-1188) and the contract suite both call this one
function and assert `is_settled()` before observing pixels, so they cannot
disagree about readiness or grow private readiness loops.

This marker is the TUI analogue of the web harness's `__nativeGuiSettled`
signal. Neither signal means "native paint complete"; both mean only that the
owning harness has finished its own deterministic work.

#### Capture contract

`capture_window_rgba(window, include_decorations = false)` returns
`(cols*8, rows*16, RGBA8)` from the last settled frame. It returns positive
dimensions, exactly `width * height * 4` bytes, straight alpha and a
row-major top-down layout; two captures of the same settled UI are
byte-identical. `include_decorations = true` is refused on this lane because a
terminal has no window frame. `capture_widget_rgba` crops the stored widget
rect, clamped to the window; a removed or unmapped widget returns
`WidgetNotFound` or `UnsupportedWidget`, never a zero-filled image.

PNG encoding stays outside the dependency-free TUI crate: the runner passes the
RGBA tuple to the existing `CaptureImage::save_png` path and writes only the
output path it was given. Capture provenance is recorded as synthetic cell-grid
raster in the manifest/gallery; a TUI cell must never be labelled or compared
as native GTK, Win32 or Cocoa rendering.

#### Headless gallery runner flow (B-1188)

The capture lane and the scenario lane share the backend, the `settle` function
and `snapshot_rgba`; only the control path differs.

1. `scripts/capture_tui_screenshots.sh` (B-1190) reads the manifest ids and
   categories and builds `native-gui-examples` once with `--features
   tui-backend`.
2. For each id it runs the example binary with a capture path and a fixed
   viewport (for example `100x30` cells, 800x480 px), plus the existing
   autoclose bound so no run can hang.
3. The TUI branch of `platform_backend::run_event_loop` calls `settle`, asserts
   `is_settled()`, calls `capture_window_rgba`, saves the PNG through
   `CaptureImage::save_png`, and returns without opening a terminal.
4. The script checks the PNG signature, positive dimensions and a non-trivial
   byte size, then writes the category directory the B-1182 contract names.
5. The gallery generator records the lane as TUI/synthetic; a missing or blank
   image is a failure, not a capture.

Whether B-1188 implements this as an env-triggered example branch or as a
standalone binary that calls a shared example builder, it must use the same
`settle` and raster seam. The lane never parses ANSI output, never grabs a live
terminal and never requires `script`, `tmux` or a PTY.

#### Degradation and refusal mapping

Degradation is per operation, not per widget. A widget may render honestly in
the cell grid while an operation on it is refused.

| Capability | TUI treatment | Evidence rule |
|---|---|---|
| Text, choice, range, data, shell, pickers, collections | Render mapped controls once B-1184 lands; unmapped kinds return `UnsupportedWidget` | A rendered cell is evidence of layout only |
| `VulkanCanvas`, `MetalCanvas` | No surface; GPU actions and handles refuse with `UnsupportedWidget` | Draw a labeled placeholder naming the capability and the TUI lane; never draw a fake cube or claim GPU pixels |
| Tray icon and tray menus | No terminal equivalent; lifecycle calls refuse | Demo captures may show a labeled degradation frame; tray behaviour is not claimed |
| `FileChooserDialog`, `FontDialog`, `ColorDialog`, `AlertDialog` | No OS sheet; the in-process model may still be inspected, and a documented model event can be simulated | OS-dialog actions refuse; simulated responses are `Simulated`, never `SemanticNative` |
| Window menus, decorations, min/max size, DPI, IME, clipboard, accessibility bridge | Not represented | Each operation refuses individually; menus remain drivable through the shared `MenuItemSelected` model event |
| Timers, motion, background tasks | Virtual time only | A scenario must pump them explicitly; real elapsed time is never used for an assertion |

Placeholder text must name both the missing capability and the lane, and a
gallery cell counts as captured only when that label is visible. A blank frame,
a zero-length buffer or a placeholder that hides which capability is missing is
a harness error, not a degradation.

#### Future suite: `crates/native-gui/tests/tui_contracts.rs`

The facade gains `tui = ["dep:native-gui-tui"]` and
`tui-backend = ["tui", "e2e"]`, mirroring `gtk-backend`. The test target
declares `required-features = ["tui-backend"]` so a missing feature fails
loudly instead of reporting `running 0 tests; ok` (the B-899/B-900/B-910
class). The TUI crate itself stays dependency-free and has no default backend
selection.

Acceptance cases for the first suite:

| Case | Assertion |
|---|---|
| Lifecycle | Create, attach, show, layout and removal keep the shared tree and geometry consistent |
| Actions | Click, type and check each deliver exactly one documented application event and update the observable state once |
| Readback | `e2e_text` / `e2e_checked` agree with the backend value and the projected `WidgetSpec` after dispatch |
| Capability honesty | `e2e_capability` matches every supported and refused operation; refused actions are transactional |
| Capture | `capture_window_rgba` is non-empty, `w*h*4`, deterministic across two settled captures, and crop bounds are clamped |
| Stale handles | Removed widgets and foreign sessions return `WidgetNotFound`; a recreated widget never retargets an old element |
| Artifacts | A failing scenario writes screenshot, widget tree and event log below the configured harness root, with sanitised names |
| Settle failure | An exhausted settle budget returns a typed timeout and no image |
| No terminal requirement | The whole suite runs headless with no `DISPLAY`, PTY or browser and passes on every host |

The suite is a portability lane, not a platform cell: it runs on the default
Mock cells everywhere and does not replace the GTK, Win32 or Cocoa native
contracts. It also gives the gallery runner (B-1188) a tested settle and raster
seam, so a capture bug is isolated from a driver bug.

If B-1182 selects a different settle surface, `TuiBackend::settle` is the single
seam the runner and suite adapt; neither may grow its own private readiness
loop.

### Security Boundaries and Non-goals

**[Design intent]** In-process scenarios are trusted application code, not a
sandbox. The library limits automation/capture to the active session's owned
surfaces. Global input, when separately supported, must verify foreground
ownership immediately before dispatch and stop on focus change; never send
keys to whichever application happens to be focused.

No network listener, subprocess/shell command, remote eval or credential
access is enabled by `e2e`. B-765 is separate, requires explicit opt-in,
transport authentication and security review before delivery. Never request
elevated permissions or bypass OS capture/accessibility consent.

Artifacts default to in-memory Capture only. Explicit harness failure-artifact
policy writes below a configured root (proposed `target/native-gui-e2e/<session>/`),
sanitizes names, rejects absolute/traversal escapes and symlink escapes, and
does not silently overwrite baselines. Report write/capture errors separately
without hiding the original failed step. Bound log/tree/image sizes.

Password/secret text must be redacted in locators' diagnostics, event logs
and tree dumps. Screenshots may reveal user data; require explicit artifact
consent/configuration and masks or disable capture for secret surfaces.
Do not claim that redacting text logs sanitizes pixels. Fixtures use temporary
directories and disposable data; choosing/deleting real user files is not a
default test action. Permission dialogs and external links are not click-through
conveniences. B-763 baseline masks/tolerances never justify a fabricated native
success.

### Known Risks and Checkpoints

| Risk | Likelihood / impact | Gate |
|---|---|---|
| Modal callback cannot safely borrow driver | H / H | B-761 native executor plus B-762 watchdog before modal support |
| Poll native queue is unbounded under input flood | M / H | B-755/B-756 bounded-pump fixture before AC-4 |
| Native surface capture differs by compositor/permission | H / M | Per-host B-758-B-760 capability fixture, no universal capture claim |

Milestones and dependency order are in M19; no delivery dates or effort
guarantees are inferred from the API sketch.

## Open Tensions

- **Bounded waits versus synchronous modal calls:** step timeout cannot interrupt
  MessageBoxW/runModal or arbitrary app code. Resolution is pre-armed native
  servicing plus process watchdog, not a Send Driver. Owner: B-761/B-762
  claimants and maintainers; deadline: before advertising modal support.
- **CAP-026 proposed capture versus E2E capture:** shared naming is not shared
  implementation. Owner: B-757 claimant; deadline: before capture API lands.
  Resolve types/adapters without adding desktop access to E2E.
- **All-backend goal versus evidence limits:** identical scenario syntax can
  include explicitly unsupported operations. Owner: native child claimants;
  deadline: before per-backend support publication in B-767.

## Assumption Registry

| ID | Assumption | Section | Confidence / annotation | Invalidation |
|---|---|---|---|---|
| A-1 | Complete feature-local graph enumeration can reuse Ui's authoritative map | Locators | H; [Assumed: verify by B-755 before locator acceptance] | Missing transient/unregistered widgets treated as regular Elements |
| A-2 | A UI-thread modal executor can service at least one owned dialog family on each native lane | Dialogs | M; [Assumed: verify by B-761 before any modal capability is advertised] | Requires reentrant mutable Ui borrow or unavailable ownership |
| A-3 | Requested native pixel fidelity can be captured on some host configurations | Capture | H; [Assumed: verify by B-758-B-760 before each capture capability is advertised] | Native surface is blank/unreadable without broader desktop access |
| A-4 | A headless cell grid can settle deterministically without a TTY or compositor | TUI Backend Lane | H; [Assumed: verify by B-1183/B-1188 before the capture lane is advertised] | Event queue or virtual timers cannot reach a stable frame within the budget |

No assumption grants support; failure leaves the specific capability unsupported.

## Adversarial Self-Critique

1. **Metadata is not live native state.** Assuming spec text tracks edits would
   yield false assertions. Watch: native edit fixture diverges from queried text;
   require event projection/readback or refuse.
2. **Modal design is the largest feasibility gap.** Assuming a timer can safely
   use Driver would introduce aliasing/deadlock. Watch: adapter needs an already
   borrowed Ui; restrict to native owned work and revise B-761.
3. **Owned capture may still expose secrets.** Assuming client-only pixels are
   safe would leak fixture/user content. Watch: failure artifact contains
   passwords or real paths; disable/redact explicitly before publication.

## Revision Triggers

| Trigger | Affected section | Reason |
|---|---|---|
| Widget identity or enumeration API changes | Locators/ownership | Session lifetime and stale-handle rules must remain correct |
| A native modal adapter cannot progress without reborrowing Ui | Dialog/threading contract | Required scheduling mechanism is not feasible as specified |
| CAP-026 capture lands with incompatible type/format semantics | Capture | B-757 must reconcile shared types without widening E2E scope |
| Native flood fixture exceeds the controlled deadline criterion | Waits | Existing pump cannot establish bounded waits |
| Remote child introduces a transport or command surface | Security | Requires its own opt-in contract and review, not inherited trust |
| TUI widget mapping or raster/settle contract changes | TUI Backend Lane | Capability table, refusal list and `tui_contracts` must track B-1184/B-1188 |

## Appendix

Evidence references are local source links in section 4. For later evidence
publication, use the [testing matrix](../quality/testing-matrix.md) and
[test plan](../quality/test-plan.md); they are not updated by B-754 and do not
currently certify the proposed E2E API.
