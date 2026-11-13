# Chapter 18 — The Mock Backend

![Chapter 18 Illustration](../media/ch18-1792464104997-2f076b6f.jpg)

> **The Faceless Ally**  
> *Around a stone chamber table illuminated by a wrought-iron chandelier, battle-hardened commanders and mystics seat a mysterious ally. Clad in a dark cowl, the figure possesses no flesh or features—only hollow darkness and two piercing white points of light. It speaks no words and draws no blade, yet mirrors every command and seal with dispassionate, infallible fidelity.*
>
> **The Engineering Reality**  
> The faceless ally is Mock: a backend with no window and no face. It implements the whole `Backend` trait without opening a window or touching a graphics card, so a test can build an app, "click" its buttons, and check the result on a server that has no screen at all. It never draws a pixel, but it remembers every command it was given.

Say you change how your app's Save button works, and you want to know you did not
break it. You could launch the app, click Save, and look. Now do that on three
operating systems, after every change, forever. Nobody keeps that up.

Every GUI project wishes it could test the GUI without the GUI. This project built
that wish in as a full backend, `MockBackend`, and then made every other backend
measure itself against it. Mock is a **headless** backend: "headless" means it runs
with no screen. It keeps the widgets in memory, lets a test pretend to be the user,
and lets the test inspect what happened. Because it is fast and behaves the same
way every run, it is the project's main testing tool and its reference for how
every widget is *supposed* to behave.

**In this chapter:**

- What Mock keeps track of, and how a test looks at it.
- How a test pretends to be the user by pushing events into the queue.
- How Mock fakes time, windows, drags, and graphics-card failures so tests can
  cover them.
- The three kinds of test the repository writes on top of Mock.
- What Mock can prove, and the things only a real platform can prove.

## What Mock is

`crates/native-gui-mock/src/lib.rs` implements the same `Backend` trait as Win32, GTK4, and Cocoa — all of
it, with no display server, no toolkit, and no unsafe. The facade's `full`
default selects `mock`, so default tests exercise a real backend, not a stub.
A no-default consumer explicitly selects `mock` when it needs this lane.

Its internal model is deliberately simple and inspectable:

- **The widget store.** Every `create_widget` inserts the `WidgetSpec` into a map —
  the same data every lane receives. Specs stay current: setters update them exactly
  as they update native controls elsewhere.
- **The shown set.** `show` records ids in a `shown` list; `hide`/`remove` update the
  bookkeeping. Tests assert presentation through `backend().shown`.
- **The event queue.** Backends own a queue; Mock's is filled by tests
  (`push_event`) or by Mock's own setter side effects where the vocabulary demands
  them (for example `activate` pushing a `Clicked`, so programmatic activation flows
  through the same consumer as a lane's native click).
- **Binding records.** Feature-level state that tests inspect: context-menu
  associations from `attach_context_menu`, recorded confirm-dialog requests from
  `show_confirm_dialog` (with their tokens, titles, and messages), row-drag flags
  from `set_row_drag`, and so on.

The mock backend's own docs describe the philosophy in one line: *treat Mock as the
semantic oracle — when backends disagree, the Mock test is the contract.* An
*oracle* here just means the answer key. "Semantic" means it is the answer key for
what things *mean* (this click selects that row), not for what they look like.

```mermaid
flowchart TD
    subgraph TEST["Automated Test Harness (CI or cargo test)"]
        ASSERT["Deterministic Assertions\nwidget_count(), backend().shown, backend().events()"]
        INJECT["Synthesize Interactions\nui.activate(id), backend.push_event(ev)"]
    end

    subgraph MOCK["MockBackend (Headless In-Memory Oracle)"]
        STORE["Widget Store: HashMap<WidgetId, WidgetSpec>\nFull properties, zero unsafe, zero OS handles"]
        SHOWN["Shown Set: HashSet<WidgetId>\nTracks visible window/widget topology"]
        QUEUE["Event Queue: VecDeque<UiEvent>\nFIFO queue simulating OS message pump"]
        RECORD["State Audit Records\nContext menus, dialog tokens, row drag flags"]
        
        STORE --- SHOWN
        SHOWN --- QUEUE
        QUEUE --- RECORD
    end

    TEST -->|drives and injects| MOCK
    MOCK -->|observable telemetry| TEST
```
*Figure 18.1: The Mock Semantic Oracle Architecture: full behavioral inspection without display servers, GPU drivers, or unsafe OS message procedures.*

Mock can also play a computer with a weak graphics card. By default it claims
every GPU feature. A test can take some away with `set_gpu_surface_capabilities`,
for example switching off `vulkan_surface`, and then check what the app does.
`Ui::set_gpu_degradation_policy` chooses the plan: fail with an error, show a
placeholder, or fall back to a plain 2D canvas. `Ui::is_gpu_degraded` tells you a
fallback happened, and the 2D path accepts `set_canvas_scene`. That proves your
app's fallback *logic*. It does not prove what a real driver or a real placeholder
looks like.

## Fake windows, fake drags, and fake time

Mock is often where a feature runs first, before any native backend has it. Three
examples:

- **Extra window options.** `Ui::set_window_options` stores options such as
  always-on-top or no title bar. A popup closes once when the user clicks away and
  stays quiet when your own code hides or removes it. A splash screen is a window
  with `WindowRole::Splash`, shown with `Ui::show`. Win32 and Cocoa now support
  some of these options natively and GTK4 a few; each lane's
  `window_capabilities()` says which.
- **Dragging typed data.** "MIME" is the standard label for a kind of data, such as
  `text/plain`. Mock lets a test drag text or a custom MIME type, with a size limit,
  one drag at a time. It reports each phase in order and ends with exactly one drop
  or cancel. The native lanes do not have these drag sessions yet, and drag
  previews are not available anywhere.

You construct `ImageData` from exact row-major RGBA8 pixels and load it through
`Ui::load_image_resource`. Mock retains the pixels for readback under a stable
`ImageResourceId`. Positive dimensions, checked arithmetic, a 64 MiB per-image
limit and a 256 MiB per-Ui live-byte limit protect the provider boundary.
Release removes the resource; refusal preserves it and failed loads consume
no id. Native providers still refuse with `image_resource_rgba`. These handles
are not yet accepted by Image widgets or drag previews.

Mock motion uses `Ui::start_motion(widget, MotionSpec { duration })` over
coalesced widget timers. The first deadline is `min(duration,16 ms)`;
later ticks use a 16 ms cadence, yielding linear `MotionTicked` progress and
one `MotionFinished` after progress reaches 1.0. You can advance the same
virtual clock to test completion without sleeping. Cancellation or widget
removal purges pending events; hiding preserves motion. Native motion remains
unsupported (`ui_motion`), and animated images do not play yet.

The neatest trick is time. A real timer test would have to wait. With Mock you
move the clock forward yourself, so a test about "35 milliseconds later" finishes
instantly. This verified fragment mirrors `crates/native-gui-core/src/timer.rs`:

<!-- sample: standalone crate=native-gui -->
```rust
use std::time::Duration;
use native_gui::{TimerSpec, Ui, UiEvent};
use native_gui::backend::mock::MockBackend;

fn main() -> native_gui::GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let timer = ui.start_timer(TimerSpec {
        first_delay: Duration::from_millis(10),
        interval: Some(Duration::from_millis(10)),
        coalesce: true,
    })?;
    ui.backend_mut().advance_time(Duration::from_millis(35))?;
    assert_eq!(ui.poll_event()?, Some(UiEvent::TimerFired {
        timer,
        elapsed: Duration::from_millis(35),
        missed: 2,
    }));
    ui.cancel_timer(timer)?;
    Ok(())
}
```

`elapsed` measures time from the start; `missed` excludes the delivered fire.
Deadlines never fire early. Ordinary queued events take precedence over
`wait_event` auto-advance, including in scripted nested modal pumps. Widget
timers follow `Remove` or `RemoveOrHide` cancellation policy and purge pending
fires on teardown. This proves the timing *rules*, not how quickly a real
platform's loop wakes up. Native timers now exist on Win32, GTK4, and Cocoa; native
motion and animated-image playback do not.

## The testing idioms

Three levels of testing use Mock, and each has a canonical shape in this repository.

### Level 1: unit tests on the shared model

Inline `#[cfg(test)]` modules in `crates/native-gui-core/src/widgets.rs` and `crates/native-gui-core/src/ui.rs` use
`MockBackend::default()` to exercise setters, guards, and state:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiError, TreeItem, Ui, WidgetKind};

// Written as a program here; in the repository it is a #[test] function.
fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let tree = ui.create(WidgetKind::TreeView, None).unwrap();
    let label = ui.create(WidgetKind::Label, Some("x")).unwrap();

    let items = vec![TreeItem::new("root").with_child(TreeItem::new("child"))];
    ui.set_tree_items(tree, &items).unwrap();
    assert_eq!(ui.widget(tree).unwrap().tree_items.len(), 1);

    assert!(matches!(
        ui.set_tree_items(label, &items),
        Err(GuiError::UnsupportedWidget(_))
    ));
}
```

Note the double duty: the test proves the happy path *and* the typed rejection path.
Every setter in the library has tests shaped like this, including negative cases.

### Level 2: functional flows

`crates/native-gui/tests/functional_flow.rs` builds graphs and exercises lifecycle semantics: create,
attach, show, remove, hide, enable — plus the canary test that must enumerate *every*
`WidgetKind` variant (`functional_all_widget_kinds_create_attach_show`). The canary
matters: adding a widget kind without wiring it through the functional suite fails
the suite, which keeps the "new kind" checklist accurate (Chapter 23, step 8).

### Level 3: application walkthroughs

The `mock_*` example binaries are the third level: they drive extracted application
cores (`mock_text_editor`, `mock_calculator`, `mock_todo_board`, `mock_file_manager`,
`mock_drawing_board`, `mock_photo_gallery`, `mock_wysiwyg_editor`, `mock_preferences`,
`mock_wizard`, …)
with PASS/FAIL scenario output and non-zero exit on failure. They run in CI with
default features — no toolkit, no display — and they are the reason this book can
describe application behavior with confidence.

An added benefit for readers: `cargo run --example mock_file_manager` is often the
fastest way to understand what an example *does*. The GUI shows you pixels; the mock
walkthrough names the scenarios.

## Event injection

Tests control time and input by pushing events and then driving the exact runner the
application uses:

```rust
let mut backend = MockBackend::default();
backend.push_event(UiEvent::Clicked { widget_id: button });
let mut ui = Ui::new(backend);

let mut seen = Vec::new();
ui.dispatch_events(|event| seen.push(event.clone())).unwrap();
assert_eq!(seen.len(), 1);
```

Key contract points:

- **Injection is a queue, not a callback.** Events flow through
  `poll_event`/`wait_event`/`dispatch_*` in FIFO order, with all the processing-order
  rules of Chapter 9 applied — task commands first, layout recompute, callbacks,
  then your handler. Tests therefore exercise the *real* pipeline, not a bypass.
- **Deterministic, synchronous, instant.** No sleeps, no frame timing, no flakiness.
  A test that needs "the dialog was answered" pushes a `DialogResponse`.
- **The wake hook is real.** When a background thread finishes work, it has to
  wake the sleeping event loop. Mock does this with a condition variable (a
  standard "sleep until someone signals" tool), so `wait_event` returns promptly
  when a worker posts, and tests can check cross-thread behavior quickly.

## Recorded feature state

Beyond the widget graph, Mock records the feature interactions that have no visual
representation:

| Feature | Mock records | Typical assertion |
|---|---|---|
| `show_confirm_dialog` | `(token, title, message)` requests | Dialog was requested for the right action; push `DialogResponse { token, confirmed }` to answer |
| `attach_context_menu` | `WidgetId → MenuId` associations | The binding exists; dispatching a `MenuItemSelected` reaches routes |
| `set_row_drag` | flags on the spec | Source/target wiring per widget |
| `set_selected_indices` | selection metadata + multi-select mode | Events report the full set |
| `data_dir` | temp directory | Persistence tests sandbox cleanly |

This is the pattern to extend when a new feature lands: store the *intent* in Mock's
state so headless tests can assert on it. It is also why Mock sometimes grows fields
that no native lane has — it is the reference semantics for the *feature*, not a
simulator of any one platform.

## What Mock proves — and what it cannot

A clear line is required, and the repository draws it explicitly.

**Mock proves:**

- The shared model's semantics: guards, defaults, state updates, ordering rules
  (layout recompute, callback precedence, task drains).
- Application logic: every core rule, every flow, every persistence round trip —
  through the real `Ui` pipeline.
- Contract completeness: a new `WidgetKind` or setter either works on Mock or fails
  the suite; backends are measured against a reference that never gets "too busy to
  update."

**Mock cannot prove:**

- Native behavior: that `SetWindowTextW` shows the text, that GTK's signal emitted,
  that AppKit's selector chain resolved. That requires the lane's own tests — this
  is why the test matrix has `MATRIX` cells per OS (Chapter 24).
- Visual correctness: pixels, theming, DPI. That is the screenshot system's job
  (Chapter 25).
- Real timing and input paths: IME composition order, accelerator interception,
  focus transitions from real users. Mock asserts the *contract*; lanes prove the
  *mechanics*.

The book's recurring phrase "Mock is a semantic oracle" compresses the distinction:
oracle for *meaning*, not for *rendering*. A bug that reproduces on Mock is a bug in
the shared model or the app; a bug that does not reproduce on Mock but appears on a
lane is (almost always) a backend implementation bug — and having that fork in the
road named saves hours of debugging.

## Using Mock in your own application tests

If you adopt one habit from this chapter, make it this: **write your application's
tests against Mock from day one.** The recipe, drawn from the repository's own
suites:

1. Extract your core (Chapter 6) so the rules are testable without widgets.
2. For widget-level behaviors, build the graph on `MockBackend::default()`,
   push events, drive `dispatch_events`/`run_routed`, and assert on `ui.widget(id)`,
   `ui.widget_count()`, and `backend()` state.
3. For flows, write a `mock_<app>` walkthrough binary with PASS/FAIL scenarios;
   register it in your test scripts so CI runs it.
4. Keep native-lane verification separate and explicit: a checklist of what you
   verify by eye or by screenshot per platform (Chapters 24–25 give the model).

The payoff compounds: because the mock walkthroughs run everywhere in seconds, the
project's maintainers catch regressions before any native lane is even built — and
the same binaries serve as executable documentation of what each application does.

## Summary

- Mock is a complete `Backend` with no screen. It is on by default through the
  `full` feature and keeps a store of widget specs, a list of what is shown, an
  event queue, and a record of feature requests such as confirm dialogs.
- It is the answer key: when two lanes disagree about what something means, the
  Mock test decides.
- The repository tests on three levels: small unit tests on the shared model,
  functional flows (including a canary test that must touch every widget kind),
  and full app walkthroughs that print PASS or FAIL.
- Pushed events go through the same pipeline your app uses, in the same order, and
  Mock's fake clock lets timer tests finish without waiting.
- Mock proves meaning and app logic. It cannot prove that a real control drew the
  right pixels or that real keyboard input arrived; that is the job of the
  platform lanes and the screenshots.
- For your own app, the habit is simple: test the core, test the widget graph on
  Mock, and keep a `mock_` walkthrough that CI runs on every change.

## Try it

1. Write a Mock-based test for your own app that asserts an ordering rule from
   Chapter 9: push a `WindowResized` plus a `Clicked` in one batch, register a
   layout root, and verify recompute-before-handler.
2. Add a scenario to a `mock_*` walkthrough in this repository (pick the one closest
   to your app) and run it with default features. Fix its exit code if the scenario
   fails — that is the CI-visible behavior.
3. Deliberately introduce a silent no-op in a small throwaway `Backend` impl
   (return `Ok(())` from `set_text` without recording anything), route a test
   through it, and observe which Mock-shaped assumption breaks. This is why the
   project forbids silent no-ops.

*Sources:* `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-core/src/windowing.rs`,
`crates/native-gui-core/src/drag.rs`, `crates/native-gui-core/src/timer.rs`,
`crates/native-gui/tests/functional_flow.rs`, `docs/quality/test-plan.md`,
`apps/native-gui-examples/examples/mock_demo.rs`, `apps/native-gui-examples/examples/mock_widget_*.rs`, `apps/native-gui-examples/examples/mock_*.rs`.

**Next:** [Chapter 19 — Win32: Real Controls on Windows](ch-19-win32-backend.md) →
