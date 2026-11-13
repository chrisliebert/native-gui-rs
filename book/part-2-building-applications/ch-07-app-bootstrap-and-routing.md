# Chapter 7 — App Bootstrap and Typed Routing

![Chapter 7 Illustration](../media/ch07-1792459702858-0e04dbcc.jpg)

> **The Hollow Bell**  
> *High in a stone belfry under a pale moon, a woman kneels upon the cold flagstones to unlock a weathered metal dispatch box. An immense cracked bronze bell looms in silence overhead. Behind her, phantom sketches of railroad tracks and paper boats evoke journeys planned and pathways charted, waiting for the bell to toll and set the station into motion.*
>
> **The Engineering Reality**  
> The bell has not rung yet; she is still opening the box of instructions. Every app has a moment like that before its first event arrives. This chapter is about that moment and what follows it: the three methods of the `App` trait, the fixed order in which `app::run` handles each event, `Routes` for turning widget events into your own messages, and `Bindings` for writing to widgets only when something actually changed.

Chapter 3 showed the first app; this chapter explains the machinery behind it and the
developer-experience layer (`DX`) the project built on top: the `App` trait's exact
contract, the `Routes` message system and its precedence rules, and `Bindings`, the
change-only writer that keeps idle frames free of native churn. This is the chapter
that turns "I can run an example" into "I can structure an application."

**In this chapter:**

- The `App` trait: `build`, `update`, `finish`, and `AppFlow`.
- What `app::run` guarantees about ordering.
- `Routes<M>`: registration flavors, ignore-by-default, replacement semantics.
- Callback-versus-route precedence, demystified.
- `run_routed` / `dispatch_routed` for apps that own their loop.
- `Bindings`: zero-write idle frames and the one-way rule.

## The `App` trait

```mermaid
flowchart LR
    INPUT[Native or Mock event] --> UI[Ui dispatch]
    UI --> CALLBACKS[Registered callbacks]
    CALLBACKS --> ROUTES[Routes translate]
    ROUTES --> UPDATE[App update]
    UPDATE --> MODEL[Application model]
    MODEL --> SETTERS[Ui setters]
    SETTERS --> NATIVE[Native controls]
```

*Figure 7.1: Typed routing turns normalized events into application messages; only the `Ui` setters cross back to the backend.*

The `App` trait (`crates/native-gui/src/app.rs`) is three methods and one enum — and every one of them earns its place:

```rust
pub trait App<B: Backend> {
    /// Builds the widget tree and returns the root window to present.
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId>;

    /// Handles one dispatched event. Default: ignore everything.
    fn update(&mut self, _ui: &mut Ui<B>, _event: UiEvent) -> GuiResult<AppFlow> {
        Ok(AppFlow::Continue)
    }

    /// Runs once after the loop ends (window close or AppFlow::Exit).
    fn finish(&mut self) {}
}
```

**`build` returns the window.** Not any widget: `run` rejects a non-window root with
a typed error, because it must show and later track exactly one root. The interior of
the tree is your business; the root is the contract.

**`update` receives `&mut Ui`.** This is the difference between a callback and an
event handler: your handler can *act* — set text, disable buttons, show dialogs —
without stashing a reference or deferring the mutation. It runs after the
library-side bookkeeping (more below), and its return value controls the loop:

```rust
pub enum AppFlow {
    #[default]
    Continue,
    Exit,               // stop after this event; run() then calls finish()
}
```

**`finish` is the place for last words.** Save the session, flush a log, stop a
worker. It runs exactly once, after the loop, including on the `Exit` path.

### What `run` guarantees

`app::run(title, app)` performs one startup normalization and owns one loop with a
fixed ordering you can rely on:

1. Construct the backend for the compile-time features (`gtk4::init()` on the GTK
   lane, the `NativeGuiApp` window class on Win32, the AppKit construction on
   macOS, Mock without a feature).
2. Call `build`; validate the root is a window; apply `title`; `show` it.
3. For each event, in order: apply queued background commands (`UiProxy` posts,
   Chapter 15) → recompute the layout root if a resize is pending (Chapter 8) →
   update focus bookkeeping → run registered `Ui::on_*` callbacks → hand the event
   to `update`.
4. On `AppFlow::Exit` or window close: call `finish`, tear down, return.

On desktop and headless lanes (Win32, GTK4, Cocoa, and Mock), the same four steps run synchronously in a blocking loop until the window closes or `AppFlow::Exit` is returned; only step 1 differs, compiled once per build. The WebAssembly substrate (`crates/native-gui-web`) scopes out this blocking lifecycle: because browsers forbid blocking the UI thread, `app::run` on wasm32 mounts the DOM hierarchy, installs a cooperative `requestAnimationFrame` callback to drain queued events, and returns control immediately to the browser runtime (Chapter 41).

> **Honesty.** On desktop lanes, `run` drives a *blocking* native event loop (`Ui::run_until_closed`). On WebAssembly, `app::run` registers a cooperative frame pump and returns before application exit. Application lifecycle and backgrounding remain the responsibility of the host application.

## Typed routing with `Routes<M>`

As applications grow, `match event { UiEvent::Clicked { widget_id } if widget_id ==
save => ... }` accumulates two failure modes: id comparisons multiply, and adding a
widget means touching the match. `Routes<M>` replaces both with a table: widget ids
and menu item ids in, your own message type out.

Define your messages first — an ordinary enum, `Clone + 'static`:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::prelude::*;

#[derive(Clone)]
enum Msg {
    Save,
    Rename(String),
    Quit,
}
```

Register routes at build time. Three registration methods cover the shapes you meet
most (`on`, `on_menu`, `on_event`); `on_any` and `on_menu_event` handle the rarer
cases:

```rust
let mut routes = Routes::new();

routes.on(save_button, Msg::Save);                       // fixed message, user actions only
routes.on_menu(menu_save_as, Msg::Save);                 // menu item → message

routes.on_event(name_input, |event| match event {        // payload-aware
    UiEvent::TextSubmitted { text, .. } => Some(Msg::Rename(text.clone())),
    _ => None,
});

routes.on_event(window, |event| match event {            // lifecycle as a message
    UiEvent::WindowClosed { .. } => Some(Msg::Quit),
    _ => None,
});
```

Four semantics to internalize, each documented in `crates/native-gui-core/src/routes.rs`:

- **Ignore-by-default.** An event whose widget or menu id has no route — or whose
  mapper returns `None` — translates to `None` and never reaches your handler. You
  cannot "forget" to handle an event; unhandled is the resting state.
- **`on` answers actions, not traffic.** A fixed route fires for action events
  (`UiEvent::is_action`: click, activation, Enter, toggle, selection or value
  change). Focus changes, raw keys, pointer and hover events addressed to the same
  widget are ignored, so focusing a Quit button never quits and one click is one
  message. `on_any` keeps the every-event behaviour for the rare case you want it.
- **Registering the same id twice replaces the earlier route.** The table is a map
  keyed by id, not a callback list. Re-`on` a widget to change its message.
- **`translate` is pure.** It borrows an event and returns `Option<M>`; no UI is
  touched. That purity is what makes routing testable:

```rust
assert!(matches!(
    routes.translate(&UiEvent::Clicked { widget_id: save_button }),
    Some(Msg::Save)
));
```

An application's `update` therefore reads like a reducer — messages in, state out:

```rust
fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
    match self.routes.translate(&event) {
        Some(Msg::Save) => { /* ... */ }
        Some(Msg::Rename(name)) => { /* ... */ }
        Some(Msg::Quit) => return Ok(AppFlow::Exit),
        None => {}
    }
    Ok(AppFlow::Continue)
}
```

### Precedence: callbacks first, routes second, both fire

Applications accumulate two event mechanisms: the older callback registration
(`Ui::on_window_close`, `Ui::on_menu_item_selected`) and routes. The contract between
them is explicit in `crates/native-gui-core/src/routes.rs` and worth memorizing:

> Layout-root recompute and focus bookkeeping run first; then the callbacks
> registered through `Ui::on_*`; then the event is translated. **A callback and a
> matching route both run for the same event (callback first).**

So you never choose between worlds: a close callback can update a "last saved"
timestamp while the route turns `WindowClosed` into `Msg::Quit`; the callback runs
first, the route exits the loop. What does *not* happen is any queueing between
mechanisms — both run synchronously for the same event.

### Routing without `App`: `run_routed` and `dispatch_routed`

The routed runners are free functions on `Ui`, usable when you own the loop or the
construction:

```rust
ui.run_routed(&routes, |ui, msg| {
    match msg {
        Msg::Save => { /* ... */ }
        Msg::Quit => return Ok(LoopFlow::Exit),
        _ => {}
    }
    Ok(LoopFlow::Continue)
})?;
```

`LoopFlow` mirrors `AppFlow` for this lower-level API, and `dispatch_routed` is the
single-pass variant for frames you drive yourself (or in tests). The full menu of
runners — `dispatch_events`, `dispatch_events_with`, `run_until_closed`,
`run_until_closed_with`, `run_routed`, `dispatch_routed` — is cataloged with its
ordering contracts in Chapter 9.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Declarative UI demo on Windows Win32](../../docs/screenshots/windows/widgets/gui_declarative_demo.png)](../../docs/screenshots/windows/widgets/gui_declarative_demo.png)<br><sub>Win32 Native</sub> | [![Declarative UI demo on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_declarative_demo.png)](../../docs/screenshots/macos/widgets/gui_declarative_demo.png)<br><sub>Cocoa AppKit</sub> | [![Declarative UI demo on Linux GTK4](../../docs/screenshots/linux/widgets/gui_declarative_demo.png)](../../docs/screenshots/linux/widgets/gui_declarative_demo.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 7.2: Declarative UI application tree demonstrating typed routing and reactive bindings across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_declarative_demo).*

## Bindings: zero-churn idle frames

Every `Ui::set_*` call is a native operation. Setting a label to the string it
already displays is not free: on real toolkits it costs a cross-boundary call and,
worse, can disturb user-visible state — resetting scroll, interrupting hover, or
breaking an in-progress IME composition in an input.

`Bindings` (DX-005, `crates/native-gui-core/src/bindings.rs`) remembers the last value written per widget
and performs the setter only when the value actually changed:

```rust
use native_gui::prelude::*;

let mut bindings = Bindings::new();

// A render pass: call these as often as you like.
bindings.text(ui, status_label, &model.status_line())?;
bindings.value(ui, progress, model.percent())?;
bindings.enabled(ui, save_button, model.is_dirty())?;

// Run the same three lines again with unchanged values, then:
assert_eq!(bindings.writes(), 3);   // the first pass wrote all three
assert_eq!(bindings.skipped(), 3);  // the second pass wrote nothing
```

The bookkeeping surface is small and deliberate:

| Method | Writes |
|---|---|
| `text(ui, id, value)` | label/button/input text |
| `checked(ui, id, value)` | checkbox/radio state |
| `value(ui, id, value)` | slider/spin/progress numeric value |
| `enabled(ui, id, value)` | enable/disable |
| `rows(ui, id, rows)` | data list/grid row content |
| `writes()` / `skipped()` | counters, for tests and diagnostics |
| `clear()` | forget all caches — the next pass rewrites everything |

Use `clear()` after mutating widgets *outside* the bindings (loading a new document
into a text area, for example), otherwise the cache will lie and suppress your next
write.

### The one-way rule — and why two-way text binding is absent

`Bindings` is deliberately **one-way: model → widget.** Two-way text binding
(writing `TextChanged` events back into the model, then echoing the model back into
the widget) is *not provided*, and the reason is documented in the module:

> The IME echo rules from B-016/B-225/B-228 must settle first, because writing text
> into a focused input can reset an in-progress composition.

This is the same pattern at API scale: rather than ship a convenient
two-way binding that silently breaks CJK input on some lanes, the project ships the
safe half and tracks the hard half in the backlog. Your takeaway as an application
developer: keep the model authoritative, treat widget text events as *input
proposals* processed by your core, and write back only what the core decided —
`Bindings` makes that pattern cheap.

## The prelude

Every modern example begins with one line:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::prelude::*;
```

The prelude re-exports the day-to-day vocabulary — `Ui`, `Backend`, `WidgetKind`,
`WidgetId`, `UiEvent`, `GuiResult`, `App`/`AppFlow`/`app`, `Routes`, `Bindings`,
`Signal`, `MockBackend`, `LoopFlow`, menu ids, `AlertLevel`, `Color`,
`ContainerDirection`, and the label presentation enums `LabelAlignment` and
`LabelWrap` — and deliberately *excludes* specialized models. `Theme`,
`AccessibleRole`, `ImageFit`, and the property model are imported explicitly, so a
reader of your file can see which subsystems it depends on. Steering by prelude
content is a useful review habit in this codebase: a file that imports
`AccessibilitySpec` is a file that cares about accessibility.

## Putting it together

The canonical structure of a mid-sized application, combining everything in this
chapter:

```rust
use native_gui::prelude::*;

#[derive(Clone)]
enum Msg { Load, SaveAs, Quit }

struct App_ {
    routes: Routes<Msg>,
    bindings: Bindings,
    model: MyModel,          // your core, in its own module
    // widget ids captured in build
    status: WidgetId,
}

impl<B: Backend> App<B> for App_ {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        // Fragment: create widgets, run layout, register routes, capture ids.
        // The complete body lives in the notepad and todo-board examples.
        let window = ui.create(WidgetKind::Window, Some("My App"))?;
        // ... more widgets, layout, and routes ...
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match self.routes.translate(&event) {
            Some(Msg::Quit) => return Ok(AppFlow::Exit),
            Some(_) => { /* delegate to model methods */ }
            None => {}
        }
        // render step: model -> widgets, change-only
        self.bindings.text(ui, self.status, &self.model.status_line())?;
        Ok(AppFlow::Continue)
    }

    fn finish(&mut self) {
        // final save / teardown
    }
}
```

Note the division of labor: routes decide *what*, model methods decide *how*, and
bindings do the *writing* — each piece small enough to test. Part V's case studies
are this skeleton at scale.

## Summary

- `App<B: Backend>` is `build` (return the root window), `update` (events with
  `&mut Ui`, returning `AppFlow`), and `finish` (teardown).
- `app::run` normalizes platform startup, owns the loop, and enforces a fixed
  ordering: task commands → layout → focus → callbacks → `update`; then `finish`.
- `Routes<M>` maps widget/menu ids to your messages; ignore-by-default; last
  registration wins; `translate` is pure and unit-testable.
- Callbacks and routes both run for the same event, callback first — by contract.
- `Bindings` performs native writes only on change, making idle frames free; it is
  one-way by design, with two-way text binding explicitly deferred until IME echo
  rules are settled.
- The prelude is curated: if you need a model from outside it, import it visibly.

## Try it

1. Extend `first_app` with a toggle: a `Checkbox` routed via `on_event` that maps
   `Toggled { checked }` to a message, and an `update` arm that reflects the state in
   the label. Confirm that `routes.translate` handles both events in a pure unit
   test without a `Ui`.
2. Add `Bindings` to the same app and assert (with `writes()`/`skipped()`) that a
   redundant `update` pass performs zero widget writes.
3. Read `crates/native-gui-core/src/routes.rs`'s precedence section and construct a tiny scenario where a
   close callback and a `WindowClosed` route both fire; order the effects in your
   handler so the callback's work is observable from the route's message.

*Sources:* `crates/native-gui/src/app.rs`, `crates/native-gui-core/src/routes.rs`, `crates/native-gui-core/src/bindings.rs`, `crates/native-gui/src/prelude.rs`,
`crates/native-gui-core/src/ui.rs` (runner methods), `apps/native-gui-examples/examples/first_app.rs`, `apps/native-gui-examples/examples/dx_api_prototype.rs`.

**Next:** [Chapter 8 — State, Lifecycle, and Layout](ch-08-state-lifecycle-layout.md) →
