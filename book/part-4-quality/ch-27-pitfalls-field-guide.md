# Chapter 27 — Cross-Platform Pitfalls: A Field Guide

![Chapter 27 Illustration](../media/ch27-1792464223787-7347eac9.jpg)

> **The Court of Unintended Consequences**  
> *A lone figure ascends cracked marble steps toward an eerie nocturnal courtroom, carrying a broadsheet stamped "VERDICT" in crimson wax. Above the colonnade, massive unbalanced scales hang precarious in the dark, while through arched windows the glowing eyes of twenty-seven silent witnesses observe. Scattered on the steps lie a bloodstained glove, a pocket watch, and warning broadsheets.*
>
> **The Engineering Reality**  
> Every bug in this chapter left evidence behind in this repository. This is a field guide to twenty ways cross-platform GUI code really breaks: handlers that get called again while still running, widgets touched from the wrong thread, menus that swallow keystrokes, lists rebuilt when only the selection changed, and tests that never actually run. Each entry gives the symptom you see, the cause underneath, and the pattern that prevents it.

You type into a search box and the list under it jumps back to the top after every
letter. Nothing crashed. No test failed. The app just feels broken. That is what most
GUI bugs look like, and it is why this chapter is organized by *symptom*: the thing
you can actually see.

Each entry gives the symptom, the cause underneath, and the pattern that fixes it.
Every one comes from this repository's history: a review finding, a regression, or a
documented gotcha. Keep this chapter nearby the way a hiker keeps a guide to
poisonous plants.

One term comes up often. An **IME** (input method editor) is the system tool that
lets people type languages like Japanese, Chinese, or Korean: you type several keys,
see a temporary *composition*, and then *commit* the final characters. Code that
assumes "one key press, one letter" breaks for those users.

**How to use it:** find your symptom, read the cause, apply the pattern. Then check
whether the pattern is already a convention in your codebase — most of them should
be, and the fastest fix is often to make the *class* of bug impossible.

```mermaid
flowchart TD
    START["Observe Defect or Bug"] --> Q_MOCK{"Does it reproduce on MockBackend?"}
    
    Q_MOCK -- "Yes" --> SHARED["Shared Model Defect\nState, spec validation, event routing, or layout bounds"]
    SHARED --> FIX_CORE["Fix in Pure Rust (crates/native-gui-core)\nAdd unit and regression test in Mock suite"]
    
    Q_MOCK -- "No" --> Q_PLAT{"Is it specific to one OS?"}
    
    Q_PLAT -- "Win32" --> WIN_DIAG["Win32 Substrate Defect\nWNDPROC re-entrancy, WM_PAINT, PerMonitorV2 manifest, or DPI font scaling"]
    Q_PLAT -- "GTK4" --> GTK_DIAG["GTK Substrate Defect\nGtkAllocation timing, CSS box constraints, or GMainContext signal loops"]
    Q_PLAT -- "Cocoa" --> MAC_DIAG["Cocoa Substrate Defect\nAppKit NSRunLoop, NSView isFlipped coordinate, or auto container reflow"]
    
    WIN_DIAG --> FIX_NATIVE["Fix in Backend Crate\nVerify with L3 native tests and screenshot gallery"]
    GTK_DIAG --> FIX_NATIVE
    MAC_DIAG --> FIX_NATIVE
```
*Figure 27.1: The Desktop GUI Defect Triage Decision Tree: isolating pure-Rust model defects from platform substrate and message loop anomalies.*

## State and rendering

### 1. Per-frame writes destroy interaction state

**Symptom.** Scroll jumps to top while typing; hover flickers; an IME composition
resets mid-sentence; selection clears itself.
**Cause.** A render pass that writes widget values every frame — even unchanged ones.
On native controls, a `set_text`/`set_items` call is not a no-op: it can reset scroll,
hover, composition, and selection.
**Pattern.** Change-only writes (`Bindings`), dirty flags in the core, and a
headless assertion that idle passes perform zero widget writes (`B-016`'s
zero-write assertion). The IME variant has its own rule: never echo text into a
focused input outside a commit.

### 2. Rebuilding lists to reflect selection

**Symptom.** After every selection, the list flickers and loses the selection.
**Cause.** `set_items`/`set_rows` re-populate the widget; native selection state
follows the old rows out.
**Pattern.** Content changes rebuild; selection changes use
`set_selected_index`/`set_selected_indices`. Two different operations, two different
calls.

### 3. Identity by title

**Symptom.** The wrong row is opened/renamed/deleted; queued actions act on the
wrong item.
**Cause.** Matching events by displayed text — which is not unique and shifts under
filtering.
**Pattern.** Prefer `SelectionChanged.index`; keep stable keys in the core and map
index → key at the boundary; carry keys (not positions) inside deferred actions
(`B-016`/`B-017`).

## Events and input

### 4. Waiting for a `KeyDown` that a menu claimed

**Symptom.** A shortcut works for some keys and "doesn't fire" for others.
**Cause.** Accelerator-claimed strokes report `MenuItemSelected` instead of
`KeyDown`/`Char` (Chapter 9's ordering contract). Your handler and the menu are
racing for the same stroke; the menu wins by design.
**Pattern.** Handle commands via menu routes; treat `KeyDown` as command input only
for non-menu keys; never rely on `Char` for menu-claimed strokes. Its `KeyUp` still
arrives — that is what pressed-key state can rely on.

### 5. Treating `key` as text

**Symptom.** Character input works on your keyboard, breaks on AZERTY or on IME
commits.
**Cause.** Typing from `KeyDown.key`, which is a logical key name, not committed
text.
**Pattern.** Commands from `KeyDown`; text from `Char` (and `TextChanged` for
control values).

### 6. Relying on commit/end ordering during IME

**Symptom.** Works on one platform, glitches on another; composition appears to
"lose" the first character.
**Cause.** The relative order of the commit `Char` and the `CompositionChanged →
None` is platform-defined (Win32 commits first; GTK clears the preedit first).
**Pattern.** Treat `Char` and the composition-end marker as independent signals.
Never join them with assumed ordering.

### 7. Re-entrant handlers

**Symptom.** Borrow panics, dropped events, or actions applying twice.
**Cause.** Mutating UI from inside the event handler while `Ui` dispatches — often
via a setter that itself generates events (`activate`, dialogs).
**Pattern.** Translate-then-act: record intents in the handler, apply after the
dispatch pass. The notepad loop is the reference shape.

## Layout and painting

### 8. Manual resize plumbing

**Symptom.** Layout lags one resize behind; some windows never re-layout.
**Cause.** Hand-rolled `WindowResized` → `compute_layout` logic (or its absence).
**Pattern.** `Ui::set_layout_root(window)` once, after `show`; the runner recomputes
automatically. This pattern was extracted into the library precisely because every
example had reinvented it (`B-010`/`B-013`/`B-037`).

### 9. Background colors that "don't apply"

**Symptom.** A color shows on one platform, not another, or only some children
tint.
**Cause.** Platform mechanics differ: Win32 paints controls via `WM_CTLCOLOR*` brush
properties (child controls included, on a specific paint path); GTK paints via CSS
(styled areas include padding). Some children (standard controls with their own
drawing) can only partially participate.
**Pattern.** Treat background color as intent, verify visually per lane, and keep
styling tolerant of platform-owned details (`B-011` is this fix's history).

### 10. Canvas surprises

**Symptom.** An image in a canvas scene never draws on Windows; surfaces refuse on
some lane.
**Cause.** Declared lane limits: GDI rejects scene images
(`UnsupportedWidget("canvas_image")`); surfaces are optional per lane.
**Pattern.** Match on the typed error and design a fallback; check the matrix before
committing to scene features cross-lane.

### 11. Top-level windows that refuse to die

**Symptom.** A dialog "reopens" with stale content; window count grows.
**Cause.** On some lanes, `remove` on a top-level window does not destroy it
(notably GTK for the dialogs used in the examples).
**Pattern.** Create-once, show/hide for dialog windows — the file manager's
`build_dialog` helper encodes this after the class of bug was observed.

## Lifecycle and threading

### 12. Widget access off the UI thread

**Symptom.** Random crashes, corrupted state under load.
**Cause.** Any attempt to touch widgets, `Ui`, `Signal`, or backend state from a
worker thread. None of these are `Send`, and the compile errors exist to protect you
— bypassing them via raw pointers is the bug.
**Pattern.** Workers post `TaskCommand`s through `UiProxy`; the UI thread applies.
Handle `Full`/`Closed` deliberately.

### 13. Assuming the wake hook exists

**Symptom.** Progress updates appear only after the user moves the mouse.
**Cause.** A lane without a wake hook applies queued commands at the next organic
event.
**Pattern.** Treat prompt draining as a capability; keep user-visible liveness
independent of posting cadence (and batch progress updates).

### 14. Blocking the loop on I/O or dialogs

**Symptom.** The window turns grey during saves/searches.
**Cause.** Filesystem or network work (or waiting for a dialog "answer") inside the
event loop.
**Pattern.** Debounced background saves with snapshots (Chapter 16); answers via
`DialogResponse` events, never by blocking.

## Build and configuration

### 15. Feature-flag soup

**Symptom.** A build compiles two native backends, or an example references a
backend it did not enable.
**Cause.** Forgetting the one-backend-per-build rule; `gtk-backend`,
`windows-backend`, and `cocoa-backend` are target-gated and mutually exclusive.
**Pattern.** One backend feature per build; `cargo check --examples` with default
features must always pass (examples gate native code behind features with fallback
`main`s).

### 16. "It has no default native backend" surprise

**Symptom.** A fresh clone shows no window.
**Cause.** `default = ["full"]` — deliberate: the default build selects headless Mock
and core modules, without an operating system native window backend.
**Pattern.** Pass the lane feature (`windows-backend`, `gtk-backend`, or `cocoa-backend`)
and use `app::has_native_backend()` guards so
headless runs print a hint instead of hanging.

### 17. Silent regression in a lane you can't run

**Symptom.** "Works locally" but a platform CI cell fails after a refactor.
**Cause.** Compile-only edits touching a lane's match arms; the canary tests catch
*kind* omissions, but lane behavior needs lane evidence.
**Pattern.** State the evidence rung in PRs; run `cargo check` for lane-touching
edits; keep cross-target checks (`macos-verify`) in the loop.

## Testing and evidence

### 18. Tests that never run

**Symptom.** A whole module looks verified, but its tests are invisible.
**Cause.** Example-target tests are not built by plain `cargo test`; a red suite hid
for a while because `cargo test --example mock_wysiwyg_editor` was never in the
default gate (`B-056`'s history documents exactly this).
**Pattern.** Know which gate compiles which target; add example-target test runs to
lane scripts; prefer `cargo nextest run --profile ci` for the CI-shaped view.

### 19. Idle-render assertions that don't exist

**Symptom.** Subtle interaction bugs that resist reproduction.
**Cause.** No test ever asserts "nothing happened when nothing changed."
**Pattern.** Count writes; assert zero on an idle pass. Two lines, enormous
diagnostic value.

### 20. Benchmarks without a protocol

**Symptom.** Numbers that cannot be reproduced, regenerated, or defended.
**Cause.** Measurements without host, build mode, sample procedure, or exclusions.
**Pattern.** The Chapter 26 discipline: protocol in the file, regeneration command
next to the numbers, `not-run` where measurement is impossible.

## The meta-pattern

Read the twenty entries again and notice what the fixes share: **each class of bug
gets converted into a convention, a capability, or a test** — usually all three. That
is the actual deliverable of this repository's quality culture, and it is portable to
any codebase you own:

- A bug reports → add a row to a backlog with evidence.
- The fix lands → add the regression test that fails without it.
- The *class* recurs → extract the library API (`set_layout_root`) or the convention
  (`create-once dialogs`) that makes it impossible.
- The convention has a limit → name it as a capability and refuse loudly where it
  cannot hold.

## Summary

- The twenty pitfalls fall into six groups: state and rendering, events and input,
  layout and painting, lifecycle and threading, build and configuration, and testing
  and evidence.
- Most bugs belong to a family, so fix the family. Write only what changed, identify
  rows by stable keys instead of position or title, turn the event into an action
  before acting on it, create dialogs once, use layout roots, build one backend at a
  time, and attach the protocol to every number.
- Typing through an IME and keyboard shortcuts both follow rules each platform sets.
  The shared model smooths them out, but only if you code to its contract instead
  of to what your own machine happens to do.
- Whether a regression gets caught depends on two dull things: which evidence level
  you actually reached, and whether the test is registered for the target that runs
  it.
- Every fix here started as a finding with evidence. The habit of writing findings
  down is what lasts.

## Try it

1. Audit one of your screens against entries 1–3: find the highest-frequency write
   path, the rebuild-to-select path (if any), and any title-based matching. Fix the
   cheapest one and add a zero-write assertion.
2. Pick your most-touched dialog and apply entry 11's create-once pattern; measure
   that the window count is now constant in a debugger or window manager.
3. Trace five of the backlog rows cited inline to their original finding and fix.
   The rows are the durable record of the defects this field guide was distilled from.

*Sources:* `docs/guides/backend-development.md`, `AGENTS.md` (Gotchas),
`docs/backlog.md` (rows cited inline).

**Next:** [Chapter 28 — Advanced Controls: The Frontier](ch-28-advanced-controls.md) →
