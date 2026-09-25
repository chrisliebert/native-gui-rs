# Chapter 8 — State, Lifecycle, and Layout

An application has three kinds of state, and confusing them is the most common source
of GUI bugs: your **model** (what the app knows), the **widget states** the library
tracks (what the user sees and can touch), and the **layout** derived from both (where
things sit). This chapter gives each its own section, its own tools, and the rules
for keeping them in step — including the one rule that eliminates most wasted work:
write to widgets only when the value changed.

**In this chapter:**

- Your model: where it lives and how it talks to the UI thread.
- `Signal<T>`: reactive state for the UI thread, and its bridge to widgets.
- The application lifecycle: build, show, loop, close, finish.
- The layout engine: Taffy behind `compute_layout` and `set_layout_root`.
- The declarative builder: describing a window as data (`ui.render`).
- The sync discipline: dirty flags, `Bindings`, and per-frame costs.

## Your model and the UI thread

The library's model of state ownership is blunt and healthy: **the UI thread owns
everything the widgets touch.** There is no cross-thread widget mutation, no
`Send` widget handle, no hidden lock. Concretely:

- `Ui<B>` is not `Send`; backends manage thread-affine native resources.
- Application state touched from event handlers lives on the UI thread.
- Work on other threads communicates *values* back through the `UiProxy` command
  queue (Chapter 15), which the event loop drains on the UI thread.

This boundary is worth internalizing early. Every pattern in this chapter — signals,
bindings, dirty flags — exists to make single-threaded UI updates predictable while
still letting you use all your cores for the work that is not UI.

## `Signal<T>`: reactive state for the UI thread

`src/state.rs` provides a small observable value: `Signal<T>` holds a value and
notifies subscribers when the value changes.

```rust
use native_gui_rs::state::Signal;

let counter = Signal::new(0i32);

counter.subscribe(|value| {
    println!("counter is now {value}");
});

counter.set(1);              // notifies: value changed
counter.set(1);              // silent: no change, no notification
counter.update(|n| *n += 1); // mutate in place; notifies once if changed
```

Semantics that matter in practice:

- **Change-gated.** `set` and `update` notify only when the value actually changed
  (`T: PartialEq`). Redundant writes are free and silent.
- **Synchronous.** Listeners run inside the `set`/`update` call, on the calling
  thread — no deferral, no runtime. Predictable, and the source of the rule below.
- **UI-thread-only.** `Signal` is `Rc`-based: not `Send`, not `Sync`. A background
  thread *cannot* hold one, by construction.

### Bridging signals to widgets

Because listeners run synchronously and the UI thread owns widgets, the direct route
(signal listener → `ui.set_text`) only works when the signal is updated on the UI
thread. The moment updates arrive from workers, the listener must post through a
`UiProxy` instead:

```rust
let proxy = ui.task_proxy();                 // Send handle, bounded queue
let label_id = label;

let counter = Signal::new(0i32);
counter.subscribe(move |value| {
    let _ = proxy.set_text(label_id, value.to_string());   // queued
});

counter.set(1);
ui.dispatch_events(|_| {})?;    // the queue drains on the next event-loop turn
assert_eq!(ui.widget(label_id).and_then(|s| s.text.clone()), Some("1".into()));
```

The queue is **bounded**, and the failure mode is deliberate: a post after teardown,
or onto a full queue, returns `TaskSendError` instead of blocking or panicking — a
listener degrades gracefully and the UI thread is never stalled by a hot producer.
The full background-work story — `UiProxy` capabilities, `TaskEvent` lifecycle,
wake hooks — is Chapter 15.

When do you reach for `Signal` versus a plain struct? Rule of thumb from this
codebase: use `Signal` when a value has *multiple independent views* (a status line,
a progress bar, a menu enablement) that must all track changes without the owner
knowing about them; use a plain struct when the owner is the sole reader and the
render pass already visits every widget (`Bindings` handles the write-side
efficiency either way).

## Lifecycle

The application lifecycle, with the state-transition triggers that matter:

```mermaid
stateDiagram-v2
    [*] --> Constructing: app::run / Ui::new
    Constructing --> Built: App::build (widget graph, unshown)
    Built --> Presented: show(root window)
    Presented --> Presented: events (update/setters/layout)
    Presented --> Closing: close request or AppFlow::Exit
    Closing --> Finished: finish() + teardown
    Finished --> [*]
```

*Figure 8.1: The application lifecycle. `build` and `finish` are structural
boundaries — nothing user-visible exists before `show`, and nothing may touch
widgets after the loop except `finish`'s own persistence calls.*

Three lifecycle details to know beyond the shape:

- **Widgets are constructed before they are shown.** `create` builds native controls
  immediately — an `HWND` exists the moment you create a `Button` on Windows — but
  nothing appears until a window is shown. Populating before showing is both allowed
  and cheaper (no flicker, no intermediate paints).
- **The layout root is registered after `show`.** `ui.set_layout_root(window)?` tells
  the loop which window's layout to recompute when that window resizes. Register it
  once, in the same breath as `show`.
- **Close interception is opt-in.** By default a close request tears the window down
  and ends the loop. With `Ui::set_close_guard(window, true)`, the OS close request
  becomes a `UiEvent::CloseRequested` and the window *stays open* until your app
  approves the close (`B-350`/PA-101f flow; Chapter 11 covers the pattern —
  unsaved-changes protection). If the lane cannot intercept close requests, the guard
  call returns `UnsupportedCapability` — it will not silently fail to guard.

## Layout

Layout spans three layers you meet in this order: the Taffy engine, the
`Ui::compute_layout` entry point, and the `declarative` builder that hides both.

### The engine

The library embeds [Taffy](https://github.com/DioxusLabs/taffy), a flexbox-style
layout engine with a Rust API. Each `WidgetSpec` that participates in layout gets a
Taffy node; `Ui::compute_layout(root, width, height)` resolves the tree to concrete
rectangles and applies them to the backend:

```rust
ui.compute_layout(window_id, 600.0, 480.0)?;   // resolve at this viewport size
```

You rarely call this yourself — but knowing it exists explains two behaviors you
will observe:

- **Resizes recompute automatically when a layout root is registered.** The runner
  checks for pending `WindowResized` events and calls `compute_layout` before your
  handler runs. That is why modern examples have no resize arms at all.
- **Leaf widgets can report natural sizes.** `Backend::natural_size(widget_id)`
  lets a lane tell the engine a control's intrinsic size; the engine seeds leaf
  styles with it so auto-sized rows and labels get real heights instead of zero.
  This is layout's version of the honesty principle: a lane that cannot measure
  returns `None` and the flex style stands.
- **App-requested sizes survive the pass.** `Ui::set_size` pins the request into
  the widget's Taffy style, so a later `compute_layout` pass keeps it — computed
  geometry is pass output and never overwrites an app request, and imperative,
  creation-time, and declarative sizing all lay out alike (`B-552`).

### The declarative builder

`src/declarative.rs` is a small builder that turns a whole window into data and
lowers it into `create`/`attach` calls. You have seen it in the notepad example; here
is its anatomy. A `Node` carries a kind, optional text, children, an optional id
output slot, an optional background color, a container direction, and a full Taffy
`Style` — exposed through builder methods that name layout concepts rather than
Taffy enum paths:

```rust
use native_gui_rs::declarative::{Container, DeclarativeUi, Label, TextArea, Window};

let mut window_id = native_gui_rs::WidgetId(0);
let mut input_id = native_gui_rs::WidgetId(0);

let mut app = Window::new("Declarative Demo")
    .bind_id(&mut window_id)
    .padding(12.0)
    .child(
        Container::vertical()
            .percent_size(1.0, 1.0)
            .gap(8.0, 8.0)
            .child(Label::new("Type something:"))
            .child(TextArea::new("").bind_id(&mut input_id).flex_grow(1.0)),
    );

ui.render(&mut app)?;   // creates and attaches every node, fills bound ids
```

The method vocabulary is deliberately Taffy-shaped, and each method is one flex
concept: `size` / `percent_size` (dimensions), `flex_grow`, `flex_direction`,
`flex_wrap`, `align_items`, `justify_content`, `align_content`, `gap`, `padding`.
`bind_id(&mut id)` is the escape hatch you will use constantly: it captures the
generated `WidgetId` into a local so your event code can compare against it.

`Node` also accepts raw Taffy styles for anything the builders do not cover; the
`style` field is public. When a layout idea is expressible in Taffy but not yet in
the builder language, you are never blocked — and "the builder gained a method for
it" is a perfectly good library improvement to file.

### The `ui!` and `menu!` macros

The builder above is the *dynamic* path: you construct a `Node` tree per render,
with flex style attached. For the part of an app that never varies — the window and
the fixed controls — `src/declarative.rs` also ships two statement macros that lower
to the same `create`/`attach`/`set_*` calls and bind ids in your scope. `ui!` takes
literals (it is a static tree, not a template language), and any node may carry an
attribute group that maps one-to-one onto the `Ui::set_*` API:

```rust
use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Color, Ui};

let mut ui = Ui::new(MockBackend::default());

native_gui_rs::ui! { ui =>
    window root: "Demo" => {
        label status (tooltip: "Current count"): "Counter: 0",
        container panel (direction: horizontal, gap: 6, padding: 12, bg: Color::rgb(24, 28, 34)): {
            button increment: "+1",
            progress_bar load (value: 40),
        },
    }
}

native_gui_rs::menu! { ui => root:
    file "File" {
        quit "Quit" @ "Ctrl+Q",
    },
}
// `root`, `status`, `increment`, `load`, and `quit` are ordinary ids from here on.
```

The attribute vocabulary is the setting API itself: `size: (width, height)`,
`tooltip: "<literal>"`, `enabled: <bool>`, `checked: <bool>`, `value: <i32>`,
`direction: horizontal|vertical`, `gap: <i32>`, `padding: <i32>`, and
`bg: <color expr>` each expand to the setter of
the same name, so the guard rules you already know apply unchanged — an attribute a
kind does not accept panics with a `ui!:` message, exactly like a wrong kind does.
`menu!` builds the bar from submenu blocks and `<id> "<label>" @ "<shortcut>"`
items, attaches it to the window you name, and binds every submenu and item id so
`on_menu_item_selected` can match them.

One difference matters in practice. `flex_grow`, wrapping, and per-axis gaps stay on
the `Node` path — the macros deliberately keep the static-tree contract and do not
grow into a layout language. `gap`/`padding` are the exception because the shared
model now owns them: uniform logical pixels on flow containers (`Container`,
`GroupBox`), with the taffy tree kept in sync so computed layouts agree, GTK box
`spacing` plus a CSS padding rule on the Linux lane, and the Win32 planner's flow
gap and content inset (Chapter 19). And because `ui!` is
`macro_rules!`, its mistakes are token-level: the compiler points at the offending
tokens rather than at a typed diagnostic. That trade is why `Node` remains the
dynamic API and the macros are an ergonomic layer over it, not a replacement.

### The Coordinate Space Isomorphism

A critical complexity in the layout lifecycle is the impedance mismatch between the platform coordinate spaces. `native-gui-rs` uses a **Strict Logical Pixel** model in its layout engine (Taffy). However:
- **Win32** uses physical pixels by default and relies on Per-Monitor (v2) DPI awareness — the embedded example manifest declares `dpiAware`/`dpiAwareness` PerMonitorV2 and `Win32Backend::new` applies `SetProcessDpiAwarenessContext` best-effort for library hosts and test binaries, so a window reports the display's DPI (`B-559`) — meaning the `Backend` must scale Taffy's logical output by the specific `HWND`'s DPI scaling factor at rendering time. Sub-pixel remainders are rounded according to the "Coordinate Space Isomorphism Theorem" to prevent cumulative gap drift.
- **GTK4** strictly uses logical CSS pixels, so the layout engine's coordinates map 1:1, delegating all physical scaling to the Wayland/X11 compositor.
The shared model bridges this gap by never exposing physical coordinates to the user. All user-supplied values (e.g., `set_position(x, y)`) are logical, and the boundary enforces a one-way mapping to the native representation during the backend's `apply_layout` phase.

> **Platform note.** A few container behaviors are native per lane: GTK containers
> are `gtk::Box` inside `gtk::ScrolledWindow` (scrolling via `set_container_scroll`),
> Win32 containers are custom-class windows re-laid-out on resize. The rectangles
> computed are identical — the engine is shared — but *when* native layout runs
> differs, which is why the layout-root mechanism exists at all.

![Container directions layout demonstration](../../docs/screenshots/windows/widgets/gui_widget_container_directions.png)
*Figure 8.2: Container layout with horizontal and vertical stacking on Windows Win32 (gui_widget_container_directions).*

![Scrollable container viewport](../../docs/screenshots/windows/widgets/gui_widget_container_scroll.png)
*Figure 8.3: Scrollable container viewport with native scroll bars (gui_widget_container_scroll).*

![Split pane container with adjustable divider](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png)
*Figure 8.4: Split pane layout container with draggable pane divider (gui_widget_split_pane).*

## The sync discipline

The last piece of the state story is how model changes reach widgets without waste.
Three layers, used together:

1. **Dirty flags in the core.** The todo board example rebuilds only columns whose
   data changed, and its headless twin asserts that an idle render performs zero
   writes (`B-016`). Faults fixed here do not reach any backend at all.
2. **`Bindings` at the write boundary.** Every widget write goes through
   change-detection, so a full render pass over an unchanged model is free
   (Chapter 7).
3. **Event-driven layout.** Layout recomputes on real resizes, not per frame.

The combined effect on a typical frame: nothing happened → zero widget calls, zero
layout work. Something changed → exactly the widgets that changed, one recompute if
the viewport changed. Compare that with the webview tax model from Chapter 1 — a
serialized patch across a runtime boundary — and the architectural difference is
plain.

## Summary

- The UI thread owns widgets and UI-touched state; everything cross-thread travels
  as values through the bounded `UiProxy` queue.
- `Signal<T>` is change-gated, synchronous, and UI-thread-only; bridge it to widgets
  through a proxy when updates may originate off-thread.
- Lifecycle: build (unshown) → show → loop → close/exit → finish; register a layout
  root next to `show`; close interception is opt-in and capability-checked.
- Layout is Taffy-based; `compute_layout` resolves rectangles, the layout root makes
  resizes automatic, and `natural_size` lets lanes supply intrinsic sizes.
- The declarative builder lowers a window description to `create`/`attach` calls;
  `bind_id` captures generated ids; raw Taffy styles remain available.
- `ui!` declares the static half of a tree (its attributes map onto `Ui::set_*`)
  and `menu!` does the same for a menu bar; dynamic layout stays on `Node`.
- Sync discipline: dirty flags in the model, change-only writes via `Bindings`,
  event-driven layout — idle frames cost nothing.

## Try it

1. Take `examples/gui_declarative_demo.rs` and change the outer container to
   `Container::horizontal()` with `flex_wrap`. Run it and resize the window: with a
   layout root registered, the wrap re-flows without any code from you.
2. Write a `Signal<String>` for a status message with two subscribers: one posting to
   a `UiProxy` for a label, one maintaining a local log. Set the same value twice and
   confirm the log received it once.
3. In the todo board core, find the dirty-column logic (`B-016`'s remediation) and
   identify which of the three sync layers it belongs to. Then describe (in one
   sentence each) what layer 2 and layer 3 would do with the same change.

*Sources:* `src/state.rs`, `src/declarative.rs`, `src/ui.rs` (`compute_layout`,
`set_layout_root`, lifecycle), `src/bindings.rs`, `examples/gui_declarative_demo.rs`,
`examples/mock_ui_macro.rs`, `examples/gui_menu_example.rs`,
`examples/common/todo_board.rs`.

**Next:** [Chapter 9 — Events and Input](ch-09-events-and-input.md) →
