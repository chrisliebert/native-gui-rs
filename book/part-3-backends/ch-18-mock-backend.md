# Chapter 18 — The Mock Backend

![Chapter 18 Illustration](../media/ch18-1792464104997-2f076b6f.jpg)

> **The Faceless Ally**  
> *Around a stone chamber table illuminated by a wrought-iron chandelier, battle-hardened commanders and mystics seat a mysterious ally. Clad in a dark cowl, the figure possesses no flesh or features—only hollow darkness and two piercing white points of light. It speaks no words and draws no blade, yet mirrors every command and seal with dispassionate, infallible fidelity.*
>
> **The Engineering Reality**  
> The Mock backend is the headless phantom of Native GUI. It implements every single method of the `Backend` trait without touching an OS window server or graphics card. This enables lightning-fast automated headless testing, event playback, CI verification on servers without displays, and deterministic assertion of widget trees.

Every GUI project eventually wishes it could test the GUI without the GUI. This
project did something unusual: it built that wish into the architecture as a
first-class lane — `MockBackend` — and then made every other backend prove itself
against it. This chapter explains what Mock is, what it can and cannot prove, and how
to use it the way the repository does: as the semantic reference, the test harness,
and the project's single most load-bearing quality instrument.

**In this chapter:**

- What Mock is: a complete `Backend` implementation with no display.
- The widget graph it maintains and how tests inspect it.
- Event injection: `push_event` and the dispatch paths under test.
- Feature behaviors: context-menu associations, confirm requests, wake hook.
- GPU capability profiles and deterministic degradation simulation (CAP-026).
- What Mock proves (and what only a real lane can prove).
- The repository's testing idioms, from unit tests to mock walkthroughs.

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
semantic oracle — when backends disagree, the Mock test is the contract.*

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

For CAP-026, Mock reports every GPU capability by default; a test can replace
that profile with `set_gpu_surface_capabilities`. When a fixture disables
`vulkan_surface`, `Ui::set_gpu_degradation_policy` selects strict failure,
diagnostic-placeholder simulation, or 2D-canvas simulation. The fallback policy
is recorded per widget, `Ui::is_gpu_degraded` reports successful degradation,
and the 2D path accepts `set_canvas_scene`. This proves shared control flow; it
does not prove native placeholder pixels or a native GPU driver.

## Window sessions, MIME drags and virtual time

The CAP-008/009/010 foundations use Mock to test behavior before native support
exists. Window options round-trip through `Ui::set_window_options`; popup
sessions dismiss once on user/system actions and stay silent for programmatic
hide/remove/dismiss. Splashes use `WindowRole::Splash` plus `Ui::show`.
Native window extensions remain B-1046.

Text/custom-MIME drags accept bounded payloads, negotiate target kinds/effects
and permit one active session. Mock emits ordered phases and exactly one terminal
drop or cancellation. The old row/file event shapes stay intact. Native
sessions remain B-1047; bounded RGBA storage landed in B-1048, but drag previews
remain unavailable.

You construct `ImageData` from exact row-major RGBA8 pixels and load it through
`Ui::load_image_resource`. Mock retains the pixels for readback under a stable
`ImageResourceId`. Positive dimensions, checked arithmetic, a 64 MiB per-image
limit and a 256 MiB per-Ui live-byte limit protect the provider boundary.
Release removes the resource; refusal preserves it and failed loads consume
no id. Native providers still refuse with `image_resource_rgba`. These handles
are not yet accepted by Image widgets or drag previews.

Mock motion uses `Ui::start_motion(widget, MotionSpec { duration })` over
coalesced widget timers (B-1050). The first deadline is `min(duration,16 ms)`;
later ticks use a 16 ms cadence, yielding linear `MotionTicked` progress and
one `MotionFinished` after progress reaches 1.0. You can advance the same
virtual clock to test completion without sleeping. Cancellation or widget
removal purges pending events; hiding preserves motion. Native motion remains
unsupported (`ui_motion`), and animated-image playback remains B-1051.

You advance Mock time explicitly, without sleeping. This verified fragment
mirrors `crates/native-gui-core/src/timer.rs`:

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
fires on teardown. This proves timing semantics, not native run-loop latency:
native timers, motion and animated-image playback remain B-1049/B-1050/B-1051.

## The testing idioms

Three levels of testing use Mock, and each has a canonical shape in this repository.

### Level 1: unit tests on the shared model

Inline `#[cfg(test)]` modules in `crates/native-gui-core/src/widgets.rs` and `crates/native-gui-core/src/ui.rs` use
`MockBackend::default()` to exercise setters, guards, and state:

<!-- sample: standalone crate=native-gui -->
```rust
#[test]
fn set_tree_items_populates_tree_view_and_rejects_others() {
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
- **The wake hook is real.** Mock implements the `UiProxy` wake hook with a condvar
  (`B-149`), so `wait_event` returns promptly when a worker posts — tests can assert
  cross-thread behavior without production time scales.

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

- Mock is a full, always-compiled `Backend` implementation with no display: spec
  store, shown set, event queue, and recorded feature state.
- It is the semantic oracle: when lanes disagree, Mock's tests define the contract.
- Three testing levels: shared-model unit tests, functional flows (with a
  every-kind canary), and application walkthroughs with PASS/FAIL scenarios.
- Event injection flows through the real pipeline, including ordering rules and the
  worker wake hook (condvar), so tests are faithful and deterministic.
- Mock proves semantics and application logic; it cannot prove native mechanics,
  pixels, or real input paths — those belong to the matrix lanes and screenshots.
- Adopt the habit: core tests + Mock graph tests + a mock walkthrough for your own
  applications.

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
`examples/mock_demo.rs`, `examples/mock_widget_*.rs`, `examples/mock_*.rs`.

**Next:** [Chapter 19 — Win32: Real Controls on Windows](ch-19-win32-backend.md) →
