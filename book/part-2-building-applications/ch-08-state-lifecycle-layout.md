# Chapter 8 — State, Lifecycle, and Layout

![Chapter 8 Illustration](../media/ch08-1792459925283-d5aa2ae8.jpg)

> **The Hidden Map**  
> *Hands rest upon an open cartographer's parchment charting a jagged coastline and forbidding interior wastes. Every headland, forest boundary, and watchtower is marked with measured precision under the banker's green lamp. Beside the map, a compass and pocket watch track bearing and time, guiding the traveler through treacherous terrain toward the red crosses of destination.*
>
> **The Engineering Reality**  
> GUI layout is applied cartography. Every widget must be measured, positioned, and assigned its bounding box across dynamic screen dimensions. Chapter 8 explores Native GUI's owned flexbox and grid layout algorithms: propagating constraints from root to leaf, executing measurement passes, and dirtying layout nodes efficiently without thrashing the host window server.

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
- The owned layout engine behind `compute_layout` and `set_layout_root`.
- The declarative builder: describing a window as data (`ui.render`).
- The sync discipline: dirty flags, `Bindings`, and per-frame costs.
- DPI, scaling, and multi-monitor: PerMonitorV2, Retina, Wayland, and live scale transitions.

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

`crates/native-gui-core/src/state.rs` provides a small observable value: `Signal<T>` holds a value and
notifies subscribers when the value changes.

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::state::Signal;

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
    [*] --> Constructing : app&#58;&#58;run / Ui&#58;&#58;new
    Constructing --> Built : App&#58;&#58;build (widget graph, unshown)
    Built --> Presented : show(root window)
    Presented --> Presented : events (update/setters/layout)
    Presented --> Closing : close request or AppFlow&#58;&#58;Exit
    Closing --> Finished : finish() + teardown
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
- **Register every layout root during construction.** `ui.set_layout_root(window)?`
  registers a window for resize-driven layout; `ui.add_layout_root(dialog)?` adds a
  secondary window without displacing the first. The loop recomputes only the root
  that matches each `WindowResized` event. Register roots before presenting their
  windows so each is ready for its first resize.
- **Close interception is opt-in.** By default a close request tears the window down
  and ends the loop. With `Ui::set_close_guard(window, true)`, the OS close request
  becomes a `UiEvent::CloseRequested` and the window *stays open* until your app
  approves the close (`B-350`/PA-101f flow; Chapter 11 covers the pattern —
  unsaved-changes protection). If the lane cannot intercept close requests, the guard
  call returns `UnsupportedCapability` — it will not silently fail to guard.

## Layout

Layout spans three layers you meet in this order: the owned layout model, the
`Ui::compute_layout` entry point, and the `declarative` builder that hides both.

A declarative `Window::new(...).size(w, h)` now applies its two explicit
length dimensions through `Ui::set_size` before presentation, as well as
recording its layout style. This keeps the requested native client size aligned
with the root layout instead of opening a backend-default window around a
larger layout (B-1059). Lengths round to positive `i32` logical pixels; invalid,
non-finite or out-of-range window lengths fail before any widget is created.
Child dimensions and auto/percentage or mixed-relative windows keep their
existing flex-layout behavior. Mock verifies exact forwarding before show;
the main-thread Cocoa contract reads an actual 1100 by 760 client area both
before and after show. CSV workaround removal, app capture and fresh GTK/Win32
runtime evidence remain B-1055.

### The owned engine

The library owns its layout styles, tree, and flex/grid algorithms under
`crates/native-gui-core/src/layout/`. Each participating `WidgetSpec` maps to a
node in that tree; `Ui::compute_layout(root, width, height)` resolves concrete
rectangles and applies changed frames to the backend:

```rust
ui.compute_layout(window_id, 600.0, 480.0)?;   // resolve at this viewport size
```

You rarely call this yourself — but knowing it exists explains several behaviors:

- **Resizes recompute automatically for registered roots.** The runner checks for
  pending `WindowResized` events and calls `compute_layout` for the matching root
  before your handler runs. `set_layout_root` registers the first or another root;
  `add_layout_root` makes the multi-window intent explicit. A shell can still handle
  the resize when content changes between presentations and needs a second, content-
  specific reflow, as the File Manager prompt does (Chapter 11 and Chapter 29).
- **Leaf widgets can report natural sizes.** `Backend::natural_size(widget_id)`
  lets a lane tell the engine a control's intrinsic size; the engine seeds leaf
  styles with it so auto-sized rows and labels get real heights instead of zero.
  This is layout's version of the same rule: a lane that cannot measure
  returns `None` and the flex style stands.
- **Unchanged passes are cached.** The engine keys its root cache by available
  space plus style and measurement revisions. `compute_layout` value-guards its
  Window normalization and skips the whole-tree geometry write-back when the
  solve was a root cache hit, so re-running layout on an unchanged tree costs a
  hash lookup rather than a full pass. A size, style, measurement, or structure
  change is still a miss. The Criterion suite pins both lanes
  (`flat_10k_full_pass` forces a relayout, `flat_10k_cached_pass` measures the
  hit) and asserts that a second identical pass advances `cache_hits`
  (`PERF-008`, `B-1242`).
- **Auto-sized containers need an explicit main-axis floor.** The engine seeds
  natural sizes on leaves; it does not infer an auto-sized container's main-axis
  basis by recursively measuring descendants. Give a stacked control row
  `.min_height(...)` when it must reserve space for the following row. Declarative
  `Container` and `Window` nodes keep the shared `Stretch` cross-axis default,
  while `.align_items(...)` lets you choose another alignment. Under the implicit
  default, a positive intrinsic cross size is preserved; explicit `Stretch` fills
  the available cross axis, except where an aspect ratio constrains the size. The
  [CSV Workbench](../../apps/native-gui-examples/examples/common/csv_editor/shell.rs)
  and [File Manager](../../apps/native-gui-examples/examples/gui_file_manager.rs)
  show explicit floors on their toolbar and navigation rows. The Task Board
  reserves 36 logical pixels for both its title/progress header and add-task row;
  its Mock geometry test checks that the board columns start below those rows.
- **App-requested sizes survive the pass.** `Ui::set_size` pins the request into
  the widget's layout style, so a later `compute_layout` pass keeps it — computed
  geometry is pass output and never overwrites an app request, and imperative,
  creation-time, and declarative sizing all lay out alike (`B-552`).
- **Rectangles are parent-local, and parents are applied first.** The shared
  model lowers each nested rectangle relative to its parent, then writes
  changed frames in widget-tree order. A backend that converts child
  coordinates using the parent's current bounds therefore sees the newly
  computed parent size. This matters on Cocoa, where AppKit uses a bottom-left
  coordinate origin.
- **Native layout receives computed intent, not duplicated commands.** Backends
  may map computed size and expansion separately from imperative
  `set_size`/`set_position`; GTK applies expansion to native controls and lets
  flow containers place their children. Its window allocation events also replace
  the construction-time seed with the mapped client size before layout runs.

### The declarative builder

`crates/native-gui-core/src/declarative.rs` is a small builder that turns a whole window into data and
lowers it into `create`/`attach` calls. You have seen it in the notepad example; here
is its anatomy. A `Node` carries a kind, optional text, children, an optional id
output slot, an optional background color, a container direction, and a
`native_gui::layout::Style` — exposed through builder methods that name layout
concepts rather than low-level enum paths:

```rust
use native_gui::declarative::{Container, DeclarativeUi, Label, TextArea, Window};

let mut window_id = native_gui::WidgetId(0);
let mut input_id = native_gui::WidgetId(0);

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

The method vocabulary mirrors the owned layout model, and each method is one flex
concept: `size` / `percent_size` (dimensions), `flex_grow`, `flex_direction`,
`flex_wrap`, `align_items`, `justify_content`, `align_content`, `gap`, `padding`.
`bind_id(&mut id)` is the escape hatch you will use constantly: it captures the
generated `WidgetId` into a local so your event code can compare against it.

`Node` also accepts a raw `Style` for anything the builders do not cover; the
`style` field is public. When a layout idea is expressible by the owned model but
not yet in the builder language, you are never blocked — and "the builder gained
a method for it" is a perfectly good library improvement to file.

### The `ui!` and `menu!` macros

The builder above is the *dynamic* path: you construct a `Node` tree per render,
with flex style attached. For the part of an app that never varies — the window and
the fixed controls — `crates/native-gui-core/src/declarative.rs` also ships two statement macros that lower
to the same `create`/`attach`/`set_*` calls and bind ids in your scope. `ui!` takes
literals (it is a static tree, not a template language), and any node may carry an
attribute group that maps one-to-one onto the `Ui::set_*` API:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{Color, Ui};

let mut ui = Ui::new(MockBackend::default());

native_gui::ui! { ui =>
    window root: "Demo" => {
        label status (tooltip: "Current count"): "Counter: 0",
        container panel (direction: horizontal, gap: 6, padding: 12, bg: Color::rgb(24, 28, 34)): {
            button increment: "+1",
            progress_bar load (value: 40),
        },
    }
}

native_gui::menu! { ui => root:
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

One difference matters in practice. `flex_grow`, wrapping, and per-axis gaps stay off
the macro attribute list — the macros deliberately keep the static-tree contract and do not
grow into a layout language. Imperative code reaches `flex_grow` through
`ui.set_flex_grow(id, factor)?` (B-810): a widget pinned with `set_size` keeps that
size as its flex basis and absorbs its share of the parent's spare main-axis space on
every layout pass, which is how `gui_photo_gallery` lets its grid column, tile grid,
and viewer fill an enlarged window instead of freezing at the default budget.
Its companion `ui.set_min_size(id, width, height)?` (B-819) records a floor rather
than a pin, so a pane can keep its designed footprint when the window shrinks and
still stretch on both axes when it grows. These setters only matter if the shared
layout pass runs, and that only happens when `Ui` drives the event loop.
`platform_backend::run_event_loop(ui)` therefore goes through
`ui.run_until_closed(..)` on every backend now; it no longer hands a dropped `Ui`
to the native loop. In addition, `show`, `hide` and the other setters that
invalidate a layout root now re-run that root's layout at its last size before
the next poll, so a panel that is revealed lays out without a resize. The rules
every example follows are collected in `docs/guides/resize-guidelines.md`.
`gap`/`padding` are the exception because the shared
model now owns them: uniform logical pixels on flow containers (`Container`,
`GroupBox`), with the owned layout tree kept in sync so computed layouts agree, GTK box
`spacing` plus a CSS padding rule on the Linux lane, and the Win32 planner's flow
gap and content inset (Chapter 19). And because `ui!` is
`macro_rules!`, its mistakes are token-level: the compiler points at the offending
tokens rather than at a typed diagnostic. That trade is why `Node` remains the
dynamic API and the macros are an ergonomic layer over it, not a replacement.

### Invariant: Bidirectional Coordinate-Space Projection

A central requirement in the layout and event lifecycle is bridging platform coordinate conventions into a consistent representation. *Native GUI* enforces the **Bidirectional Coordinate-Space Invariant**:

- **Invariant Statement**: Layout computation operates exclusively in logical points $(x_L, y_L)$. When applying geometry to native widgets, positions and dimensions map to native coordinates $(x_N, y_N)$ through the backend scale factor $s = \max(\text{scale\_factor}, 1.0)$. In reverse, pointer input events $(x_N, y_N)$ map back to logical space $(x_L = x_N / s, y_L = y_N / s)$ before delivery to application handlers.
- **Assumptions**:
  1. **Win32** uses physical pixels by default and relies on Per-Monitor (v2) DPI awareness — the embedded example manifest declares `dpiAware`/`dpiAwareness` PerMonitorV2 and `Win32Backend::new` applies `SetProcessDpiAwarenessContext` best-effort for library hosts and test binaries, so a window reports the display's DPI (`B-559`) — scaling logical output by `dpi / 96.0` and rounding integer remainders per-control to prevent cumulative gap drift.
  2. **GTK4** strictly uses logical CSS pixels, so the layout engine's coordinates map 1:1, delegating all physical scaling to the Wayland/X11 compositor.
  3. **Cocoa** views implement `isFlipped = YES` so that the Cartesian origin $(0, 0)$ is pinned at top-left rather than bottom-left, matching the shared layout model.
- **Realization & Test Citations**: `Ui::logical_pointer_projection` in `crates/native-gui-core/src/ui.rs`, pointer event normalization in `crates/native-gui/tests/functional_flow.rs`, and AppKit coordinate verification in `crates/native-gui/tests/cocoa_contracts.rs`. B-1020 tracks native-lane pointer conformance.

The layout mapping is one-way at `apply_layout`: user-supplied values such as
`set_position(x, y)` stay logical, and the backend converts computed geometry to
its native representation. Pointer input takes the reverse path: before `Ui`
returns a `PointerDown`, `PointerMove`, or `PointerUp`, it divides the backend's
coordinates by `max(Backend::widget_scale_factor(widget_id), 1.0)`. Application
handlers therefore receive widget-local logical pixels (96-DPI), matching the
space used for layout. The public `Ui::logical_pointer_projection` helper
is for raw positions outside the event stream, not for events that `Ui` already
normalized.

> **Platform note.** A few container behaviors are native per lane: GTK containers
> are `gtk::Box` inside `gtk::ScrolledWindow` (scrolling via `set_container_scroll`),
> Cocoa containers wrap their `NSView` in an `NSScrollView` when either scroll axis
> is enabled, while Win32 containers are custom-class windows re-laid-out on resize.
> Gap and padding remain shared layout geometry; Cocoa applies the resulting child
> rectangles in the same top-left `Frame` model. The rectangles computed are
> identical — the engine is shared — but *when* native layout runs differs, which
> is why the layout-root mechanism exists at all.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Container directions layout on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_container_directions.png)](../../docs/screenshots/windows/widgets/gui_widget_container_directions.png)<br><sub>Win32 Native</sub> | [![Container directions layout on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_container_directions.png)](../../docs/screenshots/macos/widgets/gui_widget_container_directions.png)<br><sub>Cocoa AppKit</sub> | [![Container directions layout on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_container_directions.png)](../../docs/screenshots/linux/widgets/gui_widget_container_directions.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 8.2: Container layout with horizontal and vertical stacking across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_container_directions).*

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Scrollable container viewport on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_container_scroll.png)](../../docs/screenshots/windows/widgets/gui_widget_container_scroll.png)<br><sub>Win32 Native</sub> | [![Scrollable container viewport on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_container_scroll.png)](../../docs/screenshots/macos/widgets/gui_widget_container_scroll.png)<br><sub>Cocoa AppKit</sub> | [![Scrollable container viewport on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_container_scroll.png)](../../docs/screenshots/linux/widgets/gui_widget_container_scroll.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 8.3: Scrollable container viewport with native scroll bars across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_container_scroll).*

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Split pane container on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png)](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png)<br><sub>Win32 Native</sub> | [![Split pane container on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_split_pane.png)](../../docs/screenshots/macos/widgets/gui_widget_split_pane.png)<br><sub>Cocoa AppKit</sub> | [![Split pane container on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_split_pane.png)](../../docs/screenshots/linux/widgets/gui_widget_split_pane.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 8.4: Split pane layout container with draggable pane divider across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_split_pane).*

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

## DPI, scaling, and multi-monitor

A desktop application does not live in an idealized grid of uniform pixels. A user
might run your application on a 13-inch laptop with a 2880×1800 display scaled to
200% (192 DPI), drag it onto an external 27-inch 4K monitor scaled to 150% (144 DPI),
and then onto an older 1080p side display scaled to 100% (96 DPI). If a GUI framework
treats pixels as fixed hardware points, the window oscillates between postage-stamp
miniatures and blurry upscaled canvases as it crosses monitor boundaries.

Native controls solve this problem by delegating rasterization and geometry to the
operating system's display compositor. However, for a cross-platform library like
`Native GUI`, this delegation requires an uncompromising contract: **all layout coordinates,
widget sizes, margins, and padding operate strictly in Device-Independent Pixels
(DIPs) at a 96-DPI baseline.** The library takes responsibility for negotiating with
the platform display server, managing font scaling, and triggering re-layout when scale
factors change dynamically.

### The 96-DPI baseline and logical coordinates

In `Native GUI`, 1 DIP corresponds to exactly 1 physical pixel at 100% scale (96 DPI, the
standard Windows and X11 baseline). At higher display densities, the physical pixel
count scales proportionally while the logical coordinate space remains stable:

| Scale factor | Effective DPI | Physical pixels per DIP | Typical hardware profile |
|:---:|:---:|:---:|---|
| **100%** | 96 DPI | 1.0 px | 24" 1080p desktop display, older laptop panels |
| **125%** | 120 DPI | 1.25 px | 14" 1080p laptop screen (Windows default) |
| **150%** | 144 DPI | 1.5 px | 27" 4K desktop monitor, 15" 1440p displays |
| **175%** | 168 DPI | 1.75 px | 13" QHD ultrabook panels |
| **200%** | 192 DPI | 2.0 px | 13"/15" 4K displays, Apple Retina displays (2×) |
| **300%** | 288 DPI | 3.0 px | Ultra-dense workstation displays, 8K panels |

When you declare a widget width of `240.0` or a button height of `32.0` in a
`Style` or `WidgetSpec`, you are specifying DIPs. You never multiply by an ad-hoc
`scale_factor` in your application logic. The layout engine solves flexbox and grid
constraints in DIPs, ensuring that element proportions, line wraps, and hierarchy
remain mathematically identical regardless of the target monitor density.

### The per-backend DPI architecture

Each major desktop operating system implements display scaling through distinct
subsystems and coordinate conventions. `Native GUI` abstracts these into a unified lifecycle
while respecting each platform's native mechanics.

```mermaid
flowchart TD
    subgraph OS ["Operating System Compositor"]
        W10["Windows 10/11: PerMonitorV2"]
        Wayland["Linux: Wayland wp_fractional_scale_v1"]
        CocoaOS["macOS: Quartz backingScaleFactor"]
    end

    subgraph Backends ["Native Backends (Native GUI)"]
        WinLane["windows_win32.rs<br/>WM_DPICHANGED, GetDpiForWindow"]
        GtkLane["linux_gtk.rs<br/>GdkSurface scale-factor notify"]
        CocoaLane["macos_cocoa.rs<br/>windowDidChangeBackingProperties"]
    end

    subgraph Core ["Shared Model (crates/native-gui-core)"]
        DIP["96-DPI Logical Coordinates (DIPs)"]
        LayoutEngine["Owned compute_layout Engine"]
        DisplayEvent["UiEvent::DisplayChanged(scale)"]
    end

    W10 -->|WM_DPICHANGED| WinLane
    Wayland -->|surface scale notify| GtkLane
    CocoaOS -->|backing properties| CocoaLane

    WinLane -->|Scale font handles & reposition| DIP
    GtkLane -->|CSS & Cairo surface units| DIP
    CocoaLane -->|Point-to-DIP identity| DIP

    DIP --> LayoutEngine
    DIP --> DisplayEvent
```

*Figure 8.5: The per-backend DPI event architecture across Windows, Linux, and macOS.*

#### Windows: Win32 and PerMonitorV2

Historically, Windows applications were system-DPI aware: the entire process scaled
to whichever monitor was primary at launch, and dragging to a secondary monitor with
a different scale resulted in blurry bitmap stretching performed by the Desktop Window
Manager (DWM).

To achieve crisp native rendering, `Native GUI` targets **PerMonitorV2**, the modern DPI
awareness context introduced in Windows 10 (Creators Update, build 1703):

1. **Manifest configuration.** Application binaries embed an XML manifest declaring
   `PerMonitorV2` awareness. For dynamic binaries or test harnesses, the backend falls
   back to calling `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`
   during backend initialization before creating any window handles (`HWND`).
2. **Automatic non-client scaling.** Under PerMonitorV2, Windows automatically scales
   the non-client window frame, title bar, caption buttons, scroll bars, and standard
   dialog menus according to the monitor hosting the window.
3. **Control font management.** Win32 common controls (`BUTTON`, `EDIT`, `COMBOBOX`,
   `SysTreeView32`, etc.) do not automatically resize their typography when DPI changes.
   `windows_win32.rs` intercepts `WM_DPICHANGED`, calculates the new font height in
   logical units (`-MulDiv(point_size, dpi, 72)`), calls `CreateFontIndirectW`, and sends
   `WM_SETFONT` to every child control handle registered in the window.
4. **Suggested rect application.** When `WM_DPICHANGED` fires, Windows provides a recommended
   bounding rectangle in `LPARAM` (`RECT*`) that prevents the window from warping or
   jumping across monitor borders. The backend calls `SetWindowPos` with `SWP_NOZORDER | SWP_NOACTIVATE`
   to commit the new bounds smoothly.

#### Linux: GTK4 and Wayland fractional scaling

On Linux, display scaling depends heavily on the windowing protocol:

- **Wayland.** Wayland historically supported only integer scaling factors (1×, 2×),
  forcing 150% displays to render at 2× and scale down in the compositor, causing GPU
  overhead and text degradation. Modern Wayland compositors (GNOME Mutter, KDE KWin)
  support the `wp_fractional_scale_v1` protocol. GTK4 negotiates directly with this
  protocol, allocating surface buffers at the exact physical pixel dimensions required.
  Pango text rendering and Cairo/Vulkan pipelines rasterize font glyphs directly to the
  fractional pixel grid.
- **X11.** Under the legacy X11 server, GTK reads the `Xft.dpi` resource from the root
  window or queries `GdkDisplay` monitors. Since X11 lacks true per-window multi-DPI
  awareness, scaling is global or simulated via RandR scaling transforms. GTK handles
  the coordinate conversion internally, exposing standard logical units to the `Ui`
  container.

When a GTK window moves between outputs with differing scales, `linux_gtk.rs` connects to
the `notify::scale-factor` signal on the underlying `GdkSurface`. When fired, the backend
invalidates layout and issues a re-render pass.

#### macOS: Cocoa and Retina backing store

macOS adopted high-density displays early with the introduction of Retina screens in 2012.
AppKit uses a points-based coordinate model where 1 point equals 1/72 inch logically.
In `Native GUI`, macOS points map 1:1 to logical DIPs.

- `NSWindow` exposes `backingScaleFactor`, which returns `1.0` on standard displays and
  `2.0` on Retina displays.
- Sub-pixel anti-aliasing and font metrics are handled transparently by Core Graphics.
- When an `NSWindow` moves between a built-in Retina screen and an external standard
  monitor, macOS dispatches `NSWindowDidChangeBackingPropertiesNotification`.
- `macos_cocoa.rs` hooks this notification, resynchronizes the backing store scale, and
  notifies the shared event loop.

### Live DPI changes and multi-monitor drag

The acid test for any GUI framework's DPI subsystem is dragging a window halfway across
the boundary between two monitors with divergent scale factors (for example, 100% and 200%).

During a cross-monitor drag:

```mermaid
flowchart TD
    subgraph DESKTOP ["Multi-Monitor Virtual Desktop Boundary"]
        direction LR
        subgraph MON1 ["Monitor 1: 100% Scale (96 DPI)"]
            direction TB
            W1["<b>Native GUI Window</b><br/>Scale: 1.0x (96 DPI)<br/>Client: 800x600 px<br/><i>Standard GDI / CSS / Points</i>"]
        end

        subgraph BOUNDARY ["Virtual Desktop Boundary"]
            CROSS{{"Window Midpoint<br/>Crosses Boundary"}}
        end

        subgraph MON2 ["Monitor 2: 200% Scale (192 DPI)"]
            direction TB
            W2["<b>Native GUI Window</b><br/>Scale: 2.0x (192 DPI)<br/>Client: 1600x1200 px<br/><i>Crisp 2x vector & font assets</i>"]
        end

        W1 ==>|"Drag across boundary"| CROSS
        CROSS ==>|"Active display changes"| W2
    end

    subgraph HANDSHAKE ["OS Handshake & DIP Re-layout Lifecycle"]
        direction TB
        S1["<b>1. OS Message Dispatch</b><br/>Win32: <code>WM_DPICHANGED</code> (suggested bounds in LPARAM)<br/>GTK4: <code>notify::scale-factor</code> on GdkSurface<br/>Cocoa: <code>windowDidChangeBackingProperties</code>"]
        S2["<b>2. Native Metric & Font Synchronization</b><br/>Win32: <code>-MulDiv(pt, dpi, 72)</code> font rebuild + <code>WM_SETFONT</code><br/>GTK4: CSS scale sync + Cairo surface buffer allocation<br/>Cocoa: Backing store scale update (points to backing pixels)"]
        S3["<b>3. Native Window Repositioning</b><br/>Commit OS suggested rectangle via <code>SetWindowPos</code><br/>(Smooth transition without position warps or jumping)"]
        S4["<b>4. Layout Engine DIP Recomputation</b><br/>Call <code>ui.compute_layout()</code> on layout root<br/>DIP constraints remain invariant; geometry scales to viewport"]
        S5["<b>5. Event Dispatch to Application Loop</b><br/>Push <code>UiEvent::DisplayChanged { scale: 2.0 }</code><br/>App reallocates custom drawing surfaces & raster caches"]

        S1 --> S2 --> S3 --> S4 --> S5
    end

    CROSS -.->|"Triggers display transition"| S1
```

*Figure 8.6: Cross-monitor drag and DPI transition lifecycle across displays with divergent scale factors (100% to 200%).*

1. **The midpoint crossing.** The operating system decides which monitor "owns" the window
   based on the center point of the window rectangle or the cursor position during the drag.
2. **The message arrival.** The moment ownership crosses the boundary, the OS dispatches
   its scale notification (`WM_DPICHANGED` on Win32, `scale-factor` notify on GTK, or
   `windowDidChangeBackingProperties` on Cocoa).
3. **Internal synchronization.** The backend updates its cached scale factor and recreates
   any scale-dependent resources (such as Win32 GDI font handles).
4. **Layout recomputation.** If a layout root was established with `ui.set_layout_root(root_id)`,
   the backend resizes the root container to match the new client bounds and calls
   `ui.compute_layout()`. All child widgets are repositioned to their new physical coordinates.
5. **Event dispatch.** The backend pushes `UiEvent::DisplayChanged { scale }` into the event
   queue. Application code that maintains custom drawing canvases or bitmap caches can
   intercept this event to refresh its offscreen surfaces.

```rust
// Handling dynamic scale changes in an application event loop
while let Some(event) = ui.poll_event() {
    match event {
        UiEvent::DisplayChanged { scale } => {
            println!("Display scale factor transitioned to: {:.2}x", scale);
            // Refresh custom drawing surfaces or reload image assets
            canvas.set_surface_scale(scale);
            ui.mark_dirty(canvas_id);
        }
        UiEvent::Clicked(button_id) => {
            // Standard widget events remain unchanged
        }
        _ => {}
    }
}
```

### Layout integration: DIPs in the owned engine

`Native GUI` resolves flexbox and grid calculations with its owned layout engine
(`crates/native-gui-core/src/layout/`). The engine operates in logical DIPs without
knowledge of physical screen pixels. This abstraction provides clean separation of concerns:

- **Style declaration.** Padding, margin, gap, and dimension properties (`Dimension::Length`,
  `Dimension::Percent`) are expressed directly as DIPs.
- **Intrinsic sizing.** Widgets that report intrinsic sizes (such as labels measuring text
  extents via `natural_size`) calculate their measurements in DIPs using the backend's
  font metrics.
- **Layout resolution.** `ui.compute_layout()` evaluates the layout tree in DIP space.
- **Physical lowering.** When the backend applies the computed layout rectangles (`LayoutRect`)
  to real controls, it converts DIPs to physical pixels right at the native API seam:

$$\text{pixels} = \left\lfloor \text{dips} \times \frac{\text{DPI}}{96} + 0.5 \right\rfloor$$

This rounding step guarantees that adjacent controls do not suffer from sub-pixel gaps or
unwanted 1-pixel overlaps ("pixel jitter") when fractional scaling factors (such as 125% or
175%) are in effect.

### Vector art vs. raster image assets

Display density scaling impacts icons and images differently depending on their asset format:

| Dimension | Vector Art (`ArtProvider`) | Raster Bitmaps (`WidgetKind::Image`) |
|---|---|---|
| **Representation** | Analytical Bézier curves & vector paths | Fixed pixel grid (e.g. 24×24, 48×48) |
| **DPI Scaling** | Dynamic rasterization at 100%, 150%, 200%+ | Upscaled with bilinear/nearest-neighbor filtering |
| **Visual Fidelity** | Pixel-crisp across all display densities | Softness at 150%, pixelation at 200%+ without asset variants |
| **Asset Overhead** | Zero multi-scale bitmap disk footprint | Requires `@1x`, `@2x`, `@3x` resolution asset variants |

1. **Vector stock icons (`ArtProvider`).** The built-in art provider (`crates/native-gui-core/src/artprov.rs`,
   Chapter 12) defines icons using vector commands and stroke geometry. When rendered onto
   native buttons, menu items, or tree nodes, the icons are rasterized at the current
   target DPI with 4×4 supersampling. They remain razor-sharp at 100%, 150%, 200%, and beyond
   with zero blurriness.
2. **Raster images (`WidgetKind::Image`).** When using static raster bitmaps, rendering a
   96-DPI image on a 200% display requires upscaling. Standard nearest-neighbor scaling looks
   jagged, while bilinear filtering produces noticeable softness. To maintain crisp visuals,
   applications should either:
   - Provide multi-resolution image sources (`icon.png`, `icon@2x.png`, `icon@3x.png`),
     allowing the library's image loader to select the closest match.
   - Size image containers in DIPs and configure the image view's scale mode (`Fit`,
     `Fill`, or `Center`) to preserve aspect ratio without non-uniform distortion.

### Developer responsibilities

While `Native GUI` automates window positioning, font scaling, and layout recomputation,
developers building production applications should observe three rules:

1. **Never hardcode physical pixel assumptions.** If you write `let x = 100;`, understand
   that this means 100 DIPs. Never query the screen width in physical pixels and divide by
   a hardcoded 96 without querying the active window's actual DPI.
2. **Isolate custom canvas painting.** If your application uses `WidgetKind::Canvas`
   (Chapter 14) for direct 2D drawing, you must be DPI-aware. Obtain the active scale
   factor via `ui.display_scale()`, configure your transform matrix to scale by that factor,
   and allocate your backing render target in physical pixels while issuing drawing commands
   in DIPs.
3. **Test across scaling boundaries.** Test your application by configuring Windows or
   Linux display settings to 125% or 175%, and verify that text does not truncate inside
   buttons and that borders align cleanly.

> [!NOTE]
> **Honesty Callout: Platform Parity and Multi-Monitor Edge Cases**
>
> - **Win32 Fractional Scaling:** Windows PerMonitorV2 is the most robust implementation
>   in `Native GUI` today, thoroughly validated across 100%, 125%, 150%, 175%, and 200% DPI scales.
>   However, non-standard Win32 custom controls that perform manual GDI painting outside
>   `Native GUI` must ensure they do not reuse cached GDI pens or brushes created under a previous
>   DPI context.
> - **X11 Multi-Monitor Gaps:** On Linux under legacy X11, true per-monitor DPI is not
>   natively supported by the X server architecture. While GTK4 attempts to accommodate
>   mixed monitors via cairo surface scaling, dragging a window across monitors with
>   substantially different physical pixel pitches under X11 may display slight visual
>   popping compared to Wayland. Wayland with `wp_fractional_scale_v1` is the recommended
>   Linux deployment target for pristine high-DPI behavior.
> - **Cocoa Headless Verification:** The Cocoa backend's DPI logic (`backingScaleFactor`
>   handling and backing store notification hooks) is verified through headless bridge tests
>   in macOS CI. Physical multi-monitor drag validation is verified on dedicated hardware
>   workstations in accordance with the macOS test plan (`docs/platforms/macos.md`).

## Summary

- The UI thread owns widgets and UI-touched state; everything cross-thread travels
  as values through the bounded `UiProxy` queue.
- `Signal<T>` is change-gated, synchronous, and UI-thread-only; bridge it to widgets
  through a proxy when updates may originate off-thread.
- Lifecycle: build (unshown) → show → loop → close/exit → finish; register every
  layout root during construction; close interception is opt-in and capability-checked.
- Layout uses the owned engine; `compute_layout` resolves rectangles, multiple registered
  roots make window resizes automatic, and `natural_size` lets lanes supply intrinsic sizes.
- Declarative containers stretch across their cross axis by default; auto-sized
  stacked rows use `min_height` so following content starts below them.
- The declarative builder lowers a window description to `create`/`attach` calls;
  `bind_id` captures generated ids; raw owned `Style` values remain available.
- `ui!` declares the static half of a tree (its attributes map onto `Ui::set_*`)
  and `menu!` does the same for a menu bar; dynamic layout stays on `Node`.
- Sync discipline: dirty flags in the model, change-only writes via `Bindings`,
  event-driven layout — idle frames cost nothing.
- DPI and multi-monitor: all layout operates in 96-DPI DIPs; backends handle PerMonitorV2,
  Wayland, and Retina scaling automatically; live DisplayChanged events report scale transitions.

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

*Sources:* `crates/native-gui-core/src/state.rs`, `crates/native-gui-core/src/declarative.rs`, `crates/native-gui-core/src/ui.rs` (`compute_layout`,
`set_layout_root`, lifecycle), `crates/native-gui-core/src/bindings.rs`, `crates/native-gui-core/src/displays.rs`,
`crates/native-gui-win32/src/lib.rs` (PerMonitorV2 DPI), `crates/native-gui-gtk/src/lib.rs`,
`crates/native-gui-cocoa/src/lib.rs`, `examples/gui_declarative_demo.rs`,
`examples/mock_ui_macro.rs`, `examples/gui_menu_example.rs`,
`apps/native-gui-examples/examples/common/csv_editor/shell.rs`,
`apps/native-gui-examples/examples/gui_file_manager.rs`,
`apps/native-gui-examples/examples/common/todo_board.rs`,
`apps/native-gui-examples/examples/gui_todo_board.rs`,
`apps/native-gui-examples/tests/showcase_editor_tours.rs`.

**Next:** [Chapter 9 — Events and Input](ch-09-events-and-input.md) →
