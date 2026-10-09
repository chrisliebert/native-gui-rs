# CAP-018 contract: modal progress and cancellation

- **Backlog row:** B-171 (CAP-018), lane L4 (cap-contracts-b) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-25 - implementation NOT started.** This document
  is the acceptance contract an implementation row must satisfy. Names introduced in section 3
  do not exist in `src/` yet unless section 2 lists them as shipped.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`dialogs` remainder; summary row at
  line 104, detail row at line 132, coverage-refresh note at line 260), `crates/native-gui-core/src/ui.rs`
  (`show_confirm_dialog`, `set_value`/`set_range`, `task_proxy`/`drain_task_commands`, the
  `theme_capabilities`/`display_capabilities`/`art_capabilities` facades), `crates/native-gui-core/src/events.rs`
  (`DialogResponse`, `ProgressChanged`, `Task(TaskEvent)`), `crates/native-gui-core/src/async_ui.rs` (`TaskEvent`,
  `TaskToken`, `UiProxy::progress`/`finish`/`fail`), `crates/native-gui-mock/src/lib.rs`
  (`confirm_requests`, B-520 modal-loop machinery), `crates/native-gui-gtk/src/lib.rs` (modal
  `gtk::MessageDialog` for confirm), `crates/native-gui-win32/src/lib.rs` (blocking `MessageBoxW`
  with responses queued into `pending_events`), `crates/native-gui-cocoa/src/lib.rs` (`NSAlert`
  confirm bridge), `docs/decisions/cap-008-extended-windows-contract.md` (owner/transient
  vocabulary, exactly-once dismissal discipline), `docs/decisions/cap-009-drag-mime-preview-contract.md`,
   `docs/decisions/cap-010-motion-timers-animated-images.md`, `docs/reference/widget-reference.md`
  (ProgressBar), `docs/backlog.md` (B-032, B-149, B-171, B-309, B-520, B-573, B-576).

## 1. Problem statement

The dialogs family now has a programmatic confirm path (`Ui::show_confirm_dialog` + token
`DialogResponse`, B-032), two activation-based pickers (`ColorDialog`/`FontDialog`,
B-091-B-097), and file/folder pickers (`FileChooserDialog`). What the wxWidgets `dialogs`
remainder still asks for is a **modal task contract**: a programmatic,
cancellable **progress dialog** that is determinate or indeterminate, shows message updates,
reports completion and cancellation as events, and defines **modal ownership rules** for the
window it blocks.

Today applications fake this with inline `ProgressBar` widgets (the file manager, download
manager, photo gallery, process monitor all update progress through `TaskEvent::Progress`), but
there is no library surface that:

1. presents progress **modally over an owner window** with a user cancel affordance;
2. reports **user cancellation as an event** the app can correlate with its `TaskToken`
   (B-149) and use to cooperatively stop work;
3. defines **ownership**: which window is input-blocked, what happens when the owner closes
   first, and exactly-once terminal-event discipline;
4. handles **indeterminate** (busy) work without the app inventing pulse timers.

The row's acceptance criteria are explicit: determinate and indeterminate modes, completion
and cancel events, modal ownership rules, integration with the B-149 UI-thread proxy, and
**no blocking of the event loop** (the audit's acceptance line: *"Integrates with B-149
without blocking the event loop"*).

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Programmatic confirm | `Ui::show_confirm_dialog(title, message) -> GuiResult<u64>` (Ui mints monotonic tokens), `UiEvent::DialogResponse { token, confirmed }`, `Backend::show_confirm_dialog`; Mock records `confirm_requests: Vec<(u64, String, String)>`; GTK modal `gtk::MessageDialog` transient for the first window; Win32 blocking `MessageBoxW` whose answer is queued into `pending_events`; Cocoa `NSAlert` bridge | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| Picker-dialog answers | `ColorSelected`/`FontSelected` with accepted-or-`None` (cancel) payloads; `FileChooserDialog`/`AlertDialog` are activation-based widgets | `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/pickers.rs` |
| Inline progress widgets | `WidgetKind::ProgressBar` (determinate), `Ui::set_value`/`set_range` (i32), `UiEvent::ProgressChanged { widget_id, value: f64 }`; no message line, no cancel affordance, no modal ownership | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs` |
| Background progress | `TaskEvent::{Progress { task, value: f64 }, Finished, Failed, Aborted}`, `UiProxy::{progress, finish, fail}`, `TaskToken::{cancel, is_cancelled}`, `Ui::{task_proxy, drain_task_commands}`, drain-aware event functions; workers are `Send` and never touch `Ui` | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Modal machinery | Mock nested-pump simulator (`MockModalFrame`, `begin_modal_loop`/`end_modal_loop`/`script_modal_event`, `modal_loop_depth`/`modal_loop_open`) and `Ui::run_modal_loop` (B-520); models OS-modal flows so nested pumps are observable | `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-core/src/ui.rs` |
| Window ownership | **Not shipped.** No transient/owner API on any backend; CAP-008 (B-161) proposes `WindowOptions.transient_for` + placement + dismissal but is design-only (implementation row B-573) | `docs/decisions/cap-008-extended-windows-contract.md` |
| Capability reporting | `ThemeCapabilities`/`ArtCapabilities`/`DisplayCapabilities` (defaults `none()`, mirrored by `Ui::*_capabilities()`), `GuiError::UnsupportedCapability(String)` with identifiers such as `text_completion`, `toolbar_vertical`, `image_fit_none` | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/error.rs` |
| Consumer examples | Inline-progress apps that would adopt this contract: file manager (B-048), download manager (B-309, "can adopt the modal progress dialog B-171 when it lands"), photo gallery, process monitor | `apps/native-gui-examples/examples/gui_file_manager.rs`, `apps/native-gui-examples/examples/common/download_manager_core.rs`, `apps/native-gui-examples/examples/common/photo_gallery/**` |

**Gap summary:** there is no modal progress surface anywhere in `src/` (grep-verified: no
`show_progress`, no cancel-session event, no progress-dialog options). Specifically missing:
the show/update/finish API; the cancel **request** event; the terminal **closed** event with
reasons; per-mode semantics (determinate vs indeterminate); a capability report; modal
ownership rules (owner input-blocking, owner-close teardown, per-owner arbitration); and a
Mock fixture that scripts cancellation deterministically. The Win32 confirm path's blocking
`MessageBoxW` behaviour must **not** be reused for progress (section 6, rule 2).

## 3. Contract vocabulary (proposed - validated at implementation)

The progress dialog is a **Ui-level modal surface, not a `WidgetKind`** - the same shape as
`show_confirm_dialog` (programmatic creation, token, event answer). It never appears in
`focus_order()` and has no `WidgetId`. Shared vocabulary lives in a new portable module
(proposal: `src/progress.rs`; the exact module name is an implementation-phase decision):

```rust
pub struct ProgressDialogId(pub u64);            // minted by Ui, monotonic, never reused

pub enum ProgressDialogMode { Determinate, Indeterminate }

pub struct ProgressDialogOptions {
    pub owner: WidgetId,                          // must be an existing WidgetKind::Window
    pub title: String,
    pub message: Option<String>,                  // initial message line; None = none
    pub mode: ProgressDialogMode,
    pub cancellable: bool,                        // requests the cancel affordance
    pub cancel_text: Option<String>,              // None = backend default ("Cancel")
}

pub struct ProgressDialogCapabilities {           // defaults all-false (::none())
    pub supported: bool,          // the whole surface
    pub determinate: bool,
    pub indeterminate: bool,
    pub message_updates: bool,
    pub cancel_button: bool,
    pub escape_cancels: bool,
    pub owner_modal: bool,        // the owner window is input-blocked while shown
    pub owner_close_teardown: bool, // OwnerClosed teardown is wired
}

pub enum ProgressDialogCloseReason { Completed, Cancelled, OwnerClosed, BackendFailed }
```

**Ui additions (design level):**

```rust
// Ui:
//   show_progress_dialog(&ProgressDialogOptions) -> GuiResult<ProgressDialogId>
//   update_progress_dialog(id, fraction: f64) -> GuiResult<()>        // determinate only
//   set_progress_dialog_message(id, message: &str) -> GuiResult<()>
//   finish_progress_dialog(id) -> GuiResult<()>                       // app closes the session
//   progress_dialog_capabilities() -> ProgressDialogCapabilities
//   backends mirror with the token passed in:
//   Backend::show_progress_dialog(token, &ProgressDialogOptions) -> GuiResult<()>
//   Backend::{update_progress_dialog, set_progress_dialog_message, close_progress_dialog}(token, ..)
```

**Events:**

```rust
UiEvent::ProgressDialogCancelled { id: ProgressDialogId }
UiEvent::ProgressDialogClosed   { id: ProgressDialogId, reason: ProgressDialogCloseReason }
```

Normative semantics:

1. **Exactly-once terminal event.** Every `show_progress_dialog` that returns `Ok` ends in
   exactly **one** `ProgressDialogClosed` with a reason. `ProgressDialogCancelled` is
   delivered **at most once** (only for `cancellable: true`) and, when the user cancels,
   always **before** the session's `ProgressDialogClosed`. No event is delivered for a
   show that failed.
2. **Cancel is a request, not a close.** On the first user cancel activation the dialog enters
   a "cancelling" state (cancel affordance disabled; message may be updated by the app), emits
   `ProgressDialogCancelled` exactly once, and **stays open** until the app ends the session
   with `finish_progress_dialog`. The library never cancels the app's work: the handler is
   where the app calls `TaskToken::cancel()` (B-149) and completes its own bookkeeping. This
   keeps event pairing deterministic on every backend (the wx `wxProgressDialog` pattern:
   cancel returns an abort signal, the caller destroys the dialog).
3. **Reason derivation.** `ProgressDialogClosed.reason` is `Cancelled` when a
   `ProgressDialogCancelled` was delivered for that session and the app closed it afterwards;
   `Completed` when the app closed it without a prior cancel request; `OwnerClosed` when the
   owner window was closed first; `BackendFailed` when the backend had to destroy the surface
   (honest failure surface, e.g. an OS dialog error) - only the backend may produce this
   reason, and it is the one case where the terminal event can arrive without an app call.
4. **Updates.** `update_progress_dialog` takes a finite `f64` in `0.0..=1.0`; values outside
   the range (or NaN) are rejected with `GuiError::Backend("progress fraction must be finite
   and within 0..=1")` - never clamped silently. Message updates are independent of mode.
   Both are UI-thread calls; a call for a closed/unknown id returns the not-found convention
   `GuiError::Backend("Progress dialog not found: {id}")` (the `Timer not found` shape from
   CAP-010).
5. **Mode is fixed at show.** `update_progress_dialog` on an `Indeterminate` dialog is refused
   with the typed identifier `progress_dialog_indeterminate` (no silent conversion, no mode
   switching in v0 - see section 10).
6. **No nested event loop.** Showing, updating, and closing a progress dialog must never enter
   a modal pump: Mock asserts `modal_loop_depth() == 0` across the whole session (the B-520
   machinery is the model of what must NOT happen). The dialog is modal to its **owner**, not
   to the process: the event loop keeps running and other windows stay responsive where the
   platform permits.

## 4. Capability specifications

### 4.1 Modal ownership rules (acceptance-critical)

1. **Explicit owner.** `owner` must be an existing `WidgetKind::Window`; the show call is
   kind-guarded (`WidgetNotFound`/`UnsupportedWidget` shapes as used elsewhere) and refused
   otherwise. (Unlike `show_confirm_dialog`, there is no implicit "first window" choice -
   multi-window apps must name the window the task belongs to.)
2. **Owner input-blocking.** While the dialog is open the owner window is input-blocked
   (`owner_modal`): GTK `set_modal(true)` + transient-for; Win32 owner `EnableWindow(FALSE)`;
   Cocoa a **sheet** attached to the owner (`beginSheet:` - sheets are owner-modal by
   construction). The dialog sits above its owner, is placed on the owner's display work
   area, and does not steal focus from the owner's keyboard context beyond what the platform
   modal requires.
3. **One session per owner.** A second `show_progress_dialog` for the same owner while one is
   open is refused with the arbitration error `GuiError::Backend("Progress dialog already
   open for owner: {widget_id}")`. Different owners may each have one dialog; the contract
   does not serialize across owners.
4. **Owner teardown.** Closing or removing the owner first tears the dialog down and delivers
   exactly one `ProgressDialogClosed { reason: OwnerClosed }`; subsequent update/finish calls
   for that id return the not-found error. A dialog is never left as an orphan surface.
5. **Close-guard interplay.** An owner with `set_close_guard(true)` still reports
   `CloseRequested` to the app while the dialog is open (the guard wins); an unguarded owner
   close proceeds and rule 4 applies. The dialog itself is not a close guard.
6. **Ui teardown.** Dropping the `Ui` (or ending the run loop) closes any open dialog
   silently; events are only ever delivered while the `Ui` is alive (the CAP-010 "owning Ui
   dropped" discipline).
7. **Accessibility and keyboard.** The title, message line, and cancel affordance are exposed
   to the platform accessibility tree; the cancel affordance is keyboard-reachable; Escape
   triggers the same cancel request when `cancellable` (and is ignored otherwise). Backends
   that cannot map Escape report `escape_cancels: false` and the capability note must say so.

### 4.2 Determinate mode

- `update_progress_dialog(id, fraction)` drives the bar/track; the initial value is 0.0.
- Backends render the platform progress indicator where one exists (GTK `GtkProgressBar`
  fraction, Win32 progress-bar common control value or `IProgressDialog::SetProgress`, Cocoa
  `NSProgressIndicator` determinate). Rendering details (smooth vs stepped) are lane
  decisions; the **fraction semantics** are the contract.
- The app owns completion detection: on `TaskEvent::Finished` it calls
  `finish_progress_dialog` (reason `Completed`). No auto-close on 1.0 - the library does not
  guess that a full bar means done.

### 4.3 Indeterminate mode

- Indeterminate uses a **self-animating busy indicator** on every backend (GTK
  `GtkSpinner`, Win32 marquee progress bar or `IProgressDialog` marquee mode, Cocoa
  `NSProgressIndicator` `indeterminate` + `startAnimation:`). This is a deliberate
  design decision: indeterminate animation must **not** depend on CAP-010's timer contract
  (B-576) - that contract is still design-only, and a busy indicator that needs a library
  timer would create a hidden dependency between two unimplemented rows.
- Value updates are refused (section 3, rule 5). Message updates and cancellation behave
  exactly as in determinate mode.

### 4.4 UI-thread integration with the B-149 proxy (acceptance-critical)

- The dialog is a **sink for already-delivered progress**: workers keep using
  `UiProxy::progress/finish/fail`; the app drains them through the existing event loop
  (`UiEvent::Task(TaskEvent::Progress { .. })`) and calls the dialog updaters on the UI
  thread. **No new worker-side command exists**: `UiProxy` gains nothing in v0, so a worker
  can never name or touch a progress dialog (same rule as native handles in ASYNC-001).
- Update frequency is an app concern; the contract only requires that updates are cheap,
  non-blocking calls that never pump the event loop.
- The cancel event is the app's cue to call `TaskToken::cancel()`; the existing ASYNC-009
  stale-rejection and dead-letter semantics for late worker events are unchanged. A
  `Finished` that lands after a cancel request is still delivered (the library reports what
  happened; the app decides whether to treat it as a race), and the app closes the dialog
  with the reason the library derived.

### 4.5 Per-backend capability matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal), `-` = structurally out of v0.

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| whole surface (`supported`) | T | T | T | T (compile lane; runtime Mac-gated) |
| determinate | T | T | T | T |
| indeterminate (self-animating) | T (recorded) | T (marquee) | T (`GtkSpinner`) | T (`startAnimation:`) |
| message updates | T | T | T | T |
| cancel button + event | T | T | T | T |
| Escape cancels | T (scripted) | T **verify** | T | T **verify** |
| owner modal | T | T (`EnableWindow`/`IProgressDialog`) | T (`set_modal`) | T (sheet) |
| owner-close teardown | T | T | T | T |
| no nested pump | T (`modal_loop_depth() == 0`) | T **verify** (do not reuse `MessageBoxW`) | T (no `gtk_dialog_run` in GTK4) | T **verify** (sheet is not a pump) |

Evidence rules mirror the rest of the project: Mock tests for the full model and every
refusal; Win32 runtime evidence on the Windows host; GTK runtime evidence under Xvfb in WSL;
Cocoa compile-lane evidence here plus runtime evidence on the Mac lanes. A flag is raised only
with its lane's evidence; until then the corresponding identifier is returned at show/update
time and the capability note stays false.

**Win32 mechanism note (verify at implementation):** the preferred candidate is the shell
`IProgressDialog` (`SetProgress`, `SetLine`, `HasUserCancelled` polled from the pump,
`PROGDLG_MARQUEEPROGRESS` for indeterminate, built-in owner disabling); the fallback is a
modeless custom dialog window + `EnableWindow(owner, FALSE)` + the progress-bar common
control. Either way the **blocking `MessageBoxW` pattern of `show_confirm_dialog` must not be
copied**; the chosen mechanism must prove modal-owner semantics and the Escape path before
`owner_modal`/`escape_cancels` are raised.

## 5. Honesty rules and error contract

1. **No silent approximation.** Every option either applies exactly or refuses with its
   typed identifier (`progress_dialog`, `progress_dialog_indeterminate`, `progress_dialog_cancel`,
   `progress_dialog_message`) at call time. `cancellable: true` on a backend without
   `cancel_button` is a refusal, not a dialog without a cancel button.
2. **Mock-first.** Mock implements the full semantic reference first, including fixtures for
   scripted cancellation, every close reason, the arbitration error, and the not-found error.
3. **Kind guard.** `owner` is validated as an existing `WidgetKind::Window` before anything
   else; option legality (mode vs updates, cancellable vs capability) is validated before
   touching the backend.
4. **Deterministic teardown.** Closing/removing the owner, finishing, and Ui teardown all
   leave no pending events and no hidden state; a closed session's id is dead (never reused).
5. **Docs parity.** `docs/reference/widget-reference.md` gains a progress-dialog section and the
   capability table once implemented; the dialogs chapter of the book is updated through the
   book-update skill when implementation lands (not by this design row).

## 6. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock (foundation, no OS code):** `ProgressDialogId`,
  `ProgressDialogOptions`/`Mode`/`Capabilities`/`CloseReason` in the new portable module;
  `Backend::progress_dialog_capabilities()` default `none()`; `Ui::{show, update,
  set_message, finish}_progress_dialog` + validation; both events; Mock fixture
  (`progress_dialogs` registry with recorded updates, `script_progress_dialog_cancel`,
  forced-refusal modes per capability flag) + unit/functional tests for every reason,
  identifier, and exactly-once rule. Exit: `cargo test` green, Mock matrix complete,
  `modal_loop_depth() == 0` asserted across a full session.
- **Phase 2 - Win32:** chosen mechanism (section 4.5 note), owner disabling, cancel/escape
  bridge into the message pump, runtime evidence on this host.
- **Phase 3 - GTK4:** modal transient window + `GtkProgressBar`/`GtkSpinner` + cancel
  button; WSL/Xvfb evidence.
- **Phase 4 - Cocoa:** sheet on the owner with `NSProgressIndicator` + cancel button;
  compile-verified on the cross lane, runtime evidence queued for the Mac lanes.
- **Phase 5 - examples + docs:** a headless walkthrough exercising cancel and completion
  (the download-manager pair, B-309, is the natural first adopter and remains the app-side
   reference); `docs/reference/widget-reference.md` section; capture needs recorded for the capture
  lane (captures themselves belong to that lane).

The Mock phase is the merge gate for everything after it. An implementation row is expected
to be filed by the scheduling owner (B-161's design landed the same way, with the
implementation half tracked as B-573).

## 7. Acceptance criteria (traceable to B-171)

1. **Programmatic cancellable determinate/indeterminate dialog:** show/update/message/finish
   API exists; Mock scripts one full determinate session and one indeterminate session;
   indeterminate value updates are refused with `progress_dialog_indeterminate`; each
   capability identifier has a Mock refusal test.
2. **Completion and cancel events:** `ProgressDialogCancelled` is delivered exactly once per
   cancellable session and never for `cancellable: false`; a second cancel activation
   produces no second event; `ProgressDialogClosed` fires exactly once with each of
   `Completed` / `Cancelled` / `OwnerClosed` / `BackendFailed` covered by a Mock test; no
   event after a closed id.
3. **Modal ownership rules:** explicit `WidgetKind::Window` owner with kind guard; owner
   input-blocked (`owner_modal`); per-owner arbitration error on a second dialog; owner close
   tears down with `OwnerClosed` and leaves no orphan; the dialog has no `WidgetId` and never
   enters `focus_order()`.
4. **B-149 integration without blocking:** updates ride the existing `UiEvent::Task`
   delivery; `UiProxy` gains no dialog command; Mock asserts `modal_loop_depth() == 0` across
   show/update/cancel/finish; Win32 does not reuse the blocking `MessageBoxW` path.
5. **Per-backend gating stated:** the section 4.5 matrix is updated to evidence statuses as
   lanes land; flags are raised only with lane evidence; a `supported: false` backend refuses
   the whole surface with `progress_dialog`.

## 8. Boundaries (explicitly out of scope)

- The inline `ProgressBar` widget and its `set_value` semantics (unchanged; `ProgressChanged`
  is not reused for the dialog).
- Task execution/cancellation primitives (B-149 owns them; the dialog only reports user
  intent and the app cancels tokens).
- Taskbar/tray progress (CAP-007, B-160) and notification surfaces.
- Detailed/expandable task dialogs (per-step detail lines, "show details" panels), ETA or
  auto-time computation, show-delay/grace periods, and multi-dialog serialization beyond the
  per-owner rule - all deferred (section 9).
- CAP-010 timers/motion (indeterminate deliberately avoids depending on them) and the
  CAP-008 window-options surface (the owner link here is dialog-local; a shared transient
  vocabulary, if CAP-008/B-573 lands first, should be reused rather than duplicated).
- Any new `WidgetKind` and any change to the picker/confirm family.

## 9. Open questions and risks

1. **Win32 mechanism choice** (`IProgressDialog` vs modeless custom dialog) is the largest
   native unknown: owner-modal behaviour with `IProgressDialog`, Escape mapping, and
   `HasUserCancelled` polling cadence must all be verified before flags are raised.
2. **Mode switching mid-session** (fraction -> indeterminate and back) is refused in v0; a
   `set_progress_dialog_mode` is a candidate follow-up only if a measured consumer needs it.
3. **Cancel race reporting** - a `TaskEvent::Finished` arriving after the cancel request is
   delivered unchanged; whether the dialog should visually distinguish "cancelling" from
   "finishing" is a lane presentation decision, not a contract change.
4. **Show delay** - immediate show is required in v0 for determinism; a delayed-show option
   can be added additively later (apps that want it can delay their own show call today).
5. **Cocoa sheet vs window** - sheets are the honest owner-modal mapping, but an app with a
   borderless or untitled owner may see behavioural differences; verify on the Mac lane and
   document (do not silently fall back to a free window - that would break `owner_modal`).
